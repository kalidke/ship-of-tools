//! A project's chat, the session `workspace.create` makes for a project with no folder given: where its folder is, how
//! it is made, which session already is the project's first chat on this computer, and the links to the project's places that
//! are made in its folder when a person opens one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sot_protocol::{ProjectRef, WorkspaceCreateReq};

use crate::rows::{Workspace, Workspaces};

/// The folder under the person's home that holds every project's chat folder.
pub(super) const CHATS_FOLDER: &str = "sot-projects";
/// The longest name part of a chat's folder name, in characters.
const MAX_NAME_SLUG: usize = 40;
/// How many characters of the node's or the pointer's id end the name.
const ID_PREFIX: usize = 8;

/// Whether `req` asks for a project's chat: it names a project, does not say no (`project_chat`), and gives no folder.
pub(crate) fn is_project_chat(req: &WorkspaceCreateReq) -> bool {
    req.project.is_some() && req.project_chat && req.project_root.is_empty()
}

/// The ASCII letters, digits and hyphens of `text`, lowercased, with no hyphen at either end; every other character is
/// dropped. The one filter of a folder name's two parts, so nothing a person or a shared workspace names reaches the
/// path but those characters.
fn keep_name_characters(text: &str) -> String {
    let kept: String = text.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').map(|c| c.to_ascii_lowercase()).collect();
    kept.trim_matches('-').to_string()
}

/// The name part of a chat's folder or a place's link: `name` through [`keep_name_characters`], at most 40 characters, and
/// `or` when nothing is left.
pub(crate) fn name_slug(name: &str, or: &str) -> String {
    let cut: String = keep_name_characters(name).chars().take(MAX_NAME_SLUG).collect();
    let slug = cut.trim_matches('-');
    if slug.is_empty() { or.to_string() } else { slug.to_string() }
}

/// The name of a project's chat folder, and of a place's link in it: the name part (`or` when nothing is left of it), a
/// hyphen and the first 8 characters of the node's or the pointer's id that pass the same filter (`x` when none does), so
/// two of one name get two entries.
fn folder_name(name: &str, id: &str, or: &str) -> String {
    let prefix: String = keep_name_characters(id).chars().take(ID_PREFIX).collect();
    format!("{}-{}", name_slug(name, or), if prefix.is_empty() { "x" } else { &prefix })
}

/// The name of a project's first chat folder: its name's part, `project` when nothing is left, and its node's.
fn chat_name(name: &str, project: &ProjectRef) -> String {
    folder_name(name, &project.node, "project")
}

/// The folder of a project's next chat under `home`: the first of `<home>/sot-projects/<name slug>-<node prefix>`, then the
/// same with `-2`, `-3` and so on, that is not there or is an empty real directory. Anything else at a name (another chat's
/// folder, a file, a link) is passed over and left as it is.
pub(crate) fn next_chat_folder(home: &Path, name: &str, project: &ProjectRef) -> PathBuf {
    let first = home.join(CHATS_FOLDER).join(chat_name(name, project));
    // A name whose state cannot be told is not passed over: the making says what is wrong with it.
    let taken = |folder: &PathBuf| {
        std::fs::symlink_metadata(folder)
            .is_ok_and(|m| !m.is_dir() || std::fs::read_dir(folder).map_or(true, |mut entries| entries.next().is_some()))
    };
    let mut folder = first.clone();
    let mut n = 1;
    while taken(&folder) {
        n += 1;
        folder = PathBuf::from(format!("{}-{n}", first.display()));
    }
    folder
}

/// Why this computer makes no project's chat, in words, when it makes none: on Windows the owner-only directory call checks
/// nothing (`make_chat_folder`), so a chat's folder there would not be known to be the person's alone. `None` elsewhere.
pub(crate) fn not_made_here() -> Option<&'static str> {
    cfg!(windows).then_some("a project's chat is not made on Windows until its folder can be made owner-only")
}

