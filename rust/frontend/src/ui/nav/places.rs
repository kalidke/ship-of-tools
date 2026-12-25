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
    /// The label of the key that opens a row.
    pub(in crate::ui) expand: String,
    /// The row id of every session the hub lists.
    pub(in crate::ui) sessions: HashSet<String>,
    /// The nodes with a chat among them.
    pub(in crate::ui) chats: HashSet<String>,
    /// The nodes with an ended chat on it.
    pub(in crate::ui) ended: HashSet<String>,
}

/// One place's opens at one address and path: the row its open was asked from while the reply is out, and the last reply.
struct Open {
    at: At,
    out: Option<String>,
    reply: Option<OpenPlaceReply>,
}

/// Where a pointer says its place is: the address and the path, as the tree gave them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct At {
    pub(in crate::ui) address: String,
    pub(in crate::ui) path: Option<String>,
}

impl At {
    pub(super) fn of(place: &ProjectPlace) -> Self {
        At { address: place.address.clone(), path: place.path.clone() }
    }

    /// As a row and the question show it.
    pub(super) fn shown(&self) -> String {
        [Some(self.address.as_str()), self.path.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}

/// One folder of an opened place, by the chat's row id and the hub's node id: `None` until the hub has answered.
type Listings = HashMap<(String, String), Option<Result<Vec<TreeNode>, String>>>;

#[derive(Default)]
pub(in crate::ui) struct Places {
    hub: HubFacts,
    /// By the place's pointer.
    opens: HashMap<String, Open>,
    listings: Listings,
    /// How many listings of a folder are asked and not answered, its row closed since or not. The hub answers them in the order
    /// asked, so only the last one's answer is of the folder as it was last opened.
    owed: HashMap<(String, String), usize>,
    /// The row of the last open asked, while the person has done nothing since: only its reply may change what is shown.
    awaited: Option<String>,
    /// The places whose whole address the last frame drew, by pointer: on their rows, and in the question.
    drawn: HashMap<String, At>,
    /// The words the status line was last given about a place: true until a place is asked for or the hub answers.
    said: Option<String>,
}

/// What a reply is to do: the row its open was asked from, and whether the person still waits for it.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::ui) struct Told {
    pub(in crate::ui) row: String,
    pub(in crate::ui) awaited: bool,
}

impl Places {
    /// What the hub is now, for the rows made next. A place open in a session the hub no longer lists is open no more; one opened in
    /// a session the hub has not listed yet stays.
    pub(in crate::ui) fn see(&mut self, hub: HubFacts) {
        let before = std::mem::replace(&mut self.hub, hub);
        self.opens.retain(|_, open| {
            open.reply.take_if(|reply| matches!(reply, OpenPlaceReply::Opened { workspace_id, .. } if before.sessions.contains(workspace_id) && !self.hub.sessions.contains(workspace_id)));
            open.out.is_some() || open.reply.is_some()
        });
    }

    /// The status line was given these words about a place.
    pub(in crate::ui) fn note_said(&mut self, words: &str) {
        self.said = Some(words.to_string());
    }

    /// A place is asked for, or the hub answered: the words last said of a place are true no more.
    pub(in crate::ui) fn take_said(&mut self) -> Option<String> {
        self.said.take()
    }

    /// The places whose whole address this frame drew, in place of the last frame's.
    pub(in crate::ui) fn drew(&mut self, whole: HashMap<String, At>) {
        self.drawn = whole;
    }

    /// The person has been shown the whole of this address of the place, by the last frame. The one guard of an open: a
    /// frame drew it, so an address that a tree read has changed since is not taken for the one the person saw.
    pub(in crate::ui) fn was_drawn(&self, pointer: &str, at: &At) -> bool {
        self.drawn.get(pointer) == Some(at)
    }

    /// An open of the place is out.
    pub(in crate::ui) fn is_out(&self, pointer: &str) -> bool {
        self.opens.get(pointer).is_some_and(|open| open.out.is_some())
    }

    /// Notes an open of the place at `at`, asked from the row `row`, whose reply the person now waits for. False while one is
    /// out: nothing is to be sent, and it is the one waited for.
    pub(in crate::ui) fn ask(&mut self, pointer: &str, at: At, row: &str) -> bool {
        self.awaited = Some(row.to_string());
        if self.is_out(pointer) {
            return false;
        }
        let reply = self.opens.remove(pointer).filter(|open| open.at == at).and_then(|open| open.reply);
        self.opens.insert(pointer.to_string(), Open { at, out: Some(row.to_string()), reply });
        true
    }

    /// The person pressed a key or a button: what they do now is not to be moved from under them by a reply.
    pub(in crate::ui) fn person_acted(&mut self) {
        self.awaited = None;
    }

    /// Takes the reply to an open that is out; a reply nobody waits for is dropped.
    pub(in crate::ui) fn told(&mut self, pointer: &str, reply: OpenPlaceReply) -> Option<Told> {
        let open = self.opens.get_mut(pointer)?;
        let row = open.out.take()?;
        if let OpenPlaceReply::Changed { address, path } = &reply {
            open.at = At { address: address.clone(), path: path.clone() };
        }
        open.reply = Some(reply);
        Some(Told { awaited: self.awaited.take_if(|awaited| *awaited == row).is_some(), row })
    }

