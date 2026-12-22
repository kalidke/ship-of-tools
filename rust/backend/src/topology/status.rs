//! `sotd status` (topology plan §E, Q5/Q6) — the ONE query that answers
//! "what does the whole system look like right now": declared (the list)
//! fused with observed (asked of every daemon this box can reach).
//!
//! Deliberately a SEPARATE subcommand from `sotd topology status`
//! (`topology/cli.rs`), not a fold-in: that command is a pure, offline read
//! of the declared file — no network I/O, no timeout, no concurrency, safe
//! to run from a shell profile on every login. This one fans out to every
//! reachable daemon at once, each probe under its own hard timeout
//! ([`PROBE_TIMEOUT`]), which needs the daemon's own tokio runtime (`sotd`
//! is already `#[tokio::main]`) — a genuinely different runtime shape, so
//! it earns its own module rather than growing `topology::cli`'s pure-query
//! arm a network stack.
//!
//! Split three ways so the derivation logic (declared list + raw per-host
//! probe results -> what each row says) is exercised WITHOUT a daemon:
//!   - [`Probe`] — one host's raw outcome, the fixture type unit tests
//!     build by hand (an `Up` daemon, an `Unreachable` one, and a host with
//!     no daemon at all — exactly the plan's own worked example).
//!   - [`report`] — pure: `(&Topology, &BTreeMap<String, Probe>) -> Report`.
//!     All the relay-honesty derivation (item 3: a session is live on the
//!     relay iff its bridge client is attached to the HUB's own roster,
//!     never a unit state or a log) lives here.
//!   - [`render_text`] — pure: `&Report -> String`, the table layout.
//! `gather` is the only I/O: one concurrent, timed probe per dialable host.

use std::collections::BTreeMap;
use std::time::Duration;

use sot_protocol::ops::{HubLink, Unlinked, ClientVersion, UpdateState, WorkspaceListEntry};
use sot_topology::{self as topology, HostDecl, Topology};

/// Hard per-host bound (item 4): one dead host must never hang the whole
/// command. Generous for a loopback or already-tunnelled socket, short
/// enough that a handful of dead hosts still returns quickly since every
/// probe runs concurrently (`gather`'s `JoinSet`), not in series.
pub(super) const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

pub(crate) const USAGE: &str = "\
Usage: sotd status [--json] [--hub <alias>]

  One command for the whole system (topology plan §E): the declared list
  fused with what's actually alive right now. For every host this box can
  reach (its own socket; every other DIALABLE host — daemon, not frontend,
  D8 — via the same endpoint `sotd topology plan` resolves) it asks
  version.query (build, host, attached clients, the state of its update)
  and workspace.list (rows). A declared host this box cannot ask is still
  printed, with the reason — never silently omitted. The last column,
  UPDATE, is what each daemon says of its own update: up to date and when
  it was checked, a release found, preparing, ready and what applies it,
  not applied or off with the reason; `not reported` for a daemon built
  before it told one. Below the table, one line for each Codex session a daemon
  lists as not woken by mail, with the restart command on Unix or advice
  to send a prompt and check /hooks on Windows.
  For an interrupted Codex session whose mail waits, type a prompt in the session.
  For a session at rest with unread mail and no wake typed for two minutes, the line says what refused the wake and what to do.
  `--json` prints the same facts as one object.
  `--hub` names the server of a pair, as `sotd topology plan` takes it: read
  only on a computer with no hosts.toml.

  `sotd topology status` stays the pure, offline, declared-only view.";

