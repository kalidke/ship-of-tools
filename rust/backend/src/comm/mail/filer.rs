//! comm.file: file one frame into this daemon's comm folder, or forward it to the hub.

use crate::comm::Env;
use anyhow::Context;
use anyhow::Result;
use serde_json::json;
use sot_protocol::op;
use sot_protocol::CommFileReq;
use sot_protocol::CommFileRes;
use sot_protocol::Frame;
use crate::comm::registry::registry::{iso8601_utc_from_secs, read_registry_fresh, unix_now_secs};
use crate::paths::valid_name;
use sot_protocol::reply::HandlerOutput;

/// File one frame into THIS daemon's comm folder (`comm.file`, 0031 B1): the
/// hub files for its own home, and a guest on the hub's folder files only on
/// a proven shared lock, forwarding everything else to the hub. A handle this
/// folder does not list is offered to the daemons linked to this one
/// (`Links::offer`), and the answer is theirs; a `not_here` names the boxes that
/// should hold a link and hold none (`hub_link::unlinked`). The response is `{ok:true}` only
/// when the line is in a file; every refusal is `{error, code}` and nothing was
/// appended. A `from` that is not a handle is refused before anything else (`bad_sender`). The file work runs off the
/// reactor, like the registry helpers. The log shows `from`, `to` and the refusal escaped, so a name with a line break
/// is one log line.
pub async fn handle_comm_file(
    req_id: u64,
    payload_json: serde_json::Value,
    links: &crate::comm::mail::links::Links,
) -> Result<HandlerOutput> {
    let req: CommFileReq = serde_json::from_value(payload_json).context("comm.file payload")?;
    let (from, to) = (req.from.clone(), req.to.clone());
    // The daemon's entry for this request: everything below reads this value, not the process.
    let verdict = file_request(crate::comm::Env::process(), &req, links).await?;
    let payload = match verdict {
        Ok(()) => {
            tracing::info!(?from, ?to, "comm.file filed");
            serde_json::to_value(CommFileRes { ok: true })?
        }
        Err((code, error)) => {
            tracing::info!(?from, ?to, code, ?error, "comm.file refused");
            json!({ "error": error, "code": code })
        }
    };
    Ok(vec![(Frame::res(req_id, op::COMM_FILE, payload), None)])
}

/// The refusal for a `from` that is not a handle (`paths::valid_name`, the grammar `to` is held to): a client files as
/// its own handle and no other name, so `#chat`, the daemon's own chat filing (`file_comm`, in-process), is never a
/// client's, and no byte that could shape a poll's header reaches an inbox through the op.
fn bad_sender(from: &str) -> Option<(String, String)> {
    (!valid_name(from)).then(|| ("bad_sender".to_string(), format!("not a handle: {from:?}; nothing was filed")))
}

/// The verdict for one request: filed here, else offered to the linked daemons. A request that names its expected row is
/// admitted by a daemon that appends to the folder itself, never by a forward or an offer: it is never offered, so no other daemon, of any version,
/// reads or drops the expectation.
async fn file_request(env: Env, req: &CommFileReq, links: &crate::comm::mail::links::Links) -> Result<std::result::Result<(), (String, String)>> {
    if let Some(refused) = bad_sender(&req.from) {
        return Ok(Err(refused));
    }
    let mut verdict = file_comm(env.clone(), req.clone()).await?;
    // A forwarded request has had its one hop; a link's own request is one.
    if !req.forwarded && req.expected_row.is_none() && matches!(&verdict, Err((code, _)) if code == "not_here") {
        let within = crate::comm::mail::inbox::inbox_lock_wait(&env) + COMM_FORWARD_SLACK;
        if let Some(offered) = links.offer(req, within).await {
            verdict = offered;
        }
        // A box that should hold a link and holds none may hold the handle: the refusal names it, and so does a verdict
        // that rests on a silent link, whose box need not be the one that matters.
        let no_answer = crate::comm::mail::links::NO_ANSWER;
        if matches!(&verdict, Err((code, _)) if code == "not_here" || code == no_answer) {
            let attached = links.hosts();
            let unlinked = tokio::task::spawn_blocking(move || crate::comm::mail::hub_link::unlinked(&env, &attached))
                .await
                .context("comm.file topology join")?;
            if !unlinked.is_empty() {
                let unlinked = unlinked.iter().map(|host| format!("{host} ({})", links.unlinked(host).words())).collect::<Vec<_>>().join(", ");
                verdict = verdict.map_err(|(code, error)| if code == no_answer {
                    (code, format!("{error}; not linked: {unlinked}"))
                } else {
                    ("not_here".into(), format!("no linked box knows that handle: {}; not linked: {unlinked}", req.to))
                });
            }
        }
    }
    Ok(verdict)
}

