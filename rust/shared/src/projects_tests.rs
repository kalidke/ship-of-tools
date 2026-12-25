//! The project tree of the copy (`projects.rs`). The rules are written as cases in `fixtures/project_tree_cases.json`, and
//! a second file of cases, `fixtures/project_tree_vectors.json`, holds a made-up lab asked as several people; both are
//! read by the one runner below, and another file of cases joins them as one more entry of `CASE_FILES`.

use std::collections::HashSet;

use serde_json::Value as Json;

use crate::projects::{steps, tree_of};
use crate::{project_tree, GoalsListed, ListedPlace, ListedTask, ProjectTree, ReadAnswer, Record, Set, Store, Value};

const WS: &str = "ws";
/// The person's member id; their own node has an id of its own and names the member in its `member` field.
const ME: &str = "me";
const OWN: &str = "own-me";

/// The files of written cases, by name: the one place a vectors file from another writer is added.
const CASE_FILES: [(&str, &str); 2] = [
    ("project_tree_cases.json", include_str!("fixtures/project_tree_cases.json")),
    ("project_tree_vectors.json", include_str!("fixtures/project_tree_vectors.json")),
];

fn record(kind: &str, id: &str, fields: &[(&str, &str)]) -> Record {
    let mut r = Record { kind: kind.into(), id: id.into(), ..Record::default() };
    for (name, value) in fields {
        r.fields.insert((*name).into(), Value::Text((*value).into()));
    }
    r
}

fn node(id: &str, kind: &str, name: &str) -> Record {
    record("node", id, &[("type", kind), ("name", name)])
}

fn part_of(id: &str, node: &str, whole: &str) -> Record {
    record("link", id, &[("node", node), ("to", whole), ("type", "part_of")])
}

/// A pointer of the node `of`, of this type at this address.
fn pointer(id: &str, of: &str, kind: &str, address: &str, more: &[(&str, &str)]) -> Record {
    record("pointer", id, &[&[("node", of), ("type", kind), ("address", address)], more].concat())
}

/// A goal of the node `of`, in this state, with its place among the node's goals when it has one.
fn goal(id: &str, of: &str, title: &str, state: &str, order: Option<i64>) -> Record {
    let mut r = record("goal", id, &[("node", of), ("title", title), ("state", state)]);
    r.fields.extend(order.map(|order| ("order".to_string(), Value::Int(order))));
    r
}

/// A task of the node `of`, in this state, under the goal it names when it names one.
fn task(id: &str, of: &str, title: &str, state: &str, goal: Option<&str>) -> Record {
    let mut r = record("task", id, &[("node", of), ("title", title), ("state", state)]);
    r.fields.extend(goal.map(|goal| ("goal".to_string(), Value::Text(goal.into()))));
    r
}

/// `record` as the change at `made` made it and the one at `changed` last changed it.
fn at(mut record: Record, made: u64, changed: u64) -> Record {
    (record.made.position, record.changed.position) = (made, changed);
    record
}

/// A member's own node: a node of type `person` that names the member in its `member` field.
fn own_node(id: &str, member: &str) -> Record {
    let mut r = node(id, "person", member);
    r.fields.insert("member".into(), Value::Text(member.into()));
    r
}

/// The records of a copy: the workspace's node, the person's own node (holding `top_level` when given) and `more`.
fn copy(top_level: Option<&[&str]>, more: Vec<Record>) -> Vec<Record> {
    let mut me = own_node(OWN, ME);
    if let Some(ids) = top_level {
        me.fields.insert("top_level".into(), Value::List(ids.iter().map(|s| s.to_string()).collect()));
    }
    [vec![node(WS, "workspace", "Lab"), me], more].concat()
}

/// The tree of a copy on a server that keeps links.
fn tree(records: &[Record]) -> ProjectTree {
    tree_on(true, records)
}

fn tree_on(server_keeps_links: bool, records: &[Record]) -> ProjectTree {
    let of = |kind: &'static str| records.iter().filter(move |r| r.kind == kind);
    tree_of(WS, ME, server_keeps_links, of("node"), of("link"), of("pointer"), of("goal"), of("task"))
}

fn store_of(records: Vec<Record>) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("shared"), WS, ME).unwrap();
    store.apply_read(&ReadAnswer { whole: true, records, since: Some("1".into()), ..ReadAnswer::default() });
    (dir, store)
}

