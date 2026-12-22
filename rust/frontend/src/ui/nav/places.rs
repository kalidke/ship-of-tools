//! A project's places in the Projects mode: what the hub said of each open asked, the folders it listed beneath an opened
//! place, and the rows and words both make. `ProjectsView` holds it. It has no `impl State`; `places_tree.rs` is the glue
//! that sends the requests and reads the keys.

use super::*;
use crate::net::transport::{OpenPlaceReply, ProjectNode, ProjectPlace};
use std::collections::{HashMap, HashSet};

/// The groups of a node's places, in the order they are drawn: the hub's word for each and its row's name.
const GROUPS: [(&str, &str); 4] = [("code", "Code"), ("data", "Data"), ("results", "Results"), ("references", "References")];

/// What the glue finds of the hub before the rows are made, which a place's words name.
#[derive(Debug, Clone, Default)]
pub(in crate::ui) struct HubFacts {
    pub(in crate::ui) host: HostKey,
    /// The hub's name as the root row writes it.
    pub(in crate::ui) name: String,
    pub(in crate::ui) connected: bool,
    /// The label of the chord that opens a place and starts a project's chat.
    pub(in crate::ui) chord: String,
    /// The row id of every session the hub lists.
    pub(in crate::ui) sessions: HashSet<String>,
    /// The nodes with a chat among them.
    pub(in crate::ui) chats: HashSet<String>,
}

/// One place's opens: the row its open was asked from while the reply is out, and the last reply.
#[derive(Default)]
struct Open {
    out: Option<String>,
    reply: Option<OpenPlaceReply>,
}

/// One folder of an opened place, by the chat's row id and the hub's node id: `None` until the hub has answered.
type Listings = HashMap<(String, String), Option<Result<Vec<TreeNode>, String>>>;

#[derive(Default)]
pub(in crate::ui) struct Places {
    hub: HubFacts,
    /// By the place's pointer.
    opens: HashMap<String, Open>,
    listings: Listings,
}

impl Places {
    /// What the hub is now, for the rows made next.
    pub(in crate::ui) fn see(&mut self, hub: HubFacts) {
        self.hub = hub;
    }

    /// Notes an open of the place asked from the row `row`. False while one is out: nothing is to be sent.
    pub(in crate::ui) fn ask(&mut self, pointer: &str, row: &str) -> bool {
        let open = self.opens.entry(pointer.to_string()).or_default();
        let free = open.out.is_none();
        if free {
            open.out = Some(row.to_string());
        }
        free
    }

    /// Takes the reply to an open that is out and gives the row it was asked from; a reply nobody waits for is dropped.
    pub(in crate::ui) fn told(&mut self, pointer: &str, reply: OpenPlaceReply) -> Option<String> {
        let open = self.opens.get_mut(pointer)?;
        let row = open.out.take()?;
        open.reply = Some(reply);
        Some(row)
    }

    /// A listing of the folder is out: what an earlier one held is dropped.
    pub(in crate::ui) fn list(&mut self, workspace_id: &str, node_id: &str) {
        self.listings.insert((workspace_id.to_string(), node_id.to_string()), None);
    }

    /// Takes the hub's listing of a folder whose row is open, and says whether there was one.
    pub(in crate::ui) fn listed(&mut self, workspace_id: String, node_id: String, reply: Result<Vec<TreeNode>, String>) -> bool {
        self.listings.get_mut(&(workspace_id, node_id)).map(|held| *held = Some(reply)).is_some()
    }

    /// Drops the listing of every folder with no open row among `rows`.
    pub(in crate::ui) fn keep_open(&mut self, rows: &[TreeRow]) {
        let open: HashSet<(&str, &str)> = rows.iter().filter(|r| r.expanded).filter_map(|r| listed_as(&r.node)).map(|(_, ws, node)| (ws, node)).collect();
        self.listings.retain(|(ws, node), _| open.contains(&(ws.as_str(), node.as_str())));
    }