/// One host's raw probe outcome — the fixture type for [`report`]'s own
/// unit tests. `Unreachable`'s `String` is the reason shown verbatim
/// (item 1: never omit an unreachable host, never omit WHY). There is no
/// `NotDialable` variant: a `daemon = true` host this box has no endpoint for
/// never gets a [`Probe`] at all — `gather` only ever inserts an entry for a
/// host it actually tried — so `report` reads
/// that state straight off the declared flags (no probe for the name) via
/// `host_row`'s own `(true, None)` match arm.
#[derive(Debug, Clone)]
pub enum Probe {
    /// Dialled and it did not answer in time, refused, or answered
    /// something this box couldn't parse.
    Unreachable(String),
    /// Answered both `version.query` and `workspace.list`. `update` is the state of its update as it told it, `None`
    /// from a daemon built before it told one.
    /// `hub_link` is the link state it told on `version.query` (`DaemonVersion.hub_link`); on the hub, the computers that
    /// hold no link.
    Up { build: String, reported_host: String, clients: Vec<ClientVersion>, rows: Vec<WorkspaceListEntry>, update: Option<UpdateState>, hub_link: Option<HubLink> },
}

/// One attached client, grouped by (role, host) with a count — the CLIENTS
/// column's unit (item 2: "each attached client as `role@host`"). Several
/// identical (role, host) connections (e.g. nine `bridge` clients from nine
/// different hosts are NOT grouped together — only true duplicates are)
/// fold into one line with a `×N` count, mirroring `sot-fe version`'s own
/// existing dedup convention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientGroup {
    pub role: String,
    pub host: String,
    pub count: usize,
    /// True when this group contains the one connection `resolve_active`
    /// (`clients.rs`) marked as the daemon's active frontend.
    pub active: bool,
}

/// DAEMON column for one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DaemonCell {
    /// No `daemon = true` here — nothing to ask.
    NotDeclared,
    OwnNotDialed,
    NotDialable,
    Unreachable(String),
    Up { build: String, reported_host: String },
}

/// One fully-derived row — everything [`render_text`] and the `--json`
/// writer both need, so neither re-derives the relay-honesty or grouping
/// rules that live in [`report`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub host: String,
    pub declared: String,
    pub daemon: DaemonCell,
    /// `None` when there was no daemon to ask; `Some((total, by_phase,
    /// by_account))` otherwise — both sorted by name for a stable
    /// render; `by_account` carries only non-default rows ([`phase_counts`]'s
    /// own doc).
    pub rows: Option<(usize, Vec<(String, usize)>, Vec<(String, usize)>)>,
    pub clients: Vec<ClientGroup>,
    /// UPDATE column: `None` where no daemon answered; `Some(None)` a daemon that answered without the state of its
    /// update (one built before it told one); else the state as it told it.
    pub update: Option<Option<UpdateState>>,
    /// The slugs of the Codex sessions this host's daemon listed as not woken by mail (`not_woken_by_mail`), in its list's
    /// order; empty where no daemon answered, and from a daemon built before the field.
    pub not_woken_by_mail: Vec<String>,
    /// Windows sessions have no launch marker. Restart cannot supply one.
    windows_unbound: Vec<String>,
    /// Interrupted Codex sessions on this host that need a prompt.
    pub mail_waits_for_prompt: Vec<String>,
    /// Sessions on this host at rest whose unread mail has had no wake typed for two minutes, each with the reason the daemon's
    /// wake gave for its latest refusal (`mail_withheld_reason`), in its list's order.
    pub mail_withheld: Vec<(String, String)>,
    /// On the hub's row for a computer that should hold a link to it and holds none: since when, as the hub's daemon
    /// told it (`Unlinked::words`). `None` everywhere else, and for a hub that told nothing.
    pub hub_unlinked: Option<String>,
}

/// The whole answer: every declared row (hosts, then monitor-only labels,
/// each list-order preserved) plus the hub's own active frontend (Q5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub rows: Vec<Row>,
    /// `Some("fe@<host>")` — the hub's own `resolve_active` pick, read off
    /// its roster; `None` when the hub answered but nothing is active, or
    /// the hub itself could not be asked (indistinguishable in text: both
    /// print "none" — see [`render_text`]'s own doc for why that's honest).
    pub active_frontend_of_hub: Option<String>,
    pub hub_reachable: bool,
    /// This computer's daemon's one line for its shared workspace (`shared.status`), set by `run`; `None` where none was asked.
    pub shared: Option<String>,
    /// This computer's own link to the hub, as its own daemon says it is down (`LinkDown::line`), whatever this computer
    /// is declared; `None` when up, when this computer holds none and from a daemon that says nothing. Set by `run`.
    pub own_hub_link: Option<String>,
}

