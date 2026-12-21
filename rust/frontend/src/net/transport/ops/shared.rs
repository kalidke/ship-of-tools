//! shared.projects: the window's read of the hub's project tree (wire's guarantee 19). The request carries the revision the
//! window holds; the reply is one `IncomingEvt::SharedProjects`. The payloads are raw JSON, as the other shared ops' are, so
//! this file is the window's one reader of the answer: every member is optional and one it does not know is ignored.

use super::*;
use std::collections::BTreeMap;

/// The answer's `code` for a workspace that is not joined or not running, as the page verbs say it.
const NOT_JOINED: &str = "not_joined";

/// What the hub's daemon said of its project tree: the nodes the person sees, which of them are at the top and in what
/// order, and which are part of which. The daemon decides all three (`sot-shared`'s one function); the window draws them.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub(crate) struct ProjectsRead {
    /// The copy's revision, to send as `after` at the next read.
    pub(crate) revision: u64,
    /// The revision of the protocol the server follows, none while the hub has not been told.
    pub(crate) server_revision: Option<u64>,
    /// Whether the hub's link to the server is up: the copy may trail the server while it is not.
    pub(crate) connected: bool,
    /// The workspace's id.
    pub(crate) workspace: String,
    /// The name the copy gives the workspace's own node; empty when the copy holds no such node or the daemon is older.
    pub(crate) workspace_name: String,
    /// True when the person's own list is the top level, an empty list included; false for the starting set.
    pub(crate) chosen: bool,
    /// The top level's node ids, in order.
    pub(crate) top: Vec<String>,
    /// Every listed node no walk from `top` reaches, by name.
    pub(crate) others: Vec<String>,
    pub(crate) nodes: BTreeMap<String, ProjectNode>,
    /// The sessions of the daemon with no project whose folder one project's pointers hold (wire guarantee 19's
    /// `suggested`); the window offers each, and places nothing.
    pub(crate) suggested: Vec<Suggestion>,
}

/// One suggestion: the daemon's session (its `workspace_id`) and the node of the project its folder belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Suggestion {
    pub(crate) workspace_id: String,
    pub(crate) node: String,
}

/// One listed node.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub(crate) struct ProjectNode {
    pub(crate) name: String,
    /// The node's type word, such as `project` or `paper`.
    #[serde(rename = "type")]
    pub(crate) kind: String,
    /// The ids of its parts, in order.
    pub(crate) parts: Vec<String>,
}

/// What a `shared.projects` came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SharedProjectsReply {
    Tree(ProjectsRead),
    /// The copy is at the revision the request held: nothing to redraw but the suggestions, which follow the daemon's
    /// sessions and the pointers and come with this answer too.
    Unchanged { revision: u64, suggested: Vec<Suggestion> },
    /// The daemon is older than the op (its generic unknown-op answer, `is_unsupported`): it has no project tree to read.
    Unsupported,
    /// This daemon has joined no shared workspace, or its joined folder is not running; the daemon's words say why and
    /// which command joins.
    NotJoined(String),
    /// Any other error reply, or an answer that does not parse, in words.
    Refused(String),
}

pub(crate) async fn send_shared_projects<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
    after: Option<u64>,
) -> Result<()> {
    tracing::debug!(id, ?after, "→ shared.projects");
    let payload = match after {
        Some(after) => serde_json::json!({ "after": after }),
        None => serde_json::json!({}),
    };
    pending.insert(id, PendingKind::SharedProjects);
    codec::write_frame(&mut tx, &Frame::req(id, op::SHARED_PROJECTS, payload), None).await?;
    Ok(())
}

fn shared_projects_reply(frame: Frame) -> SharedProjectsReply {
    if is_unsupported(&frame.op, &frame.payload) {
        return SharedProjectsReply::Unsupported;
    }
    if let Some(words) = error_text(&frame.payload) {
        return match frame.payload.get("code").and_then(Value::as_str) {
            Some(NOT_JOINED) => SharedProjectsReply::NotJoined(frame.payload.get("error").and_then(Value::as_str).unwrap_or_default().to_string()),
            _ => SharedProjectsReply::Refused(words),
        };
    }
    let unreadable = || SharedProjectsReply::Refused("the daemon's answer to shared.projects could not be read".to_string());
    if frame.payload.get("ok").and_then(Value::as_bool) != Some(true) {
        return unreadable();
    }
    if frame.payload.get("unchanged").and_then(Value::as_bool) == Some(true) {
        return match frame.payload.get("revision").and_then(Value::as_u64) {
            Some(revision) => SharedProjectsReply::Unchanged { revision, suggested: suggestions(&frame.payload) },
            None => unreadable(),
        };
    }
    serde_json::from_value(frame.payload).map_or_else(|_| unreadable(), SharedProjectsReply::Tree)
}

/// The answer's `suggested`: each member that reads as a suggestion, none when the member is missing (an older daemon) or
/// is no list.
fn suggestions(payload: &Value) -> Vec<Suggestion> {
    let Some(Value::Array(list)) = payload.get("suggested") else { return Vec::new() };
    list.iter().filter_map(|s| serde_json::from_value::<Suggestion>(s.clone()).ok()).filter(|s| !s.workspace_id.is_empty() && !s.node.is_empty()).collect()
}

pub(crate) fn on_shared_projects(frame: Frame, emit: &impl Fn(IncomingEvt)) {
    emit(IncomingEvt::SharedProjects { reply: shared_projects_reply(frame) });
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
