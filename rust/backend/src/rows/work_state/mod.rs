//! Work-state: the facts a row's session and the daemon set on the row's comm registry entry, the one reduction that
//! turns them into the state the window shows, the one write every setter takes ([`write_event`]), and the window's
//! and pages' reads ([`shown_of`], [`states`]). The contract is rows' (rows/CLAUDE.md, work-state).

pub(crate) mod cli;
pub(crate) mod dialog;
pub(crate) mod poll;
pub(crate) mod question;
mod session_project;

pub(crate) use session_project::project_of;

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value};

use crate::comm::registry::registry::{edit_entry, host_matches, iso8601_utc_now, EditError};
use crate::rows::handle::bound_handle;
use crate::rows::Workspace;

/// Who started a turn: the `floor` fact's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    User,
    Machine,
}

impl Origin {
    fn floor_value(self) -> &'static str {
        match self {
            Origin::User => "user",
            Origin::Machine => "machine",
        }
    }
}

/// A session's own word on its state: `comm-status.sh working|idle|blocked|waiting|done`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Declaration {
    Working,
    Idle,
    Blocked,
    Waiting,
    Done,
}

/// One write of work-state facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// A prompt is submitted: sets `floor` to its origin, except that a machine's prompt leaves a person's floor as it is (a
    /// notification Claude Code queues into a person's running turn is no new turn, inferred from one probe and not
    /// confirmed); a machine prompt over a person's floor still ends a dialog. A person's prompt reads a result and
    /// leaves a standing question as it is.
    Prompt(Origin),
    /// The person's answer to the question reached the session by a door that proves it is one (the daemon typed a card's
    /// or a decision page's answer into the pane; Claude Code's question dialog was answered), with the text of the
    /// question it answered: that question goes, only if the row's question still is it, so a question the session
    /// replaced meanwhile, or one a text-less answer names, stands.
    Answered(String),
    /// The turn that runs is a machine's, whatever the floor said: sets `floor` to `machine` and clears nothing else. The
    /// Stop hook's correction of a stale `user` floor, and the join of the session whose turn it is, send it.
    MachineTurn,
    /// A turn ends: `done` when a person's turn ended with nothing else pending; the floor and any dialog go.
    Stop,
    /// A matching Codex root turn ended without a Stop.
    Interrupt,
    /// A dialog that waits on a person shows (a Codex hook's, or the daemon's read of a Claude screen).
    Dialog(String),
    /// The dialog is gone.
    Resumed,
    /// A busy turn's heartbeat: restamps the time of a row whose turn runs, and sets no fact.
    Tick,
    /// A person looked at the row (`workspace.activate` with `read: true`): clears `done`, restamps nothing.
    Read,
    /// A declaration, with its text when one was given; `None` keeps the last line (`note`).
    Declare(Declaration, Option<String>),
}

/// A question or a wait with no text of its own: nothing is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Refused;

/// Whether `entry` holds `key` with a value that is not null (jq's `.key != null`).
fn is_set(entry: &Map<String, Value>, key: &str) -> bool {
    entry.get(key).is_some_and(|v| !v.is_null())
}

fn text_of<'a>(entry: &'a Map<String, Value>, key: &str) -> &'a str {
    entry.get(key).and_then(Value::as_str).unwrap_or("")
}

/// The state the facts reduce to, by precedence: a dialog, a question while no turn runs, a turn, a wait, done, idle.
fn reduce_state(entry: &Map<String, Value>) -> &'static str {
    if is_set(entry, "dialog") || (is_set(entry, "question") && !is_set(entry, "floor")) {
        "blocked"
    } else if is_set(entry, "floor") {
        "working"
    } else if is_set(entry, "waiting") {
        "waiting"
    } else if entry.get("done") == Some(&Value::Bool(true)) {
        "done"
    } else {
        "idle"
    }
}

