//! The Projects mode's glue: asking the hub for the project tree, installing the rows, expanding a row and the keys that
//! move over projects. What the hub said and the rows it makes are `projects.rs`'s.

use super::*;
use crate::net::transport::SharedProjectsReply;
use std::collections::HashSet;

impl State {
    /// Enters the mode's view: every computer's session list is asked for again, as entering Sessions asks it, the rows
    /// are made from what is held, and the hub is asked for the project tree.
    pub(in crate::ui) fn start_projects(&mut self) {
        for (host, _) in &self.conns {
            if let Err(e) = self.send_to(host, OutgoingReq::WorkspaceList) {
                tracing::warn!(target: "sot::ui::nav::projects", error = %e, %host, "drop workspace.list request — channel closed");
            }
        }
        self.rebuild_projects_tree();
        self.read_projects();
    }

    /// One `shared.projects` read to the hub, carrying the revision held. A declared hub this window does not dial is
    /// asked nothing: the root row says so.
    fn read_projects(&self) {
        let Ok(hub) = self.hub_host() else { return };
        if let Err(e) = self.send_to(&hub, OutgoingReq::SharedProjects { after: self.projects.revision() }) {
            tracing::warn!(target: "sot::ui::nav::projects", error = %e, "drop shared.projects request — channel closed");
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
        if self.nav.mode() != Mode::Projects {
            return;
        }
        let mut open: HashSet<String> = self.nav.tree().rows().iter().filter(|r| r.expanded).map(|r| r.node.id.clone()).collect();
        if self.nav.tree().rows().is_empty() {
            open.insert(projects::ROOT_ID.to_string());
        }
        let hub = self.hub_host();
        let rows = self.projects.rows(hub.as_ref().err().map(String::as_str), &open, self.sandbox_sessions());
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
