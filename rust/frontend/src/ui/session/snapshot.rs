//! Per-row UI and REPL snapshots: what the window saves when it leaves a row and restores when it comes back.

use super::*;
use crate::ui::preview::source::InstalledPreviewSource;

/// One workspace's snapshot of the chrome's view state, captured on
/// workspace switch and restored when the user comes back. Goal: the
/// frame after a swap-in looks identical to the frame before the swap-
/// out, modulo events that have arrived in the interim.
///
/// Captures *everything* mode-bearing about the chrome EXCEPT the nav
/// tree: which mode it was rendering, the cached preview source (so the
/// rendered preview repaints without a backend round-trip), the
/// concept-annotation slot, drift badge bookkeeping, and the
/// Sessions-mode pane-capture dedup memo. The nav tree (cursor +
/// expanded folders + scroll) lives in `State.tree_store`, keyed by
/// (mode, scope) — see the tree-provenance redesign note on `mode`.
///
/// REPL pane state (scrollback / input / history) lives in a private
/// record in `ReplModel`, which routes replies for parked rows independently.
///
/// Held in `ParkedViews`, keyed by the row's `WsKey` (with `<default>`
/// for the daemon-default workspace).
#[derive(Clone)]
pub(in crate::ui) struct WorkspaceUiSnapshot {
    /// Last mode the workspace was rendering. Dropped-then-restored so a
    /// workspace left in Modules mode comes back in Modules mode, not
    /// forced into Files. Projects is the window's and is never here
    /// (`Navigation::session_mode`).
    ///
    /// NOTE (tree-provenance redesign): the nav TREE no longer travels in
    /// this snapshot. Trees live in `State.tree_store`, keyed by
    /// `(Mode, TreeScope)` — `switch_to_workspace` stashes/loads through
    /// the store, so a snapshot can never hand back another (workspace,
    /// mode)'s rows (the Codex R4 "laundered provenance" class is
    /// structurally gone, along with the `files_tree_workspace` stamp and
    /// `tree_scroll` that used to ride here).
    mode: Mode,
    /// Tmux session the BL pane was attached to (`sot-be-<slug>`).
    /// Restored via `attach_session_to_bl` on swap-in.
    bl_pane_target: Option<String>,
    /// The node id we most recently asked the backend to preview, so
    /// cursor follow can distinguish an answered target on restore.
    preview_node_id_fired: Option<String>,
    /// Whether the daemon refused that request, so the older bytes in `source` come back marked.
    preview_refused: bool,
    /// C2 pin-and-leave state for this workspace. `Some` if a node was
    /// pinned when the user swapped away; restored on swap-in so the
    /// preview stays parked on the same file across workspace switches.
    pinned_preview_node_id: Option<String>,
    /// The installed preview source the chrome rendered: bytes, the node
    /// their reply answered, their physical scale and the markdown origin
    /// (see `InstalledPreviewSource`). On swap-in it is restored whole and
    /// its bytes fed back through `render_preview_source` to rebuild the
    /// preview pane before any return check.
    source: InstalledPreviewSource,
    /// `(page, count)` of the bytes in `source` (`PageView`), `None` when unpaged: restored before the repaint, so
    /// the repaint picks the paged sampler and the page keys and title come back with the document.
    page: Option<(u32, u32)>,
    /// Terminally-failed figure URLs for the markdown doc in `source` —
    /// MUST travel with it (round-2 review finding: a provenance companion
    /// of the shown doc, not global state). Without snapshotting it, a
    /// workspace switch let workspace B's cursor-driven markdown reload
    /// clear workspace A's cached failures, switching back to A could
    /// refire A's already-failed figure, and B's surviving failures could
    /// wrongly collapse A's healthy one.
    figure_failed: std::collections::HashSet<String>,
    /// Concept-annotation backing data, including `synced_against`
    /// for the drift badge. The *shaped* MarkdownPreview is not in the
    /// snapshot (cosmic-text Buffer isn't Clone-able); the shaped body
    /// is cleared on swap-in and the cursor-tracking
    /// `maybe_fire_concept_read` re-shapes it on the next frame from
    /// the fresh wire reply. The brief no-concept frame is the cost.
    concept: Option<ConceptInfo>,
    /// Concept-write modal state (header / buffer / dirty flag /
    /// banners). Captured so swap-back returns the user to mid-edit
    /// without losing typed content. The shaped edit buffer is *not* in the
    /// snapshot — it gets re-shaped by `rebuild_edit_preview` from
    /// the edit on restore.
    edit_state: Option<EditState>,
    /// The row's drawing and drawing mode (the raster and the overlay are rebuilt on restore).
    ink: crate::ui::preview::image::ink::Drawing,
    /// The row's drawer whole: closed or its tenant (never Help, which is the window's) and whether it stands at full
    /// height. `LayoutHelp` owns the drawer; this is only what it was when the row was left.
    drawer: RowDrawer,
}