/// `state` and `summary` from the facts: the one reduction (rows/CLAUDE.md, work-state).
fn reduce(entry: &mut Map<String, Value>) {
    let state = reduce_state(entry);
    let summary = if is_set(entry, "dialog") {
        entry.get("dialog").cloned().unwrap_or(Value::Null)
    } else if state == "blocked" {
        entry.get("question").cloned().unwrap_or(Value::Null)
    } else if state == "waiting" {
        entry.get("waiting").cloned().unwrap_or(Value::Null)
    } else {
        entry.get("note").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| Value::String(String::new()))
    };
    entry.insert("state".into(), Value::String(state.into()));
    entry.insert("summary".into(), summary);
}

fn set(entry: &mut Map<String, Value>, key: &str, text: &str) {
    entry.insert(key.into(), Value::String(text.into()));
}

fn drop_keys(entry: &mut Map<String, Value>, keys: &[&str]) {
    for k in keys {
        entry.remove(*k);
    }
}

/// Apply `event` to one registry entry at `now`, re-reducing its state; whether the entry changed and must be written.
/// A `blocked` or `waiting` with no text, on an entry whose question or wait has none of its own, is [`Refused`], as is
/// a dialog with no text.
pub(crate) fn apply_event(entry: &mut Map<String, Value>, event: &Event, now: &str) -> Result<bool, Refused> {
    match event {
        Event::Tick => {
            if !is_set(entry, "floor") {
                return Ok(false);
            }
            set(entry, "status_at", now);
            set(entry, "last_seen", now);
            return Ok(true);
        }
        Event::Read => {
            if !entry.contains_key("done") {
                return Ok(false);
            }
            entry.remove("done");
            let state = reduce_state(entry);
            set(entry, "state", state);
            return Ok(true);
        }
        Event::Dialog(text) if text.is_empty() => return Err(Refused),
        Event::Answered(asked) if !is_set(entry, "question") || !question::same(text_of(entry, "question"), asked) => return Ok(false),
        Event::Declare(d @ (Declaration::Blocked | Declaration::Waiting), text) if text.as_deref().unwrap_or("").is_empty() => {
            let own = if *d == Declaration::Blocked { "question" } else { "waiting" };
            if text_of(entry, own).chars().all(|c| c == '\n') {
                return Err(Refused);
            }
        }
        _ => {}
    }
    drop_keys(entry, &["turn_origin", "sticky", "sticky_at"]);
    match event {
        Event::Prompt(origin) => {
            entry.remove("dialog");
            // The floor names who started the running turn, so a machine prompt cannot take a person's turn.
            if *origin == Origin::User || text_of(entry, "floor") != "user" {
                set(entry, "floor", origin.floor_value());
            }
            if *origin == Origin::User {
                entry.remove("done");
            }
        }
        Event::Answered(_) => {
            entry.remove("question");
        }
        Event::MachineTurn => {
            entry.remove("dialog");
            set(entry, "floor", Origin::Machine.floor_value());
        }
        Event::Stop => {
            if text_of(entry, "floor") == "user" && !is_set(entry, "question") && !is_set(entry, "waiting") {
                entry.insert("done".into(), Value::Bool(true));
            }
            drop_keys(entry, &["floor", "stop_at", "dialog"]);
        }
        Event::Interrupt => drop_keys(entry, &["floor", "stop_at", "dialog"]),
        Event::Dialog(text) => set(entry, "dialog", text),
        Event::Resumed => {
            entry.remove("dialog");
        }
        // A question's or a wait's text supersedes the older line, which goes; neither copies its text into `note`.
        Event::Declare(Declaration::Blocked, text) => {
            if let Some(t) = text.as_deref().filter(|t| !t.is_empty()) {
                set(entry, "question", t);
                entry.remove("note");
            }
        }
        Event::Declare(Declaration::Waiting, text) => {
            if let Some(t) = text.as_deref().filter(|t| !t.is_empty()) {
                set(entry, "waiting", t);
                entry.remove("note");
            }
            entry.remove("question");
        }
        Event::Declare(Declaration::Done, text) => {
            if let Some(t) = text {
                set(entry, "note", t);
            }
            entry.insert("done".into(), Value::Bool(true));
            drop_keys(entry, &["question", "waiting"]);
        }
        Event::Declare(Declaration::Working | Declaration::Idle, text) => {
            if let Some(t) = text {
                set(entry, "note", t);
            }
            drop_keys(entry, &["question", "waiting", "done"]);
        }
        Event::Tick | Event::Read => unreachable!("answered above"),
    }
    reduce(entry);
    set(entry, "status_at", now);
    set(entry, "last_seen", now);
    Ok(true)
}

