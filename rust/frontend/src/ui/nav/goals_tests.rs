use super::*;
use crate::net::transport::{ProjectGoal, ProjectTask, ProjectsRead, SharedProjectsReply};

const ATLAS: &str = "projects:t/atlas";

fn task(id: &str, title: &str, state: &str) -> ProjectTask {
    ProjectTask { id: id.into(), title: title.into(), state: state.into() }
}

fn goal(id: &str, title: &str, state: &str, tasks: Vec<ProjectTask>) -> ProjectGoal {
    ProjectGoal { id: id.into(), title: title.into(), state: state.into(), tasks }
}

/// A made-up answer: Atlas, at the top level and a part of Beacon, with a goal of two tasks, one met with none and one task of
/// no goal; Beacon with one task of no goal alone; Cinder with neither.
fn answer(listed: &str) -> ProjectsRead {
    let node = |name: &str, parts: &[&str], goals, tasks| ProjectNode {
        name: name.into(),
        kind: "project".into(),
        parts: parts.iter().map(|p| p.to_string()).collect(),
        goals,
        tasks,
        ..ProjectNode::default()
    };
    let goals = vec![
        goal("g/1", "Resolve the drift", "open", vec![task("t1", "Check the fit", "ready"), task("t#2", "Fit the drift data", "done")]),
        goal("g2", "Write it up", "met", vec![]),
    ];
    ProjectsRead {
        revision: 1,
        connected: true,
        workspace: "ws".into(),
        top: ["atlas", "beacon", "cinder"].map(String::from).to_vec(),
        goals_listed: listed.into(),
        nodes: [
            ("atlas", node("Atlas", &[], goals, vec![task("t3", "Order a filter", "open")])),
            ("beacon", node("Beacon", &["atlas"], vec![], vec![task("t4", "Book the room", "")])),
            ("cinder", node("Cinder", &[], vec![], vec![])),
        ]
        .map(|(id, node)| (id.to_string(), node))
        .into(),
        ..ProjectsRead::default()
    }
}

/// The rows of this answer with these rows open, the root among them.
fn rows_of(answer: ProjectsRead, open: &[&str]) -> Vec<TreeRow> {
    let mut view = ProjectsView::default();
    view.told(SharedProjectsReply::Tree(answer));
    let open = open.iter().chain([&"projects:"]).map(|id| id.to_string()).collect();
    view.rows(&Hub::Up, &open, Vec::new())
}

/// The rows inside `id`, each two spaces for each level beneath it, the sign it opens by and its label.
fn inside(rows: &[TreeRow], id: &str) -> Vec<String> {
    let at = rows.iter().position(|r| r.node.id == id).unwrap_or_else(|| panic!("no row {id}: {:?}", rows.iter().map(|r| &r.node.id).collect::<Vec<_>>()));
    let sign = |r: &TreeRow| if !r.node.has_children { '.' } else if r.expanded { 'v' } else { '>' };
    rows[at + 1..].iter().take_while(|r| r.depth > rows[at].depth).map(|r| format!("{}{} {}", "  ".repeat(r.depth - rows[at].depth - 1), sign(r), r.node.label)).collect()
}

