//! Refreshes of the Files tree's directory listings: the hidden-files toggle and the watcher and restore re-lists.

use super::*;
/// Every expanded `files:` directory row (root included) — the listings a
/// restored parked Files tree must re-fetch on entry. A parked tree learns
/// nothing while parked: watcher refreshes touch only the ACTIVE tree
/// (`refresh_tree_dir_if_expanded`), and the daemon fans `preview.changed`
/// out only to connections whose active view is that workspace, so a file
/// created in a workspace the user isn't looking at is absent from its
/// parked tree on return. Collapsed dirs are left alone: a background
/// refresh must not reopen what the user closed (`apply_children` drops a
/// collapsed parent's reply anyway).
fn expanded_files_dirs(rows: &[TreeRow]) -> Vec<String> {
    rows.iter()
        .filter(|r| r.expanded && r.node.id.starts_with("files:"))
        .map(|r| r.node.id.clone())
        .collect()
}

impl State {
    /// Asks for the root of the shown session's Files tree, whose reply installs it or parks it; false when it could not be sent.
    pub(in crate::ui) fn ask_files_root(&self, why: &str) -> bool {
        tracing::info!("tree.root requested: {why}");
        let asked = self.send(OutgoingReq::TreeRoot { mode: "files".to_string(), workspace_id: self.selected.workspace_id().clone() });
        if let Err(e) = &asked {
            tracing::warn!(error = %e, "drop tree.root ({why}): channel closed");
        }
        asked.is_ok()
    }

    /// Projects mode shows no Files tree, so a session that has previewed nothing yet has its own read here, beneath the mode: the
    /// settled frame then previews the row it opens on, as in Files mode (`maybe_fire_preview`).
    pub(in crate::ui) fn read_unpreviewed_files(&self) {
        if self.nav.mode() == Mode::Projects && self.preview_requests.refetch_target().is_none() && self.nav.files_beneath_projects(&self.active_ws_key()).is_none() {
            self.ask_files_root("a session with no preview, in Projects mode");
        }
    }

    /// Toggle the backend's Files-mode "show hidden files" flag for the active
    /// workspace (the `.` keybind → `nav.toggle_hidden`), then re-fetch the
    /// files tree root so the change is visible now. The two requests ride the
    /// same ordered connection, so the backend flips the flag before it serves
    /// the tree.root. Gated to nav focus + Files mode at the call site; the
    /// tree.root reply is dropped in non-Files modes anyway. Toggling collapses
    /// the tree to its root — deeper dirs pick up the new visibility on their
    /// next expand (tree.children reads the same flag).
    pub(in crate::ui) fn toggle_hidden_files(&mut self) {
        if let Err(e) = self.send(OutgoingReq::ToggleHidden {
            workspace_id: self.selected.workspace_id().clone(),
        }) {
            tracing::warn!(error = %e, "drop nav.toggle_hidden — channel closed");
            return;
        }
        if matches!(self.nav.mode(), Mode::Files) {
            if self.ask_files_root("toggle_hidden refresh") {
                // The visible rows now show the WRONG visibility — the
                // backend flag already flipped. Clear the view so every
                // in-flight path self-corrects (codex r4): stay in Files →
                // the reply set_roots the active view as before; switch
                // modes before the reply → an EMPTY view parks, so the
                // reply is accepted by the empty-only park instead of
                // dropped, and a return-to-Files before it lands refetches
                // via the empty-slot loader gate. Without this, a populated
                // parked slot dropped the reply and the stale visibility
                // stuck until a manual reload.
                self.nav.clear_active();
            }
        }
    }

    /// Live-refresh one directory's listing in the Files nav tree by re-fetching
    /// its `tree.children` (the reply runs `apply_children`, which *replaces*
    /// that dir's rows). Used by the file-watcher (`preview.changed`) path so a
    /// create/remove on disk shows up without a manual re-nav — mirrors the
    /// post-create/post-delete refresh the Ctrl+N / Ctrl+D flows already do.
    ///
    /// Guarded so a watcher event never *surprise-expands* a folder: only fires
    /// when `dir_id` is an already-expanded row in the current Files tree. A
    /// no-op outside Files mode, or when the dir isn't shown (collapsed / not
    /// expanded / a different workspace's path), in which case the reply's
    /// `apply_children` would ignore the unknown parent anyway.
    pub(in crate::ui) fn refresh_tree_dir_if_expanded(&mut self, dir_id: &str) {
        if self.nav.mode() != Mode::Files {
            return;
        }
        let shown_expanded = self
            .nav.tree()
            .rows()
            .iter()
            .any(|r| r.node.id == dir_id && r.expanded);
        if !shown_expanded {
            return;
        }
        if let Err(e) = self.send(crate::net::transport::OutgoingReq::TreeChildren {
            parent_id: dir_id.to_string(),
            workspace_id: self.selected.workspace_id().clone(),
        }) {
            tracing::warn!(error = %e, %dir_id, "drop tree.children (watcher refresh)");
        }
    }

    /// Re-list every expanded dir of a restored parked Files tree (see
    /// `expanded_files_dirs`). Fired on BOTH entries to a parked Files view —
    /// mode return (`enter_mode`) and workspace return
    /// (`switch_to_workspace`) — since either way the view comes back
    /// exactly as it was parked, having heard no watcher event meanwhile
    /// (the parked view used to come back stale and stay stale: 2026-08-17
    /// report for the mode case, 2026-09-14 for the workspace case). Lossless
    /// since `apply_children` became a MERGE: expanded subtrees and a nested
    /// cursor survive, rows re-anchor by node id, so a preview of a file
    /// created while the tree was parked keeps a row to sit on.
    pub(in crate::ui) fn refresh_restored_files_tree(&mut self) {
        for dir_id in expanded_files_dirs(&self.nav.tree().rows()) {
            if let Err(e) = self.send(crate::net::transport::OutgoingReq::TreeChildren {
                parent_id: dir_id.clone(),
                workspace_id: self.selected.workspace_id().clone(),
            }) {
                tracing::warn!(error = %e, %dir_id, "drop tree.children (restored-tree refresh)");
            }
        }
    }
}

#[cfg(test)]
#[path = "listing_tests.rs"]
mod tests;
