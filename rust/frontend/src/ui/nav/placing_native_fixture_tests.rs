//! Sessions placed in projects, on the window's real `State` and the wiring of the overview's fixtures: a project's rows and
//! what the right side shows on them, the cursor and the keys that follow the shown session, the place key and the key to a
//! project's chat. A `State` exists only inside a
//! native window; these run in the window_minimized target's fixtures child (`ui/app/native_children.rs`).

use super::native_fixture_tests::{Wired, A, B};
use super::overview_fixture_tests::{at, navigations, Views};
use super::*;
use crate::net::transport::{IncomingEvt, ProjectNode, ProjectsRead, SharedProjectsReply, Suggestion, WorkspaceCreatedInfo, WorkspaceInfo, WorkspacePlacedInfo};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::{page_chord, send_key};
use anyhow::ensure;
use sot_protocol::ProjectRef;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

const WORKSPACE: &str = "7f3a9c01d5e24b68a0c3f1e9b2d47a56";

/// A made-up answer: Atlas and Beacon at the top level, Cinder a part of both, and `alpha`'s folder suggested for Cinder.
pub(super) fn answer() -> ProjectsRead {
    let node = |name: &str, parts: &[&str]| ProjectNode { name: name.into(), kind: "project".into(), parts: parts.iter().map(|p| p.to_string()).collect(), ..ProjectNode::default() };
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
        ..ProjectsRead::default()
    }
}

pub(super) fn in_project(node: &str) -> Option<ProjectRef> {
    Some(ProjectRef { workspace: WORKSPACE.into(), node: node.into() })
}

/// A listed session named `slug`, placed in `node` or in none.
pub(super) fn session(slug: &str, node: Option<&str>) -> WorkspaceInfo {
    WorkspaceInfo { label: slug.to_string(), project: node.and_then(in_project), ..crate::ui::nav::ws_info(slug, &format!("{slug}-session")) }
}

/// `alpha`'s two rows, and `bravo`'s, under Cinder's Chats.
const UNDER_ATLAS: &str = "projects:t/atlas/cinder#chats";
const UNDER_BEACON: &str = "projects:t/beacon/cinder#chats";

impl State {
    /// The overview's wiring with this file's answer held, `host-a`, the hub, listing `alpha` (the shown session) with no
    /// project and `host-b` listing `bravo` placed in Cinder, in a layout with an agent pane.
    pub(super) fn placing_wired(&mut self, body: impl FnOnce(&mut Self, &mut Wired, &Views) -> anyhow::Result<()>) -> anyhow::Result<()> {
        let preset = std::mem::replace(&mut self.settings.preset, crate::ui::persist::settings::PresetMode::Laptop);
        let result = self.overview_wired(|s, w, made| {
            s.on_workspaces(A.to_string(), vec![session("alpha", None)]);
            s.on_workspaces(B.to_string(), vec![session("bravo", Some("cinder"))]);
            s.projects_told(w, A, SharedProjectsReply::Tree(answer()))?;
            for host in [A, B] {
                s.projects.note_keeps(&host.to_string(), true);
            }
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
    pub(super) fn placing_label(&self, id: &str) -> Option<String> {
        self.nav.tree().rows().iter().find(|r| r.node.id == id).map(|r| r.node.label.clone())
    }

    /// Opens each of these rows in turn.
    pub(super) fn placing_open(&mut self, ids: &[&str]) {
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
            s.typing_burst.person_acted();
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
            reopened: None,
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

    /// The place key, as pressed in the navigation pane.
    fn placing_key(&mut self, event_loop: &ActiveEventLoop) {
        send_key(self, event_loop, Key::Character("p".into()), Modifiers { shift: true, ..primary() }, false);
    }

    /// The key to a project's chat.
    pub(super) fn chat_key(&mut self, event_loop: &ActiveEventLoop, repeat: bool) {
        send_key(self, event_loop, Key::Named(NamedKey::Enter), primary(), repeat);
    }

    pub(super) fn plain_key(&mut self, event_loop: &ActiveEventLoop, key: NamedKey) {
        send_key(self, event_loop, Key::Named(key), Modifiers::default(), false);
    }

    /// The done test. A session of another computer placed in Cinder is under both of Cinder's rows with its computer's name;
    /// the place key on the hub's suggested session opens the way to Cinder and puts the cursor there; the key again asks the
    /// session's own computer, once, to place it; and the list that follows moves its row out of the Sandbox to both rows.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_session_is_placed_from_the_tree_and_listed_under_its_project(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let two_places = [
                "projects:t/atlas", "projects:t/atlas#subprojects", "projects:t/atlas/cinder", UNDER_ATLAS,
                "projects:t/beacon", "projects:t/beacon#subprojects", "projects:t/beacon/cinder", UNDER_BEACON,
            ];
            // a second session of host-a in Cinder, so its Chats holds two computers' and names them
            s.on_workspaces(A.to_string(), vec![session("alpha", None), session("golf", Some("cinder"))]);
            s.placing_open(&two_places);
            for group in [UNDER_ATLAS, UNDER_BEACON] {
                let label = s.placing_label(&format!("{group}/host-b/ws-bravo-0000"));
                ensure!(label.as_deref() == Some("bravo · host-b · /projects/bravo"), "bravo under {group}: {label:?}");
            }
            s.on_workspaces(A.to_string(), vec![session("alpha", None)]);
            for id in ["projects:t/atlas", "projects:t/beacon"] {
                s.overview_cursor(id)?;
                s.nav.collapse_selected();
            }
            s.rebuild_projects_tree();
            s.placing_open(&["projects:sandbox"]);
            // bravo is placed and lists no row there, so the Sandbox holds host-a's row alone
            ensure!(s.placing_label("projects:sandbox/host-b").is_none(), "the Sandbox lists a computer with no session in it: {:?}", s.projects_rows());
            s.placing_open(&["projects:sandbox/host-a"]);
            let alpha = "sessions:host-a:alpha-session";
            ensure!(s.placing_label(alpha).as_deref() == Some("alpha · suggested Cinder · /projects/alpha"), "alpha: {:?}", s.placing_label(alpha));

            s.overview_cursor(alpha)?;
            s.placing_key(event_loop);
            ensure!(s.projects_cursor() == "projects:t/atlas/cinder", "held: the cursor is on {}", s.projects_cursor());
            let open = |s: &State, id: &str| s.nav.tree().rows().iter().any(|r| r.node.id == id && r.expanded);
            ensure!(open(s, "projects:t/atlas") && open(s, "projects:t/atlas#subprojects") && !open(s, "projects:t/atlas/cinder"), "the way to it: {:?}", s.projects_rows());
            let places = |sent: &mut _| -> Vec<(String, Option<ProjectRef>)> {
                Self::projects_requests(sent).into_iter().filter_map(|r| if let OutgoingReq::WorkspacePlace { workspace_id, project } = r { Some((workspace_id, project)) } else { None }).collect()
            };
            ensure!(places(&mut w.sent[0]).is_empty(), "holding a session sent a place");
            s.placing_key(event_loop);
            let sent = (places(&mut w.sent[0]), places(&mut w.sent[1]));
            ensure!(sent == (vec![("ws-alpha-0000".to_string(), in_project("cinder"))], vec![]), "the drop sent {sent:?}");
            ensure!(s.projects.held().is_none(), "the drop kept the hold");
            s.placing_told(w, A, IncomingEvt::WorkspacePlaced { result: Ok(WorkspacePlacedInfo { workspace_id: "ws-alpha-0000".into(), slug: "alpha".into(), project: in_project("cinder") }) })?;
            ensure!(s.status.text() == "placed alpha in Cinder", "the answer said {:?}", s.status.text());

            s.on_workspaces(A.to_string(), vec![session("alpha", Some("cinder"))]);
            s.placing_open(&two_places);
            for group in [UNDER_ATLAS, UNDER_BEACON] {
                ensure!(s.placing_label(&format!("{group}/host-a/ws-alpha-0000")).is_some(), "alpha is not under {group}: {:?}", s.projects_rows());
            }
            ensure!(s.placing_label(alpha).is_none(), "alpha is still in the Sandbox");
            ensure!(s.nav.tree().rows().last().is_some_and(|r| r.node.id == "projects:sandbox" && !r.node.has_children), "the Sandbox is not empty: {:?}", s.projects_rows());

            // taken out again: held on its own project, dropped on the Sandbox
            s.overview_cursor(&format!("{UNDER_BEACON}/host-a/ws-alpha-0000"))?;
            s.placing_key(event_loop);
            s.overview_cursor("projects:sandbox")?;
            s.placing_key(event_loop);
            let sent = places(&mut w.sent[0]);
            ensure!(sent == [("ws-alpha-0000".to_string(), None)], "the Sandbox sent {sent:?}");
            let answered = |project| IncomingEvt::WorkspacePlaced { result: Ok(WorkspacePlacedInfo { workspace_id: "ws-alpha-0000".into(), slug: "alpha".into(), project }) };
            s.placing_told(w, A, answered(None))?;
            ensure!(s.status.text() == "took alpha out of its project", "the answer said {:?}", s.status.text());
            s.placing_told(w, A, IncomingEvt::WorkspacePlaced { result: Err("the session is not known here".into()) })?;
            ensure!(s.status.text() == "the session is not known here", "a refusal said {:?}", s.status.text());
            Ok(())
        })
    }