/// What [`write_event`] did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stamped {
    Written,
    OtherTurn,
    /// The event changed nothing (a tick with no turn running, a read with nothing to clear).
    Unchanged,
    /// No registry, or no entry for the handle: nothing to stamp.
    NoEntry,
}

/// Why [`write_event`] wrote nothing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum StampError {
    Refused,
    Registry(EditError),
}

/// The one write: `event` applied to `.agents[handle]` under the registry lock, waiting at most `lock_wait` for it.
pub(crate) fn write_event(handle: &str, event: &Event, lock_wait: Duration) -> Result<Stamped, StampError> {
    write_hook_event(handle, event, lock_wait, None, false)
}

fn complete_pair(pair: &Value) -> bool {
    pair.as_array().is_some_and(|ids| ids.len() == 2 && ids.iter().all(|v| v.as_str().is_some_and(|s| !s.is_empty())))
}

pub(crate) fn codex_turn(raw: &str) -> Option<Value> {
    serde_json::from_str(raw).ok().filter(complete_pair)
}

/// None means there is no complete pair to compare on one side or the other.
pub(crate) fn owner_matches(entry: &Map<String, Value>, turn: Option<&Value>) -> Option<bool> {
    Some(turn? == entry.get("codex_turn").filter(|owner| complete_pair(owner))?)
}

/// Only canonical UUIDv7 turn ids with different millisecond clocks prove that an event predates the owner.
pub(crate) fn older_turn(entry: &Map<String, Value>, turn: Option<&Value>) -> bool {
    let millis = |pair: &Value| {
        let text = pair[1].as_str()?;
        let id = uuid::Uuid::try_parse(text).ok()?;
        (complete_pair(pair) && text.len() == 36 && id.get_version_num() == 7 && id.get_variant() == uuid::Variant::RFC4122).then(|| id.as_u128() >> 80)
    };
    turn.and_then(millis).zip(entry.get("codex_turn").and_then(millis)).is_some_and(|(event, owner)| event < owner)
}

fn write_hook_event(
    handle: &str, event: &Event, lock_wait: Duration, turn: Option<&Value>, root_prompt: bool,
) -> Result<Stamped, StampError> {
    let now = iso8601_utc_now();
    match edit_entry(handle, lock_wait, |entry| {
        let owner = owner_matches(entry, turn);
        if (!root_prompt && owner == Some(false) && older_turn(entry, turn)) || (matches!(event, Event::Interrupt) && owner != Some(true)) {
            return (Ok(Stamped::OtherTurn), false);
        }
        match apply_event(entry, event, &now) {
            Ok(true) => {
                // Only an interrupt matching the root owner passed the check above. Its session can accept
                // queued messages but will leave them waiting until another turn completes.
                if root_prompt {
                    entry.remove("codex_interrupted");
                } else if let (Event::Interrupt, Some(pair)) = (event, turn) {
                    entry.insert("codex_interrupted".into(), pair[0].clone());
                }
                if let Some(turn) = turn.filter(|_| root_prompt) {
                    entry.insert("codex_turn".into(), turn.clone());
                } else if root_prompt || (owner == Some(true) && matches!(event, Event::Stop | Event::Interrupt)) {
                    entry.remove("codex_turn");
                }
                (Ok(Stamped::Written), true)
            }
            Ok(false) => (Ok(Stamped::Unchanged), false),
            Err(refused) => (Err(refused), false),
        }
    }) {
        Ok(None) => Ok(Stamped::NoEntry),
        Ok(Some(result)) => result.map_err(|Refused| StampError::Refused),
        Err(e) => Err(StampError::Registry(e)),
    }
}