/// A linked daemon's answer to the hub's offer (`hub_link.rs`): `not_here` unless this box's own folder lists `to`
/// under this box's host, `self_host`; only then do the route, the liveness and the append decide (`file_comm`, the
/// request marked `forwarded`). A box that does not hold the handle never answers with a refusal of its own, so the
/// first refusal the hub reads is the holder's.
pub(crate) async fn file_offer(env: Env, req: CommFileReq, self_host: &str) -> Result<std::result::Result<(), (String, String)>> {
    if let Some(refused) = bad_sender(&req.from) {
        return Ok(Err(refused));
    }
    let (home, to, host) = (crate::comm::sot_comm_home_in(&env), req.to.clone(), self_host.to_string());
    let holds = tokio::task::spawn_blocking(move || home.is_some_and(|h| lists_under(&h.join("registry.json"), &to, &host)))
        .await
        .context("comm.file offer join")?;
    if !holds {
        return Ok(Err(not_here(&req.to)));
    }
    file_comm(env, CommFileReq { forwarded: true, ..req }).await
}

/// Whether the registry at `path` lists `to` under `host`. A registry that cannot be read lists nobody.
fn lists_under(path: &std::path::Path, to: &str, host: &str) -> bool {
    read_registry_fresh(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|root| root["agents"][to]["host"].as_str() == Some(host))
}

/// The refusal for a handle no folder that was asked lists: `(code, sentence)`.
pub(crate) fn not_here(to: &str) -> (String, String) {
    ("not_here".to_string(), format!("no box knows that handle: {to}"))
}

/// The filing behind `comm.file`, callable in-process: the hub link
/// (`hub_link.rs`) files an offer through this same function (`file_offer`).
/// `Err` inside the `Ok` is the refusal `(code, sentence)`.
pub(crate) async fn file_comm(env: Env, req: CommFileReq) -> Result<std::result::Result<(), (String, String)>> {
    tokio::task::spawn_blocking(move || {
        let home = crate::comm::sot_comm_home_in(&env);
        let self_host = comm_self_host_in(&env);
        let topology = sot_topology::load_in(&env);
        // Recomputed at every filing: a remount changes it under a running daemon.
        let own = home
            .as_deref()
            .map_or_else(|| "none".to_string(), |h| crate::comm::mail::inbox::lock_identity(&h.join("inbox")));
        let own_disk = home.as_deref().is_some_and(|h| crate::comm::mail::inbox::own_disk(&h.join("inbox"), &own));
        let filer = Filer {
            role: if comm_topology_hub(&topology, &self_host) || own_disk {
                crate::comm::mail::inbox::Role::Hub
            } else {
                crate::comm::mail::inbox::Role::Guest
            },
            own,
            machine_id: crate::comm::mail::inbox::machine_id(),
            self_host: self_host.clone(),
            env: env.clone(),
        };
        let forward = |fwd: &CommFileReq| {
            let within = crate::comm::mail::inbox::inbox_lock_wait(&env) + COMM_FORWARD_SLACK;
            let endpoint = match &topology {
                Ok(Some((_, t))) => sot_topology::relay_endpoint(t, &self_host),
                Ok(None) => Err("no hosts.toml names a hub".to_string()),
                Err(e) => return Err(crate::comm::mail::inbox::refusal::hosts_toml_unreadable(e)),
            };
            let endpoint = endpoint.map_err(|e| crate::comm::mail::inbox::refusal::hub_did_not_answer("the relay endpoint", &e))?;
            let payload = serde_json::to_value(fwd).map_err(|e| e.to_string());
            payload.and_then(|payload| crate::topology::dial::dial_and_call(&endpoint, &self_host, sot_protocol::op::COMM_FILE, payload, within)).map_err(|e| {
                let e = e.strip_prefix(&format!("{endpoint}: ")).unwrap_or(&e);
                crate::comm::mail::inbox::refusal::hub_did_not_answer(&endpoint, e)
            })
        };
        comm_file_verdict(
            home.as_deref(),
            &filer,
            forward,
            &req,
            unix_now_secs(),
            crate::comm::mail::inbox::inbox_lock_wait(&env),
        )
    })
    .await
    .context("comm.file join")
}

/// A guest's forward to the hub, and the hub's offer to a linked daemon, answer
/// inside the sender's 5 s at the default lock wait: the other daemon's own lock
/// wait plus this.
const COMM_FORWARD_SLACK: std::time::Duration = std::time::Duration::from_secs(1);

/// This host's name — the one `sotd topology` uses — or empty when it has
/// none, which never matches a hub or a record's writer.
pub(crate) fn comm_self_host() -> String {
    comm_self_host_in(&Env::process())
}

/// [`comm_self_host`] reading `SOT_SELF_HOST` from `env`.
pub(crate) fn comm_self_host_in(env: &Env) -> String {
    sot_platform::host::state_dir::host_name_in(env).unwrap_or_default()
}

