// clients.rs — backend awareness of connected frontends.
//
// One Ship of Tools backend serves many concurrent frontends (ADR 0010/0013:
// "multiple frontends can attach to the same backend simultaneously").
// The wire path already supported this — every accepted stream gets its
// own connection task and all event buses fan out via `broadcast` — but
// nothing on the backend *knew* how many clients were attached. This
// registry closes that gap for the device-roaming case (same user moving
// between desktop and laptop, both pointed at one backend's workspaces).
//
// Each live connection registers itself on `hello` (when its `client_id`
// is first known) and holds a `ClientGuard` for the connection's
// lifetime; the guard deregisters on drop, so every disconnect path —
// clean EOF, transport error, task panic — is covered without an explicit
// teardown call. Registration is keyed by a per-connection serial, not by
// `client_id`, so a machine that reconnects (same `client_id`, new socket)
// is a distinct entry until its old connection task winds down. What a window
// carries across its connections (the REPL runs it numbered, its presence and
// the pages it opened) is kept by window, not by connection (`clients_window.rs`).
//
// The registry is intentionally minimal: a count + a roster for logging
// and the `clients_connected` field in `HelloRes`. Write policy (single-
// writer lock, follower mode) is deliberately *not* built here — for the
// roaming use case both connections are the same user and optimistic
// concurrency on file/concept writes already prevents lost writes.
//
// "Active frontend" (2026-09-08 review rework of the same-day design):
// which connection is `fe.presence`'s most recent recipient, resolved by
// SERIAL (never a bare handle string — two connections can share one,
// e.g. a stale reconnect) with monotonic sub-second stamps so concurrent
// touches order correctly. See `touch_person_input` and
// `snapshot_with_active`.

use anyhow::Context;
use anyhow::Result;
use serde_json::json;
use sot_protocol::op;
use sot_protocol::FeCommandEvt;
use sot_protocol::FeCommandSendReq;
use sot_protocol::FeCommandSendRes;
use sot_protocol::Frame;
use tokio::sync::broadcast;

use sot_protocol::reply::HandlerOutput;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The "active frontend" window: a `last_person_input_at` stamp older than
/// this no longer counts as "a person is here" for `snapshot_with_active`
/// below. Five minutes — long enough that a person reading a preview
/// without touching a key doesn't get silently demoted, short enough that
/// a box the owner walked away from stops absorbing untargeted commands.
const ACTIVE_WINDOW: Duration = Duration::from_secs(5 * 60);

/// One connected frontend, as the backend sees it. `app_version`/`protocol`
/// (ADR 0030 §8 decision 31b) are what `version.query` reports per client —
/// sourced from the hello this connection already sent, never a new probe.
#[derive(Clone, Debug)]
pub struct ClientInfo {
    /// This connection's own registration serial (mirrors the `by_conn`
    /// map key onto the value itself) — carried here so a caller holding
    /// only a `ClientInfo` from a `ClientsSnapshot` can still compare it
    /// against `ClientsSnapshot::active()`'s serial without a second
    /// registry lookup.
    pub serial: u64,
    /// The frontend-supplied, reconnect-stable id (per ADR 0010).
    pub client_id: String,
    /// This client's `HelloReq::app_version`, captured at registration
    /// (first hello on this connection — a later reconnect hello on the
    /// SAME connection keeps the original `register` call).
    pub app_version: String,
    /// This client's `HelloReq::protocol`, same capture timing as
    /// `app_version`.
    pub protocol: u32,
    /// This connection's declared `HelloReq::host` (ADR 0046 decision 1) —
    /// read from the peer's own declaration, never recomputed. `None` for
    /// a pre-this-field peer. Display/log surface only.
    pub host: Option<String>,
    /// This connection's declared `HelloReq::role`: `"fe"` a frontend,
    /// `"bridge"` a session's listener loop, `"cli"` a one-shot shell
    /// call, `"agent"` a one-shot in-session call. Only `"fe"` rows are
    /// ever selected as the active frontend or counted as a directed
    /// command's audience.
    pub role: String,
    /// This connection's declared `HelloReq::instance` (ADR 0046 decision
    /// 1) — opaque per-process discriminator, `None` for a role with no
    /// notion of instance or a pre-this-field peer. Display/log only.
    pub instance: Option<String>,
    /// This connection's declared `HelloReq::name`: `fe@<host>` for a
    /// frontend (the address `--fe <host>` scopes a command to), a
    /// bridge/cli/agent's own sot-comm handle otherwise. `None` for a
    /// role that declared nothing — such a frontend can never be
    /// SELECTED as the active frontend (`snapshot_with_active`), though a
    /// genuine broadcast still reaches it like every other connection.
    pub name: Option<String>,
    /// Monotonic instant of the most recent `fe.presence` this connection's
    /// window sent (2026-09-08 review rework; a redial keeps it,
    /// `clients_window.rs`) — `None` until the first one.
    /// `Instant`, not wall-clock time: sub-second precision so two
    /// touches close together still order correctly, and immune to clock
    /// adjustment. This is the ONLY thing that sets this field — no other
    /// op stamps it (an earlier design inferred presence from ordinary
    /// navigation/typing ops; every one of them turned out to have an
    /// automated producer too, so it was deleted).
    pub last_person_input_at: Option<Instant>,
    /// This connection's most recent `fe.sessions` declaration
    /// (session-listing brief decision 2) — the box-wide row list a
    /// frontend's own daemon owns, re-sent edge-driven whenever that list
    /// or any row's state changes. Lives HERE, on the connection, never on
    /// disk: drop the connection and the declaration is gone in the same
    /// breath, no expiry logic needed. `None` until the first `fe.sessions`
    /// arrives (or forever, for a peer that never sends one) — distinct
    /// from `Some(vec![])`, a box that HAS declared and has nothing to
    /// report right now. See `Clients::declare_sessions`.
    pub sessions: Option<Vec<sot_protocol::DeclaredSession>>,
    /// This connection's most recent `fe.shown` report and when it arrived (`clients_shown.rs`): what its window shows
    /// of this daemon. Lives on the connection and ends with it, as `sessions` does; `None` until the first one.
    pub shown: Option<Arc<(sot_protocol::ops::FeShownReq, Instant)>>,
    /// The sessions with widgets of the other computers this window is connected to, as it last told them (`fe.widgets`,
    /// `clients_shown.rs`), for the Widgets page this daemon serves it. Lives on the connection and ends with it.
    pub widgets: Vec<sot_protocol::SessionWidgets>,
}

