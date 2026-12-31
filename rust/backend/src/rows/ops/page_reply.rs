//! A page reply: confirmed on the window's bar, or sent at once from a page with a direct grant. Identity and text are
//! checked again before the shared typing attempt. A direct reply to a busy row is held in memory, one answer to the
//! row's question and several lines from its widgets, and the wake's tick offers the first the row's prompt again (`release`).

use std::collections::VecDeque;
use std::sync::Mutex;

use anyhow::{Context, Result};
use serde_json::{json, Value};
use sot_protocol::{op, page_reply, Frame, PageReplyReq, PageReplyRes};
use sot_protocol::reply::HandlerOutput;

use crate::comm::wake::screen::Shape;
use crate::comm::wake::{type_if_free, WakeOutcome};
use crate::daemon_log::Typed;
use crate::pages::site::verbs::Asked;
use crate::rows::run::headless::HeadlessError;
use crate::rows::work_state::{question, write_event_on_host, Event};
use crate::rows::{handle::bound_handle, Workspaces};

fn answer(req_id: u64, outcome: &str, detail: impl Into<String>) -> HandlerOutput {
    let res = PageReplyRes { outcome: outcome.into(), detail: detail.into() };
    vec![(Frame::res(req_id, op::PAGE_REPLY, json!(res)), None)]
}

pub(crate) async fn handle_page_reply(req_id: u64, payload: Value, workspaces: &Workspaces) -> Result<HandlerOutput> {
    let req: PageReplyReq = serde_json::from_value(payload).context("page.reply payload")?;
    if let Err(reason) = page_reply::check_line(&req.line) {
        return Ok(answer(req_id, "refused", reason.to_string()));
    }
    // This is an id from the bar or a page grant, never a default row or a slug fallback.
    if workspaces.resolve(Some(&req.workspace_id)).filter(|ws| ws.workspace_id == req.workspace_id).is_none() {
        return Ok(vec![(Frame::res(req_id, op::PAGE_REPLY, json!({
            "error": "unknown workspace", "code": "unknown_workspace"
        })), None)]);
    }
    if req.hold {
        let receipt = submit(workspaces.clone(), String::new(), req.workspace_id, req.handle, req.line, Asked::Standing).await?;
        return Ok(answer(req_id, receipt.outcome, receipt.detail));
    }
    let rows = workspaces.clone();
    tokio::task::spawn_blocking(move || {
        let question = Some(question_of(&req.handle).unwrap_or_default());
        let asked = Held { request_id: String::new(), workspace_id: req.workspace_id, handle: req.handle, line: req.line.into(), question, last_attempt: None };
        let (outcome, detail) = attempt(&rows, &asked);
        answer(req_id, outcome, detail)
    }).await.context("page.reply typing task")
}

/// How long a sent answer waits for the registry lock to end the question it answered. The answer is already typed, so a
/// held lock only leaves the card standing (the session's marker or stamp ends it).
const ANSWERED_LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// The event that ends the answered question: only a line known to be typed and entered ends it. An outcome that is not
/// known (`unknown`: typed, not confirmed) leaves the card, since a card that stays is the lesser fault: the session's
/// marker or stamp ends it.
fn answered(outcome: &str, question: &str) -> Option<Event> {
    (outcome == "sent" && !question.is_empty()).then(|| Event::Answered(question.to_string()))
}

/// One typing attempt through the wake's gate. An unchanged held attempt stays quiet; every final outcome is logged.
/// A `sent` answer ends the question it was given for, and only if that still stands, so a question the session replaced
/// meanwhile is untouched. Any other outcome, `unknown` included, leaves it. The log has the gate's words and how the box stood,
/// and neither the reply nor what the box holds, which the detail quotes for the person unless the reply waits on. Blocks.
fn attempt(rows: &Workspaces, held: &Held) -> (&'static str, String) {
    let Held { request_id, workspace_id, handle, line, .. } = held;
    let Tried { outcome, detail, draft, shape } = attempt_unlogged(rows, held);
    let stays = held.stays(outcome, &detail);
    if let Some(event) = answered(outcome, held.question.as_deref().unwrap_or_default()) {
        if let Err(error) = write_event_on_host(handle, &crate::rows::store::declared_host(), &event, ANSWERED_LOCK_WAIT) {
            tracing::warn!(target: "page_reply", handle = %handle, error = ?error, "the answered question could not be ended");
        }
    }
    let unchanged = held.last_attempt.as_ref().is_some_and(|(prior_outcome, prior_detail)| *prior_outcome == outcome && *prior_detail == detail);
    if !stays || !unchanged {
        tracing::info!(target: "page_reply", { request = %request_id, handle = %handle, workspace = %workspace_id,
            line = ?line, outcome, detail = %detail, read = %shape }, "page reply delivery");
    }
    (outcome, if stays { detail } else { with_draft(detail, draft.words()) })
}

