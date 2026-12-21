//! The Projects mode's owner: what the hub last said of the shared workspace's project tree, and the rows that answer
//! makes. It holds no `impl State`; `projects_tree.rs` is the glue that asks the hub, installs the rows and reads the keys.

use super::*;
use crate::net::transport::{ProjectsRead, SharedProjectsReply};
use std::collections::HashSet;

/// The root row's id. Every id of the mode begins `projects:`.
pub(in crate::ui) const ROOT_ID: &str = "projects:";
const OTHERS_ID: &str = "projects:others";
pub(super) const SANDBOX_ID: &str = "projects:sandbox";

/// The scope of a project row: under the person's top level, or under `Others`.
const TOP: &str = "t";
const OTHER: &str = "o";

/// One computer's part of the Sandbox: its row and the rows of the sessions it lists.
#[derive(Clone)]
pub(in crate::ui) struct Computer {
    pub(in crate::ui) row: TreeNode,
    pub(in crate::ui) sessions: Vec<TreeNode>,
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

/// The hub's last answer. Private fields: only `told` changes it, and the rows are made from it alone.
#[derive(Default)]
pub(in crate::ui) struct ProjectsView {
    answer: Answer,
}

impl ProjectsView {
    /// The revision of the tree held, to send as `after`; none while the answer is not a tree.
    pub(in crate::ui) fn revision(&self) -> Option<u64> {
        match &self.answer {
            Answer::Tree(tree) => Some(tree.revision),
            _ => None,
        }
    }