/// The topology's half of "this daemon is its comm folder's hub": no topology
/// file loads, or it names this host as hub. An unreadable file names no one.
pub(crate) fn comm_topology_hub(
    topology: &std::result::Result<Option<(std::path::PathBuf, sot_topology::Topology)>, String>,
    self_host: &str,
) -> bool {
    match topology {
        Ok(None) => true,
        Ok(Some((_, t))) => !self_host.is_empty() && t.hub == self_host,
        Err(_) => false,
    }
}

/// Who this daemon is to its comm folder at one filing.
struct Filer {
    role: crate::comm::mail::inbox::Role,
    /// This daemon's own lock manager for `inbox/`.
    own: String,
    /// This machine's id, which a record's line 2 names when it wrote it.
    machine_id: Option<String>,
    self_host: String,
    /// The environment a guarded filing takes the registry lock through.
    env: Env,
}

/// `comm.file`'s verdict against the comm folder it is handed. In order: `to`
/// is a handle; the route (`comm::mail::inbox::route`) — a forward returns the hub's
/// answer verbatim, a refusal is `file_failed`; this folder LISTS `to`
/// (`.agents[to].host` non-empty — the question `comm-send.sh` and
/// `comm-relay.sh`'s `_registry_target` ask, and deliberately not whether the
/// host is this box); a session holds it (its `last_seen` is fresh: the
/// session stamps it, and the daemon that runs its row, `comm/registry/liveness.rs`);
/// then the append under the inbox lock. `Err` is
/// `(code, sentence)`, the sentence what the sender prints after
/// `FAILED -> @<to>: `.
fn comm_file_verdict(
    comm_home: Option<&std::path::Path>,
    filer: &Filer,
    forward: impl FnOnce(&CommFileReq) -> std::result::Result<serde_json::Value, String>,
    req: &CommFileReq,
    now_secs: u64,
    wait: std::time::Duration,
) -> std::result::Result<(), (String, String)> {
    let to = req.to.as_str();
    if !valid_name(to) {
        return Err(("bad_handle".into(), format!("not a handle: {to:?}")));
    }
    if req.expected_row.as_deref() == Some("") {
        return Err(("file_failed".into(), "an expected row cannot be empty".into()));
    }
    let Some(home) = comm_home else {
        return Err(not_here(to));
    };
    let record_path = home.join(crate::comm::mail::inbox::LOCK_RECORD);
    let record = std::fs::read_to_string(&record_path).ok();
    use crate::comm::mail::inbox::Route;
    let (own, mid) = (filer.own.as_str(), filer.machine_id.as_deref());
    match crate::comm::mail::inbox::route(filer.role, own, mid, record.as_deref(), req.forwarded, &filer.self_host, &record_path) {
        Route::Local => {}
        Route::Forward if req.expected_row.is_some() => return Err(not_bound_here(to)),
        Route::Forward => {
            let answer = forward(&CommFileReq { forwarded: true, ..req.clone() }).map_err(|e| ("file_failed".to_string(), e))?;
            if answer.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                return Ok(());
            }
            let field = |k: &str| answer.get(k).and_then(|v| v.as_str()).map(str::to_string);
            return Err(match (field("code"), field("error")) {
                (Some(code), Some(error)) => (code, error),
                _ => ("file_failed".into(), format!("the hub answered neither ok nor a refusal: {answer}")),
            });
        }
        Route::Refuse(text) => {
            tracing::error!(%to, "{text}");
            return Err(("file_failed".into(), text));
        }
    }
    match req.expected_row.as_deref() {
        None => file_here(home, &req.from, "daemon", to, req.broadcast, &req.text, now_secs, wait, own),
        Some(row) => file_guarded(&filer.env, home, &req.from, to, req.broadcast, &req.text, now_secs, wait, own, row, std::fs::File::sync_data),
    }
}

/// The refusal for a request that names its expected row where this daemon cannot append for it: such a request is
/// admitted only by a daemon that appends to the folder itself, never forwarded or offered.
fn not_bound_here(to: &str) -> (String, String) {
    ("not_here".into(), format!("@{to} is not bound here: a filing that names its row is admitted only by a daemon that appends to the folder itself, never forwarded; nothing was filed"))
}

