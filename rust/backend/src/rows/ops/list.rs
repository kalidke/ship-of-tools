//! workspace.list (the rows the window shows, with their work-state) and workspace.activate (viewing clears done).

use anyhow::Context;
use anyhow::Result;
#[cfg(test)]
use serde_json::json;
use sot_protocol::op;
use sot_protocol::Frame;
use sot_protocol::reply::HandlerOutput;
use crate::comm::registry::registry::read_comm_agents;
use crate::rows::handle::bound_handle;
use crate::rows::ops::kept_chats;
use crate::rows::work_state::{project_of, read_clear, shown_of, Shown};
use crate::rows::Workspaces;
use std::sync::Arc;
use crate::rows::workspace::Phase;
use crate::rows::Workspace;

/// A Pluto handle that never started a server, for the tests that list rows.
#[cfg(test)]
fn no_pluto() -> crate::sidecars::pluto::Pluto {
    crate::sidecars::pluto::Pluto::new(std::path::PathBuf::new(), std::path::PathBuf::new())
}

pub async fn handle_workspace_list(
    req_id: u64,
    _payload_json: serde_json::Value,
    workspaces: &Workspaces,
    pluto: &crate::sidecars::pluto::Pluto,
) -> Result<HandlerOutput> {
    use sot_protocol::{WorkspaceListEntry, WorkspaceListRes};
    let default_id = workspaces.default_id();
    let host = crate::rows::store::declared_host();
    let ws_list = workspaces.list();
    // One registry snapshot for work-state and mail. Its retry and the state folder reads can block.
    // A failed task (a panic in the read) gives a list with no work-state and no marks, as an absent registry does.
    let rows = ws_list.clone();
    let registry = workspaces.clone();
    let (work, ended) = tokio::task::spawn_blocking(move || {
        let agents = read_comm_agents();
        let root = sot_platform::host::state_dir::sot_state_dir();
        (listed_work(&rows, root.as_deref(), agents.as_ref(), &host), kept_chats::ended(&registry))
    }).await.unwrap_or_else(|_| (ws_list.iter().map(|_| (Shown::default(), None)).collect(), Vec::new()));
    // Pure memory: kept current by the row's lifecycle observer, no lane query.
    let mut entries: Vec<WorkspaceListEntry> = ws_list
        .iter().zip(work)
        .map(|(ws, (work, mail))| {
            let handle = bound_handle(ws, &ws_list);
            // `phase` is read straight off the row's own cell — every row
            // is a capsule on this build (`ws.runtime` is always
            // `"capsule"`), so there is no other case left to branch on.
            // A row with no state dir at all reads NEVER_STARTED_PHASE
            // ("stopped") exactly like a row that simply hasn't been
            // attached yet — deliberately NOT distinguished here (Fable
            // review, `tests/capsule_workspaces/`'s own "Rule H": a pre-seeded,
            // never-`workspace.create`d row is indistinguishable from a
            // truly orphaned one by any fact this list can cheaply check,
            // and a wire-visible claim otherwise would be dishonest for
            // exactly that row shape). `rows::run::resume::
            // log_orphaned_state_dirs` still names such rows once at
            // boot, as an operator diagnostic only; `workspace.destroy`'s
            // own real proof (a live lane connect) is what actually
            // decides whether one is removable.
            let state_dir = sot_platform::host::state_dir::sot_state_dir().map(|root| {
                crate::rows::spawn::state_root::state_dir_for(&root, &ws.workspace_id)
                    .to_string_lossy()
                    .into_owned()
            });
            let phase = Some(ws.shown_phase().to_string());
            let agent = ws.agent();
            WorkspaceListEntry {
                workspace_id: ws.workspace_id.clone(),
                slug: ws.slug.clone(),
                label: ws.label.clone(),
                project_root: ws.project_root.to_string_lossy().into_owned(),
                canonical_root: ws.canonical_root().map(|r| r.to_string_lossy().into_owned()),
                session_name: ws.session_name.clone(),
                kernel_running: ws.kernel_built(),
                is_default: default_id.as_deref() == Some(ws.workspace_id.as_str()),
                autostart_claude: ws.autostart_claude,
                codex_terminal_only: crate::agents::CODEX_TERMINAL_ONLY && agent == "codex",
                agent,
                agent_name: if handle.is_empty() {
                    ws.agent_name()
                } else {
                    handle.clone()
                },
                agent_handle: crate::rows::handle::declared_handle(ws),
                task: ws.task.clone(),
                agent_state: work.state,
                agent_summary: work.summary,
                active_at: ws.active_at(&work.status_at),
                agent_status_at: work.status_at,
                repl_state: ws.repl_state().to_string(),
                repl_survives: ws.repl_survives(),
                runtime: ws.runtime.clone(),
                state_dir,
                phase,
                activation_error: ws.activation_error(),
                account: ws.account(),
                not_woken_by_mail: mail == Some(MailMark::Unbound),
                mail_waits_for_prompt: matches!(mail, Some(MailMark::Interrupted | MailMark::Withheld(_))),
                mail_withheld_reason: match mail { Some(MailMark::Withheld(why)) => why.to_string(), _ => String::new() },
                project: project_of(Some(ws)),
                widget: None,
                widgets: ws.widgets(),
                project_chat: ws.project_chat,
            }
        })
        .collect();
    sot_protocol::fit_widgets(&mut entries.iter_mut().map(|entry| &mut entry.widgets).collect::<Vec<_>>());
    for entry in &mut entries {
        entry.widget = sot_protocol::newest_widget(&entry.widgets);
    }
    // Pin the default workspace (the daemon's home anchor) FIRST: the FE never
    // lists it, but its position is the strip's own active-index fallback.
    // Stable sort: every other workspace keeps its alphabetical-by-slug order.
    entries.sort_by(|a, b| b.is_default.cmp(&a.is_default));
    tracing::debug!(count = entries.len(), "workspace.list");
    let mut ended_chats: Vec<_> = ended.into_iter().map(|chat| chat.listed).collect();
    // A session that ended while the chats were read is still in this list, and its chat ends with the next one.
    ended_chats.retain(|chat| !entries.iter().any(|row| row.project_root == chat.project_root));
    let res = WorkspaceListRes {
        workspaces: entries,
        ended_chats,
        pluto_server_up: pluto.server_up().await,
    };
    Ok(vec![(
        Frame::res(req_id, op::WORKSPACE_LIST, serde_json::to_value(res)?),
        None,
    )])
}

