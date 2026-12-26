//! The Projects mode's owner: what the hub last said of the shared workspace's project tree, and the rows that answer
//! makes (a node's places and what was opened of them are `places.rs`'s, its goals' rows `goals.rs`'s). It holds no `impl State`; `projects_tree.rs` is the glue that asks the hub, installs the rows and reads the keys.

use super::*;
use crate::net::transport::{ProjectPlace, ProjectsRead, SharedProjectsReply};
use sot_protocol::{EndedChat, ProjectRef};
use std::collections::{HashMap, HashSet};

/// The root row's id. Every id of the mode begins `projects:`.
pub(in crate::ui) const ROOT_ID: &str = "projects:";
const OTHERS_ID: &str = "projects:others";
pub(super) const SANDBOX_ID: &str = "projects:sandbox";

/// What a group row's id adds to its node's.
const SUBPROJECTS: &str = "#subprojects";
const CHATS: &str = "#chats";

/// The scope of a project row: under the person's top level, or under `Others`.
const TOP: &str = "t";
const OTHER: &str = "o";

/// One connected computer that has listed its sessions, with them in its list's order, none among them, and its ended chats.
#[derive(Clone)]
pub(in crate::ui) struct Computer {
    pub(in crate::ui) host: HostKey,
    /// The name the window shows the computer by (`host_label`).
    pub(in crate::ui) name: String,
    /// The computer is the hub.
    pub(in crate::ui) hub: bool,
    /// Its row in the Sandbox.
    pub(in crate::ui) row: TreeNode,
    pub(in crate::ui) sessions: Vec<Listed>,
    pub(in crate::ui) ended: Vec<Ended>,
}

/// A project's chat that no session runs in, as its computer listed it, and the day it was last used, in the person's own time.
#[derive(Clone)]
pub(in crate::ui) struct Ended {
    chat: EndedChat,
    day: Option<String>,
}

/// One session a computer lists: its row as the Sessions tree draws it, the project its daemon keeps for it, and whether it
/// is that project's chat.
#[derive(Clone)]
pub(in crate::ui) struct Listed {
    pub(in crate::ui) node: TreeNode,
    pub(in crate::ui) project: Option<ProjectRef>,
    pub(in crate::ui) chat: bool,
}

/// Where a session is listed.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::ui) enum Place<'a> {
    /// Under this node's `Chats`, at every row of the node.
    Project(&'a str),
    /// In the Sandbox; `not_seen` when its project is one the held tree does not list.
    Sandbox { not_seen: bool },
}

/// Where a session with this project is listed, by the held tree (`None` while none is): the one decision.
pub(in crate::ui) fn place_of<'a>(project: Option<&'a ProjectRef>, tree: Option<&ProjectsRead>) -> Place<'a> {
    match (project, tree) {
        (Some(p), Some(tree)) if p.workspace == tree.workspace && tree.nodes.contains_key(&p.node) => Place::Project(&p.node),
        (Some(_), Some(_)) => Place::Sandbox { not_seen: true },
        _ => Place::Sandbox { not_seen: false },
    }
}

/// What the hub's last answer to `shared.projects` said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Answer {
    /// Nothing yet: the first read is out.
    #[default]
    Awaiting,
    Tree(ProjectsRead),
    /// The hub's daemon is older than the op.
    Unsupported,
    /// The daemon's words: no workspace is joined, or its folder is not running.
    NotJoined(String),
    Refused(String),
}

/// Whether the hub can be asked and answered the last read, as the glue finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Hub {
    /// Connected: the answer held is the last the hub gave, and a read follows each reconnect.
    Up,
    /// The window dials it and its connection is down: the answer held, if a tree, may be out of date. Its name.
    Down(String),
    /// A declared hub this window does not dial: the words that say so, which replace the answer's.
    Undialed(String),
}

/// The hub's last answer, what is held of the places in it (`places.rs`), the start of a project's chat that is out, what the
/// shown session is still owed, the session held for placing, the computers whose daemons keep a session's project and the ended chats each computer listed. Private fields: only `told` changes the answer, and the
/// rows are made from it, the places and the computers' lists alone.
#[derive(Default)]
pub(in crate::ui) struct ProjectsView {
    answer: Answer,
    places: Places,
    starting: Option<Starting>,
    owed: Option<Owed>,
    held: Option<Held>,
    keepers: HashSet<HostKey>,
    /// Each computer's ended chats, as its last list told them.
    ended: HashMap<HostKey, Vec<EndedChat>>,
    reading: Option<Reading>,
    /// The pane that had the keys when the mode was entered, with the drawer shown then, for the key that leaves it.
    entry: Option<(PaneFocus, DrawerContent)>,
}

/// A read of the tree is out: the hub it was asked of, and whether the tree is wanted again since, for one more read at the
/// reply. The answer on its way may have been made before what asked again.
struct Reading {
    hub: HostKey,
    again: bool,
}

