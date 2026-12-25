use super::*;
use crate::net::transport::{ProjectNode, ProjectsRead, SharedProjectsReply};
use std::collections::HashSet;

fn project(name: &str, kind: &str, parts: &[&str]) -> ProjectNode {
    ProjectNode { name: name.to_string(), kind: kind.to_string(), parts: parts.iter().map(|p| p.to_string()).collect(), ..ProjectNode::default() }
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
        suggested: vec![],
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
        ..ProjectsRead::default()
    }
}

fn held(answer: ProjectsRead) -> ProjectsView {
    let mut view = ProjectsView::default();
    assert!(view.told(SharedProjectsReply::Tree(answer)));
    view
}

/// One computer the window lists sessions of: its row, `projects:sandbox/<name>`, and a session with no project for each name.
/// `host-a` is the hub.
fn computer(name: &str, sessions: &[&str]) -> Computer {
    holding(name, sessions.iter().map(|s| Listed { node: session(s), project: None, chat: false }).collect())
}

fn holding(name: &str, sessions: Vec<Listed>) -> Computer {
    let row = plain(&format!("projects:sandbox/{name}"), "projects_computer", name.to_string(), true);
    Computer { host: name.to_string(), name: name.to_string(), hub: name == "host-a", row, sessions, ended: Vec::new() }
}

/// An evening in December, seven hours behind UTC.
fn evening() -> chrono::DateTime<chrono::FixedOffset> {
    chrono::DateTime::parse_from_rfc3339("2026-12-25T20:00:00-07:00").expect("a time")
}

fn ended(chat: &str, node: &str, agent: &str, used_at: &str) -> EndedChat {
    EndedChat { chat: chat.to_string(), project_root: format!("/home/u/sot-projects/{chat}"), agent: agent.to_string(), project: project_ref(WORKSPACE, node), used_at: used_at.to_string() }
}

/// The computer with the ended chats the view holds of it.
fn with_ended(view: &ProjectsView, computer: Computer) -> Computer {
    Computer { ended: view.ended_of(&computer.host, &evening()), ..computer }
}

/// The id of the workspace the made-up answer is of.
const WORKSPACE: &str = "7f3a9c01d5e24b68a0c3f1e9b2d47a56";

fn project_ref(workspace: &str, node: &str) -> ProjectRef {
    ProjectRef { workspace: workspace.to_string(), node: node.to_string() }
}

/// A session of `host` as the Sessions tree draws it, with a glance after its name, placed in `node` or in none.
fn listed(host: &str, name: &str, node: Option<&str>, chat: bool) -> Listed {
    let mut info = crate::ui::nav::ws_info(name, &format!("{name}-session"));
    info.label = name.to_string();
    let node_row = session_rows(&host.to_string(), &[info]).remove(0);
    Listed { node: node_row, project: node.map(|n| project_ref(WORKSPACE, n)), chat }
}

fn session(name: &str) -> TreeNode {
    TreeNode { id: format!("sessions:host-a:{name}"), label: name.to_string(), kind: "session".to_string(), has_children: false, badges: Vec::new(), payload: Default::default() }
}

fn open(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|id| id.to_string()).chain(std::iter::once(ROOT_ID.to_string())).collect()
}

/// The rows but the four groups of a node's places, which every open node has and `places_tests.rs` holds.
fn but_places(rows: &[TreeRow]) -> impl Iterator<Item = &TreeRow> {
    rows.iter().filter(|r| !["#code", "#data", "#results", "#references"].iter().any(|group| r.node.id.ends_with(group)))
}

fn ids(rows: &[TreeRow]) -> Vec<&str> {
    but_places(rows).map(|r| r.node.id.as_str()).collect()
}

fn labels(rows: &[TreeRow]) -> Vec<String> {
    but_places(rows).map(|r| format!("{}{}", "  ".repeat(r.depth), r.node.label)).collect()
}

