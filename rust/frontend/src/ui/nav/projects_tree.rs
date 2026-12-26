//! The Projects mode's glue: asking the hub for the project tree, installing the rows, expanding a row and the keys that
//! move over projects. What the hub said and the rows it makes are `projects.rs`'s.

use super::*;
use crate::net::transport::SharedProjectsReply;
use crate::ui::session::keys::session_enter_key;
use std::collections::HashSet;
use std::ops::ControlFlow;

impl State {
    /// An entry to the mode, by its key or a command: the overview may be made and may say its causes
    /// again, every computer's session list is asked for again, as entering Sessions asks it, the rows
    /// are made from what is held, and the hub is asked for the project tree.
    pub(in crate::ui) fn start_projects(&mut self) {
        self.projects.entered(self.focus_prompts.focus(), self.layout_help.drawer());
        self.overview.entered();
        for (host, _) in &self.conns {
            if let Err(e) = self.send_to(host, OutgoingReq::WorkspaceList) {
                tracing::warn!(target: "sot::ui::nav::projects", error = %e, %host, "drop workspace.list request; channel closed");
            }
        }
        self.rebuild_projects_tree();
        self.read_projects();
        self.read_unpreviewed_files();
    }

    /// The window key that goes into the mode and out of it (`projects.toggle`). In: as `p` does, the keys in the tree. Out: the
    /// shown session's own mode, which the mode keeps beneath it, and the keys in the pane that had them at the entry, where the
    /// layout still shows it. A question, a prompt or the folder picker left standing by a move of the focus takes the keys back
    /// first, since it is about the tree it stands under. An open Queue closes first.
    pub(in crate::ui) fn toggle_projects(&mut self) {
        self.close_queue();
        let mut to = PaneFocus::NavTree;
        if self.focus_prompts.prompt().is_some() || self.workspace_picker.is_some() {
            return self.set_focus(to);
        }
        if self.nav.mode() == Mode::Projects {
            let entry = self.projects.entry_pane(self.layout_help.drawer());
            if self.pane_laid_out(entry) {
                to = entry;
            }
            self.enter_mode(self.nav.session_mode());
        } else {
            self.enter_mode(Mode::Projects);
        }
        self.set_focus(to);
    }

    /// One `shared.projects` read to the hub, carrying the revision held, and never two out at once (`wants_read`). A declared
    /// hub this window does not dial is asked nothing: the root row says so. Nor is one whose connection is down, since its
    /// return reads.
    pub(in crate::ui) fn read_projects(&mut self) {
        let Ok(hub) = self.hub_host() else { return };
        if self.hosts.host_connected.get(&hub) != Some(&true) || !self.projects.wants_read(&hub) {
            return;
        }
        if let Err(e) = self.send_to(&hub, OutgoingReq::SharedProjects { after: self.projects.revision() }) {
            tracing::warn!(target: "sot::ui::nav::projects", error = %e, "drop shared.projects request; channel closed");
            let _ = self.projects.read_over(&hub);
        }
    }

    /// A computer's answer may be another than the one held: its connection came up (a read that a connection's end left
    /// unanswered gives no event), or its daemon told that what it answers changed (`shared.changed`). The tree is read again
    /// where that computer is the hub and the mode shows; entering the mode reads by itself.
    pub(in crate::ui) fn read_projects_of(&mut self, host: &HostKey) {
        if self.nav.mode() == Mode::Projects && self.hub_host().as_ref() == Ok(host) {
            self.read_projects();
        }
    }

    /// The hub's reply. Only the hub's answer is read; the rows are rebuilt when it changed them and the mode shows, and the
    /// tree is read once more where it was wanted while this read was out.
    pub(in crate::ui) fn on_shared_projects(&mut self, host: &HostKey, reply: SharedProjectsReply) {
        if self.hub_host().as_ref() != Ok(host) {
            return;
        }
        let again = self.projects.read_over(host);
        if self.projects.told(reply) {
            self.rebuild_projects_tree();
        }
        if again {
            self.read_projects_of(host);
        }
    }

    /// The active Projects tree made again from what the hub last said, the sessions each connected computer lists and
    /// what the person has open. Nothing when another mode shows: entering the mode makes the rows again. Where the shown
    /// session waited for a row and these rows list it, the cursor goes to it, and then the keys to its agent pane if they
    /// were asked for.
    pub(in crate::ui) fn rebuild_projects_tree(&mut self) {
        self.rebuild_projects_rows(&[], None);
        if !self.projects_waiting() {
            return;
        }
        if self.a_question_has_the_keys() {
            self.focus_prompts.wait_for_the_question(false);
        } else if self.projects_cursor_on_shown_session() && self.projects.end_wait() {
            self.reveal_shown_agent();
        }
    }