    /// Where the file or folder an opened place's node names really is on the hub: the folder the hub said it opened, the place's
    /// own path in it, and the way beneath the place.
    pub(in crate::ui) fn really(&self, workspace_id: &str, node_id: &str) -> Option<String> {
        self.opens.values().find_map(|open| match &open.reply {
            Some(OpenPlaceReply::Opened { workspace_id: chat, node_id: top, folder }) if chat == workspace_id => {
                let beneath = node_id.strip_prefix(top.as_str()).filter(|rest| rest.is_empty() || rest.starts_with('/'))?;
                let path = open.at.path.iter().map(|path| format!("/{path}")).collect::<String>();
                Some(format!("{folder}{path}{beneath}"))
            }
            _ => None,
        })
    }

    /// The hub has not answered the listing of this folder, whose row is open.
    pub(in crate::ui) fn awaits_listing(&self, workspace_id: &str, node_id: &str) -> bool {
        matches!(self.listings.get(&(workspace_id.to_string(), node_id.to_string())), Some(None))
    }

    /// A listing of the folder is out: what an earlier one held is dropped.
    pub(in crate::ui) fn list(&mut self, workspace_id: &str, node_id: &str) {
        let key = (workspace_id.to_string(), node_id.to_string());
        *self.owed.entry(key.clone()).or_default() += 1;
        self.listings.insert(key, None);
    }

    /// Takes the hub's listing of a folder whose row is open, the last one asked of it, and says whether it was taken.
    pub(in crate::ui) fn listed(&mut self, workspace_id: String, node_id: String, reply: Result<Vec<TreeNode>, String>) -> bool {
        let key = (workspace_id, node_id);
        let left = self.owed.remove(&key).map_or(0, |owed| owed - 1);
        if left > 0 {
            self.owed.insert(key, left);
            return false;
        }
        self.listings.get_mut(&key).map(|held| *held = Some(reply)).is_some()
    }

    /// Drops the listing of every folder none of `rows` shows with its row in `open`. Asked before the rows are made again, so a
    /// row just closed says at once what it says closed.
    pub(in crate::ui) fn keep_open(&mut self, rows: &[TreeRow], open: &HashSet<String>) {
        let open: HashSet<(&str, &str)> = rows.iter().filter(|r| open.contains(&r.node.id)).filter_map(|r| listed_as(&r.node)).map(|(_, ws, node)| (ws, node)).collect();
        self.listings.retain(|(ws, node), _| open.contains(&(ws.as_str(), node.as_str())));
    }

    /// Drops what is held of a place no node of `nodes` lists, and of one listed at another address now: what the hub said
    /// was of the address asked, so a place that was open or being opened there says that its address changed.
    pub(super) fn keep_listed<'a>(&mut self, nodes: impl Iterator<Item = &'a ProjectNode>) {
        let listed: HashMap<&str, &ProjectPlace> = nodes.flat_map(|n| &n.places).map(|p| (p.pointer.as_str(), p)).collect();
        self.opens.retain(|pointer, open| {
            let Some(now) = listed.get(pointer.as_str()).map(|place| At::of(place)) else { return false };
            if open.at == now {
                return true;
            }
            let was_open = open.out.is_some() || matches!(open.reply, Some(OpenPlaceReply::Opened { .. }));
            let changed = OpenPlaceReply::Changed { address: now.address.clone(), path: now.path.clone() };
            *open = Open { at: now, out: None, reply: Some(changed) };
            was_open
        });
    }

    /// The hub's connection ended: no reply will come, and what it opened is asked again.
    pub(in crate::ui) fn ended(&mut self) {
        self.opens.clear();
        self.listings.clear();
        self.owed.clear();
        self.awaited = None;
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
        let HubFacts { name: hub, chord, expand, connected, sessions, chats, ended, .. } = &self.hub;
        let last_again = ended.contains(node).then(|| format!("no chat runs; {chord} opens the last one again"));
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
            Some(OpenPlaceReply::Opened { workspace_id, node_id, folder }) => self.unread(workspace_id, node_id).or_else(|| match place.kind.as_str() {
                "repository" => Some(format!("opened at {folder}")),
                _ if self.listings.contains_key(&(workspace_id.clone(), node_id.clone())) => None,
                _ => Some(format!("opened; {expand} lists it")),
            }),
            Some(OpenPlaceReply::Changed { .. }) => Some(format!("its address changed, so it was not opened; {chord} opens the one shown now")),
            Some(OpenPlaceReply::Shut { why, words }) => Some(match why.as_str() {
                "not_listed" => "no longer listed on the hub; reading it again".to_string(),
                "no_chat" => last_again.clone().unwrap_or_else(|| format!("no chat on the hub {hub} yet; {chord} starts one")),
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
        said.or_else(|| (!chats.contains(node)).then(|| last_again.unwrap_or_else(|| format!("no chat yet; {chord} starts one"))))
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
        let opened = self.opened(&place.pointer);
        let row_id = format!("{group_id}/{}", segment(&place.pointer));
        let mut node = said(&row_id, "place", At::of(place).shown(), self.words(id, place), opened.is_some(), inside);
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

pub(super) type Payload = serde_json::Map<String, serde_json::Value>;

/// A row of a place or beneath one: its name, then the words it says.
fn said(id: &str, kind: &str, name: String, words: Option<String>, has_children: bool, inside: &Payload) -> TreeNode {
    let label = words.iter().fold(name, |name, words| format!("{name} · {words}"));
    let mut node = plain(id, kind, label, has_children);
    node.payload = inside.clone();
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