/// A session held for placing: its computer, its workspace id and the name it is said by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct Held {
    pub(in crate::ui) host: HostKey,
    pub(in crate::ui) workspace_id: String,
    pub(in crate::ui) label: String,
}

/// The start of a project's chat, a new one or an ended one again, is out: the computer it was asked of, the pane that had the
/// keys then and, for a new one, the project's name as the question said it.
pub(in crate::ui) struct Starting {
    host: HostKey,
    pub(in crate::ui) focus: PaneFocus,
    pub(in crate::ui) project: Option<String>,
}

/// The shown session has no row yet: the cursor goes to its row at the first rebuild that lists it, and with `keys` its agent
/// pane then takes the keys. `cursor` is the row the cursor was on; a cursor found on another ends the wait. `keys` holds the
/// pane that had the keys when they were asked for; keys found in another are the person's move, and stay where they are.
struct Owed {
    cursor: String,
    keys: Option<PaneFocus>,
}

impl ProjectsView {
    /// The tree is wanted from this hub: whether a read is to be sent now. While one is out none is, and the reply asks for it.
    pub(in crate::ui) fn wants_read(&mut self, hub: &HostKey) -> bool {
        if let Some(out) = self.reading.as_mut().filter(|r| r.hub == *hub) {
            out.again = true;
            return false;
        }
        self.reading = Some(Reading { hub: hub.clone(), again: false });
        true
    }

    /// The read out to this hub is over, answered or ended with its connection: whether the tree was wanted again meanwhile.
    pub(in crate::ui) fn read_over(&mut self, hub: &HostKey) -> bool {
        self.reading.take_if(|r| r.hub == *hub).is_some_and(|r| r.again)
    }

    /// The revision of the tree held, to send as `after`; none while the answer is not a tree.
    pub(in crate::ui) fn revision(&self) -> Option<u64> {
        match &self.answer {
            Answer::Tree(tree) => Some(tree.revision),
            _ => None,
        }
    }

    /// The id of the workspace the held tree is of.
    pub(in crate::ui) fn workspace(&self) -> Option<&str> {
        if let Answer::Tree(tree) = &self.answer { Some(&tree.workspace) } else { None }
    }

    /// The place as the held tree lists it.
    pub(in crate::ui) fn place(&self, pointer: &str) -> Option<&ProjectPlace> {
        let Answer::Tree(tree) = &self.answer else { return None };
        tree.nodes.values().flat_map(|n| &n.places).find(|p| p.pointer == pointer)
    }

    /// The hub said at an open where the place is now: its row shows that until the tree is read again.
    pub(in crate::ui) fn place_moved(&mut self, pointer: &str, at: &At) {
        let Answer::Tree(tree) = &mut self.answer else { return };
        for place in tree.nodes.values_mut().flat_map(|n| &mut n.places).filter(|p| p.pointer == pointer) {
            (place.address, place.path) = (at.address.clone(), at.path.clone());
        }
    }

    /// Takes the hub's reply and says whether the rows it makes have changed. `Unchanged` keeps what is held: the copy is at
    /// the revision the read named, which only a held tree could have sent; its suggestions replace those held.
    pub(in crate::ui) fn told(&mut self, reply: SharedProjectsReply) -> bool {
        let answer = match reply {
            SharedProjectsReply::Tree(tree) => Answer::Tree(tree),
            SharedProjectsReply::Unchanged { suggested, .. } => {
                let Answer::Tree(tree) = &mut self.answer else { return false };
                let changed = tree.suggested != suggested;
                tree.suggested = suggested;
                return changed;
            }
            SharedProjectsReply::Unsupported => Answer::Unsupported,
            SharedProjectsReply::NotJoined(words) => Answer::NotJoined(words),
            SharedProjectsReply::Refused(words) => Answer::Refused(words),
        };
        let changed = std::mem::replace(&mut self.answer, answer) != self.answer;
        let nodes = if let Answer::Tree(tree) = &self.answer { Some(&tree.nodes) } else { None };
        self.places.keep_listed(nodes.into_iter().flat_map(|nodes| nodes.values()));
        changed
    }

    pub(in crate::ui) fn places(&mut self) -> &mut Places {
        &mut self.places
    }

