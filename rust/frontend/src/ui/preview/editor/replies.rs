//! Editor replies: file.read opens the editor on a file; file.write reports the save, the conflict
//! or the failure.

use crate::ui::*;
use super::state::FileReadOutcome;

impl State {
    pub(crate) fn on_file_read(
        &mut self,
        node_id: String,
        exists: bool,
        content: String,
        version: String,
    ) {
        // Edit-enter (or stale-reload) for a general file: when this
        // reply matches the pending request and the file exists, open
        // the editor on it (replacing any prior edit — that's
        // how `r` reload-discards). Non-pending replies are ignored.
        match self.editor.open_file(&node_id, exists, content, version) {
            FileReadOutcome::Opened => {
                self.rebuild_edit_preview();
                tracing::info!(%node_id, "entered file edit mode");
            }
            FileReadOutcome::Missing => {
                tracing::warn!(%node_id, "file.read: not found — not entering edit");
            }
            FileReadOutcome::Unasked => {
                tracing::debug!(%node_id, exists, "file.read reply (no pending edit)");
            }
        }
    }

    /// The edit a save's answer settles: the one of `target` in the session that asked, on screen or parked with its row,
    /// and that session's name where it is no longer the one shown. None where the edit was left.
    pub(in crate::ui) fn edit_that_asked(&mut self, host: HostKey, workspace_id: Option<&str>, target: &str) -> Option<(&mut EditState, Option<String>)> {
        let row = self.row_directory.resolve(&host, workspace_id.unwrap_or("")).ok();
        let key = row.as_ref().map_or_else(|| (host, self.reply_ws_key(workspace_id)), |row| row.view_key().clone());
        let (edit, left) = if key == self.active_ws_key() {
            (self.editor.edit(), None)
        } else {
            let left = row.map_or_else(|| key.1.clone(), |row| row.row_key().1.clone());
            (self.parked_views.edit(&key), Some(left))
        };
        edit.filter(|edit| edit.target() == target).map(|edit| (edit, left))
    }

    pub(crate) fn on_file_write_done(
        &mut self,
        host: HostKey,
        workspace_id: Option<String>,
        node_id: String,
        content: String,
        result: crate::net::transport::FileWriteResult,
    ) {
        let asked = self.edit_that_asked(host, workspace_id.as_deref(), &node_id);
        // The status line's words name the session where the person has left it.
        let left = |left: Option<String>| left.map_or(String::new(), |name| format!(" · in session {name}"));
        match result {
            crate::net::transport::FileWriteResult::Ok { path, version } => {
                tracing::info!(%node_id, %path, %version, "file.write ok");
                if let Some((edit, from)) = asked {
                    // The text that was sent is the baseline, and
                    // the new version makes the next save's
                    // conflict check current.
                    edit.saved(content, Some(version));
                    // The footer says clean now.
                    self.reshape_edit_if_owed();
                    // Surface the save (peer report 2026-08-19):
                    // this arm used to set no status and request
                    // no redraw, so an active-edit save was
                    // SILENT — and the snapped dirty baseline
                    // didn't repaint until some other event came
                    // along. Same toast shape as the create path.
                    let name = node_id
                        .rsplit(['/', ':'])
                        .next()
                        .unwrap_or(node_id.as_str());
                    self.status.set(format!("saved · {name}{}", left(from)));
                    self.window.request_redraw();
                }
                // Ctrl+N new-file round-trip: does nothing unless
                // `node_id` is the pending create.
                self.finish_pending_create(&node_id, CreateOutcome::Ok);
            }
            crate::net::transport::FileWriteResult::Conflict {
                current_version, ..
            } => {
                tracing::warn!(%node_id, %current_version, "file.write refused: conflict");
                if let Some((edit, from)) = asked {
                    edit.refused_as_stale();
                    self.reshape_edit_if_owed();
                    // The banner lives in the rebuilt preview, but
                    // nothing here scheduled a paint for it — pair
                    // it with a status line and an explicit redraw
                    // so the refusal is visible immediately.
                    self.status.set(format!("save refused · file changed on disk (reload to update){}", left(from)));
                    self.window.request_redraw();
                }
                // A conflicting write means the name collided on
                // disk (a file the tree didn't list yet) when
                // this was a Ctrl+N create.
                self.finish_pending_create(&node_id, CreateOutcome::AlreadyExists);
            }
            crate::net::transport::FileWriteResult::Error { code, message } => {
                tracing::error!(%node_id, %code, %message, "file.write failed");
                if let Some((_, from)) = asked {
                    // A FAILED save of the user's live edit was
                    // completely silent outside the log — the
                    // most dangerous of the three outcomes (the
                    // user walks away believing it saved). The
                    // edit buffer stays as-is so nothing is lost;
                    // say so.
                    self.status.set(format!("SAVE FAILED · {message} (edit kept in buffer){}", left(from)));
                    self.window.request_redraw();
                }
                self.finish_pending_create(&node_id, CreateOutcome::Error(&message));
            }
        }
    }
}
