// pages/site/mod.rs — a static HTTP/1.1 server for opening an on-disk static site
// or page (typically an `index.html`) in the OS browser with full fidelity.
//
// Sibling to `pages/video.rs` (the single-file, video-gated server). Where that
// one serves one explicit file path by extension, this serves a whole DIRECTORY
// TREE rooted at a CURRENT SITE ROOT that the `docs.open` handler sets per open:
// the site root it finds for the page (`find_site_root`). Serving from the true
// site root is what makes BOTH relative and root-relative (`/asset`) links resolve — `o`'s file://
// open can't (search/JS and root-relative assets break off-origin).
//
// A window keeps its last eight prefix sites, so a page that opens another page
// keeps polling. Pool sites still keep one site per owner (ADR 0029).
//
// Why hand-rolled rather than axum/tower-http: same reasoning as pages::video —
// the backend has no HTTP stack and the need is narrow (GET a file under a root).
// Range, content types and the empty-file case are shared with `pages::video`
// (`serve_file`), so a linked movie seeks the way a `video.open` one does.
//
// A `Site` splits two roots that used to be one. CONTENT root S is where
// ordinary files are served from (`find_site_root`). URL root is
// where the URL path space maps: the repo top when the page is opened from the
// shared prefix server and sits in a git repo, else S. A page's
// `../../data/x.mp4` can only reach the link folder, to be served or refused
// with words, when the URL space starts above S. Widening the URL space does not
// widen what is served: outside S, only files reached through a link git tracks
// are served, and only those under a mount folder (`/mnt`, `/media`,
// `/Volumes`), outside the home folder, with no hidden part below the mount
// folder, through a link to neither `/` nor a folder holding the home folder or
// the repository (`Bounds`; see `resolve_and_open` for the refusals). No file whose
// resolved path lies inside a `.git` directory below the site folder is served,
// and a linked file has no hidden part at all.
//
// Scope/security: binds 127.0.0.1 and admits only this OS account through serve_own. Guards (security
// review): `docs.open` confines the servable root to a KNOWN workspace's
// project root (rejects anything canonicalizing outside every one of them,
// same check as `pluto.open`'s), and this file's traversal guard (below)
// rejects any per-request path resolving outside the CURRENT root once one is
// set. The shared `:1236` prefix server identifies a site by an unguessable
// per-open nonce (`set_root`), not the connection's raw serial, so URLs
// aren't enumerable. The `:1237-1240` pool ports can't use a path-prefix
// nonce (a root-relative site needs the whole path space), so THOSE get a
// per-open SECRET instead (`assign_pool_port`): the URL's `?secret=`
// authenticates the first request and every verb. It sets an HttpOnly cookie
// so later same-page asset fetches — no query string on those — authenticate
// via the cookie; a cookie alone never authenticates a verb.

use std::collections::BTreeMap;
#[cfg(unix)]
use std::collections::BTreeSet;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
#[cfg(test)]
use tokio::io::AsyncReadExt;
#[cfg(test)]
use tokio::io::AsyncWriteExt;
#[cfg(test)]
use tokio::net::TcpListener;
use tokio::net::TcpStream;

use super::random_token;
use crate::pages::http::{content_type, file_wait, read_request, refuse_other_host, serve_file, write_simple, Request};
use sot_protocol::ReplyScope;
#[cfg(test)]
use sot_protocol::PageSlot;

mod grant;
use grant::{Framed, Grant};
pub(super) use grant::Place;
pub(super) use grant::holds_right;

/// Per-owner site roots, keyed by an unguessable per-open NONCE — not
/// the owner. (Security review: the old scheme put the raw,
/// small, monotonically-increasing connection serial in the URL, so any local
/// user could enumerate `/1/`, `/2/`, ... on this unauthenticated port and
/// view whatever site another user had open.) `docs.open` mints a fresh
/// nonce via `set_root` on every open; the returned URL carries it as the
/// first path segment (`/<nonce>/…`), so two FEs serve different sites on the
/// one `:1236` port without clobbering each other. An owner is a window, kept
/// across its redials, or a connection of no window (`ClientGuard::site_owner`).
/// `OWNER_NONCE` tracks the owner's bounded history, so an open evicts the oldest
/// past `SITES_PER_WINDOW`, and `ClientGuard::drop` can reap
/// the right one when its owner ends. Empty until the first open. `RwLock::new`
/// and `BTreeMap::new` are both const, so this initializes without lazy init.
static SITE_ROOTS: RwLock<BTreeMap<String, (u64, Arc<Grant>)>> = RwLock::new(BTreeMap::new());
static OWNER_NONCE: RwLock<BTreeMap<u64, VecDeque<String>>> = RwLock::new(BTreeMap::new());
pub(crate) const SITES_PER_WINDOW: usize = 8;

pub(crate) mod verbs;
use verbs::PageVerbs;

/// ADR 0029 Option B — the per-port pool for ROOT-RELATIVE sites. A site whose
/// entry HTML uses `/asset`-style links can't ride the shared `/{nonce}/`
/// prefix server (the link escapes the prefix and 404s), so it gets a DEDICATED
/// port from this small pool: its own origin, served from its true root, both
/// link styles resolve. `port -> (owner, site root, secret)`.
/// The `secret` is this security review's fix for the pool ports otherwise
/// having NO auth of their own (a path-prefix nonce can't work here — a
/// root-relative site needs the whole path space): `assign_pool_port` mints a
/// fresh one on every open, `docs.open` embeds it as `?secret=` in the
/// returned URL, and `serve_request`'s `ServeMode::Pool` arm requires it (or the
/// HttpOnly cookie it causes to be set) on every request. An owner holds
/// at most one pool port (re-opens repoint it AND mint a new secret,
/// invalidating the old one); the port is freed by `remove_root` when its owner
/// ends, same hook as the prefix map, or taken by a new open while its owner is
/// a window away (`assign_pool_port`). The range is fixed and contiguous
/// (`site_port()+1 ..= site_port()+POOL_SIZE`).
pub const POOL_SIZE: u16 = 4;
static POOL: RwLock<BTreeMap<u16, (u64, Arc<Grant>, String)>> = RwLock::new(BTreeMap::new());

