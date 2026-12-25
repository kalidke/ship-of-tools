//! A project's goals and tasks on the window's real `State`, on the overview's wiring (`overview_wired`): the keys on their rows.
//! A `State` exists only inside a native window; these run in the
//! window_minimized target's fixtures child (`ui/app/native_children.rs`).

use super::native_fixture_tests::{Wired, A};
use super::*;
use crate::net::transport::{ProjectGoal, ProjectNode, ProjectTask, ProjectsRead, SharedProjectsReply};
use anyhow::ensure;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::NamedKey;

const ATLAS: &str = "projects:t/atlas";
const GOALS: &str = "projects:t/atlas#goals";
const NO_GOAL: &str = "projects:t/atlas#goals#none";
const FILTER: &str = "projects:t/atlas#goals#none/filter";
const DRIFT: &str = "projects:t/atlas#goals/drift";
const FIT: &str = "projects:t/atlas#goals/drift/fit";
const WRITE: &str = "projects:t/atlas#goals/write";

/// A task of Atlas's open goal: its id, title and state.
type Task = (&'static str, &'static str, &'static str);
const CHECK: Task = ("fit", "Check the fit", "ready");
const DATA: Task = ("data", "Fit the drift data", "done");

/// A made-up answer: Atlas with an open goal of these tasks, a met goal with none and a task of no goal; and Beacon with nothing.
fn tree(revision: u64, tasks: &[Task]) -> ProjectsRead {
    let list = |tasks: &[Task]| tasks.iter().map(|(id, title, state)| ProjectTask { id: id.to_string(), title: title.to_string(), state: state.to_string() }).collect::<Vec<_>>();
    let goal = |id: &str, title: &str, state: &str, tasks| ProjectGoal { id: id.into(), title: title.into(), state: state.into(), tasks };
    let node = |name: &str| ProjectNode { name: name.into(), kind: "project".into(), ..ProjectNode::default() };
    let atlas = ProjectNode {
        goals: vec![goal("drift", "Resolve the drift", "open", list(tasks)), goal("write", "Write it up", "met", vec![])],
        tasks: list(&[("filter", "Order a filter", "open")]),
        ..node("Atlas")
    };
    ProjectsRead {
        revision,
        connected: true,
        workspace: "ws".into(),
        workspace_name: "Demo lab".into(),
        top: vec!["atlas".into(), "beacon".into()],
        goals_listed: "all".into(),
        nodes: [("atlas".into(), atlas), ("beacon".into(), node("Beacon"))].into(),
        ..ProjectsRead::default()
    }
}

/// The requests the two computers were sent since this was last asked.
fn asked(w: &mut Wired) -> Vec<OutgoingReq> {
    w.sent.iter_mut().flat_map(State::projects_requests).collect()
}

impl State {
    /// The overview's wiring with the hub `host-a` answering this tree, the cursor on Atlas and no request left unread.
    fn goals_wired(&mut self, body: impl FnOnce(&mut Self, &mut Wired) -> anyhow::Result<()>) -> anyhow::Result<()> {
        let scale = self.canvas.text_scale_mult();
        // The fixture's window is small: at half its size of text the navigation pane holds every row of these.
        self.apply_text_scale(0.5);
        let result = self.overview_wired(|s, w, _| {
            s.projects_told(w, A, SharedProjectsReply::Tree(tree(8, &[CHECK, DATA])))?;
            s.overview_cursor(ATLAS)?;
            let _ = asked(w);
            body(s, w)
        });
        self.apply_text_scale(scale);
        result
    }

    /// The rows beneath Atlas, each two spaces for each level beneath it, then its label.
    fn goals_rows(&self) -> Vec<String> {
        let rows = self.nav.tree().rows();
        let own = rows.iter().position(|r| r.node.id == ATLAS).map_or(rows.len(), |at| at + 1);
        rows[own..].iter().take_while(|r| r.depth > 1).map(|r| format!("{}{}", "  ".repeat(r.depth - 2), r.node.label)).collect()
    }

    /// The keys on the rows of a project's goals and tasks open, close and move, and nothing else: Right opens the group and a
    /// goal and goes in where it is open, Left closes it and else goes to the row above it in the tree, Enter is Right, and on a
    /// task and on a goal with no tasks Right and Enter leave the rows and the cursor, and the status line says so. No computer
    /// is sent a request by any of them.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_keys_open_a_goal_and_ask_no_daemon(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        use NamedKey::{ArrowDown as Down, ArrowLeft as Left, ArrowRight as Right, ArrowUp as Up, Enter};
        self.goals_wired(|s, w| {
            let shut = vec!["Goals and tasks (3)"];
            let open = vec!["Goals and tasks (3)", "  No goal (1)", "  Resolve the drift", "  Write it up"];
            let none = vec!["Goals and tasks (3)", "  No goal (1)", "    Order a filter", "  Resolve the drift", "  Write it up"];
            let drift = vec!["Goals and tasks (3)", "  No goal (1)", "  Resolve the drift", "    ready · Check the fit", "    Fit the drift data", "  Write it up"];
            let table = [
                (Right, ATLAS, &shut),
                (Right, GOALS, &shut),
                (Right, GOALS, &open),
                (Enter, NO_GOAL, &open),
                (Right, NO_GOAL, &none),
                (Enter, FILTER, &none),
                (Right, FILTER, &none),
                (Enter, FILTER, &none),
                (Left, NO_GOAL, &none),
                (Left, NO_GOAL, &open),
                (Down, DRIFT, &open),
                (Enter, DRIFT, &drift),
                (Enter, FIT, &drift),
                (Right, FIT, &drift),
                (Up, DRIFT, &drift),
                (Left, DRIFT, &open),
                (Down, WRITE, &open),
                (Right, WRITE, &open),
                (Enter, WRITE, &open),
                (Left, GOALS, &open),
                (Left, GOALS, &shut),
                (Enter, GOALS, &open),
            ];
            for (step, (key, cursor, rows)) in table.into_iter().enumerate() {
                let before = (s.projects_cursor(), s.goals_rows());
                s.status.set("before");
                s.projects_arrow(event_loop, key);
                let shown: Vec<String> = s.goals_rows().into_iter().take_while(|r| !r.starts_with("Subprojects")).collect();
                ensure!(s.projects_cursor() == cursor && shown == *rows, "step {step}, {key:?}: the cursor on {} and {shown:?}", s.projects_cursor());
                let says = if (s.projects_cursor(), s.goals_rows()) == before { "nothing opens under this row" } else { "before" };
                ensure!(s.status.text() == says, "step {step}, {key:?}: the status line says {:?}", s.status.text());
                let sent = asked(w);
                ensure!(sent.is_empty(), "step {step}, {key:?} sent {sent:?}");
            }
            Ok(())
        })
    }
}