#[derive(Debug, PartialEq, Eq)]
enum MailMark { Unbound, Interrupted, Withheld(&'static str) }

/// One entry per row, in list order. Only an unhooked Unix session qualifies for restart. A Ready session whose unread mail the
/// wake has typed no line for, for the bound's time, is marked `Withheld` with the wake's reason, from the daemon's memory
/// alone (no state folder read).
fn listed_work(rows: &[Arc<Workspace>], root: Option<&std::path::Path>, agents: Option<&serde_json::Value>, host: &str) -> Vec<(Shown, Option<MailMark>)> {
    rows.iter().map(|ws| {
        let work = shown_of(ws, rows, agents, host);
        let ready = ws.runtime == "capsule" && ws.shown_phase() == Phase::Ready.as_wire_str();
        if let Some(why) = work.mail_withheld.filter(|_| ready) {
            return (work, Some(MailMark::Withheld(why)));
        }
        let mail = root.and_then(|root| {
            if ws.agent() != "codex" || !ready {
                return None;
            }
            let dir = crate::rows::spawn::state_root::state_dir_for(root, &ws.workspace_id);
            let session = work.interrupted_session.as_deref();
            let bound = if cfg!(windows) {
                // No launch marker. Only this run's binding can satisfy either mark.
                match crate::comm::wake::codex_binding(&dir, ws.observed_ready_run()) {
                    Ok(id) => id,
                    Err(_) => return Some(MailMark::Unbound),
                }
            } else {
                if crate::comm::wake::not_woken_by_mail(&dir) {
                    return Some(MailMark::Unbound);
                }
                session?;
                crate::comm::wake::codex_binding(&dir, None).ok()?
            };
            (session == Some(bound.as_str())).then_some(MailMark::Interrupted)
        });
        (work, mail)
    }).collect()
}

/// `workspace.activate` — builds the ack. The connection-local state this
/// updates (`active_workspace`, `server/conn.rs`'s `handle_connection`) is
/// mutated by the CALLER, not here — this function only resolves
/// `req.workspace_id` (again; the caller does the same resolve to learn
/// what to store) and echoes back the canonical id,
/// or `None` when it didn't resolve. See `op::WORKSPACE_ACTIVATE` (ops/mod.rs)
/// for the full design.
pub async fn handle_workspace_activate(
    req_id: u64,
    payload_json: serde_json::Value,
    workspaces: &Workspaces,
) -> Result<HandlerOutput> {
    use sot_protocol::{WorkspaceActivateReq, WorkspaceActivateRes};
    let req: WorkspaceActivateReq =
        serde_json::from_value(payload_json).context("workspace.activate payload")?;
    let resolved_ws = workspaces.resolve(req.workspace_id.as_deref());
    let resolved = resolved_ws.as_ref().map(|ws| ws.workspace_id.clone());
    // `read: true` = a PERSON switched the view here (Sessions-Enter,
    // Shift+Left/Right cycling) — clear this row's blue (ADR 0044). The ack
    // below is sent unconditionally, whatever this does or doesn't clear.
    if req.read {
        if let Some(ws) = resolved_ws.clone() {
            let host = crate::rows::store::declared_host();
            let rows = workspaces.list();
            let _ = tokio::task::spawn_blocking(move || read_clear(&ws, &rows, &host)).await;
        }
    }
    tracing::info!(
        requested = req.workspace_id.as_deref().unwrap_or("<default>"),
        resolved = resolved.as_deref().unwrap_or("<unresolved>"),
        read = req.read,
        "workspace.activate"
    );
    let res = WorkspaceActivateRes {
        workspace_id: resolved,
    };
    Ok(vec![(
        Frame::res(req_id, op::WORKSPACE_ACTIVATE, serde_json::to_value(res)?),
        None,
    )])
}

#[cfg(test)]
#[path = "list_workspace_activate_read_tests.rs"]
mod workspace_activate_read_tests;

#[cfg(test)]
#[path = "list_agent_str_host_filter_tests.rs"]
mod agent_str_host_filter_tests;

#[cfg(test)]
#[path = "list_canonical_root_tests.rs"]
mod canonical_root_tests;

#[cfg(test)]
#[path = "list_not_woken_tests.rs"]
mod not_woken_tests;