    /// The shown session is waiting for its row, and the cursor is where it was when the wait began: the person's move of it
    /// ends the wait, and their move of the keys its claim on them. Asked at each frame too, so a move there and back ends it.
    pub(in crate::ui) fn projects_waiting(&mut self) -> bool {
        let tree = self.nav.tree();
        let cursor = tree.rows().get(tree.selected()).map_or("", |r| r.node.id.as_str());
        self.projects.owes(cursor, self.focus_prompts.focus())
    }

    /// A question has the keys: a prompt on the status line, a question or a banner of the editor, a screen of the Chat drawer
    /// that takes every key, the open Queue. What a person types is its answer, so no session's pane takes the keys from it by
    /// itself. The question before a quit is none of these, since it has its answer whichever pane has the keys.
    pub(in crate::ui) fn a_question_has_the_keys(&self) -> bool {
        let context = self.help_context();
        (context.prompt && self.focus_prompts.quit_choice().is_none()) || context.confirmation != help::Confirmation::None || context.chat_picking || context.queue
    }

    /// Asked at each frame: the question that had the keys has gone, and what waited for that is done, the tree's cursor going to
    /// the shown session's row and the session's pane taking the keys, where the person has moved neither.
    pub(in crate::ui) fn after_a_question(&mut self) {
        if self.a_question_has_the_keys() {
            return;
        }
        let Some(waited) = self.focus_prompts.take_waiting() else { return };
        self.rebuild_projects_tree();
        if waited.keys && waited.focus == self.focus_prompts.focus() {
            self.reveal_shown_agent();
        }
    }

    /// The agent pane of the session just shown takes the keys: at once, or in this mode with the cursor's move to the
    /// session's row, so the keys are never in a pane the overview covers.
    pub(in crate::ui) fn give_shown_agent_the_keys(&mut self) {
        if self.nav.mode() != Mode::Projects || !self.projects.owe_keys(self.focus_prompts.focus()) {
            self.reveal_shown_agent();
        }
    }

    /// Which computer the tree is asked of, as the rows take its state.
    pub(super) fn projects_hub(&self) -> Hub {
        match self.hub_host() {
            Err(words) => Hub::Undialed(words),
            Ok(hub) if self.hosts.host_connected.get(&hub) != Some(&true) => Hub::Down(host_label(&self.hosts.declared_host, &hub).to_string()),
            Ok(_) => Hub::Up,
        }
    }

    /// The overview covers the agent pane, so the person does not see whose agent would get what they type. Not where that pane is
    /// about to take the keys: its session is the one just asked for.
    pub(in crate::ui) fn agent_out_of_sight(&self) -> bool {
        self.overview_wanted() && self.overview_cells().1 && !self.projects.keys_owed(&self.projects_cursor_id(), self.focus_prompts.focus())
    }

    fn projects_cursor_id(&self) -> String {
        let tree = self.nav.tree();
        tree.rows().get(tree.selected()).map(|r| r.node.id.clone()).unwrap_or_default()
    }

    /// `rebuild_projects_tree` with the rows `open_more` opened and the row `closed` closed, as a page's select asks.
    pub(super) fn rebuild_projects_rows(&mut self, open_more: &[String], closed: Option<&str>) {
        if self.nav.mode() != Mode::Projects {
            return;
        }
        let mut open: HashSet<String> = self.nav.tree().rows().iter().filter(|r| r.expanded).map(|r| r.node.id.clone()).collect();
        if self.nav.tree().rows().is_empty() {
            open.insert(projects::ROOT_ID.to_string());
        }
        open.extend(open_more.iter().cloned());
        if let Some(row) = closed {
            open.remove(row);
        }
        let hub = self.projects_hub();
        let computers = self.projects_computers();
        let unlisted = self.projects.listed_now(&computers);
        self.say_let_go(unlisted, ", no computer lists it now");
        let facts = self.hub_facts();
        self.projects.places().see(facts);
        self.projects.places().keep_open(self.nav.tree().rows(), &open);
        let cursor = self.projects_cursor_id();
        self.nav.install_projects(self.projects.rows(&hub, &open, computers.clone()));
        // A row showing collapsed keeps its collapse through an install, so each row a select opens is marked open in what
        // was installed and the rows made again, one level of the way at a time.
        while self.nav.mark_all_expanded(open_more) {
            self.nav.install_projects(self.projects.rows(&hub, &open, computers.clone()));
        }
        self.projects.cursor_carried(&cursor, self.projects_cursor_id());
        if let Some(n) = self.nav_cursor.take_initial_selection() {
            self.nav.select_clamped(n);
        }
        self.window.request_redraw();
    }