/// The handle of the window a hello declaring `role` and `name` speaks for: a frontend (`"fe"`) that named itself. The
/// role is the client's own declaration (only the account is authenticated), so this is a protocol check, not a
/// security boundary.
pub fn window_name<'a>(role: &str, name: Option<&'a str>) -> Option<&'a str> {
    if role == "fe" { name.filter(|n| !n.is_empty()) } else { None }
}

impl ClientInfo {
    /// This connection's window handle, or `None` when it is not a window's ([`window_name`]).
    pub fn window_handle(&self) -> Option<&str> {
        window_name(&self.role, self.name.as_deref())
    }
}

/// A hello refused because its declared host said hello to this daemon first as another OS account: two accounts
/// on one computer that share this daemon's hub account would otherwise receive each other's mail (ADR 0049
/// `## User isolation`). Names the host only, never an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsUserConflict {
    pub host: String,
}

#[derive(Default)]
struct Inner {
    /// Keyed by per-connection serial (NOT client_id) so two live
    /// connections from the same machine are distinct entries.
    by_conn: HashMap<u64, ClientInfo>,
    /// Session-listing brief decision 2, final (no-heartbeat) form: box
    /// identity (a declared hello `name`, e.g. `fe@<host>`) → the
    /// `Instant` its connection closed or was reaped — written ONLY for
    /// a connection whose `sessions` was `Some(_)` (it had declared at
    /// least once; see `ClientGuard::drop`), cleared the moment that
    /// same identity declares again (`declare_sessions`). This is the
    /// ONLY thing retained past a disconnect — the sessions themselves
    /// leave with the connection, same as always. In memory only, empty
    /// again on every daemon restart (accepted limit — see `uptime`,
    /// which is what makes that limit visible rather than silent).
    disconnected: HashMap<String, Instant>,
    /// Declared host -> the first OS account that said hello for it, live or long gone. In memory only, empty again
    /// on every daemon restart.
    hosts: HashMap<String, String>,
    /// Each window's state across its connections, live and away (`clients_window.rs`). In memory only.
    windows: HashMap<window::WindowKey, window::Window>,
}

/// The next connection serial: one counter for the process, so a serial is never reused while it runs, whatever the
/// number of rosters (a daemon builds one; tests build many). `agents::selection` keys its setter map by it.
static NEXT_SERIAL: AtomicU64 = AtomicU64::new(1);

/// Shared, cheaply-cloneable handle to the connected-client roster.
#[derive(Clone)]
pub struct Clients {
    inner: Arc<Mutex<Inner>>,
    /// This daemon PROCESS's own start time — session-listing brief: the
    /// header line names how far back the `disconnected` map's memory
    /// reaches ("this daemon, up 3h"), so a restart's forgetting is
    /// visible rather than read as "no sessions". `Clients::new()` is
    /// called once per daemon process, so this is set once, at boot.
    started_at: Instant,
}

