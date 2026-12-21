//! The project tree of the copy: which nodes a person sees, which of them are at their top level and in what order, and
//! which are part of which. The one decision of it, so the window and the page never compute it twice.
//!
//! The copy holds only what the person may see, so a node they hold no right on is not here and is never listed. A node
//! is listed unless it is retired, is the workspace's own node, is the person's own node (the one whose `member` field names them), or is of type `person`. A
//! node's parts are the listed nodes with an active `part_of` link to it. The top level is the person's own list when
//! their node holds one (`top_level`, a field of the protocol's revision 11: read when present, never required) and otherwise the
//! starting set, which depends on one fact the caller gives, whether the server keeps links at all. Every listed node is reachable from `top` or is in `others`, so every node a person sees is on a row.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::{Record, Store, Value};

/// The tree of the copy, as the hub answers it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ProjectTree {
    /// True when the person's own list is the top level (an empty list is a choice of none); false for the starting set.
    pub chosen: bool,
    /// The top level's node ids, in order.
    pub top: Vec<String>,
    /// Every listed node that no walk down from `top` reaches, by name.
    pub others: Vec<String>,
    /// Every listed node by id.
    pub nodes: BTreeMap<String, ListedNode>,
}

/// One listed node. Its name and type are other members' text with control characters replaced by spaces, since a
/// window draws them in cells.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ListedNode {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// The ids of its parts, by name. A node part of two is listed under each. A cycle is listed one level per node here,
    /// and a caller that walks it keeps what it has visited.
    pub parts: Vec<String>,
}

/// The project tree of `store`'s copy for the person it was opened for. `server_keeps_links` says whether the server keeps
/// the record `link` at all (the caller reads it from what the hub's change check takes at the server's revision); it is
/// never inferred from the copy, which holds no link to the workspace's node for a person with no right on it.
pub fn project_tree(store: &Store, server_keeps_links: bool) -> ProjectTree {
    tree_of(store.workspace(), store.member(), server_keeps_links, store.records_of("node"), store.records_of("link"))
}

fn text<'a>(record: &'a Record, field: &str) -> Option<&'a str> {
    match record.fields.get(field) {
        Some(Value::Text(t)) => Some(t),
        _ => None,
    }
}

fn tidy(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// A listed node while the tree is made.
struct Listed {
    node: ListedNode,
    is_project: bool,
}

/// `project_tree` over the copy's node and link records, with the workspace's id (its node has that id) and the person's
/// member id (their own node is the one whose `member` field names them, under an id of its own).
pub(crate) fn tree_of<'a>(workspace: &str, member: &str, server_keeps_links: bool, nodes: impl Iterator<Item = &'a Record>, links: impl Iterator<Item = &'a Record>) -> ProjectTree {
    let mut top_level: Option<&[String]> = None;
    let mut listed: BTreeMap<&str, Listed> = BTreeMap::new();
    for node in nodes {
        if text(node, "member") == Some(member) {
            if let Some(Value::List(ids)) = node.fields.get("top_level") {
                top_level = Some(ids);
            }
            continue;
        }
        if node.id == workspace || text(node, "state") == Some("retired") || text(node, "type") == Some("person") {
            continue;
        }
        let kind = text(node, "type").unwrap_or_default();
        let entry = ListedNode { name: tidy(text(node, "name").unwrap_or_default()), kind: tidy(kind), parts: Vec::new() };
        listed.insert(&node.id, Listed { node: entry, is_project: kind == "project" });
    }
    // By name without regard to case, then by the name as written, then by id, so the order is the same on every reader.
    let mut by_name: Vec<&str> = listed.keys().copied().collect();
    by_name.sort_by(|a, b| {
        let (x, y) = (&listed[a].node.name, &listed[b].node.name);
        x.to_lowercase().cmp(&y.to_lowercase()).then_with(|| x.cmp(y)).then_with(|| a.cmp(b))
    });
    let rank: HashMap<&str, usize> = by_name.iter().enumerate().map(|(rank, id)| (*id, rank)).collect();

    let mut parts: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut of_workspace: Vec<&str> = Vec::new();
    let mut part_of_another: HashSet<&str> = HashSet::new();
    for link in links {
        if text(link, "type") != Some("part_of") {
            continue;
        }
        let (Some(node), Some(whole)) = (text(link, "node"), text(link, "to")) else { continue };
        if text(link, "state") == Some("ended") || !listed.contains_key(node) {
            continue;
        }
        if whole == workspace {
            of_workspace.push(node);
        } else if listed.contains_key(whole) {
            parts.entry(whole).or_default().push(node);
            if whole != node {
                part_of_another.insert(node);
            }
        }
    }
    let in_order = |ids: &mut Vec<&str>| {
        ids.sort_by_key(|id| rank[id]);
        ids.dedup();
    };

    let chosen = top_level.is_some();
    let top: Vec<&str> = match top_level {
        // The person's own order. An id the copy does not list (not held, retired, or left out above) stays in the stored
        // list, where only the person changes it, and has no row here; one named twice has one row.
        Some(ids) => {
            let mut seen = HashSet::new();
            ids.iter().filter_map(|id| listed.get_key_value(id.as_str()).map(|(id, _)| *id)).filter(|id| seen.insert(*id)).collect()
        }
        // The starting set: the projects that are part of the workspace itself. Only where the server keeps no link at all
        // is it every project that is part of no other, and that is the caller's fact: a person with no right on the
        // workspace's node sees no link to it on a server that keeps links, and then has none, every project being an other.
        None => {
            let mut set: Vec<&str> = if server_keeps_links { of_workspace } else { listed.keys().copied().filter(|id| !part_of_another.contains(id)).collect() };
            set.retain(|id| listed[id].is_project);
            in_order(&mut set);
            set
        }
    };
    let mut reached: HashSet<&str> = HashSet::new();
    let mut walk: Vec<&str> = top.clone();
    while let Some(id) = walk.pop() {
        if reached.insert(id) {
            walk.extend(parts.get(id).into_iter().flatten());
        }
    }
    let mut others: Vec<&str> = listed.keys().copied().filter(|id| !reached.contains(id)).collect();
    in_order(&mut others);
    for (id, mut ids) in parts {
        in_order(&mut ids);
        listed.get_mut(id).expect("a whole is listed").node.parts = ids.into_iter().map(String::from).collect();
    }
    let own = |ids: Vec<&str>| ids.into_iter().map(String::from).collect();
    ProjectTree { chosen, top: own(top), others: own(others), nodes: listed.into_iter().map(|(id, l)| (id.to_string(), l.node)).collect() }
}