    /// The root row's status words, in plain words: what the hub said, or that it has not yet. A tree's is the workspace's
    /// name, never its id, and none when the copy holds no name; with the hub's connection or its link down it adds that the
    /// tree may be out of date. A hub not connected says so over any answer that is not a tree.
    fn status(&self, hub: &Hub) -> Option<String> {
        let tree = match (&self.answer, hub) {
            (_, Hub::Undialed(words)) => return Some(one_line(words)),
            (Answer::Tree(tree), _) => tree,
            (_, Hub::Down(name)) => return Some(format!("the hub {name} is not connected")),
            (Answer::Awaiting, _) => return Some("reading the hub".to_string()),
            (Answer::Unsupported, _) => return Some("the hub's daemon is older than this mode".to_string()),
            (Answer::NotJoined(words) | Answer::Refused(words), _) => return Some(one_line(words)),
        };
        let note = match hub {
            Hub::Down(name) => Some(format!("the hub {name} is not connected; this tree may be out of date")),
            _ => (!tree.connected).then(|| "the hub's link to the server is down; this may be out of date".to_string()),
        };
        let words: Vec<String> = [Some(tree.workspace_name.clone()).filter(|n| !n.is_empty()), note].into_iter().flatten().collect();
        (!words.is_empty()).then(|| words.join(" · "))
    }

    /// The tree the rows are made from: the held answer, when it is a tree and the window dials the hub.
    fn tree(&self, hub: &Hub) -> Option<&ProjectsRead> {
        match (&self.answer, hub) {
            (Answer::Tree(tree), Hub::Up | Hub::Down(_)) => Some(tree),
            _ => None,
        }
    }

    /// The tree's rows, whole, in order: the root with its status words; the top level in the answer's order; `Others`
    /// holding the answer's others; the Sandbox. Each session of `computers` is listed where `place_of` says: under its
    /// project's `Chats`, or in the Sandbox. Rows are made only for what the person has opened
    /// (`open`, by row id), and a row's id is its path from the top, so a node open in two places keeps two
    /// cursors apart and a cycle in the answer is never followed beyond what is open. `hub` is the hub's state: a hub the
    /// window does not dial replaces the status words and drops the tree, a hub whose connection is down keeps a held tree
    /// and says it may be out of date; either way the Sandbox is left alone.
    pub(in crate::ui) fn rows(&self, hub: &Hub, open: &HashSet<String>, computers: Vec<Computer>) -> Vec<TreeRow> {
        let root = self.status(hub).map_or_else(|| "Projects".to_string(), |status| format!("Projects · {status}"));
        let mut rows = vec![row(plain(ROOT_ID, "projects", root, true), 0, open)];
        if !open.contains(ROOT_ID) {
            return rows;
        }
        let tree = self.tree(hub);
        if let Some(tree) = tree {
            let mut walk = Walk { tree, places: &self.places, open, placed: placed(tree, &computers), rows: &mut rows };
            for id in distinct(&tree.top, tree) {
                walk.node(TOP, &mut vec![id], 1);
            }
            let others = distinct(&tree.others, tree);
            if !others.is_empty() {
                walk.rows.push(row(plain(OTHERS_ID, "projects_others", "Others".to_string(), true), 1, open));
                if open.contains(OTHERS_ID) {
                    for id in others {
                        walk.node(OTHER, &mut vec![id], 2);
                    }
                }
            }
        }
        let grouped = grouped(&computers);
        let sandbox: Vec<(TreeNode, Vec<TreeNode>)> = computers
            .into_iter()
            .map(|computer| {
                let sessions: Vec<TreeNode> = computer.sessions.iter().filter_map(|s| sandbox_row(tree, computer.hub, s)).collect();
                (computer.row, sessions)
            })
            .filter(|(_, sessions)| !sessions.is_empty())
            .collect();
        let has_sessions = !sandbox.is_empty();
        rows.push(row(plain(SANDBOX_ID, "projects_sandbox", "Sandbox".to_string(), has_sessions), 1, open));
        if has_sessions && open.contains(SANDBOX_ID) {
            for (computer, sessions) in sandbox {
                let shown = !grouped || open.contains(&computer.id);
                if grouped {
                    rows.push(TreeRow { node: computer, depth: 2, expanded: shown });
                }
                if shown {
                    let depth = if grouped { 3 } else { 2 };
                    rows.extend(sessions.into_iter().map(|node| TreeRow { node, depth, expanded: false }));
                }
            }
        }
        rows
    }
}

/// What a page's select of a node does to the tree: the rows to open, the row to set closed (the node's own, when the page
/// asked for it closed) and the row the cursor goes to.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::ui) struct Selection {
    pub(in crate::ui) open: Vec<String>,
    pub(in crate::ui) closed: Option<String>,
    pub(in crate::ui) row: String,
}