/// The root row says, in plain words, what the hub said or that the window has not heard; with no tree the Sandbox is the
/// only row beneath it. A hub the window does not dial replaces every answer and drops the tree; a hub whose connection is
/// down says so over any answer that is not a tree, and keeps a held tree with the words that it may be out of date.
#[test]
fn the_root_row_says_what_the_hub_said_and_with_no_tree_only_the_sandbox_is_beneath_it() {
    let down = ProjectsRead { connected: false, ..answer() };
    let nameless = ProjectsRead { workspace_name: String::new(), ..answer() };
    let nameless_down = ProjectsRead { workspace_name: String::new(), connected: false, ..answer() };
    let sandbox = || vec![computer("host-a", &["alpha"])];
    let undialed = || Hub::Undialed("the hub hub-z is not connected from this window".to_string());
    let offline = || Hub::Down("hub-z".to_string());
    let not_joined = || SharedProjectsReply::NotJoined("no shared workspace is joined here;\nrun `sotd shared join`".to_string());
    for (reply, hub, root, has_tree) in [
        (None, Hub::Up, "Projects · reading the hub", false),
        (Some(SharedProjectsReply::Tree(answer())), Hub::Up, "Projects · Demo lab", true),
        (Some(SharedProjectsReply::Tree(down)), Hub::Up, "Projects · Demo lab · the hub's link to the server is down; this may be out of date", true),
        // The workspace's id is never a name: with no name the root row says only `Projects`.
        (Some(SharedProjectsReply::Tree(nameless)), Hub::Up, "Projects", true),
        (Some(SharedProjectsReply::Tree(nameless_down)), Hub::Up, "Projects · the hub's link to the server is down; this may be out of date", true),
        (Some(SharedProjectsReply::Unsupported), Hub::Up, "Projects · the hub's daemon is older than this mode", false),
        (Some(not_joined()), Hub::Up, "Projects · no shared workspace is joined here; run `sotd shared join`", false),
        (Some(SharedProjectsReply::Refused("the server refused the read".to_string())), Hub::Up, "Projects · the server refused the read", false),
        // A declared hub the window does not dial: its words replace the answer's, whatever the answer was, and the tree is not drawn.
        (Some(SharedProjectsReply::Tree(answer())), undialed(), "Projects · the hub hub-z is not connected from this window", false),
        (None, undialed(), "Projects · the hub hub-z is not connected from this window", false),
        // A hub dialed whose connection is down: with no tree held the words say it is not connected, over what an older answer
        // said; with a tree held the tree stays, drawn as last read, and the root row says so.
        (None, offline(), "Projects · the hub hub-z is not connected", false),
        (Some(SharedProjectsReply::Unsupported), offline(), "Projects · the hub hub-z is not connected", false),
        (Some(not_joined()), offline(), "Projects · the hub hub-z is not connected", false),
        (Some(SharedProjectsReply::Tree(answer())), offline(), "Projects · Demo lab · the hub hub-z is not connected; this tree may be out of date", true),
        (Some(SharedProjectsReply::Tree(ProjectsRead { connected: false, ..answer() })), offline(), "Projects · Demo lab · the hub hub-z is not connected; this tree may be out of date", true),
        (Some(SharedProjectsReply::Tree(ProjectsRead { workspace_name: String::new(), ..answer() })), offline(), "Projects · the hub hub-z is not connected; this tree may be out of date", true),
    ] {
        let mut view = ProjectsView::default();
        if let Some(reply) = reply {
            view.told(reply);
        }
        let rows = view.rows(&hub, &open(&[]), sandbox());
        assert_eq!(rows[0].node.label, root);
        let rest = rows[1..].iter().map(|r| r.node.id.as_str()).collect::<Vec<_>>();
        if has_tree {
            assert_eq!(rest, ["projects:t/delta", "projects:t/atlas", "projects:t/ember", "projects:others", "projects:sandbox"], "{root}");
        } else {
            assert_eq!(rest, ["projects:sandbox"], "{root}");
        }
    }
    // The same answer, the hub back: the note is gone with no read between, since the reconnect asks again at once.
    let view = held(answer());
    let when = |hub: &Hub| view.rows(hub, &open(&[]), Vec::new())[0].node.label.clone();
    assert_eq!((when(&offline()).contains("not connected"), when(&Hub::Up)), (true, "Projects · Demo lab".to_string()));
}

/// An answer's rows come in the answer's order; a node of another type than project carries its type word; `Others`
/// is absent when there are none; the Sandbox is last and does not open when it holds nothing.
#[test]
fn the_rows_follow_the_answers_order_and_a_paper_carries_its_type() {
    let view = held(answer());
    let rows = view.rows(&Hub::Up, &open(&["projects:sandbox"]), vec![computer("host-a", &["alpha", "bravo"])]);
    assert_eq!(
        labels(&rows),
        ["Projects · Demo lab", "  Delta", "  Atlas", "  Ember · paper", "  Others", "  Sandbox", "    alpha", "    bravo"]
    );
    assert!(rows[1].node.has_children && rows[3].node.has_children, "every node's row opens, Ember's with nothing beneath it");
    let none = ProjectsRead { others: Vec::new(), ..answer() };
    let rows = held(none).rows(&Hub::Up, &open(&["projects:sandbox"]), Vec::new());
    assert_eq!(ids(&rows).last().copied(), Some("projects:sandbox"));
    assert!(!ids(&rows).contains(&"projects:others"), "Others stays when there are none");
    assert!(!rows.last().unwrap().node.has_children, "an empty Sandbox does not open");
}

/// A person whose copy shows no project as part of the workspace itself, on a server that keeps links, gets an answer with
/// no top level and nothing chosen: the rows are the root, `Others` holding every project, and the Sandbox.
#[test]
fn an_answer_with_no_top_level_has_the_root_other_projects_and_the_sandbox() {
    let mut a = answer();
    a.chosen = false;
    a.top = Vec::new();
    a.others = ["atlas", "beacon", "cinder", "delta", "ember", "flint"].map(String::from).to_vec();
    let view = held(a);
    let rows = view.rows(&Hub::Up, &open(&[]), vec![computer("host-a", &["alpha"])]);
    assert_eq!(ids(&rows), ["projects:", "projects:others", "projects:sandbox"]);
    assert!(rows[1].node.has_children, "Others opens");
    let rows = view.rows(&Hub::Up, &open(&["projects:others"]), vec![computer("host-a", &["alpha"])]);
    assert_eq!(
        labels(&rows),
        ["Projects · Demo lab", "  Others", "    Atlas", "    Beacon", "    Cinder", "    Delta", "    Ember · paper", "    Flint", "  Sandbox"]
    );
    assert!(ids(&rows)[2..8].iter().all(|id| id.starts_with("projects:o/")), "each is listed under Others");
    let none = ProjectsRead { others: Vec::new(), ..answer() };
    assert_eq!(ids(&held(ProjectsRead { top: Vec::new(), ..none }).rows(&Hub::Up, &open(&[]), Vec::new())), ["projects:", "projects:sandbox"]);
}