/// Every node the tree lists is reached by a walk down from `top` or is in `others`, and none is in both: the row it is
/// shown on. Checked from the tree's own `parts`, never from the links it was made from.
fn assert_every_node_is_on_a_row(tree: &ProjectTree, what: &str) {
    let mut reached: HashSet<&str> = HashSet::new();
    let mut walk: Vec<&str> = tree.top.iter().map(String::as_str).collect();
    while let Some(id) = walk.pop() {
        let node = tree.nodes.get(id).unwrap_or_else(|| panic!("{what}: {id} is on a row and not listed"));
        if reached.insert(id) {
            walk.extend(node.parts.iter().map(String::as_str));
        }
    }
    let others: HashSet<&str> = tree.others.iter().map(String::as_str).collect();
    assert_eq!(others.len(), tree.others.len(), "{what}: an other twice");
    assert_eq!(tree.top.iter().collect::<HashSet<_>>().len(), tree.top.len(), "{what}: a top twice");
    for id in tree.nodes.keys() {
        assert!(reached.contains(id.as_str()) != others.contains(id.as_str()), "{what}: {id} is on {} rows", if reached.contains(id.as_str()) { "two" } else { "no" });
    }
    for part in tree.nodes.values().flat_map(|n| &n.parts) {
        assert!(tree.nodes.contains_key(part), "{what}: a part {part} that is not listed");
    }
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array().expect("a list").iter().map(|s| s.as_str().expect("text").to_string()).collect()
}

/// One written case as records, run, and compared with what it expects. A case holds its `nodes` and `links` itself or
/// names a `world` of its file that does; `server_keeps_links` (true when left out) is the one fact the function takes from
/// its caller; `expect` names only what the case is held to, `chosen`, `top`, `others`, the
/// `parts` of some nodes and the nodes `listed`.
fn run_case(world: &Json, case: &Json) {
    let name = case["name"].as_str().expect("a name");
    let field = |t: &Json, i: usize| t[i].as_str().unwrap_or_else(|| panic!("{name}: a member {i} of {t}")).to_string();
    let source = match case["world"].as_str() {
        Some(w) => world.get(w).unwrap_or_else(|| panic!("{name}: no world {w}")),
        None => case,
    };
    let mut records = Vec::new();
    for n in source["nodes"].as_array().expect("nodes") {
        let mut r = node(&field(n, 0), &field(n, 1), &field(n, 2));
        if n.get(3).is_some() {
            r.fields.insert("state".into(), Value::Text(field(n, 3)));
        }
        records.push(r);
    }
    for (i, l) in source["links"].as_array().expect("links").iter().enumerate() {
        let mut r = record("link", &format!("link-{i}"), &[("node", &field(l, 0)), ("to", &field(l, 1)), ("type", &field(l, 2))]);
        if l.get(3).is_some() {
            r.fields.insert("state".into(), Value::Text(field(l, 3)));
        }
        records.push(r);
    }
    // Other members' own nodes, as `{member: top_level}`: a server never gives them, and a copy that held one would not read
    // another person's list as this person's.
    for (member, list) in case["other_members"].as_object().into_iter().flatten() {
        let mut r = own_node(&format!("own-{member}"), member);
        r.fields.insert("top_level".into(), Value::List(strings(list)));
        records.push(r);
    }
    if case["no_member_node"].as_bool() != Some(true) {
        let list = case.get("top_level").map(strings);
        let borrowed: Option<Vec<&str>> = list.as_ref().map(|l| l.iter().map(String::as_str).collect());
        records.extend(copy(borrowed.as_deref(), vec![]));
    } else {
        records.push(node(WS, "workspace", "Lab"));
    }
    let got = tree_on(case["server_keeps_links"].as_bool() != Some(false), &records);
    assert_every_node_is_on_a_row(&got, name);
    let want = &case["expect"];
    if let Some(chosen) = want.get("chosen") {
        assert_eq!(Some(got.chosen), chosen.as_bool(), "{name}: chosen");
    }
    assert_eq!(got.top, strings(&want["top"]), "{name}: top");
    if let Some(others) = want.get("others") {
        assert_eq!(got.others, strings(others), "{name}: others");
    }
    if let Some(listed) = want.get("listed") {
        assert_eq!(got.nodes.keys().cloned().collect::<Vec<_>>(), strings(listed), "{name}: the nodes listed");
    }
    for (id, parts) in want["parts"].as_object().into_iter().flatten() {
        assert_eq!(got.nodes[id].parts, strings(parts), "{name}: the parts of {id}");
    }
}

/// The rules of the tree, one case each: the starting set on a server that keeps links and on one that keeps none, the person's list, what is left
/// out, a cycle, a node part of two, the order. Every case of every file runs, and the failures are named together, each
/// with its file and case, so one read of a failing run shows every case that is wrong. Left out of the vectors file is the
/// answer of a page that keeps no top level of its own, which this function never serves.
#[test]
fn the_written_cases_hold() {
    let mut failed = Vec::new();
    for (file, text) in CASE_FILES {
        let cases: Json = serde_json::from_str(text).unwrap_or_else(|e| panic!("{file}: {e}"));
        let list = cases["cases"].as_array().unwrap_or_else(|| panic!("{file}: no cases"));
        assert!(!list.is_empty(), "{file}");
        for case in list {
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_case(&cases["worlds"], case)));
            if let Err(why) = ran {
                let why = why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                failed.push(format!("{file}: {why}"));
            }
        }
    }
    assert!(failed.is_empty(), "{} written cases fail:\n{}", failed.len(), failed.join("\n"));
}

