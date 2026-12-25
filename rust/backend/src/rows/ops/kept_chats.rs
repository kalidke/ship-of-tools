//! The projects' chats that no session runs in: which there are, and how one is started again. A chat is its folder, with its record in it
//! (`store::chat_record`): it runs while a registered row has the folder as its root, and has ended when none does, so nothing
//! marks an end.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sot_protocol::{EndedChat, Reopened, WorkspaceCreateReq};

use super::project_chat::{not_made_here, CHATS_FOLDER};
use crate::rows::store::chat_record;
use crate::rows::{Workspace, Workspaces};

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
    // Each folder found is a real one, so its name in the chats folder, links resolved once, is what a row's root resolves to.
    let roots: Vec<PathBuf> = workspaces.list().iter().filter_map(|row| row.project_root.canonicalize().ok()).collect();
    let resolved = chats.canonicalize().unwrap_or(chats);
    found.retain(|chat| !roots.contains(&resolved.join(&chat.listed.chat)));
    found.sort_by(|a, b| b.listed.used_at.cmp(&a.listed.used_at).then_with(|| a.listed.chat.cmp(&b.listed.chat)));
    found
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
        let root = row.project_root.canonicalize().ok()?;
        (root.parent() == chats.as_deref() && root.file_name()? == name).then_some(())
    };
    workspaces.list().into_iter().find(|row| holds(row).is_some()).map_or(Found::None, Found::Running)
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
