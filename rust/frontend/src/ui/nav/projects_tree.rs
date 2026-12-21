//! The Projects mode's glue: asking the hub for the project tree, installing the rows, expanding a row and the keys that
//! move over projects. What the hub said and the rows it makes are `projects.rs`'s.

use super::*;
use std::collections::HashSet;

impl State {
    /// Enters the mode's view: every computer's session list is asked for again, as entering Sessions asks it, and the rows
    /// are made from what is held.
    pub(in crate::ui) fn start_projects(&mut self) {
        for (host, _) in &self.conns {
            if let Err(e) = self.send_to(host, OutgoingReq::WorkspaceList) {
                tracing::warn!(target: "sot::ui::nav::projects", error = %e, %host, "drop workspace.list request — channel closed");
            }
        }
        self.rebuild_projects_tree();
    }

    /// The active Projects tree made again from what the hub last said, the sessions each connected computer lists and
    /// what the person has open. Nothing when another mode shows: entering the mode makes the rows again.
    pub(in crate::ui) fn rebuild_projects_tree(&mut self) {
        if self.nav.mode() != Mode::Projects {
            return;
        }
        let mut open: HashSet<String> = self.nav.tree().rows().iter().filter(|r| r.expanded).map(|r| r.node.id.clone()).collect();
        if self.nav.tree().rows().is_empty() {
            open.insert(projects::ROOT_ID.to_string());
        }
        let rows = self.projects.rows(None, &open, self.sandbox_sessions());
        self.nav.install_projects(rows);
        if let Some(n) = self.nav_cursor.take_initial_selection() {
            self.nav.select_clamped(n);
        }
        self.window.request_redraw();
    }

    /// The Sandbox's rows: every session of every connected computer, built as the Sessions tree builds them, in the
    /// computers' display order. No session belongs to a project yet, so every session is here.
    fn sandbox_sessions(&self) -> Vec<TreeNode> {
        self.ordered_hosts()
            .into_iter()
            .filter(|host| self.hosts.host_connected.get(host).copied().unwrap_or(false))
            .filter_map(|host| self.row_directory.rows(&host).map(|list| session_rows(&host, list)))
            .flatten()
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
}