/// A small deterministic generator, so the sweep is the same on every run.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % below
    }
}

/// Every node the person sees is on a row, for graphs of every shape: the person's list absent, empty, partial and naming
/// ids the copy lacks; the server keeping links and not; cycles, a node part of several, ended links and retired
/// nodes. About 1,500 small graphs, on one thread, in well under a second.
#[test]
fn every_node_the_person_sees_is_on_a_row() {
    let mut rng = Lcg(7);
    let kinds = ["project", "project", "project", "paper", "person", "instrument"];
    for graph in 0..1500 {
        let size = 1 + rng.next(14);
        let mut more = Vec::new();
        for n in 0..size {
            let mut r = node(&format!("n{n}"), kinds[rng.next(kinds.len())], &format!("Name {}", rng.next(5)));
            if rng.next(8) == 0 {
                r.fields.insert("state".into(), Value::Text("retired".into()));
            }
            more.push(r);
        }
        let keeps_links = rng.next(4) != 0;
        for l in 0..rng.next(size * 2 + 1) {
            let whole = if rng.next(3) == 0 { WS.to_string() } else { format!("n{}", rng.next(size + 1)) };
            let mut link = part_of(&format!("l{l}"), &format!("n{}", rng.next(size + 1)), &whole);
            if rng.next(6) == 0 {
                link.fields.insert("state".into(), Value::Text("ended".into()));
            }
            more.push(link);
        }
        let list: Option<Vec<String>> = match rng.next(4) {
            0 => None,
            1 => Some(vec![]),
            _ => Some((0..rng.next(size + 3)).map(|_| format!("n{}", rng.next(size + 2))).collect()),
        };
        let borrowed: Option<Vec<&str>> = list.as_ref().map(|l| l.iter().map(String::as_str).collect());
        let got = tree_on(keeps_links, &copy(borrowed.as_deref(), more));
        assert_every_node_is_on_a_row(&got, &format!("graph {graph} with list {list:?}"));
        assert_eq!(got.chosen, list.is_some(), "graph {graph}");
    }
}

/// Through a store: the workspace's id and the person's id the store was opened with are the nodes left out, and the
/// person's own list is read from their node in the copy.
#[test]
fn a_stores_tree_is_made_for_the_member_it_was_opened_for() {
    let (_dir, store) = store_of(copy(
        Some(&["b", "a"]),
        vec![node("a", "project", "Alpha"), node("b", "project", "Beta"), node("u", "person", "person-b"), part_of("l1", "a", WS), part_of("l2", "b", "a")],
    ));
    let got = project_tree(&store, true);
    assert_eq!((got.chosen, got.top.as_slice(), got.others.as_slice()), (true, ["b".to_string(), "a".to_string()].as_slice(), [].as_slice()));
    assert_eq!(got.nodes.keys().map(String::as_str).collect::<Vec<_>>(), ["a", "b"], "neither the workspace, the person nor a person is listed");
    // A list that is not a list of texts is no list: the starting set stands.
    let mut me = own_node(OWN, ME);
    me.fields.insert("top_level".into(), Value::Int(3));
    let (_dir, store) = store_of(vec![node(WS, "workspace", "Lab"), me, node("a", "project", "Alpha"), part_of("l1", "a", WS)]);
    let got = project_tree(&store, true);
    assert_eq!((got.chosen, got.top), (false, vec!["a".to_string()]));
}

/// The starting set rests on what the server keeps, not on what the copy happens to hold: a person with no right on the
/// workspace's node sees no link to it, on a server that keeps links, and has an empty starting set with every project
/// they see among the others. Only a server that keeps no link gives every project that is part of no other.
#[test]
fn a_copy_with_no_link_to_the_workspaces_node_on_a_server_that_keeps_links_has_an_empty_starting_set() {
    let records = copy(None, vec![node("a", "project", "Alpha"), node("b", "project", "Beta"), part_of("l1", "b", "a")]);
    let got = tree_on(true, &records);
    assert_eq!((got.chosen, got.top.as_slice(), got.others.as_slice()), (false, [].as_slice(), ["a".to_string(), "b".to_string()].as_slice()));
    let got = tree_on(false, &records);
    assert_eq!((got.chosen, got.top.as_slice(), got.others.as_slice()), (false, ["a".to_string()].as_slice(), [].as_slice()));
}

