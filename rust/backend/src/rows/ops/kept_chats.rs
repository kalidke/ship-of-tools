//! The projects' chats that no session runs in: which there are. A chat is its folder, with its record in it
//! (`store::chat_record`): it runs while a registered row has the folder as its root, and has ended when none does, so nothing
//! marks an end.

use std::path::{Path, PathBuf};

use sot_protocol::EndedChat;

use super::project_chat::{not_made_here, CHATS_FOLDER};
use crate::rows::store::chat_record;
use crate::rows::Workspaces;

/// An ended chat: what a list says of it, and its folder.
pub(crate) struct Ended {
    pub listed: EndedChat,
    pub folder: PathBuf,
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
