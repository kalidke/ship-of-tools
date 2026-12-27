//! A held window chord on the window's real `State`: a repeat of a chord that acts once goes no further than the window,
//! so no program in a pane gets it as its own key (`held_window_chord_repeats_stop_at_the_window`). Repeats go in through
//! the window's own key path (`repeat_chord`, the path `keyboard_input` takes with the system's repeat flag set). A `State`
//! exists only inside a native window; these run in the window_minimized target's fixtures child
//! (`ui/app/native_children.rs`).

use super::*;
use crate::ui::input::help::{Context, Pane};
use crate::ui::input::keybindings::{Action, ACTIONS};
use crate::ui::input::keypress::{repeat_chord, send_key, KeyCell};
use winit::keyboard::{Key, NamedKey};
use sot_webview::{Chord, ChordKey};

const HUB: &str = crate::ui::home_drive::native_fixture::HUB;

impl State {
    /// The shown session's attach is not made, so a key the agent pane takes is held and its overlay says so.
    fn held_chord_fixture(&mut self, focus: PaneFocus, drawer: Option<DrawerContent>) {
        let _ = self.pane_web_fixture(true);
        self.agent_pane.restore_snapshot_target(HUB.to_string(), Some("held-chord".into()));
        if let Some(drawer) = drawer { self.layout_help.show_drawer(drawer); }
        self.set_focus(focus);
        self.typing_burst.person_acted();
    }

    /// Whether a repeat of `chord` reached the end of the key's layers, where a pane takes it as the program's key (which
    /// sets the last-key cell), or put anything in the agent pane's held entries.
    fn repeat_reaches_a_pane(&mut self, event_loop: &ActiveEventLoop, chord: Chord) -> bool {
        self.last_key = Some(KeyCell::for_test("sentinel"));
        let before = self.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held, not sent"));
        repeat_chord(self, event_loop, chord);
        let after = self.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held, not sent"));
        self.last_key.as_ref().map(KeyCell::text) != Some("sentinel") || before != after
    }

    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn held_window_chord_repeats_stop_at_the_window(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let started = std::time::Instant::now();
        let (mut covered, mut leaked) = (0, Vec::new());
        for (name, focus, drawer) in [
            ("the agent pane", PaneFocus::Llm, None),
            ("the Terminal drawer", PaneFocus::Repl, Some(DrawerContent::Terminal)),
            ("the REPL drawer", PaneFocus::Repl, Some(DrawerContent::Repl)),
        ] {
            self.held_chord_fixture(focus, drawer);
            let context = self.help_context();
            for chord in self.bindings.view_chords_where(|a| context.allows(a) && !a.repeats()) {
                // Each chord starts from the scope's own state.
                self.held_chord_fixture(focus, drawer);
                if self.repeat_reaches_a_pane(event_loop, chord) { leaked.push(format!("{name}: {:?}", chord.key)); }
                covered += 1;
            }
        }
        anyhow::ensure!(covered >= 20, "the table covered only {covered} chords");
        anyhow::ensure!(leaked.is_empty(), "{} of {covered} repeats reached a pane as the program's key or acted again: {leaked:?}", leaked.len());
        // The case as seen: Ctrl+h held with no home page set writes nothing to the agent pane.
        self.held_chord_fixture(PaneFocus::Llm, None);
        let ctrl_h = Chord { ctrl: true, alt: false, shift: false, super_: false, key: ChordKey::Char('h') };
        anyhow::ensure!(!self.repeat_reaches_a_pane(event_loop, ctrl_h), "a held Ctrl+h reached the agent pane");
        anyhow::ensure!(started.elapsed() < std::time::Duration::from_secs(10), "the table took {:?}", started.elapsed());
        Ok(())
    }

    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_held_key_that_is_no_window_chord_still_repeats(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        self.held_chord_fixture(PaneFocus::Llm, None);
        let x = Chord { ctrl: false, alt: false, shift: false, super_: false, key: ChordKey::Char('x') };
        anyhow::ensure!(self.repeat_reaches_a_pane(event_loop, x), "a held letter no longer reaches the agent pane");
        // A chord meant to repeat goes on repeating: the held Down arrow moves the navigation cursor.
        self.held_chord_fixture(PaneFocus::NavTree, None);
        self.enter_mode(crate::ui::nav::Mode::Sessions);
        self.nav.select_clamped(0);
        let down = Chord { ctrl: false, alt: false, shift: false, super_: false, key: ChordKey::Arrow(sot_webview::Arrow::Down) };
        repeat_chord(self, event_loop, down);
        anyhow::ensure!(self.nav.tree().selected() == 1, "a held Down arrow did not move the cursor: {}", self.nav.tree().selected());
        Ok(())
    }