/// The pool ports THIS daemon successfully bound at `spawn_pool` — the ports
/// it actually serves. `assign_pool_port` picks only from here (not the full
/// configured range), so a port whose boot bind failed (another process owns
/// it) is never handed out in a docs URL and never authorized for the
/// ADR-0035 proxy. Empty until `spawn_pool` runs.
static BOUND_POOL: RwLock<std::collections::BTreeSet<u16>> =
    RwLock::new(std::collections::BTreeSet::new());
/// Whether `spawn_pool` has run. Distinguishes "never spawned" (an isolated
/// unit test exercising assignment → fall back to the full range) from
/// "spawned but bound nothing" (all binds failed → assign NOTHING, never a
/// failed/foreign port). Set true at spawn_pool entry regardless of outcome.
static POOL_SPAWNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The pool's port range — 1237..=1240 with the default `site_port()` (1236).
pub fn pool_ports() -> std::ops::RangeInclusive<u16> {
    (site_port() + 1)..=(site_port() + POOL_SIZE)
}

/// Assign (or repoint) a pool port for `owner`, serving `root`,
/// and mint a fresh per-open secret for it. Reuses the owner's existing
/// port when it has one — one pool site per owner — but ALWAYS mints a new secret, even on repoint, so a
/// stale secret (and the cookie it set) stops working the moment the site is
/// reopened. When every port is held, the port of the first owner in `away`
/// (the windows with no live connection, the one away longest first:
/// `Clients::away_sites`) is taken, with a new secret, so that window's old
/// link and cookie are refused. `away` runs under the pool's
/// lock, so no open can fall between its read and the take; the roster never
/// takes the pool's lock under its own. Returns `(port, secret)`; `None` if the
/// CSPRNG couldn't be read (fails closed rather than mint a guessable secret —
/// security review) or every port is held by an owner not away (the caller
/// surfaces "slots busy"; the two cases share one message since the RNG
/// failure should never actually happen).
/// A pool grant is an ordinary one: a root-relative page shares its origin and cookie with every page the port served
/// before it, so `docs.open` gives it neither a reply scope nor the shared right.
pub(super) fn assign_pool_port(owner: u64, site: Site, away: impl FnOnce() -> Vec<u64>) -> Option<(u16, String)> {
    let root = Arc::new(Grant::ordinary(Arc::new(site)));
    let secret = random_token()?;
    let mut g = POOL.write().unwrap_or_else(|p| p.into_inner());
    if let Some(port) = g
        .iter()
        .find(|(_, (s, _, _))| *s == owner)
        .map(|(&port, _)| port)
    {
        g.insert(port, (owner, root, secret.clone()));
        return Some((port, secret));
    }
    // Assign only from ports we ACTUALLY bound at spawn_pool — never a port
    // whose bind failed (another process owns it), which would otherwise
    // return a docs URL pointing at that unrelated listener AND authorize the
    // proxy to dial it (codex). Fall back to the full range ONLY when
    // spawn_pool never ran (an isolated unit test exercising assignment);
    // once spawned, BOUND_POOL is authoritative even when empty (all binds
    // failed → no candidates → None), never the full range (codex r3).
    let candidates: Vec<u16> = if POOL_SPAWNED.load(std::sync::atomic::Ordering::SeqCst) {
        BOUND_POOL
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .copied()
            .collect()
    } else {
        pool_ports().collect()
    };
    for &port in &candidates {
        if let std::collections::btree_map::Entry::Vacant(e) = g.entry(port) {
            e.insert((owner, root, secret.clone()));
            return Some((port, secret));
        }
    }
    let held_by = |o: &u64| candidates.iter().copied().find(|p| g.get(p).is_some_and(|(s, _, _)| s == o));
    let port = away().iter().find_map(held_by)?;
    g.insert(port, (owner, root, secret.clone()));
    Some((port, secret))
}

/// How many pool ports are currently owned (for the "slots busy" error).
pub fn pool_in_use() -> usize {
    POOL.read().unwrap_or_else(|p| p.into_inner()).len()
}

/// The pool ports currently ASSIGNED (and therefore actually bound + served
/// by THIS daemon) — the set the ADR-0035 proxy allowlist trusts. Distinct
/// from `pool_ports()` (the configured RANGE): a range port whose bind failed
/// at boot (another process owns it) is never assigned, so it never enters
/// this set and the proxy won't dial someone else's loopback service on it.
pub fn pool_assigned_ports() -> Vec<u16> {
    POOL.read()
        .unwrap_or_else(|p| p.into_inner())
        .keys()
        .copied()
        .collect()
}

/// Owner, root and secret for a pool port — what `serve_request`'s `ServeMode::Pool`
/// arm needs to authenticate a request (security review; see `assign_pool_port`).
fn pool_entry_for(port: u16) -> Option<(u64, Arc<Grant>, String)> {
    POOL.read()
        .unwrap_or_else(|p| p.into_inner())
        .get(&port)
        .map(|(owner, r, s)| (*owner, r.clone(), s.clone()))
}

