use super::*;
use crate::net::transport::{ProjectNode, ProjectsRead, SharedProjectsReply};
use std::collections::HashSet;

fn project(name: &str, kind: &str, parts: &[&str]) -> ProjectNode {
    ProjectNode { name: name.to_string(), kind: kind.to_string(), parts: parts.iter().map(|p| p.to_string()).collect() }
}

/// A made-up answer: the person's top level is Delta, Atlas and Ember (a paper); Atlas and Beacon are parts of each other (a
/// cycle); Cinder is part of Atlas and of Delta; Flint is at no one's top level and has Beacon as a part.
fn answer() -> ProjectsRead {
    ProjectsRead {
        revision: 7,
        server_revision: Some(10),
        connected: true,
        workspace: "7f3a9c01d5e24b68a0c3f1e9b2d47a56".to_string(),
        workspace_name: "Demo lab".to_string(),
        chosen: true,
        top: ["delta", "atlas", "ember"].map(String::from).to_vec(),
        others: vec!["flint".to_string()],
        nodes: [
            ("atlas", project("Atlas", "project", &["beacon", "cinder"])),
            ("beacon", project("Beacon", "project", &["atlas"])),
            ("cinder", project("Cinder", "project", &[])),
            ("delta", project("Delta", "project", &["cinder"])),
            ("ember", project("Ember", "paper", &[])),
            ("flint", project("Flint", "project", &["beacon"])),
        ]
        .into_iter()
        .map(|(id, node)| (id.to_string(), node))
        .collect(),
    }
}

fn held(answer: ProjectsRead) -> ProjectsView {
    let mut view = ProjectsView::default();
    assert!(view.told(SharedProjectsReply::Tree(answer)));
    view
}

fn session(name: &str) -> TreeNode {
    TreeNode { id: format!("sessions:host-a:{name}"), label: name.to_string(), kind: "session".to_string(), has_children: false, badges: Vec::new(), payload: Default::default() }
}

fn open(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|id| id.to_string()).chain(std::iter::once(ROOT_ID.to_string())).collect()
}

fn ids(rows: &[TreeRow]) -> Vec<&str> {
    rows.iter().map(|r| r.node.id.as_str()).collect()
}

fn labels(rows: &[TreeRow]) -> Vec<String> {
    rows.iter().map(|r| format!("{}{}", "  ".repeat(r.depth), r.node.label)).collect()
}

/// The root row says, in plain words, what the hub said or that the window has not heard; with no tree the Sandbox is the
/// only row beneath it.
#[test]
fn the_root_row_says_what_the_hub_said_and_with_no_tree_only_the_sandbox_is_beneath_it() {
    let down = ProjectsRead { connected: false, ..answer() };
    let nameless = ProjectsRead { workspace_name: String::new(), ..answer() };
    let nameless_down = ProjectsRead { workspace_name: String::new(), connected: false, ..answer() };
    let sandbox = || vec![session("alpha")];
    for (reply, hub_words, root, has_tree) in [
        (None, None, "Projects · reading the hub", false),
        (Some(SharedProjectsReply::Tree(answer())), None, "Projects · Demo lab", true),
        (Some(SharedProjectsReply::Tree(down)), None, "Projects · Demo lab · the hub's link to the server is down; this may be out of date", true),
        // The workspace's id is never a name: with no name the root row says only `Projects`.
        (Some(SharedProjectsReply::Tree(nameless)), None, "Projects", true),
        (Some(SharedProjectsReply::Tree(nameless_down)), None, "Projects · the hub's link to the server is down; this may be out of date", true),
        (Some(SharedProjectsReply::Unsupported), None, "Projects · the hub's daemon is older than this mode", false),
        (
            Some(SharedProjectsReply::NotJoined("no shared workspace is joined here;\nrun `sotd shared join`".to_string())),
            None,
            "Projects · no shared workspace is joined here; run `sotd shared join`",
            false,
        ),
        (Some(SharedProjectsReply::Refused("the server refused the read".to_string())), None, "Projects · the server refused the read", false),
        // A declared hub the window does not dial: its words replace the answer's, whatever the answer was, and the tree is not drawn.
        (
            Some(SharedProjectsReply::Tree(answer())),
            Some("the hub hub-z is not connected from this window"),
            "Projects · the hub hub-z is not connected from this window",
            false,
        ),
        (None, Some("the hub hub-z is not connected from this window"), "Projects · the hub hub-z is not connected from this window", false),
    ] {
        let mut view = ProjectsView::default();
        if let Some(reply) = reply {
            view.told(reply);
        }
        let rows = view.rows(hub_words, &open(&[]), sandbox());
        assert_eq!(rows[0].node.label, root);
        let rest = rows[1..].iter().map(|r| r.node.id.as_str()).collect::<Vec<_>>();
        if has_tree {
            assert_eq!(rest, ["projects:t/delta", "projects:t/atlas", "projects:t/ember", "projects:others", "projects:sandbox"], "{root}");
        } else {
            assert_eq!(rest, ["projects:sandbox"], "{root}");
        }
    }
}

