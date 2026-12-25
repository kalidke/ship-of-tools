//! The project tree of the copy: which nodes a person sees, which of them are at their top level and in what order, and
//! which are part of which, each node's places (its pointers, in four groups), and its goals and tasks. The one decision of it, so the window and the page never compute it twice.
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
    /// Which of the nodes' goals and tasks the tree holds.
    pub goals_listed: GoalsListed,
}

impl ProjectTree {
    /// This tree, written as JSON in at most `room` bytes as far as leaving goals and tasks out can bring it there. Where it is
    /// longer the finished go first, and where that is not enough every goal and task; `goals_listed` says which. Nothing else is
    /// left out, so a tree too long without its goals stays so, and one that holds no goal and no task is as it was.
    pub fn within(mut self, room: usize) -> ProjectTree {
        let fits = |tree: &ProjectTree| serde_json::to_vec(tree).is_ok_and(|json| json.len() <= room);
        if fits(&self) || self.nodes.values().all(|node| node.goals.is_empty() && node.tasks.is_empty()) {
            return self;
        }
        self.goals_listed = GoalsListed::Unfinished;
        for node in self.nodes.values_mut() {
            node.tasks.retain(|task| !task.finished());
            node.goals.iter_mut().for_each(|goal| goal.tasks.retain(|task| !task.finished()));
            // A met goal that still holds a task stays, since the task would otherwise read as of no goal.
            node.goals.retain(|goal| goal.state != "met" || !goal.tasks.is_empty());
        }
        if !fits(&self) {
            self.goals_listed = GoalsListed::None;
            for node in self.nodes.values_mut() {
                node.goals.clear();
                node.tasks.clear();
            }
        }
        self
    }
}

/// Which goals and tasks a tree holds of those its nodes have. A dropped one is in no tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalsListed {
    /// Every one that is not dropped.
    #[default]
    All,
    /// The finished were left out (`ProjectTree::within`): the done tasks, and the met goals left with no task.
    Unfinished,
    /// Every goal and task was left out.
    None,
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
    /// Its places, group by group in the order of `GROUPS` and by address within a group; left out of the answer when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<ListedPlace>,
    /// Its goals that are not dropped, by the record's own `order`, those without one last, and within one order as they were made; left out of the answer when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<ListedGoal>,
    /// Its tasks that are under none of `goals`, in the order of a goal's tasks; left out of the answer when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<ListedTask>,
}

/// One goal of a node. Its title and state are `short` text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ListedGoal {
    pub id: String,
    pub title: String,
    /// The record's own word (`open` or `met`), so one added later reads as itself.
    pub state: String,
    /// Its tasks that are not dropped, in the order of `task_order`. Left out of the answer when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<ListedTask>,
}

/// One task, under its goal or of no goal. Its title and state are `short` text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ListedTask {
    pub id: String,
    pub title: String,
    /// The record's own word (`open`, `ready` or `done`).
    pub state: String,
}

/// The state of a finished task.
const DONE: &str = "done";

impl ListedTask {
    fn finished(&self) -> bool {
        self.state == DONE
    }
}

/// The groups a place is listed in, in the order they are shown and in the order a pointer is tried against them.
const GROUPS: [&str; 4] = ["code", "data", "results", "references"];

/// One place of a node: a pointer of it that has not ended. Its type, address and path are shown text, control characters
/// replaced as in a name; what opens it reads the record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ListedPlace {
    /// The pointer's id.
    pub pointer: String,
    /// The first of `GROUPS` it fits.
    pub group: &'static str,
    #[serde(rename = "type")]
    pub kind: String,
    pub address: String,
    /// The folder of the repository it names, none when it names the whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Whether a pointer of this type can be opened as a folder at all; whether this one opens is found when it is opened.
    pub opens: bool,
}