/// The env var keeps its historical `SOT_DOCS_PORT` name.
pub fn site_port() -> u16 {
    std::env::var("SOT_DOCS_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1236)
}

/// The port the shared prefix server ACTUALLY bound (0 = not bound). Mirrors
/// `pages::video::BOUND_PORT`: `site_port()` is only a preference — on a shared
/// host another user's daemon may hold it, and `spawn` falls back to an
/// ephemeral port. `docs.open` URLs and the ADR-0035 proxy allowlist must
/// read this, never `site_port()`.
static BOUND_SITE_PORT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// The same for the prefix server's second listener, which serves the grants that hold a right.
static BOUND_RIGHTS_PORT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// The port the prefix server's plain listener (`rights` false) or its rights listener bound; `None` when it is not
/// running.
pub fn bound_prefix_port(rights: bool) -> Option<u16> {
    let bound = if rights { &BOUND_RIGHTS_PORT } else { &BOUND_SITE_PORT };
    match bound.load(std::sync::atomic::Ordering::SeqCst) {
        0 => None,
        p => Some(p),
    }
}

/// What a page with a reply scope or the shared right is told when the rights listener is not running (`rights_server_down`).
pub(crate) const RIGHTS_SERVER_DOWN: &str = "the page server for pages with a reply scope or the shared right is not running (its bind failed at startup) — check the daemon log; pages with neither still open";

/// What an open is told when no nonce could be minted (`rng_unavailable`).
pub(crate) const RNG_UNAVAILABLE: &str = "could not mint a secure site token (system RNG unavailable); try again";

/// The rights listener's preferred port, the one after the pool's; 0 (the OS picks) when the site port is.
pub fn rights_port() -> u16 {
    rights_port_after(site_port())
}

fn rights_port_after(site: u16) -> u16 {
    match site {
        0 => 0,
        site => site.saturating_add(POOL_SIZE + 1),
    }
}

/// Set the site root for `owner`, minting a fresh nonce and
/// returning it — the caller (`docs.open`) embeds it as the URL's first path
/// segment (`/<nonce>/…`). Keeps the last `SITES_PER_WINDOW` opens; an evicted
/// link answers 404 rather than silently serving the new site.
/// `None` if the CSPRNG couldn't be read — fails closed rather than mint a
/// guessable nonce (security review). Ignores lock poisoning (a panicked
/// reader can't corrupt the map).
#[cfg(test)] // `docs.open` calls `set_root_scoped`; the tests keep this ordinary-grant form
pub fn set_root(owner: u64, site: Site) -> Option<String> {
    set_grant(owner, Grant::ordinary(Arc::new(site)))
}

pub(super) fn set_root_scoped(owner: u64, site: Site, entry: &str, scope: ReplyScope, shared: bool) -> Option<String> {
    set_grant(owner, Grant::new(site, entry, scope, shared))
}

/// The nonce of `owner`'s grant for `place`, a slot's or a page of the release's: the one it holds when it was made for the same
/// page, authority and site roots, else a new grant that ends the old one (its URL answers 404) and the page it framed. A
/// grant for such a place is never in the eviction queue, so eight ordinary opens never end it. `None` if the CSPRNG couldn't be read.
pub(super) fn set_place_root(owner: u64, place: Place, site: Site, entry: &str, scope: ReplyScope, shared: bool) -> Option<String> {
    let grant = Grant::new(site, entry, scope, shared).at(place);
    let nonce = random_token()?;
    let mut roots = SITE_ROOTS.write().unwrap_or_else(|p| p.into_inner());
    let held = roots.iter().find(|(_, (held_owner, g))| *held_owner == owner && g.place() == place).map(|(n, (_, g))| (n.clone(), g.same_as(&grant)));
    match held {
        Some((held, true)) => return Some(held),
        Some((held, false)) => end_grant(&mut roots, &held),
        None => {}
    }
    roots.insert(nonce.clone(), (owner, Arc::new(grant)));
    Some(nonce)
}

/// The nonce of `owner`'s grant of the page of the release's own that is held in `place`, `index.html` of `folder`, which the caller
/// takes from the install and never from a request. The page answers every session's question, and the Projects page has the
/// shared right: it is the release's own code, as the daemon is. The grant serves that folder alone and has a place of its own, so
/// neither it nor the home base's ends the other. An `index.html` that cannot be read grants nothing and leaves a grant already held.
pub(super) fn grant_release_page(owner: u64, place: Place, folder: &Path) -> std::result::Result<String, (String, &'static str)> {
    let index = folder.join("index.html");
    let readable = std::fs::metadata(&index)
        .and_then(|m| if m.is_file() { std::fs::File::open(&index).map(drop) } else { Err(std::io::Error::other("it is no file")) });
    if let Err(e) = readable {
        return Err((
            format!("this install has no {} page: {} could not be read ({e}); run the Ship of Tools installer again", if place == Place::Projects { "Projects" } else { "Widgets" }, index.display()),
            "page_missing",
        ));
    }
    set_place_root(owner, place, Site::plain(folder.to_path_buf()), "index.html", ReplyScope::All, place == Place::Projects)
        .ok_or_else(|| (RNG_UNAVAILABLE.to_string(), "rng_unavailable"))
}

fn set_grant(owner: u64, grant: Grant) -> Option<String> {
    let nonce = random_token()?;
    let mut sn = OWNER_NONCE.write().unwrap_or_else(|p| p.into_inner());
    let nonces = sn.entry(owner).or_default();
    nonces.push_back(nonce.clone());
    let mut g = SITE_ROOTS.write().unwrap_or_else(|p| p.into_inner());
    while nonces.len() > SITES_PER_WINDOW {
        let old = nonces.pop_front().expect("past the bound");
        end_grant(&mut g, &old);
    }
    g.insert(nonce.clone(), (owner, Arc::new(grant)));
    Some(nonce)
}

/// End the grant of `nonce` and those of what its page shows in frames, a question's page and the rooms of widgets: all of their
/// URLs answer 404 from now on.
fn end_grant(roots: &mut BTreeMap<String, (u64, Arc<Grant>)>, nonce: &str) {
    roots.remove(nonce);
    let embed = EMBED_OF.write().unwrap_or_else(|p| p.into_inner()).remove(nonce);
    let rooms = ROOMS_OF.write().unwrap_or_else(|p| p.into_inner()).remove(nonce);
    for framed in embed.into_iter().chain(rooms.into_iter().flatten().map(|(_, room)| room)) {
        roots.remove(&framed);
    }
}

/// Drop `owner`'s site root AND free any pool port it holds.
/// Called from `ClientGuard::drop` when the owner ends: a connection of no
/// window that disconnects, or a window the roster forgets (ADR 0029, both
/// serving modes — one hook covers both).
pub fn remove_root(owner: u64) {
    let mut sn = OWNER_NONCE.write().unwrap_or_else(|p| p.into_inner());
    sn.remove(&owner);
    let mut roots = SITE_ROOTS.write().unwrap_or_else(|p| p.into_inner());
    roots.retain(|_, (grant_owner, _)| *grant_owner != owner);
    EMBED_OF.write().unwrap_or_else(|p| p.into_inner()).retain(|caller, _| roots.contains_key(caller));
    ROOMS_OF.write().unwrap_or_else(|p| p.into_inner()).retain(|caller, _| roots.contains_key(caller));
    drop((roots, sn));
    let mut p = POOL.write().unwrap_or_else(|p| p.into_inner());
    p.retain(|_, (s, _, _)| *s != owner);
}

fn root_for(nonce: &str) -> Option<(u64, Arc<Grant>)> {
    SITE_ROOTS
        .read()
        .unwrap_or_else(|p| p.into_inner())
        .get(nonce)
        .cloned()
}

/// Constant-time byte comparison. Used for the pool-port secret/cookie check
/// below, so a timing side-channel can't help a local user guess it.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Percent-encode a relative URL path, keeping `/` as the separator and the
/// unreserved set verbatim; everything else (spaces, unicode, …) is `%XX`. Used
/// by the `docs.open` handler to build the open URL's path segment.
pub fn encode_url_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for &b in path.as_bytes() {
        match b {
            b'/' | b'-' | b'_' | b'.' | b'~' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Spawn one of the prefix server's two listeners on `127.0.0.1:port`: the plain one, or (`rights`) the one that serves
/// the grants that hold a reply scope or the shared right, which a browser gives an origin of its own. Returns once
/// the listener is bound; the accept loop runs for the life of the process. Spawn each once at
/// startup. No root is needed at spawn — `docs.open` sets it per open.
pub(crate) async fn spawn(preferred: u16, verbs: Arc<PageVerbs>, rights: bool) -> Result<()> {
    // Bind with a brief retry (ADR 0029). A `sotd` restart can race the previous
    // process's hold on this port; the launcher now waits for the old process to
    // exit first, but a transient TIME_WAIT / handover can still lose a single
    // bind. A few attempts over ~3s let a retry win instead of disabling `W` for
    // the whole session — the silent bind-failure outage class. If the preferred
    // port never frees (another USER's daemon owns it — the 2026-07-23 shared-host
    // multi-user collision, where all of 1236-1240 belonged to a second user and
    // `W` was dead for this one), fall back to an OS-assigned ephemeral port
    // instead of failing: `docs.open` URLs and the ADR-0035 proxy allowlist
    // read the ACTUAL port via `bound_site_port()`. Once bound, the accept
    // loop runs for the life of the process.
    const BIND_ATTEMPTS: u32 = 10;
    const BIND_RETRY_DELAY: Duration = Duration::from_millis(300);
    let mut bound = None;
    for attempt in 1..=BIND_ATTEMPTS {
        match crate::pages::bind_page_listener(preferred) {
            Ok(l) => {
                bound = Some(l);
                break;
            }
            Err(e) if attempt == BIND_ATTEMPTS => {
                tracing::warn!(preferred, error = %e, "static-site preferred port taken after {BIND_ATTEMPTS} attempts — falling back to an ephemeral port (multi-user host?)");
                bound = Some(
                    crate::pages::bind_page_listener(0).context(
                        "bind static-site server on an ephemeral 127.0.0.1 port",
                    )?,
                );
            }
            Err(e) => {
                tracing::warn!(preferred, attempt, error = %e, "static-site bind failed; retrying in 300ms");
                tokio::time::sleep(BIND_RETRY_DELAY).await;
            }
        }
    }
    let listener = bound.expect("bind loop breaks with Some or returns Err on the last attempt");
    let port = listener.local_addr().context("static-site server local_addr")?.port();
    let (bound, mode) = if rights { (&BOUND_RIGHTS_PORT, ServeMode::Rights) } else { (&BOUND_SITE_PORT, ServeMode::Prefix) };
    bound.store(port, std::sync::atomic::Ordering::SeqCst);
    tracing::info!(port, rights, "static-site server listening");
    tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "docs", move |stream| {
        let verbs = verbs.clone();
        async move {
            if let Err(e) = handle_conn(stream, mode, verbs).await {
                tracing::debug!(error = %e, "static-site conn ended");
            }
        }
    }));
    Ok(())
}

/// Which serving scheme a listener speaks (ADR 0029).
#[derive(Clone, Copy)]
enum ServeMode {
    /// The shared `:1236` server: first path segment is the nonce `set_root`
    /// minted, selecting its owner's root; page-relative links only. It serves the grants that hold no right.
    Prefix,
    /// The same scheme on a second port, an origin of its own, which serves the grants that hold a reply scope or the
    /// shared right and no other (`Grant::serves_on`).
    Rights,
    /// A pool port dedicated to one root-relative site: the whole request path
    /// resolves under the port's assigned root (its own origin).
    Pool(u16),
}

/// The particular grant a request presented, retained across its body and blocking work.
pub(super) enum Capability {
    Prefix { owner: u64, nonce: String },
    Pool { owner: u64, port: u16, secret: String },
}

impl Capability {
    fn owner(&self) -> u64 {
        match self { Self::Prefix { owner, .. } | Self::Pool { owner, .. } => *owner }
    }

    fn live(&self) -> bool {
        match self {
            Self::Prefix { owner, nonce } => root_for(nonce).is_some_and(|(current, _)| current == *owner),
            Self::Pool { owner, port, secret } => pool_entry_for(*port)
                .is_some_and(|(current, _, key)| current == *owner && ct_eq(key.as_bytes(), secret.as_bytes())),
        }
    }
}

/// The one embedded page each calling page holds, by the caller's nonce: a new embed replaces the last, so a page that
/// embeds as often as it likes holds one. It is outside the window's `SITES_PER_WINDOW`: a page being read goes on answering
/// whatever else is opened, and ends with the page that shows it (`end_grant`).
static EMBED_OF: RwLock<BTreeMap<String, String>> = RwLock::new(BTreeMap::new());

/// An ordinary grant (no reply scope, no shared right) for an already-confined page that the prefix page `caller` shows
/// in a frame, replacing that caller's last embed: the path its own origin resolves, `/<nonce>/<relative>`, so the frame
/// is served on the caller's origin locally and through a remote window's proxy alike. Every response of it is sandboxed
/// (`SANDBOX_HEADERS`), so the framed document has an opaque origin: it cannot read its
/// parent, and its POSTs carry `Origin: null`, which the page channel refuses. `None` when the caller's own grant has ended, or
/// with no CSPRNG; the last embed then stands.
pub(super) fn embed_grant_path(owner: u64, caller: &str, site: Site, relative: &str) -> Option<String> {
    let nonce = random_token()?;
    let mut roots = SITE_ROOTS.write().unwrap_or_else(|p| p.into_inner());
    if !roots.contains_key(caller) {
        return None;
    }
    if let Some(old) = EMBED_OF.write().unwrap_or_else(|p| p.into_inner()).insert(caller.to_string(), nonce.clone()) {
        roots.remove(&old);
    }
    roots.insert(nonce.clone(), (owner, Arc::new(Grant::framed(site, Framed::Page))));
    Some(embed_path(&nonce, relative))
}

fn embed_path(nonce: &str, relative: &str) -> String {
    format!("/{nonce}/{}", encode_url_path(relative))
}

/// Whether `shown` is the address of the embed the page `caller` holds, for this same file, and all that was served there still stands as
/// it did (`Grant::as_served`), so that the frame that shows it needs no other. May block, for less than a verb may take.
pub(super) fn shown_as_served(caller: &str, site: &Site, relative: &str, shown: &str) -> bool {
    let held = || EMBED_OF.read().unwrap_or_else(|p| p.into_inner()).get(caller).cloned();
    let Some(nonce) = held() else { return false };
    embed_path(&nonce, relative) == shown
        && root_for(&nonce).is_some_and(|(_, grant)| grant.site.same_folder(site) && grant.as_served(relative, Duration::from_secs(2)))
        && held() == Some(nonce)
}

/// The folders whose widgets a page shows, by that page's nonce: each with its grant's, the one asked for last at the end.
static ROOMS_OF: RwLock<BTreeMap<String, VecDeque<(PathBuf, String)>>> = RwLock::new(BTreeMap::new());

/// The most folders one page's frames hold a grant of; the one it asked for longest ago ends for the next.
const ROOMS: usize = 32;

/// The path, on the calling page's own origin, of the file `relative` of the session folder `root`: a widget's page or picture, with the
/// time of its last write, so that a page written again has another address and a frame of it is loaded again. One
/// grant serves all of a folder's, held while its page's own is and outside the window's eight. The path is confined as a question's
/// page is, and a file that cannot be opened is refused in words.
pub(super) fn widget_room_path(owner: u64, caller: &str, root: &Path, relative: &str) -> std::result::Result<String, String> {
    let site = Site::decision(root).ok_or("the session's folder cannot be opened")?;
    let (file, _) = resolve_and_open(&site, relative).map_err(|refusal| refusal.body)?;
    let written = file.metadata().and_then(|m| m.modified()).ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |at| at.as_millis());
    let path = |nonce: &str| format!("/{nonce}/{}?written={written}", encode_url_path(relative));
    let minted = random_token().ok_or(RNG_UNAVAILABLE)?;
    let mut roots = SITE_ROOTS.write().unwrap_or_else(|p| p.into_inner());
    if !roots.contains_key(caller) {
        return Err("the page's grant has ended".into());
    }
    let mut all = ROOMS_OF.write().unwrap_or_else(|p| p.into_inner());
    let rooms = all.entry(caller.to_string()).or_default();
    if let Some((folder, held)) = rooms.iter().position(|(folder, _)| *folder == site.content_root).and_then(|at| rooms.remove(at)) {
        if roots.get(&held).is_some_and(|(_, grant)| grant.site.same_folder(&site)) {
            rooms.push_back((folder, held.clone()));
            return Ok(path(&held));
        }
        roots.remove(&held);
    }
    while rooms.len() >= ROOMS {
        let (_, old) = rooms.pop_front().expect("past the bound");
        roots.remove(&old);
    }
    rooms.push_back((site.content_root.clone(), minted.clone()));
    roots.insert(minted.clone(), (owner, Arc::new(Grant::framed(site, Framed::Widgets))));
    Ok(path(&minted))
}