/// Pure derivation: declared list + raw per-host probes -> the full,
/// grouped, relay-honest [`Report`]. No I/O — every fact `render_text` (or
/// a `--json` caller) needs is already decided here.
///
/// Relay honesty (item 3): a host with NO daemon of its own (or one this
/// box can't dial) borrows its CLIENTS from the HUB's own roster, filtered
/// to clients whose declared `host` matches — the hub is the only place a
/// `bridge` connection (a session's comm-relay client) is ever visible, so
/// this is the only way to answer "is X live on the relay" honestly (never
/// a systemd unit state, never a log grep).
pub fn report(topo: &Topology, probes: &BTreeMap<String, Probe>) -> Report {
    let hub_probe = probes.get(&topo.hub);
    let hub_clients: Option<&[ClientVersion]> = match hub_probe {
        Some(Probe::Up { clients, .. }) => Some(clients.as_slice()),
        _ => None,
    };
    let hub_unlinked: &[Unlinked] = match hub_probe {
        Some(Probe::Up { hub_link: Some(l), .. }) => l.unlinked.as_slice(),
        _ => &[],
    };
    let hub_reachable = hub_clients.is_some();
    let active_frontend_of_hub = hub_clients.and_then(|clients| {
        clients.iter().find(|c| c.role == "fe" && c.active).map(|c| format!("fe@{}", c.host.clone().unwrap_or_else(|| "?".to_string())))
    });

    let mut rows = Vec::new();
    for h in &topo.hosts {
        rows.push(host_row(topo, h, probes.get(&h.name), hub_clients, hub_unlinked));
    }
    for (label, target) in topo.monitor_targets() {
        if topo.host(&label).is_none() && topo.host(&target).is_none() {
            rows.push(Row {
                host: label,
                declared: format!("monitor-only {target}"),
                daemon: DaemonCell::NotDeclared,
                rows: None,
                clients: Vec::new(),
                update: None,
                not_woken_by_mail: Vec::new(),
                windows_unbound: Vec::new(),
                mail_waits_for_prompt: Vec::new(),
                mail_withheld: Vec::new(),
                hub_unlinked: None,
            });
        }
    }
    Report { rows, active_frontend_of_hub, hub_reachable, shared: None, own_hub_link: None }
}

fn host_row(topo: &Topology, h: &HostDecl, probe: Option<&Probe>, hub_clients: Option<&[ClientVersion]>, hub_unlinked: &[Unlinked]) -> Row {
    let declared = topology::declared_words(topo, h).join(",");
    let (daemon, rows, own_clients, update) = match (h.daemon, probe) {
        (false, _) if h.frontend => (DaemonCell::OwnNotDialed, None, None, None),
        (false, _) => (DaemonCell::NotDeclared, None, None, None),
        (true, None) => (DaemonCell::NotDialable, None, None, None),
        (true, Some(Probe::Unreachable(reason))) => (DaemonCell::Unreachable(unreachable_words(&h.name, reason)), None, None, None),
        (true, Some(Probe::Up { build, reported_host, clients, rows, update, .. })) => (
            DaemonCell::Up { build: build.clone(), reported_host: reported_host.clone() },
            Some(phase_counts(rows)),
            Some(clients.as_slice()),
            Some(update.clone()),
        ),
    };
    // A directly-probed daemon shows its OWN roster; anything else borrows
    // the hub's, filtered to clients that declared THIS host — the only
    // honest source for "is a bridge/frontend for this host live" (item 3).
    let clients = match own_clients {
        Some(c) => group_clients(c.iter()),
        None => match hub_clients {
            Some(c) => group_clients(c.iter().filter(|c| c.host.as_deref() == Some(h.name.as_str()))),
            None => Vec::new(),
        },
    };
    let marked = |matches: fn(&WorkspaceListEntry) -> bool| match probe {
        Some(Probe::Up { rows, .. }) => rows.iter().filter(|r| matches(r)).map(|r| r.slug.clone()).collect(),
        _ => Vec::new(),
    };
    let windows_unbound = marked(|r| r.codex_terminal_only && r.not_woken_by_mail);
    let not_woken_by_mail = marked(|r| r.not_woken_by_mail);
    let mail_waits_for_prompt = marked(|r| r.mail_waits_for_prompt && r.mail_withheld_reason.is_empty());
    let mail_withheld = match probe {
        Some(Probe::Up { rows, .. }) => rows.iter().filter(|r| r.mail_waits_for_prompt && !r.mail_withheld_reason.is_empty()).map(|r| (r.slug.clone(), r.mail_withheld_reason.clone())).collect(),
        _ => Vec::new(),
    };
    let hub_unlinked = hub_unlinked.iter().find(|u| u.host == h.name).map(Unlinked::words);
    Row { host: h.name.clone(), declared, daemon, rows, clients, update, not_woken_by_mail, windows_unbound, mail_waits_for_prompt, mail_withheld, hub_unlinked }
}