impl ProjectsView {
    /// The selection of `node`: the first path to it in the tree's order (`top` in order, each node's parts depth first, then
    /// `others`, each node visited once, so a cycle ends), the rows that open to show it (the root, `Others` when the path
    /// starts there, each node on the path above it and its `Subprojects` row) and its own row, open or closed as the page
    /// asked. `None` where the held answer is no tree or does not list the node.
    pub(in crate::ui) fn select(&self, node: &str, open: bool) -> Option<Selection> {
        let Answer::Tree(tree) = &self.answer else { return None };
        let mut seen = HashSet::new();
        let (scope, path) = [(TOP, &tree.top), (OTHER, &tree.others)].into_iter().find_map(|(scope, roots)| {
            distinct(roots, tree).into_iter().find_map(|id| first_path(tree, node, &mut vec![id], &mut seen)).map(|path| (scope, path))
        })?;
        let mut opens = vec![ROOT_ID.to_string()];
        opens.extend((scope == OTHER).then(|| OTHERS_ID.to_string()));
        for above in 1..path.len() {
            let row = node_row_id(scope, &path[..above]);
            opens.extend([format!("{row}{SUBPROJECTS}"), row]);
        }
        let row = node_row_id(scope, &path);
        let closed = (!open).then(|| row.clone());
        opens.extend(open.then(|| row.clone()));
        Some(Selection { open: opens, closed, row })
    }
}

impl ProjectsView {
    /// The rows above the first row, in the tree's order, of the session `is` finds among the computers' lists, the last the
    /// one directly above it: the way to its project's `Chats` by the first path `select` takes, or to its place in the
    /// Sandbox. `None` where no computer lists it.
    pub(in crate::ui) fn way_to(&self, hub: &Hub, computers: &[Computer], is: impl Fn(&TreeNode) -> bool) -> Option<Vec<String>> {
        let (computer, session) = computers.iter().find_map(|c| c.sessions.iter().find(|s| is(&s.node)).map(|s| (c, s)))?;
        if let Place::Project(node) = place_of(session.project.as_ref(), self.tree(hub)) {
            let Selection { mut open, row, .. } = self.select(node, true)?;
            open.push(format!("{row}{CHATS}"));
            return Some(open);
        }
        let grouped = grouped(computers).then(|| computer.row.id.clone());
        Some([ROOT_ID.to_string(), SANDBOX_ID.to_string()].into_iter().chain(grouped).collect())
    }

    /// The shown session has no row yet, with the cursor on the row `cursor`: a wait of an earlier one ends.
    pub(in crate::ui) fn owe(&mut self, cursor: String) {
        self.owed = Some(Owed { cursor, keys: None });
    }

    /// The agent pane is to take the keys, now in `focus`, with the wait: false when nothing is waited for.
    pub(in crate::ui) fn owe_keys(&mut self, focus: PaneFocus) -> bool {
        self.owed.as_mut().map(|owed| owed.keys = Some(focus)).is_some()
    }

    /// The wait goes on with the cursor on `cursor` and the keys in `focus`: it ends where the cursor is on another row than it
    /// was, and takes no keys where they are in another pane than they were. Says whether one is held.
    pub(in crate::ui) fn owes(&mut self, cursor: &str, focus: PaneFocus) -> bool {
        self.owed.take_if(|owed| owed.cursor != cursor);
        self.owed.as_mut().and_then(|owed| owed.keys.take_if(|asked| *asked != focus));
        self.owed.is_some()
    }

    /// Whether the agent pane takes the keys with the wait, the cursor being on `cursor` and the keys in `focus` as they were.
    pub(in crate::ui) fn keys_owed(&self, cursor: &str, focus: PaneFocus) -> bool {
        self.owed.as_ref().is_some_and(|owed| owed.cursor == cursor && owed.keys == Some(focus))
    }

    /// The rows were made again, which moved the cursor from `from` to `to` by itself: that is not the person's move.
    pub(in crate::ui) fn cursor_carried(&mut self, from: &str, to: String) {
        if let Some(owed) = self.owed.as_mut().filter(|owed| owed.cursor == from) {
            owed.cursor = to;
        }
    }

    /// The wait's end: whether the agent pane was to take the keys.
    pub(in crate::ui) fn end_wait(&mut self) -> bool {
        self.owed.take().is_some_and(|owed| owed.keys.is_some())
    }

    /// The computer was asked to start a chat of the project of this name, or one that had ended, with the keys in `focus`.
    pub(in crate::ui) fn start_asked(&mut self, host: HostKey, focus: PaneFocus, project: Option<String>) {
        self.starting = Some(Starting { host, focus, project });
    }

    /// A chat's start is out: what is typed meanwhile is meant for a session no pane shows yet.
    pub(in crate::ui) fn starting(&self) -> bool {
        self.starting.is_some()
    }

    /// `host` answered a create, or its connection ended with the answer: a start asked of it is out no more. What was
    /// asked, when it was one.
    pub(in crate::ui) fn start_over(&mut self, host: &HostKey) -> Option<Starting> {
        self.starting.take_if(|start| start.host == *host)
    }
}