/// The project tree of `store`'s copy for the person it was opened for. `server_keeps_links` says whether the server keeps
/// the record `link` at all (the caller reads it from what the hub's change check takes at the server's revision); it is
/// never inferred from the copy, which holds no link to the workspace's node for a person with no right on it.
pub fn project_tree(store: &Store, server_keeps_links: bool) -> ProjectTree {
    let of = |kind| store.records_of(kind);
    tree_of(store.workspace(), store.member(), server_keeps_links, of("node"), of("link"), of("pointer"), of("goal"), of("task"))
}

/// The steps the tree's builder took on this thread, counted for the test of how its cost grows and compiled only for tests:
/// one for each field of a record read, each name compared, each id or place put in order and each id the walk takes. A loop
/// added to the builder that does none of these is not seen, and counts its own turns here.
#[cfg(test)]
pub(crate) mod steps {
    use std::cell::Cell;

    thread_local!(static TAKEN: Cell<usize> = const { Cell::new(0) });

    pub(crate) fn step() {
        TAKEN.set(TAKEN.get() + 1);
    }

    /// The steps `work` takes.
    pub(crate) fn of(work: impl FnOnce()) -> usize {
        let before = TAKEN.get();
        work();
        TAKEN.get() - before
    }
}

fn text<'a>(record: &'a Record, field: &str) -> Option<&'a str> {
    #[cfg(test)]
    steps::step();
    match record.fields.get(field) {
        Some(Value::Text(t)) => Some(t),
        _ => None,
    }
}

fn tidy(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// The most characters a goal's or a task's title or state is shown with, the mark of a cut included. The record allows
/// 4,096 bytes, of which few would fill an answer.
const SHORT: usize = 100;

/// The text field `field` of a goal or a task as one short line: empty when the record has none, control characters replaced
/// as in a name, and cut to `SHORT` characters with a mark where it is longer.
fn short(record: &Record, field: &str) -> String {
    let shown = tidy(text(record, field).unwrap_or_default());
    if shown.chars().count() <= SHORT {
        return shown;
    }
    shown.chars().take(SHORT - 1).chain(['…']).collect()
}

/// The key an address or a title is put in order by, as names sort: without regard to case, then as written, then by id.
fn as_names_sort(shown: &str, id: &str) -> (String, String, String) {
    #[cfg(test)]
    steps::step();
    (shown.to_lowercase(), shown.to_string(), id.to_string())
}

/// The position of the change that made `record`, for an order with the earliest first. A record whose read gave none is held
/// with 0, and comes after every other.
fn made_at(record: &Record) -> u64 {
    match record.made.position {
        0 => u64::MAX,
        position => position,
    }
}

/// Where a task comes among the others. The record has no field for it, and tasks are mostly entered in the order they are to be
/// done, so the unfinished come first, as they were made; the finished come after them, the last changed first, one with no
/// position last. Tasks of one change are by title.
fn task_order(task: &Record) -> (bool, u64, (String, String, String)) {
    let finished = text(task, "state") == Some(DONE);
    let place = if finished { u64::MAX - task.changed.position } else { made_at(task) };
    (finished, place, as_names_sort(&short(task, "title"), &task.id))
}

/// `pointer` as a place, in the first of `GROUPS` it fits: a repository is `code` whatever its role, and anything else goes
/// by its role, which names one of the other three groups. `None` for one that fits none.
fn place_of(pointer: &Record) -> Option<ListedPlace> {
    let kind = text(pointer, "type").unwrap_or_default();
    let [code, by_role @ ..] = GROUPS;
    let group = if kind == "repository" { code } else { by_role.into_iter().find(|group| text(pointer, "role") == Some(group))? };
    Some(ListedPlace {
        pointer: pointer.id.clone(),
        group,
        kind: tidy(kind),
        address: tidy(text(pointer, "address").unwrap_or_default()),
        path: text(pointer, "path").filter(|path| !path.is_empty()).map(tidy),
        opens: matches!(kind, "folder" | "repository"),
    })
}

/// A listed node while the tree is made.
struct Listed {
    node: ListedNode,
    is_project: bool,
}

/// A goal while the tree is made: the listed node it is of, and its place among that node's goals before their titles: by
/// `order`, those without one last, and within one order as they were made.
struct HeldGoal<'a> {
    node: &'a str,
    place: (bool, i64, u64),
    goal: ListedGoal,
}