/// A node's row opens onto its group rows, `Subprojects` with its count, and that onto the parts in the answer's order. A node
/// that is part of two is listed under each, each row with its own identity; no group but `Chats` is drawn beside it.
#[test]
fn an_open_node_lists_its_parts_under_one_group_and_a_node_part_of_two_is_listed_under_each() {
    let view = held(answer());
    let all = open(&["projects:t/delta", "projects:t/delta#subprojects", "projects:t/atlas", "projects:t/atlas#subprojects", "projects:others"]);
    let rows = view.rows(&Hub::Up, &all, Vec::new());
    assert_eq!(
        labels(&rows),
        [
            "Projects · Demo lab",
            "  Delta",
            "    Subprojects (1)",
            "      Cinder",
            "    Chats (0) · only you",
            "  Atlas",
            "    Subprojects (2)",
            "      Beacon",
            "      Cinder",
            "    Chats (0) · only you",
            "  Ember · paper",
            "  Others",
            "    Flint",
            "  Sandbox",
        ]
    );
    let cinder: Vec<&str> = ids(&rows).into_iter().filter(|id| id.ends_with("/cinder")).collect();
    assert_eq!(cinder, ["projects:t/delta/cinder", "projects:t/atlas/cinder"], "two rows, two identities");
    assert!(rows.iter().filter(|r| r.node.label.starts_with("Subprojects")).all(|r| r.node.has_children));
    // A group that is not open shows its count and nothing beneath it.
    let rows = view.rows(&Hub::Up, &open(&["projects:t/delta"]), Vec::new());
    assert_eq!(labels(&rows)[1..4], ["  Delta", "    Subprojects (1)", "    Chats (0) · only you"]);
}

/// A cycle in the answer is never followed on its own: only what is open has rows, and a row's identity is its path from the
/// top, so Atlas open in two places keeps two rows.
#[test]
fn a_cycle_has_rows_only_as_far_as_it_is_open() {
    let view = held(answer());
    let mut all = open(&["projects:t/atlas", "projects:t/atlas#subprojects"]);
    assert_eq!(ids(&view.rows(&Hub::Up, &all, Vec::new())).len(), 10, "the root, three top-level rows, Atlas's two groups and its two parts, Others and the Sandbox");
    for id in ["projects:t/atlas/beacon", "projects:t/atlas/beacon#subprojects"] {
        all.insert(id.to_string());
    }
    let rows = view.rows(&Hub::Up, &all, Vec::new());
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
    let rows = held(a).rows(&Hub::Up, &open(&["projects:t/atlas", "projects:t/atlas#subprojects"]), Vec::new());
    assert_eq!(labels(&rows)[1..8], ["  Delta", "  Atlas", "    Subprojects (1)", "      Beacon", "    Chats (0) · only you", "  Others", "  Sandbox"]);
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
    let rows = held(a).rows(&Hub::Up, &all, Vec::new());
    assert_eq!(
        ids(&rows)[1..11],
        [
            "projects:t/a%2Fb", "projects:t/a%2Fb#subprojects", "projects:t/a%2Fb/a%23c", "projects:t/a%2Fb#chats",
            "projects:t/a", "projects:t/a#subprojects", "projects:t/a/b", "projects:t/a#chats", "projects:others", "projects:sandbox",
        ]
    );
}

/// An `Unchanged` answer keeps the rows and the revision held; any other answer replaces them, and says so.
#[test]
fn an_unchanged_answer_keeps_the_rows_and_the_revision() {
    let mut view = held(answer());
    assert_eq!(view.revision(), Some(7));
    let before = ids(&view.rows(&Hub::Up, &open(&[]), Vec::new())).len();
    assert!(!view.told(SharedProjectsReply::Unchanged { revision: 7, suggested: vec![] }), "no rows changed");
    assert_eq!((view.revision(), ids(&view.rows(&Hub::Up, &open(&[]), Vec::new())).len()), (Some(7), before));
    assert!(!view.told(SharedProjectsReply::Tree(answer())), "the same tree again changes nothing");
    assert!(view.told(SharedProjectsReply::Tree(ProjectsRead { revision: 8, ..answer() })));
    assert_eq!(view.revision(), Some(8));
    // A refusal drops the tree: the next read carries no revision.
    assert!(view.told(SharedProjectsReply::Refused("no".to_string())));
    assert_eq!(view.revision(), None);
    assert!(!ProjectsView::default().told(SharedProjectsReply::Unchanged { revision: 3, suggested: vec![] }), "nothing held, nothing to keep");
}

/// The answer with a goal of one task and a task of no goal in Atlas.
fn with_goals(mut answer: ProjectsRead) -> ProjectsRead {
    use crate::net::transport::{ProjectGoal, ProjectTask};
    let task = |id: &str| ProjectTask { id: id.to_string(), title: String::new(), state: "open".to_string() };
    let atlas = answer.nodes.get_mut("atlas").expect("Atlas");
    atlas.goals = vec![ProjectGoal { id: "drift".to_string(), title: "Resolve the drift".to_string(), state: "open".to_string(), tasks: vec![task("fit")] }];
    atlas.tasks = vec![task("filter")];
    answer.goals_listed = "all".to_string();
    answer
}

/// The rows of a project's goals and tasks are inside it, so the keys that act for a project (its chat, a held session's place) act
/// for that one: for the project the row is under, where the project is a part of another.
#[test]
fn a_goal_and_a_task_name_the_project_they_are_in() {
    let view = held(with_goals(answer()));
    let goals = |atlas: &str| ["", "#none", "#none/filter", "/drift", "/drift/fit"].map(|row| format!("{atlas}#goals{row}"));
    let deep = "projects:t/atlas/beacon/atlas";
    let mut all = open(&["projects:t/atlas", "projects:t/atlas#subprojects", "projects:t/atlas/beacon", "projects:t/atlas/beacon#subprojects", deep]);
    all.extend([goals("projects:t/atlas"), goals(deep)].concat());
    let rows = view.rows(&Hub::Up, &all, Vec::new());
    for id in [goals("projects:t/atlas"), goals(deep)].concat() {
        let at = rows.iter().position(|r| r.node.id == id).unwrap_or_else(|| panic!("no row {id}: {:?}", ids(&rows)));
        assert_eq!(project_node(&rows, at).as_deref(), Some("atlas"), "{id}");
        assert_eq!(project_row(&rows, at).map(|r| r.node.id.as_str()), Some(id.as_str()));
    }
}