/// An answer's rows come in the answer's order; a node of another type than project carries its type word; `Other projects`
/// is absent when there are none; the Sandbox is last and does not open when it holds nothing.
#[test]
fn the_rows_follow_the_answers_order_and_a_paper_carries_its_type() {
    let view = held(answer());
    let rows = view.rows(None, &open(&["projects:sandbox"]), vec![session("alpha"), session("bravo")]);
    assert_eq!(
        labels(&rows),
        ["Projects · Demo lab", "  Delta", "  Atlas", "  Ember · paper", "  Other projects", "  Sandbox", "    alpha", "    bravo"]
    );
    assert!(rows[1].node.has_children && !rows[3].node.has_children, "Delta has a part and Ember has none");
    let none = ProjectsRead { others: Vec::new(), ..answer() };
    let rows = held(none).rows(None, &open(&["projects:sandbox"]), Vec::new());
    assert_eq!(ids(&rows).last().copied(), Some("projects:sandbox"));
    assert!(!ids(&rows).contains(&"projects:others"), "Other projects stays when there are none");
    assert!(!rows.last().unwrap().node.has_children, "an empty Sandbox does not open");
}

/// A person whose copy shows no project as part of the workspace itself, on a server that keeps links, gets an answer with
/// no top level and nothing chosen: the rows are the root, `Other projects` holding every project, and the Sandbox.
#[test]
fn an_answer_with_no_top_level_has_the_root_other_projects_and_the_sandbox() {
    let mut a = answer();
    a.chosen = false;
    a.top = Vec::new();
    a.others = ["atlas", "beacon", "cinder", "delta", "ember", "flint"].map(String::from).to_vec();
    let view = held(a);
    let rows = view.rows(None, &open(&[]), vec![session("alpha")]);
    assert_eq!(ids(&rows), ["projects:", "projects:others", "projects:sandbox"]);
    assert!(rows[1].node.has_children, "Other projects opens");
    let rows = view.rows(None, &open(&["projects:others"]), vec![session("alpha")]);
    assert_eq!(
        labels(&rows),
        ["Projects · Demo lab", "  Other projects", "    Atlas", "    Beacon", "    Cinder", "    Delta", "    Ember · paper", "    Flint", "  Sandbox"]
    );
    assert!(ids(&rows)[2..8].iter().all(|id| id.starts_with("projects:o/")), "each is listed under Other projects");
    let none = ProjectsRead { others: Vec::new(), ..answer() };
    assert_eq!(ids(&held(ProjectsRead { top: Vec::new(), ..none }).rows(None, &open(&[]), Vec::new())), ["projects:", "projects:sandbox"]);
}

