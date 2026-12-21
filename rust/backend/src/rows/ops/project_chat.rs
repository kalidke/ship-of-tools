//! A project's chat, the session `workspace.create` makes for a project with no folder given: where its folder is, how
//! it is made, and which session already is the project's chat on this computer.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sot_protocol::{ProjectRef, WorkspaceCreateReq};

use crate::rows::{Workspace, Workspaces};

/// The folder under the person's home that holds every project's chat folder.
const CHATS_FOLDER: &str = "sot-projects";
/// The longest name part of a chat's folder name, in characters.
const MAX_NAME_SLUG: usize = 40;
/// How many characters of the node's id end the folder name.
const NODE_PREFIX: usize = 8;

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

/// The name part of a chat's folder: the project's name through [`keep_name_characters`], at most 40 characters, and
/// `project` when nothing is left.
pub(crate) fn name_slug(name: &str) -> String {
    let cut: String = keep_name_characters(name).chars().take(MAX_NAME_SLUG).collect();
    let slug = cut.trim_matches('-');
    if slug.is_empty() { "project".to_string() } else { slug.to_string() }
}

/// The folder's name: the name part, a hyphen and the first 8 characters of the node's id that pass the same filter (`x`
/// when none does), so two projects of one name get two folders.
pub(crate) fn folder_name(name: &str, node: &str) -> String {
    let prefix: String = keep_name_characters(node).chars().take(NODE_PREFIX).collect();
    format!("{}-{}", name_slug(name), if prefix.is_empty() { "x" } else { &prefix })
}

/// The chat folder of a project under `home`: `<home>/sot-projects/<name slug>-<node prefix>`.
pub(crate) fn chat_folder(home: &Path, name: &str, project: &ProjectRef) -> PathBuf {
    home.join(CHATS_FOLDER).join(folder_name(name, &project.node))
}

/// Makes `folder` (a chat folder as `chat_folder` names it) and its parent through platform's one owner-only directory
/// call (`secure_private_dir`). On Unix a folder already there must be a real directory (no link), the account's own,
/// with no group or other bits, or the call refuses with words; on Windows it creates the folder and checks nothing, so
/// the folder has the profile folder's access rules (platform's guarantee 11). The parent goes first: a parent that is
/// not there holds no leaf to refuse, and one that is there is verified, so a refusal made nothing.
pub(crate) fn make_chat_folder(folder: &Path) -> Result<(), String> {
    let Some(parent) = folder.parent() else { return Err(format!("{} has no parent folder", folder.display())) };
    sot_platform::host::paths::secure_private_dir(parent).map_err(|e| format!("{e:#}"))?;
    sot_platform::host::paths::secure_private_dir(folder).map_err(|e| format!("{e:#}"))
}

/// The row that is `project`'s chat on this computer: the marked row whose project it is.
pub(crate) fn existing_chat(workspaces: &Workspaces, project: &ProjectRef) -> Option<Arc<Workspace>> {
    workspaces.list().into_iter().find(|w| w.project_chat && w.project().as_ref() == Some(project))
}

/// The key of the claim that makes two creates of one project's chat take turns. It holds a `:`, which no slug does, so
/// it never meets a label's claim.
pub(crate) fn claim_key(project: &ProjectRef) -> String {
    format!("project-chat:{}:{}", project.workspace, project.node)
}

#[cfg(test)]
#[path = "project_chat_tests.rs"]
mod tests;