impl ProjectsView {
    /// A computer's list told its ended chats, which replace those held of it. It makes no rows: the computer's sessions come
    /// after them in the same reply, and the rows are made once from both.
    pub(in crate::ui) fn told_ended(&mut self, host: &HostKey, chats: Vec<EndedChat>) {
        self.ended.insert(host.clone(), chats);
    }

    /// A computer's ended chats as its last list told them, the last used first.
    pub(in crate::ui) fn ended_on(&self, host: &HostKey) -> &[EndedChat] {
        self.ended.get(host).map_or(&[], Vec::as_slice)
    }

    /// A computer's ended chats as their rows say them at `now`.
    pub(in crate::ui) fn ended_of<T: chrono::TimeZone>(&self, host: &HostKey, now: &chrono::DateTime<T>) -> Vec<Ended> {
        self.ended_on(host).iter().map(|chat| Ended { chat: chat.clone(), day: day_of(&chat.used_at, now) }).collect()
    }

    /// A computer's hello: whether its daemon keeps the project a session is given.
    pub(in crate::ui) fn note_keeps(&mut self, host: &HostKey, keeps: bool) {
        if keeps {
            self.keepers.insert(host.clone());
        } else {
            self.keepers.remove(host);
        }
    }

    /// The daemon may be sent a project: an older one would drop it without a word.
    pub(in crate::ui) fn keeps(&self, host: &HostKey) -> bool {
        self.keepers.contains(host)
    }

    pub(in crate::ui) fn hold(&mut self, held: Held) {
        self.held = Some(held);
    }

    pub(in crate::ui) fn held(&self) -> Option<&Held> {
        self.held.as_ref()
    }

    /// Lets the held session go. Each of the three ends of a hold gives the session it ended, for the caller to say so: the
    /// status line tells how to place it until then.
    #[must_use]
    pub(in crate::ui) fn let_go(&mut self) -> Option<Held> {
        self.held.take()
    }

    /// The mode was entered with the keys in `focus` and the drawer showing `drawer`.
    pub(in crate::ui) fn entered(&mut self, focus: PaneFocus, drawer: DrawerContent) {
        self.entry = Some((focus, drawer));
    }

    /// The way back out of the mode, for letters typed in the tree that turn out to be a sentence: read before, put back after.
    pub(in crate::ui) fn entry(&self) -> Option<(PaneFocus, DrawerContent)> { self.entry }
    pub(in crate::ui) fn set_entry(&mut self, entry: Option<(PaneFocus, DrawerContent)>) { self.entry = entry; }

    /// The pane that had the keys at the entry; the tree's where that was the drawer and it shows something else now, or
    /// where the window started in the mode.
    pub(in crate::ui) fn entry_pane(&self, drawer: DrawerContent) -> PaneFocus {
        self.entry.filter(|(focus, then)| *focus != PaneFocus::Repl || *then == drawer).map_or(PaneFocus::NavTree, |(focus, _)| focus)
    }

    /// The mode was left: nothing is held or waited for in another.
    #[must_use]
    pub(in crate::ui) fn left(&mut self) -> Option<Held> {
        self.owed = None;
        self.held.take()
    }

    /// The computers list what they list now: a held session none of them lists is let go.
    #[must_use]
    pub(in crate::ui) fn listed_now(&mut self, computers: &[Computer]) -> Option<Held> {
        self.held.take_if(|held| !computers.iter().any(|c| c.host == held.host && c.sessions.iter().any(|s| s.workspace_id() == held.workspace_id)))
    }

    /// Whether the tree lists projects to place a session in.
    pub(in crate::ui) fn lists_projects(&self, hub: &Hub) -> bool {
        self.tree(hub).is_some()
    }

    /// The node a session held for placing is aimed at: the one it is suggested, as its row shows it, else its own project's.
    pub(in crate::ui) fn aim(&self, hub: &Hub, computers: &[Computer], host: &HostKey, workspace_id: &str) -> Option<String> {
        let tree = self.tree(hub)?;
        let computer = computers.iter().find(|c| c.host == *host)?;
        let session = computer.sessions.iter().find(|s| s.workspace_id() == workspace_id)?;
        let own = match place_of(session.project.as_ref(), Some(tree)) {
            Place::Project(node) => Some(node),
            Place::Sandbox { .. } => None,
        };
        suggested_node(tree, computer.hub, session).or(own).map(String::from)
    }

    /// A listed node as a daemon is told it, with its name (empty when it has none).
    pub(in crate::ui) fn project(&self, hub: &Hub, node: &str) -> Option<(ProjectRef, String)> {
        let tree = self.tree(hub)?;
        let name = tree.nodes.get(node)?.name.clone();
        Some((ProjectRef { workspace: tree.workspace.clone(), node: node.to_string() }, name))
    }

    /// The name a project is said by: its node's in the held tree, else the node's id.
    pub(in crate::ui) fn name_of(&self, project: &ProjectRef) -> String {
        match &self.answer {
            Answer::Tree(tree) if tree.workspace == project.workspace => node_name(tree, &project.node).to_string(),
            _ => project.node.clone(),
        }
    }

