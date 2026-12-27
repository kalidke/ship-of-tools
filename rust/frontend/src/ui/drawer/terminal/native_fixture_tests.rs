//! What the Terminal drawer says on the status line and when it starts a shell, through the window's own pump and the
//! drawer's own key on a native `State`. A `State` exists only inside a native window; this runs in the window_minimized
//! target's fixtures child (`ui/app/native_children.rs`).

use super::drawer::TerminalDrawer;
use crate::ui::input::global_keys::step_drawer;
use crate::ui::nav::ws_info;
use crate::ui::*;
use std::time::{Duration, Instant};

const LINE: &str = "the line before the drawer";
/// The drawer's size in cells: not the 80x24 a shell starts at.
const SIZE: (u16, u16) = (90, 12);

impl State {
    fn term_words(&self) -> String {
        format!("the terminal's shell has ended · close and reopen the drawer ({}) for a new one", self.bindings.first_label(Action::ToggleTerminalDrawer))
    }
    /// What one frame does for the drawer.
    fn term_frame(&mut self) {
        self.pump_drawer_terminals();
        if self.layout_help.drawer() == DrawerContent::Terminal { self.sync_terminal_drawer_size(SIZE); }
    }
    /// Frames until `done` holds; the wait is a bound on a broken run, not a time that is checked.
    fn term_frames_until(&mut self, what: &str, done: impl Fn(&Self) -> bool) -> Result<()> {
        let give_up = Instant::now() + Duration::from_secs(10);
        while !done(self) {
            anyhow::ensure!(Instant::now() < give_up, "{what}: never came; the line reads {:?} and the drawer {:?}", self.status.text(), self.term_text());
            self.term_frame();
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
    fn term_text(&self) -> String { self.term_drawer.screen().map(|s| s.contents()).unwrap_or_default() }
    /// A command typed into the drawer, and its answer on the screen, which the typed line does not hold.
    fn term_answers(&mut self, word: &str) -> Result<()> {
        self.term_drawer.type_input(format!("echo {word}$((40+2))\r").as_bytes());
        let answer = format!("{word}42");
        self.term_frames_until(&format!("the answer to {word}"), |s| s.term_text().contains(&answer))
    }
    fn term_plain_line(&mut self) { self.status.clear(); self.status.show_state(LINE); }
    fn term_exit(&mut self) -> Result<()> {
        self.term_plain_line();
        self.term_drawer.type_input(b"exit\r");
        let ended = self.term_words();
        self.term_frames_until("the shell's end", |s| s.status.text() == ended)
    }
    /// A press of the drawer's own key, and the frame that follows it, which starts a shell where the drawer holds none.
    fn term_key(&mut self) { step_drawer(self, DrawerContent::Terminal, None); self.term_frame(); }
    /// The drawer's key until the drawer is closed, whatever the height.
    fn term_close(&mut self) {
        while self.layout_help.drawer() == DrawerContent::Terminal { self.term_key(); }
    }
    /// Run `body` with `shell` in a drawer that holds none, and leave the window as it was. Windows has no such shells at
    /// hand, and the drawer's code is the same there.
    fn with_term_shell(&mut self, shell: &str, body: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        if cfg!(windows) { return Ok(()); }
        let (focus, set) = (self.focus_prompts.focus(), self.settings.terminal_shell.replace(shell.into()));
        self.term_close();
        self.term_drawer = TerminalDrawer::new();
        let result = body(self);
        self.term_close();
        self.term_drawer = TerminalDrawer::new();
        self.settings.terminal_shell = set;
        self.status.clear();
        self.set_focus(focus);
        result
    }

    /// Opening the drawer on a shell that has printed nothing leaves the status line as it was; a shell that has ended is
    /// said once in plain words, and again at a key typed into it.
    pub(in crate::ui) fn the_terminal_drawer_says_only_that_its_shell_has_ended(&mut self) -> Result<()> {
        // `cat` waits for input and prints nothing: a shell that has just opened.
        self.with_term_shell("cat", |s| {
            s.term_plain_line();
            s.term_key();
            for _ in 0..5 { s.term_frame(); }
            anyhow::ensure!(s.status.text() == LINE, "a drawer just opened wrote {:?}", s.status.text());
            Ok(())
        })?;
        // `true` ends at once.
        self.with_term_shell("true", |s| {
            let ended = s.term_words();
            s.term_plain_line();
            s.term_key();
            s.term_frames_until("the shell's end", |s| s.status.text() == ended)?;
            s.term_plain_line();
            s.term_frame();
            anyhow::ensure!(s.status.text() == LINE, "a later frame said it again: {:?}", s.status.text());
            s.term_drawer.type_input(b"x");
            s.term_frame();
            anyhow::ensure!(s.status.text() == ended, "a key typed into it wrote {:?}", s.status.text());
            Ok(())
        })?;
        // Out of sight beneath the Queue the shell goes on, and its end is said once the drawer is back.
        self.with_term_shell("sh", |s| {
            s.term_key();
            s.term_answers("before")?;
            s.queue_key();
            s.term_answers("beneath")?;
            s.term_plain_line();
            s.term_drawer.type_input(b"exit\r");
            let (began, give_up) = (Instant::now(), Duration::from_secs(1));
            while began.elapsed() < give_up {
                s.term_frame();
                std::thread::sleep(Duration::from_millis(10));
            }
            anyhow::ensure!(s.status.text() == LINE, "beneath the Queue its end wrote {:?}", s.status.text());
            let _ = s.close_queue();
            let ended = s.term_words();
            s.term_frames_until("the shell's end, the drawer back", |s| s.status.text() == ended)
        })
    }

    /// `exit`, the drawer closed and opened: a new shell takes a typed command, at the drawer's size. The ended shell's
    /// last screen stays until then, at full height too.
    pub(in crate::ui) fn an_ended_shell_gives_way_to_a_new_one_at_the_next_opening(&mut self) -> Result<()> {
        self.with_term_shell("sh", |s| {
            s.term_key();
            s.term_answers("first")?;
            // A live shell is the same one at the next opening.
            s.term_close();
            s.term_key();
            anyhow::ensure!(s.term_text().contains("first42"), "a live shell was let go at an opening: {:?}", s.term_text());
            s.term_exit()?;
            s.term_key();
            anyhow::ensure!(s.layout_help.row_drawer().full, "setup: this layout has no full height");
            anyhow::ensure!(s.term_text().contains("first42"), "full height lost the ended shell's last screen: {:?}", s.term_text());
            s.term_close();
            s.term_key();
            s.term_answers("second")?;
            anyhow::ensure!(s.status.text() != s.term_words(), "the line still says the shell has ended beside the new one");
            anyhow::ensure!(!s.term_text().contains("first42"), "the new shell has the ended one's screen: {:?}", s.term_text());
            let size = s.term_drawer.screen().map(|t| t.size());
            anyhow::ensure!(size == Some((SIZE.1, SIZE.0)), "the new shell's rows and columns: {size:?}");
            // Another drawer's key takes its place, and its own key opens it again.
            s.term_exit()?;
            step_drawer(s, DrawerContent::Repl, None);
            s.term_frame();
            s.term_key();
            s.term_answers("third")
        })
    }

    /// One shell serves every session. A switch to another session and back, or Help opened over the drawer, is no opening:
    /// the ended shell's last screen is still there, and its end is said again. The key in the other session is one.
    pub(in crate::ui) fn a_switch_of_session_keeps_an_ended_shells_last_screen(&mut self) -> Result<()> {
        let a = "<host-term>".to_string();
        let (a_tx, _a_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx)];
        let mut default = ws_info("default", "attach-default");
        default.is_default = true;
        default.agent = "none".into();
        self.on_workspaces(a.clone(), vec![default, ws_info("s1", "s1-session"), ws_info("s2", "s2-session")]);
        let go = |s: &mut State, slug: &str| { s.switch_to_workspace(a.clone(), Some(slug.into()), None, true); s.term_frame(); };
        self.with_term_shell("sh", |s| {
            let ended = s.term_words();
            go(s, "s1");
            s.term_key();
            s.term_answers("first")?;
            s.term_exit()?;
            go(s, "s2");
            anyhow::ensure!(s.layout_help.drawer() == DrawerContent::Closed, "setup: s2 has a drawer");
            s.term_plain_line();
            go(s, "s1");
            anyhow::ensure!(s.layout_help.drawer() == DrawerContent::Terminal && s.term_text().contains("first42"), "the return lost the last screen: {:?}", s.term_text());
            anyhow::ensure!(s.status.text() == ended, "the return wrote {:?}", s.status.text());
            let context = s.help_context();
            let effect = s.layout_help.open_help(context, s.focus_prompts.focus());
            effect.apply(s, None);
            s.term_frame();
            s.term_key();
            anyhow::ensure!(s.term_text().contains("first42"), "the key over Help lost the last screen: {:?}", s.term_text());
            go(s, "s2");
            s.term_key();
            s.term_answers("second")?;
            s.term_close();
            go(s, "s1");
            anyhow::ensure!(s.layout_help.drawer() == DrawerContent::Terminal && s.term_text().contains("second42"), "s1 does not show the one shell: {:?}", s.term_text());
            Ok(())
        })
    }

    /// A shell that ends as soon as it starts is started once for each opening, however many frames are drawn.
    pub(in crate::ui) fn a_shell_that_ends_at_once_starts_once_per_opening(&mut self) -> Result<()> {
        let folder = std::env::temp_dir().join(format!("sot-term-starts-{}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        let (shell, starts) = (folder.join("broken-shell"), folder.join("starts"));
        std::fs::write(&shell, format!("#!/bin/sh\necho start >> '{}'\n", starts.display()))?;
        #[cfg(unix)]
        std::fs::set_permissions(&shell, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        let result = self.with_term_shell(&shell.display().to_string(), |s| {
            let ended = s.term_words();
            for opening in 1..=3 {
                s.term_plain_line();
                s.term_key();
                s.term_frames_until("the shell's end", |s| s.status.text() == ended)?;
                for _ in 0..20 { s.term_frame(); s.term_drawer.type_input(b"x"); }
                let count = std::fs::read_to_string(&starts)?.lines().count();
                anyhow::ensure!(count == opening, "opening {opening}: {count} starts");
                s.term_close();
            }
            Ok(())
        });
        let _ = std::fs::remove_dir_all(&folder);
        result
    }
    /// The folder the drawer's shell is in, which the shell itself writes to `told`.
    fn term_folder_told(&mut self, told: &std::path::Path, word: &str) -> Result<std::path::PathBuf> {
        self.term_drawer.type_input(format!("pwd -P > '{}'\r", told.display()).as_bytes());
        self.term_answers(word)?;
        Ok(std::fs::read_to_string(told)?.trim_end().into())
    }

    /// A new shell starts in the project folder of the session shown, where that session is this computer's and the
    /// folder is there; else in the home folder. A shell that runs stays where it is, whichever session is shown.
    pub(in crate::ui) fn a_new_shell_starts_in_the_folder_of_the_session_shown(&mut self) -> Result<()> {
        if cfg!(windows) { return Ok(()); }
        let base = std::env::temp_dir().canonicalize()?.join(format!("sot-term-folder-{}", std::process::id()));
        for name in ["one", "two", "launcher"] { std::fs::create_dir_all(base.join(name))?; }
        let home = std::path::PathBuf::from(std::env::var("HOME")?).canonicalize()?;
        let (here, far) = ("<host-here>".to_string(), "<host-far>".to_string());
        let (here_tx, _here_rx) = tokio::sync::mpsc::unbounded_channel();
        let (far_tx, _far_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(here.clone(), here_tx), (far.clone(), far_tx)];
        self.hosts.host_resolved_dial.insert(here.clone(), ResolvedDial::Local);
        self.hosts.host_resolved_dial.insert(far.clone(), ResolvedDial::Relay(base.join("relay.sock")));
        let row = |slug: &str, folder: &str| {
            let mut row = ws_info(slug, &format!("{slug}-session"));
            row.project_root = base.join(folder).display().to_string();
            row
        };
        let mut default = row("default", "two");
        default.is_default = true;
        default.agent = "none".into();
        self.on_workspaces(here.clone(), vec![default.clone(), row("s1", "one"), row("s2", "two"), row("s3", "not-there")]);
        self.on_workspaces(far.clone(), vec![default, row("f1", "one")]);
        let go = |s: &mut State, host: &HostKey, slug: &str| s.switch_to_workspace(host.clone(), Some(slug.into()), None, true);
        let told = base.join("told");
        let result = self.with_term_shell("sh", |s| {
            let again = |s: &mut State, word: &str| -> Result<std::path::PathBuf> {
                s.term_exit()?;
                s.term_close();
                s.term_key();
                s.term_folder_told(&told, word)
            };
            go(s, &here, "s1");
            s.term_key();
            let first = s.term_folder_told(&told, "first")?;
            go(s, &here, "s2");
            s.term_key();
            let kept = s.term_folder_told(&told, "kept")?;
            let new = again(s, "new")?;
            go(s, &here, "s3");
            s.term_key();
            let missing = again(s, "missing")?;
            go(s, &far, "f1");
            s.term_key();
            let on_far = again(s, "far")?;
            // The default row with no agent: no session is shown.
            s.selected.select_for_test(here.clone(), None);
            let none = again(s, "none")?;
            let seen = [first, kept, new, missing, on_far, none];
            let want = [base.join("one"), base.join("one"), base.join("two"), home.clone(), home.clone(), home];
            anyhow::ensure!(seen == want, "the shell's folder (s1 shown, still that shell under s2, a new one under s2, a \
                session whose folder is not there, one on another computer, no session): {seen:?}, not {want:?}");
            Ok(())
        });
        for host in [&here, &far] { self.hosts.host_resolved_dial.remove(host); }
        let _ = std::fs::remove_dir_all(&base);
        result
    }
}