    /// Takes the hub's reply and says whether the rows it makes have changed. `Unchanged` keeps what is held: the copy is at
    /// the revision the read named, which only a held tree could have sent.
    pub(in crate::ui) fn told(&mut self, reply: SharedProjectsReply) -> bool {
        let answer = match reply {
            SharedProjectsReply::Tree(tree) => Answer::Tree(tree),
            SharedProjectsReply::Unchanged { .. } => return false,
            SharedProjectsReply::Unsupported => Answer::Unsupported,
            SharedProjectsReply::NotJoined(words) => Answer::NotJoined(words),
            SharedProjectsReply::Refused(words) => Answer::Refused(words),
        };
        std::mem::replace(&mut self.answer, answer) != self.answer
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

    /// The tree's rows, whole, in order: the root with its status words; the top level in the answer's order; `Others`
    /// holding the answer's others; the Sandbox holding `sandbox`. Rows are made only for what the person has opened
    /// (`open`, by row id), and a row's id is its path from the top, so a node open in two places keeps two
    /// cursors apart and a cycle in the answer is never followed beyond what is open. `hub` is the hub's state: a hub the
    /// window does not dial replaces the status words and drops the tree, a hub whose connection is down keeps a held tree
    /// and says it may be out of date; either way the Sandbox is left alone.
    pub(in crate::ui) fn rows(&self, hub: &Hub, open: &HashSet<String>, sandbox: Vec<Computer>) -> Vec<TreeRow> {
        let root = self.status(hub).map_or_else(|| "Projects".to_string(), |status| format!("Projects · {status}"));
        let mut rows = vec![row(plain(ROOT_ID, "projects", root, true), 0, open)];
        if !open.contains(ROOT_ID) {
            return rows;
        }
        let tree = match (&self.answer, hub) {
            (Answer::Tree(tree), Hub::Up | Hub::Down(_)) => Some(tree),
            _ => None,
        };
        if let Some(tree) = tree {
            let mut walk = Walk { tree, open, rows: &mut rows };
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
        let has_sessions = !sandbox.is_empty();
        rows.push(row(plain(SANDBOX_ID, "projects_sandbox", "Sandbox".to_string(), has_sessions), 1, open));
        if has_sessions && open.contains(SANDBOX_ID) {
            // Sessions of more than one computer are grouped by computer, so a row says whose session it is.
            let grouped = sandbox.len() > 1;
            for computer in sandbox {
                let shown = !grouped || open.contains(&computer.row.id);
                if grouped {
                    rows.push(TreeRow { node: computer.row, depth: 2, expanded: shown });
                }
                if shown {
                    let depth = if grouped { 3 } else { 2 };
                    rows.extend(computer.sessions.into_iter().map(|node| TreeRow { node, depth, expanded: false }));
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
            opens.extend([format!("{row}#subprojects"), row]);
        }
        let row = node_row_id(scope, &path);
        let closed = (!open).then(|| row.clone());
        opens.extend(open.then(|| row.clone()));
        Some(Selection { open: opens, closed, row })
    }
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

/// What the cursor's Shift+ArrowLeft and Shift+ArrowRight do on the row at `at` in the Projects tree: `None` when the row
/// is not a node's row or inside one (the root, `Others`, the Sandbox, a session), where the keys are the session cycle;
/// otherwise `Some` of the row to move the cursor to, itself `None` where there is none and the cursor stays. The rows
/// that count are one sequence in the tree's order: the node rows at the top level, then those under `Others` while that
/// row is open, whatever their type; a row inside a node counts as the node it is inside, so from there the keys go to
/// the node before and the one after it.
pub(in crate::ui) fn project_step(rows: &[TreeRow], at: usize, forward: bool) -> Option<Option<usize>> {
    let scope = |r: &TreeRow| r.node.payload.get("scope").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    rows.get(at).filter(|r| matches!(r.node.kind.as_str(), "project" | "project_group"))?;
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
    open: &'a HashSet<String>,
    rows: &'a mut Vec<TreeRow>,
}

impl<'a> Walk<'a> {
    /// The row of the node `path` ends at, `depth` deep, and, while its row and its group are open, its parts' rows. A node
    /// the answer does not hold has no row, and a part it does not hold is not counted.
    fn node(&mut self, scope: &str, path: &mut Vec<&'a str>, depth: usize) {
        let tree: &'a ProjectsRead = self.tree;
        let id = *path.last().expect("a path names a node");
        let Some(node) = tree.nodes.get(id) else { return };
        let parts = distinct(&node.parts, tree);
        let row_id = node_row_id(scope, path);
        let name = if node.name.is_empty() { id } else { node.name.as_str() };
        let label = if node.kind.is_empty() || node.kind == "project" { name.to_string() } else { format!("{name} · {}", node.kind) };
        // Every node's row opens; one with no parts has nothing beneath it.
        let mut project = plain(&row_id, "project", label, true);
        project.payload.insert("scope".to_string(), scope.into());
        project.payload.insert("node".to_string(), id.into());
        project.payload.insert("path".to_string(), path.clone().into());
        let opened = self.open.contains(&row_id);
        self.rows.push(TreeRow { node: project, depth, expanded: opened });
        if !opened || parts.is_empty() {
            return;
        }
        let group_id = format!("{row_id}#subprojects");
        let mut group = plain(&group_id, "project_group", format!("Subprojects ({})", parts.len()), true);
        group.payload.insert("scope".to_string(), scope.into());
        group.payload.insert("path".to_string(), path.clone().into());
        let group_open = self.open.contains(&group_id);
        self.rows.push(TreeRow { node: group, depth: depth + 1, expanded: group_open });
        if group_open {
            for part in parts {
                path.push(part);
                self.node(scope, path, depth + 2);
                path.pop();
            }
        }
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
fn one_line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn plain(id: &str, kind: &str, label: String, has_children: bool) -> TreeNode {
    TreeNode { id: id.to_string(), label, kind: kind.to_string(), has_children, badges: Vec::new(), payload: Default::default() }
}

fn row(node: TreeNode, depth: usize, open: &HashSet<String>) -> TreeRow {
    let expanded = node.has_children && open.contains(&node.id);
    TreeRow { node, depth, expanded }
}

#[cfg(test)]
#[path = "projects_tests.rs"]
mod tests;