/// What one attempt came to: the outcome, its detail in the gate's or the program's words, and, where a screen was read, what a refusal
/// found in the box and how the box stood.
#[derive(Default)]
struct Tried {
    outcome: &'static str,
    detail: String,
    draft: Typed,
    shape: Shape,
}

/// The refusal of an answer whose question is not the one its row asks, which no page is told in other words.
const QUESTION_CHANGED: &str = "question_changed: the row's question is not the one answered";

fn attempt_unlogged(rows: &Workspaces, Held { workspace_id, handle, line, question, .. }: &Held) -> Tried {
    let early = |outcome, detail: &str| Tried { outcome, detail: detail.into(), ..Tried::default() };
    let Some(ws) = rows.resolve(Some(workspace_id)).filter(|ws| ws.workspace_id == *workspace_id) else {
        return early("refused", "row_gone");
    };
    if handle.is_empty() || bound_handle(&ws, &rows.list()) != *handle {
        return early("refused", "handle_changed");
    }
    if ws.runtime != "capsule" || ws.agent() != "claude" {
        return early("refused", "not_typeable");
    }
    let Some(root) = sot_platform::host::state_dir::sot_state_dir() else {
        return early("not_ready", "could not resolve the state folder");
    };
    let Some(home) = crate::comm::sot_comm_home() else {
        return early("not_free", "could not resolve the Stop hook registry");
    };
    let state_dir = crate::rows::spawn::state_root::state_dir_for(&root, workspace_id);
    if crate::rows::run::probe::phase_of(&state_dir) != "ready" {
        return early("not_ready", "the row is not Ready");
    }
    let admit = || {
        let current = rows.resolve(Some(workspace_id))
            .filter(|row| row.workspace_id == *workspace_id).ok_or("handle_changed")?;
        if bound_handle(&current, &rows.list()) != *handle {
            return Err("handle_changed");
        }
        if current.runtime != "capsule" || current.agent() != "claude" {
            return Err("not_typeable");
        }
        if crate::rows::run::probe::phase_of(&state_dir) != "ready" {
            return Err("the row is not Ready");
        }
        // An answer is for the question it was given for and for no other, also where that one is replaced as the prompt is watched.
        match question.as_ref().map(|given| question_of(handle).map(|stands| question::same(&stands, given))) {
            Some(Ok(false)) => Err(QUESTION_CHANGED),
            Some(Err(())) => Err("could not read the row's question"),
            _ => Ok(()),
        }
    };
    delivery(type_if_free(&home, &state_dir, handle, line.words(), &admit).map(|attempt| attempt.outcome))
}

fn delivery(result: std::result::Result<WakeOutcome, HeadlessError>) -> Tried {
    let unread = |outcome, detail| Tried { outcome, detail, ..Tried::default() };
    match result {
        Ok(WakeOutcome::Woke) => unread("sent", "the marked line and Enter were recorded".into()),
        Ok(WakeOutcome::NotFree { reason: QUESTION_CHANGED, .. }) => unread("refused", QUESTION_CHANGED.into()),
        Ok(WakeOutcome::NotFree { reason, shape, draft }) => Tried { outcome: "not_free", detail: reason.into(), draft, shape },
        Ok(WakeOutcome::TypedNoEnter { reason, shape }) => Tried { shape, ..unread("typed_not_sent", reason.into()) },
        Ok(WakeOutcome::EnterRefused { detail }) => unread("typed_not_sent", detail),
        Ok(WakeOutcome::Unconfirmed { step: "text", detail }) => unread("not_free", detail),
        Ok(WakeOutcome::Unconfirmed { detail, .. }) | Ok(WakeOutcome::TextUnknown { detail }) => unread("unknown", detail),
        Ok(WakeOutcome::RunChanged) => unread("not_free", "the row's run changed".into()),
        Err(error) if error.submitted => unread("unknown", format!("{}: {}", error.phase, error.detail)),
        Err(error) => unread("not_free", format!("{}: {}", error.phase, error.detail)),
    }
}

/// The longest quote of a draft in a refusal, in characters, and what stands before it.
const DRAFT_QUOTED: usize = 40;
const BOX_HOLDS: &str = "; the box holds \"";