/// What a dial's error says when the connection ended before the first byte of the daemon's hello (`dial`'s
/// `hello reply: ` clause around the codec's own words). Behind the hub's relay socket that is every way the far
/// end can fail to answer: the bridge finding no daemon (the usual cause, by design), but also a changed host key, no
/// route to the computer and a refused login, whose reasons are all written to the relay's journal. The row says
/// what is known and where the reason is, whoever gave it. Where this process ran the ssh child itself, the last
/// stderr line, the bridge's or ssh's, follows the codec's words and is shown as it came; a hello that ended
/// partway and a timeout carry other words and pass through unchanged.
const NO_HELLO_BYTE: &str = "hello reply: eof after 0 byte(s) with no terminating newline";

/// The DAEMON column's reason for `host`, from the error its probe ended with.
fn unreachable_words(host: &str, error: &str) -> String {
    let Some((_, after)) = error.split_once(NO_HELLO_BYTE) else { return error.to_string() };
    match after.strip_prefix(": ").map(str::trim).filter(|r| !r.is_empty()) {
        // The line is the bridge's own, or ssh's (a refused login, a changed host key): either explains the close.
        Some(reason) => format!("no daemon answered on that computer (the connection closed before any reply): {reason}"),
        None => format!(
            "no daemon answered on that computer (the connection closed before any reply); usually no daemon is running there, but a refused login, a changed host key or no route close it the same way; the reason is in the journal of the hub's relay: journalctl --user -u 'sot-host-relay-{host}@*'"
        ),
    }
}

fn group_clients<'a>(clients: impl Iterator<Item = &'a ClientVersion>) -> Vec<ClientGroup> {
    let mut groups: BTreeMap<(String, String), (usize, bool)> = BTreeMap::new();
    for c in clients {
        let key = (c.role.clone(), c.host.clone().unwrap_or_else(|| "?".to_string()));
        let entry = groups.entry(key).or_insert((0, false));
        entry.0 += 1;
        entry.1 |= c.active;
    }
    groups.into_iter().map(|((role, host), (count, active))| ClientGroup { role, host, count, active }).collect()
}

/// `(total, by_phase, by_account)` — `by_phase` buckets `WorkspaceListEntry::phase`
/// (lower-cased; a `None` phase — an ordinary `tmux`-runtime row, which
/// carries no supervisor-lane phase at all — buckets as `"tmux"`, never
/// dropped), sorted by phase name so the render is deterministic.
/// `by_account` (accounts brief, v0.6.0) buckets `WorkspaceListEntry::account`
/// the SAME way, but ONLY the non-default rows — an empty `account`
/// (the common case) is never counted at all, so a host with no
/// non-default rows adds nothing to the table (item: "keeping the
/// table compact").
fn phase_counts(rows: &[WorkspaceListEntry]) -> (usize, Vec<(String, usize)>, Vec<(String, usize)>) {
    let mut by_phase: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_account: BTreeMap<String, usize> = BTreeMap::new();
    for r in rows {
        let key = r.phase.clone().unwrap_or_else(|| "tmux".to_string()).to_lowercase();
        *by_phase.entry(key).or_insert(0) += 1;
        if !r.account.is_empty() {
            *by_account.entry(r.account.clone()).or_insert(0) += 1;
        }
    }
    (rows.len(), by_phase.into_iter().collect(), by_account.into_iter().collect())
}

