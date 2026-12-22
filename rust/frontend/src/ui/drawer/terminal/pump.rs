//! The Terminal drawer's frame work: lazy spawn and pump of the shell before the draw, and the pty resize after it;
//! and the scrollback ring's step.

use crate::ui::*;

/// The status line's words for a shell that has ended. The drawer keeps its last screen, and only a new window starts
/// another shell.
const SHELL_ENDED: &str = "the terminal's shell has ended · for a new one, close the window and open it again";

/// A person's scroll of the Terminal drawer's local ring, asked as every scroll is; the wheel and the page keys share it.
pub(in crate::ui) fn scroll_drawer_ring(state: &mut State, delta: i32) {
    let (now, length) = state.scroll_ask();
    state.term_drawer.scroll(delta, now, length);
}

impl State {
    pub(in crate::ui) fn pump_drawer_terminals(&mut self) {
        // Local terminal drawer (G2/G3): lazily spawn the OS shell the
        // first time the Terminal drawer is shown, then drain any pending
        // output into its parser before we borrow its screen for the draw.
        // All mutation happens here, before the `self.terminal.draw`
        // borrow and the immutable terminal screen borrow below.
        if self.layout_help.drawer() == DrawerContent::Terminal {
            if !self.term_drawer.is_spawned() {
                let shell = crate::ui::drawer::terminal::pty::resolve_shell(self.settings.terminal_shell.as_deref());
                let wake = self.wake.clone();
                match self.term_drawer.spawn(&shell, Box::new(move || wake.wake())) {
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
            // screen says nothing.
            if self.term_drawer.pump() {
                self.status.set(SHELL_ENDED);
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
