//! session.widget: a session sets or clears its own row's widget, in memory, never refused for pace or size.

use anyhow::Result;
use serde_json::json;
use sot_protocol::op;
use sot_protocol::reply::HandlerOutput;
use sot_protocol::{Frame, SessionWidgetReq, SessionWidgetRes};

use crate::rows::Workspaces;

fn refused(req_id: u64, code: &str, words: &str) -> HandlerOutput {
    vec![(Frame::res(req_id, op::SESSION_WIDGET, json!({ "error": words, "code": code })), None)]
}

/// The Unix second now, the widget's time: the daemon's clock, never the caller's.
fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `session.widget` (rows' contract, Widget): `{"by": {"row"}, "set": {label, form, ...}}` keeps the widget of the row the
/// asker runs in, and `{"by": {"row"}, "clear": true}` drops it. The row is the request's one name, so a request holds
/// no way to set another session's widget. A set is bounded by the wire type's own function and kept, whatever its pace
/// or length; the refusals are `bad_request` (not exactly one of `set` and `clear`, or a progress with a number JSON cannot
/// carry), `unknown_workspace`, and `not_running` (no session runs in that row, so a widget would belong to none). It
/// waits on memory alone, so it runs in the connection's loop and sets apply in the order sent.
pub(crate) fn handle_session_widget(req_id: u64, payload: serde_json::Value, workspaces: &Workspaces) -> Result<HandlerOutput> {
    let req: SessionWidgetReq = match serde_json::from_value(payload) {
        Ok(req) => req,
        Err(e) => return Ok(refused(req_id, "bad_request", &format!("session.widget: {e}"))),
    };
    // The row's name in words, as the caller wrote it: `row_or_reply` would print the `Option` it was given.
    let Some(ws) = workspaces.resolve(Some(&req.by.row)) else {
        return Ok(refused(req_id, "unknown_workspace", &format!("unknown workspace: {}", req.by.row)));
    };
    match (req.set, req.clear) {
        (Some(set), false) => match ws.set_widget(set, now_secs()) {
            Ok(Some(_)) => {}
            Ok(None) => return Ok(refused(req_id, "bad_request", "a progress needs finite numbers")),
            Err(_) => return Ok(refused(req_id, "not_running", "no session runs in this row, so there is no widget to set")),
        },
        (None, true) => ws.clear_widget(),
        _ => return Ok(refused(req_id, "bad_request", "session.widget takes exactly one of `set` and `clear`")),
    }
    Ok(vec![(Frame::res(req_id, op::SESSION_WIDGET, serde_json::to_value(SessionWidgetRes { ok: true })?), None)])
}

#[cfg(test)]
#[path = "widget_tests.rs"]
mod tests;