/// A node's row opens onto one group row, `Subprojects` with its count, and that onto the parts in the answer's order. A node
/// that is part of two is listed under each, each row with its own identity; no other group is drawn.
#[test]
fn an_open_node_lists_its_parts_under_one_group_and_a_node_part_of_two_is_listed_under_each() {
    let view = held(answer());
    let all = open(&["projects:t/delta", "projects:t/delta#subprojects", "projects:t/atlas", "projects:t/atlas#subprojects", "projects:others"]);
    let rows = view.rows(None, &all, Vec::new());
    assert_eq!(
        labels(&rows),
        [
            "Projects · Demo lab",
            "  Delta",
            "    Subprojects (1)",
            "      Cinder",
            "  Atlas",
            "    Subprojects (2)",
            "      Beacon",
            "      Cinder",
            "  Ember · paper",
            "  Other projects",
            "    Flint",
            "  Sandbox",
        ]
    );
    let cinder: Vec<&str> = ids(&rows).into_iter().filter(|id| id.ends_with("/cinder")).collect();
    assert_eq!(cinder, ["projects:t/delta/cinder", "projects:t/atlas/cinder"], "two rows, two identities");
    assert!(rows.iter().filter(|r| r.node.kind == "project_group").all(|r| r.node.has_children));
    // A group that is not open shows its count and nothing beneath it.
    let rows = view.rows(None, &open(&["projects:t/delta"]), Vec::new());
    assert_eq!(labels(&rows)[1..4], ["  Delta", "    Subprojects (1)", "  Atlas"]);
}

/// A cycle in the answer is never followed on its own: only what is open has rows, and a row's identity is its path from the
/// top, so Atlas open in two places keeps two rows.
#[test]
fn a_cycle_has_rows_only_as_far_as_it_is_open() {
    let view = held(answer());
    let mut all = open(&["projects:t/atlas", "projects:t/atlas#subprojects"]);
    assert_eq!(view.rows(None, &all, Vec::new()).len(), 9, "the root, three top-level rows, Atlas's group and its two parts, Others and the Sandbox");
    for id in ["projects:t/atlas/beacon", "projects:t/atlas/beacon#subprojects"] {
        all.insert(id.to_string());
    }
    let rows = view.rows(None, &all, Vec::new());
    assert!(ids(&rows).contains(&"projects:t/atlas/beacon/atlas"), "Atlas again, three levels down");
    let again = rows.iter().find(|r| r.node.id == "projects:t/atlas/beacon/atlas").unwrap();
    assert!(again.node.has_children && !again.expanded, "closed: the answer's cycle goes no further by itself");
    assert_eq!(rows.iter().filter(|r| r.node.payload.get("node").and_then(|v| v.as_str()) == Some("atlas")).count(), 2);
}

/// What the hub lists that the answer does not hold has no row and is not counted, and a node listed twice has one row.
#[test]
fn an_id_the_answer_does_not_hold_has_no_row_and_a_repeated_one_is_listed_once() {
    let mut a = answer();
    a.top = ["delta", "missing", "delta", "atlas"].map(String::from).to_vec();
    a.nodes.get_mut("atlas").unwrap().parts = ["gone", "beacon", "beacon"].map(String::from).to_vec();
    let rows = held(a).rows(None, &open(&["projects:t/atlas", "projects:t/atlas#subprojects"]), Vec::new());
    assert_eq!(labels(&rows)[1..7], ["  Delta", "  Atlas", "    Subprojects (1)", "      Beacon", "  Other projects", "  Sandbox"]);
    assert_eq!(ids(&rows).iter().filter(|id| **id == "projects:t/delta").count(), 1);
}

