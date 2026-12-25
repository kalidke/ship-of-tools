//! The record of a project's chat, `.sot/chat/record.toml` in the chat's folder: the keys of its row's file, this daemon's
//! host, and, once its session has ended, the conversation it was in and when it was last used. The folder outlives the
//! session, so the record is what a chat is when no session runs in it. Written by `save` and at a session's end.

use std::path::Path;

use super::codec::{parse_kv, toml_quote};
use crate::comm::registry::registry::{epoch_of, iso8601_utc_from_secs};
use crate::rows::Workspace;

/// The record's folders beneath the chat's root, the outer first, and its file.
const FOLDERS: [&str; 2] = [".sot", ".sot/chat"];
const FILE: &str = ".sot/chat/record.toml";
/// The longest record read.
const RECORD_MAX: u64 = 64 * 1024;

/// One chat's record, as read back.
pub(crate) struct ChatRecord {
    /// The row it was, its project and its account among its facts. Its `project_root` is what the row had, not where the
    /// record was found.
    pub row: Workspace,
    pub host: String,
    pub conversation: Option<String>,
    /// When the chat was last used, in the stamp's form: as noted at its session's end, else when the record was written.
    pub used_at: String,
}

/// The text of the record in `folder`: a regular file of at most [`RECORD_MAX`] bytes in two real folders, no link among
/// them. `None` for anything else.
pub(crate) fn text(folder: &Path) -> Option<String> {
    let is = |rel: &str, real: fn(&std::fs::FileType) -> bool| std::fs::symlink_metadata(folder.join(rel)).is_ok_and(|m| real(&m.file_type()));
    if !FOLDERS.iter().all(|rel| is(rel, std::fs::FileType::is_dir)) || !is(FILE, std::fs::FileType::is_file) {
        return None;
    }
    sot_platform::host::read_regular(&folder.join(FILE), RECORD_MAX).ok()
}

/// The record in `folder`, `None` when there is none or it reads as no project's chat.
pub(crate) fn read(folder: &Path) -> Option<ChatRecord> {
    let text = text(folder)?;
    let row = super::row_of(&text).filter(|row| row.project_chat && row.project().is_some())?;
    let kv = parse_kv(&text);
    let used_at = kv.get("used_at").filter(|at| epoch_of(at).is_some()).cloned();
    Some(ChatRecord {
        row,
        host: kv.get("host").cloned().unwrap_or_default(),
        conversation: kv.get("conversation").cloned(),
        used_at: used_at.unwrap_or_else(|| iso8601_utc_from_secs(written_at(&folder.join(FILE)))),
    })
}

/// The Unix second `file` was last written, 0 when it cannot be told.
fn written_at(file: &Path) -> u64 {
    let modified = std::fs::metadata(file).and_then(|m| m.modified()).ok();
    modified.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// Writes `row`'s record with `body`, the keys its own file holds. What an earlier end noted stays until the next one, so a
/// chat reopened and closed with nothing typed keeps its conversation. Beneath the root its files resolve, following no
/// link; a failure is logged and is nothing to the caller.
pub(super) fn write(row: &Workspace, body: &str) {
    let noted = text(&row.project_root).map(|text| parse_kv(&text)).unwrap_or_default();
    put(row, body, noted.get("conversation"), noted.get("used_at"));
}

/// Notes in the record what is lost with the ended session of `row`: the conversation it last named, in its state folder,
/// and when it was last used. Called before the row's own file goes.
pub(crate) fn note_end(row: &Workspace) {
    let named = sot_platform::host::state_dir::sot_state_dir().and_then(|root| {
        let state = crate::rows::spawn::state_root::state_dir_for(&root, &row.workspace_id);
        let agent = row.agent();
        let id = crate::agents::conversation::named(&state, &agent)?;
        Some((id, written_at(&state.join(crate::agents::conversation::file(&agent)?))))
    });
    let (named, prompted) = named.unzip();
    let conversation = named.or_else(|| parse_kv(&text(&row.project_root)?).remove("conversation"));
    let used_at = row.active_at(&iso8601_utc_from_secs(prompted.unwrap_or(0)));
    put(row, &super::canonical_body(row), conversation.as_ref(), Some(&used_at));
}

fn put(row: &Workspace, body: &str, conversation: Option<&String>, used_at: Option<&String>) {
    let mut record = body.to_string();
    let host = super::declared_host();
    for (key, value) in [("host", Some(&host)), ("conversation", conversation), ("used_at", used_at)] {
        if let Some(value) = value {
            record.push_str(&format!("{key} = {}\n", toml_quote(value)));
        }
    }
    put_back(row, Some(&record));
}

/// The record of `row`'s folder made `prior` again: its text, or none, and then the folders that held it go too when nothing
/// else is in them.
pub(crate) fn put_back(row: &Workspace, prior: Option<&str>) {
    let done = row.files_mode().map_err(std::io::Error::other).and_then(|files| match prior {
        Some(record) => sot_platform::host::write_beneath(files.root_path(), FILE, record.as_bytes()).map(|_| ()),
        None => {
            if text(files.root_path()).is_some() {
                std::fs::remove_file(files.root_path().join(FILE))?;
                for folder in FOLDERS.iter().rev() {
                    let _ = std::fs::remove_dir(files.root_path().join(folder));
                }
            }
            Ok(())
        }
    });
    if let Err(e) = done {
        tracing::warn!(workspace_id = %row.workspace_id, folder = ?row.project_root, error = %format!("{e:#}"), "the record of a project's chat was not written");
    }
}

#[cfg(test)]
#[path = "chat_record_tests.rs"]
mod tests;