    /// An event of a computer through the window's own queue.
    pub(super) fn placing_told(&mut self, wired: &Wired, host: &str, event: IncomingEvt) -> anyhow::Result<()> {
        wired.tell(host, event)?;
        self.drain_events();
        Ok(())
    }

    /// The place key on a session holds it, says so on the pane's border and how to place it on the status line, and puts the
    /// cursor on the project it is suggested, else on its own, else leaves it. It refuses a session whose daemon keeps no
    /// project, a project's chat, and any while no tree is held; on another session it holds that one; and on a row that is no
    /// project it says what it takes and keeps the hold.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_place_key_on_a_session_holds_it_and_puts_the_cursor_on_its_suggestion(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let mut chat = session("charlie", Some("beacon"));
            chat.project_chat = true;
            s.on_workspaces(A.to_string(), vec![session("alpha", None), session("delta", None), chat]);
            s.placing_open(&["projects:t/beacon", "projects:t/beacon#chats", "projects:t/beacon#subprojects", "projects:t/beacon/cinder", UNDER_BEACON, "projects:sandbox", "projects:sandbox/host-a"]);
            let held = |s: &State| s.projects.held().map(|h| (h.host.clone(), h.workspace_id.clone()));
            let (alpha, delta) = ("sessions:host-a:alpha-session", "sessions:host-a:delta-session");
            let (bravo, charlie) = (format!("{UNDER_BEACON}/host-b/ws-bravo-0000"), "projects:t/beacon#chats/host-a/%2Fprojects%2Fcharlie");

            // a suggestion, and a second press on another session
            s.overview_cursor(alpha)?;
            s.placing_key(event_loop);
            ensure!(held(s) == Some((A.into(), "ws-alpha-0000".into())) && s.projects_cursor() == "projects:t/atlas/cinder", "suggested: {:?}, cursor {}", held(s), s.projects_cursor());
            ensure!(s.placing_words().as_deref() == Some("placing alpha"), "the border says {:?}", s.placing_words());
            let [place, let_go] = [Action::ProjectsPlace, Action::Cancel].map(|a| s.bindings.first_label(a));
            let said = s.status.text().to_string();
            ensure!(said.starts_with("placing alpha: ") && said.contains(&place) && said.contains(&let_go) && said.contains("Sandbox"), "the status says {said:?}");
            // its own project and no suggestion: the first of the project's rows
            s.overview_cursor(&bravo)?;
            s.placing_key(event_loop);
            ensure!(held(s) == Some((B.into(), "ws-bravo-0000".into())) && s.projects_cursor() == "projects:t/atlas/cinder", "its own project: {:?}, cursor {}", held(s), s.projects_cursor());
            // neither: the cursor stays
            s.overview_cursor(delta)?;
            s.placing_key(event_loop);
            ensure!(held(s) == Some((A.into(), "ws-delta-0000".into())) && s.projects_cursor() == delta, "neither: {:?}, cursor {}", held(s), s.projects_cursor());

            // rows that are no project keep the hold and send nothing
            for sent in &mut w.sent {
                let _ = Self::projects_requests(sent);
            }
            for row in ["projects:", "projects:sandbox/host-a"] {
                s.overview_cursor(row)?;
                s.placing_key(event_loop);
                ensure!(held(s).is_some() && s.status.text().starts_with("put the cursor on a project"), "{row}: {:?} {:?}", held(s), s.status.text());
            }
            ensure!(w.sent.iter_mut().all(|sent| Self::projects_requests(sent).is_empty()), "a row that is no project sent something");
            let _ = s.projects.let_go();
            s.overview_cursor("projects:")?;
            s.placing_key(event_loop);
            ensure!(held(s).is_none() && s.status.text().starts_with("put the cursor on a session"), "nothing held on the root: {:?}", s.status.text());

