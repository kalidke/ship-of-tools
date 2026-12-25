//! A project's goals and tasks in the Projects mode: the rows of what the hub's tree says of them. It holds nothing, and its
//! rows only show: no key on them changes the record.

use super::*;
use crate::net::transport::ProjectNode;
use std::collections::HashSet;

/// The group's row of the node whose row is `row_id`, `depth` deep, and, while it is open, first the node's own tasks under a
/// row of their own, `No goal`, then each goal, its tasks beneath it while it is open; each in the answer's order. `listed` is
/// the answer's word for which of them it holds: an answer without one is of a daemon that says nothing of goals, so there is no
/// group, since a 0 would be false. `inside` is the payload every row inside the node carries.
pub(super) fn rows(row_id: &str, node: &ProjectNode, listed: &str, inside: &Payload, depth: usize, open: &HashSet<String>, rows: &mut Vec<TreeRow>) {
    let count = node.goals.len() + node.tasks.len();
    let label = match listed {
        "" => return,
        "none" => "Goals and tasks · too many to list".to_string(),
        "unfinished" => format!("Goals and tasks ({count}) · finished ones left out"),
        _ => format!("Goals and tasks ({count})"),
    };
    let mut push = |node: TreeNode, depth: usize| {
        let row = row(node, depth, open);
        let expanded = row.expanded;
        rows.push(row);
        expanded
    };
    let group = |id: &str, label: String, opens: bool| TreeNode { payload: inside.clone(), ..plain(id, "project_group", label, opens) };
    let group_id = format!("{row_id}#goals");
    if !push(group(&group_id, label, listed != "none" && count > 0), depth) {
        return;
    }
    let no_goal = format!("{group_id}#none");
    if !node.tasks.is_empty() && push(group(&no_goal, format!("No goal ({})", node.tasks.len()), true), depth + 1) {
        for task in &node.tasks {
            push(record("task", &no_goal, [&task.id, &task.title, &task.state], false, inside), depth + 2);
        }
    }
    for goal in &node.goals {
        let row = record("goal", &group_id, [&goal.id, &goal.title, &goal.state], !goal.tasks.is_empty(), inside);
        let goal_id = row.id.clone();
        if push(row, depth + 1) {
            for task in &goal.tasks {
                push(record("task", &goal_id, [&task.id, &task.title, &task.state], false, inside), depth + 2);
            }
        }
    }
}

/// The row of one goal or task (`what`) beneath the row `beneath`: its title, its id where it has no word, after its state's own
/// word. An open one says no word, and a finished one, a goal met or a task done, has a line through its title instead
/// (`is_finished`); any other word is the record's, so a later one reads as itself.
fn record(what: &str, beneath: &str, [id, title, state]: [&str; 3], opens: bool, inside: &Payload) -> TreeNode {
    let title = if title.trim().is_empty() { id } else { title };
    let finished = matches!((what, state), ("goal", "met") | ("task", "done"));
    let label = if finished || matches!(state, "" | "open") { title.to_string() } else { format!("{state} · {title}") };
    let mut node = TreeNode { payload: inside.clone(), ..plain(&format!("{beneath}/{}", segment(id)), &format!("project_{what}"), label, opens) };
    node.payload.insert(what.to_string(), id.into());
    if finished {
        node.payload.insert("finished".to_string(), true.into());
    }
    node
}

/// The row is of a finished goal or task: its title is drawn with a line through it.
pub(in crate::ui) fn is_finished(node: &TreeNode) -> bool {
    node.payload.get("finished").is_some_and(|finished| finished == true)
}

#[cfg(test)]
#[path = "goals_tests.rs"]
mod tests;