    /// The cursor on a selection's row, the way to it opened.
    pub(super) fn projects_open_to(&mut self, way: &Selection) {
        self.rebuild_projects_rows(&way.open, None);
        let _ = self.projects_cursor_on_row(&way.row);
    }

    /// A page's select (`projects_select`): an empty node puts the cursor on the root row; any other opens the way to the node's
    /// first path in the tree's order and sets its row open or closed, with the cursor on it. A node the held answer does not
    /// list moves nothing. Applied only in this mode, while the overview shows and not the Queue; the hub is read after it (rule 8).
    pub(in crate::ui) fn projects_select(&mut self, node: &str, open: bool) {
        if self.nav.mode() != Mode::Projects || !self.overview_shown() || self.overview.queue_open() {
            return;
        }
        if node.is_empty() {
            self.nav.select(0);
        } else {
            let Some(selection) = self.projects.select(node, open) else { return };
            self.rebuild_projects_rows(&selection.open, selection.closed.as_deref());
            let _ = self.projects_cursor_on_row(&selection.row);
        }
        self.read_projects();
        self.window.request_redraw();
    }

    /// In this mode the cursor goes to the first row, in the tree's order, of the session the window shows, under its project's
    /// `Chats` or in the Sandbox, with every row above it opened, so its panes show. Where the tree lists no row for the
    /// session the cursor stays, and goes to it at the first rebuild that lists it (`rebuild_projects_tree`), and while a question
    /// has the keys once that has gone, since the question is about the cursor's row. It also stays
    /// inside a place opened in that session, whose rows show the panes too.
    pub(in crate::ui) fn projects_follow_shown_session(&mut self) {
        if self.nav.mode() != Mode::Projects {
            return;
        }
        let question = self.a_question_has_the_keys();
        if self.cursor_in_shown_place() || (!question && self.projects_cursor_on_shown_session()) {
            self.projects.end_wait();
        } else {
            if question {
                self.focus_prompts.wait_for_the_question(false);
            }
            self.projects.owe(self.projects_cursor_id());
        }
    }

    /// The cursor on the shown session's first row, the way to it opened; false, and nothing moved, where no computer lists it.
    /// The row is found by what it is of (`is_shown_session`), never by its id.
    fn projects_cursor_on_shown_session(&mut self) -> bool {
        let Some(way) = self.projects.way_to(&self.projects_hub(), &self.projects_computers(), |node| self.is_shown_session(node)) else { return false };
        self.rebuild_projects_rows(&way, None);
        let rows = self.nav.tree().rows();
        let above = way.last().and_then(|id| rows.iter().position(|r| r.node.id == *id)).unwrap_or_default();
        let at = rows.iter().skip(above).position(|r| self.is_shown_session(&r.node));
        at.inspect(|&at| self.nav.select(above + at)).is_some()
    }

    /// The cursor on the row with this id, when the tree has one.
    pub(in crate::ui) fn projects_cursor_on_row(&mut self, id: &str) -> bool {
        let at = self.nav.tree().rows().iter().position(|r| r.node.id == id);
        at.inspect(|&at| self.nav.select(at)).is_some()
    }

    /// Each computer that has listed its sessions, as it last did where its connection is down, with its row as the Sessions tree draws it, its sessions' rows built
    /// as that tree builds them and its ended chats, in the computers' display order.
    pub(super) fn projects_computers(&self) -> Vec<Computer> {
        let (hub, now) = (self.hub_host().ok(), chrono::Local::now());
        self.ordered_hosts()
            .into_iter()
            .filter_map(|host| {
                let list = self.row_directory.rows(&host)?;
                let sessions: Vec<Listed> = list
                    .iter()
                    .flat_map(|w| session_rows(&host, std::slice::from_ref(w)).into_iter().map(|node| Listed { node, project: w.project.clone(), chat: w.project_chat }))
                    .collect();
                let mut row = self.session_host_node(&host);
                (row.id, row.kind) = (format!("{}/{}", projects::SANDBOX_ID, segment(&host)), "projects_computer".to_string());
                let name = host_label(&self.hosts.declared_host, &host).to_string();
                Some(Computer { hub: hub.as_ref() == Some(&host), ended: self.projects.ended_of(&host, &now), host, name, row, sessions })
            })
            .collect()
    }

    /// What the cursor's row says, whole, whatever the row is of: in this mode the overview stands where a long row would be
    /// drawn out, so a pane too narrow for the row shows it under the status (`ChromeView::cursor_row`).
    pub(in crate::ui) fn projects_cursor_row(&self) -> Option<String> {
        let tree = self.nav.tree();
        tree.rows().get(tree.selected()).filter(|_| self.nav.mode() == Mode::Projects).map(|row| row.node.label.clone())
    }