/// A node's places are its pointers that have not ended, each once, in the first of the four groups it fits, group by group
/// and by address within one; a pointer that fits none and one of a node that is not listed are on no row.
#[test]
fn a_nodes_places_are_its_active_pointers_in_the_first_of_four_groups_they_fit() {
    let got = tree(&copy(None, vec![
        node("a", "project", "Atlas"),
        node("b", "project", "Beacon"),
        record("node", "old", &[("type", "project"), ("name", "Old"), ("state", "retired")]),
        pointer("p-ref", "a", "web page", "https://forge.example/notes", &[("role", "references")]),
        pointer("p-out", "a", "folder", "/srv/out", &[("role", "results")]),
        pointer("p-b", "a", "folder", "/srv/Beta", &[("role", "data")]),
        pointer("p-a", "a", "folder", "/srv/alpha", &[("role", "data"), ("state", "active")]),
        pointer("p-B", "a", "folder", "/srv/beta", &[("role", "data")]),
        pointer("p-2", "a", "folder", "/srv/alpha", &[("role", "data")]),
        // A repository is code whatever its role.
        pointer("p-code", "a", "repository", "forge.example/acme/widget", &[("role", "data"), ("path", "analysis")]),
        pointer("p-odd", "a", "folder", "/srv/run\u{1b}[2J", &[("role", "references"), ("path", "x\ny")]),
        // On no row: a role that is no group, no role, an ended pointer, and pointers of nodes that are not listed.
        pointer("p-role", "a", "folder", "/srv/other", &[("role", "scratch")]),
        pointer("p-none", "a", "folder", "/srv/none", &[]),
        pointer("p-ended", "a", "folder", "/srv/ended", &[("role", "data"), ("state", "ended")]),
        pointer("p-old", "old", "folder", "/srv/old", &[("role", "data")]),
        pointer("p-gone", "no-such-node", "folder", "/srv/gone", &[("role", "data")]),
        pointer("p-ws", WS, "repository", "forge.example/acme/lab", &[]),
    ]));
    let place = |pointer: &str, group: &'static str, kind: &str, address: &str, path: Option<&str>, opens: bool| ListedPlace {
        pointer: pointer.into(), group, kind: kind.into(), address: address.into(), path: path.map(String::from), opens,
    };
    assert_eq!(got.nodes["a"].places, [
        place("p-code", "code", "repository", "forge.example/acme/widget", Some("analysis"), true),
        place("p-2", "data", "folder", "/srv/alpha", None, true),
        place("p-a", "data", "folder", "/srv/alpha", None, true),
        place("p-b", "data", "folder", "/srv/Beta", None, true),
        place("p-B", "data", "folder", "/srv/beta", None, true),
        place("p-out", "results", "folder", "/srv/out", None, true),
        place("p-odd", "references", "folder", "/srv/run [2J", Some("x y"), true),
        place("p-ref", "references", "web page", "https://forge.example/notes", None, false),
    ]);
    assert_eq!(got.nodes["b"].places, []);
    assert_eq!(got.nodes.len(), 2);
}

/// A node's goals are those that are not dropped, by their order and within one order by title, those without an order last and a met one
/// where its order puts it, each with its tasks that are not dropped, the unfinished first. No record here has a position, so
/// each part is by title. Every other task of the node is of no goal: one that names none, one whose goal was dropped, is another node's or is not in the copy.
#[test]
fn a_nodes_goals_come_in_their_order_each_with_its_tasks_and_the_tasks_of_no_goal_apart() {
    let mut odd = goal("g-odd", "a", "An order that is no number", "open", None);
    odd.fields.insert("order".into(), Value::Text("1".into()));
    let got = tree(&copy(None, vec![
        node("a", "project", "Atlas"),
        node("b", "project", "Beacon"),
        record("node", "old", &[("type", "project"), ("name", "Old"), ("state", "retired")]),
        goal("g-none", "a", "A goal with no order", "open", None),
        odd,
        goal("g-two", "a", "Align the frames", "open", Some(2)),
        goal("g-met", "a", "Write it up", "met", Some(1)),
        goal("g-same-2", "a", "Beta", "open", Some(3)),
        goal("g-same-1", "a", "alpha", "open", Some(3)),
        goal("g-dropped", "a", "Try the old fit", "dropped", Some(0)),
        goal("g-other", "b", "Beacon's goal", "open", Some(1)),
        goal("g-old", "old", "A retired node's", "open", Some(1)),
        goal("g-gone", "no-such-node", "No node's", "open", Some(1)),
        // Under one goal: the unfinished by title whatever their state, then the done by title, and no dropped one.
        task("t1", "a", "Alpha is done", "done", Some("g-two")),
        task("t2", "a", "delta", "open", Some("g-two")),
        task("t3", "a", "Charlie", "ready", Some("g-two")),
        task("t4", "a", "Bravo is done", "done", Some("g-two")),
        task("t5", "a", "Bravo", "dropped", Some("g-two")),
        task("t6", "a", "charlie", "open", Some("g-two")),
        task("t7", "a", "Charlie", "open", Some("g-two")),
        task("t8", "a", "Print it", "open", Some("g-met")),
        // Of no goal.
        task("t9", "a", "An own one, done", "done", None),
        task("u1", "a", "Under a dropped goal", "open", Some("g-dropped")),
        task("u2", "a", "Under another node's goal", "open", Some("g-other")),
        task("u3", "a", "Under a goal the copy lacks", "ready", Some("no-such-goal")),
        task("u4", "a", "Of no goal and dropped", "dropped", None),
        // Of a node the tree does not list, whatever goal they name.
        task("v1", "old", "A retired node's", "open", None),
        task("v2", "no-such-node", "No node's", "open", Some("g-two")),
        record("task", "v3", &[("title", "Of nothing"), ("goal", "g-two")]),
    ]));
    let ids = |tasks: &[ListedTask]| tasks.iter().map(|t| t.id.clone()).collect::<Vec<_>>().join(" ");
    let goals: Vec<(&str, &str, String)> = got.nodes["a"].goals.iter().map(|g| (g.id.as_str(), g.state.as_str(), ids(&g.tasks))).collect();
    assert_eq!(goals, [
        ("g-met", "met", "t8".to_string()),
        ("g-two", "open", "t3 t7 t6 t2 t1 t4".to_string()),
        ("g-same-1", "open", String::new()),
        ("g-same-2", "open", String::new()),
        ("g-none", "open", String::new()),
        ("g-odd", "open", String::new()),
    ]);
    assert_eq!(ids(&got.nodes["a"].tasks), "u1 u3 u2 t9");
    assert_eq!(got.nodes["b"].goals.iter().map(|g| (g.id.as_str(), g.tasks.len())).collect::<Vec<_>>(), [("g-other", 0)]);
    assert_eq!((got.nodes["b"].tasks.as_slice(), got.nodes.len(), got.goals_listed), ([].as_slice(), 2, GoalsListed::All));
}