impl WorkspaceUiSnapshot {
    /// A kept default row's run ended: the parked view no longer names an attachment to restore.
    pub(in crate::ui) fn forget_attachment(&mut self) { self.bl_pane_target = None; }

    pub(in crate::ui) fn edit(&mut self) -> Option<&mut EditState> { self.edit_state.as_mut() }

    pub(in crate::ui) fn drawer(&self) -> RowDrawer { self.drawer }
}

impl State {
    /// Capture the chrome's current view state into the per-workspace
    /// snapshot map. Called immediately before changing
    /// `active_workspace_id` so the workspace we're leaving keeps every
    /// mode-bearing UI bit: nav tree + scroll + focus, preview source
    /// for repaint, concept slot, drift bookkeeping, pty target.
    pub(in crate::ui) fn snapshot_current_workspace_ui(&mut self) {
        let key = self.active_ws_key();
        self.parked_views.park(
            key,
            WorkspaceUiSnapshot {
                mode: self.nav.session_mode(),
                // (tree + scroll deliberately absent — they stash into
                // `tree_store` under their own key in switch_to_workspace.)
                // Host dropped — redundant with this snapshot's own WsKey
                // (the map's key), which is `active_host` by construction
                // at snapshot time.
                bl_pane_target: self.agent_pane.snapshot_target(),
                preview_node_id_fired: self.preview_requests.refetch_target().map(str::to_owned),
                preview_refused: self.preview_requests.fired_refused(),
                pinned_preview_node_id: self.nav_cursor.pinned().clone(),
                source: self.preview_source.clone(),
                page: self.pages.page(),
                figure_failed: self.figures.park_failed(),
                concept: self.concept.park(),
                edit_state: self.editor.park(),
                ink: self.ink.park(),
                drawer: self.layout_help.park_drawer(self.settings.resolve_preset(self.monitor_aspect), self.focus_beneath()),
            },
        );
    }

