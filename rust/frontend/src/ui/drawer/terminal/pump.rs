//! The Terminal drawer's frame work: lazy spawn and pump of the shell before the draw, and the pty resize after it;
//! and the scrollback ring's step.

use crate::ui::*;

/// A person's scroll of the Terminal drawer's local ring, asked as every scroll is; the wheel and the page keys share it.
pub(in crate::ui) fn scroll_drawer_ring(state: &mut State, delta: i32) {
    let (now, length) = state.scroll_ask();
    state.term_drawer.scroll(delta, now, length);
}

impl State {
    /// A person opened the drawer: an ended shell gives way to a new one, and words that still say it has ended go with it.
    pub(in crate::ui) fn terminal_drawer_opened(&mut self) {
        if self.term_drawer.opened() && self.status.text() == self.shell_ended() {
            self.status.clear();
            self.rebuild_connection_status();
        }
    }

    /// Where a new shell starts: the project folder of the session shown, when that session is this computer's; the spawn
    /// itself takes the home folder for none, and for one that is not there. A far session's folder is never looked for
    /// here, where one of the same name could be another's.
    fn terminal_folder(&self) -> Option<std::path::PathBuf> {
        let host = self.selected.host();
        if !matches!(self.hosts.host_resolved_dial.get(host), Some(ResolvedDial::Local)) { return None; }
        let slug = self.selected.workspace_id().as_deref();
        let row = self.row_directory.rows(host)?.iter().find(|row| slug.map_or(row.is_default, |slug| row.slug == slug))?;
        (!row.is_inert_anchor()).then(|| std::path::PathBuf::from(&row.project_root))
    }

    /// The status line's words for a shell that has ended, with the drawer's own key.
    fn shell_ended(&self) -> String {
        format!("the terminal's shell has ended · close and reopen the drawer ({}) for a new one", self.bindings.first_label(Action::ToggleTerminalDrawer))
    }

    pub(in crate::ui) fn pump_drawer_terminals(&mut self) {
        // Local terminal drawer (G2/G3): lazily spawn the OS shell when
        // the Terminal drawer is shown and holds none, then drain any pending
        // output into its parser before we borrow its screen for the draw.
        // All mutation happens here, before the `self.terminal.draw`
        // borrow and the immutable terminal screen borrow below.
        if self.layout_help.drawer() == DrawerContent::Terminal {
            if !self.term_drawer.is_spawned() {
                let shell = crate::ui::drawer::terminal::pty::resolve_shell(self.settings.terminal_shell.as_deref());
                let wake = self.wake.clone();
                match self.term_drawer.spawn(&shell, self.terminal_folder().as_deref(), Box::new(move || wake.wake())) {
                    Ok(()) => {
                        tracing::info!(program = %shell.program, "local terminal spawned");
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "failed to spawn local terminal");
                        self.status.set(format!("terminal spawn failed: {e}"));
                        // Fall back to closing the drawer so the user isn't
                        // staring at an empty pane with no explanation.
                        self.layout_help.terminal_spawn_failed();
                    }
                }
            }
            // The one thing the drawer says of its shell. A shell that has printed nothing yet is not wrong, so an empty
            // screen says nothing. Under the open Queue the shell goes on, and what it says waits for the drawer.
            let ended = self.term_drawer.pump();
            if self.drawer_drawn() != DrawerContent::Terminal {
                self.term_drawer.hidden();
            } else if ended {
                self.status.set(self.shell_ended());
            }
        } else {
            self.term_drawer.hidden();
        }
        // After the pump, shown or not, so a scroll left over a closed drawer still comes to rest.
        if self.term_drawer.spend_scroll(std::time::Instant::now()) {
            self.pacer.mark_dirty();
        }
    }

    pub(in crate::ui) fn sync_terminal_drawer_size(&mut self, term_size_observed: (u16, u16)) {
        // Resize the local terminal's PTY to the drawer rect once it's
        // known (G3). Spawned at a default 80x24; this snaps it to the
        // real drawer size on the first frame it's visible, and on any
        // later drawer geometry change.
        let (tcols, trows) = term_size_observed;
        self.term_drawer.fit(tcols, trows);
    }
}