impl Clients {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner::default())),
            started_at: Instant::now(),
        }
    }

    /// How long this daemon process has been up — the session-listing
    /// brief's header value, and nothing else: no other decision reads
    /// this.
    pub fn uptime(&self) -> Duration {
        Instant::now().saturating_duration_since(self.started_at)
    }

    /// Admits `host`'s hello as `os_user`, or refuses it: the first account to say hello for a host is remembered
    /// and served; a hello for the host as any other account is refused, until the daemon restarts. A refusal
    /// changes nothing, so one stray hello never locks out the account that holds the host. The check and the
    /// record are one step under the roster's lock, so two accounts connecting at the same instant cannot both pass.
    pub fn admit_account(&self, host: &str, os_user: &str) -> Result<(), OsUserConflict> {
        let mut g = self.inner.lock().unwrap();
        match g.hosts.get(host) {
            None => {
                g.hosts.insert(host.to_string(), os_user.to_string());
                Ok(())
            }
            Some(first) if first == os_user => Ok(()),
            Some(_) => Err(OsUserConflict { host: host.to_string() }),
        }
    }

    /// Register a connection. Returns a guard that deregisters on drop —
    /// hold it for the connection's lifetime. Logs the new live count and
    /// the distinct `client_id`s currently attached.
    pub fn register(
        &self,
        client_id: impl Into<String>,
        app_version: impl Into<String>,
        protocol: u32,
        role: String,
        host: Option<String>,
        instance: Option<String>,
        name: Option<String>,
    ) -> ClientGuard {
        let serial = NEXT_SERIAL.fetch_add(1, Ordering::Relaxed);
        let mut info = ClientInfo {
            serial,
            client_id: client_id.into(),
            app_version: app_version.into(),
            protocol,
            role,
            host,
            instance,
            name,
            last_person_input_at: None,
            sessions: None,
            shown: None,
            widgets: Vec::new(),
        };
        let (count, roster, (numbers, sites)) = {
            let mut g = self.inner.lock().unwrap();
            let arrived = g.arrive(&mut info);
            g.by_conn.insert(serial, info.clone());
            (g.by_conn.len(), distinct_client_ids(&g.by_conn), arrived)
        };
        tracing::info!(
            client_id = %info.client_id,
            name = ?info.name,
            role = %info.role,
            host = ?info.host,
            instance = ?info.instance,
            connections = count,
            distinct_clients = %roster,
            "frontend connected"
        );
        ClientGuard {
            inner: self.inner.clone(),
            serial,
            client_id: info.client_id,
            numbers,
            sites,
            selection: crate::agents::selection::Setter::new(serial),
        }
    }

    /// Number of live connections (not distinct clients — a reconnecting
    /// machine can briefly count twice until its old task winds down).
    pub fn count(&self) -> usize {
        self.inner.lock().unwrap().by_conn.len()
    }

    /// Whether a window is connected ([`ClientInfo::window_handle`]).
    pub fn has_window(&self) -> bool {
        self.inner.lock().unwrap().by_conn.values().any(|client| client.window_handle().is_some())
    }

    /// Stamp `last_person_input_at = now` for the connection at `serial` and
    /// its window — the ONLY thing that should call this is the `fe.presence`
    /// handler (2026-09-08 review rework, design point A). A no-op if `serial`
    /// isn't registered (already disconnected, or `hello` hasn't landed
    /// yet).
    pub fn touch_person_input(&self, serial: u64) {
        let now = Instant::now();
        self.inner.lock().unwrap().report(serial, now);
    }

    /// Store the connection at `serial`'s latest `fe.sessions` declaration
    /// (session-listing brief decision 2). Lives on the connection, same
    /// lifetime as `last_person_input_at` — dropping the connection drops
    /// this too, which IS the "dropped connection / stale declaration"
    /// rule: no expiry, no reconciliation, nothing to go stale. A no-op if
    /// `serial` isn't registered (already disconnected, or `hello` hasn't
    /// landed yet), mirroring `touch_person_input`.
    pub fn declare_sessions(&self, serial: u64, sessions: Vec<sot_protocol::DeclaredSession>) {
        let mut g = self.inner.lock().unwrap();
        let name = match g.by_conn.get_mut(&serial) {
            Some(info) => {
                info.sessions = Some(sessions);
                info.name.clone()
            }
            None => return,
        };
        // A box that just declared again is, by definition, not missing
        // — clear whatever "not connected since" entry it left behind
        // last time it dropped (borrow of `by_conn` above must end
        // first: `disconnected` is a sibling field, not the same one).
        if let Some(name) = name {
            g.disconnected.remove(&name);
        }
    }

    /// Stores `req` as `serial`'s connection's report of what its window shows, replacing its earlier one. Lives on the
    /// connection like `declare_sessions`'s, so the connection's end takes it. A no-op if `serial` isn't registered.
    pub fn declare_shown(&self, serial: u64, req: sot_protocol::ops::FeShownReq) {
        if let Some(info) = self.inner.lock().unwrap().by_conn.get_mut(&serial) {
            info.shown = Some(Arc::new((req, Instant::now())));
        }
    }

    /// Stores the other computers' sessions with widgets that `serial`'s connection told, in place of its last, as `declare_shown` does.
    pub fn declare_widgets(&self, serial: u64, sessions: Vec<sot_protocol::SessionWidgets>) {
        if let Some(info) = self.inner.lock().unwrap().by_conn.get_mut(&serial) {
            info.widgets = sessions;
        }
    }

    /// What the window that owns the page of `owner` last told by [`Self::declare_widgets`]: a page is of one window, which alone can go
    /// to those sessions.
    pub fn declared_widgets(&self, owner: u64) -> Vec<sot_protocol::SessionWidgets> {
        let Some(window) = self.window_connection(owner) else { return Vec::new() };
        self.inner.lock().unwrap().by_conn.get(&window.serial).map(|info| info.widgets.clone()).unwrap_or_default()
    }

    /// Every session a connected window has declared, with that window's computer: what this daemon knows of rows
    /// whose registry it does not read. A dropped connection takes its sessions with it, so a computer asleep shows
    /// none. A declarer that named no computer cannot be attributed and is left out.
    pub fn declared_sessions(&self) -> Vec<(String, sot_protocol::DeclaredSession)> {
        let g = self.inner.lock().unwrap();
        g.by_conn.values()
            .filter_map(|c| Some((c.host.as_ref()?, c.sessions.as_ref()?)))
            .flat_map(|(host, sessions)| sessions.iter().map(move |s| (host.clone(), s.clone())))
            .collect()
    }

    /// This connection's declared hello `name`, read with its own lock
    /// acquisition — `handle_fe_sessions` checks this BEFORE calling
    /// `declare_sessions`, because an unnamed declarer cannot be
    /// attributed to a box (session-listing brief): refused, not
    /// stored. `None` for an unregistered serial too, same "nothing to
    /// report" convention as every other not-found case here.
    pub fn name_for(&self, serial: u64) -> Option<String> {
        self.inner.lock().unwrap().by_conn.get(&serial).and_then(|c| c.name.clone())
    }

    /// Every box identity this daemon currently has a "not connected
    /// since" entry for for, each paired with how long ago (computed
    /// from the SAME `now` the caller passes, so a `version.query` that
    /// reads this alongside `snapshot_with_active` never disagrees with
    /// itself about what "now" meant). Session-listing brief decision
    /// 2/amendment 2 — the only state retained past a disconnect.
    pub fn disconnected_since(&self, now: Instant) -> Vec<(String, Duration)> {
        self.inner
            .lock()
            .unwrap()
            .disconnected
            .iter()
            .map(|(identity, at)| (identity.clone(), now.saturating_duration_since(*at)))
            .collect()
    }

    /// One consistent read of the registry: every connection (the
    /// `version.query` roster) PLUS the active frontend, resolved from the
    /// SAME lock acquisition and the SAME `Instant::now()` — so the roster
    /// and "who's active" can never disagree about what "now" meant
    /// (2026-09-08 review, finding 6). Call this once per request that
    /// needs either piece, never `clients()`-then-`active()` as two
    /// separate reads.
    pub fn snapshot_with_active(&self) -> ClientsSnapshot {
        let now = Instant::now();
        let inner = self.inner.lock().unwrap();
        let clients: Vec<ClientInfo> = inner.by_conn.values().cloned().collect();
        let away = inner.latest_away();
        drop(inner);
        let active = Self::resolve_active(&clients, now);
        ClientsSnapshot { clients, active, away }
    }

    /// Pure resolution: the `"fe"`-role, named connection with the most
    /// recent `last_person_input_at` within `ACTIVE_WINDOW` of `now`. A
    /// bridge/cli/agent's `name` never qualifies. Ties resolve to the
    /// LATER-REGISTERED connection — `serial` is monotonically increasing,
    /// so ordering by `(instant, serial)` picks it automatically on an
    /// exact `Instant` tie — without a separate tie-break rule. Factored
    /// out of `snapshot_with_active` (which always passes real
    /// `Instant::now()`) so tests can inject an exact `now` instead of
    /// racing the wall clock for boundary/ordering cases.
    fn resolve_active(clients: &[ClientInfo], now: Instant) -> Option<ActiveFrontend> {
        clients
            .iter()
            .filter_map(|c| {
                if c.role != "fe" {
                    return None;
                }
                let handle = c.name.as_ref()?;
                let at = c.last_person_input_at?;
                (now.saturating_duration_since(at) <= ACTIVE_WINDOW).then_some((at, c.serial, handle))
            })
            .max_by_key(|(at, serial, _)| (*at, *serial))
            .map(|(_, serial, handle)| ActiveFrontend {
                serial,
                handle: handle.clone(),
            })
    }
}

