//! shared.projects: the window's read of the hub's project tree (wire's guarantee 19). The request carries the revision the
//! window holds; the reply is one `IncomingEvt::SharedProjects`. The payloads are raw JSON, as the other shared ops' are, so
//! this file is the window's one reader of the answer: every member is optional and one it does not know is ignored.
//! shared.open_place: the window's ask that the hub open one place of a project as files of the project's chat; the reply is
//! one `IncomingEvt::SharedOpenPlace`.

use super::*;
use std::collections::BTreeMap;

/// The answer's `code` for a workspace that is not joined or not running, as the page verbs say it.
const NOT_JOINED: &str = "not_joined";
/// The answer's `code` for a request whose form the daemon does not read.
const BAD_REQUEST: &str = "bad_request";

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
    /// Which goals and tasks the nodes hold: `all`, `unfinished` (the finished were left out of a long answer) or `none`
    /// (every one was); empty when the answer does not say, which only an older daemon's does not.
    pub(crate) goals_listed: String,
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
    /// Its places, in the order the daemon lists them; none from an older daemon.
    #[serde(deserialize_with = "lenient_list")]
    pub(crate) places: Vec<ProjectPlace>,
    /// Its goals, in the order the daemon lists them (their own `order`, and then as they were made); none from an older daemon.
    #[serde(deserialize_with = "lenient_list")]
    pub(crate) goals: Vec<ProjectGoal>,
    /// Its tasks of no goal, in the order the daemon lists them: the unfinished as they were made, then the finished, the last
    /// changed first.
    #[serde(deserialize_with = "lenient_list")]
    pub(crate) tasks: Vec<ProjectTask>,
}

/// One goal of a node.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct ProjectGoal {
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) title: String,
    /// The record's own word, such as `open` or `met`; kept as sent, so a later one reads as itself.
    #[serde(default)]
    pub(crate) state: String,
    /// Its tasks, in the order of a node's.
    #[serde(default, deserialize_with = "lenient_list")]
    pub(crate) tasks: Vec<ProjectTask>,
}

/// One task, under its goal or of no goal.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct ProjectTask {
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) title: String,
    /// The record's own word, such as `open`, `ready` or `done`; kept as sent.
    #[serde(default)]
    pub(crate) state: String,
}

/// One place of a node: a pointer of the shared workspace, in one of the daemon's groups.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct ProjectPlace {
    /// The pointer's id, to send in a `shared.open_place`.
    pub(crate) pointer: String,
    /// `code`, `data`, `results` or `references`.
    pub(crate) group: String,
    /// The pointer's type word, such as `folder` or `repository`.
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) address: String,
    /// The folder of a repository it names, none for the whole.
    #[serde(default)]
    pub(crate) path: Option<String>,
    /// Whether a place of this type can be opened at all; whether this one opens is the answer of the open.
    pub(crate) opens: bool,
}

/// A node's `places`, `goals` or `tasks`, or a goal's `tasks`: each member of the list that reads as one. One this window
/// cannot read (a member it needs missing, or one of the wrong type) is none and never fails its neighbors, its goal, its node
/// or the tree. A member that is no list is none.
fn lenient_list<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(from: D) -> Result<Vec<T>, D::Error> {
    let Value::Array(list) = serde::Deserialize::deserialize(from)? else { return Ok(Vec::new()) };
    Ok(list.into_iter().filter_map(|one| serde_json::from_value(one).ok()).collect())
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

/// An error reply of either op as its reply type says it: a daemon older than the op, a workspace that is not joined or not
/// running (the daemon's words alone), or any other refusal in words. `None` for a reply that is no error.
fn failed<R>(frame: &Frame, unsupported: R, not_joined: fn(String) -> R, refused: fn(String) -> R) -> Option<R> {
    if is_unsupported(&frame.op, &frame.payload) {
        return Some(unsupported);
    }
    let words = error_text(&frame.payload)?;
    Some(match frame.payload.get("code").and_then(Value::as_str) {
        Some(NOT_JOINED) => not_joined(frame.payload.get("error").and_then(Value::as_str).unwrap_or_default().to_string()),
        _ => refused(words),
    })
}

fn shared_projects_reply(frame: Frame) -> SharedProjectsReply {
    if let Some(reply) = failed(&frame, SharedProjectsReply::Unsupported, SharedProjectsReply::NotJoined, SharedProjectsReply::Refused) {
        return reply;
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

/// What a `shared.open_place` came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OpenPlaceReply {
    /// The place is files of its project's chat: the chat's session, the node to list there (`tree.children`), and the
    /// folder of the daemon's computer it leads to, to show.
    Opened { workspace_id: String, node_id: String, folder: String },
    /// The place does not open on that computer: why, one of the daemon's words for a reason, kept as sent so a later
    /// daemon's reason reads as itself, and the daemon's words where it gives any (empty where not).
    Shut { why: String, words: String },
    /// Nothing was opened: the record's address or path is not the one the request named, and these are the ones it has now.
    Changed { address: String, path: Option<String> },
    /// The daemon is older than the op, or than the request's form (`bad_request`, the one answer to a form it does not read).
    Unsupported,
    /// Nothing is joined or running there, in the daemon's words.
    NotJoined(String),
    /// Any other error reply, or an answer that does not parse, in words.
    Refused(String),
}

pub(crate) async fn send_shared_open_place<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
    pointer: String,
    address: String,
    path: Option<String>,
    chat: Option<String>,
) -> Result<()> {
    tracing::debug!(id, %pointer, "→ shared.open_place");
    let mut place = serde_json::json!({ "pointer": pointer, "address": address });
    if let Some(path) = path {
        place["path"] = path.into();
    }
    let mut payload = serde_json::json!({ "place": place });
    if let Some(chat) = chat {
        payload["chat"] = chat.into();
    }
    pending.insert(id, PendingKind::SharedOpenPlace { pointer });
    codec::write_frame(&mut tx, &Frame::req(id, op::SHARED_OPEN_PLACE, payload), None).await?;
    Ok(())
}

fn open_place_reply(frame: Frame) -> OpenPlaceReply {
    if frame.payload.get("code").and_then(Value::as_str) == Some(BAD_REQUEST) {
        return OpenPlaceReply::Unsupported;
    }
    if let Some(reply) = failed(&frame, OpenPlaceReply::Unsupported, OpenPlaceReply::NotJoined, OpenPlaceReply::Refused) {
        return reply;
    }
    let text = |member: &str| frame.payload.get(member).and_then(Value::as_str).map(str::to_string);
    let said = |member: &str| frame.payload.get(member).and_then(Value::as_bool);
    let reply = match (said("ok"), said("opened")) {
        (Some(true), Some(true)) => (|| Some(OpenPlaceReply::Opened { workspace_id: text("workspace_id")?, node_id: text("node_id")?, folder: text("folder")? }))(),
        (Some(true), Some(false)) if text("why").as_deref() == Some("changed") => text("address").map(|address| OpenPlaceReply::Changed { address, path: text("path") }),
        (Some(true), Some(false)) => text("why").map(|why| OpenPlaceReply::Shut { why, words: text("words").unwrap_or_default() }),
        _ => None,
    };
    reply.unwrap_or_else(|| OpenPlaceReply::Refused("the daemon's answer to shared.open_place could not be read".to_string()))
}

pub(crate) fn on_shared_open_place(frame: Frame, emit: &impl Fn(IncomingEvt), pointer: String) {
    emit(IncomingEvt::SharedOpenPlace { pointer, reply: open_place_reply(frame) });
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