/// The gate's reason, and for a draft what the box holds, quoted and cut at [`DRAFT_QUOTED`] characters, a control or
/// direction character shown as U+FFFD: the person sees their stray text, not the suggestion Claude Code draws dim
/// beside it (PAGE-REPLY-DRAFT-SAYS-WHAT: a typed "w" beside a suggestion read as "unsent text" was taken for the
/// suggestion).
fn with_draft(reason: String, draft: &str) -> String {
    if refusal_name(&reason) != "draft" || draft.is_empty() {
        return reason;
    }
    let shown: String = draft.chars().take(DRAFT_QUOTED)
        .map(|c| if sot_protocol::page_reply::unsafe_char(c) { '\u{fffd}' } else { c }).collect();
    let cut = if draft.chars().count() > DRAFT_QUOTED { "\u{2026}" } else { "" };
    format!("{reason}{BOX_HOLDS}{shown}{cut}\"")
}

/// A direct reply a busy row keeps until its prompt frees.
#[derive(Clone)]
struct Held {
    request_id: String,
    workspace_id: String,
    handle: String,
    line: Typed,
    /// The line its row asked when the page answered, whole, empty for none; `None` for a line from a widget, which answers no question.
    question: Option<String>,
    /// Set from when it waits, and its page was told so.
    last_attempt: Option<(&'static str, String)>,
}

impl Held {
    fn is_answer(&self) -> bool {
        self.question.is_some()
    }

    /// Whether the reply waits on after this outcome: at a busy row, and, for a widget's line that waits already, at a person's text and
    /// at a dialog too. Its page was told that the session gets it and asks no more, where a card shows what became of an answer.
    fn stays(&self, outcome: &str, detail: &str) -> bool {
        matches!(outcome, "not_free" | "not_ready") && (refusal_name(detail) == "busy" || !self.is_answer() && self.last_attempt.is_some())
    }
}

/// What a direct reply came to, by its request id: `sent`, `held`, `refused` or `unknown`, and why.
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct Receipt {
    pub request_id: String,
    pub workspace_id: String,
    pub handle: String,
    pub outcome: &'static str,
    pub detail: String,
}

/// Memory only: a daemon restart drops a held reply, and its page then finds no receipt for it and shows unknown.
/// In the order they came: at most one answer of a row, and [`WIDGET_LINES`] lines of its widgets.
static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());
const WIDGET_LINES: usize = 8;
static RECEIPTS: Mutex<VecDeque<Receipt>> = Mutex::new(VecDeque::new());
const RECEIPTS_KEPT: usize = 64;

/// The receipts the pages read, newest last.
pub(crate) fn receipts() -> Vec<Receipt> {
    RECEIPTS.lock().unwrap_or_else(|p| p.into_inner()).iter().cloned().collect()
}

/// A direct reply: typed at once at a free prompt, else held for the wake's tick. A request id already answered gets
/// its receipt again and types nothing. One that names another question than the row asks is refused before anything else,
/// so it ends no answer that waits. A widget's, which answers nothing, leaves the row's question as it is, and goes behind what
/// waits for the row already.
pub(crate) async fn submit(rows: Workspaces, request_id: String, workspace_id: String, handle: String, line: String, asked: Asked) -> Result<Receipt> {
    let request_id = if request_id.is_empty() { minted_id() } else { request_id };
    if let Some(done) = receipts().into_iter().rev().find(|r| r.request_id == request_id) {
        return Ok(done);
    }
    if let Err(reason) = page_reply::check_line(&line) {
        return Ok(record(Receipt { request_id, workspace_id, handle, outcome: "refused", detail: reason.to_string() }));
    }
    tokio::task::spawn_blocking(move || {
        let question = (!matches!(asked, Asked::Nothing)).then(|| question_of(&handle).unwrap_or_default());
        let other = matches!((&asked, &question), (Asked::Named(name), Some(stands)) if !question::named(name, stands));
        let held = Held { request_id, workspace_id, handle, line: line.into(), question, last_attempt: None };
        if other {
            return settle(held, "refused", QUESTION_CHANGED.into());
        }
        if held.is_answer() {
            supersede(&held);
        } else if all_held().iter().any(|h| h.workspace_id == held.workspace_id) {
            return settle(held, "not_free", "others wait before it".into());
        }
        let (outcome, detail) = attempt(&rows, &held);
        settle(held, outcome, detail)
    }).await.context("page reply submission")
}

/// The wake's tick: the first reply that waits for each row gets one attempt, which refuses an answer whose question has changed since.
pub(crate) async fn release(rows: &Workspaces) {
    let first = firsts(all_held().clone());
    for held in first {
        let rows = rows.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let (outcome, detail) = attempt(&rows, &held);
            settle(held, outcome, detail);
        }).await;
    }
}