/// An open project has first a group of its goals and tasks with the number of its goals and of its tasks of no goal; the group
/// opens onto `No goal`, where there are such tasks, and then its goals in the answer's order, each onto its tasks in theirs. A
/// group with neither says 0 and does not open, nor does a goal with no tasks, and a task never does. Each row's identity is its
/// parent's and the record's id escaped, so a project listed in two places has them at both; its payload is that of every row
/// inside the project, with the goal's or the task's id on its own, and no field that another kind of row is found by.
#[test]
fn an_open_project_lists_its_own_tasks_then_its_goals_in_order_with_theirs() {
    let goals = format!("{ATLAS}#goals");
    let (none, drift) = (format!("{goals}#none"), format!("{goals}/g%2F1"));
    let rest = [". Subprojects (0)", ". Chats (0) · only you", ". Code (0)", ". Data (0)", ". Results (0)", ". References (0)"];
    let shut = rows_of(answer("all"), &[ATLAS, "projects:t/beacon", "projects:t/cinder"]);
    assert_eq!(inside(&shut, ATLAS), [["> Goals and tasks (3)"].as_slice(), &rest].concat());
    assert_eq!(inside(&shut, "projects:t/beacon")[0], "> Goals and tasks (1)");
    assert_eq!(inside(&shut, "projects:t/cinder"), [[". Goals and tasks (0)"].as_slice(), &rest].concat(), "a group with nothing in it does not open");

    let rows = rows_of(answer("all"), &[ATLAS, &goals, &none, &drift, "projects:t/beacon", "projects:t/beacon#goals", "projects:t/beacon#subprojects", "projects:t/beacon/atlas", "projects:t/beacon/atlas#goals"]);
    let open = [
        "v Goals and tasks (3)",
        "  v No goal (1)",
        "    . Order a filter",
        "  v Resolve the drift",
        "    . ready · Check the fit",
        "    . Fit the drift data",
        "  . Write it up",
    ];
    assert_eq!(inside(&rows, ATLAS), [open.as_slice(), &rest].concat());
    assert_eq!(inside(&rows, "projects:t/beacon#goals"), ["> No goal (1)"], "a project with a task and no goal");
    assert_eq!(inside(&rows, "projects:t/beacon/atlas#goals"), ["> No goal (1)", "> Resolve the drift", ". Write it up"], "Atlas again, as a part of Beacon");

    let at = rows.iter().position(|r| r.node.id == goals).expect("the group");
    let own = |extra: serde_json::Value| {
        let mut payload = serde_json::json!({ "scope": "t", "path": ["atlas"] });
        payload.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        payload
    };
    let want = [
        (goals.clone(), "project_group", own(serde_json::json!({}))),
        (none.clone(), "project_group", own(serde_json::json!({}))),
        (format!("{none}/t3"), "project_task", own(serde_json::json!({ "task": "t3" }))),
        (drift.clone(), "project_goal", own(serde_json::json!({ "goal": "g/1" }))),
        (format!("{drift}/t1"), "project_task", own(serde_json::json!({ "task": "t1" }))),
        (format!("{drift}/t%232"), "project_task", own(serde_json::json!({ "task": "t#2", "finished": true }))),
        (format!("{goals}/g2"), "project_goal", own(serde_json::json!({ "goal": "g2", "finished": true }))),
    ];
    let got: Vec<_> = rows[at..at + want.len()].iter().map(|r| (r.node.id.clone(), r.node.kind.as_str(), serde_json::Value::Object(r.node.payload.clone()))).collect();
    assert_eq!(got, want);
}

/// The group's row says what the hub left out of a long answer, and does not open where that was all of it; where the hub says
/// nothing of goals, as an older one, no project has the group; and a word this window does not know changes nothing.
#[test]
fn the_goals_row_says_what_the_hub_left_out_and_an_older_hub_has_none() {
    let bare = |listed: &str| {
        let mut answer = answer(listed);
        answer.nodes.values_mut().for_each(|node| (node.goals, node.tasks) = Default::default());
        answer
    };
    for (what, answer, atlas, cinder) in [
        ("all", answer("all"), "v Goals and tasks (3)", ". Goals and tasks (0)"),
        ("a later word", answer("later"), "v Goals and tasks (3)", ". Goals and tasks (0)"),
        ("the finished left out", answer("unfinished"), "v Goals and tasks (3) · finished ones left out", ". Goals and tasks (0) · finished ones left out"),
        ("every one left out", bare("none"), ". Goals and tasks · too many to list", ". Goals and tasks · too many to list"),
        ("an older hub", bare(""), ". Subprojects (0)", ". Subprojects (0)"),
    ] {
        let rows = rows_of(answer, &[ATLAS, &format!("{ATLAS}#goals"), "projects:t/cinder"]);
        assert_eq!((inside(&rows, ATLAS)[0].as_str(), inside(&rows, "projects:t/cinder")[0].as_str()), (atlas, cinder), "{what}");
    }
}

/// A row says its record's state before its title, but for an open one, whose title stands alone, and for a finished one, a goal
/// met or a task done, whose title has a line through it instead. Any other word is the record's own, a later one too. A record
/// with no title, or one of spaces alone, is said by its id.
#[test]
fn a_goals_and_a_tasks_state_is_said_before_its_title_and_an_open_one_says_none() {
    for (state, goals, tasks) in [
        ("open", ("Fit", false), ("Fit", false)),
        ("", ("Fit", false), ("Fit", false)),
        ("ready", ("ready · Fit", false), ("ready · Fit", false)),
        ("done", ("done · Fit", false), ("Fit", true)),
        ("met", ("Fit", true), ("met · Fit", false)),
        ("waiting on parts", ("waiting on parts · Fit", false), ("waiting on parts · Fit", false)),
    ] {
        for (title, id) in [("Fit", "x1"), ("", "Fit"), ("  ", "Fit")] {
            let mut answer = answer("all");
            let node = answer.nodes.get_mut("atlas").expect("Atlas");
            (node.goals, node.tasks) = (vec![goal(id, title, state, vec![])], vec![task(id, title, state)]);
            let group = format!("{ATLAS}#goals");
            let rows = rows_of(answer, &[ATLAS, &group, &format!("{group}#none")]);
            let said = |kind: &str| rows.iter().find(|r| r.node.kind == kind).map(|r| (r.node.label.as_str(), is_finished(&r.node)));
            assert_eq!((said("project_goal"), said("project_task")), (Some(goals), Some(tasks)), "{state:?}, the title {title:?}");
        }
    }
}