/// Unfinished tasks are in the order they were made, whatever their state and whatever has changed since, those of one change by
/// title and then by id. The finished are behind them, the one changed last first. A record with no position is behind those of
/// its part that have one. A goal's tasks and those of no goal are in one order.
#[test]
fn unfinished_tasks_come_as_they_were_made_and_then_the_finished_the_last_changed_first() {
    let tasks = |goal: Option<&str>| {
        let task = |id: &str, title: &str, state: &str| task(&format!("{}{id}", goal.unwrap_or("none")), "a", title, state, goal);
        vec![
            task("-u-no-place-b", "B, with no place", "open"),
            task("-u-no-place-a", "a, with no place", "open"),
            at(task("-u5", "Analyze the weights", "open"), 5, 5),
            at(task("-u4", "Weigh the samples", "ready"), 4, 30),
            at(task("-u7-2", "beta, of the same change", "open"), 7, 7),
            at(task("-u7-3", "beta, of the same change", "open"), 7, 7),
            at(task("-u7-1", "Gamma, of the same change", "open"), 7, 7),
            task("-d-no-place", "A, done, with no place", "done"),
            at(task("-d20", "A, done first", "done"), 3, 20),
            at(task("-d21-b", "c, done last", "done"), 1, 21),
            at(task("-d21-a", "B, done last", "done"), 2, 21),
        ]
    };
    let records = [vec![node("a", "project", "Atlas"), goal("g", "a", "Weigh and analyze", "open", None)], tasks(Some("g")), tasks(None)].concat();
    let want = ["-u4", "-u5", "-u7-2", "-u7-3", "-u7-1", "-u-no-place-a", "-u-no-place-b", "-d21-a", "-d21-b", "-d20", "-d-no-place"];
    // As the copy holds them, in id order, and the other way round: the order they are read in decides nothing.
    for records in [records.clone(), records.into_iter().rev().collect()] {
        let got = tree(&copy(None, records));
        let ids = |tasks: &[ListedTask], goal: &str| tasks.iter().map(|t| t.id.strip_prefix(goal).unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(ids(&got.nodes["a"].goals[0].tasks, "g"), want);
        assert_eq!(ids(&got.nodes["a"].tasks, "none"), want);
    }
}

/// Goals with an order are by it, whenever they were made, and those with none come after them. Goals of one order, and those with
/// none, are in the order they were made: of one change by title and then by id, and those with no position last.
#[test]
fn goals_with_no_order_come_after_the_others_as_they_were_made() {
    let got = tree(&copy(None, vec![
        node("a", "project", "Atlas"),
        goal("no-place", "a", "A goal with no place", "open", None),
        at(goal("made-6-b", "a", "beta", "open", None), 6, 6),
        at(goal("made-6-a", "a", "Alpha", "met", None), 6, 6),
        at(goal("made-6-c", "a", "beta", "open", None), 6, 6),
        at(goal("made-5", "a", "Zeta", "open", None), 5, 40),
        at(goal("order-2", "a", "Order two", "open", Some(2)), 1, 1),
        at(goal("order-1-b", "a", "Order one, b", "open", Some(1)), 2, 2),
        goal("order-1-no-place", "a", "A, order one, with no place", "open", Some(1)),
        at(goal("order-1-d", "a", "Order one, d", "open", Some(1)), 9, 9),
        at(goal("order-1-a", "a", "Order one, a", "open", Some(1)), 9, 9),
    ]));
    let ids: Vec<&str> = got.nodes["a"].goals.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(ids, ["order-1-b", "order-1-a", "order-1-d", "order-1-no-place", "order-2", "made-5", "made-6-a", "made-6-b", "made-6-c", "no-place"]);
}

/// A goal's and a task's title and state are other members' text and short: control characters are spaces, 100 characters
/// stay whole and one more is cut to 99 and a mark, and a field that is missing or is not text is empty.
#[test]
fn a_goals_and_a_tasks_title_and_state_are_one_short_line_of_text() {
    let wide = |characters: usize| "\u{1f52d}".repeat(characters);
    let cases = [
        ("Al\u{1b}[31mign\nit".to_string(), "Al [31mign it".to_string()),
        (wide(100), wide(100)),
        (wide(101), format!("{}…", wide(99))),
        (String::new(), String::new()),
    ];
    for (written, shown) in &cases {
        let got = tree(&copy(None, vec![node("a", "project", "Atlas"), goal("g", "a", written, written, None), task("t", "a", written, written, Some("g")), task("u", "a", written, written, None)]));
        let of = &got.nodes["a"];
        for (title, state) in [(&of.goals[0].title, &of.goals[0].state), (&of.goals[0].tasks[0].title, &of.goals[0].tasks[0].state), (&of.tasks[0].title, &of.tasks[0].state)] {
            assert_eq!((title, state), (shown, shown));
        }
    }
    let mut numbered = record("goal", "g", &[("node", "a")]);
    numbered.fields.insert("state".into(), Value::Int(3));
    let got = tree(&copy(None, vec![node("a", "project", "Atlas"), numbered, record("task", "t", &[("node", "a")])]));
    let of = &got.nodes["a"];
    assert_eq!((of.goals[0].title.as_str(), of.goals[0].state.as_str(), of.tasks[0].title.as_str(), of.tasks[0].state.as_str()), ("", "", "", ""));
}

/// What is answered is a form the window and the page read: `type` for a node's kind and a place's, every node by id, no
/// `places`, `goals` or `tasks` for a node that has none, no `tasks` for a goal that has none and no `path` for a place that
/// names none.
#[test]
fn the_tree_serializes_as_the_answer_names_it() {
    let got = tree(&copy(None, vec![
        node("a", "project", "Alpha"),
        node("c", "project", "Gamma"),
        part_of("l1", "a", WS),
        part_of("l2", "c", "a"),
        pointer("p1", "c", "repository", "forge.example/acme/widget", &[("path", "analysis")]),
        pointer("p2", "c", "folder", "/srv/data/run3", &[("role", "data")]),
        node("d", "project", "Delta"),
        goal("g1", "c", "Resolve the drift", "open", Some(1)),
        goal("g2", "c", "Write it up", "met", Some(2)),
        task("t1", "c", "Check the fit", "ready", Some("g1")),
        task("t2", "d", "Order a filter", "open", None),
    ]));
    assert_eq!(
        serde_json::to_value(&got).unwrap(),
        serde_json::json!({
            "chosen": false, "top": ["a"], "others": ["d"], "goals_listed": "all",
            "nodes": { "a": { "name": "Alpha", "type": "project", "parts": ["c"] }, "c": { "name": "Gamma", "type": "project", "parts": [], "places": [
                { "pointer": "p1", "group": "code", "type": "repository", "address": "forge.example/acme/widget", "path": "analysis", "opens": true },
                { "pointer": "p2", "group": "data", "type": "folder", "address": "/srv/data/run3", "opens": true },
            ], "goals": [
                { "id": "g1", "title": "Resolve the drift", "state": "open", "tasks": [{ "id": "t1", "title": "Check the fit", "state": "ready" }] },
                { "id": "g2", "title": "Write it up", "state": "met" },
            ] }, "d": { "name": "Delta", "type": "project", "parts": [], "tasks": [{ "id": "t2", "title": "Order a filter", "state": "open" }] } },
        })
    );
    let said = |listed: GoalsListed| serde_json::to_value(listed).unwrap();
    assert_eq!([said(GoalsListed::All), said(GoalsListed::Unfinished), said(GoalsListed::None)], ["all", "unfinished", "none"]);
}

/// A tree within the room keeps every goal and task. One byte too long, it loses the done tasks and the met goals left with no
/// task, a met goal that holds an unfinished one staying; one byte too long for that, it loses every goal and task. Its names,
/// parts and places are the same in all three, and a tree with no goal and no task is `all` in any room.
#[test]
fn the_finished_are_left_out_first_then_every_goal_and_task_and_nothing_else() {
    let whole = tree(&copy(None, vec![
        node("a", "project", "Atlas"),
        node("b", "project", "Beacon"),
        part_of("l1", "a", WS),
        part_of("l2", "b", "a"),
        pointer("p1", "a", "folder", "/srv/data/run3", &[("role", "data")]),
        goal("g1", "a", "Resolve the drift", "open", Some(1)),
        goal("g2", "a", "Write it up", "met", Some(2)),
        goal("g3", "a", "Align the frames", "met", Some(3)),
        goal("g4", "a", "Print it", "met", Some(4)),
        goal("g5", "a", "Send it", "open", Some(5)),
        task("t1", "a", "Fit the drift data", "done", Some("g1")),
        task("t2", "a", "Check the fit", "ready", Some("g1")),
        task("t3", "a", "Write the methods", "done", Some("g2")),
        task("t4", "a", "Measure the beads", "open", Some("g3")),
        task("t5", "a", "Order a filter", "done", None),
        task("t6", "a", "Order a mirror", "open", None),
        task("t7", "b", "Clean the lens", "done", None),
        task("t8", "a", "Address it", "done", Some("g5")),
    ]));
    let size = |tree: &ProjectTree| serde_json::to_vec(tree).unwrap().len();
    // Each goal with its tasks, then the tasks of none.
    let held = |tree: &ProjectTree, id: &str| {
        let tasks = |tasks: &[ListedTask]| tasks.iter().map(|t| format!(" {}", t.id)).collect::<String>();
        let of = &tree.nodes[id];
        of.goals.iter().map(|g| format!("{}{}", g.id, tasks(&g.tasks))).chain([format!("-{}", tasks(&of.tasks))]).collect::<Vec<_>>().join(", ")
    };
    // The tree without its goals and tasks, to which every cut one is equal.
    let bare = |tree: &ProjectTree| {
        let mut tree = tree.clone();
        tree.goals_listed = GoalsListed::All;
        tree.nodes.values_mut().for_each(|n| (n.goals, n.tasks) = (Vec::new(), Vec::new()));
        tree
    };
    let enough = whole.clone().within(size(&whole));
    assert_eq!(enough, whole);
    assert_eq!((held(&whole, "a").as_str(), held(&whole, "b").as_str()), ("g1 t2 t1, g2 t3, g3 t4, g4, g5 t8, - t6 t5", "- t7"));

    let unfinished = whole.clone().within(size(&whole) - 1);
    assert_eq!((unfinished.goals_listed, held(&unfinished, "a").as_str(), held(&unfinished, "b").as_str()), (GoalsListed::Unfinished, "g1 t2, g3 t4, g5, - t6", "-"));
    assert_eq!(whole.clone().within(size(&unfinished)), unfinished, "exactly enough for the unfinished");

    let none = whole.clone().within(size(&unfinished) - 1);
    assert_eq!((none.goals_listed, held(&none, "a").as_str(), held(&none, "b").as_str()), (GoalsListed::None, "-", "-"));
    assert_eq!(whole.clone().within(0), none, "nothing else is left out, however long the rest is");
    for cut in [&unfinished, &none] {
        assert_eq!(bare(cut), bare(&whole));
    }
    let without = bare(&whole);
    assert_eq!(without.clone().within(0), without);
}

/// A name or a type is another member's text and is drawn in cells: control characters are spaces.
#[test]
fn control_characters_in_a_name_or_type_are_replaced() {
    let got = tree(&copy(None, vec![node("a", "project\u{1b}[2J", "Al\u{1b}[31mpha\nbeta")]));
    assert_eq!((got.nodes["a"].name.as_str(), got.nodes["a"].kind.as_str()), ("Al [31mpha beta", "project [2J"));
}

/// A store of `size` nodes, a link, a pointer, a goal, a task of that goal and a task of none for each, and the person's list: a tree of fan-out 5 under 50 roots, part of the
/// workspace, with every tenth node also part of a second parent.
fn large_store(size: usize) -> (tempfile::TempDir, Store) {
    let mut more = Vec::new();
    for n in 0..size {
        more.push(node(&format!("n{n:05}"), "project", &format!("Project {}", (n * 7919) % size)));
        let whole = if n < 50 { WS.to_string() } else { format!("n{:05}", n / 5) };
        more.push(part_of(&format!("l{n:05}"), &format!("n{n:05}"), &whole));
        more.push(pointer(&format!("p{n:05}"), &format!("n{n:05}"), "folder", &format!("/srv/{}", (n * 7919) % size), &[("role", "data")]));
        let (of, held) = (format!("n{n:05}"), format!("g{n:05}"));
        more.push(goal(&held, &of, &format!("Goal {}", (n * 7919) % size), "open", Some((n % 7) as i64)));
        more.push(task(&format!("t{n:05}"), &of, &format!("Task {}", (n * 7919) % size), "open", Some(&held)));
        more.push(task(&format!("u{n:05}"), &of, &format!("Task {}", (n * 7919) % size), "done", None));
        if n % 10 == 0 && n >= 50 {
            more.push(part_of(&format!("m{n:05}"), &format!("n{n:05}"), &format!("n{:05}", n / 7)));
        }
    }
    let list: Vec<String> = (0..40).map(|n| format!("n{:05}", n * 3)).collect();
    let borrowed: Vec<&str> = list.iter().map(String::as_str).collect();
    store_of(copy(Some(&borrowed), more))
}

const SMALL: usize = 2000;
const LARGE: usize = 8000;
/// The most the steps on `LARGE` may be as a multiple of the steps on `SMALL`, four times the nodes: a linear or near-linear
/// function takes about 4 times (n log n about 4.7), and a quadratic one 16.
const ALLOWED_MULTIPLE: usize = 6;

/// The steps `work` takes over a store of `SMALL` nodes and over one of `LARGE`. They are counted, not timed, so they are the
/// same on every computer, under any load.
fn steps_of(work: impl Fn(&Store)) -> (usize, usize) {
    let on = |size: usize| {
        let (_dir, store) = large_store(size);
        steps::of(|| work(&store))
    };
    (on(SMALL), on(LARGE))
}

/// The one check of both tests below: the steps grow no faster than the copy's size, by `ALLOWED_MULTIPLE`.
fn grows_with_the_size((small, large): (usize, usize)) -> bool {
    large <= small * ALLOWED_MULTIPLE
}

/// The tree of a large copy is made without a cost that grows faster than its size, so a person with many projects does not
/// wait on the square of their number: four times the nodes take at most `ALLOWED_MULTIPLE` times the steps.
#[test]
fn the_cost_of_a_tree_grows_no_faster_than_the_copys_size() {
    let taken = steps_of(|store| drop(project_tree(store, true)));
    // A count that misses the records would pass any ratio: each node has a link, a pointer, a goal and two tasks, and each is read.
    assert!(taken.0 >= 6 * SMALL && taken.1 >= 6 * LARGE, "the builder's steps are not counted: {taken:?}");
    assert!(grows_with_the_size(taken), "{SMALL} nodes took {} steps and {LARGE} took {}, over {ALLOWED_MULTIPLE} times", taken.0, taken.1);
    let tree = project_tree(&large_store(SMALL).1, true);
    assert_every_node_is_on_a_row(&tree, "2,000 nodes");
    assert_eq!(tree.nodes.values().map(|n| n.places.len()).sum::<usize>(), SMALL, "a place of each node");
    assert!(tree.nodes.values().all(|n| matches!(n.goals.as_slice(), [goal] if goal.tasks.len() == 1) && n.tasks.len() == 1), "a goal with its task and a task of none of each node");
}

/// The bound above is one a quadratic function does not meet: a stand-in that takes a step for each pair of the copy's nodes
/// takes 16 times the steps on four times the nodes.
#[test]
fn the_growth_bound_rejects_a_quadratic_stand_in() {
    let taken = steps_of(|store| {
        // The copy's nodes less the workspace's and the person's own.
        let n = store.records_of("node").count() - 2;
        (0..n * n).for_each(|_| steps::step());
    });
    assert_eq!(taken, (SMALL * SMALL, LARGE * LARGE));
    assert!(!grows_with_the_size(taken), "{SMALL} nodes took {} steps and {LARGE} took {}: not over {ALLOWED_MULTIPLE} times", taken.0, taken.1);
}

/// A person's top level set through the hub: the change is queued at a server of revision 11, and the read that brings the
/// server's record into the copy gives the tree the new order.
#[test]
fn a_read_after_a_change_of_the_top_level_gives_the_tree_the_new_order() {
    let more = || vec![node("a", "project", "Alpha"), node("b", "project", "Beta"), part_of("l1", "a", WS), part_of("l2", "b", WS)];
    let (_dir, mut store) = store_of(copy(Some(&["a", "b"]), more()));
    let said = |revision: u64| ReadAnswer { revision: Some(revision), ..ReadAnswer::default() };
    store.apply_read(&said(11));
    let list = |ids: &[&str]| Value::List(ids.iter().map(|s| s.to_string()).collect());
    let set = Set { kind: "node".into(), id: OWN.into(), field: "top_level".into(), expected: list(&["a", "b"]), value: list(&["b", "a"]) };
    store.queue(vec![set], 1, "page").unwrap();
    assert_eq!(project_tree(&store, true).top, ["a", "b"], "until the server's record is read the copy has the old order");
    let mut me = own_node(OWN, ME);
    me.fields.insert("top_level".into(), list(&["b", "a"]));
    store.apply_read(&ReadAnswer { records: vec![me], since: Some("2".into()), ..ReadAnswer::default() });
    let got = project_tree(&store, true);
    assert_eq!((got.chosen, got.top.as_slice()), (true, ["b".to_string(), "a".to_string()].as_slice()));
}