    /// Every action that repeats, pressed as a held key's repeat through the router in a scope that allows it, is not ended
    /// there: the pane's own handler gets it, and acts again.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn held_repeating_actions_act_again(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        self.held_chord_fixture(PaneFocus::NavTree, None);
        let file = Some("a.jl".to_string());
        let scopes = [
            Context { pane: Pane::Nav, mode: crate::ui::nav::Mode::Files, file: file.clone(), session: true, ..Default::default() },
            Context { pane: Pane::Nav, picker: true, ..Default::default() },
            Context { pane: Pane::Preview, file: file.clone(), ..Default::default() },
            Context { pane: Pane::Preview, file: file.clone(), pages: true, ..Default::default() },
            Context { pane: Pane::Preview, file: file.clone(), image: true, ..Default::default() },
            Context { pane: Pane::Preview, file, editing: true, ..Default::default() },
            Context { pane: Pane::Repl, ..Default::default() },
            Context { pane: Pane::Chat, ..Default::default() },
            Context { pane: Pane::Widgets, ..Default::default() },
            Context { pane: Pane::Help, ..Default::default() },
        ];
        let mut unreached = Vec::new();
        let mut sent = 0;
        for action in ACTIONS.iter().map(|s| s.action).filter(|a| a.repeats()) {
            let Some(scope) = scopes.iter().find(|c| c.allows(action)) else { unreached.push(format!("{action:?}: no scope")); continue };
            let presses = self.bindings.presses_of(action);
            if presses.is_empty() { unreached.push(format!("{action:?}: no chord")); continue }
            for (key, mods) in presses {
                self.held_press.scope = Some(scope.clone());
                let before = self.held_press.ended;
                send_key(self, event_loop, key.clone(), mods, true);
                self.held_press.scope = None;
                anyhow::ensure!(self.held_press.ended == before, "a repeat of {action:?} ({key:?}) was ended before its pane");
                sent += 1;
            }
        }
        anyhow::ensure!(unreached.is_empty(), "{sent} repeats sent; not reached: {unreached:?}");
        Ok(())
    }

    /// The keys that scroll the preview by a line and a wide table sideways show in the last-key cell, as any key the window
    /// receives does: the arrows as their chord, a letter as typed.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_keys_that_scroll_the_preview_show_in_the_last_key_cell(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        use Action::{ScrollLineDown, ScrollLineUp, TableLeft, TableReset, TableRight};
        self.held_chord_fixture(PaneFocus::Preview, None);
        self.preview_source.install("text/markdown".into(), b"text".to_vec(), Some("files:a.md".into()), None, None);
        let mut shown = Vec::new();
        for action in [TableLeft, TableRight, TableReset, ScrollLineUp, ScrollLineDown] {
            anyhow::ensure!(self.help_context().allows(action), "{action:?} is not a key of a text page");
            for (key, mods) in self.bindings.presses_of(action) {
                self.typing_burst.person_acted();
                self.last_key = Some(KeyCell::for_test("sentinel"));
                send_key(self, event_loop, key, mods, false);
                shown.push(self.last_key.as_ref().map_or(String::new(), |cell| cell.text().to_string()));
            }
        }
        let alt = if cfg!(target_os = "macos") { "\u{2325}" } else { "Alt+" };
        let want = ["<typed>", "Left", "<typed>", "Right", "<typed>", &format!("{alt}Up"), &format!("{alt}Down")];
        anyhow::ensure!(shown == want, "the cell showed {shown:?}, not {want:?}");
        Ok(())
    }

    /// A repeat follows its press: Escape held after it restored a maximized pane writes nothing to the agent pane, and a
    /// drawer's own key held across the scope change it makes is ended where the new scope has no action for it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_repeat_follows_its_press(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let none = crate::ui::input::keybindings::Modifiers::default();
        let escape = Key::Named(NamedKey::Escape);
        self.held_chord_fixture(PaneFocus::Llm, None);
        self.layout_help.layout_action(Some(Action::MaximizePane), &self.help_context(), PaneFocus::Llm, self.layout_gates());
        anyhow::ensure!(self.layout_help.maximized(), "the fixture did not maximize the pane");
        send_key(self, event_loop, escape.clone(), none, false);
        anyhow::ensure!(!self.layout_help.maximized(), "the press of Escape did not restore the layout");
        self.last_key = Some(KeyCell::for_test("sentinel"));
        let before = self.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held, not sent"));
        send_key(self, event_loop, escape.clone(), none, true);
        let after = self.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held, not sent"));
        anyhow::ensure!(self.last_key.as_ref().map(KeyCell::text) == Some("sentinel") && before == after,
            "a held Escape reached the agent pane after its press restored the layout");
        // The drawer's own key: Escape in the REPL drawer returns to the navigation pane, where the repeat has no action.
        self.held_chord_fixture(PaneFocus::Repl, Some(DrawerContent::Repl));
        send_key(self, event_loop, escape.clone(), none, false);
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::NavTree, "Escape in the REPL drawer left the focus at {:?}", self.focus_prompts.focus());
        let ended = self.held_press.ended;
        send_key(self, event_loop, escape, none, true);
        anyhow::ensure!(self.held_press.ended == ended + 1, "the repeat of a drawer's own key was not ended after its scope changed");
        // A repeat of a key whose press the window did not take goes on as before.
        self.held_chord_fixture(PaneFocus::Llm, None);
        send_key(self, event_loop, Key::Character("x".into()), none, false);
        self.last_key = Some(KeyCell::for_test("sentinel"));
        send_key(self, event_loop, Key::Character("x".into()), none, true);
        anyhow::ensure!(self.last_key.as_ref().map(KeyCell::text) != Some("sentinel"), "a held letter no longer reaches the agent pane");
        Ok(())
    }

    /// The actions whose press the window takes and still hands to the program: for each scope of a program, every action its
    /// context allows is pressed once, and then repeated; the ones whose press reaches the end of the layers (where a pane hands
    /// it to its program) are named, with whether their repeats reach it too.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_actions_that_pass_their_key_on(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let mut seen: Vec<String> = Vec::new();
        for (name, focus, drawer) in [
            ("the agent pane", PaneFocus::Llm, None),
            ("the Terminal drawer", PaneFocus::Repl, Some(DrawerContent::Terminal)),
            ("the REPL drawer", PaneFocus::Repl, Some(DrawerContent::Repl)),
        ] {
            self.held_chord_fixture(focus, drawer);
            let context = self.help_context();
            for action in ACTIONS.iter().map(|s| s.action).filter(|a| context.allows(*a)) {
                for (key, mods) in self.bindings.presses_of(action) {
                    self.held_chord_fixture(focus, drawer);
                    let before = self.held_press.to_program;
                    send_key(self, event_loop, key.clone(), mods, false);
                    let press = self.held_press.to_program != before;
                    let before = self.held_press.to_program;
                    send_key(self, event_loop, key.clone(), mods, true);
                    let repeat = self.held_press.to_program != before;
                    if press || repeat { seen.push(format!("{name}: {action:?} {key:?} press={press} repeat={repeat}")); }
                }
            }
        }
        anyhow::ensure!(seen == EXPECTED_PASS_ON, "actions that pass their key on: {seen:#?}");
        Ok(())
    }

    /// The copy chords with nothing selected, in every pane that has a program or takes text: no program gets a key and no
    /// draft a letter, and the status line says that nothing is selected. A paste chord writes no key of its own either,
    /// whatever the clipboard holds. A copy bound to plain Ctrl+c leaves it the program's interrupt, and Ctrl+c as shipped
    /// is one. Terminals take Ctrl+Shift+c and Ctrl+Shift+l as Ctrl+c and Ctrl+l.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_copy_chord_with_nothing_selected_reaches_no_program(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        use crate::ui::input::keybindings::{KeyBindings, Modifiers};
        let mut wrong: Vec<String> = Vec::new();
        let mut hold = |held: bool, words: String| if !held { wrong.push(words) };
        let ctrl_c = (Key::Character("c".into()), Modifiers { ctrl: true, ..Default::default() });
        for (name, focus, drawer, words) in [
            ("the agent pane", PaneFocus::Llm, None, NOTHING_SELECTED),
            ("the Terminal drawer", PaneFocus::Repl, Some(DrawerContent::Terminal), NOTHING_SELECTED),
            ("the REPL drawer", PaneFocus::Repl, Some(DrawerContent::Repl), NOTHING_SELECTED),
            ("the Chat drawer", PaneFocus::Repl, Some(DrawerContent::Chat), "nothing to copy: select text or mark a message"),
            ("the preview", PaneFocus::Preview, None, NOTHING_SELECTED),
        ] {
            let chords = match name {
                "the Chat drawer" => self.bindings.presses_of(Action::ChatCopySelection),
                "the preview" => self.bindings.presses_of(Action::PreviewCopySelection),
                _ => [Action::CopySelection, Action::CopyOneLine].iter().flat_map(|a| self.bindings.presses_of(*a)).collect(),
            };
            for (key, mods) in chords {
                self.held_chord_fixture(focus, drawer);
                if name == "the preview" {
                    self.preview_source.install("text/plain".into(), b"text".to_vec(), Some("files:a.txt".into()), None, None);
                }
                self.status.set("sentinel");
                let (sent, draft) = (self.held_press.to_program, self.repl_model.input().to_string());
                for repeat in [false, true] { send_key(self, event_loop, key.clone(), mods, repeat); }
                hold(self.held_press.to_program == sent, format!("{name}: {key:?} with nothing selected reached the program"));
                hold(self.repl_model.input() == draft, format!("{name}: {key:?} typed {:?} into the draft", self.repl_model.input()));
                hold(self.status.text() == words, format!("{name}: {key:?} said {:?}", self.status.text()));
            }
            for (key, mods) in self.bindings.presses_of(Action::Paste) {
                self.held_chord_fixture(focus, drawer);
                let sent = self.held_press.to_program;
                for repeat in [false, true] { send_key(self, event_loop, key.clone(), mods, repeat); }
                hold(self.held_press.to_program == sent, format!("{name}: the paste chord {key:?} reached the program as a key"));
            }
        }
        for (name, focus, drawer) in [("the agent pane", PaneFocus::Llm, None), ("the Terminal drawer", PaneFocus::Repl, Some(DrawerContent::Terminal))] {
            for bound in [None, Some("agent.copy = \"Ctrl+c\"")] {
                self.held_chord_fixture(focus, drawer);
                if let Some(text) = bound { self.bindings.merge_text(text); }
                self.status.set("sentinel");
                let sent = self.held_press.to_program;
                send_key(self, event_loop, ctrl_c.0.clone(), ctrl_c.1, false);
                self.bindings = KeyBindings::defaults();
                hold(self.held_press.to_program == sent + 1, format!("{name}: Ctrl+c no longer interrupts, with {bound:?}"));
                hold(self.status.text() == "sentinel", format!("{name}: Ctrl+c said {:?}, with {bound:?}", self.status.text()));
            }
        }
        anyhow::ensure!(wrong.is_empty(), "{wrong:#?}");
        Ok(())
    }

    /// A chord held past the repeat delay while its modifiers are let go before its letter: the repeats come as the letter with
    /// what is still held, `Ctrl+c` after `Ctrl+Shift+c`, and are still the window's. Every letter chord each program scope takes,
    /// the copy chords in the drawers among them, writes no key to a program and no letter to a draft, and does not become the
    /// REPL drawer's own `Ctrl+c` (which interrupts Julia, and clears the draft when it is idle).
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_chord_held_while_its_modifiers_are_let_go_stays_the_windows(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        use crate::ui::input::keybindings::Modifiers;
        let (mut wrong, mut held) = (Vec::new(), 0);
        for (name, focus, drawer) in [
            ("the agent pane", PaneFocus::Llm, None),
            ("the Terminal drawer", PaneFocus::Repl, Some(DrawerContent::Terminal)),
            ("the REPL drawer", PaneFocus::Repl, Some(DrawerContent::Repl)),
        ] {
            self.held_chord_fixture(focus, drawer);
            let context = self.help_context();
            for action in ACTIONS.iter().map(|s| s.action).filter(|a| context.allows(*a) && !a.repeats() || matches!(a, Action::CopySelection | Action::CopyOneLine)) {
                for (key, mods) in self.bindings.presses_of(action) {
                    if !matches!(&key, Key::Character(c) if c.chars().all(|c| c.is_ascii_alphabetic())) { continue }
                    for left in [Modifiers { shift: false, ..mods }, Modifiers::default()] {
                        if left == mods { continue }
                        self.held_chord_fixture(focus, drawer);
                        self.repl_model.edit_draft(DraftEdit::Typed("x"));
                        send_key(self, event_loop, key.clone(), mods, false);
                        // The press may have moved the focus or the drawer; the letter still held is judged where the person was.
                        self.held_chord_fixture(focus, drawer);
                        let (sent, draft) = (self.held_press.to_program, self.repl_model.input().to_string());
                        for _ in 0..2 { send_key(self, event_loop, key.clone(), left, true); }
                        if self.held_press.to_program != sent || self.repl_model.input() != draft {
                            wrong.push(format!("{name}: {action:?} {key:?}, then ctrl={}: {} to the program, draft {draft:?} to {:?}", left.ctrl,
                                self.held_press.to_program - sent, self.repl_model.input()));
                        }
                        held += 1;
                    }
                }
            }
        }
        anyhow::ensure!(held >= 20, "only {held} holds were tried");
        anyhow::ensure!(wrong.is_empty(), "{} of {held}: {wrong:#?}", wrong.len());
        Ok(())
    }

    /// The keys that switch sessions act while an edit is open and the keys are in another pane, and the edit, unsaved words
    /// and all, is there at the return; in the editor they are the editor's.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_session_keys_switch_from_another_pane_and_keep_the_open_edit(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        use crate::ui::input::keybindings::Modifiers;
        let _sent = self.home_fixture(None);
        self.editor.arm_file("files:notes.txt".into());
        self.editor.open_file("files:notes.txt", true, "alpha".into(), "v".into());
        let outcome = self.editor.press_for_test(None, Some("x"), 3).ok_or_else(|| anyhow::anyhow!("the editor took no key"))?;
        crate::ui::preview::editor::keys::apply_editor_outcome(self, outcome);
        self.rebuild_edit_preview();
        let shown = |s: &State| s.selected.workspace_id().clone();
        let text = |s: &State| s.editor.shaped().map(|sh| sh.buffer.lines.iter().map(|l| l.text()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
        let (here, before) = (shown(self), text(self));
        anyhow::ensure!(before.contains("xalpha") && before.contains("modified"), "the edit is not as made: {before}");
        let (shift, ends) = (Modifiers { shift: true, ..Default::default() }, Modifiers { ctrl: true, alt: true, ..Default::default() });
        let mut press = |s: &mut State, key, mods| send_key(s, event_loop, Key::Named(key), mods, false);
        for pane in [PaneFocus::NavTree, PaneFocus::Llm] {
            for (away, back, mods) in [(NamedKey::ArrowRight, NamedKey::ArrowLeft, shift), (NamedKey::ArrowLeft, NamedKey::ArrowRight, shift)] {
                self.set_focus(pane);
                press(self, away, mods);
                anyhow::ensure!(shown(self) != here && !self.editor.is_editing(), "{pane:?}: {away:?} switched to no other session");
                press(self, back, mods);
                anyhow::ensure!(shown(self) == here && text(self) == before, "{pane:?}: the edit came back as {:?}", text(self));
            }
            press(self, NamedKey::ArrowLeft, ends);
            let first = shown(self);
            press(self, NamedKey::ArrowRight, ends);
            anyhow::ensure!(shown(self) != first, "{pane:?}: the first and the last session are one");
            if shown(self) != here { press(self, NamedKey::ArrowLeft, ends); }
            anyhow::ensure!(shown(self) == here && text(self) == before, "{pane:?}: the edit came back as {:?}", text(self));
        }
        self.set_focus(PaneFocus::Preview);
        for (key, mods) in [(NamedKey::ArrowRight, shift), (NamedKey::ArrowLeft, shift), (NamedKey::ArrowLeft, ends), (NamedKey::ArrowRight, ends)] {
            press(self, key, mods);
            anyhow::ensure!(shown(self) == here && self.editor.is_editing(), "in the editor {key:?} left the session");
        }
        self.editor.close();
        self.redraw()
    }
}

/// What `the_actions_that_pass_their_key_on` finds with the default keys: no key the window took goes on to a program.
const EXPECTED_PASS_ON: [&str; 0] = [];