/// A node id that holds the characters row ids join with is escaped, so no two paths read as one.
#[test]
fn an_ids_separators_are_escaped_in_its_rows_identity() {
    let mut a = answer();
    a.top = vec!["a/b".to_string(), "a".to_string()];
    a.nodes.insert("a/b".to_string(), project("Slash", "project", &["a#c"]));
    a.nodes.insert("a".to_string(), project("Plain", "project", &["b"]));
    a.nodes.insert("a#c".to_string(), project("Hash", "project", &[]));
    a.nodes.insert("b".to_string(), project("B", "project", &[]));
    let all = open(&["projects:t/a%2Fb", "projects:t/a%2Fb#subprojects", "projects:t/a", "projects:t/a#subprojects"]);
    let rows = held(a).rows(None, &all, Vec::new());
    assert_eq!(
        ids(&rows)[1..9],
        ["projects:t/a%2Fb", "projects:t/a%2Fb#subprojects", "projects:t/a%2Fb/a%23c", "projects:t/a", "projects:t/a#subprojects", "projects:t/a/b", "projects:others", "projects:sandbox"]
    );
}

/// An `Unchanged` answer keeps the rows and the revision held; any other answer replaces them, and says so.
#[test]
fn an_unchanged_answer_keeps_the_rows_and_the_revision() {
    let mut view = held(answer());
    assert_eq!(view.revision(), Some(7));
    let before = ids(&view.rows(None, &open(&[]), Vec::new())).len();
    assert!(!view.told(SharedProjectsReply::Unchanged { revision: 7 }), "no rows changed");
    assert_eq!((view.revision(), ids(&view.rows(None, &open(&[]), Vec::new())).len()), (Some(7), before));
    assert!(!view.told(SharedProjectsReply::Tree(answer())), "the same tree again changes nothing");
    assert!(view.told(SharedProjectsReply::Tree(ProjectsRead { revision: 8, ..answer() })));
    assert_eq!(view.revision(), Some(8));
    // A refusal drops the tree: the next read carries no revision.
    assert!(view.told(SharedProjectsReply::Refused("no".to_string())));
    assert_eq!(view.revision(), None);
    assert!(!ProjectsView::default().told(SharedProjectsReply::Unchanged { revision: 3 }), "nothing held, nothing to keep");
}

/// Shift+ArrowLeft and Shift+ArrowRight on each kind of row of the opened tree: on a project or inside one they move to the
/// previous or next top-level project, and stay where there is none; under `Other projects` the previous is the last top-level
/// project and there is no next; on the root, `Other projects`, the Sandbox and a session they are not taken.
#[test]
fn shift_arrows_choose_a_top_level_project_on_project_rows_and_decline_on_the_rest() {
    let view = held(answer());
    let all = open(&[
        "projects:t/delta",
        "projects:t/delta#subprojects",
        "projects:t/atlas",
        "projects:t/atlas#subprojects",
        "projects:t/atlas/beacon",
        "projects:t/atlas/beacon#subprojects",
        "projects:others",
        "projects:o/flint",
        "projects:o/flint#subprojects",
        "projects:sandbox",
    ]);
    let rows = view.rows(None, &all, vec![session("alpha")]);
    let at = |id: &str| rows.iter().position(|r| r.node.id == id).unwrap_or_else(|| panic!("no row {id}: {:?}", ids(&rows)));
    let (delta, atlas, ember) = (at("projects:t/delta"), at("projects:t/atlas"), at("projects:t/ember"));
    let step = |from: &str, forward: bool| project_step(&rows, at(from), forward);
    for (from, previous, next) in [
        ("projects:t/delta", Some(None), Some(Some(atlas))),
        ("projects:t/delta#subprojects", Some(None), Some(Some(atlas))),
        ("projects:t/delta/cinder", Some(None), Some(Some(atlas))),
        ("projects:t/atlas", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas/beacon", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas/beacon/atlas", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/ember", Some(Some(atlas)), Some(None)),
        ("projects:o/flint", Some(Some(ember)), Some(None)),
        ("projects:o/flint#subprojects", Some(Some(ember)), Some(None)),
        ("projects:o/flint/beacon", Some(Some(ember)), Some(None)),
        ("projects:", None, None),
        ("projects:others", None, None),
        ("projects:sandbox", None, None),
        ("sessions:host-a:alpha", None, None),
    ] {
        assert_eq!((step(from, false), step(from, true)), (previous, next), "{from}");
    }
}
