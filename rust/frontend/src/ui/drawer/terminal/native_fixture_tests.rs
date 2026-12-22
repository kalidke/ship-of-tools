//! What the Terminal drawer says on the status line, through the window's own pump on a native `State`. A `State` exists
//! only inside a native window; this runs in the window_minimized target's fixtures child (`ui/app/native_children.rs`).

use super::drawer::TerminalDrawer;
use crate::ui::*;

impl State {
    /// Opening the drawer on a shell that has printed nothing leaves the status line as it was; a shell that has ended is
    /// said once in plain words, again at a key typed into it, and again when the drawer is opened on it.
    pub(in crate::ui) fn the_terminal_drawer_says_only_that_its_shell_has_ended(&mut self) -> Result<()> {
        // Windows has no program at hand that waits in silence, and the words are the same code there.
        if cfg!(windows) { return Ok(()); }
        const LINE: &str = "the line before the drawer";
        let show = |state: &mut Self, target: DrawerContent| {
            let tenant = if target == DrawerContent::Closed { state.layout_help.drawer() } else { target };
            while state.layout_help.drawer() != target {
                let effect = state.layout_help.toggle_drawer(tenant, state.focus_prompts.focus());
                effect.apply(state, None);
            }
        };
        let plain = |state: &mut Self| { state.status.clear(); state.status.show_state(LINE); };
        let (focus, shell) = (self.focus_prompts.focus(), self.settings.terminal_shell.clone());
        show(self, DrawerContent::Closed);

        // `cat` waits for input and prints nothing: a shell that has just opened.
        self.settings.terminal_shell = Some("cat".into());
        self.term_drawer = TerminalDrawer::new(None);
        plain(self);
        show(self, DrawerContent::Terminal);
        for _ in 0..5 { self.pump_drawer_terminals(); }
        let opened = self.status.text().to_string();
        show(self, DrawerContent::Closed);

        // `true` ends at once.
        self.settings.terminal_shell = Some("true".into());
        self.term_drawer = TerminalDrawer::new(None);
        plain(self);
        show(self, DrawerContent::Terminal);
        let give_up = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while self.status.text() == LINE && std::time::Instant::now() < give_up {
            self.pump_drawer_terminals();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let ended = self.status.text().to_string();
        let after = |state: &mut Self| { state.pump_drawer_terminals(); state.status.text().to_string() };
        plain(self);
        let later_frame = after(self);
        self.term_drawer.type_input(b"x");
        let typed = after(self);
        plain(self);
        show(self, DrawerContent::Closed);
        let closed = after(self);
        show(self, DrawerContent::Terminal);
        let opened_again = after(self);

        show(self, DrawerContent::Closed);
        self.term_drawer = TerminalDrawer::new(None);
        self.settings.terminal_shell = shell;
        self.status.clear();
        self.set_focus(focus);
        const ENDED: &str = "the terminal's shell has ended · for a new one, close the window and open it again";
        let seen = [opened, ended, later_frame, typed, closed, opened_again];
        anyhow::ensure!(seen == [LINE, ENDED, LINE, ENDED, LINE, ENDED],
            "the status line (opened, the shell ended, a later frame, a key typed, the drawer closed, opened again): {seen:?}");
        Ok(())
    }
}