/// The headers of every response of a widgets' grant, asked for at `host` under `nonce`: the document has an opaque origin, as an
/// embed's has, and its policy names the grant's own address alone, so it loads the files of its folder, what it carries in itself, and
/// nothing else. It opens no window, sends no form and frames nothing.
fn room_headers(host: &str, nonce: &str) -> String {
    let own = format!("http://{host}/{nonce}/");
    format!(
        "Content-Security-Policy: sandbox allow-scripts; default-src 'none'; script-src {own} 'unsafe-inline' 'unsafe-eval' blob:; \
         style-src {own} 'unsafe-inline'; img-src {own} data: blob:; font-src {own} data:; media-src {own} data: blob:; \
         connect-src {own} data: blob:; worker-src blob:; form-action 'none'; base-uri 'none'; frame-ancestors http://{host}\r\n\
         Access-Control-Allow-Origin: *\r\n"
    )
}

/// Pass an already-confined page through the existing docs command/reply route, which arms remote proxies.
pub(super) fn page_grant_path(owner: u64, site: Site, relative: &str, workspace_id: String) -> Option<String> {
    let nonce = set_root_scoped(owner, site, relative, ReplyScope::Row { workspace_id }, false)?;
    Some(format!("sot-page:{nonce}/{}", encode_url_path(relative)))
}