impl Default for Clients {
    fn default() -> Self {
        Self::new()
    }
}

/// The connection an untargeted `fe.command.send` resolves to: identified
/// by SERIAL (the only reliable identity — see the module doc), with its
/// declared `name` carried along for the wire's `target` field and for
/// `sot-fe version`'s display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveFrontend {
    pub serial: u64,
    pub handle: String,
}

/// One consistent snapshot of the client registry — see
/// `Clients::snapshot_with_active`.
pub struct ClientsSnapshot {
    pub clients: Vec<ClientInfo>,
    active: Option<ActiveFrontend>,
    /// The window with no live connection a person used most recently, its host and when (`clients_window.rs`):
    /// `in_use` ranks it with the live windows.
    away: Option<(String, Instant)>,
}

impl ClientsSnapshot {
    /// The active frontend this snapshot resolved, if any.
    pub fn active(&self) -> Option<&ActiveFrontend> {
        self.active.as_ref()
    }

    /// Is `serial` the active frontend in this snapshot? Roster rows use
    /// this (never a handle comparison) so a duplicate-handle connection
    /// that ISN'T the winner is never marked active alongside it.
    pub fn is_active_serial(&self, serial: u64) -> bool {
        self.active.as_ref().is_some_and(|a| a.serial == serial)
    }
}