    /// Why no project's chat can be started on the hub, in the words the root row uses, or `None` when one can: the hub is
    /// connected, its tree is held and its daemon keeps projects.
    pub(in crate::ui) fn no_chat(&self, hub: &Hub, host: Option<&HostKey>) -> Option<String> {
        match hub {
            Hub::Down(name) => Some(format!("the hub {name} is not connected")),
            Hub::Up if self.tree(hub).is_some() => {
                (!host.is_some_and(|host| self.keeps(host))).then(|| "the hub's daemon is older than this window and makes no project's chat".to_string())
            }
            _ => self.status(hub),
        }
    }
}

/// Sessions of more than one computer are grouped by computer in the Sandbox, so a row says whose session it is.
fn grouped(computers: &[Computer]) -> bool {
    computers.iter().filter(|c| !c.sessions.is_empty()).count() > 1
}

/// What a node's `Chats` holds, in the order it lists it, each with its computer.
#[derive(Clone, Default)]
struct Chats<'a> {
    sessions: Vec<(&'a Computer, &'a Listed)>,
    ended: Vec<(&'a Computer, &'a Ended)>,
}

/// What the `Chats` of each node of `tree` holds: the sessions marked as its chat first, the hub's before another computer's,
/// then the others in the computers' order and each computer's own; and its ended chats, the last used first.
fn placed<'a>(tree: &ProjectsRead, computers: &'a [Computer]) -> HashMap<&'a str, Chats<'a>> {
    let mut by_node: HashMap<&str, Chats<'_>> = HashMap::new();
    for computer in computers {
        for session in &computer.sessions {
            if let Place::Project(node) = place_of(session.project.as_ref(), Some(tree)) {
                by_node.entry(node).or_default().sessions.push((computer, session));
            }
        }
        for ended in &computer.ended {
            if let Place::Project(node) = place_of(Some(&ended.chat.project), Some(tree)) {
                by_node.entry(node).or_default().ended.push((computer, ended));
            }
        }
    }
    for chats in by_node.values_mut() {
        chats.sessions.sort_by_key(|(computer, session)| (!session.chat, session.chat && !computer.hub));
        // One form of UTC time, so its text sorts as the time does.
        chats.ended.sort_by(|(_, a), (_, b)| b.chat.used_at.cmp(&a.chat.used_at));
    }
    by_node
}

/// The day the UTC time `used_at` falls on at `now`'s place: `Dec 21`, with the year when it is another one than `now`'s;
/// `None` where it is no time.
fn day_of<T: chrono::TimeZone>(used_at: &str, now: &chrono::DateTime<T>) -> Option<String> {
    use chrono::Datelike;
    let used = chrono::DateTime::parse_from_rfc3339(used_at).ok()?.with_timezone(&now.timezone()).naive_local().date();
    Some(used.format(if used.year() == now.year() { "%b %-d" } else { "%b %-d, %Y" }).to_string())
}

/// A session's row in the Sandbox with the mode's words, or `None` when it is listed under its project.
fn sandbox_row(tree: Option<&ProjectsRead>, hub: bool, session: &Listed) -> Option<TreeNode> {
    let Place::Sandbox { not_seen } = place_of(session.project.as_ref(), tree) else { return None };
    let suggested = tree.and_then(|tree| suggested_node(tree, hub, session).map(|node| format!("suggested {}", node_name(tree, node))));
    let words = [session.chat.then(|| "chat".to_string()), suggested, not_seen.then(|| "project not seen".to_string())];
    Some(with_words(&session.node, words.into_iter().flatten().collect()))
}

/// The node the hub suggests for a session: only for the hub's own session with no project, and a node the tree lists.
fn suggested_node<'a>(tree: &'a ProjectsRead, hub: bool, session: &Listed) -> Option<&'a str> {
    let suggestion = tree.suggested.iter().find(|s| hub && session.project.is_none() && s.workspace_id == session.workspace_id())?;
    tree.nodes.contains_key(&suggestion.node).then_some(suggestion.node.as_str())
}

/// A node's name, its id when it has none.
fn node_name<'a>(tree: &'a ProjectsRead, id: &'a str) -> &'a str {
    tree.nodes.get(id).map(|node| node.name.as_str()).filter(|name| !name.is_empty()).unwrap_or(id)
}

/// The builder's row with the mode's words after the session's name, before the glance, so that a narrow pane shows them and
/// the count of new posts still finds the name where the label starts (`session_name_end`).
fn with_words(row: &TreeNode, words: Vec<String>) -> TreeNode {
    let mut row = row.clone();
    if !words.is_empty() {
        let end = session_name(&row).filter(|name| row.label.starts_with(name)).map_or(row.label.len(), str::len);
        row.label.insert_str(end, &format!(" · {}", words.join(" · ")));
    }
    row
}