fn all_held() -> std::sync::MutexGuard<'static, Vec<Held>> {
    HELD.lock().unwrap_or_else(|p| p.into_inner())
}

/// What each row is offered at a tick: the answer to its question, else the line that came first.
fn firsts(mut held: Vec<Held>) -> Vec<Held> {
    held.sort_by(|a, b| (&a.workspace_id, !a.is_answer()).cmp(&(&b.workspace_id, !b.is_answer())));
    held.dedup_by(|next, first| next.workspace_id == first.workspace_id);
    held
}

/// A newer answer for a row ends the one it holds.
fn supersede(new: &Held) {
    let old = {
        let mut all = all_held();
        let at = all.iter().position(|h| h.is_answer() && h.workspace_id == new.workspace_id && h.request_id != new.request_id);
        at.map(|at| all.remove(at))
    };
    if let Some(old) = old {
        record(receipt(&old, "refused", "superseded: a newer reply replaced it".into()));
    }
}

/// A reply that waits keeps its place, or takes the last one while there is one; anything else ends it with its receipt.
fn settle(mut held: Held, outcome: &'static str, detail: String) -> Receipt {
    let stays = held.stays(outcome, &detail);
    let mut all = all_held();
    let at = all.iter().position(|h| h.request_id == held.request_id);
    if stays {
        let waited = held.last_attempt.replace((outcome, detail.clone())).is_some();
        let beside = all.iter().filter(|h| h.workspace_id == held.workspace_id && h.is_answer() == held.is_answer()).count();
        match at {
            Some(at) => all[at] = held.clone(),
            None if held.is_answer() && (waited || beside > 0) => {
                return record(receipt(&held, "refused", "superseded: a newer reply replaced it".into()));
            }
            None if beside >= WIDGET_LINES => {
                let words = format!("the session has {beside} answers from widgets waiting; send this one again once it has had some");
                return record(receipt(&held, "refused", words));
            }
            None => all.push(held.clone()),
        }
        return record(receipt(&held, "held", detail));
    }
    if let Some(at) = at {
        all.remove(at);
    }
    drop(all);
    let (outcome, detail) = match outcome {
        "sent" | "unknown" | "refused" => (outcome, detail),
        "not_free" | "not_ready" => ("refused", format!("{}: {detail}", refusal_name(&detail))),
        other => ("refused", format!("{other}: {detail}")),
    };
    record(receipt(&held, outcome, detail))
}

/// The gate's own words, before any quote ([`with_draft`]).
fn gate_words(reason: &str) -> &str {
    reason.split_once(BOX_HOLDS).map_or(reason, |(gate, _)| gate)
}

/// The gate's refusals that waiting does not clear: the person's unsent text (in the box, or the cursor past the prompt
/// after it), and a screen with no input box (a dialog). Read from [`gate_words`].
fn refusal_name(reason: &str) -> &'static str {
    match gate_words(reason) {
        "input not empty" | "cursor not at the prompt" => "draft",
        "not in an input box" => "dialog",
        _ => "busy",
    }
}

fn receipt(held: &Held, outcome: &'static str, detail: String) -> Receipt {
    Receipt { request_id: held.request_id.clone(), workspace_id: held.workspace_id.clone(), handle: held.handle.clone(), outcome, detail }
}

/// Every receipt passes here, so the log says once why a reply waits and once why it ends, with no quote of the box.
fn record(receipt: Receipt) -> Receipt {
    let Receipt { request_id, workspace_id, handle, outcome, detail } = &receipt;
    let mut all = RECEIPTS.lock().unwrap_or_else(|p| p.into_inner());
    if !all.iter().any(|r| (&r.request_id, r.outcome) == (request_id, *outcome)) {
        tracing::info!(target: "page_reply", request = %request_id, handle = %handle, workspace = %workspace_id, outcome, why = %gate_words(detail), "page reply receipt");
    }
    all.retain(|r| r.request_id != *request_id);
    all.push_back(receipt.clone());
    while all.len() > RECEIPTS_KEPT { all.pop_front(); }
    receipt
}

/// An id for a reply whose sender named none: unique within this daemon's run, which is as long as a receipt lives.
fn minted_id() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    format!("daemon-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// The question the handle's session declared, as the registry holds it. Blocks.
fn question_of(handle: &str) -> std::result::Result<String, ()> {
    let agents = crate::comm::registry::registry::try_read_comm_agents().map_err(drop)?;
    Ok(agents.get(handle).and_then(|e| e.get("question")).and_then(Value::as_str).unwrap_or_default().to_string())
}

#[cfg(test)]
#[path = "page_reply_tests.rs"]
mod tests;