/// The same write as [`write_event`] for an entry of `host` only: the daemon's own writes name the computer whose rows
/// they are, so a same-named entry of another computer in the shared registry is never touched (`NoEntry`).
pub(crate) fn write_event_on_host(handle: &str, host: &str, event: &Event, lock_wait: Duration) -> Result<Stamped, StampError> {
    let now = iso8601_utc_now();
    match edit_entry(handle, lock_wait, |entry| {
        if !host_matches(&Value::Object(entry.clone()), host) {
            return (Ok(Stamped::NoEntry), false);
        }
        match apply_event(entry, event, &now) {
            Ok(true) => (Ok(Stamped::Written), true),
            Ok(false) => (Ok(Stamped::Unchanged), false),
            Err(refused) => (Err(refused), false),
        }
    }) {
        Ok(None) => Ok(Stamped::NoEntry),
        Ok(Some(result)) => result.map_err(|Refused| StampError::Refused),
        Err(e) => Err(StampError::Registry(e)),
    }
}

/// The read-clear's lock bound: `workspace.activate` waits for it inline, so it is short; a person's next look retries.
const READ_LOCK_WAIT: Duration = Duration::from_secs(1);

/// A person looked at row `ws` (`workspace.activate` with `read: true`): its `done` fact cleared through
/// [`write_event_on_host`], on its bound handle's entry and only an entry of `host`. Best-effort: a held lock or an
/// unreadable registry is a no-op the next look retries. Blocks: run it on a blocking thread.
pub(crate) fn read_clear(ws: &Workspace, rows: &[Arc<Workspace>], host: &str) {
    let handle = bound_handle(ws, rows);
    if handle.is_empty() {
        return;
    }
    // A cheap unlocked filter: only this host's entry with a `done` fact is worth the lock.
    let worth = crate::comm::registry::registry::read_comm_agents()
        .and_then(|a| a.get(&handle).cloned())
        .is_some_and(|e| host_matches(&e, host) && e.get("done").is_some());
    if !worth {
        return;
    }
    let _ = write_event_on_host(&handle, host, &Event::Read, READ_LOCK_WAIT);
}

/// What the window shows for one row: its state, its summary and the time it was set, each `""` when unknown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shown {
    pub state: String,
    pub summary: String,
    pub status_at: String,
    /// Kept in the poll comparison even when two stamps share a second. Only the list checks the binding.
    pub interrupted_session: Option<String>,
    /// The comm wake's memory, not the registry's ([`Workspace::mail_withheld`]): kept here so the poll tells a window
    /// when the mark appears, changes its reason or goes, as it does for the registry's facts.
    pub mail_withheld: Option<&'static str>,
}

/// The registry entry of row `ws`: from `agents` through the row's bound handle, and only an entry of `host`.
fn entry_of<'a>(ws: &Workspace, rows: &[Arc<Workspace>], agents: Option<&'a Value>, host: &str) -> Option<&'a Value> {
    let handle = bound_handle(ws, rows);
    if handle.is_empty() {
        return None;
    }
    agents.and_then(|a| a.get(&handle)).filter(|e| host_matches(e, host))
}

/// Whether a turn runs in row `ws`: its entry carries the `floor` fact, which a turn's start sets and its end or an
/// interrupt drops (a dialog during a turn keeps it). False when the row has no entry of `host`, so a session that never
/// joined reads as at rest.
pub(crate) fn turn_runs(ws: &Workspace, rows: &[Arc<Workspace>], agents: Option<&Value>, host: &str) -> bool {
    entry_of(ws, rows, agents, host).and_then(Value::as_object).is_some_and(|entry| is_set(entry, "floor"))
}