/// Deregisters its connection when dropped. One per connection task.
pub struct ClientGuard {
    inner: Arc<Mutex<Inner>>,
    serial: u64,
    client_id: String,
    /// The REPL runs this connection's window numbered itself (`clients_window.rs`).
    numbers: crate::sidecars::repl::numbers::CallerNumbers,
    /// The owner of the pages this connection opens (`site_owner`).
    sites: u64,
    /// This connection as the setter of rows' selections, ended by this guard's drop.
    selection: crate::agents::selection::Setter,
}

impl ClientGuard {
    /// What this connection's every `selection.set` publishes as; nothing publishes as it after the guard's drop.
    pub(crate) fn selection(&self) -> crate::agents::selection::Setter {
        self.selection.clone()
    }

    /// This connection's per-connection serial, its key in the roster.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// The owner of the pages this connection opens (`docs.open`'s sites, ADR 0029): its window's, shared by each
    /// connection of the window, a redial's included (`clients_window.rs`); a connection of no window owns its own.
    pub fn site_owner(&self) -> u64 {
        self.sites
    }

    /// This connection's own `hello` `client_id` — ADR 0042 amendment
    /// (2026-09-07): `pty.input`'s default `controller_id` when the request
    /// carries no explicit `origin`. Attribution, not authentication — the
    /// same trust level `client_id` has always carried.
    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    /// The REPL runs this connection's window numbered itself: shared by each connection of the window, a redial's
    /// included (`clients_window.rs`); a connection of no window has its own.
    pub fn numbers(&self) -> crate::sidecars::repl::numbers::CallerNumbers {
        self.numbers.clone()
    }
}

impl Drop for ClientGuard {
    fn drop(&mut self) {
        let (count, roster, ended) = {
            let mut g = self.inner.lock().unwrap();
            let departed = g.by_conn.remove(&self.serial);
            let mut ended = None;
            // Session-listing brief decision 2 (final, no-heartbeat
            // form): a box goes into `disconnected` ONLY if it had
            // declared at least once (`sessions: Some(_)`) — a
            // connection that never sent `fe.sessions` (a bridge/cli/
            // agent, or an old frontend) has nothing to be missed FOR,
            // so it leaves no trace here, exactly as before this
            // feature existed. `remove` above already ended the
            // `by_conn` borrow, so touching `disconnected` next is a
            // second, disjoint mutation of `g`, not a re-borrow.
            if let Some(info) = departed {
                ended = g.leave(&info);
                if info.sessions.is_some() {
                    if let Some(name) = info.name {
                        if !name.is_empty() {
                            g.disconnected.insert(name, Instant::now());
                        }
                    }
                }
            }
            (g.by_conn.len(), distinct_client_ids(&g.by_conn), ended)
        };
        // The pages that end with this departure (ADR 0029): a connection of no window's own, or those of a window the
        // roster forgot. Reaped after the roster's lock is released: `assign_pool_port` takes it under the pool's.
        if let Some(owner) = ended {
            crate::pages::site::remove_root(owner);
        }
        self.selection.end();
        tracing::info!(
            client_id = %self.client_id,
            connections = count,
            distinct_clients = %roster,
            "frontend disconnected"
        );
    }
}

