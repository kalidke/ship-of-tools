//! Sessions placed in projects, on the window's real `State` and the wiring of the overview's fixtures: a project's rows and
//! what the right side shows on them, the cursor and the keys that follow the shown session. A `State` exists only inside a
//! native window; these run in the window_minimized target's fixtures child (`ui/app/native_children.rs`).

use super::native_fixture_tests::{Wired, A, B};
use super::overview_fixture_tests::{at, navigations, Views};
use super::*;
use crate::net::transport::{ProjectNode, ProjectsRead, SharedProjectsReply, Suggestion, WorkspaceCreatedInfo, WorkspaceInfo};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::{page_chord, send_key};
use anyhow::ensure;
use sot_protocol::ProjectRef;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

const WORKSPACE: &str = "7f3a9c01d5e24b68a0c3f1e9b2d47a56";

/// A made-up answer: Atlas and Beacon at the top level, Cinder a part of both, and `alpha`'s folder suggested for Cinder.
fn answer() -> ProjectsRead {
    let node = |name: &str, parts: &[&str]| ProjectNode { name: name.into(), kind: "project".into(), parts: parts.iter().map(|p| p.to_string()).collect(), places: Vec::new() };
    ProjectsRead {
        revision: 9,
        server_revision: Some(10),
        connected: true,
        workspace: WORKSPACE.into(),
        workspace_name: "Demo lab".into(),
        chosen: true,
        top: vec!["atlas".into(), "beacon".into()],
        others: Vec::new(),
        suggested: vec![Suggestion { workspace_id: "ws-alpha-0000".into(), node: "cinder".into() }],
        nodes: [("atlas", node("Atlas", &["cinder"])), ("beacon", node("Beacon", &["cinder"])), ("cinder", node("Cinder", &[]))]
            .into_iter()
            .map(|(id, n)| (id.to_string(), n))
            .collect(),
    }
}

fn in_project(node: &str) -> Option<ProjectRef> {
    Some(ProjectRef { workspace: WORKSPACE.into(), node: node.into() })
}

/// A listed session named `slug`, placed in `node` or in none.
fn session(slug: &str, node: Option<&str>) -> WorkspaceInfo {
    WorkspaceInfo { label: slug.to_string(), project: node.and_then(in_project), ..crate::ui::nav::ws_info(slug, &format!("{slug}-session")) }
}

/// `alpha`'s two rows, and `bravo`'s, under Cinder's Chats.
const UNDER_ATLAS: &str = "projects:t/atlas/cinder#chats";
const UNDER_BEACON: &str = "projects:t/beacon/cinder#chats";

impl State {
    /// The overview's wiring with this file's answer held, `host-a`, the hub, listing `alpha` (the shown session) with no
    /// project and `host-b` listing `bravo` placed in Cinder, in a layout with an agent pane.
    fn placing_wired(&mut self, body: impl FnOnce(&mut Self, &mut Wired, &Views) -> anyhow::Result<()>) -> anyhow::Result<()> {
        let preset = std::mem::replace(&mut self.settings.preset, crate::ui::persist::settings::PresetMode::Laptop);
        let result = self.overview_wired(|s, w, made| {
            s.on_workspaces(A.to_string(), vec![session("alpha", None)]);
            s.on_workspaces(B.to_string(), vec![session("bravo", Some("cinder"))]);
            s.projects_told(w, A, SharedProjectsReply::Tree(answer()))?;
            s.nav.select(0);
            for sent in &mut w.sent {
                let _ = Self::projects_requests(sent);
            }
            body(s, w, made)
        });
        self.settings.preset = preset;
        result
    }

    /// The label of the row with this id.
    fn placing_label(&self, id: &str) -> Option<String> {
        self.nav.tree().rows().iter().find(|r| r.node.id == id).map(|r| r.node.label.clone())
    }

    /// Opens each of these rows in turn.
    fn placing_open(&mut self, ids: &[&str]) {
        for id in ids {
            self.nav.mark_expanded(id);
            self.rebuild_projects_tree();
        }
    }

