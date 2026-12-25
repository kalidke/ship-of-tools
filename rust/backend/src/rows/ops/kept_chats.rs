//! The projects' chats that no session runs in: which there are, how one is started again, and how one is deleted. A chat is its folder, with its record in it
//! (`store::chat_record`): it runs while a registered row has the folder as its root, and has ended when none does, so nothing
//! marks an end.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use sot_protocol::reply::HandlerOutput;
use sot_protocol::{op, EndedChat, Frame, Reopened, WorkspaceCreateReq, WorkspaceDeleteChatReq, WorkspaceDeleteChatRes};
use tokio::sync::broadcast;

use super::project_chat::{not_made_here, CHATS_FOLDER};
use crate::rows::store::chat_record;
use crate::rows::{Workspace, WorkspaceChanged, Workspaces};

/// An ended chat: what a list says of it, and what its record keeps for a reopening.
pub(crate) struct Ended {
    pub listed: EndedChat,
    pub folder: PathBuf,
    account: String,
    conversation: Option<String>,
}

/// The ended chats of this computer, the last used first. Reads the folders: blocking.
pub(crate) fn ended(workspaces: &Workspaces) -> Vec<Ended> {
    match crate::agents::accounts::account_home() {
        Some(home) if not_made_here().is_none() => ended_in(&home, &crate::rows::store::declared_host(), workspaces),
        _ => Vec::new(),
    }
}

/// [`ended`] in the chats folder of `home`, for a daemon whose host is `host`: each folder there that is a real one of the
/// account's own, holds a record this host wrote and is no row's root. The folder a record is in is the chat's, whatever
/// path the record holds.
fn ended_in(home: &Path, host: &str, workspaces: &Workspaces) -> Vec<Ended> {
    let chats = home.join(CHATS_FOLDER);
    let entries = std::fs::read_dir(&chats).into_iter().flatten().flatten();
    let mut found: Vec<Ended> = entries
        .filter(|entry| std::fs::symlink_metadata(entry.path()).is_ok_and(|m| m.is_dir() && of_this_account(&m)))
        .filter_map(|entry| {
            let (chat, folder) = (entry.file_name().into_string().ok()?, entry.path());
            let record = chat_record::read(&folder).filter(|record| record.host == host)?;
            Some(Ended {
                listed: EndedChat {
                    chat,
                    project_root: folder.to_string_lossy().into_owned(),
                    agent: record.row.agent(),
                    project: record.row.project()?,
                    used_at: record.used_at,
                },
                folder,
                account: record.row.account(),
                conversation: record.conversation,
            })
        })
        .collect();
    // The rows are read after the records: a row is registered before its record is written, so none is missed.
    // Each folder found is a real one, so its name in the chats folder, links resolved once, is what a row's root resolved to.
    let roots: Vec<PathBuf> = workspaces.list().iter().map(|row| held_root(row)).collect();
    let resolved = chats.canonicalize().unwrap_or(chats);
    found.retain(|chat| !roots.contains(&resolved.join(&chat.listed.chat)) && !roots.contains(&chat.folder));
    found.sort_by(|a, b| b.listed.used_at.cmp(&a.listed.used_at).then_with(|| a.listed.chat.cmp(&b.listed.chat)));
    found
}

/// The folder a row is in, as the row holds it: links resolved when it was registered, else as it was given. Memory alone: a
/// list is answered in the connection's loop, and a row's own folder can be on a drive that has stopped answering.
fn held_root(row: &Workspace) -> PathBuf {
    row.canonical_root().unwrap_or(&row.project_root).to_path_buf()
}

/// Where the chat a request names is.
pub(crate) enum Found {
    Ended(Ended),
    /// A registered row has its folder as its root.
    Running(Arc<Workspace>),
    None,
}

/// The chat named `name`, by comparing it with the names of what is there: a request's text is never made a path. Blocking.
pub(crate) fn find(workspaces: &Workspaces, name: &str) -> Found {
    if let Some(chat) = ended(workspaces).into_iter().find(|chat| chat.listed.chat == name) {
        return Found::Ended(chat);
    }
    let chats = crate::agents::accounts::account_home().and_then(|home| home.join(CHATS_FOLDER).canonicalize().ok());
    let holds = |row: &Arc<Workspace>| {
        let root = held_root(row);
        root.parent() == chats.as_deref() && root.file_name().is_some_and(|last| last == name)
    };
    workspaces.list().into_iter().find(holds).map_or(Found::None, Found::Running)
}

const NONE_RECORDED: &str = "no conversation of it was recorded";
const NO_LONGER_THERE: &str = "Claude Code no longer has its conversation, which it deletes 30 days after its last use unless its settings say longer";
const NOT_ITS_FOLDER: &str = "its recorded conversation was not started in its folder";
const CODEX: &str = "a Codex chat's conversation is not brought back yet: /resume in it lists the earlier ones";
const NO_AGENT: &str = "it runs no agent";

impl Ended {
    /// The create that starts the chat again: a session named by its folder, with the project, the agent and the account of
    /// its record, and nothing else of the session it was.
    pub(crate) fn create(&self) -> WorkspaceCreateReq {
        WorkspaceCreateReq {
            label: self.listed.chat.clone(),
            project_root: self.listed.project_root.clone(),
            autostart_claude: self.listed.agent == "claude",
            agent: self.listed.agent.clone(),
            agent_name: String::new(),
            task: String::new(),
            runtime: String::new(),
            account: Some(self.account.clone()).filter(|account| !account.is_empty()),
            project: Some(self.listed.project.clone()),
            project_chat: true,
            project_name: String::new(),
            another: false,
            reopen: None,
        }
    }