/// Redeem only this window's live grant. No filesystem path is reinterpreted by docs.open. A page grant holds a reply
/// scope, so its page is on the rights listener.
pub(crate) fn granted_page_url(owner: u64, path: &str) -> std::result::Result<Option<String>, &'static str> {
    let Some(grant) = path.strip_prefix("sot-page:") else { return Ok(None) };
    let (nonce, relative) = grant.split_once('/').ok_or("invalid page grant")?;
    if !root_for(nonce).is_some_and(|(current, _)| current == owner) {
        return Err("this window's page grant has ended");
    }
    let port = bound_prefix_port(true).ok_or("the page server for a page with a reply scope or the shared right is not running")?;
    Ok(Some(format!("http://127.0.0.1:{port}/{nonce}/{relative}")))
}

/// Spawn the Option-B pool listeners: `POOL_SIZE` of them, each serving
/// whichever root `assign_pool_port` has bound to it (404 until one is). The
/// `pool_ports()` range is only a PREFERENCE (stable);
/// a range port that's taken (another user's daemon on a shared host — the
/// 2026-07-23 shared-host collision took the entire 1237-1240 range) falls back to
/// an OS-assigned ephemeral port instead of shrinking the pool. Everything
/// downstream already keys on the ACTUAL bound ports: `BOUND_POOL` is what
/// `assign_pool_port` picks from, what `docs.open` URLs advertise, and what
/// `pool_assigned_ports()` feeds the ADR-0035 proxy allowlist.
pub(crate) async fn spawn_pool(verbs: Arc<PageVerbs>) {
    // Mark spawned BEFORE the binds so that even if all fail (BOUND_POOL stays
    // empty), assign_pool_port yields no candidates rather than falling back
    // to the full range (codex r3).
    POOL_SPAWNED.store(true, std::sync::atomic::Ordering::SeqCst);
    for preferred in pool_ports() {
        let listener = match crate::pages::bind_page_listener(preferred) {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!(preferred, error = %e, "pool preferred port taken — falling back to an ephemeral port (multi-user host?)");
                match crate::pages::bind_page_listener(0) {
                    Ok(l) => l,
                    Err(e) => {
                        tracing::warn!(error = %e, "pool ephemeral bind failed — pool shrinks by one");
                        continue;
                    }
                }
            }
        };
        let port = match listener.local_addr() {
            Ok(a) => a.port(),
            Err(e) => {
                tracing::warn!(error = %e, "pool listener local_addr failed — pool shrinks by one");
                continue;
            }
        };
        tracing::info!(port, "root-relative site pool listening");
        BOUND_POOL
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .insert(port);
        let verbs = verbs.clone();
        tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "docs-pool", move |stream| {
            let verbs = verbs.clone();
            async move {
                if let Err(e) = handle_conn(stream, ServeMode::Pool(port), verbs).await {
                    tracing::debug!(error = %e, port, "pool-site conn ended");
                }
            }
        }));
    }
}

