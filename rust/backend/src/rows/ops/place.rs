//! workspace.place: set or clear the shared-workspace project a session works for, on its row, under the row's guard.

use anyhow::Context;
use anyhow::Result;
use serde_json::json;
use sot_protocol::op;
use sot_protocol::reply::HandlerOutput;
use sot_protocol::{Frame, WorkspacePlaceReq, WorkspacePlaceRes};
use tokio::sync::broadcast;

use crate::rows::WorkspaceChanged;
use crate::rows::Workspaces;

/// The refusal `{error, code}` of `workspace.place`.
fn refused(req_id: u64, code: &str, error: String) -> HandlerOutput {
    vec![(Frame::res(req_id, op::WORKSPACE_PLACE, json!({ "error": error, "code": code })), None)]
}

/// `workspace.place {workspace_id, project?}`: the person's word about which project a session works for (wire guarantee
/// 22). The project is kept as given, bounded (`ProjectRef::refusal`), and checked against nothing: no daemon reads the
/// shared workspace to place a session. The row changes under its lifecycle guard, as `agent.join` does, and the toml is
/// written by `store::save`, the one writer. `ok` follows the save: a save that fails puts the memory back as it was and
/// answers `persist_failed`, so the row in memory never holds a project the disk does not. A row a destroy removed first
/// is `unknown_workspace`, and a project's chat stays where it is (`chat_stays`). Publishes `workspace.changed` (action `placed`) so a window lists again.
pub async fn handle_workspace_place(
    req_id: u64,
    payload_json: serde_json::Value,
    workspaces: &Workspaces,
    ws_events_tx: &broadcast::Sender<WorkspaceChanged>,
) -> Result<HandlerOutput> {
    let req: WorkspacePlaceReq = serde_json::from_value(payload_json).context("workspace.place payload")?;
    if let Some(words) = req.project.as_ref().and_then(sot_protocol::ProjectRef::refusal) {
        return Ok(refused(req_id, "bad_project", words));
    }
    let unknown = || refused(req_id, "unknown_workspace", format!("unknown workspace: {:?}", req.workspace_id));
    let Some(guard) = workspaces.capsule_guard(&req.workspace_id) else { return Ok(unknown()) };
    let held = guard.lock().await;
    // The guard was asked for before it was held: a destroy that held it first has removed the row by now.
    let Some(row) = workspaces.resolve(Some(&req.workspace_id)).filter(|row| row.workspace_id == req.workspace_id) else {
        return Ok(unknown());
    };
    // A moved chat would leave its project none to go to and give the new one two.
    if row.project_chat {
        return Ok(refused(req_id, "chat_stays", "a project's chat stays in its project".into()));
    }
    let Some(before) = workspaces.set_project_on(&row, req.project.clone()) else { return Ok(unknown()) };
    if let Err(e) = crate::rows::store::save(&row) {
        workspaces.set_project_on(&row, before);
        drop(held);
        tracing::warn!(error = %e, workspace_id = %req.workspace_id, "workspace.place: toml persist failed; the project is as it was");
        return Ok(refused(req_id, "persist_failed", format!("{e:#}")));
    }
    drop(held);
    tracing::info!(workspace_id = %row.workspace_id, placed = req.project.is_some(), "workspace.place");
    let _ = ws_events_tx.send(WorkspaceChanged {
        action: "placed".into(),
        slug: row.slug.clone(),
        workspace_id: row.workspace_id.clone(),
    });
    let res = WorkspacePlaceRes { workspace_id: row.workspace_id.clone(), slug: row.slug.clone(), project: req.project };
    Ok(vec![(Frame::res(req_id, op::WORKSPACE_PLACE, serde_json::to_value(res)?), None)])
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