            // the refusals: nothing is held
            s.overview_cursor(charlie)?;
            s.placing_key(event_loop);
            ensure!(held(s).is_none() && s.status.text() == "a project's chat stays in its project", "a chat: {:?} {:?}", held(s), s.status.text());
            s.projects.note_keeps(&B.to_string(), false);
            s.overview_cursor(&bravo)?;
            s.placing_key(event_loop);
            ensure!(held(s).is_none() && s.status.text() == "host-b's daemon is older than this window and keeps no project for a session", "an older daemon: {:?} {:?}", held(s), s.status.text());
            s.projects_told(w, A, SharedProjectsReply::Unsupported)?;
            s.placing_open(&["projects:sandbox", "projects:sandbox/host-a"]);
            s.overview_cursor(alpha)?;
            s.placing_key(event_loop);
            ensure!(held(s).is_none() && s.status.text() == "no projects are listed to place it in", "no tree: {:?} {:?}", held(s), s.status.text());
            Ok(())
        })
    }

    /// Escape lets a held session go and does nothing else, from the navigation pane, from the maximized preview and from the
    /// page of the overview, and undoes the layer at the next press; the other keys keep their meaning while it is held; a
    /// mode switch and the session leaving every list let it go too.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn escape_lets_a_held_session_go_before_it_undoes_a_layer(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, made| {
            let hold = |s: &mut State| -> anyhow::Result<()> {
                s.set_focus(PaneFocus::NavTree);
                s.placing_open(&["projects:sandbox", "projects:sandbox/host-a"]);
                s.overview_cursor("sessions:host-a:alpha-session")?;
                s.placing_key(event_loop);
                ensure!(s.projects.held().is_some(), "nothing was held: {:?}", s.status.text());
                Ok(())
            };
            while s.layout_help.restore_available(PaneFocus::NavTree, s.layout_gates()) {
                s.plain_key(event_loop, NamedKey::Escape);
            }
            // the tree's own keys keep their meaning
            hold(s)?;
            let at = s.projects_cursor();
            for key in [NamedKey::ArrowRight, NamedKey::ArrowDown, NamedKey::ArrowUp, NamedKey::ArrowLeft] {
                s.plain_key(event_loop, key);
            }
            ensure!(s.projects.held().is_some() && s.projects_cursor() == at, "the arrows: {:?}, cursor {} from {at}", s.projects.held(), s.projects_cursor());
            // in the preview, maximized: the hold first, then the layer
            send_key(s, event_loop, Key::Character("=".into()), Modifiers { alt: true, ..Modifiers::default() }, false);
            s.set_focus(PaneFocus::Preview);
            ensure!(s.layout_help.maximized(), "the pane is not maximized");
            s.plain_key(event_loop, NamedKey::Escape);
            ensure!(s.projects.held().is_none() && s.layout_help.maximized() && s.focus_prompts.focus() == PaneFocus::Preview, "Escape with a layer: {:?}, maximized {}", s.projects.held(), s.layout_help.maximized());
            s.plain_key(event_loop, NamedKey::Escape);
            ensure!(!s.layout_help.maximized() && s.focus_prompts.focus() == PaneFocus::Preview, "the next Escape did not undo the layer alone");
            // in the navigation pane
            hold(s)?;
            s.plain_key(event_loop, NamedKey::Escape);
            ensure!(s.projects.held().is_none() && s.focus_prompts.focus() == PaneFocus::NavTree, "Escape in the tree: {:?}", s.projects.held());
            // told by the overview's page, which has the keys: they stay in it
            hold(s)?;
            s.redraw()?;
            s.set_focus(PaneFocus::Preview);
            s.redraw()?;
            let escape = made.borrow()[0].chords.iter().position(|c| c.key == sot_webview::ChordKey::Escape).ok_or_else(|| anyhow::anyhow!("the view was not given Escape"))?;
            made.borrow()[0].events.push(sot_webview::Event::Chord(escape));
            let _ = s.drain_overview_view();
            s.run_page_chords(event_loop);
            ensure!(s.projects.held().is_none() && s.focus_prompts.focus() == PaneFocus::Preview, "Escape from the page: {:?}, the keys in {:?}", s.projects.held(), s.focus_prompts.focus());
            // a program's pane keeps its Escape
            hold(s)?;
            s.set_focus(PaneFocus::Llm);
            let to_program = s.held_press.to_program;
            s.projects_follow_shown_session();
            s.plain_key(event_loop, NamedKey::Escape);
            ensure!(s.projects.held().is_some() && s.held_press.to_program == to_program + 1, "Escape in the agent pane: {:?}", s.projects.held());
            // a mode switch
            hold(s)?;
            s.enter_mode(Mode::Files);
            s.enter_mode(Mode::Projects);
            ensure!(s.projects.held().is_none(), "another mode and back kept the hold");
            // the session's row leaving its list; its computer's connection ending leaves it listed
            hold(s)?;
            s.on_workspaces(A.to_string(), vec![session("golf", None)]);
            ensure!(s.projects.held().is_none(), "a session no list holds is still held");
            s.on_workspaces(A.to_string(), vec![session("alpha", None)]);
            hold(s)?;
            s.hosts.host_connected.insert(A.to_string(), false);
            s.rebuild_projects_tree();
            ensure!(s.projects.held().is_some(), "the end of its computer's connection let the session go");
            s.hosts.host_connected.insert(A.to_string(), true);
            Ok(())
        })
    }

    /// The hub's list with `slug` marked as `node`'s chat beside the shown session.
    fn placing_chat_listed(&mut self, slug: &str, node: &str) {
        let chat = WorkspaceInfo { project_chat: true, ..session(slug, Some(node)) };
        self.on_workspaces(A.to_string(), vec![session("alpha", None), chat]);
    }

    /// The key to a project's chat, on the project's row and on any row inside it, shows the hub's session marked as its chat,
    /// puts the cursor on its row and gives its agent pane the keys; a chat of another computer is not the hub's, and its own row
    /// alone goes to it; elsewhere the key says where to put the cursor.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn primary_enter_goes_to_the_projects_chat_and_gives_its_agent_the_keys(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            s.placing_chat_listed("charlie", "beacon");
            s.placing_open(&["projects:t/beacon", "projects:t/beacon#subprojects", "projects:t/beacon#chats", "projects:sandbox", "projects:sandbox/host-a"]);
            let row = "projects:t/beacon#chats/host-a/%2Fprojects%2Fcharlie";
            for from in ["projects:t/beacon", "projects:t/beacon#subprojects", "projects:t/beacon#chats", row] {
                s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
                s.set_focus(PaneFocus::NavTree);
                s.overview_cursor(from)?;
                s.chat_key(event_loop, false);
                ensure!(
                    s.selected.host() == A && s.selected.workspace_id().as_deref() == Some("charlie") && s.projects_cursor() == row,
                    "from {from}: showed {:?}, cursor {}, said {:?}", s.selected.workspace_id(), s.projects_cursor(), s.status.text()
                );
                ensure!(s.focus_prompts.focus() == PaneFocus::Llm && !s.overview_wanted() && s.focus_prompts.prompt().is_none(), "from {from}: the keys are in {:?}", s.focus_prompts.focus());
            }
            // a held key's repeat reaches no program
            let to_program = s.held_press.to_program;
            s.chat_key(event_loop, true);
            ensure!(s.held_press.to_program == to_program, "the held key's repeat reached the agent");
            s.set_focus(PaneFocus::NavTree);
            for from in ["projects:", "projects:sandbox", "projects:sandbox/host-a", "sessions:host-a:alpha-session"] {
                s.overview_cursor(from)?;
                s.chat_key(event_loop, false);
                ensure!(s.status.text() == "put the cursor on a project to go to its chat" && s.focus_prompts.prompt().is_none(), "{from}: {:?}", s.status.text());
            }
            // another computer's chat of the project is not the hub's: the key asks
            let mut far = session("bravo", Some("cinder"));
            far.project_chat = true;
            s.on_workspaces(B.to_string(), vec![far]);
            s.placing_open(&["projects:t/beacon/cinder", UNDER_BEACON]);
            s.overview_cursor(UNDER_BEACON)?;
            s.chat_key(event_loop, false);
            ensure!(matches!(s.focus_prompts.prompt(), Some(NavPrompt::StartChat { .. })) && s.selected.workspace_id().as_deref() == Some("charlie"), "another computer's chat was taken for the hub's");
            s.cancel_nav_prompt();
            s.overview_cursor(&format!("{UNDER_BEACON}/host-b/%2Fprojects%2Fbravo"))?;
            s.chat_key(event_loop, false);
            ensure!((s.selected.host().as_str(), s.selected.workspace_id().as_deref()) == (B, Some("bravo")), "another computer's chat from its own row: {:?}", s.selected.workspace_id());
            s.switch_to_workspace(A.to_string(), Some("charlie".into()), None, false);
            s.set_focus(PaneFocus::NavTree);
            // the hub not connected: the root row's words
            s.placing_told(w, A, IncomingEvt::Disconnected { reason: "the link ended".into(), refused: false })?;
            s.overview_cursor("projects:t/beacon")?;
            s.chat_key(event_loop, false);
            ensure!(s.status.text() == "the hub host-a is not connected" && s.focus_prompts.prompt().is_none(), "the hub down: {:?}", s.status.text());
            s.hosts.host_connected.insert(A.to_string(), true);
            Ok(())
        })
    }

    /// The creates among a computer's requests, as they were sent.
    fn placing_creates(sent: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>) -> Vec<String> {
        Self::projects_requests(sent).into_iter().filter(|r| matches!(r, OutgoingReq::WorkspaceCreate { .. })).map(|r| format!("{r:?}")).collect()
    }

    /// The done test. On a project with no chat the key asks; any other key cancels and sends nothing, and the held key's
    /// repeats answer nothing; Enter sends the hub one create with no label and no folder, and the primary key with Enter one
    /// for Codex. The create's answer shows the session and moves neither the cursor nor the keys until the list that holds
    /// it, which puts the cursor on its row, shows its panes and gives its agent the keys; the key then goes to it unasked.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn primary_enter_asks_before_it_starts_a_projects_chat_on_the_hub_and_then_goes_to_it(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let asked = |s: &State| if let Some(NavPrompt::StartChat { line, .. }) = s.focus_prompts.prompt() { Some(line.clone()) } else { None };
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor("projects:t/beacon")?;
            s.chat_key(event_loop, false);
            let [claude, codex] = [Action::ProjectsChatClaude, Action::ProjectsChatCodex].map(|a| s.bindings.first_label(a));
            let line = format!("start a chat for Beacon on host-a? {claude}: Claude · {codex}: Codex · any other key cancels");
            ensure!(asked(s).as_deref() == Some(line.as_str()), "the question: {:?}, said {:?}", asked(s), s.status.text());
            for _ in 0..3 {
                s.chat_key(event_loop, true);
            }
            ensure!(asked(s).is_some(), "the held key answered its own question");
            for key in [Key::Character("x".into()), Key::Named(NamedKey::Escape), Key::Named(NamedKey::ArrowDown)] {
                if asked(s).is_none() {
                    s.chat_key(event_loop, false);
                }
                send_key(s, event_loop, key.clone(), Modifiers::default(), false);
                ensure!(asked(s).is_none() && s.projects_cursor() == "projects:t/beacon", "{key:?} did not cancel alone: {:?}, cursor {}", asked(s), s.projects_cursor());
            }
            ensure!(Self::placing_creates(&mut w.sent[0]).is_empty() && Self::placing_creates(&mut w.sent[1]).is_empty(), "a cancel sent a create");

            // Codex, on a project whose node has no name
            let want = |agent: &str, node: &str, name: &str| {
                format!("{:?}", OutgoingReq::WorkspaceCreate {
                    label: String::new(), project_root: String::new(), autostart_claude: agent == "claude", agent: agent.into(), account: None,
                    project: in_project(node), project_chat: true, project_name: name.into(), another: false,
                })
            };
            let mut nameless = answer();
            nameless.revision = 10;
            nameless.nodes.get_mut("atlas").unwrap().name = String::new();
            s.projects_told(w, A, SharedProjectsReply::Tree(nameless))?;
            s.overview_cursor("projects:t/atlas")?;
            s.chat_key(event_loop, false);
            ensure!(asked(s).is_some_and(|l| l.starts_with("start a chat for atlas on host-a?")), "a nameless node: {:?}", asked(s));
            s.chat_key(event_loop, false);
            let sent = (Self::placing_creates(&mut w.sent[0]), Self::placing_creates(&mut w.sent[1]));
            ensure!(sent == (vec![want("codex", "atlas", "")], vec![]), "Codex: {sent:?}");
            let _ = s.projects.start_over(&A.to_string());

            // Claude
            s.overview_cursor("projects:t/beacon")?;
            s.chat_key(event_loop, false);
            s.plain_key(event_loop, NamedKey::Enter);
            let sent = (Self::placing_creates(&mut w.sent[0]), Self::placing_creates(&mut w.sent[1]));
            ensure!(sent == (vec![want("claude", "beacon", "Beacon")], vec![]) && asked(s).is_none(), "Claude: {sent:?}");
            s.placing_created("beacon-1", false);
            ensure!(s.status.text() == "started the chat for Beacon on host-a: beacon-1", "the answer says {:?}", s.status.text());
            s.redraw()?;
            ensure!(s.selected.workspace_id().as_deref() == Some("beacon-1") && s.projects_cursor() == "projects:t/beacon", "the answer: shown {:?}, cursor {}", s.selected.workspace_id(), s.projects_cursor());
            ensure!(s.overview_wanted() && s.focus_prompts.focus() == PaneFocus::NavTree, "the keys went to a covered pane: {:?}", s.focus_prompts.focus());
            s.placing_chat_listed("beacon-1", "beacon");
            let row = "projects:t/beacon#chats/host-a/%2Fprojects%2Fbeacon-1";
            ensure!(s.projects_cursor() == row && !s.overview_wanted() && s.focus_prompts.focus() == PaneFocus::Llm, "listed: cursor {}, the keys in {:?}", s.projects_cursor(), s.focus_prompts.focus());
            ensure!(s.placing_label(row).as_deref() == Some("beacon-1 · chat · /projects/beacon-1"), "its row: {:?}", s.placing_label(row));

            // again: straight to it
            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor("projects:t/beacon")?;
            s.chat_key(event_loop, false);
            ensure!(asked(s).is_none() && s.projects_cursor() == row && s.focus_prompts.focus() == PaneFocus::Llm, "again: {:?}, cursor {}", asked(s), s.projects_cursor());
            ensure!(Self::placing_creates(&mut w.sent[0]).is_empty(), "going to the chat sent a create");
            Ok(())
        })
    }

    /// The hub answers a create with the project's chat it already had: that session is shown, and the status line says so
    /// where a new one's says that it was started and for which project. A plain session's says it was made, as a session.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_chat_that_existed_is_shown_and_the_status_line_says_it_was_there(&mut self) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, _made| {
            s.placing_created("beacon-1", true);
            ensure!(s.selected.workspace_id().as_deref() == Some("beacon-1"), "it showed {:?}", s.selected.workspace_id());
            ensure!(s.status.text() == "the project's chat 'beacon-1' was already there; showing it", "the status says {:?}", s.status.text());
            s.placing_created("beacon-2", false);
            ensure!(s.status.text() == "session created \u{b7} 'beacon-2' @ /home/u/beacon-2", "a plain one: {:?}", s.status.text());
            Ok(())
        })
    }

    /// No place and no create with a project goes to a computer whose hello did not say it keeps projects, and both go to
    /// one whose hello did: each hello comes through the window's own queue.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn no_project_is_sent_to_a_daemon_whose_hello_does_not_keep_projects(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            for keeps in [false, true, false] {
                s.placing_told(w, A, IncomingEvt::Connected {
                    session_id: "session".into(), revision: 0, host: None, project_root: None, proxy: false,
                    resolved: crate::net::transport::ResolvedDial::Local, backend_version: "test".into(), repl_running: Vec::new(),
                    repl_text: Vec::new(), posts_as_person: false, keeps_page_slots: true, keeps_projects: keeps,
                })?;
                s.set_focus(PaneFocus::NavTree);
                s.placing_open(&["projects:sandbox", "projects:sandbox/host-a"]);
                s.overview_cursor("sessions:host-a:alpha-session")?;
                s.placing_key(event_loop);
                s.overview_cursor("projects:t/beacon")?;
                s.placing_key(event_loop);
                s.chat_key(event_loop, false);
                let said = s.status.text().to_string();
                s.plain_key(event_loop, NamedKey::Enter);
                let sent: Vec<bool> = Self::projects_requests(&mut w.sent[0])
                    .into_iter()
                    .filter_map(|r| match r {
                        OutgoingReq::WorkspacePlace { .. } => Some(false),
                        OutgoingReq::WorkspaceCreate { project, .. } => Some(project.is_some()),
                        _ => None,
                    })
                    .collect();
                ensure!(sent == if keeps { vec![false, true] } else { vec![] }, "a hello that says {keeps}: {sent:?}");
                ensure!(keeps || said == "the hub's daemon is older than this window and makes no project's chat", "the key said {said:?}");
            }
            Ok(())
        })
    }

    /// `words` typed a letter at a time in the pane that has the keys.
    fn placing_type(&mut self, event_loop: &ActiveEventLoop, words: &str) {
        for c in words.chars() {
            let key = if c == ' ' { Key::Named(NamedKey::Space) } else { Key::Character(c.to_string().into()) };
            send_key(self, event_loop, key, Modifiers::default(), false);
        }
    }

    /// The question on Beacon's row answered with Enter: the start of its chat is out, the shown session `alpha` has an agent
    /// to type to and nothing is typed yet.
    fn placing_chat_out(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
        self.set_focus(PaneFocus::NavTree);
        self.overview_cursor("projects:t/beacon")?;
        self.typing_burst.person_acted();
        self.chat_key(event_loop, false);
        self.plain_key(event_loop, NamedKey::Enter);
        ensure!(self.status.text().starts_with("starting the chat for Beacon"), "nothing was started: {:?}", self.status.text());
        ensure!(self.agent_pane.target().is_some_and(|(_, session)| session == "alpha-session"), "alpha has no agent pane: {:?}", self.agent_pane.target());
        Ok(())
    }

    /// Words typed while a project's chat is being started go to no session and run no key of the tree, whatever letters they
    /// hold; once the chat is shown they go to it. A start that is refused, or whose hub's connection ends, gives the letters
    /// back to the tree.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn words_typed_while_a_chat_is_started_reach_no_other_session(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            s.placing_chat_out(event_loop)?;
            for words in ["what", " is this project for"] {
                s.placing_type(event_loop, words);
                ensure!(
                    s.focus_prompts.focus() == PaneFocus::NavTree && s.nav.mode() == Mode::Projects && s.projects_cursor() == "projects:t/beacon",
                    "{words:?}: the keys are in {:?}, the mode {:?}, the cursor on {}", s.focus_prompts.focus(), s.nav.mode(), s.projects_cursor()
                );
            }
            s.placing_created("beacon-1", false);
            s.placing_type(event_loop, "what");
            ensure!(s.focus_prompts.focus() == PaneFocus::Llm && s.agent_pane.target().is_some_and(|(_, session)| session == "beacon-1-session"), "after the answer the words went to {:?} in {:?}", s.agent_pane.target(), s.focus_prompts.focus());

            // a refusal, and the hub's connection ending before the answer
            for refused in [true, false] {
                s.enter_mode(Mode::Projects);
                s.placing_chat_out(event_loop)?;
                if refused {
                    s.on_workspace_created(A.to_string(), Err("the folder was refused".into()));
                } else {
                    s.projects_connection(w, A, false)?;
                    s.projects_connection(w, A, true)?;
                    s.projects.note_keeps(&A.to_string(), true);
                }
                s.placing_type(event_loop, "f");
                ensure!(s.nav.mode() == Mode::Files, "refused {refused}: f did nothing in {:?}", s.nav.mode());
            }
            Ok(())
        })
    }

    /// While a chat's start is out neither key to a chat asks to start another, as Enter on an ended chat opens none: each says that
    /// one is on its way, nothing more is sent, and the words typed still go nowhere. A start the hub refuses since another window's is
    /// out there says so in the hub's own words alone, and the key asks again.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_second_start_waits_for_the_one_that_is_out(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            s.placing_chat_out(event_loop)?;
            let first = Self::placing_creates(&mut w.sent[0]).len();
            ensure!(first == 1, "the start sent {first} creates");
            for (what, key) in [("the key to the chat", Key::Named(NamedKey::Enter)), ("the key to one more", Key::Character("n".into()))] {
                send_key(s, event_loop, key, primary(), false);
                ensure!(s.focus_prompts.prompt().is_none(), "{what} asked {:?}", s.focus_prompts.prompt());
                ensure!(s.status.text() == "a chat is being started; it shows once its computer has made it", "{what} says {:?}", s.status.text());
                s.placing_type(event_loop, "what is this");
                ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && s.nav.mode() == Mode::Projects, "after {what} the words went to {:?} in {:?}", s.focus_prompts.focus(), s.nav.mode());
            }
            ensure!(Self::placing_creates(&mut w.sent[0]).is_empty(), "a second start was sent");
            let words = "this project's chat is being created: wait for that to finish";
            s.placing_told(w, A, IncomingEvt::WorkspaceCreated { result: Err(words.into()) })?;
            ensure!(s.status.text() == words, "the refusal says {:?}", s.status.text());
            s.chat_key(event_loop, false);
            ensure!(s.focus_prompts.prompt().is_some(), "after the refusal the key says {:?}", s.status.text());
            s.cancel_nav_prompt();
            Ok(())
        })
    }

    /// Whatever gives a session's pane the keys by itself, a create's answer, the list that holds a session the keys waited for and
    /// the answer to a capture, leaves them to a question that has them, and gives them once it is answered. The question before a
    /// quit is answered from every pane, so nothing waits for it. An answer that shows another session over the editor's question,
    /// which is put away with its session, gives no keys, and nothing takes them from the open Queue.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn nothing_takes_the_keys_from_a_question_by_itself(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        use crate::net::transport::CropFor;
        type Asks = fn(&mut State);
        let questions: [(&str, Asks); 4] = [
            ("a file's delete", |s| drop(s.focus_prompts.open_delete("files:a.txt".into(), "a.txt".into()))),
            ("a new file's name", |s| drop(s.focus_prompts.open_create("files:".into()))),
            ("an ended chat's delete", |s| drop(s.focus_prompts.open_chat_delete(A.into(), "atlas-1".into(), "delete atlas-1?".into()))),
            ("a chat's start", |s| {
                let start = ChatStart { hub: A.into(), project: in_project("atlas").expect("a project"), name: "Atlas".into(), another: false };
                drop(s.focus_prompts.open_chat_start(start, "start a chat?".into()));
            }),
        ];
        self.placing_wired(|s, _w, _made| {
            let made = |s: &mut State| s.placing_created("delta", false);
            let crop = |s: &mut State| {
                s.preview_requests.arm_crop(A.into());
                s.on_image_cropped(A.into(), "files:a.png".into(), CropFor::Agent, "/home/u/a-crop.png".into(), 0, 0, 10, 10, 20, 20);
            };
            let listed = |s: &mut State| {
                s.placing_created("delta", false);
                s.on_workspaces(A.to_string(), vec![session("alpha", None), session("delta", Some("beacon"))]);
            };
            let start = |s: &mut State, mode: Mode| -> anyhow::Result<()> {
                s.on_workspaces(A.to_string(), vec![session("alpha", None)]);
                s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, true);
                s.enter_mode(mode);
                s.set_focus(PaneFocus::NavTree);
                if mode == Mode::Projects {
                    s.overview_cursor("projects:t/atlas")?;
                }
                s.redraw()
            };
            let takers: [(&str, Mode, &dyn Fn(&mut State)); 3] = [("a create's answer", Mode::Files, &made), ("a capture's answer", Mode::Files, &crop), ("the list after a create", Mode::Projects, &listed)];
            for (taker, mode, takes) in takers {
                for (question, asks) in &questions {
                    start(s, mode)?;
                    let cursor = s.projects_cursor();
                    asks(s);
                    takes(s);
                    s.redraw()?;
                    ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && s.focus_prompts.prompt().is_some(), "{taker} took the keys from {question}: {:?}", s.focus_prompts.focus());
                    ensure!(mode != Mode::Projects || s.projects_cursor() == cursor, "{taker} moved the cursor from {cursor} under {question}: {}", s.projects_cursor());
                    s.cancel_nav_prompt();
                    s.redraw()?;
                    ensure!(s.focus_prompts.focus() == PaneFocus::Llm, "{taker}, after {question}: the keys are in {:?}", s.focus_prompts.focus());
                }
                start(s, mode)?;
                ensure!(s.focus_prompts.ask_quit(true), "the quit question was refused");
                takes(s);
                s.redraw()?;
                ensure!(s.focus_prompts.focus() == PaneFocus::Llm && s.focus_prompts.quit_choice().is_some(), "{taker} waited for the quit question: {:?}", s.focus_prompts.focus());
                s.cancel_nav_prompt();

                // a person who has moved the keys since keeps them there
                start(s, mode)?;
                (questions[0].1)(s);
                takes(s);
                s.set_focus(PaneFocus::Repl);
                s.redraw()?;
                s.cancel_nav_prompt();
                s.redraw()?;
                ensure!(s.focus_prompts.focus() == PaneFocus::Repl, "{taker}: the keys left the pane the person moved them to for {:?}", s.focus_prompts.focus());
            }

            start(s, Mode::Files)?;
            s.overview_edit("alpha");
            s.set_focus(PaneFocus::Preview);
            s.placing_type(event_loop, "x");
            s.plain_key(event_loop, NamedKey::Escape);
            ensure!(s.editor.confirming_discard(), "the editor asks nothing");
            made(s);
            s.redraw()?;
            s.redraw()?;
            ensure!(s.selected.workspace_id().as_deref() == Some("delta") && s.focus_prompts.focus() == PaneFocus::Preview, "over the editor's question: {:?} shown, the keys in {:?}", s.selected.workspace_id(), s.focus_prompts.focus());
            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
            ensure!(s.editor.confirming_discard(), "the editor's question went with the switch");
            s.plain_key(event_loop, NamedKey::Escape);

            start(s, Mode::Projects)?;
            s.queue_key();
            s.redraw()?;
            ensure!(s.overview.queue_open(), "the Queue does not show: {:?}", s.status.text());
            listed(s);
            s.redraw()?;
            ensure!(s.overview.queue_open() && s.focus_prompts.focus() == PaneFocus::Preview, "the Queue open {}, the keys in {:?}", s.overview.queue_open(), s.focus_prompts.focus());
            // closed, it leaves the keys in the pane that had them before it
            s.close_queue();
            s.redraw()?;
            s.redraw()?;
            ensure!(!s.overview.queue_open() && s.focus_prompts.focus() == PaneFocus::NavTree, "the Queue closed, the keys in {:?}", s.focus_prompts.focus());
            Ok(())
        })
    }

    /// A chat's agent takes the keys only where the person left them: one who has moved them to another pane since the start was
    /// asked, before the answer or between it and the list, keeps them there, and the cursor goes to the chat's row all the same.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_started_chat_takes_no_keys_from_a_pane_the_person_moved_them_to(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, _made| {
            let row = |slug: &str| format!("projects:t/beacon#chats/host-a/%2Fprojects%2F{slug}");
            for (slug, before) in [("beacon-1", true), ("beacon-2", false)] {
                s.on_workspaces(A.to_string(), vec![session("alpha", None)]);
                s.placing_chat_out(event_loop)?;
                if before {
                    s.set_focus(PaneFocus::Repl);
                }
                s.placing_created(slug, false);
                s.redraw()?;
                s.set_focus(PaneFocus::Repl);
                s.redraw()?;
                s.placing_chat_listed(slug, "beacon");
                ensure!(s.projects_cursor() == row(slug) && s.focus_prompts.focus() == PaneFocus::Repl, "moved before the answer {before}: the cursor is on {}, the keys in {:?}", s.projects_cursor(), s.focus_prompts.focus());
            }
            // moved and brought back between the answer and the list: the person has the keys in the tree, and keeps them
            s.on_workspaces(A.to_string(), vec![session("alpha", None)]);
            s.placing_chat_out(event_loop)?;
            s.placing_created("beacon-3", false);
            for focus in [PaneFocus::Repl, PaneFocus::NavTree] {
                s.set_focus(focus);
                s.redraw()?;
            }
            s.placing_chat_listed("beacon-3", "beacon");
            ensure!(s.projects_cursor() == row("beacon-3") && s.focus_prompts.focus() == PaneFocus::NavTree, "moved and back: the cursor is on {}, the keys in {:?}", s.projects_cursor(), s.focus_prompts.focus());
            Ok(())
        })
    }

    /// The status line never goes on saying how to place a session that is held no more: a switch of the mode and the
    /// session leaving the lists say it was let go, and a drop says what was asked of which computer, which stays true when the
    /// connection ends before the answer.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_status_line_says_how_a_hold_ended(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let hold = |s: &mut State, id: &str| -> anyhow::Result<()> {
                s.enter_mode(Mode::Projects);
                s.set_focus(PaneFocus::NavTree);
                s.placing_open(&["projects:t/beacon", "projects:t/beacon#subprojects", "projects:t/beacon/cinder", UNDER_BEACON, "projects:sandbox", "projects:sandbox/host-a"]);
                s.overview_cursor(id)?;
                s.placing_key(event_loop);
                ensure!(s.projects.held().is_some() && s.status.text().contains("places it there"), "nothing was held: {:?}", s.status.text());
                Ok(())
            };
            let (alpha, bravo) = ("sessions:host-a:alpha-session", format!("{UNDER_BEACON}/host-b/ws-bravo-0000"));
            let says = |s: &State, when: &str, words: &str| -> anyhow::Result<()> {
                ensure!(s.projects.held().is_none() && s.status.text() == words, "{when}: the line says {:?}", s.status.text());
                Ok(())
            };
            hold(s, alpha)?;
            s.plain_key(event_loop, NamedKey::Escape);
            says(s, "Escape", "placing alpha · let go")?;
            hold(s, alpha)?;
            s.placing_type(event_loop, "s");
            says(s, "another mode", "placing alpha · let go")?;
            hold(s, &bravo)?;
            // a computer that is away still lists it, so it stays held, and is sent no place
            s.projects_connection(w, B, false)?;
            ensure!(s.projects.held().is_some() && s.status.text().contains("places it there"), "another computer's connection ended: {:?}", s.status.text());
            let _ = Self::projects_requests(&mut w.sent[1]);
            s.overview_cursor("projects:t/beacon")?;
            s.placing_key(event_loop);
            says(s, "a place with its computer away", "host-b is not connected")?;
            let sent = Self::projects_requests(&mut w.sent[1]);
            ensure!(!sent.iter().any(|r| matches!(r, OutgoingReq::WorkspacePlace { .. })), "host-b, away, was sent {sent:?}");
            s.projects_connection(w, B, true)?;
            s.projects.note_keeps(&B.to_string(), true);
            hold(s, alpha)?;
            s.on_workspaces(A.to_string(), vec![session("golf", None)]);
            // the shown session itself: the line says that it ended, and where the window went
            says(s, "off its list", "alpha has ended; bravo is shown now")?;
            s.on_workspaces(A.to_string(), vec![session("alpha", None)]);
            // the shown session's own computer: the line is the connection's, which carries what the line held
            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
            hold(s, alpha)?;
            s.projects_connection(w, A, false)?;
            ensure!(s.projects.held().is_some() && s.status.text().starts_with("disconnected") && s.status.text().contains("places it there"), "the shown session's computer: {:?}", s.status.text());
            s.plain_key(event_loop, NamedKey::Escape);
            says(s, "Escape with its computer away", "placing alpha · let go")?;
            s.projects_connection(w, A, true)?;
            s.projects.note_keeps(&A.to_string(), true);

            // the drops, before any answer, and the connection ending without one
            for (row, words) in [("projects:t/beacon", "asked host-b to place bravo in Beacon"), ("projects:sandbox", "asked host-b to take bravo out of its project")] {
                hold(s, &bravo)?;
                s.overview_cursor(row)?;
                s.placing_key(event_loop);
                says(s, row, words)?;
            }
            s.projects_connection(w, B, false)?;
            ensure!(s.status.text().ends_with("asked host-b to take bravo out of its project"), "no answer: the line says {:?}", s.status.text());
            Ok(())
        })
    }

    /// Projects mode is the window's and no session's: a session shown from it is shown in it, and once a key has left it no
    /// session visited in it brings it back. Each comes back in the mode it was in before.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn leaving_the_mode_by_its_key_leaves_it_for_every_session_visited_in_it(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, _made| {
            s.on_workspaces(A.to_string(), vec![session("alpha", None), session("delta", None)]);
            let show = |s: &mut State, host: &str, slug: &str| s.switch_to_workspace(host.to_string(), Some(slug.into()), None, false);
            // bravo's own mode is Modules
            s.enter_mode(Mode::Files);
            show(s, B, "bravo");
            s.enter_mode(Mode::Modules);
            show(s, A, "alpha");
            s.enter_mode(Mode::Projects);
            for (host, slug) in [(B, "bravo"), (A, "delta"), (A, "alpha"), (B, "bravo"), (A, "delta")] {
                show(s, host, slug);
                ensure!(s.nav.mode() == Mode::Projects, "a switch to {slug} left the mode for {:?}", s.nav.mode());
            }
            s.set_focus(PaneFocus::NavTree);
            s.placing_type(event_loop, "f");
            ensure!(s.nav.mode() == Mode::Files, "f did not leave the mode");
            let mut seen = Vec::new();
            for _ in 0..3 {
                send_key(s, event_loop, Key::Named(NamedKey::ArrowRight), Modifiers { shift: true, ..Modifiers::default() }, false);
                seen.push((s.selected.workspace_id().clone().unwrap_or_default(), s.nav.mode()));
            }
            seen.sort_by(|a, b| a.0.cmp(&b.0));
            let want = [("alpha", Mode::Files), ("bravo", Mode::Modules), ("delta", Mode::Files)].map(|(slug, mode)| (slug.to_string(), mode));
            ensure!(seen == want, "the cycle after the mode was left: {seen:?}");
            Ok(())
        })
    }

    /// A chat that cannot be attached is refused with the reason and gives no pane the keys, whether the key goes to it or a
    /// create has just made it: the shown session's agent pane would be the one to take them.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_chat_that_cannot_be_attached_gives_no_pane_the_keys(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, _made| {
            let chat = WorkspaceInfo { project_chat: true, session_name: String::new(), ..session("charlie", Some("beacon")) };
            s.on_workspaces(A.to_string(), vec![session("alpha", None), chat]);
            s.set_focus(PaneFocus::NavTree);
            let to_program = s.held_press.to_program;
            let stays = |s: &mut State, what: &str| -> anyhow::Result<()> {
                ensure!(s.status.text().contains("no attachment target") && s.selected.workspace_id().as_deref() == Some("alpha"), "{what}: it said {:?} and showed {:?}", s.status.text(), s.selected.workspace_id());
                ensure!(s.focus_prompts.focus() == PaneFocus::NavTree, "{what}: the keys went to {:?}", s.focus_prompts.focus());
                s.placing_type(event_loop, "x");
                ensure!(s.held_press.to_program == to_program, "{what}: a letter went to the shown session's program");
                Ok(())
            };
            s.overview_cursor("projects:t/beacon")?;
            s.chat_key(event_loop, false);
            stays(s, "the key")?;
            let info = WorkspaceCreatedInfo { workspace_id: "ws-echo-0000".into(), slug: "echo".into(), label: "echo".into(), project_root: "/home/u/echo".into(), session_name: String::new(), existed: false, reopened: None };
            s.on_workspace_created(A.to_string(), Ok(info));
            stays(s, "a create")
        })
    }

    /// The answer to the start question looks at the hub again: one that has gone since the key asked is sent nothing, and the
    /// line says why.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_start_questions_answer_is_not_sent_to_a_hub_that_has_gone(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor("projects:t/beacon")?;
            s.chat_key(event_loop, false);
            s.projects_connection(w, A, false)?;
            ensure!(matches!(s.focus_prompts.prompt(), Some(NavPrompt::StartChat { .. })), "the question went with the connection");
            s.plain_key(event_loop, NamedKey::Enter);
            let sent = Self::placing_creates(&mut w.sent[0]);
            ensure!(sent.is_empty() && s.status.text() == "the hub host-a is not connected", "it sent {sent:?} and said {:?}", s.status.text());
            Ok(())
        })
    }

    /// Escape with a session held lets it go and leaves the preview's selected text selected; the next Escape there takes the
    /// selection away.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn escape_with_a_session_held_leaves_the_previews_selection(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, _w, _made| {
            while s.layout_help.restore_available(PaneFocus::NavTree, s.layout_gates()) {
                s.plain_key(event_loop, NamedKey::Escape);
            }
            s.projects_follow_shown_session();
            s.preview_source.install("text/plain".into(), b"some text".to_vec(), Some("files:a.txt".into()), None, None);
            s.render_preview_source("text/plain", b"some text");
            s.redraw()?;
            s.placing_key(event_loop);
            ensure!(s.projects.held().is_some(), "nothing was held: {:?}", s.status.text());
            s.set_focus(PaneFocus::Preview);
            let rect = s.shaped.rect();
            let start = s.shaped.hit((rect.x, rect.y), false);
            s.shaped.press(start);
            s.shaped.extend_drag((rect.x + rect.w, rect.y + rect.h));
            s.shaped.release();
            ensure!(s.shaped.selected_text().is_some_and(|t| t.contains("some text")), "nothing was selected: {:?}", s.shaped.selected_text());
            s.plain_key(event_loop, NamedKey::Escape);
            ensure!(s.projects.held().is_none() && s.shaped.selected_text().is_some(), "the hold {:?}, the selection {:?}", s.projects.held(), s.shaped.selected_text());
            s.plain_key(event_loop, NamedKey::Escape);
            ensure!(s.shaped.selected_text().is_none(), "the next Escape kept the selection");
            Ok(())
        })
    }

    /// A place is not sent to a computer whose daemon's last hello, told since the session was held, keeps no projects: the key
    /// says so and the session is held no more.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_held_session_is_not_placed_by_a_daemon_that_has_come_to_keep_no_projects(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            s.set_focus(PaneFocus::NavTree);
            for row in ["projects:t/beacon", "projects:sandbox"] {
                s.projects.note_keeps(&A.to_string(), true);
                s.placing_open(&["projects:sandbox", "projects:sandbox/host-a"]);
                s.overview_cursor("sessions:host-a:alpha-session")?;
                s.placing_key(event_loop);
                ensure!(s.projects.held().is_some(), "nothing was held: {:?}", s.status.text());
                // the wiring's hello says it keeps none
                s.projects_connection(w, A, true)?;
                let _ = Self::projects_requests(&mut w.sent[0]);
                s.overview_cursor(row)?;
                s.placing_key(event_loop);
                let sent = Self::projects_requests(&mut w.sent[0]);
                ensure!(!sent.iter().any(|r| matches!(r, OutgoingReq::WorkspacePlace { .. })), "{row}: a place was sent: {sent:?}");
                ensure!(
                    s.projects.held().is_none() && s.status.text() == "host-a's daemon is older than this window and keeps no project for a session",
                    "{row}: the hold {:?}, said {:?}", s.projects.held(), s.status.text()
                );
            }
            Ok(())
        })
    }

    /// The overview does not come up over the agent pane a person types in when the shown session's row moves away beneath the
    /// cursor: another window places the session, the hub's first answer lists it under its project, its project leaves the
    /// hub's list and comes back. The keys stay in the agent pane, where the next letter goes.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_shown_sessions_row_moving_does_not_put_the_overview_over_its_agent_pane(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            // a text size at which the fixtures' small window has the columns for the preview and the agent pane side by side
            let scale = s.canvas.text_scale_mult();
            s.apply_text_scale(0.5);
            let result = (|| {
                let typing = |s: &mut State| -> anyhow::Result<()> {
                    s.projects_follow_shown_session();
                    s.set_focus(PaneFocus::Llm);
                    s.redraw()?;
                    ensure!(s.overview_cells().1 && !s.overview_shown(), "the agent pane is not beside the preview, or is covered already: {:?}", s.pane_rects.llm);
                    Ok(())
                };
                let kept = |s: &mut State, when: &str, from: &str| -> anyhow::Result<()> {
                    s.redraw()?;
                    s.redraw()?;
                    ensure!(!s.nav.tree().rows().iter().any(|r| r.node.id == from), "{when}: the row did not move, so nothing is tried");
                    ensure!(!s.overview_shown() && s.focus_prompts.focus() == PaneFocus::Llm, "{when}: the overview is over the agent pane, the cursor on {}, the keys in {:?}", s.projects_cursor(), s.focus_prompts.focus());
                    let to_program = s.held_press.to_program;
                    s.placing_type(event_loop, "x");
                    ensure!(s.held_press.to_program == to_program + 1, "{when}: the next letter did not go to the agent");
                    Ok(())
                };
                let placed = |s: &mut State| s.on_workspaces(A.to_string(), vec![session("alpha", Some("cinder"))]);

                typing(s)?;
                let from = s.projects_cursor();
                placed(s);
                kept(s, "another window placed it", &from)?;

                typing(s)?;
                let from = s.projects_cursor();
                let mut without = answer();
                without.revision = 10;
                for node in ["atlas", "beacon"] {
                    without.nodes.get_mut(node).unwrap().parts.clear();
                }
                without.nodes.remove("cinder");
                s.projects_told(w, A, SharedProjectsReply::Tree(without))?;
                kept(s, "its project left the list", &from)?;

                typing(s)?;
                let from = s.projects_cursor();
                s.projects_told(w, A, SharedProjectsReply::Tree(ProjectsRead { revision: 11, ..answer() }))?;
                kept(s, "its project came back", &from)?;

                // the hub's first answer, which comes after the person went to a session that is placed
                s.projects = Default::default();
                s.rebuild_projects_tree();
                typing(s)?;
                let from = s.projects_cursor();
                s.projects_told(w, A, SharedProjectsReply::Tree(answer()))?;
                kept(s, "the hub's first answer", &from)
            })();
            s.apply_text_scale(scale);
            result
        })
    }
}

/// The platform's primary modifier.
pub(super) fn primary() -> Modifiers {
    Modifiers { ctrl: !cfg!(target_os = "macos"), super_: cfg!(target_os = "macos"), ..Modifiers::default() }
}