/// Minimal percent-decode for request-target paths (`%20` etc.). Good enough for
/// filesystem paths; not a general URL decoder.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The pool cookie's name for the pool listener at `port` on daemon host `host`. The browser's 127.0.0.1 cookies are
/// shared by every port and every daemon a window shows, and one browser can hold two sites at one pool port number
/// (two daemons' pools, reached through a remote window's page proxy at ports of its own; PAGE-PORT). So the name
/// identifies the listener: distinct for two daemons, the same across opens, so a reopen overwrites its own cookie and
/// the names stay bounded (at most one per pool port per daemon host). It takes no secret, so no open adds a name.
fn pool_cookie_name(host: &str, port: u16) -> String {
    if host.is_empty() {
        return format!("sot_pool_{port}");
    }
    let host: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    format!("sot_pool_{host}_{port}")
}

/// This daemon's host for `pool_cookie_name`, read once: `host_name()`, or empty when it fails (the name is then the
/// port's alone, as before PAGE-PORT).
fn pool_cookie_host() -> &'static str {
    static HOST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HOST.get_or_init(|| sot_platform::host::state_dir::host_name().unwrap_or_default())
}

/// Look up `name`'s value in a `Cookie:` header value (`name1=val1; name2=val2`).
/// Used by the pool-port auth check above.
fn cookie_value<'a>(cookie_hdr: &'a str, name: &str) -> Option<&'a str> {
    cookie_hdr.split(';').find_map(|kv| {
        let kv = kv.trim();
        kv.strip_prefix(name)?.strip_prefix('=')
    })
}

pub(crate) mod links;
use links::Site;
use links::resolve_and_open;

/// One accepted connection: its requests in turn (`read_request`), while each reply leaves it open.
async fn handle_conn(mut stream: TcpStream, mode: ServeMode, verbs: Arc<PageVerbs>) -> Result<()> {
    let mut buf = Vec::new();
    while let Some(request) = read_request(&mut stream, &mut buf).await? {
        if !serve_request(&mut stream, &mut buf, &request, mode, &verbs).await? {
            break;
        }
    }
    Ok(())
}

/// The 405 for a method other than GET, HEAD or POST. No preflight succeeds.
async fn refuse_method(stream: &mut TcpStream, method: &str) -> Result<bool> {
    write_simple(
        stream,
        method,
        "405 Method Not Allowed",
        "only GET/HEAD/POST",
        false,
    )
    .await
}

/// The headers of every sandboxed response. The sandbox leaves the document an opaque origin (never `allow-same-origin`,
/// `allow-top-navigation` or `allow-popups-to-escape-sandbox`), which is the whole boundary: what it posts carries
/// `Origin: null` and is refused. The other flags give back what a person's click expects (a download, a new tab, a form,
/// a dialog), and `Access-Control-Allow-Origin: *` lets the document read what the page server answers it (a `fetch`, a
/// module script, a font), which it could read as a plain page anyway. Storage, cookies and workers stay lost.
const SANDBOX_HEADERS: &str = "Content-Security-Policy: sandbox allow-scripts allow-downloads allow-popups allow-forms allow-modals\r\nAccess-Control-Allow-Origin: *\r\n";

/// What an embed's HTML document ends with: the page that frames it cannot scroll it, their origins being two, and asks it to
/// with a message, `{type: "sot-scroll", by: "line" | "page", dir: 1 | -1}`: a line of the document's own text, or half of what
/// shows, smoothly, messages less than 400 ms apart adding up.
///
/// It also tells the page around it where the reader is, 150 ms after a scroll's last step: `{type: "sot-place", near, by, top}`, the text of the
/// last heading whose top is at or above the frame's, at most 200 characters of it and `""` for none, the pixels from there to the frame's top, and the pixels
/// from the document's top. The same message posted back puts the reader there at once, in a page written anew too: at that heading, where several
/// have its text at the one nearest to `top`, and by `top` alone where none has. It goes to a page at the document's own address and to no other.
///
/// Only the frame's parent is heard, and a message of another shape is passed over. The bytes come after the document's own, so its text, its
/// doctype and its scripts are as they were; a document whose own content policy refuses the script is not scrolled so and tells no place.
const SCROLL_SCRIPT: &str = r#"<script>(() => {
let held = null, ended = 0;
const heads = () => [...document.querySelectorAll("h1,h2,h3,h4,h5,h6")].filter((h) => h.getClientRects().length)
  .map((h) => [h.textContent.trim().replace(/\s+/g, " ").slice(0, 200), h.getBoundingClientRect().top]).filter(([text]) => text);
const tell = () => {
  const [near, at] = heads().filter(([, at]) => at <= 1).at(-1) || ["", 0];
  parent.postMessage({ type: "sot-place", near, by: 0 - at, top: document.scrollingElement.scrollTop }, location.origin);
};
addEventListener("scroll", () => { clearTimeout(ended); ended = setTimeout(tell, 150); });
addEventListener("message", (e) => {
  const m = e.data, r = document.scrollingElement;
  if (e.source !== parent || !r || !m) return;
  if (m.type === "sot-place" && typeof m.near === "string" && m.near.length <= 200 && Number.isFinite(m.by) && Number.isFinite(m.top)) {
    const far = (top) => Math.abs(top - m.top), places = heads().filter(([text]) => text === m.near).map(([, at]) => r.scrollTop + at + m.by);
    held = null;
    r.scrollTo({ top: places.sort((a, b) => far(a) - far(b))[0] ?? m.top, behavior: "instant" });
    return;
  }
  if (m.type !== "sot-scroll" || ![1, -1].includes(m.dir) || !["line", "page"].includes(m.by)) return;
  const s = getComputedStyle(document.body || r), line = parseFloat(s.lineHeight) || (parseFloat(s.fontSize) || 16) * 1.5;
  const at = Date.now(), from = held && at - held.at < 400 ? held.top : r.scrollTop;
  const by = m.by === "line" ? line : Math.max(line, r.clientHeight / 2);
  const top = Math.max(0, Math.min(r.scrollHeight - r.clientHeight, from + m.dir * by));
  held = { top, at };
  r.scrollTo({ top, behavior: "smooth" });
});
})()</script>"#;