    /// Opens the cursored row of the Projects tree. A row that is open, or has nothing under it, declines.
    pub(in crate::ui) fn try_expand_projects_row(&mut self) -> bool {
        let Some(row) = self.nav.tree().rows().get(self.nav.tree().selected()) else { return false };
        if !row.node.has_children || row.expanded {
            return false;
        }
        // An opened place's row and a folder's beneath it are listed by the hub at each open.
        let listing = listed_as(&row.node).map(|(_, workspace_id, node_id)| (workspace_id.to_string(), node_id.to_string()));
        self.nav.mark_selected_expanded();
        if let Some((workspace_id, node_id)) = listing {
            self.ask_place_listing(workspace_id, node_id);
        }
        self.rebuild_projects_tree();
        true
    }

    /// Right on a row that is open goes in: the cursor takes its first row beneath. False where there is none.
    fn projects_go_in(&mut self) -> bool {
        let tree = self.nav.tree();
        let at = tree.selected();
        let inside = tree.rows().get(at).is_some_and(|row| row.expanded && tree.rows().get(at + 1).is_some_and(|next| next.depth > row.depth));
        if inside {
            self.nav.select(at + 1);
        }
        inside
    }

    /// Shift+ArrowLeft (`forward` false) and Shift+ArrowRight in the navigation pane in Projects mode: on a project's row, or
    /// a row inside a project, the cursor moves to the previous or next top-level project, and stays where there is none.
    /// True when the keys were taken so; false on every other row, where they are the session cycle.
    pub(in crate::ui) fn projects_cycle_key(&mut self, forward: bool) -> bool {
        if self.nav.mode() != Mode::Projects || self.focus_prompts.focus() != PaneFocus::NavTree || self.workspace_picker.is_some() {
            return false;
        }
        let Some(target) = project_step(self.nav.tree().rows(), self.nav.tree().selected(), forward) else { return false };
        if let Some(row) = target {
            self.nav.select(row);
        }
        self.window.request_redraw();
        true
    }
}

/// Enter and Right in the Projects tree. Enter on a session's row does what Enter does in Sessions mode, and on an ended chat's
/// opens it again; on any other row
/// Enter is Right, which opens a closed row and goes into an open one, and on a place not opened says which key opens it. Where
/// either has nothing to do the status line says so.
pub(in crate::ui) fn projects_enter_key(state: &mut State, is_enter: bool) -> ControlFlow<()> {
    let on_session = state.nav.tree().rows().get(state.nav.tree().selected()).is_some_and(|r| r.node.kind == "session");
    if on_session {
        if is_enter {
            return session_enter_key(state);
        }
        let enter = state.bindings.first_label(crate::ui::input::keybindings::Action::NavOpen);
        state.status.set(format!("{enter} shows this session"));
        return ControlFlow::Continue(());
    }
    if let Some((host, chat)) = state.cursored_ended_chat() {
        if is_enter {
            state.reopen_chat(host, chat);
        } else {
            state.status.set(format!("{} opens this chat again", state.bindings.first_label(crate::ui::input::keybindings::Action::NavOpen)));
        }
        return ControlFlow::Continue(());
    }
    if !state.try_expand_projects_row() && !state.say_how_a_place_opens() && !state.projects_go_in() {
        state.say_nothing_beneath();
    }
    ControlFlow::Continue(())
}

/// The mode's State fixtures: a `State` exists only inside a native window, so they run in the window_minimized target's
/// fixtures child (`ui/app/native_children.rs`).
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "projects_native_fixture_tests.rs"]
mod native_fixture_tests;

/// The overview beside the mode's tree, on the same wiring.
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "overview_native_fixture_tests.rs"]
mod overview_fixture_tests;

/// The overview and the panes it stands over, in a layout that has an agent pane.
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "overview_panes_native_fixture_tests.rs"]
mod overview_panes_fixture_tests;

/// The Queue's key, over any of those panes.
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "queue_native_fixture_tests.rs"]
mod queue_fixture_tests;

/// Sessions placed in projects, on the same wiring.
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "placing_native_fixture_tests.rs"]
mod placing_fixture_tests;

/// A project's chats, running and ended, on the same wiring.
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "chats_native_fixture_tests.rs"]
mod chats_fixture_tests;

/// The places of a project, on the overview's wiring.
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "places_native_fixture_tests.rs"]
mod places_fixture_tests;

/// The goals and tasks of a project, on the overview's wiring.
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "goals_native_fixture_tests.rs"]
mod goals_fixture_tests;