/// The window's read: what row `ws` shows, from `agents` (the registry's `.agents`, read once per caller) through the row's
/// bound handle, and only from an entry of `host`, so another host's same-named entry never colors this host's row.
pub(crate) fn shown_of(ws: &Workspace, rows: &[Arc<Workspace>], agents: Option<&Value>, host: &str) -> Shown {
    let mail_withheld = ws.mail_withheld();
    let Some(entry) = entry_of(ws, rows, agents, host).and_then(Value::as_object) else { return Shown { mail_withheld, ..Shown::default() } };
    let field = |k: &str| entry.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let interrupted_session = entry.get("codex_interrupted").and_then(Value::as_str)
        .filter(|_| !is_set(entry, "floor")).map(str::to_owned);
    Shown { state: field("state"), summary: field("summary"), status_at: field("status_at"), interrupted_session, mail_withheld }
}

/// The page view of this daemon's registry sessions, including sessions outside any row, then each session a connected
/// window's computer declared that the registry does not hold, sorted by handle. The server supplies a fresh registry
/// read on a blocking thread, as it does for the window's read.
///
/// A declared session has no row, options or page here: its answer and its page live on its own computer, so its card
/// says where it waits and offers nothing this daemon could not deliver.
pub(crate) fn states(
    rows: &[Arc<Workspace>], agents: &serde_json::Map<String, Value>, host: &str,
    declared: &[(String, sot_protocol::DeclaredSession)],
) -> Vec<crate::pages::site::verbs::PageRow> {
    let mut out = Vec::new();
    for (handle, entry) in agents.iter().filter(|(_, entry)| host_matches(entry, host)) {
        let field = |k: &str| entry.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let parts = question::parts(&field("question"));
        // Only a question's own `Page:` is a page the Queue opens; a clause on any other line (a done or waiting
        // summary) is dropped from the summary and offers nothing (the maintainer, 2026-12-01: the Queue is for decisions).
        let summary = question::split_page(&field("summary")).0.trim().to_string();
        let ws = rows.iter().find(|ws| bound_handle(ws, rows) == *handle);
        let row = ws.map(|ws| ws.workspace_id.clone()).unwrap_or_default();
        let widgets = ws.map(|ws| ws.widgets()).unwrap_or_default();
        out.push(crate::pages::site::verbs::PageRow {
            handle: handle.clone(), host: field("host"), repo: field("repo"), row,
            state: field("state"), summary, question: parts.question,
            options: parts.options, recommend: parts.recommend, page: parts.page,
            waiting: field("waiting"), status_at: field("status_at"), last_seen: field("last_seen"),
            project: project_of(ws.map(|ws| &**ws)), widget: None, widgets,
        });
    }
    for (computer, session) in declared {
        if out.iter().any(|row| row.handle == session.handle) { continue; }
        let (summary, _) = question::split_page(&session.summary);
        let question = if session.state == "blocked" { question::parts(&session.summary).question } else { String::new() };
        out.push(crate::pages::site::verbs::PageRow {
            handle: session.handle.clone(), host: computer.clone(), repo: String::new(), row: String::new(),
            state: session.state.clone(), summary: summary.trim().to_string(), question,
            options: Vec::new(), recommend: String::new(), page: String::new(),
            waiting: String::new(), status_at: session.status_at.clone(), last_seen: String::new(),
            project: session.project.clone(), widgets: session.widgets.clone(),
            // A computer of an older release says its one widget and no list.
            widget: session.widget.clone().filter(|_| session.widgets.is_empty()),
        });
    }
    // Cut together as the list's are, so that many long series make no long answer, which the Queue page asks every 3 s.
    sot_protocol::fit_widgets(&mut out.iter_mut().map(|row| &mut row.widgets).collect::<Vec<_>>());
    for row in &mut out {
        row.widget = sot_protocol::one_widget(&row.widgets).or(row.widget.take());
    }
    out.sort_by(|a, b| a.handle.cmp(&b.handle));
    out
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