/// What a widget's page begins with, before any script of its own, so that none can keep it from its work or speak in its name: it tells the
/// page around it what a person does here through a port that no other script gets.
///
/// A message is heard from the page around it, or from itself, and from no other widget's page, each of which can reach every other through
/// that page. The keys are the page's by a person's press or Tab, and nobody asks after that. At a press the page takes them itself, before any
/// other script hears of it: one that cancels the press, works long at it or is dragged by touch would not get them from the engine, which finds
/// them there else and asks no second time. What is told is that they came, and how they went, by a Tab or by nothing a person did here. An
/// engine lets a script take them from another page; here a call that would (`guard`) takes none while the page has not got them: `focus()` is
/// kept for when they come, and the others find nothing that can have the focus, as the document and the element are `inert` for the call, by a
/// value of its own, so that what the page itself makes of `inert` meanwhile stays. A call that is not in the list takes them still, and what is
/// typed next goes to that page. Told besides are a press, a double click and that the document is left for another. An engine lets go of the box
/// that was typed in when another page gets the keys: it has them again as they come back.
const ROOM_SCRIPT: &str = r#"<script>(() => {
const { port1: port, port2: theirs } = new MessageChannel(), tell = port.postMessage.bind(port); let mine = false, tab = false, last = null;
const on = (names, hear) => { for (const name of names.split(" ")) addEventListener(name, (e) => { if (e.isTrusted) hear(e); }, true); };
parent.postMessage({ room: true }, "*", [theirs]);
on("message", (e) => { if (e.source !== parent && e.source !== window) e.stopImmediatePropagation(); });
const take = window.focus.bind(window); on("pointerdown", () => { mine = true; last = null; tell("press"); if (!document.hasFocus()) take(); });
on("focusout", (e) => { last = e.target; setTimeout(() => { if (mine) last = null; }); });
on("blur", (e) => { if (e.target === window) { mine = false; tell(tab ? "tab" : "gone"); } });
on("focus keydown", (e) => { if (!mine || e.target === window) { mine = true; tell("keys"); } tab = e.key === "Tab"; });
on("focus", (e) => { if (e.target !== window) return; if (document.activeElement === document.body) last?.focus({ preventScroll: true }); last = null; });
on("pagehide", () => tell("left")); addEventListener("dblclick", (e) => { if (e.isTrusted) tell("open"); });
const guard = (own, names) => { for (const name of names.split(" ")) { const real = own[name]; if (real) own[name] = function (...how) {
  if (mine || document.hasFocus()) return real.apply(this, how); if (name === "focus") { last = this; return; }
  const still = [document.documentElement, this].filter((e) => e.inert === false); for (const e of still) e.setAttribute("inert", "room");
  try { return real.apply(this, how); } finally { for (const e of still) if (e.getAttribute("inert") === "room") e.inert = false; } }; } };
guard(window, "focus"); for (const kind of [HTMLElement, SVGElement, MathMLElement]) guard(kind.prototype, "focus showPopover hidePopover togglePopover click");
guard(HTMLDialogElement.prototype, "show showModal close requestClose"); guard(HTMLFormElement.prototype, "reportValidity"); for (const kind of [HTMLInputElement, HTMLTextAreaElement, HTMLSelectElement]) guard(kind.prototype, "select reportValidity");
})()</script>"#;

/// The script a framed document is served with and the byte of the file it stands at: none for what is no HTML, nor for a page saved in
/// UTF-16, whose reader would show the script's bytes as text. The file is left at its start.
async fn script_of(framed: Framed, name: &str, file: &mut tokio::fs::File, ctype: &str) -> Result<(u64, &'static str)> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    if !ctype.starts_with("text/html") {
        return Ok((0, ""));
    }
    let mut head = Vec::new();
    // what cannot be read is refused where its length is asked (`serve_file`)
    let _ = file_wait(name, "read", (&mut *file).take(4096).read_to_end(&mut head)).await;
    file_wait(name, "seek", file.rewind()).await?;
    Ok(match framed {
        _ if head.starts_with(&[0xFF, 0xFE]) || head.starts_with(&[0xFE, 0xFF]) => (0, ""),
        Framed::Page => (u64::MAX, SCROLL_SCRIPT),
        Framed::Widgets => (after_doctype(&head) as u64, ROOM_SCRIPT),
    })
}

/// Where a script stands first in the HTML document that begins with `head`: after its doctype, which only comments may come before, or a
/// reader lays the document out as one that has none.
fn after_doctype(head: &[u8]) -> usize {
    let first = if head.starts_with(b"\xEF\xBB\xBF") { 3 } else { 0 };
    let mut at = first;
    loop {
        at += head[at..].iter().take_while(|b| b.is_ascii_whitespace()).count();
        let rest = &head[at..];
        let (doctype, comment) = (rest.get(..9).is_some_and(|word| word.eq_ignore_ascii_case(b"<!doctype")), rest.starts_with(b"<!--"));
        let end: &[u8] = if comment { b"-->" } else { b">" };
        let Some(len) = rest.windows(end.len()).position(|bytes| bytes == end).map(|n| n + end.len()) else { return first };
        at += len;
        if doctype {
            return at;
        }
        if !comment && !rest.starts_with(b"<?") {
            return first;
        }
    }
}