impl Listed {
    fn field(&self, key: &str) -> &str {
        self.node.payload.get(key).and_then(|v| v.as_str()).unwrap_or_default()
    }

    fn workspace_id(&self) -> &str {
        self.field("workspace_id")
    }

    /// What names the session in a row's id: a project's chat's folder, which stays when the chat ends and starts again, and any
    /// other session's workspace id.
    fn row_key(&self) -> &str {
        self.field(if self.chat { "project_root" } else { "workspace_id" })
    }
}

/// The id of a row beneath a `Chats` group.
fn chats_row_id(group_id: &str, computer: &Computer, key: &str) -> String {
    format!("{group_id}/{}/{}", segment(&computer.host), segment(key))
}

/// The first path from the last id of `path` down through the parts to `target`, visiting each node once.
fn first_path<'a>(tree: &'a ProjectsRead, target: &str, path: &mut Vec<&'a str>, seen: &mut HashSet<&'a str>) -> Option<Vec<String>> {
    let id = *path.last()?;
    if !seen.insert(id) {
        return None;
    }
    if id == target {
        return Some(path.iter().map(|id| id.to_string()).collect());
    }
    for part in distinct(&tree.nodes.get(id)?.parts, tree) {
        path.push(part);
        let found = first_path(tree, target, path, seen);
        path.pop();
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The row is a node's own or one inside it, a session's apart, which is found by the row it is beneath (`project_row`): the one
/// list of the kinds.
pub(in crate::ui) fn is_of_project(node: &TreeNode) -> bool {
    matches!(node.kind.as_str(), "project" | "project_group" | "project_goal" | "project_task" | "chat_ended" | "place" | "place_entry")
}

/// The row that names the project the row at `at` is inside: a node's row and the rows inside it themselves (`is_of_project`), and for a session
/// beneath a group the group's row. `None` on the root, `Others` and the Sandbox and what is beneath it.
pub(in crate::ui) fn project_row(rows: &[TreeRow], at: usize) -> Option<&TreeRow> {
    let row = rows.get(at)?;
    let named = if row.node.kind == "session" { rows[..at].iter().rfind(|r| r.depth < row.depth)? } else { row };
    is_of_project(&named.node).then_some(named)
}

/// The id of the node the row at `at` is, or is inside (`project_row`).
pub(in crate::ui) fn project_node(rows: &[TreeRow], at: usize) -> Option<String> {
    let path = project_row(rows, at)?.node.payload.get("path")?.as_array()?;
    path.last()?.as_str().map(String::from)
}

/// What the cursor's Shift+ArrowLeft and Shift+ArrowRight do on the row at `at` in the Projects tree: `None` when the row
/// is not a node's row or inside one (the root, `Others`, the Sandbox, a session), where the keys are the session cycle;
/// otherwise `Some` of the row to move the cursor to, itself `None` where there is none and the cursor stays. The rows
/// that count are one sequence in the tree's order: the node rows at the top level, then those under `Others` while that
/// row is open, whatever their type; a row inside a node counts as the node it is inside, so from there the keys go to
/// the node before and the one after it.
pub(in crate::ui) fn project_step(rows: &[TreeRow], at: usize, forward: bool) -> Option<Option<usize>> {
    let scope = |r: &TreeRow| r.node.payload.get("scope").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    rows.get(at).filter(|r| is_of_project(&r.node))?;
    let heads: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.node.kind == "project" && ((scope(r) == TOP && r.depth == 1) || (scope(r) == OTHER && r.depth == 2)))
        .map(|(i, _)| i)
        .collect();
    let own = heads.iter().rposition(|&i| i <= at)?;
    Some(if forward { heads.get(own + 1).copied() } else { own.checked_sub(1).map(|p| heads[p]) })
}

/// One walk of the answer's nodes into rows.
struct Walk<'a> {
    tree: &'a ProjectsRead,
    places: &'a Places,
    open: &'a HashSet<String>,
    placed: HashMap<&'a str, Chats<'a>>,
    rows: &'a mut Vec<TreeRow>,
}