    /// Drops what is held of a place no node of `nodes` lists.
    pub(super) fn keep_listed<'a>(&mut self, nodes: impl Iterator<Item = &'a ProjectNode>) {
        let pointers: HashSet<&str> = nodes.flat_map(|n| &n.places).map(|p| p.pointer.as_str()).collect();
        self.opens.retain(|pointer, _| pointers.contains(pointer.as_str()));
    }

    /// The hub's connection ended: no reply will come, and what it opened is asked again.
    pub(in crate::ui) fn ended(&mut self) {
        self.opens.clear();
        self.listings.clear();
    }

    /// The chat's row id and the place's node id, while the last reply opened the place.
    fn opened(&self, pointer: &str) -> Option<(&str, &str)> {
        match self.opens.get(pointer)?.reply.as_ref()? {
            OpenPlaceReply::Opened { workspace_id, node_id, .. } if self.hub.connected => Some((workspace_id, node_id)),
            _ => None,
        }
    }

    /// Why a folder's listing was refused, on one line.
    fn unread(&self, workspace_id: &str, node_id: &str) -> Option<String> {
        match self.listings.get(&(workspace_id.to_string(), node_id.to_string())) {
            Some(Some(Err(words))) => Some(format!("could not be read: {}", one_line(words))),
            _ => None,
        }
    }

    /// What the row of a place of `node` says after its address: the first of these that holds. None is an error.
    fn words(&self, node: &str, place: &ProjectPlace) -> Option<String> {
        let HubFacts { name: hub, chord, connected, sessions, chats, .. } = &self.hub;
        if !place.opens {
            return Some("does not open as files".to_string());
        }
        if !connected {
            return Some(format!("opens on the hub {hub}, which is not connected"));
        }
        let open = self.opens.get(&place.pointer);
        if open.is_some_and(|o| o.out.is_some()) {
            return Some("opening".to_string());
        }
        let said = match open.and_then(|o| o.reply.as_ref()) {
            Some(OpenPlaceReply::Opened { workspace_id, .. }) if !sessions.contains(workspace_id) => {
                Some(format!("opened in a chat this window has not listed yet; {chord} again"))
            }
            Some(OpenPlaceReply::Opened { workspace_id, node_id, folder }) => {
                self.unread(workspace_id, node_id).or_else(|| (place.kind == "repository").then(|| format!("opened at {folder}")))
            }
            Some(OpenPlaceReply::Shut { why, words }) => Some(match why.as_str() {
                "not_listed" => "no longer listed on the hub; reading it again".to_string(),
                "no_chat" => format!("no chat on the hub {hub} yet; {chord} starts one"),
                "not_a_folder" => format!("not a folder the hub {hub} can open"),
                "no_folder" => format!("no folder at this address on the hub {hub}; it may be gone or on another computer"),
                "no_checkout" => format!("no session on the hub {hub} works in a checkout of it"),
                "slow" => format!("its folder did not answer on the hub {hub}; {chord} tries again"),
                "in_the_way" => format!("something in the chat's folder is in the way: {}", one_line(words)),
                why => format!("does not open here: {}", one_line(why)),
            }),
            Some(OpenPlaceReply::Unsupported) => Some("the hub's daemon is older than this window and opens no place".to_string()),
            Some(OpenPlaceReply::NotJoined(words) | OpenPlaceReply::Refused(words)) => Some(one_line(words)),
            None => None,
        };
        said.or_else(|| (!chats.contains(node)).then(|| format!("no chat yet; {chord} starts one")))
    }

    /// The four groups of the node whose row is `row_id`, `depth` deep, each with its count and, while it is open, a row for
    /// each of its places in the answer's order. A group with none does not open. `inside` is the payload every row inside the
    /// node carries: its scope and its path.
    pub(super) fn rows(&self, row_id: &str, id: &str, node: &ProjectNode, inside: &Payload, depth: usize, open: &HashSet<String>, rows: &mut Vec<TreeRow>) {
        for (group, name) in GROUPS {
            let places: Vec<&ProjectPlace> = node.places.iter().filter(|p| p.group == group).collect();
            let group_id = format!("{row_id}#{group}");
            let head = TreeNode { payload: inside.clone(), ..plain(&group_id, "project_group", format!("{name} ({})", places.len()), !places.is_empty()) };
            rows.push(row(head, depth, open));
            if open.contains(&group_id) {
                for place in places {
                    self.place(&group_id, id, place, inside, depth + 1, open, rows);
                }
            }
        }
    }

    /// One place's row and, while it is open, the hub's listing of it.
    fn place(&self, group_id: &str, id: &str, place: &ProjectPlace, inside: &Payload, depth: usize, open: &HashSet<String>, rows: &mut Vec<TreeRow>) {
        let shown = [Some(place.address.as_str()), place.path.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let opened = self.opened(&place.pointer);
        let row_id = format!("{group_id}/{}", segment(&place.pointer));
        let mut node = said(&row_id, "place", shown, self.words(id, place), opened.is_some(), inside);
        node.payload.extend([("node", id), ("pointer", place.pointer.as_str())].map(|(key, value)| (key.to_string(), value.into())));
        if let Some((workspace_id, node_id)) = opened {
            node.payload.extend(self.listing_keys(workspace_id, node_id));
        }
        self.folder(row(node, depth, open), inside, open, rows);
    }

    /// A folder's row and, while it is open, a row for each entry the hub listed in it, in the reply's order.
    fn folder(&self, folder: TreeRow, inside: &Payload, open: &HashSet<String>, rows: &mut Vec<TreeRow>) {
        let (id, depth, expanded) = (folder.node.id.clone(), folder.depth, folder.expanded);
        let asked = listed_as(&folder.node).map(|(_, workspace_id, node_id)| (workspace_id.to_string(), node_id.to_string()));
        rows.push(folder);
        let Some(key) = asked.filter(|_| expanded) else { return };
        let Some(Some(Ok(entries))) = self.listings.get(&key) else { return };
        for entry in entries {
            let mut node = said(&format!("{id}/{}", segment(&entry.id)), "place_entry", entry.label.clone(), self.unread(&key.0, &entry.id), entry.has_children, inside);
            node.payload.extend(self.listing_keys(&key.0, &entry.id));
            self.folder(row(node, depth + 1, open), inside, open, rows);
        }
    }

    fn listing_keys(&self, workspace_id: &str, node_id: &str) -> [(String, serde_json::Value); 3] {
        [("host", self.hub.host.as_str()), ("workspace_id", workspace_id), ("node_id", node_id)].map(|(key, value)| (key.to_string(), value.into()))
    }
}

type Payload = serde_json::Map<String, serde_json::Value>;

/// A row of a place or beneath one: its name, then the words it says, which its payload holds too, so that the navigation pane
/// can show them where the row is too narrow for them (`State::cursor_words`).
fn said(id: &str, kind: &str, name: String, words: Option<String>, has_children: bool, inside: &Payload) -> TreeNode {
    let label = words.iter().fold(name, |name, words| format!("{name} · {words}"));
    let mut node = plain(id, kind, label, has_children);
    node.payload = inside.clone();
    node.payload.extend(words.map(|words| ("words".to_string(), words.into())));
    node
}

/// The computer, the chat's row id and the node id that the row of an opened place, or of an entry beneath one, is listed and
/// previewed by, each as the hub gave it; `None` on every other row.
pub(in crate::ui) fn listed_as(node: &TreeNode) -> Option<(&str, &str, &str)> {
    let field = |key| node.payload.get(key).and_then(|v| v.as_str());
    matches!(node.kind.as_str(), "place" | "place_entry").then_some(())?;
    Some((field("host")?, field("workspace_id")?, field("node_id")?))
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;
