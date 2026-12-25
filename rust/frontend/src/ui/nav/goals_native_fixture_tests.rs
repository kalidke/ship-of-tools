//! A project's goals and tasks on the window's real `State`, on the overview's wiring (`overview_wired`): the keys on their rows,
//! the address the page is told, the cursor through a read. A `State` exists only inside a native window; these run in the
//! window_minimized target's fixtures child (`ui/app/native_children.rs`).

use super::native_fixture_tests::{Wired, A};
use super::overview_fixture_tests::{at, navigations, Views};
use super::*;
use crate::net::transport::{ProjectGoal, ProjectNode, ProjectTask, ProjectsRead, SharedProjectsReply};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::send_key;
use anyhow::ensure;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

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
    fn goals_wired(&mut self, body: impl FnOnce(&mut Self, &mut Wired, &Views) -> anyhow::Result<()>) -> anyhow::Result<()> {
        let scale = self.canvas.text_scale_mult();
        // The fixture's window is small: at half its size of text the navigation pane holds every row of these.
        self.apply_text_scale(0.5);
        let result = self.overview_wired(|s, w, made| {
            s.projects_told(w, A, SharedProjectsReply::Tree(tree(8, &[CHECK, DATA])))?;
            s.overview_cursor(ATLAS)?;
            let _ = asked(w);
            body(s, w, made)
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

    /// What the window tells the hub it shows, for a session that asks: whether the preview is covered.
    fn goals_told_covered(&mut self, w: &mut Wired) -> anyhow::Result<bool> {
        self.shown.connection(&A.to_string(), true);
        let was_ephemeral = std::mem::replace(&mut self.ephemeral, false);
        let now = std::time::Instant::now();
        self.report_shown(now);
        self.report_shown(now + std::time::Duration::from_millis(600));
        self.ephemeral = was_ephemeral;
        let told = asked(w).into_iter().filter_map(|r| if let OutgoingReq::FeShown(req) = r { req.row } else { None }).last();
        Ok(told.ok_or_else(|| anyhow::anyhow!("nothing was told"))?.covered)
    }

    /// The keys on the rows of a project's goals and tasks open, close and move, and nothing else: Right opens the group and a
    /// goal and goes in where it is open, Left closes it and else goes to the row above it in the tree, Enter is Right, and on a
    /// task and on a goal with no tasks Right and Enter leave the rows and the cursor, and the status line says so. No computer
    /// is sent a request by any of them.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_keys_open_a_goal_and_ask_no_daemon(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        use NamedKey::{ArrowDown as Down, ArrowLeft as Left, ArrowRight as Right, ArrowUp as Up, Enter};
        self.goals_wired(|s, w, _| {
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

    /// The done test. Opened by keys, Atlas shows its goals and tasks first, its own task and then its goals with theirs, and the
    /// titles of the finished are drawn with a line through them. The page is told the goal or the task the cursor has settled on,
    /// once each and nothing while the cursor moves, and is never loaded again; the overview shows on each row, no pane changes
    /// its rectangle, no computer is sent a request, and what is told of the window is that its preview is covered. With the keys
    /// in the overview the same address ends `&keys`; and a page's select of the project takes the cursor from the task to the
    /// project's row.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_goals_row_tells_the_overview_its_goal_and_a_tasks_row_its_task(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        use NamedKey::{ArrowDown as Down, ArrowLeft as Left, ArrowRight as Right};
        self.goals_wired(|s, w, made| {
            s.overview_settle()?;
            let probe = made.borrow()[0].probe.clone();
            let panes = (s.pane_rects.preview, s.pane_rects.llm);
            let first = navigations(&probe).len();
            for key in [Right, Right, Right, Right, Right, Down, Down, Right] {
                s.projects_arrow(event_loop, key);
            }
            let rows = s.goals_rows();
            let want = [
                "Goals and tasks (3)", "  No goal (1)", "    Order a filter", "  Resolve the drift", "    ready · Check the fit", "    Fit the drift data", "  Write it up",
                "Subprojects (0)", "Chats (0) · only you", "Code (0)", "Data (0)", "Results (0)", "References (0)",
            ];
            ensure!(rows == want, "the rows beneath Atlas: {rows:?}");
            s.redraw()?;
            let strikes = s.canvas.chrome().project_strikes(0.0, 0.0, 1.0, 1.0, 1.0);
            let widths: Vec<f32> = strikes.iter().map(|line| line.w).collect();
            ensure!(widths == ["Fit the drift data", "Write it up"].map(|title| title.len() as f32), "the lines through the finished titles: {strikes:?}");

            let mut told = Vec::new();
            for (row, flag) in [(DRIFT, "goal=drift"), (FIT, "task=fit"), (FILTER, "task=filter")] {
                s.overview_cursor(row)?;
                s.redraw()?;
                ensure!(navigations(&probe)[first..] == told, "an address was given while the cursor moved onto {row}: {:?}", navigations(&probe));
                s.overview_settle()?;
                s.overview_settle()?;
                told.push(at(&format!("project=atlas&open&{flag}")));
                ensure!(navigations(&probe)[first..] == told, "the address of {row}: {:?}", navigations(&probe));
                ensure!(s.overview_shown() && (s.pane_rects.preview, s.pane_rects.llm) == panes, "on {row} the overview does not show, or a pane moved");
                let sent = asked(w);
                ensure!(sent.is_empty(), "on {row} a computer was sent {sent:?}");
                ensure!(s.goals_told_covered(w)?, "on {row} the preview is told as seen");
            }
            ensure!(made.borrow().len() == 1, "the page was loaded again");

            s.overview_cursor(FIT)?;
            s.overview_settle()?;
            let primary = Modifiers { ctrl: !cfg!(target_os = "macos"), super_: cfg!(target_os = "macos"), ..Modifiers::default() };
            send_key(s, event_loop, Key::Named(Right), primary, false);
            s.redraw()?;
            ensure!(navigations(&probe).last() == Some(&at("project=atlas&open&task=fit&keys")), "with the keys in the overview: {:?}", navigations(&probe).last());
            send_key(s, event_loop, Key::Named(Left), primary, false);
            s.redraw()?;
            ensure!(navigations(&probe).last() == Some(&at("project=atlas&open&task=fit")), "with the keys back: {:?}", navigations(&probe).last());

            s.projects_select("atlas", true);
            s.overview_settle()?;
            ensure!(s.projects_cursor() == ATLAS && navigations(&probe).last() == Some(&at("project=atlas&open")), "after the select: {} {:?}", s.projects_cursor(), navigations(&probe).last());
            ensure!(made.borrow().len() == 1, "the page was loaded again");
            Ok(())
        })
    }

    /// The hub's tree read again leaves the cursor on the task it was on, found by its row, also where the task is finished since
    /// and is the last of its goal; where the row is gone, the task being of no goal now, the cursor keeps its place in the list. A
    /// goal's row keeps it the same way.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_cursor_stays_on_a_task_a_read_finds_finished(&mut self) -> anyhow::Result<()> {
        self.goals_wired(|s, w, _| {
            for id in [ATLAS, GOALS, DRIFT] {
                s.nav.mark_expanded(id);
                s.rebuild_projects_tree();
            }
            let other = ("other", "Align the frames", "open");
            for cursor in [FIT, DRIFT] {
                s.projects_told(w, A, SharedProjectsReply::Tree(tree(9, &[CHECK, other, DATA])))?;
                s.overview_cursor(cursor)?;
                let before = s.goals_rows();
                s.projects_told(w, A, SharedProjectsReply::Tree(tree(10, &[other, DATA, ("fit", "Check the fit", "done")])))?;
                let rows = s.goals_rows();
                ensure!(rows != before && rows[2..6] == ["  Resolve the drift", "    Align the frames", "    Fit the drift data", "    Check the fit"], "the task finished: {rows:?}");
                ensure!(s.projects_cursor() == cursor, "the cursor went from {cursor} to {}", s.projects_cursor());
            }
            s.overview_cursor(FIT)?;
            let place = s.nav.tree().selected();
            let mut moved = tree(11, &[other, DATA]);
            moved.nodes.get_mut("atlas").expect("Atlas").tasks.push(ProjectTask { id: "fit".into(), title: "Check the fit".into(), state: "done".into() });
            s.projects_told(w, A, SharedProjectsReply::Tree(moved))?;
            ensure!(s.nav.tree().selected() == place && s.projects_cursor() == WRITE, "the task's row gone, the cursor is on {}", s.projects_cursor());
            Ok(())
        })
    }

    /// A goal goes with all its tasks, dropped by somebody or left out of an answer too long for any: the cursor on one of them stays
    /// in Atlas and the page is told Atlas, whichever task it was, and with the keys in the overview too, where the page would act for
    /// another project.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_goal_that_goes_leaves_the_cursor_and_the_page_in_its_project(&mut self) -> anyhow::Result<()> {
        self.goals_wired(|s, w, made| {
            s.overview_settle()?;
            let probe = made.borrow()[0].probe.clone();
            let nine: Vec<ProjectTask> = (1..=9).map(|n| ProjectTask { id: format!("t{n}"), title: format!("Task {n}"), state: "open".into() }).collect();
            // Atlas with one goal of nine tasks; the goal dropped, its tasks of no goal; and none of them sent.
            let answers = |listed: &str, goal: bool, revision: u64| {
                let mut answer = tree(revision, &[]);
                answer.goals_listed = listed.into();
                let atlas = answer.nodes.get_mut("atlas").expect("Atlas");
                (atlas.goals, atlas.tasks) = (vec![], vec![]);
                if goal {
                    atlas.goals = vec![ProjectGoal { id: "drift".into(), title: "Resolve the drift".into(), state: "open".into(), tasks: nine.clone() }];
                } else if listed == "all" {
                    atlas.tasks = nine.clone();
                }
                SharedProjectsReply::Tree(answer)
            };
            let mut revision = 20;
            for (what, listed) in [("the goal dropped", "all"), ("too many to list", "none")] {
                for (task, keys) in [(1, false), (4, false), (6, false), (7, false), (8, false), (9, false), (8, true), (9, true)] {
                    s.projects_told(w, A, answers("all", true, revision))?;
                    for id in [ATLAS, GOALS, DRIFT] {
                        s.nav.mark_expanded(id);
                        s.rebuild_projects_tree();
                    }
                    s.overview_cursor(&format!("{DRIFT}/t{task}"))?;
                    s.set_focus(if keys { PaneFocus::Preview } else { PaneFocus::NavTree });
                    s.overview_settle()?;
                    let suffix = if keys { "&keys" } else { "" };
                    ensure!(navigations(&probe).last() == Some(&at(&format!("project=atlas&open&task=t{task}{suffix}"))), "task {task} before: {:?}", navigations(&probe).last());
                    let before = navigations(&probe).len();
                    s.projects_told(w, A, answers(listed, false, revision + 1))?;
                    s.overview_settle()?;
                    s.overview_settle()?;
                    ensure!(s.projects_cursor().starts_with(&format!("{ATLAS}#")), "{what}, from task {task}: the cursor is on {}", s.projects_cursor());
                    let told = navigations(&probe)[before..].to_vec();
                    ensure!(told == [at(&format!("project=atlas&open{suffix}"))], "{what}, from task {task}, the keys in the overview {keys}: the page was told {told:?}");
                    s.set_focus(PaneFocus::NavTree);
                    s.redraw()?;
                    revision += 2;
                }
            }
            Ok(())
        })
    }
}