fn distinct_client_ids(by_conn: &HashMap<u64, ClientInfo>) -> String {
    let mut ids: Vec<&str> = by_conn.values().map(|c| c.client_id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.join(",")
}

/// `version.query` (ADR 0030 §8 decision 31b, ADR 0043 decision 31): pure
/// in-memory, no fan-out, no supervisor probe — this daemon's own version
/// triple plus the roster of currently-attached frontends, sourced from
/// their hellos. Never fails: an empty `clients` list from a daemon with
/// zero OTHER attached frontends is a legitimate answer, not an error.
///
/// Each row also carries the connection's declared `host`/`role`/`instance`/
/// `name` (ADR 0046 decision 1) plus `active`: ONE `snapshot_with_active()`
/// call supplies both the roster and the winner from the same lock + the
/// same `now` (2026-09-08 review, finding 6 — two separate reads could
/// disagree under concurrent `fe.presence` traffic), and `active` is set by
/// comparing SERIALS, never handles, so a duplicate-handle connection that
/// isn't the winner is never marked active alongside it (finding 5).
///
/// Topology plan §B "on-demand re-read": this call also re-reads this
/// daemon's `hosts.toml` (`TopologyStore::refresh`) so `hosts_toml_hash`
/// is never stale by more than one hand edit, and — same as `topology.set`
/// — broadcasts `topology.changed` if that re-read picked up a change
/// nothing else had already announced. Never a file watcher (the file can
/// be on a network filesystem); this op and `topology.*` are the only
/// re-read triggers.
///
/// It also reads the armed update from disk again (`Status::reconcile`, bounded) before it answers, so the `update`
/// it carries is true of the disk now.
pub async fn handle_version_query(
    req_id: u64,
    clients: &crate::clients::Clients,
    topology: &crate::topology::store::TopologyStore,
    topo_tx: &broadcast::Sender<crate::topology::store::TopologyChanged>,
    update: &crate::update::Status,
    links: &crate::comm::mail::links::Links,
) -> Result<HandlerOutput> {
    let read = update.reconcile().await;
    let state = sot_protocol::UpdateState { unread: !read, ..update.state() };
    let refreshed = topology.refresh();
    if refreshed.changed {
        let _ = topo_tx.send(crate::topology::store::TopologyChanged {
            hash: refreshed.hash.clone().unwrap_or_default(),
        });
    }
    let daemon = sot_protocol::DaemonVersion {
        app_version: sot_protocol::app_version(),
        protocol: sot_protocol::PROTOCOL_VERSION,
        lane_build: String::new(),
        host: crate::rows::store::declared_host(),
        hosts_toml_hash: refreshed.hash.unwrap_or_default(),
        uptime_s: clients.uptime().as_secs(),
        update_line: state.line(),
        update: Some(state),
        // On the hub, the computers `hosts.toml` declares that should hold a link and hold none; anywhere, this
        // daemon's own link when it is down.
        hub_link: links.state(&crate::comm::mail::hub_link::unlinked(&crate::comm::Env::process(), &links.hosts())),
    };
    let snap = clients.snapshot_with_active();
    let client_rows = snap
        .clients
        .iter()
        .map(|c| sot_protocol::ClientVersion {
            client_id: c.client_id.clone(),
            app_version: c.app_version.clone(),
            protocol: c.protocol,
            host: c.host.clone(),
            role: c.role.clone(),
            instance: c.instance.clone(),
            name: c.name.clone(),
            active: snap.is_active_serial(c.serial),
            sessions: c.sessions.clone(),
        })
        .collect();
    // Session-listing brief decision 2 / amendment 2: every box whose
    // connection has since closed or been reaped, read at the SAME
    // convention `Instant::now()` — `disconnected` lives outside
    // `by_conn`, so this needs its own read regardless of `snap` above.
    // Review blocker 1: `name` identifies a BOX, not a process (a second
    // frontend on the same box exiting still leaves that box's `name`
    // attached elsewhere), so an identity ALSO held by a still-connected
    // row right now must not be reported disconnected — filtered against
    // THIS SAME `snap`, never a second registry read.
    let disconnected = clients
        .disconnected_since(std::time::Instant::now())
        .into_iter()
        .filter(|(identity, _)| !snap.clients.iter().any(|c| c.name.as_deref() == Some(identity.as_str())))
        .map(|(identity, age)| sot_protocol::DisconnectedBox {
            identity,
            since_s: age.as_secs(),
        })
        .collect();
    let res = sot_protocol::VersionQueryRes {
        daemon,
        clients: client_rows,
        disconnected,
    };
    Ok(vec![(
        Frame::res(req_id, op::VERSION_QUERY, serde_json::to_value(res)?),
        None,
    )])
}

/// `fe.command.send` (ADR 0025): parse the imperative UI command, build an `FeCommandEvt { v:1, cmd, args, target }`,
/// publish it onto the FE-command broadcast channel (each connection turns it into an `fe.command` evt), and ack.
///
/// An untargeted request (`target: None`) is resolved HERE, before publish, from ONE `snapshot_with_active()`
/// (`ClientsSnapshot::window_for`):
/// - a preview or a reveal, what a session puts in the preview pane, goes to every window (`target: None`).
/// - `relaunch` goes to the active frontend (used within `ACTIVE_WINDOW`), and with none publishes NOTHING: an
///   unresolved relaunch is a command nobody can safely execute.
/// - every other command, a browser open (`docs`, `open_url`) included, goes to the window in use (`in_use`); when the
///   window a person used last is away (asleep, closed) and no live window shares its computer, or no named window is
///   attached, it publishes NOTHING and the ack's `away` names that computer: a page meant for the person never opens
///   on a computer they left (the maintainer, 2026-10-31).
///
/// A resolved window gets it alone, by serial (`evt.target_serial`, which `server/events.rs` filters on; `target`
/// carries its handle for the FE's own `route_fe_command` check). An explicit `target` is never touched and stays a
/// handle-matched broadcast (`target_serial: None`). `resolved_target` on the ack mirrors the final `target`.
/// `delivered_to` (2026-09-09 field incident: a broadcast `open-url` acked `ok:true` while landing on a machine other
/// than the owner's) counts the frontends that will act, read off the same snapshot: 1 for a resolved serial however
/// many connections share its handle, the handle count for an explicit target, every named window for a preview or a
/// reveal, 0 for a command published nowhere. The relay's log line names the command's `workspace` and
/// `path` arguments, the target and why it was chosen.
pub async fn handle_fe_command_send(
    req_id: u64,
    payload_json: serde_json::Value,
    fe_tx: &broadcast::Sender<FeCommandEvt>,
    clients: &crate::clients::Clients,
) -> Result<HandlerOutput> {
    let mut req: FeCommandSendReq =
        serde_json::from_value(payload_json).context("fe.command.send payload")?;
    if req.cmd == "page_reply" {
        return Ok(vec![(Frame::res(req_id, op::FE_COMMAND_SEND, serde_json::json!({
            "error": "page_reply is reserved to the page server", "code": "reserved"
        })), None)]);
    }
    let mut target_serial: Option<u64> = None;
    let mut why = if req.target.is_some() { "named" } else { "every" };
    let snap = clients.snapshot_with_active();
    // Relay diagnostics include the optional forwarded workspace and path without changing command routing.
    let forwarded = |key: &str| req.args.get(key).and_then(serde_json::Value::as_str);
    let (workspace, path) = (forwarded("workspace"), forwarded("path"));
    if req.target.is_none() {
        let route = snap.window_for(&req.cmd);
        if let Some(error) = snap.scoped_open_refusal(&req.cmd, &req.args, &route) {
            let away = if let show::Route::Nowhere(away) = route { away } else { None };
            return Ok(vec![(Frame::res(req_id, op::FE_COMMAND_SEND, serde_json::json!({
                "error": error, "code": "no_recent_frontend", "delivered_to": 0, "away": away,
            })), None)]);
        }
        match route {
            show::Route::Every => {}
            show::Route::One(to, reason) => {
                req.target = Some(to.handle);
                target_serial = Some(to.serial);
                why = reason;
            }
            show::Route::Nowhere(away) => {
                tracing::info!(
                    cmd = %req.cmd, workspace, path, away = away.as_deref(), delivered_to = 0,
                    "fe.command.send relay: no window to send it to (the window used last is away, none is attached, \
                     or a relaunch has no active frontend) — not publishing"
                );
                let res = FeCommandSendRes { ok: true, resolved_target: None, delivered_to: Some(0), away };
                return Ok(vec![(Frame::res(req_id, op::FE_COMMAND_SEND, serde_json::to_value(res)?), None)]);
            }
        }
    }
    let resolved_target = req.target.clone();

    let delivered_to = match (target_serial, resolved_target.as_deref()) {
        // Resolved to one window: `server/events.rs` fans out on the
        // SERIAL, so exactly that one CONNECTION acts — however many
        // connections happen to share its handle (a relaunched frontend
        // whose predecessor's connection has not been reaped yet is the
        // real case). Counting handles here would over-report the audience
        // of an exclusive delivery: the same lie in miniature that this
        // field exists to end.
        (Some(_), _) => 1,
        // An explicit `--fe <host>` (`target = fe@<host>`) stays a
        // name-matched broadcast — every frontend carrying that name
        // self-filters as a match, so the name count IS the audience.
        // Gated on `role`: a bridge/cli/agent's `name` never inflates a
        // frontend-targeted count, even on a coincidental string match.
        (None, Some(handle)) => snap
            .clients
            .iter()
            .filter(|c| c.role == "fe" && c.name.as_deref() == Some(handle))
            .count(),
        // Every window: a preview or a reveal. A window that holds an old connection beside its redial is one
        // audience, not two.
        (None, None) => window::window_count(
            snap.clients.iter().filter(|c| c.window_handle().is_some()),
        ),
    };

    tracing::info!(cmd = %req.cmd, workspace, path, target = ?req.target, why, delivered_to, "fe.command.send relay");
    let evt = FeCommandEvt {
        v: 1,
        cmd: req.cmd,
        args: req.args,
        target: req.target,
        target_serial,
    };
    // Fire-and-forget broadcast; send error means no subscribers, harmless.
    let _ = fe_tx.send(evt);
    Ok(vec![(
        Frame::res(
            req_id,
            op::FE_COMMAND_SEND,
            serde_json::to_value(FeCommandSendRes {
                ok: true,
                resolved_target,
                delivered_to: Some(delivered_to),
                away: None,
            })?,
        ),
        None,
    )])
}

/// `fe.presence` (2026-09-08 review rework, design point A): a person
/// provided real input; ack only. Stamping happens in `server/dispatch.rs`'s
/// dispatch (it needs this connection's registered serial, which isn't
/// visible from an op payload alone).
pub async fn handle_fe_presence(req_id: u64) -> Result<HandlerOutput> {
    Ok(vec![(
        Frame::res(
            req_id,
            op::FE_PRESENCE,
            serde_json::to_value(sot_protocol::FePresenceRes { ok: true })?,
        ),
        None,
    )])
}

/// `fe.sessions` (session-listing brief decision 2): a frontend declares
/// the sot-comm handles its own box's daemon owns, so THIS daemon can list
/// them. Unlike `fe.presence` (which needs no payload and stamps via
/// `server/dispatch.rs`'s dispatch loop, since the thing being stamped is the
/// connection itself), the store happens here — the payload IS what's
/// stored. An unregistered `serial` (`None`) is a harmless
/// no-op ack, same as `touch_person_input`; a registered connection with
/// NO declared hello `name` is refused (`unnamed_connection`) rather than
/// stored — the `disconnected` map keys on that name, so a declaration
/// with none could never be attributed to a box once its connection
/// dropped. `declare_sessions` also clears that box's `disconnected`
/// entry, if it had one — a box that just declared again is, by
/// definition, not missing.
pub async fn handle_fe_sessions(
    req_id: u64,
    payload_json: serde_json::Value,
    clients: &crate::clients::Clients,
    serial: Option<u64>,
) -> Result<HandlerOutput> {
    let req: sot_protocol::FeSessionsReq =
        serde_json::from_value(payload_json).context("fe.sessions payload")?;
    let Some(serial) = serial else {
        // No roster entry: the same harmless
        // no-op `touch_person_input` accepts, since there is nothing to
        // store OR refuse against.
        return Ok(vec![(
            Frame::res(
                req_id,
                op::FE_SESSIONS,
                serde_json::to_value(sot_protocol::FeSessionsRes { ok: true })?,
            ),
            None,
        )]);
    };
    // An unnamed connection is refused, not stored (session-listing
    // brief): the `disconnected` map's identity IS the declared hello
    // `name`, so a declarer with none could never be attributed to a
    // box if its connection later dropped — better to refuse now than
    // store a declaration that can never resurface as anything.
    match clients.name_for(serial) {
        Some(name) if !name.is_empty() => {
            clients.declare_sessions(serial, req.sessions);
            Ok(vec![(
                Frame::res(
                    req_id,
                    op::FE_SESSIONS,
                    serde_json::to_value(sot_protocol::FeSessionsRes { ok: true })?,
                ),
                None,
            )])
        }
        _ => Ok(vec![(
            Frame::res(
                req_id,
                op::FE_SESSIONS,
                json!({
                    "error": "this connection declared no name at hello, so its sessions cannot be attributed to a box",
                    "code": "unnamed_connection",
                }),
            ),
            None,
        )]),
    }
}

#[path = "clients_show.rs"]
mod show;

#[path = "clients_window.rs"]
mod window;

#[path = "clients_shown.rs"]
pub(crate) mod shown;

#[cfg(test)]
#[path = "clients_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "clients_relay_tests.rs"]
mod relay_tests;