    /// A project's `Chats` row and a session beneath it name the project, open, to the page; the shown session's row beneath
    /// it shows the panes, at each row of a node listed in two places, and another session's shows the overview.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn under_a_project_the_overview_names_the_project_open_and_the_shown_sessions_row_shows_its_panes(&mut self) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, made| {
            s.on_workspaces(A.to_string(), vec![session("alpha", Some("cinder"))]);
            s.placing_open(&[
                "projects:t/atlas", "projects:t/atlas#subprojects", "projects:t/atlas/cinder", UNDER_ATLAS,
                "projects:t/beacon", "projects:t/beacon#subprojects", "projects:t/beacon/cinder", UNDER_BEACON,
            ]);
            s.redraw()?;
            let probe = made.borrow()[0].probe.clone();
            for (group, fragment) in [(UNDER_ATLAS, "project=atlas/cinder&open"), (UNDER_BEACON, "project=beacon/cinder&open")] {
                s.overview_cursor(group)?;
                s.redraw()?;
                s.overview_settle()?;
                ensure!(s.overview_shown() && navigations(&probe).last() == Some(&at(fragment)), "{group}: {:?}", navigations(&probe));
                let count = navigations(&probe).len();
                s.overview_cursor(&format!("{group}/host-b/ws-bravo-0000"))?;
                s.overview_settle()?;
                ensure!(s.overview_shown() && navigations(&probe).len() == count, "another session under {group}: {:?}", navigations(&probe));
                s.overview_cursor(&format!("{group}/host-a/ws-alpha-0000"))?;
                s.redraw()?;
                ensure!(!s.overview_wanted() && !s.overview_shown(), "the shown session's row under {group} kept the overview");
            }
            Ok(())
        })
    }

    /// A change of the shown session made in Projects mode stays in it and puts the cursor on the session's first row in the
    /// tree's order, with every row above it opened: a switch, the session cycle, Enter on a session never shown before and
    /// the typing burst.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_switch_to_a_placed_session_puts_the_cursor_on_its_first_row_under_its_project(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, _made| {
            let bravo = format!("{UNDER_ATLAS}/host-b/ws-bravo-0000");
            let shut = |s: &mut State| -> anyhow::Result<()> {
                s.overview_cursor("projects:t/atlas")?;
                s.nav.collapse_selected();
                s.rebuild_projects_tree();
                Ok(())
            };
            // a switch to a session the window has not been in
            s.switch_to_workspace(B.to_string(), Some("bravo".into()), None, false);
            ensure!(s.nav.mode() == Mode::Projects, "a switch left the mode: {:?}", s.nav.mode());
            ensure!(s.projects_cursor() == bravo, "after a switch the cursor is on {}", s.projects_cursor());
            let open = |s: &State, id: &str| s.nav.tree().rows().iter().any(|r| r.node.id == id && r.expanded);
            for id in ["projects:", "projects:t/atlas", "projects:t/atlas#subprojects", "projects:t/atlas/cinder", UNDER_ATLAS] {
                ensure!(open(s, id), "{id} is not open: {:?}", s.projects_rows());
            }
            ensure!(!open(s, "projects:t/beacon"), "the node's second place was opened");
            // back to the session with no project, in the Sandbox, by the session cycle on a session's row
            send_key(s, event_loop, Key::Named(NamedKey::ArrowRight), Modifiers { shift: true, ..Modifiers::default() }, false);
            ensure!(s.projects_cursor() == "sessions:host-a:alpha-session", "after the cycle the cursor is on {}", s.projects_cursor());
            // Enter on a session's row under the node's second place: the cursor goes to the first
            shut(s)?;
            s.placing_open(&["projects:t/beacon", "projects:t/beacon#subprojects", "projects:t/beacon/cinder", UNDER_BEACON]);
            s.overview_cursor(&format!("{UNDER_BEACON}/host-b/ws-bravo-0000"))?;
            send_key(s, event_loop, Key::Named(NamedKey::Enter), Modifiers::default(), false);
            ensure!(s.selected.workspace_id().as_deref() == Some("bravo") && s.projects_cursor() == bravo, "after Enter the cursor is on {}", s.projects_cursor());
            // the typing burst, the cursor elsewhere and the way shut
            shut(s)?;
            s.set_focus(PaneFocus::NavTree);
            s.typing_burst.reset();
            s.agent_pane.restore_snapshot_target(B.to_string(), Some("bravo".into()));
            for c in "xyzz".chars() {
                page_chord(s, event_loop, sot_webview::Chord { ctrl: false, alt: false, shift: false, super_: false, key: sot_webview::ChordKey::Char(c) });
            }
            ensure!(s.focus_prompts.focus() == PaneFocus::Llm && s.projects_cursor() == bravo, "after the burst the cursor is on {}", s.projects_cursor());
            // the root shut: it opens too
            s.nav.select(0);
            s.nav.collapse_selected();
            s.rebuild_projects_tree();
            s.projects_follow_shown_session();
            ensure!(s.projects_cursor() == bravo, "with the root shut the cursor is on {}", s.projects_cursor());
            Ok(())
        })
    }

    /// The reply of a create on `host-a` for a session named `slug`.
    fn placing_created(&mut self, slug: &str, existed: bool) {
        let info = WorkspaceCreatedInfo {
            workspace_id: format!("ws-{slug}-0000"),
            slug: slug.into(),
            label: slug.into(),
            project_root: format!("/home/u/{slug}"),
            session_name: format!("{slug}-session"),
            existed,
        };
        self.on_workspace_created(A.to_string(), Ok(info));
    }

    /// A created session is shown before any list holds it: the cursor and the keys stay until the first list that holds it,
    /// and then go to its row and its agent pane; a move of the cursor, or another session shown first, ends the wait.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_session_shown_before_it_is_listed_takes_the_cursor_and_the_keys_when_it_is_listed_and_not_after_a_move(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, _made| {
            let list = |s: &mut State, new: &[&str]| {
                let mut all = vec![session("alpha", None)];
                all.extend(new.iter().map(|slug| session(slug, Some("beacon"))));
                s.on_workspaces(A.to_string(), all);
            };
            s.overview_cursor("projects:t/beacon")?;
            s.set_focus(PaneFocus::NavTree);
            s.placing_created("delta", false);
            ensure!(s.nav.mode() == Mode::Projects && s.selected.workspace_id().as_deref() == Some("delta"), "the create showed {:?} in {:?}", s.selected.workspace_id(), s.nav.mode());
            ensure!(s.projects_cursor() == "projects:t/beacon" && s.focus_prompts.focus() == PaneFocus::NavTree, "before the list: {} {:?}", s.projects_cursor(), s.focus_prompts.focus());
            // a rebuild that does not list it ends nothing
            s.on_workspaces(B.to_string(), vec![session("bravo", Some("cinder"))]);
            s.redraw()?;
            ensure!(s.projects_cursor() == "projects:t/beacon" && s.focus_prompts.focus() == PaneFocus::NavTree, "another computer's list: {}", s.projects_cursor());
            list(s, &["delta"]);
            ensure!(s.projects_cursor() == "projects:t/beacon#chats/host-a/ws-delta-0000", "listed: the cursor is on {}", s.projects_cursor());
            ensure!(!s.overview_wanted() && s.focus_prompts.focus() == PaneFocus::Llm, "listed: the keys are in {:?}", s.focus_prompts.focus());

            // the person moves the cursor first, there and back
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor("projects:t/atlas")?;
            s.placing_created("echo", false);
            for key in [NamedKey::ArrowDown, NamedKey::ArrowUp] {
                send_key(s, event_loop, Key::Named(key), Modifiers::default(), false);
                s.redraw()?;
            }
            list(s, &["delta", "echo"]);
            ensure!(s.projects_cursor() == "projects:t/atlas" && s.focus_prompts.focus() == PaneFocus::NavTree, "after a move: {} {:?}", s.projects_cursor(), s.focus_prompts.focus());

            // another session is shown first, and the cursor put back where it was
            s.placing_created("foxtrot", false);
            s.switch_to_workspace(A.to_string(), Some("delta".into()), None, false);
            s.set_focus(PaneFocus::NavTree);
            let here = s.projects_cursor();
            list(s, &["delta", "echo", "foxtrot"]);
            ensure!(s.projects_cursor() == here && s.focus_prompts.focus() == PaneFocus::NavTree, "another session shown: {} {:?}", s.projects_cursor(), s.focus_prompts.focus());
            Ok(())
        })
    }
}