    /// If a snapshot exists for the workspace keyed by `key`, restore
    /// the chrome to it and return `true`. Caller skips the `tree.root`
    /// re-fetch in that case and the preview repaints from the cached
    /// source. Returns `false` if there's no prior state for this
    /// workspace — caller falls back to fetching fresh.
    pub(in crate::ui) fn restore_workspace_ui(&mut self, key: &WsKey, person_driven: bool) -> bool {
        let Some(snap) = self.parked_views.view(key).cloned() else {
            return false;
        };
        // The nav tree does NOT restore from this snapshot — it swaps
        // through `tree_store` in `switch_to_workspace` (this fn's only
        // caller), keyed by (restored mode, entering workspace). Restoring
        // it here from a per-workspace blob is exactly what used to hand
        // back a foreign tree (Codex R4). Only the mode is restored, so the
        // caller's post-restore key computation picks the right slot.
        self.nav.set_mode(snap.mode);
        // focus is global across workspaces — don't restore. The user
        // expects pane focus to follow their last interaction regardless
        // of which workspace is active.
        // Re-pair with `key`'s own host (ADR 0042 L2a) -- this snapshot
        // was captured while that host was active, so its bare session
        // name always belonged to it.
        self.agent_pane.restore_snapshot_target(key.0.clone(), snap.bl_pane_target);
        // A target its bytes never answered (the row was left before the reply, which the switch then dropped) is not
        // what the row shows: forgotten, so the cursor's follow asks for it again. A refused one keeps its mark.
        let answered = snap.preview_refused || snap.preview_node_id_fired.as_deref() == snap.source.node_id();
        self.preview_requests.restore_fired(snap.preview_node_id_fired.filter(|_| answered), snap.preview_refused);
        self.nav_cursor.restore_pin(snap.pinned_preview_node_id);
        // The shaped concept body gets re-shaped on the next frame by the
        // cursor-tracking concept.read path (memo cleared below). The
        // backing concept data is restored so the drift badge keeps
        // its synced_against until the fresh reply lands.
        self.concept.restore(snap.concept);
        self.preview_requests.reset_concept_follow();
        // Not snapshotted: while this workspace was parked the daemon sent no `preview.changed` for it, so a
        // cached hash may be of bytes since edited. Each file parses again at its next view.
        self.drift.clear();
        // Restore the edit modal — including dirty/discard/stale
        // banners — and re-shape its preview from the buffer.
        self.editor.restore(snap.edit_state);
        self.rebuild_edit_preview();
        self.ink.restore(snap.ink);
        self.pdf_select.forget();
        self.enter_row_drawer(snap.drawer, person_driven);
        // Clear the stale Quads then repaint from the cached source.
        // render_preview_source rebuilds the shaped text/png/svg for the
        // restored mime; the switch emptied the text pane before this
        // restore, so a row with nothing installed shows none.
        self.raster.hide();
        // The installed source travels whole: restored BEFORE
        // render_preview_source so the repaint (and any scalebar drawn on
        // it) uses THIS workspace's calibration (ADR 0034), `o`/`W`/`O`
        // route against this workspace's file, and the markdown branch
        // resolves relative `![](url)`s against this workspace's document —
        // never whatever the departing workspace left in place. Its
        // figure_failed is restored first too, since that branch reads it
        // (via figure_already_handled).
        self.preview_source = snap.source.clone().renewed();
        // The page of those bytes, never the departed row's: before the repaint, which picks its sampler from it.
        self.pages.set_page(snap.page);
        self.figures.restore_failed(snap.figure_failed.clone());
        if let Some((mime, bytes)) = self.preview_source.source_copy() {
            self.render_preview_source(&mime, &bytes);
        }
        // NOTE: no foreign-provenance corrective reload here or anywhere —
        // the class is retired. The caller swaps the tree in from the store
        // by (mode, workspace) key after this returns; a slot can only ever
        // hold its own key's tree.
        self.window.request_redraw();
        true
    }

    /// Show the entered row's drawer, with the focus and Monitor effects a toggle has. Beneath the open Queue, which stays, the
    /// focus that moves is the one it gives back.
    pub(in crate::ui) fn enter_row_drawer(&mut self, drawer: RowDrawer, person_driven: bool) {
        let base = self.settings.resolve_preset(self.monitor_aspect);
        let mut effect = self.layout_help.enter_row_drawer(drawer, self.focus_beneath(), base, person_driven);
        if self.overview.queue_open() {
            if let Some(pane) = effect.focus.take() { self.overview.queue_gives_back_to(pane); }
        }
        effect.apply(self, None);
    }

    /// Capture the current REPL pane state into the per-workspace
    /// snapshot map. Called from `switch_to_workspace` alongside
    /// `snapshot_current_workspace_ui` so leaving a workspace mid-eval
    /// (or mid-typing) survives the round trip.
    pub(in crate::ui) fn snapshot_current_workspace_repl(&mut self) {
        let key = self.active_ws_key();
        self.repl_model.capture_row(key);
    }

    /// Restore REPL state from a per-workspace snapshot. Returns true
    /// if a snapshot was found; otherwise resets to a clean REPL.
    pub(in crate::ui) fn restore_workspace_repl(&mut self, key: &WsKey) -> bool {
        let (found, effects) = self.repl_model.restore_row(key);
        self.apply_repl_effects(effects);
        found
    }
}

#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;