/// Pure: [`Report`] -> the printed table (item 2's columns, then UPDATE, each daemon's own word of its update in the
/// wire's one text, last so a long reason only lengthens the row's tail) plus the final
/// active-frontend-of-hub line. No I/O, no knowledge of how the `Report`
/// was gathered — this is what the fixture-driven unit tests exercise
/// directly, no daemon involved.
pub fn render_text(r: &Report) -> String {
    let mut out = String::from("HOST DECLARED DAEMON ROWS CLIENTS UPDATE\n");
    for row in &r.rows {
        let daemon = match &row.daemon {
            DaemonCell::NotDeclared => "-".to_string(),
            DaemonCell::OwnNotDialed => "own, not dialed".to_string(),
            DaemonCell::NotDialable => "not dialable here".to_string(),
            DaemonCell::Unreachable(reason) => format!("unreachable: {reason}"),
            DaemonCell::Up { build, reported_host } => format!("{build} up (host: {reported_host})"),
        };
        // The hub's word for a computer that should hold a link to it and holds none, in that computer's own row.
        let daemon = match &row.hub_unlinked {
            Some(words) => format!("{daemon}; hub link: {words}"),
            None => daemon,
        };
        let rows = match &row.rows {
            None => "-".to_string(),
            Some((total, by_phase, by_account)) => {
                let mut cell = if by_phase.is_empty() {
                    total.to_string()
                } else {
                    let detail = by_phase.iter().map(|(p, n)| format!("{p}:{n}")).collect::<Vec<_>>().join(", ");
                    format!("{total} ({detail})")
                };
                // Accounts brief: only non-default rows ever reach
                // `by_account` (`phase_counts`'s own doc) — a host with
                // none adds nothing to the cell.
                if !by_account.is_empty() {
                    let detail = by_account.iter().map(|(a, n)| format!("{a}:{n}")).collect::<Vec<_>>().join(", ");
                    cell.push_str(&format!(" accounts: {detail}"));
                }
                cell
            }
        };
        let clients = if row.clients.is_empty() {
            "-".to_string()
        } else {
            row.clients
                .iter()
                .map(|g| {
                    let n = if g.count > 1 { format!(" \u{d7}{}", g.count) } else { String::new() };
                    let a = if g.active { " ACTIVE" } else { "" };
                    format!("{}@{}{n}{a}", g.role, g.host)
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let update = match &row.update {
            None => "-".to_string(),
            Some(None) => "not reported".to_string(),
            Some(Some(state)) => state.line(),
        };
        out.push_str(&format!("{} {} {} {} {} {}\n", row.host, row.declared, daemon, rows, clients, update));
    }
    // One line for each session with a mail warning (a Codex session, or a session whose wake was withheld). A slug comes from that computer's daemon, so
    // each control character of it is a space.
    for row in &r.rows {
        for raw in &row.not_woken_by_mail {
            let slug = raw.replace(char::is_control, " ");
            let host = &row.host;
            if row.windows_unbound.contains(raw) {
                out.push_str(&format!("{host}: {slug} is not woken by mail. No conversation is bound for this run. Send a prompt and check /hooks in the session.\n"));
                continue;
            }
            out.push_str(&format!("{host}: {slug} is not woken by mail: its Codex agent started without Ship of Tools' Codex hooks, so mail waits for its next turn; sot-fe restart {slug} on {host} starts it again in a new conversation\n"));
        }
        for slug in row.mail_waits_for_prompt.iter().map(|s| s.replace(char::is_control, " ")) {
            out.push_str(&format!("{}: {slug} was interrupted. Mail waits for a prompt. Type a prompt in the session.\n", row.host));
        }
        for (slug, reason) in row.mail_withheld.iter().map(|(s, r)| (s.replace(char::is_control, " "), r)) {
            let (what, todo) = crate::comm::wake::reasons::words(reason);
            out.push_str(&format!("{}: {slug} has unread mail and no wake was typed for it in two minutes: {what}. {todo}\n", row.host));
        }
    }
    if let Some(line) = &r.own_hub_link {
        out.push_str(&format!("{line}\n"));
    }
    if let Some(shared) = &r.shared {
        out.push_str(&format!("{shared}\n"));
    }
    let active = match (&r.active_frontend_of_hub, r.hub_reachable) {
        (Some(fe), _) => fe.clone(),
        (None, true) => "none".to_string(),
        (None, false) => "unknown (hub not reachable from here)".to_string(),
    };
    out.push_str(&format!("active frontend of the hub: {active}\n"));
    out
}

/// `--json`: the same [`Report`], as one small object — no separate
/// derivation path, so it can never disagree with the table.
pub fn render_json(r: &Report) -> String {
    #[derive(serde::Serialize)]
    struct JsonRow<'a> {
        host: &'a str,
        declared: &'a str,
        daemon_state: &'static str,
        daemon_build: Option<&'a str>,
        daemon_host: Option<&'a str>,
        daemon_unreachable_reason: Option<&'a str>,
        /// The state of the daemon's update as this sotd read it (parsed, bounded and written again, so a later
        /// daemon's phase reads `other` and keys this build does not know are gone); null where none answered or it
        /// told none.
        daemon_update: Option<&'a UpdateState>,
        rows_total: Option<usize>,
        rows_by_phase: &'a [(String, usize)],
        rows_by_account: &'a [(String, usize)],
        /// The slugs of the Codex sessions the daemon listed as not woken by mail; empty where there are none.
        not_woken_by_mail: &'a [String],
        mail_waits_for_prompt: &'a [String],
        /// Sessions at rest whose unread mail has had no wake typed for two minutes: the slug, the wake's reason and its words.
        mail_withheld: Vec<serde_json::Value>,
        /// The hub's words for a computer that holds no link to it, since when; null elsewhere (`hub_unlinked`).
        hub_unlinked: Option<&'a str>,
        clients: Vec<serde_json::Value>,
    }
    let empty: Vec<(String, usize)> = Vec::new();
    let rows: Vec<JsonRow> = r
        .rows
        .iter()
        .map(|row| {
            let (state, build, host, reason) = match &row.daemon {
                DaemonCell::NotDeclared => ("not_declared", None, None, None),
                DaemonCell::OwnNotDialed => ("own_not_dialed", None, None, None),
                DaemonCell::NotDialable => ("not_dialable", None, None, None),
                DaemonCell::Unreachable(why) => ("unreachable", None, None, Some(why.as_str())),
                DaemonCell::Up { build, reported_host } => ("up", Some(build.as_str()), Some(reported_host.as_str()), None),
            };
            let (total, by_phase, by_account) =
                row.rows.as_ref().map(|(t, p, a)| (Some(*t), p, a)).unwrap_or((None, &empty, &empty));
            JsonRow {
                host: &row.host,
                declared: &row.declared,
                daemon_state: state,
                daemon_build: build,
                daemon_host: host,
                daemon_unreachable_reason: reason,
                daemon_update: row.update.as_ref().and_then(Option::as_ref),
                rows_total: total,
                rows_by_phase: by_phase,
                rows_by_account: by_account,
                not_woken_by_mail: &row.not_woken_by_mail,
                mail_waits_for_prompt: &row.mail_waits_for_prompt,
                mail_withheld: row
                    .mail_withheld
                    .iter()
                    .map(|(slug, reason)| {
                        let (what, todo) = crate::comm::wake::reasons::words(reason);
                        serde_json::json!({"slug": slug, "reason": reason, "words": format!("{what}. {todo}")})
                    })
                    .collect(),
                hub_unlinked: row.hub_unlinked.as_deref(),
                clients: row
                    .clients
                    .iter()
                    .map(|g| serde_json::json!({"role": g.role, "host": g.host, "count": g.count, "active": g.active}))
                    .collect(),
            }
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "rows": rows,
        "active_frontend_of_hub": r.active_frontend_of_hub,
        "hub_reachable": r.hub_reachable,
        "shared": r.shared,
        "own_hub_link": r.own_hub_link,
    }))
    .expect("Report serializes")
}

// ─── I/O: gather (the only part `report`/`render_text` above never touch) ─

/// One host's probe, run on a blocking thread (the wire client
/// (`topology::dial::dial_and_call`) is plain blocking `std::net`/
/// `std::os::unix::net` I/O, same as every other CLI caller of it), its two
/// dials together within [`PROBE_TIMEOUT`]: each dial owns its deadline, so a
/// wedged connect ends the call with an error naming the endpoint and the op,
/// and never hangs the command itself (item 4).
async fn probe_one(endpoint: String, self_host: String) -> Probe {
    match tokio::task::spawn_blocking(move || probe_blocking(&endpoint, &self_host)).await {
        Ok(probe) => probe,
        Err(_) => Probe::Unreachable("probe thread panicked".to_string()),
    }
}

fn probe_blocking(endpoint: &str, self_host: &str) -> Probe {
    // One bound for the whole probe: the rows' dial gets what the version's dial left of it.
    let began = std::time::Instant::now();
    let v = match crate::topology::dial::dial_and_call(endpoint, self_host, sot_protocol::op::VERSION_QUERY, serde_json::json!({}), PROBE_TIMEOUT) {
        Ok(v) => v,
        Err(e) => return Probe::Unreachable(e),
    };
    let res: sot_protocol::ops::VersionQueryRes = match serde_json::from_value(v) {
        Ok(r) => r,
        Err(e) => return Probe::Unreachable(format!("bad version.query reply: {e}")),
    };
    // A daemon that answers version.query but not workspace.list still
    // gets an `Up` row (build/host/clients are real) — rows just read as
    // empty rather than sinking the whole probe to `Unreachable`.
    let left = PROBE_TIMEOUT.saturating_sub(began.elapsed());
    let rows = crate::topology::dial::dial_and_call(endpoint, self_host, sot_protocol::op::WORKSPACE_LIST, serde_json::json!({}), left)
        .ok()
        .and_then(|v| serde_json::from_value::<sot_protocol::ops::WorkspaceListRes>(v).ok())
        .map(|r| r.workspaces)
        .unwrap_or_default();
    Probe::Up { build: res.daemon.app_version, reported_host: res.daemon.host, clients: res.clients, rows, update: res.daemon.update, hub_link: res.daemon.hub_link }
}

/// Every [`topology::dialable_hosts`] entry, probed concurrently (item 4:
/// probes may run concurrently inside the command) via
/// [`topology::dial_endpoints`] — the SAME resolution `sotd topology plan`
/// hands the launcher, so `sotd status` never invents a second notion of
/// "how do I reach this host." A host flagged `daemon` but excluded from
/// that list (D8: `frontend`) is not probed at all — `report` renders it
/// `NotDialable` from the declared flags alone.
async fn gather(topo: &Topology, self_host: &str) -> BTreeMap<String, Probe> {
    let mut set = tokio::task::JoinSet::new();
    for (name, endpoint) in topology::dial_endpoints(topo, self_host) {
        let self_host = self_host.to_string();
        set.spawn(async move { (name, probe_one(endpoint, self_host).await) });
    }
    let mut out = BTreeMap::new();
    while let Some(res) = set.join_next().await {
        if let Ok((name, probe)) = res {
            out.insert(name, probe);
        }
    }
    out
}

/// This computer's own link to the hub as its daemon says it, the line `sotd status` prints, or `None`. It asks the daemon
/// of this computer whatever the computer is declared: a computer declared a window's computer alone holds a link too,
/// and is not among the daemons `gather` probes.
fn own_link_line(answer: Result<serde_json::Value, String>) -> Option<String> {
    let res: sot_protocol::ops::VersionQueryRes = serde_json::from_value(answer.ok()?).ok()?;
    res.daemon.hub_link?.down.map(|d| d.line())
}

/// This computer's own link line from its own probe, `Some` when the probe settles it (an answer, or a daemon that did
/// not answer: asking again would wait out the bound a second time); `None` when no probe covers this computer.
fn own_link_from(probe: Option<&Probe>) -> Option<Option<String>> {
    match probe? {
        Probe::Up { hub_link, .. } => Some(hub_link.as_ref().and_then(|l| l.down.as_ref()).map(sot_protocol::LinkDown::line)),
        Probe::Unreachable(_) => Some(None),
    }
}

async fn own_link(me: &str) -> Option<String> {
    let (endpoint, host) = (topology::endpoint::local_endpoint(), me.to_string());
    let answer = tokio::task::spawn_blocking(move || {
        crate::topology::dial::dial_and_call(&endpoint, &host, sot_protocol::op::VERSION_QUERY, serde_json::json!({}), PROBE_TIMEOUT)
    })
    .await
    .unwrap_or_else(|_| Err("the probe thread panicked".to_string()));
    own_link_line(answer)
}

/// The line `sotd status` prints for the shared workspace: this computer's daemon's own, or why there is none.
fn shared_words(answer: Result<serde_json::Value, String>) -> String {
    match answer {
        Ok(v) => match v.get("line").and_then(serde_json::Value::as_str) {
            Some(line) => line.replace(char::is_control, " "),
            None => "shared workspace: this computer's daemon does not report one".to_string(),
        },
        Err(e) => format!("shared workspace: this computer's daemon did not say ({e})"),
    }
}

/// This computer's daemon's `shared.status` line, asked once.
async fn shared_line(me: &str) -> String {
    let (endpoint, host) = (topology::endpoint::local_endpoint(), me.to_string());
    let answer = tokio::task::spawn_blocking(move || {
        crate::topology::dial::dial_and_call(&endpoint, &host, sot_protocol::op::SHARED_STATUS, serde_json::json!({}), PROBE_TIMEOUT)
    })
    .await
    .unwrap_or_else(|_| Err("the probe thread panicked".to_string()));
    shared_words(answer)
}

/// `sotd status [--json] [--hub <alias>]`: entry point. Async (unlike `topology::cli::run`)
/// because `gather` needs the daemon's own tokio runtime for concurrency.
pub async fn run(args: &[String]) -> i32 {
    let json = args.iter().any(|a| a == "--json");
    let me = match sot_platform::host::state_dir::host_name() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("sotd status: {e}");
            return 2;
        }
    };
    let hub = args.iter().position(|a| a == "--hub").and_then(|i| args.get(i + 1));
    let topo = match topology::dial_topology(hub.map(String::as_str), &me) {
        Ok(Some(x)) => x,
        Ok(None) => {
            eprintln!("sotd status: {}", super::cli::nothing_to_dial());
            // A computer with no hosts.toml is its own hub, and its daemon still has a shared workspace to tell of.
            let line = shared_line(&me).await;
            println!("{}", if json { serde_json::json!({ "shared": line }).to_string() } else { line });
            return 2;
        }
        Err(e) => {
            eprintln!("sotd status: {e}");
            return 2;
        }
    };
    let probes = gather(&topo, &me).await;
    let mut rep = report(&topo, &probes);
    rep.shared = Some(shared_line(&me).await);
    // One ask of this computer's own daemon: its probe's answer when it was probed (its row), and a dial of its own only
    // for a computer no probe covers (declared a window's computer alone).
    rep.own_hub_link = match own_link_from(probes.get(&me)) {
        Some(known) => known,
        None => own_link(&me).await,
    };
    if json {
        println!("{}", render_json(&rep));
    } else {
        print!("{}", render_text(&rep));
    }
    0
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
