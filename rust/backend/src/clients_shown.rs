//! What a window shows: the report each window connection sends (`fe.shown`), kept on that connection's roster entry and
//! ended with it, and the read of the window in use's report (`fe.shown.read`), answered from memory with the report's
//! age and the window's last use. The window in use is `ClientsSnapshot::in_use`'s, the rule `docs` and `open-url` follow.

use anyhow::{Context, Result};
use serde_json::json;
use sot_protocol::ops::{op, shown_code, FeShownReadRes, FeShownReq, FeShownRes, ShownPreview, ShownRow, ShownRowRead};
use sot_protocol::reply::HandlerOutput;
use sot_protocol::Frame;

use super::Clients;
use crate::files::ID_PREFIX;
use crate::rows::{Workspace, Workspaces};

/// One refusal as the standard error payload: the daemon's words and a `shown_code`.
fn refusal(req_id: u64, op: &str, code: &str, words: String) -> HandlerOutput {
    vec![(Frame::res(req_id, op, json!({ "error": words, "code": code })), None)]
}

/// `fe.shown`: store this connection's report, replacing its earlier one. Only a window's connection may report
/// (`window` is `Shared.window`, `clients::window_name`'s one definition); any other is answered `not_a_window` and
/// stores nothing, and the role is its own declaration, so this is attribution among one account's programs, not a
/// security boundary.
pub fn handle_fe_shown(
    req_id: u64,
    clients: &Clients,
    serial: u64,
    window: bool,
    payload: serde_json::Value,
) -> Result<HandlerOutput> {
    if !window {
        let words = "only a window reports what it shows".to_string();
        return Ok(refusal(req_id, op::FE_SHOWN, shown_code::NOT_A_WINDOW, words));
    }
    let req: FeShownReq = serde_json::from_value(payload).context("fe.shown payload")?;
    clients.declare_shown(serial, req);
    Ok(vec![(
        Frame::res(req_id, op::FE_SHOWN, serde_json::to_value(FeShownRes { ok: true })?),
        None,
    )])
}

/// `fe.widgets`: store the other computers' sessions with widgets that this window tells, in place of its last; from a window alone, as
/// `fe.shown` is.
pub fn handle_fe_widgets(req_id: u64, clients: &Clients, serial: u64, window: bool, payload: serde_json::Value) -> Result<HandlerOutput> {
    if !window {
        let words = "only a window tells the widgets of other computers' sessions".to_string();
        return Ok(refusal(req_id, op::FE_WIDGETS, shown_code::NOT_A_WINDOW, words));
    }
    let req: sot_protocol::FeWidgetsReq = serde_json::from_value(payload).context("fe.widgets payload")?;
    clients.declare_widgets(serial, req.sessions);
    Ok(vec![(Frame::res(req_id, op::FE_WIDGETS, serde_json::to_value(sot_protocol::FePresenceRes { ok: true })?), None)])
}

/// `fe.shown.read`: what the window in use shows, or why that is not known: `no_window`, `away` (the window used last is
/// on another computer and not connected now) or `no_report` (the window in use has sent none).
pub fn handle_fe_shown_read(req_id: u64, clients: &Clients, workspaces: &Workspaces) -> Result<HandlerOutput> {
    let refuse = |code, words| Ok(refusal(req_id, op::FE_SHOWN_READ, code, words));
    let snap = clients.snapshot_with_active();
    let (active, why) = match snap.in_use() {
        Ok(chosen) => chosen,
        Err(None) => {
            return refuse(
                shown_code::NO_WINDOW,
                "no window is connected to this computer's Ship of Tools".into(),
            )
        }
        Err(Some(host)) => {
            return refuse(
                shown_code::AWAY,
                format!("the window used last, on {host}, is not connected now"),
            );
        }
    };
    let info = snap.clients.iter().find(|c| c.serial == active.serial);
    let Some(shown) = info.and_then(|c| c.shown.clone()) else {
        let words = format!(
            "the window in use, {}, has not said what it shows: it runs an older Ship of Tools or connected less than a second ago",
            active.handle
        );
        return refuse(shown_code::NO_REPORT, words);
    };
    let (req, at) = &*shown;
    let res = FeShownReadRes {
        window: active.handle,
        why: why.to_string(),
        used_s: info
            .and_then(|c| c.last_person_input_at)
            .map(|at| at.elapsed().as_secs()),
        report_s: at.elapsed().as_secs(),
        row: req.row.as_ref().map(|row| read_row(row, workspaces)),
        draws_web_pages: req.draws_web_pages,
    };
    Ok(vec![(
        Frame::res(req_id, op::FE_SHOWN_READ, serde_json::to_value(res)?),
        None,
    )])
}

/// A reported row as the daemon knows it: the row by rows' resolution (the id it was reported under, with no slug,
/// when rows does not know it) and a file by files' read resolver.
fn read_row(row: &ShownRow, workspaces: &Workspaces) -> ShownRowRead {
    let ws = workspaces.resolve(Some(&row.workspace_id));
    let file = match (&row.preview, &ws) {
        (ShownPreview::File { node_id, .. }, Some(ws)) => file_of(ws, node_id),
        _ => None,
    };
    let (path, in_project) = file.unzip();
    ShownRowRead {
        workspace_id: ws
            .as_ref()
            .map_or_else(|| row.workspace_id.clone(), |ws| ws.workspace_id.clone()),
        slug: ws.as_ref().map(|ws| ws.slug.clone()),
        covered: row.covered,
        preview: row.preview.clone(),
        path,
        in_project,
    }
}

/// The absolute path of a node the resolver accepts, and the node's path in the project (its id less `files:`).
fn file_of(ws: &Workspace, node_id: &str) -> Option<(String, String)> {
    let path = ws.files_mode().ok()?.node_id_to_path(node_id).ok()?;
    Some((
        path.to_string_lossy().into_owned(),
        node_id.strip_prefix(ID_PREFIX)?.to_string(),
    ))
}

#[cfg(test)]
#[path = "clients_shown_tests.rs"]
mod tests;