impl<'a> Walk<'a> {
    /// The row of the node `path` ends at, `depth` deep, and, while it is open, its groups' rows, each with its count and
    /// opening onto its goals and tasks, its parts, its sessions or its places. A node the answer does not hold has no row, and a part it does not
    /// hold is not counted.
    fn node(&mut self, scope: &str, path: &mut Vec<&'a str>, depth: usize) {
        let tree: &'a ProjectsRead = self.tree;
        let id = *path.last().expect("a path names a node");
        let Some(node) = tree.nodes.get(id) else { return };
        let parts = distinct(&node.parts, tree);
        let row_id = node_row_id(scope, path);
        let name = node_name(tree, id);
        let label = if node.kind.is_empty() || node.kind == "project" { name.to_string() } else { format!("{name} · {}", node.kind) };
        // Every node's row opens.
        let mut project = plain(&row_id, "project", label, true);
        project.payload.insert("scope".to_string(), scope.into());
        project.payload.insert("path".to_string(), path.clone().into());
        let inside = project.payload.clone();
        project.payload.insert("node".to_string(), id.into());
        let opened = self.open.contains(&row_id);
        self.rows.push(TreeRow { node: project, depth, expanded: opened });
        if !opened {
            return;
        }
        goals::rows(&row_id, node, &tree.goals_listed, &inside, depth + 1, self.open, self.rows);
        if self.group(format!("{row_id}{SUBPROJECTS}"), format!("Subprojects ({})", parts.len()), !parts.is_empty(), scope, path, depth + 1) {
            for part in parts {
                path.push(part);
                self.node(scope, path, depth + 2);
                path.pop();
            }
        }
        let Chats { sessions, ended } = self.placed.get(id).cloned().unwrap_or_default();
        let count = sessions.len() + ended.len();
        let group_id = format!("{row_id}{CHATS}");
        if self.group(group_id.clone(), format!("Chats ({count}) · only you"), count > 0, scope, path, depth + 1) {
            let of: HashSet<&HostKey> = sessions.iter().map(|(c, _)| &c.host).chain(ended.iter().map(|(c, _)| &c.host)).collect();
            let several = of.len() > 1;
            for (computer, session) in sessions {
                let words = [session.chat.then(|| "chat".to_string()), several.then(|| computer.name.clone())];
                let mut node = with_words(&session.node, words.into_iter().flatten().collect());
                node.id = chats_row_id(&group_id, computer, session.row_key());
                self.rows.push(TreeRow { node, depth: depth + 2, expanded: false });
            }
            for (computer, Ended { chat, day }) in ended {
                let when = day.as_ref().map_or_else(|| "ended".to_string(), |day| format!("ended {day}"));
                let words = [Some(chat.chat.clone()), Some(when), (chat.agent == "codex").then(|| "Codex".to_string()), several.then(|| computer.name.clone())];
                let label = words.into_iter().flatten().collect::<Vec<_>>().join(" · ");
                let mut node = plain(&chats_row_id(&group_id, computer, &chat.project_root), "chat_ended", label, false);
                node.payload = inside.clone();
                node.payload.extend([("host", &computer.host), ("chat", &chat.chat)].map(|(key, value)| (key.to_string(), value.clone().into())));
                self.rows.push(TreeRow { node, depth: depth + 2, expanded: false });
            }
        }
        self.places.rows(&row_id, id, node, &inside, depth + 1, self.open, self.rows);
    }

    /// One group row of the node `path` ends at; says whether it is open. A group with nothing in it does not open.
    fn group(&mut self, id: String, label: String, has_rows: bool, scope: &str, path: &[&str], depth: usize) -> bool {
        let mut group = plain(&id, "project_group", label, has_rows);
        group.payload.insert("scope".to_string(), scope.into());
        group.payload.insert("path".to_string(), path.to_vec().into());
        let group = row(group, depth, self.open);
        let expanded = group.expanded;
        self.rows.push(group);
        expanded
    }
}

/// The id of the row of the node `path` ends at, under the person's top level (`TOP`) or `Others` (`OTHER`).
fn node_row_id<S: AsRef<str>>(scope: &str, path: &[S]) -> String {
    format!("{ROOT_ID}{scope}/{}", path.iter().map(|id| segment(id.as_ref())).collect::<Vec<_>>().join("/"))
}

/// The ids of `ids` the answer holds, each once, in order.
fn distinct<'a>(ids: &'a [String], tree: &ProjectsRead) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    ids.iter().map(String::as_str).filter(|id| tree.nodes.contains_key(*id) && seen.insert(*id)).collect()
}

/// An id as one part of a row id: the characters row ids use to join and to name a group are written as escapes.
pub(super) fn segment(id: &str) -> String {
    id.replace('%', "%25").replace('/', "%2F").replace('#', "%23")
}

/// A status word is one line however many the daemon's words take.
pub(super) fn one_line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn plain(id: &str, kind: &str, label: String, has_children: bool) -> TreeNode {
    TreeNode { id: id.to_string(), label, kind: kind.to_string(), has_children, badges: Vec::new(), payload: Default::default() }
}

pub(super) fn row(node: TreeNode, depth: usize, open: &HashSet<String>) -> TreeRow {
    let expanded = node.has_children && open.contains(&node.id);
    TreeRow { node, depth, expanded }
}

#[cfg(test)]
#[path = "projects_tests.rs"]
mod tests;