/// A guarded filing: the inbox lock first, then, within what is left of the one `wait`, the registry lock, held through
/// the fresh read, the checks and the append, so no registry writer can move the binding between the check and the line.
/// A stuck inbox never holds the registry lock. `row` is the expected row.
#[allow(clippy::too_many_arguments)]
fn file_guarded(
    env: &Env,
    home: &std::path::Path,
    from: &str,
    to: &str,
    broadcast: bool,
    text: &str,
    now_secs: u64,
    wait: std::time::Duration,
    own: &str,
    row: &str,
    sync: impl FnOnce(&std::fs::File) -> std::io::Result<()>,
) -> std::result::Result<(), (String, String)> {
    // An unlocked look first, so a handle this folder does not list leaves no inbox lock file behind; the check that
    // decides is the one under both locks.
    admit_entry(home, to, Some(row), now_secs)?;
    let ts = iso8601_utc_from_secs(now_secs);
    crate::comm::mail::inbox::file_frame_admitting(&home.join("inbox"), from, "daemon", to, broadcast, text, &ts, wait, own, sync, |left| {
        let held = crate::comm::registry::lock::acquire_in(env, &home.join(".registry.lock"), left)
            .map_err(|e| ("file_failed".to_string(), format!("{e}; @{to} is unverified, nothing was filed")))?;
        admit_entry(home, to, Some(row), now_secs)?;
        Ok(held)
    })
}

/// The append for a handle this folder lists, once a route has chosen this process (the daemon's `comm.file`, or `sotd
/// comm send` on a box that takes the folder's lock itself): the registry read fresh lists `to`, a session holds it
/// (`last_seen` fresh), then the one append (`inbox::file_frame_from`). `Err` is `(code, sentence)`, the sentence what
/// the sender prints after `FAILED -> @<to>: `; nothing was appended.
#[allow(clippy::too_many_arguments)]
pub(crate) fn file_here(
    home: &std::path::Path,
    from: &str,
    repo: &str,
    to: &str,
    broadcast: bool,
    text: &str,
    now_secs: u64,
    wait: std::time::Duration,
    own: &str,
) -> std::result::Result<(), (String, String)> {
    admit_entry(home, to, None, now_secs)?;
    let ts = iso8601_utc_from_secs(now_secs);
    crate::comm::mail::inbox::file_frame_from(&home.join("inbox"), from, repo, to, broadcast, text, &ts, wait, own)
        .map_err(|e| ("file_failed".into(), e))
}

/// The registry read fresh answers for `to`: listed with a host, bound to the row `expected` names when it names one, and
/// held by a session whose `last_seen` is fresh, in that order. `Err` is `(code, sentence)`; with `expected`, an entry
/// that is not listed is "not bound here" and one bound to another row is `not_here` naming the move.
pub(crate) fn admit_entry(home: &std::path::Path, to: &str, expected: Option<&str>, now_secs: u64) -> std::result::Result<(), (String, String)> {
    let unlisted = || if expected.is_some() { not_bound_here(to) } else { not_here(to) };
    // A missing registry lists nobody; bytes that are not a registry are no
    // answer at all, never "not here".
    let agents = match read_registry_fresh(&home.join("registry.json")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(unlisted()),
        Ok(bytes) => serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|root| root.get("agents").filter(|a| a.is_object()).cloned()),
        Err(_) => None,
    };
    let Some(agents) = agents else {
        return Err(("file_failed".into(), format!("the registry could not be read, so @{to} is unverified; nothing was filed")));
    };
    let entry = agents.get(to);
    let field = |k: &str| entry.and_then(|e| e.get(k)).and_then(|v| v.as_str());
    if field("host").map_or(true, str::is_empty) {
        return Err(unlisted());
    }
    if let Some(row) = expected {
        let bound = entry.and_then(crate::comm::registry::registry::entry_row);
        if bound != Some(row) {
            return Err(("not_here".into(), format!("@{to} is no longer bound to row {row}: it is bound to {} now; nothing was filed", bound.unwrap_or("no row"))));
        }
    }
    if !heartbeat_fresh(field("last_seen"), now_secs) {
        return Err(("no_live_session".into(), format!("no live session holds @{to}")));
    }
    Ok(())
}

/// `comm.file`'s liveness: `last_seen` within `LIVE_SECS` of now.
/// Both writers stamp one fixed-width UTC shape (`now_iso`,
/// `iso8601_utc_now`), so string order is time order; a stamp that is absent
/// or not exactly that shape is no heartbeat, never a fresh one.
pub(crate) fn heartbeat_fresh(last_seen: Option<&str>, now_secs: u64) -> bool {
    let Some(s) = last_seen else {
        return false;
    };
    let shape = s.len() == 20
        && s.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            10 => b == b'T',
            13 | 16 => b == b':',
            19 => b == b'Z',
            _ => b.is_ascii_digit(),
        });
    shape && s > iso8601_utc_from_secs(now_secs.saturating_sub(LIVE_SECS)).as_str()
}

/// How old a `last_seen` may be and still count: the one number (0031's ten minutes).
pub(crate) const LIVE_SECS: u64 = 600;

#[cfg(test)]
#[path = "filer_comm_file_tests.rs"]
mod comm_file_tests;