/// One request, from its target to its reply. Returns whether the connection stays open.
async fn serve_request(stream: &mut TcpStream, buf: &mut Vec<u8>, request: &Request, mode: ServeMode, verbs: &PageVerbs) -> Result<bool> {
    let (method, target, keep) = (request.method.as_str(), request.target.as_str(), request.keep);
    // Every page listener answers a request whose Host is the literal loopback address and no other, before any nonce,
    // secret or token is looked up (`refuse_other_host`).
    if let Some(keep) = refuse_other_host(stream, request).await? {
        return Ok(keep);
    }
    if method != "GET" && method != "HEAD" && method != "POST" {
        return refuse_method(stream, method).await;
    }

    // Strip any query string / fragment, then resolve per serving mode
    // (ADR 0029): Prefix splits off the leading `/<nonce>/` segment to pick
    // its owner's root; a Pool port serves its assigned root whole, so
    // root-relative links resolve on that origin. `set_cookie`, if `Some`, is
    // a `Set-Cookie` header value the eventual 200 response must include.
    let raw_path = target.split(|c| c == '?' || c == '#').next().unwrap_or("");
    let (capability, grant, rest, set_cookie) = match mode {
        ServeMode::Pool(port) => {
            let Some((owner, grant, secret)) = pool_entry_for(port) else {
                return write_simple(
                    stream,
                    method,
                    "404 Not Found",
                    "no site assigned to this port (the daemon restarted or forgot the window that opened it)",
                    keep && method != "POST",
                )
                .await;
            };
            // Auth (security review): this port has no auth of its own, and
            // root-relative asset links can't ride a path-prefix nonce the
            // way the shared `:1236` server does (a root-relative site needs
            // the WHOLE path space). So the per-open secret `docs.open` put
            // in the URL's query string authenticates the first file request; that
            // response sets an HttpOnly cookie named for this pool listener
            // (`pool_cookie_name`) so every later same-page
            // asset fetch — which can't carry a query string — authenticates
            // via the cookie instead. A request that carries a `secret`
            // parameter is decided by it alone (the first one, when repeated,
            // and an empty one is refused; its key is matched after
            // percent-decoding and in any case, and a key with no `=` is
            // present and empty): a stale entry URL must not ride the port's
            // new cookie (#38). The cookie decides only a request with none.
            // Cookies remain sufficient for files. A POST must present the
            // per-open query secret itself: another document on this port can
            // replace the browser's cookie while an old tab remains alive.
            let cookie_name = pool_cookie_name(pool_cookie_host(), port);
            let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
            let query_secret = query.split('&').find_map(|kv| {
                let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
                percent_decode(k)
                    .eq_ignore_ascii_case("secret")
                    .then_some(v)
            });
            let cookie_ok = || {
                request
                    .cookie
                    .as_deref()
                    .and_then(|c| cookie_value(c, &cookie_name))
                    .map(|v| ct_eq(v.as_bytes(), secret.as_bytes()))
                    .unwrap_or(false)
            };
            let (ok, by_query) = match query_secret {
                Some(v) => (ct_eq(v.as_bytes(), secret.as_bytes()), true),
                None => (method != "POST" && cookie_ok(), false),
            };
            if !ok {
                if method == "POST" {
                    return verbs::refuse(stream, "403 Forbidden", "forbidden", "missing or invalid site secret", false).await;
                }
                return write_simple(
                    stream,
                    method,
                    "403 Forbidden",
                    "missing or invalid site secret",
                    keep,
                )
                .await;
            }
            // A slow verb from an earlier grant must not replace a newer document's cookie when it finishes.
            let set_cookie =
                (by_query && method != "POST").then(|| format!("{cookie_name}={secret}; HttpOnly; SameSite=Strict; Path=/"));
            let presented = query_secret.unwrap_or("").to_string();
            (Capability::Pool { owner, port, secret: presented }, grant, raw_path.trim_start_matches('/').to_string(), set_cookie)
        }
        ServeMode::Prefix | ServeMode::Rights => {
            let trimmed = raw_path.trim_start_matches('/');
            let (token, rest) = match trimmed.split_once('/') {
                Some((t, r)) => (t, r),
                None => (trimmed, ""),
            };
            // A grant is found on its own listener alone, so a page on the other cannot reach it by its nonce.
            let Some((owner, grant)) = root_for(token).filter(|(_, grant)| grant.serves_on(matches!(mode, ServeMode::Rights))) else {
                // Either a stale/disconnected nonce, or a root-relative asset
                // (`/assets/…`) that landed here — `docs.open` routes sites
                // with root-relative links to the pool instead, so this is
                // belt-and-suspenders for that case too.
                return write_simple(
                    stream,
                    method,
                    "404 Not Found",
                    "no site open for this link (it was evicted, the daemon restarted or forgot the window \
                     that opened it, a `../` link on the page climbs above the top of the site, or this site \
                     uses root-relative links and should open via a pool port)",
                    keep && method != "POST",
                )
                .await;
            };
            (Capability::Prefix { owner, nonce: token.into() }, grant, rest.to_string(), None)
        }
    };

    let decoded = percent_decode(&rest);
    // Both rights belong to the entry document alone; a document served sandboxed has neither.
    let served = grant.serve_at(&decoded);
    let sandboxed = served.is_none();
    let (scope, shared) = served.unwrap_or((ReplyScope::None, false));
    if method == "POST" {
        return verbs.serve(stream, buf, request, &capability, &scope, shared, set_cookie.as_deref()).await;
    }

    // Percent-decode the per-root path and resolve it. `Grant::open` does
    // blocking filesystem work (a stalled share must not stall the runtime).
    let name = format!("{}/{decoded}", grant.site.url_root.display());
    let opened = {
        let (grant, decoded) = (grant.clone(), decoded.clone());
        file_wait(&name, "open", tokio::task::spawn_blocking(move || grant.open(&decoded))).await?
    };
    let (file, resolved) = match opened {
        Ok(f) => f,
        Err(r) => return write_simple(stream, method, r.status, &r.body, keep).await,
    };

    // no-cache so a rebuilt site is picked up without a hard browser refresh.
    let mut extra = String::from("Cache-Control: no-cache\r\n");
    match (grant.is_framed(), &capability, &request.host) {
        (Some(Framed::Widgets), Capability::Prefix { nonce, .. }, Some(host)) => extra.push_str(&room_headers(host, nonce)),
        _ if sandboxed => extra.push_str(SANDBOX_HEADERS),
        _ => {}
    }
    if let Some(cookie) = &set_cookie {
        extra.push_str(&format!("Set-Cookie: {cookie}\r\n"));
    }
    let (mut file, ctype) = (tokio::fs::File::from_std(file), content_type(&resolved));
    let script = match grant.is_framed() {
        Some(framed) => script_of(framed, &name, &mut file, ctype).await?,
        None => (0, ""),
    };
    serve_file(stream, request, &name, file, ctype, &extra, script).await
}

#[cfg(test)]
mod pool_auth_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod verbs_tests;
