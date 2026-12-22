//! The project tree of the copy (`projects.rs`). The rules are written as cases in `fixtures/project_tree_cases.json`, and
//! a second file of cases, `fixtures/project_tree_vectors.json`, holds a made-up lab asked as several people; both are
//! read by the one runner below, and another file of cases joins them as one more entry of `CASE_FILES`.

use std::collections::HashSet;

use serde_json::Value as Json;

use crate::projects::{steps, tree_of};
use crate::{project_tree, ListedPlace, ProjectTree, ReadAnswer, Record, Set, Store, Value};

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
    tree_of(WS, ME, server_keeps_links, of("node"), of("link"), of("pointer"))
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

/// What is answered is a form the window and the page read: `type` for a node's kind and a place's, every node by id, no
/// `places` for a node that has none and no `path` for a place that names none.
#[test]
fn the_tree_serializes_as_the_answer_names_it() {
    let got = tree(&copy(None, vec![
        node("a", "project", "Alpha"),
        node("c", "project", "Gamma"),
        part_of("l1", "a", WS),
        part_of("l2", "c", "a"),
        pointer("p1", "c", "repository", "forge.example/acme/widget", &[("path", "analysis")]),
        pointer("p2", "c", "folder", "/srv/data/run3", &[("role", "data")]),
    ]));
    assert_eq!(
        serde_json::to_value(&got).unwrap(),
        serde_json::json!({
            "chosen": false, "top": ["a"], "others": [],
            "nodes": { "a": { "name": "Alpha", "type": "project", "parts": ["c"] }, "c": { "name": "Gamma", "type": "project", "parts": [], "places": [
                { "pointer": "p1", "group": "code", "type": "repository", "address": "forge.example/acme/widget", "path": "analysis", "opens": true },
                { "pointer": "p2", "group": "data", "type": "folder", "address": "/srv/data/run3", "opens": true },
            ] } },
        })
    );
}

/// A name or a type is another member's text and is drawn in cells: control characters are spaces.
#[test]
fn control_characters_in_a_name_or_type_are_replaced() {
    let got = tree(&copy(None, vec![node("a", "project\u{1b}[2J", "Al\u{1b}[31mpha\nbeta")]));
    assert_eq!((got.nodes["a"].name.as_str(), got.nodes["a"].kind.as_str()), ("Al [31mpha beta", "project [2J"));
}

/// A store of `size` nodes, a link and a pointer for each, and the person's list: a tree of fan-out 5 under 50 roots, part of the
/// workspace, with every tenth node also part of a second parent.
fn large_store(size: usize) -> (tempfile::TempDir, Store) {
    let mut more = Vec::new();
    for n in 0..size {
        more.push(node(&format!("n{n:05}"), "project", &format!("Project {}", (n * 7919) % size)));
        let whole = if n < 50 { WS.to_string() } else { format!("n{:05}", n / 5) };
        more.push(part_of(&format!("l{n:05}"), &format!("n{n:05}"), &whole));
        more.push(pointer(&format!("p{n:05}"), &format!("n{n:05}"), "folder", &format!("/srv/{}", (n * 7919) % size), &[("role", "data")]));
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
    // A count that misses the records would pass any ratio: each node has a link and a pointer, and each is read.
    assert!(taken.0 >= 3 * SMALL && taken.1 >= 3 * LARGE, "the builder's steps are not counted: {taken:?}");
    assert!(grows_with_the_size(taken), "{SMALL} nodes took {} steps and {LARGE} took {}, over {ALLOWED_MULTIPLE} times", taken.0, taken.1);
    let tree = project_tree(&large_store(SMALL).1, true);
    assert_every_node_is_on_a_row(&tree, "2,000 nodes");
    assert_eq!(tree.nodes.values().map(|n| n.places.len()).sum::<usize>(), SMALL, "a place of each node");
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