    /// The argv of the reopened chat's first leg and what the answer says of its conversation: `resume` of the recorded one
    /// when the account of `home` still has it and it was started in this folder (the account move's one check,
    /// `transcript_refusal`), else `ordinary` and why. Reads the start of the conversation's file: blocking.
    pub(crate) fn leg(&self, home: &Path, ordinary: Vec<String>, resume: impl FnOnce(&str) -> Result<Vec<String>, String>) -> (Vec<String>, Reopened) {
        let resumed = match (self.listed.agent.as_str(), self.conversation.as_deref()) {
            ("claude", Some(id)) if crate::rows::reauth::is_session_id(id) => {
                match crate::rows::reauth::transcript_refusal(home, &self.account, id, &self.folder) {
                    None => resume(id),
                    Some(("resume_unreachable", _)) => Err(NO_LONGER_THERE.into()),
                    Some(_) => Err(NOT_ITS_FOLDER.into()),
                }
            }
            ("claude", _) => Err(NONE_RECORDED.into()),
            ("codex", _) => Err(CODEX.into()),
            _ => Err(NO_AGENT.into()),
        };
        match resumed {
            Ok(argv) => (argv, Reopened { resumed: true, why: String::new() }),
            Err(why) => (ordinary, Reopened { resumed: false, why }),
        }
    }
}

/// `workspace.delete_chat`: an ended chat's folder to the trash, every window told of it.
pub(crate) async fn handle_workspace_delete_chat(
    req_id: u64,
    payload: serde_json::Value,
    workspaces: &Workspaces,
    ws_events: &broadcast::Sender<WorkspaceChanged>,
) -> Result<HandlerOutput> {
    let WorkspaceDeleteChatReq { chat } = serde_json::from_value(payload).context("workspace.delete_chat payload")?;
    let (registry, name) = (workspaces.clone(), chat.clone());
    let deleted = tokio::task::spawn_blocking(move || delete(&registry, &name, crate::files::io::trash_file)).await?;
    let answer = match deleted {
        Ok(place) => {
            tracing::info!(%chat, ?place, "workspace.delete_chat: the chat's folder is in the trash");
            let _ = ws_events.send(WorkspaceChanged { action: "chat_deleted".into(), slug: chat.clone(), workspace_id: String::new() });
            serde_json::to_value(WorkspaceDeleteChatRes { chat, trash_path: place.map(|p| p.to_string_lossy().into_owned()) })?
        }
        Err((code, words)) => {
            tracing::warn!(%chat, code, error = %words, "workspace.delete_chat: refused");
            serde_json::json!({ "error": words, "code": code })
        }
    };
    Ok(vec![(Frame::res(req_id, op::WORKSPACE_DELETE_CHAT, answer), None)])
}

/// Moves the folder of the ended chat named `name`, whole, to the trash by `trash`, which is given the folder and the chats
/// folder, the root its fallback is made in: where the folder went, `None` for the system's. The folder is named by the chats folder, links
/// resolved, and the chat's own name, which is never followed, so what a link put in its place leads to is not touched. Held under the claim a create of
/// the chat's slug takes, so none starts in the folder meanwhile. Refused, with a code and words and nothing moved, when a
/// session runs in the folder or beneath it, and for a name no ended chat has. Blocking.
fn delete(workspaces: &Workspaces, name: &str, trash: impl FnOnce(&Path, &Path) -> Result<Option<PathBuf>>) -> std::result::Result<Option<PathBuf>, (&'static str, String)> {
    let running = |row: &Workspace| ("chat_running", format!("the session '{}' runs in the chat's folder: end it first", row.label));
    let Some(_claim) = workspaces.claim_create(&crate::paths::slug(name)) else {
        return Err(("chat_running", format!("the chat '{name}' is being started, ended or deleted: wait for that to finish")));
    };
    let chat = match find(workspaces, name) {
        Found::Ended(chat) => chat,
        Found::Running(row) => return Err(running(&row)),
        Found::None => return Err(("no_such_chat", "this computer has no ended chat of that name".into())),
    };
    let failed = |e: String| ("chat_delete_failed", format!("the chat's folder was not moved to the trash: {e}"));
    sot_platform::hold_point!("rows.chat.delete", name);
    let chats = chat.folder.parent().unwrap_or(&chat.folder).canonicalize().map_err(|e| failed(e.to_string()))?;
    let folder = chats.join(&chat.listed.chat);
    let beneath = |row: &Arc<Workspace>| [&folder, &chat.folder].iter().any(|folder| held_root(row).starts_with(folder));
    if let Some(row) = workspaces.list().iter().find(|row| beneath(row)) {
        return Err(running(row));
    }
    trash(&folder, &chats).map_err(|e| failed(format!("{e:#}")))
}

#[cfg(unix)]
fn of_this_account(folder: &std::fs::Metadata) -> bool {
    std::os::unix::fs::MetadataExt::uid(folder) == sot_platform::host::state_dir::current_uid()
}
#[cfg(not(unix))]
fn of_this_account(_: &std::fs::Metadata) -> bool {
    true
}

#[cfg(test)]
#[path = "kept_chats_tests.rs"]
mod tests;
