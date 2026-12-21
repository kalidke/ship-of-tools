//! The Projects mode's glue: asking the hub for the project tree, installing the rows, expanding a row and the keys that
//! move over projects. What the hub said and the rows it makes are `projects.rs`'s.

use super::*;
use crate::net::transport::SharedProjectsReply;
use crate::ui::session::keys::session_enter_key;
use std::collections::HashSet;
use std::ops::ControlFlow;

impl State {
    /// An entry to the mode, by its key or by a switch to a session left in it: the overview may be made and may say its causes
    /// again, every computer's session list is asked for again, as entering Sessions asks it, the rows
    /// are made from what is held, and the hub is asked for the project tree.
    pub(in crate::ui) fn start_projects(&mut self) {
        self.overview.entered();
        for (host, _) in &self.conns {
            if let Err(e) = self.send_to(host, OutgoingReq::WorkspaceList) {
                tracing::warn!(target: "sot::ui::nav::projects", error = %e, %host, "drop workspace.list request; channel closed");
            }
        }
        self.rebuild_projects_tree();
        self.read_projects();
    }

    /// One `shared.projects` read to the hub, carrying the revision held. A declared hub this window does not dial is
    /// asked nothing: the root row says so.
    pub(in crate::ui) fn read_projects(&self) {
        let Ok(hub) = self.hub_host() else { return };
        if let Err(e) = self.send_to(&hub, OutgoingReq::SharedProjects { after: self.projects.revision() }) {
            tracing::warn!(target: "sot::ui::nav::projects", error = %e, "drop shared.projects request; channel closed");
        }
    }

    /// A computer's connection came up while the mode shows (its sessions are listed by `drain_events`' rebuild): a read
    /// that a connection's end left unanswered gives no event, so the hub is asked again when it is the one that connected.
    pub(in crate::ui) fn projects_connected(&self, host: &HostKey) {
        if self.nav.mode() == Mode::Projects && self.hub_host().as_ref() == Ok(host) {
            self.read_projects();
        }
    }

    /// The hub's reply. Only the hub's answer is read; the rows are rebuilt when it changed them and the mode shows.
    pub(in crate::ui) fn on_shared_projects(&mut self, host: &HostKey, reply: SharedProjectsReply) {
        if self.hub_host().as_ref() != Ok(host) {
            return;
        }
        if self.projects.told(reply) {
            self.rebuild_projects_tree();
        }
    }

    /// The active Projects tree made again from what the hub last said, the sessions each connected computer lists and
    /// what the person has open. Nothing when another mode shows: entering the mode makes the rows again.
    pub(in crate::ui) fn rebuild_projects_tree(&mut self) {
        self.rebuild_projects_rows(&[], None);
    }

    /// `rebuild_projects_tree` with the rows `open_more` opened and the row `closed` closed, as a page's select asks.
    fn rebuild_projects_rows(&mut self, open_more: &[String], closed: Option<&str>) {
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
        let hub = match self.hub_host() {
            Err(words) => Hub::Undialed(words),
            Ok(hub) if self.hosts.host_connected.get(&hub) != Some(&true) => Hub::Down(host_label(&self.hosts.declared_host, &hub).to_string()),
            Ok(_) => Hub::Up,
        };
        let sandbox = self.sandbox_sessions();
        self.nav.install_projects(self.projects.rows(&hub, &open, sandbox.clone()));
        // A row showing collapsed keeps its collapse through an install, so each row a select opens is marked open in what
        // was installed and the rows made again, one level of the way at a time.
        while self.nav.mark_all_expanded(open_more) {
            self.nav.install_projects(self.projects.rows(&hub, &open, sandbox.clone()));
        }
        if let Some(n) = self.nav_cursor.take_initial_selection() {
            self.nav.select_clamped(n);
        }
        self.window.request_redraw();
    }

    /// A page's select (`projects_select`): an empty node puts the cursor on the root row; any other opens the way to the node's
    /// first path in the tree's order and sets its row open or closed, with the cursor on it. A node the held answer does not
    /// list moves nothing. Applied only in this mode, while the overview shows; the hub is read after it (rule 8).
    pub(in crate::ui) fn projects_select(&mut self, node: &str, open: bool) {
        if self.nav.mode() != Mode::Projects || !self.overview_shown() {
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

    /// In this mode the cursor goes to the row of the session the window shows, in the Sandbox, which opens (with the root
    /// above it and the computer's row beneath it), so its panes show. Where the tree lists no row for the session the cursor stays.
    pub(in crate::ui) fn projects_follow_shown_session(&mut self) {
        if self.nav.mode() != Mode::Projects {
            return;
        }
        let found = self.sandbox_sessions().into_iter().find_map(|computer| {
            let session = computer.sessions.iter().find(|node| self.is_shown_session(node))?;
            Some((computer.row.id.clone(), session.id.clone()))
        });
        let Some((computer, session)) = found else { return };
        self.rebuild_projects_rows(&[projects::ROOT_ID.to_string(), projects::SANDBOX_ID.to_string(), computer], None);
        self.projects_cursor_on_row(&session);
    }

    /// The cursor on the row with this id, when the tree has one.
    pub(in crate::ui) fn projects_cursor_on_row(&mut self, id: &str) -> bool {
        let at = self.nav.tree().rows().iter().position(|r| r.node.id == id);
        at.inspect(|&at| self.nav.select(at)).is_some()
    }

    /// The Sandbox's computers: each connected computer that lists a session, with its row as the Sessions tree draws it
    /// and its sessions' rows built as that tree builds them, in the computers' display order. No session belongs to a
    /// project yet, so every session is here.
    fn sandbox_sessions(&self) -> Vec<Computer> {
        self.ordered_hosts()
            .into_iter()
            .filter(|host| self.hosts.host_connected.get(host).copied().unwrap_or(false))
            .filter_map(|host| {
                let sessions = session_rows(&host, self.row_directory.rows(&host)?);
                let mut row = self.session_host_node(&host);
                (row.id, row.kind) = (format!("{}/{}", projects::SANDBOX_ID, segment(&host)), "projects_computer".to_string());
                (!sessions.is_empty()).then_some(Computer { row, sessions })
            })
            .collect()
    }

    /// Opens the cursored row of the Projects tree. A row that is open, or has nothing under it, declines.
    pub(in crate::ui) fn try_expand_projects_row(&mut self) -> bool {
        let Some(row) = self.nav.tree().rows().get(self.nav.tree().selected()) else { return false };
        if !row.node.has_children || row.expanded {
            return false;
        }
        self.nav.mark_selected_expanded();
        self.rebuild_projects_tree();
        true
    }

    /// Right on a row that is open goes in: the cursor takes its first row beneath.
    fn projects_go_in(&mut self) {
        let tree = self.nav.tree();
        let at = tree.selected();
        let Some(row) = tree.rows().get(at) else { return };
        if row.expanded && tree.rows().get(at + 1).is_some_and(|next| next.depth > row.depth) {
            self.nav.select(at + 1);
        }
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

/// Enter and Right in the Projects tree. Enter on a session's row does what Enter does in Sessions mode; on any other row
/// Enter is Right, which opens a closed row and goes into an open one.
pub(in crate::ui) fn projects_enter_key(state: &mut State, is_enter: bool) -> ControlFlow<()> {
    let on_session = state.nav.tree().rows().get(state.nav.tree().selected()).is_some_and(|r| r.node.kind == "session");
    if on_session {
        return if is_enter { session_enter_key(state) } else { ControlFlow::Continue(()) };
    }
    if !state.try_expand_projects_row() {
        state.projects_go_in();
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