/// Shift+ArrowLeft and Shift+ArrowRight on each kind of row of the opened tree: they move over one sequence in the tree's
/// order, the top level's rows and then, while `Others` is open, its rows, of whatever type; a row inside a node counts as the
/// node; at either end the cursor stays; on the root, `Others`, the Sandbox and a session they are not taken.
#[test]
fn shift_arrows_move_over_the_top_level_then_others_and_decline_on_the_rest() {
    // Two others, the second a paper: the type filters nothing.
    let mut two = answer();
    two.others = vec!["flint".to_string(), "gamma".to_string()];
    two.nodes.insert("gamma".to_string(), project("Gamma", "paper", &[]));
    // Atlas has a place, opened, holding one file.
    let run3 = crate::net::transport::ProjectPlace { pointer: "run3".to_string(), group: "data".to_string(), kind: "folder".to_string(), address: "/srv/data/run3".to_string(), path: None, opens: true };
    two.nodes.get_mut("atlas").unwrap().places.push(run3);
    let two = with_goals(two);
    let mut view = held(two);
    view.places().see(HubFacts { connected: true, ..HubFacts::default() });
    view.places().ask("run3", At { address: "/srv/data/run3".to_string(), path: None }, "");
    let opened = crate::net::transport::OpenPlaceReply::Opened { workspace_id: "id-chat".to_string(), node_id: "files:data/run3".to_string(), folder: "/srv/data/run3".to_string() };
    view.places().told("run3", opened);
    view.places().list("id-chat", "files:data/run3");
    view.places().listed("id-chat".to_string(), "files:data/run3".to_string(), Ok(vec![plain("files:data/run3/a.txt", "file", "a.txt".to_string(), false)]));
    let all = open(&[
        "projects:t/delta",
        "projects:t/delta#subprojects",
        "projects:t/atlas",
        "projects:t/atlas#subprojects",
        "projects:t/atlas#data",
        "projects:t/atlas#data/run3",
        "projects:t/atlas#goals",
        "projects:t/atlas#goals#none",
        "projects:t/atlas#goals/drift",
        "projects:t/atlas/beacon",
        "projects:t/atlas/beacon#subprojects",
        "projects:others",
        "projects:o/flint",
        "projects:o/flint#subprojects",
        "projects:t/atlas#chats",
        "projects:sandbox",
    ]);
    view.told_ended(&"host-a".to_string(), vec![ended("atlas-1", "atlas", "claude", "2026-12-21T12:00:00Z")]);
    let sessions = holding("host-a", vec![listed("host-a", "alpha", None, false), listed("host-a", "bravo", Some("atlas"), false)]);
    let rows = view.rows(&Hub::Up, &all, vec![with_ended(&view, sessions)]);
    let at = |id: &str| rows.iter().position(|r| r.node.id == id).unwrap_or_else(|| panic!("no row {id}: {:?}", ids(&rows)));
    let (delta, atlas, ember, flint, gamma) =
        (at("projects:t/delta"), at("projects:t/atlas"), at("projects:t/ember"), at("projects:o/flint"), at("projects:o/gamma"));
    let step = |from: &str, forward: bool| project_step(&rows, at(from), forward);
    for (from, previous, next) in [
        ("projects:t/delta", Some(None), Some(Some(atlas))),
        ("projects:t/delta#subprojects", Some(None), Some(Some(atlas))),
        ("projects:t/delta/cinder", Some(None), Some(Some(atlas))),
        ("projects:t/atlas", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas/beacon", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas/beacon/atlas", Some(Some(delta)), Some(Some(ember))),
        // A group of places, a place and a file of it are inside their node.
        ("projects:t/atlas#code", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#data", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#results", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#references", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#data/run3", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#data/run3/files:data%2Frun3%2Fa.txt", Some(Some(delta)), Some(Some(ember))),
        // So are its goals and tasks.
        ("projects:t/atlas#goals", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#goals#none", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#goals#none/filter", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#goals/drift", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/atlas#goals/drift/fit", Some(Some(delta)), Some(Some(ember))),
        // The last top-level row goes on to the first row under Others, and back.
        ("projects:t/ember", Some(Some(atlas)), Some(Some(flint))),
        ("projects:o/flint", Some(Some(ember)), Some(Some(gamma))),
        ("projects:o/flint#subprojects", Some(Some(ember)), Some(Some(gamma))),
        ("projects:o/flint/beacon", Some(Some(ember)), Some(Some(gamma))),
        // The last row stays, and a row of another type than project is a row of the sequence.
        ("projects:o/gamma", Some(Some(flint)), Some(None)),
        ("projects:", None, None),
        ("projects:others", None, None),
        ("projects:sandbox", None, None),
        ("sessions:host-a:alpha-session", None, None),
        // A `Chats` row is a row inside its node, open or empty; a session beneath it is the session cycle's.
        ("projects:t/atlas#chats", Some(Some(delta)), Some(Some(ember))),
        ("projects:t/delta#chats", Some(None), Some(Some(atlas))),
        ("projects:t/atlas#chats/host-a/ws-bravo-0000", None, None),
        // An ended chat is inside its node.
        ("projects:t/atlas#chats/host-a/%2Fhome%2Fu%2Fsot-projects%2Fatlas-1", Some(Some(delta)), Some(Some(ember))),
    ] {
        assert_eq!((step(from, false), step(from, true)), (previous, next), "{from}");
    }
    // While Others is closed it has no rows, so the sequence ends at the top level's last.
    let closed = held(answer()).rows(&Hub::Up, &open(&[]), Vec::new());
    let ember = closed.iter().position(|r| r.node.id == "projects:t/ember").expect("Ember's row");
    assert_eq!(project_step(&closed, ember, true), Some(None));
}

/// The Sandbox with the sessions of one computer lists them as they are; with those of more than one it lists each computer,
/// and a session's row is beneath its computer's when that is open, so two sessions of the same label are told apart.
#[test]
fn the_sandbox_groups_sessions_by_computer_when_more_than_one_lists_them() {
    let view = held(answer());
    let two = || vec![computer("host-a", &["alpha"]), computer("host-b", &["alpha", "cobalt"])];
    let tail = |open_ids: &[&str], sandbox| {
        let rows = view.rows(&Hub::Up, &open(open_ids), sandbox);
        labels(&rows)[5..].to_vec()
    };
    assert_eq!(tail(&["projects:sandbox"], two()), ["  Sandbox", "    host-a", "    host-b"]);
    assert_eq!(
        tail(&["projects:sandbox", "projects:sandbox/host-b"], two()),
        ["  Sandbox", "    host-a", "    host-b", "      alpha", "      cobalt"]
    );
    let both = ["projects:sandbox", "projects:sandbox/host-a", "projects:sandbox/host-b"];
    assert_eq!(tail(&both, two()), ["  Sandbox", "    host-a", "      alpha", "    host-b", "      alpha", "      cobalt"]);
    // One computer lists none of its own groups; a second that lists none does not make the first one.
    assert_eq!(tail(&both, vec![computer("host-a", &["alpha"])]), ["  Sandbox", "    alpha"]);
    assert_eq!(tail(&both, Vec::new()), ["  Sandbox"]);
}

/// A node's row opens whether or not it has parts: an open node with no parts and no sessions has its two groups beneath it,
/// each at 0, and the fragment for its row says open.
#[test]
fn a_node_with_no_parts_opens_onto_two_empty_groups_and_its_fragment_says_open() {
    let view = held(answer());
    let shut = view.rows(&Hub::Up, &open(&[]), Vec::new());
    let ember = shut.iter().find(|r| r.node.id == "projects:t/ember").expect("Ember's row");
    assert!(ember.node.has_children && !ember.expanded);
    assert_eq!(crate::ui::overview::fragment(Some(ember), false), "project=ember");
    let rows = view.rows(&Hub::Up, &open(&["projects:t/ember"]), Vec::new());
    let at = rows.iter().position(|r| r.node.id == "projects:t/ember").expect("Ember's row");
    assert!(rows[at].expanded, "its mark says open");
    assert_eq!(labels(&rows)[at + 1..at + 4], ["    Subprojects (0)", "    Chats (0) · only you", "  Others"], "{:?}", ids(&rows));
    assert_eq!(crate::ui::overview::fragment(Some(&rows[at]), false), "project=ember&open");
}

/// A page's select: the first path to the node in the tree's order (`top` in order with each node's parts depth first, then
/// `others`, each node once) opens the root, `Others` when the path starts there, and each node above the target and its
/// `Subprojects` row; the target's own row is set open or closed as asked; a node the answer does not list is no selection.
#[test]
fn a_select_opens_the_first_path_in_the_trees_order_and_sets_the_row_open_or_closed() {
    let view = held(answer());
    let select = |node: &str, open: bool| view.select(node, open);
    let sel = |open: &[&str], closed: Option<&str>, row: &str| Some(Selection { open: open.iter().map(|s| s.to_string()).collect(), closed: closed.map(String::from), row: row.to_string() });
    // a node that is a part of two: Cinder is under Delta, first in the order
    assert_eq!(
        select("cinder", true),
        sel(&["projects:", "projects:t/delta#subprojects", "projects:t/delta", "projects:t/delta/cinder"], None, "projects:t/delta/cinder")
    );
    // a node only under `Others`
    assert_eq!(select("flint", false), sel(&["projects:", "projects:others"], Some("projects:o/flint"), "projects:o/flint"));
    // the path of a part of a node that is only under `Others`: Flint's part Beacon, which is at no one's top level
    assert_eq!(
        select("beacon", true).map(|s| s.row),
        Some("projects:t/atlas/beacon".to_string()),
        "Beacon is first reached from Atlas, which is at the top level"
    );
    // a cycle ends: Atlas is part of Beacon, which is part of Atlas, and Atlas's own row is the top level's
    assert_eq!(select("atlas", true).map(|s| s.row), Some("projects:t/atlas".to_string()));
    // a node with no parts, open and closed
    assert_eq!(select("ember", true), sel(&["projects:", "projects:t/ember"], None, "projects:t/ember"));
    assert_eq!(select("ember", false), sel(&["projects:"], Some("projects:t/ember"), "projects:t/ember"));
    // an unknown id moves nothing, and a held answer that is no tree selects nothing
    assert_eq!(select("nowhere", true), None);
    assert_eq!(ProjectsView::default().select("atlas", true), None);
}

/// A session is listed under the node its project names, when the project is of the held answer's workspace and a node it
/// lists; every other session is in the Sandbox, marked as not seen only when it has a project and a tree is held. A node
/// listed in two places has the session under both.
#[test]
fn a_session_is_listed_under_its_project_and_one_whose_project_is_not_seen_is_in_the_sandbox() {
    let tree = answer();
    let seen = |not_seen: bool| Place::Sandbox { not_seen };
    for (what, project, want) in [
        ("a top-level node", Some(project_ref(WORKSPACE, "ember")), Place::Project("ember")),
        ("a part", Some(project_ref(WORKSPACE, "beacon")), Place::Project("beacon")),
        ("a node listed in two places", Some(project_ref(WORKSPACE, "cinder")), Place::Project("cinder")),
        ("a node under Others", Some(project_ref(WORKSPACE, "flint")), Place::Project("flint")),
        ("another workspace's id", Some(project_ref("another-workspace", "atlas")), seen(true)),
        ("an id the answer lacks", Some(project_ref(WORKSPACE, "gone")), seen(true)),
        ("not placed", None, seen(false)),
    ] {
        assert_eq!(place_of(project.as_ref(), Some(&tree)), want, "{what}");
        assert_eq!(place_of(project.as_ref(), None), seen(false), "{what}, with no tree held");
    }
    // In the rows: Cinder's session at both rows of Cinder and not in the Sandbox; the unseen one marked there, and no mark
    // while the hub's answer is no tree or the hub is not dialed.
    let sessions = || {
        let mut unseen = listed("host-a", "delta", None, false);
        unseen.project = Some(project_ref("another-workspace", "atlas"));
        vec![holding("host-a", vec![listed("host-a", "alpha", None, false), listed("host-a", "bravo", Some("cinder"), false), unseen])]
    };
    let all = open(&[
        "projects:t/delta", "projects:t/delta#subprojects", "projects:t/delta/cinder", "projects:t/delta/cinder#chats",
        "projects:t/atlas", "projects:t/atlas#subprojects", "projects:t/atlas/cinder", "projects:t/atlas/cinder#chats", "projects:sandbox",
    ]);
    let at = |rows: &[TreeRow], name: &str| -> Vec<String> {
        rows.iter().filter(|r| r.node.kind == "session" && r.node.label.starts_with(name)).map(|r| r.node.id.clone()).collect()
    };
    let rows = held(answer()).rows(&Hub::Up, &all, sessions());
    assert_eq!(at(&rows, "bravo"), ["projects:t/delta/cinder#chats/host-a/ws-bravo-0000", "projects:t/atlas/cinder#chats/host-a/ws-bravo-0000"]);
    assert_eq!((at(&rows, "alpha").len(), at(&rows, "delta").len()), (1, 1));
    let marked = |rows: &[TreeRow]| rows.iter().filter(|r| r.node.label.contains("project not seen")).map(|r| r.node.label.clone()).collect::<Vec<_>>();
    assert_eq!(marked(&rows).len(), 1, "{:?}", labels(&rows));
    assert!(marked(&rows)[0].starts_with("delta · project not seen"), "{:?}", marked(&rows));
    for (what, view, hub) in [
        ("no answer yet", ProjectsView::default(), Hub::Up),
        ("a hub not dialed", held(answer()), Hub::Undialed("the hub hub-z is not connected from this window".into())),
    ] {
        let rows = view.rows(&hub, &all, sessions());
        assert_eq!((at(&rows, "alpha").len(), at(&rows, "bravo").len(), at(&rows, "delta").len()), (1, 1, 1), "{what}: {:?}", labels(&rows));
        assert!(marked(&rows).is_empty(), "{what}: {:?}", marked(&rows));
    }
}

/// An open node has two group rows beneath it, `Subprojects` and then `Chats`, each with the number of rows it holds; one with
/// nothing in it says 0 and does not open.
#[test]
fn an_open_node_shows_subprojects_then_chats_each_with_its_count_and_an_empty_one_does_not_open() {
    let view = held(answer());
    let sessions = || vec![holding("host-a", vec![listed("host-a", "alpha", Some("ember"), false), listed("host-a", "bravo", Some("ember"), false)])];
    let rows = view.rows(&Hub::Up, &open(&["projects:t/ember", "projects:t/ember#subprojects", "projects:t/delta", "projects:t/delta#chats"]), sessions());
    let group = |id: &str| rows.iter().find(|r| r.node.id == id).map(|r| (r.node.label.clone(), r.node.has_children, r.expanded));
    assert_eq!(group("projects:t/delta#subprojects"), Some(("Subprojects (1)".into(), true, false)));
    assert_eq!(group("projects:t/delta#chats"), Some(("Chats (0) · only you".into(), false, false)), "an empty group does not open");
    assert_eq!(group("projects:t/ember#subprojects"), Some(("Subprojects (0)".into(), false, false)), "an empty group does not open");
    assert_eq!(group("projects:t/ember#chats"), Some(("Chats (2) · only you".into(), true, false)));
    let at = |id: &str| rows.iter().position(|r| r.node.id == id);
    assert_eq!(at("projects:t/ember#chats"), at("projects:t/ember#subprojects").map(|i| i + 1), "Subprojects, then Chats");
    let rows = view.rows(&Hub::Up, &open(&["projects:t/ember", "projects:t/ember#chats"]), sessions());
    let at = rows.iter().position(|r| r.node.id == "projects:t/ember#chats").expect("the group");
    assert_eq!(rows[at + 1..at + 3].iter().map(|r| (r.depth, r.node.kind.as_str())).collect::<Vec<_>>(), [(3, "session"), (3, "session")]);
}

/// A project's Chats lists the sessions marked as its chat first, the hub's before another computer's, then the others by
/// computer in the order given and by each computer's own order; each row's id is the group's with the computer and the
/// workspace id after it, or a chat's folder, so a node in two places keeps two rows apart, and its payload is the builder's.
#[test]
fn a_projects_chats_lists_its_chat_first_then_its_placed_sessions_each_row_with_its_own_id() {
    let view = held(answer());
    let computers = || {
        vec![
            holding("host-b", vec![listed("host-b", "echo", Some("cinder"), false), listed("host-b", "foxtrot", Some("cinder"), true)]),
            holding("host-a", vec![
                listed("host-a", "alpha", Some("cinder"), false),
                listed("host-a", "golf", Some("atlas"), true),
                listed("host-a", "bravo", Some("cinder"), true),
                listed("host-a", "hotel", Some("cinder"), false),
            ]),
        ]
    };
    let all = open(&[
        "projects:t/delta", "projects:t/delta#subprojects", "projects:t/delta/cinder", "projects:t/delta/cinder#chats",
        "projects:t/atlas", "projects:t/atlas#subprojects", "projects:t/atlas/cinder", "projects:t/atlas/cinder#chats",
    ]);
    let rows = view.rows(&Hub::Up, &all, computers());
    let sessions: Vec<&str> = rows.iter().filter(|r| r.node.kind == "session").map(|r| r.node.id.as_str()).collect();
    let under = |group: &str| {
        ["host-a/%2Fprojects%2Fbravo", "host-b/%2Fprojects%2Ffoxtrot", "host-b/ws-echo-0000", "host-a/ws-alpha-0000", "host-a/ws-hotel-0000"].map(|s| format!("{group}/{s}")).to_vec()
    };
    let want = [under("projects:t/delta/cinder#chats"), under("projects:t/atlas/cinder#chats")].concat();
    assert_eq!(sessions, want);
    let built = listed("host-a", "bravo", None, false).node;
    let row = rows.iter().find(|r| r.node.id == want[0]).expect("bravo's row");
    assert_eq!((&row.node.payload, row.node.kind.as_str()), (&built.payload, "session"), "the payload is the builder's");
    // The ids' separators are escaped, as a node's are.
    let odd = vec![holding("a/b", vec![Listed { chat: false, ..listed("a/b", "alpha", Some("ember"), false) }])];
    let rows = view.rows(&Hub::Up, &open(&["projects:t/ember", "projects:t/ember#chats"]), odd);
    assert!(ids(&rows).contains(&"projects:t/ember#chats/a%2Fb/ws-alpha-0000"), "{:?}", ids(&rows));
}

/// A project's Chats lists its ended chats after its sessions, those of every computer together, the last used first, each by
/// its folder's name, the day it was last used where the person is, `Codex` for one of Codex's and its computer's name where the
/// group's rows are of more than one. A chat's row keeps its id when the chat ends and when it runs again, whatever its session's
/// workspace id is then; a placed session's is made of its workspace id. The count holds them all, and a node with ended chats alone
/// opens.
#[test]
fn a_projects_chats_lists_its_ended_chats_last_and_a_chat_keeps_its_row_when_it_ends() {
    let mut view = held(answer());
    let (a, b) = ("host-a".to_string(), "host-b".to_string());
    let open_ember = open(&["projects:t/ember", "projects:t/ember#chats"]);
    let chats = |view: &ProjectsView, computers: Vec<Computer>| -> Vec<(String, String, String)> {
        let rows = view.rows(&Hub::Up, &open_ember, computers);
        let group = rows.iter().find(|r| r.node.id == "projects:t/ember#chats").map(|r| r.node.label.clone()).expect("the group");
        let beneath: Vec<_> = rows.iter().filter(|r| r.node.id.starts_with("projects:t/ember#chats/")).map(|r| (r.node.kind.clone(), r.node.id.clone(), r.node.label.clone())).collect();
        assert_eq!(group, format!("Chats ({}) · only you", beneath.len()));
        beneath
    };
    let chat_row = |host: &str, chat: &str| format!("projects:t/ember#chats/{host}/%2Fhome%2Fu%2Fsot-projects%2F{chat}");
    let running = |workspace_id: &str| {
        let mut running = listed("host-a", "ember-1", Some("ember"), true);
        running.node.payload.insert("project_root".into(), "/home/u/sot-projects/ember-1".into());
        running.node.payload.insert("workspace_id".into(), workspace_id.into());
        running
    };
    let placed = || listed("host-a", "alpha", Some("ember"), false);

    // one computer: no computer is named; the day is the person's, five in the morning UTC being the evening before
    view.told_ended(&a, vec![
        ended("ember-3", "ember", "codex", "2026-12-22T05:00:00Z"), ended("ember-2", "ember", "claude", "2025-12-30T12:00:00Z"),
        ended("ember-9", "ember", "claude", ""), ended("atlas-1", "atlas", "claude", "2026-12-24T12:00:00Z"), ended("gone-1", "gone", "claude", "2026-12-24T12:00:00Z"),
    ]);
    let rows = chats(&view, vec![with_ended(&view, holding("host-a", vec![placed(), running("ws-1")]))]);
    let row = |kind: &str, id: String, label: &str| (kind.to_string(), id, label.to_string());
    assert_eq!(rows, [
        row("session", chat_row("host-a", "ember-1"), "ember-1 · chat · /projects/ember-1"),
        row("session", "projects:t/ember#chats/host-a/ws-alpha-0000".to_string(), "alpha · /projects/alpha"),
        row("chat_ended", chat_row("host-a", "ember-3"), "ember-3 · ended Dec 21 · Codex"),
        row("chat_ended", chat_row("host-a", "ember-2"), "ember-2 · ended Dec 30, 2025"),
        row("chat_ended", chat_row("host-a", "ember-9"), "ember-9 · ended"),
    ]);

    // the running one ends, and a second computer lists one that was used between the two; then it runs again as another session
    let ends = [ended("ember-1", "ember", "claude", "2026-12-23T12:00:00Z"), ended("ember-3", "ember", "codex", "2026-12-22T05:00:00Z")];
    view.told_ended(&a, ends.to_vec());
    view.told_ended(&b, vec![ended("ember-1", "ember", "claude", "2026-12-23T06:00:00Z")]);
    let rows = chats(&view, vec![with_ended(&view, holding("host-a", Vec::new())), with_ended(&view, holding("host-b", Vec::new()))]);
    assert_eq!(rows, [
        row("chat_ended", chat_row("host-a", "ember-1"), "ember-1 · ended Dec 23 · host-a"),
        row("chat_ended", chat_row("host-b", "ember-1"), "ember-1 · ended Dec 22 · host-b"),
        row("chat_ended", chat_row("host-a", "ember-3"), "ember-3 · ended Dec 21 · Codex · host-a"),
    ]);
    view.told_ended(&a, ends[1..].to_vec());
    view.told_ended(&b, Vec::new());
    let rows = chats(&view, vec![with_ended(&view, holding("host-a", vec![running("ws-2")])), with_ended(&view, holding("host-b", Vec::new()))]);
    assert_eq!(rows.iter().map(|r| (r.0.as_str(), r.1.clone())).collect::<Vec<_>>(), [("session", chat_row("host-a", "ember-1")), ("chat_ended", chat_row("host-a", "ember-3"))]);
}

/// Each word the mode adds follows the session's name and comes before the builder's glance: `chat` on a project's chat, the
/// computer's name where a group holds sessions of more than one, the suggestion and the unseen project in the Sandbox; and
/// the count of new posts still finds the end of the name.
#[test]
fn the_modes_words_follow_a_sessions_name_and_the_post_count_still_finds_it() {
    let view = held(ProjectsRead { suggested: vec![suggestion("alpha", "cinder")], ..answer() });
    let mut unseen = listed("host-a", "delta", None, true);
    unseen.project = Some(project_ref(WORKSPACE, "gone"));
    let computers = vec![
        holding("host-a", vec![
            listed("host-a", "alpha", None, false), unseen, listed("host-a", "bravo", Some("ember"), true), listed("host-a", "golf", Some("atlas"), true),
            listed("host-a", "hotel", None, false),
        ]),
        holding("host-b", vec![listed("host-b", "echo", Some("ember"), false)]),
    ];
    let all = open(&["projects:t/ember", "projects:t/ember#chats", "projects:t/atlas", "projects:t/atlas#chats", "projects:sandbox", "projects:sandbox/host-a"]);
    let rows = view.rows(&Hub::Up, &all, computers);
    let text = |name: &str| {
        let row = rows.iter().find(|r| r.node.kind == "session" && r.node.label.starts_with(name)).unwrap_or_else(|| panic!("no {name}: {:?}", labels(&rows)));
        for pinned in [false, true] {
            let drawn = format_tree_row(row, false, pinned);
            let end = session_name_end(&row.node, &drawn, pinned).unwrap_or_else(|| panic!("{name}: no name in {drawn:?}"));
            assert!(drawn[..end].ends_with(name), "{name}: the count would go after {:?}", &drawn[..end]);
        }
        row.node.label.clone()
    };
    for (name, want) in [
        ("bravo", "bravo · chat · host-a · /projects/bravo"),
        ("echo", "echo · host-b · /projects/echo"),
        // One computer's sessions in the group: no computer is named.
        ("golf", "golf · chat · /projects/golf"),
        ("alpha", "alpha · suggested Cinder · /projects/alpha"),
        ("delta", "delta · chat · project not seen · /projects/delta"),
        ("hotel", "hotel · /projects/hotel"),
    ] {
        assert_eq!(text(name), want);
    }
}

fn suggestion(session: &str, node: &str) -> crate::net::transport::Suggestion {
    crate::net::transport::Suggestion { workspace_id: format!("ws-{session}-0000"), node: node.to_string() }
}

/// The labels of the sessions in the Sandbox with these suggestions held.
fn sandboxed(view: &ProjectsView, computers: Vec<Computer>) -> Vec<String> {
    let all = open(&["projects:sandbox", "projects:sandbox/host-a", "projects:sandbox/host-b"]);
    view.rows(&Hub::Up, &all, computers).into_iter().filter(|r| r.node.kind == "session").map(|r| r.node.label).collect()
}

/// The hub's suggestion is on its session's row in the Sandbox, by the node's name (its id when it has none); an `unchanged`
/// answer keeps the tree and brings its own suggestions, and says whether they changed the rows.
#[test]
fn a_suggestion_shows_on_its_sandbox_session_and_an_unchanged_answer_brings_new_ones() {
    let mut a = ProjectsRead { suggested: vec![suggestion("alpha", "cinder")], ..answer() };
    a.nodes.get_mut("ember").unwrap().name = String::new();
    let mut view = held(a);
    let computers = || vec![holding("host-a", vec![listed("host-a", "alpha", None, false), listed("host-a", "bravo", None, false)])];
    assert_eq!(sandboxed(&view, computers()), ["alpha · suggested Cinder · /projects/alpha", "bravo · /projects/bravo"]);
    let unchanged = |suggested| SharedProjectsReply::Unchanged { revision: 7, suggested };
    assert!(!view.told(unchanged(vec![suggestion("alpha", "cinder")])), "the same suggestions change no row");
    assert!(view.told(unchanged(vec![suggestion("bravo", "ember")])), "new suggestions change the rows");
    assert_eq!(view.revision(), Some(7), "the tree is kept");
    assert_eq!(sandboxed(&view, computers()), ["alpha · /projects/alpha", "bravo · suggested ember · /projects/bravo"]);
    assert!(view.told(unchanged(vec![])));
    assert_eq!(sandboxed(&view, computers()), ["alpha · /projects/alpha", "bravo · /projects/bravo"]);
}

/// A suggestion is shown only for the hub's own session with no project and a node the tree lists.
#[test]
fn a_suggestion_for_a_placed_session_another_computers_session_or_an_unlisted_node_is_not_shown() {
    let view = held(ProjectsRead { suggested: vec![suggestion("alpha", "cinder"), suggestion("bravo", "gone")], ..answer() });
    let mut placed = listed("host-a", "alpha", None, false);
    placed.project = Some(project_ref("another-workspace", "atlas"));
    for (what, computers, want) in [
        ("placed", vec![holding("host-a", vec![placed])], "alpha · project not seen · /projects/alpha"),
        ("another computer's", vec![holding("host-b", vec![listed("host-b", "alpha", None, false)])], "alpha · /projects/alpha"),
        ("an unlisted node", vec![holding("host-a", vec![listed("host-a", "bravo", None, false)])], "bravo · /projects/bravo"),
    ] {
        assert_eq!(sandboxed(&view, computers), [want], "{what}");
    }
}