/// `project_tree` over the copy's node, link, pointer, goal and task records, with the workspace's id (its node has that id) and the person's
/// member id (their own node is the one whose `member` field names them, under an id of its own).
pub(crate) fn tree_of<'a>(
    workspace: &str,
    member: &str,
    server_keeps_links: bool,
    nodes: impl Iterator<Item = &'a Record>,
    links: impl Iterator<Item = &'a Record>,
    pointers: impl Iterator<Item = &'a Record>,
    goals: impl Iterator<Item = &'a Record>,
    tasks: impl Iterator<Item = &'a Record>,
) -> ProjectTree {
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
        let entry = ListedNode { name: tidy(text(node, "name").unwrap_or_default()), kind: tidy(kind), ..ListedNode::default() };
        listed.insert(&node.id, Listed { node: entry, is_project: kind == "project" });
    }
    // By name without regard to case, then by the name as written, then by id, so the order is the same on every reader.
    let mut by_name: Vec<&str> = listed.keys().copied().collect();
    by_name.sort_by(|a, b| {
        #[cfg(test)]
        steps::step();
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
        ids.sort_by_key(|id| {
            #[cfg(test)]
            steps::step();
            rank[id]
        });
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
        #[cfg(test)]
        steps::step();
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
    for pointer in pointers {
        let Some(of) = text(pointer, "node").and_then(|node| listed.get_mut(node)) else { continue };
        if text(pointer, "state") != Some("ended") {
            of.node.places.extend(place_of(pointer));
        }
    }
    // A task's goal is looked up by its id, never searched for, so the cost stays in step with the copy's size.
    let mut held: HashMap<&str, HeldGoal> = HashMap::new();
    for goal in goals {
        let Some(node) = text(goal, "node").filter(|node| listed.contains_key(node)) else { continue };
        if text(goal, "state") != Some("dropped") {
            let place = match goal.fields.get("order") {
                Some(Value::Int(order)) => (false, *order, made_at(goal)),
                _ => (true, 0, made_at(goal)),
            };
            let entry = ListedGoal { id: goal.id.clone(), title: short(goal, "title"), state: short(goal, "state"), tasks: Vec::new() };
            held.insert(&goal.id, HeldGoal { node, place, goal: entry });
        }
    }
    // Put in order once, before they are given to their goals and nodes, so each of their lists is in order.
    let mut tasks: Vec<&Record> = tasks.filter(|task| text(task, "state") != Some("dropped")).collect();
    tasks.sort_by_cached_key(|task| task_order(task));
    for task in tasks {
        let Some(node) = text(task, "node") else { continue };
        let Some(of) = listed.get_mut(node) else { continue };
        let entry = ListedTask { id: task.id.clone(), title: short(task, "title"), state: short(task, "state") };
        // A goal that is not listed, or is another node's, may still have open work under it, which is then of no goal.
        match text(task, "goal").and_then(|goal| held.get_mut(goal)).filter(|goal| goal.node == node) {
            Some(goal) => goal.goal.tasks.push(entry),
            None => of.node.tasks.push(entry),
        }
    }
    let mut held: Vec<HeldGoal> = held.into_values().collect();
    held.sort_by_cached_key(|g| (g.place, as_names_sort(&g.goal.title, &g.goal.id)));
    for HeldGoal { node, goal, .. } in held {
        listed.get_mut(node).expect("a goal's node is listed").node.goals.push(goal);
    }
    for of in listed.values_mut() {
        of.node.places.sort_by_cached_key(|p| (GROUPS.iter().position(|g| *g == p.group), as_names_sort(&p.address, &p.pointer)));
    }
    let own = |ids: Vec<&str>| ids.into_iter().map(String::from).collect();
    ProjectTree { chosen, top: own(top), others: own(others), nodes: listed.into_iter().map(|(id, l)| (id.to_string(), l.node)).collect(), goals_listed: GoalsListed::All }
}