/// Makes `folder` (a chat folder as `next_chat_folder` names it) and its parent through platform's one owner-only directory
/// call (`secure_private_dir`). On Unix a folder already there must be a real directory (no link), the account's own,
/// with no group or other bits, or the call refuses with words; on Windows it would create the folder and check
/// nothing (platform's guarantee 11), so no create reaches this call there (`not_made_here`). The parent goes first: a parent that is
/// not there holds no leaf to refuse, and one that is there is verified, so a refusal made nothing. The folder goes again
/// with what is returned, unless it was there before or is kept.
pub(crate) fn make_chat_folder(folder: &Path) -> Result<MadeFolder, String> {
    let Some(parent) = folder.parent() else { return Err(format!("{} has no parent folder", folder.display())) };
    sot_platform::host::paths::secure_private_dir(parent).map_err(|e| format!("{e:#}"))?;
    let made = sot_platform::host::paths::secure_private_dir(folder).map_err(|e| format!("{e:#}"))?;
    Ok(MadeFolder(made.then(|| folder.to_path_buf())))
}

/// The chat folder a create made, if it made one. Dropped, as at every way out of a create that gives no row, it removes that
/// folder, so no empty one that no list shows holds a chat's name; the create that made a row keeps it. The removal is of an
/// empty folder alone: whatever somebody else has put in it meanwhile stays, and the folder with it. `sot-projects`
/// stays too, as every chat's folder of folders: another project's create may just have verified it.
#[derive(Debug)]
pub(crate) struct MadeFolder(Option<PathBuf>);

impl MadeFolder {
    pub(crate) fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for MadeFolder {
    fn drop(&mut self) {
        let Some(folder) = self.0.take() else { return };
        if let Err(e) = std::fs::remove_dir(&folder) {
            tracing::warn!(error = %e, ?folder, "the folder of a project's chat that was not started stays");
        }
    }
}

/// The row that is `project`'s first running chat on this computer, in the registry's order: a marked row whose project it is.
pub(crate) fn existing_chat(workspaces: &Workspaces, project: &ProjectRef) -> Option<Arc<Workspace>> {
    workspaces.list().into_iter().find(|w| w.project_chat && w.project().as_ref() == Some(project))
}

/// The running chat of `project` whose session's id is `asked`, or else, for no id and for one that is no running chat of that
/// project, its first.
pub(crate) fn running_chat(workspaces: &Workspaces, project: &ProjectRef, asked: Option<&str>) -> Option<Arc<Workspace>> {
    let named = asked.and_then(|id| workspaces.resolve(Some(id)));
    named.filter(|row| row.project_chat && row.project().as_ref() == Some(project)).or_else(|| existing_chat(workspaces, project))
}

/// The folders a link of a place can stand in, links resolved: the root of every row that is a project's chat, and the
/// person's folder of chat folders whole, whose links outlive the rows (nothing removes one).
pub(crate) fn chat_folders(workspaces: &Workspaces) -> Vec<PathBuf> {
    let rows = workspaces.list().into_iter().filter(|w| w.project_chat).map(|w| w.project_root.clone());
    let kept = crate::agents::accounts::account_home().map(|home| home.join(CHATS_FOLDER));
    rows.chain(kept).filter_map(|folder| folder.canonicalize().ok()).collect()
}

/// Where the link of a place goes in its chat's folder: `<group>/<name>`, the name made of the last part of the place's
/// address and of its pointer's id by the chat folder's own filter, `place` when nothing of the address is left.
pub(crate) fn place_entry(group: &str, last: &str, pointer: &str) -> String {
    format!("{group}/{}", folder_name(last, pointer, "place"))
}

/// Makes the link `entry` (as [`place_entry`] names it) in `chat`'s folder, naming `folder`: beneath the root the chat's files
/// resolve, following no link, the group's folder made when missing, a link of another folder replaced and a file or a
/// folder at the name kept (platform's `link_beneath`). Nothing removes a link.
pub(crate) fn link_place(chat: &Workspace, entry: &str, folder: &Path) -> std::io::Result<()> {
    let files = chat.files_mode().map_err(|e| std::io::Error::other(format!("{e:#}")))?;
    sot_platform::host::link_beneath(files.root_path(), entry, folder).map(|_| ())
}

/// The key of the claim that makes creates of one project's chats take turns. It holds a `:`, which no slug does, so
/// it never meets a label's claim.
pub(crate) fn claim_key(project: &ProjectRef) -> String {
    format!("project-chat:{}:{}", project.workspace, project.node)
}

#[cfg(test)]
#[path = "project_chat_tests.rs"]
mod tests;
