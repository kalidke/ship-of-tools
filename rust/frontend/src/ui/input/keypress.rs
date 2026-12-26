//! One keypress, from the key event to the layer that takes it.

use super::*;
use std::ops::ControlFlow::{self, Break, Continue};
use winit::event::KeyEvent;
use winit::keyboard::{ModifiersState, PhysicalKey};
use crate::ui::keybindings::{chord_words, named_key_from_str};
use crate::ui::input::global_keys::{confirm_quit_key, drawer_chords, help_key, layout_chords, navigation_chords, quit_chord, scroll_line_chords, table_scroll_key, window_chords};
use crate::ui::nav::keys::nav_tree_key;
use crate::ui::drawer::keys::drawer_pane_key;
use crate::ui::preview::keys::preview_key;
use crate::ui::agent_pane::keys::agent_pane_key;

/// One keypress as `keyboard_input` resolved it; every layer reads it, none resolves it again.
#[derive(Clone, Copy)]
pub(in crate::ui) struct KeyPress<'a> {
    pub(in crate::ui) event: &'a Pressed,
    pub(in crate::ui) action: Option<Action>,
    pub(in crate::ui) ctrl: bool,
    pub(in crate::ui) alt: bool,
    pub(in crate::ui) shift: bool,
    pub(in crate::ui) super_: bool,
}

/// What the layers read of a key: the winit event's, or a chord a web page in the preview told (winit builds a `KeyEvent`
/// only inside its loop).
pub(in crate::ui) struct Pressed {
    pub(in crate::ui) logical_key: Key,
    base: Key,
    pub(in crate::ui) repeat: bool,
}

impl Pressed {
    fn of_event(event: &KeyEvent) -> Self {
        Self { logical_key: event.logical_key.clone(), base: event.key_without_modifiers(), repeat: event.repeat }
    }

    /// The key a page's chord stands for: a symbol is its unshifted key with Shift held, the form the key table reads.
    fn of_chord(chord: sot_webview::Chord) -> Option<(Self, Modifiers)> {
        use sot_webview::ChordKey as C;
        let key = match chord.key {
            C::Char(c) => Key::Character(c.to_string().into()),
            C::Arrow(a) => Key::Named(named_key_from_str(&format!("Arrow{a:?}"))?),
            C::Function(n) => Key::Named(named_key_from_str(&format!("F{n}"))?),
            C::Escape => Key::Named(NamedKey::Escape),
        };
        Some((Self { logical_key: key.clone(), base: key, repeat: false }, Modifiers { ctrl: chord.ctrl, alt: chord.alt, shift: chord.shift, super_: chord.super_ }))
    }

    pub(in crate::ui) fn key_without_modifiers(&self) -> Key {
        self.base.clone()
    }
}

impl KeyPress<'_> {
    /// Plain Ctrl+c, the key that interrupts a terminal's program: it stays the program's when nothing is selected, even
    /// where a person binds a copy to it.
    pub(in crate::ui) fn is_interrupt(&self) -> bool {
        self.ctrl && !self.alt && !self.shift && !self.super_
            && matches!(&self.event.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("c"))
    }
}

/// The agent pane's copy chords in a drawer that has no selection, the Terminal's and the REPL's: taken, with the status
/// line's words, so the shell gets no Ctrl+c or Ctrl+l (a terminal has no Shift form of them) and the draft no letter. Only
/// a chord with Shift or Command, which is no key of a program's; one bound otherwise stays what the drawer makes of it.
pub(in crate::ui) fn copy_chord_in_a_drawer(state: &mut State, key: KeyPress<'_>, label: &KeyCell) -> ControlFlow<()> {
    let KeyPress { event, action, ctrl, alt, shift, super_ } = key;
    let copies = |a| matches!(a, Action::CopySelection | Action::CopyOneLine);
    if action.is_none() && (shift || super_)
        && state.bindings.resolve(&event.logical_key, Some(&event.base), Modifiers { ctrl, alt, shift, super_ }, true, copies).is_some()
    {
        // No action of the drawer's, but the window's press: its repeats end too.
        state.held_press.last = Some((event.base.clone(), Some(false)));
        state.status.set(NOTHING_SELECTED);
        state.last_key = Some(label.clone());
        state.window.request_redraw();
        return Break(());
    }
    Continue(())
}

/// Who took the most recent press: the one slot a repeat is judged by. Replaced at every press, never cleared by a release, so
/// nothing can stay stuck: a repeat belongs to whoever took its press. A key that resolved to a window action was taken by the
/// window, and its repeats are the window's whatever the scope has become and whichever modifiers are still held: they act again
/// only where the press's action and the action they now resolve to both repeat (`Action::repeats`), and otherwise end here,
/// reaching no program, text field or page. A repeat of a key the window did not take, or with no press seen here, ends only if
/// it resolves to a window action that acts once.
#[derive(Default)]
pub(in crate::ui) struct HeldPress {
    /// The key without its modifiers, since a held chord's Shift can be let go before its letter; and, for a press the window
    /// took, whether what it did repeats.
    last: Option<(Key, Option<bool>)>,
    /// The keys that were down when the keyboard came to the window, from a page in it or from another program, until each is
    /// let go: the system tells them as it comes, a synthetic press of each.
    begun_elsewhere: Vec<PhysicalKey>,
    /// How many repeats ended here, which the fixtures read.
    #[cfg(test)]
    pub(in crate::ui) ended: u32,
    /// How many keys a pane has handed to its program (the agent pane's or the Terminal's), which the fixtures read.
    #[cfg(test)]
    pub(in crate::ui) to_program: u32,
    /// The scope a fixture presses in, where the window's own state does not make it.
    #[cfg(test)]
    pub(in crate::ui) scope: Option<crate::ui::input::help::Context>,
}

impl HeldPress {
    /// Hears every key event of the system's, and says whether it is one of a key whose press the window did not get. winit on
    /// X11 calls a key's first press here a new one, though it may be the repeat of a chord a page told: that chord acted twice.
    fn goes_on(&mut self, key: PhysicalKey, state: ElementState, synthetic: bool) -> bool {
        let known = self.begun_elsewhere.contains(&key);
        if state == ElementState::Released {
            self.begun_elsewhere.retain(|k| *k != key);
        } else if synthetic && !known {
            self.begun_elsewhere.push(key);
        }
        known
    }

    fn press(&mut self, event: &Pressed, action: Option<Action>) {
        if !event.repeat { self.last = Some((event.base.clone(), action.map(Action::repeats))); }
    }

    fn repeat_ends_here(&mut self, event: &Pressed, action: Option<Action>) -> bool {
        if !event.repeat { return false; }
        let press = self.last.as_ref().filter(|(key, _)| *key == event.base).and_then(|(_, took)| *took);
        let ends = match press {
            Some(repeats) => !(repeats && action.is_some_and(Action::repeats)),
            None => action.is_some_and(|a| !a.repeats()),
        };
        #[cfg(test)]
        if ends { self.ended += 1; }
        ends
    }
}

/// A window key pressed inside the page in the preview: it runs as if typed in the preview pane.
pub(in crate::ui) fn page_chord(state: &mut State, event_loop: &ActiveEventLoop, chord: sot_webview::Chord) {
    chord_key(state, event_loop, chord, false);
}

/// A held key's repeat of a chord, through the same path (a page cannot hold a key; the fixtures press one as the system's repeat does).
#[cfg(test)]
pub(in crate::ui) fn repeat_chord(state: &mut State, event_loop: &ActiveEventLoop, chord: sot_webview::Chord) {
    chord_key(state, event_loop, chord, true);
}

/// A press or a repeat of any key the key table names, through the same path. A letter with Shift comes as the system sends
/// it: the capital, and the small letter as the key without its modifiers.
#[cfg(test)]
pub(in crate::ui) fn send_key(state: &mut State, event_loop: &ActiveEventLoop, key: Key, mods: Modifiers, repeat: bool) {
    let logical_key = match &key {
        Key::Character(c) if mods.shift => Key::Character(c.to_uppercase().into()),
        _ => key.clone(),
    };
    route_pressed(state, event_loop, Pressed { logical_key, base: key, repeat }, mods);
}

fn chord_key(state: &mut State, event_loop: &ActiveEventLoop, chord: sot_webview::Chord, repeat: bool) {
    let Some((mut pressed, mods)) = Pressed::of_chord(chord) else { return };
    pressed.repeat = repeat;
    route_pressed(state, event_loop, pressed, mods);
}

fn route_pressed(state: &mut State, event_loop: &ActiveEventLoop, pressed: Pressed, mods: Modifiers) {
    let (action, (texts, context, was_destroy_pending)) = prepare_keyboard_input(state, mods, &pressed);
    let key = KeyPress { event: &pressed, action, ctrl: mods.ctrl, alt: mods.alt, shift: mods.shift, super_: mods.super_ };
    let _ = route_key(state, event_loop, key, texts, context, was_destroy_pending);
}

pub(in crate::ui) fn keyboard_input(state: &mut State, event_loop: &ActiveEventLoop, modifiers: ModifiersState, mut event: KeyEvent, is_synthetic: bool) {
    event.repeat |= state.held_press.goes_on(event.physical_key, event.state, is_synthetic);
    let mods = Modifiers { ctrl: modifiers.control_key(), alt: modifiers.alt_key(), shift: modifiers.shift_key(), super_: modifiers.super_key() };
    let pressed = Pressed::of_event(&event);
    // The home key is the one key the page does not keep: it brings the window back even when the page has lost the keys.
    let home_key = state.is_home_key(&event.logical_key, Some(&event.key_without_modifiers()), mods);
    if state.home_native_key(home_key) {
        return;
    }
    // What is drawn over the reply bar decides who gets this key, so the bar is told before any layer reads it.
    state.observe_reply_bar();
    let keep = state.focus_prompts.quit_choice();
    let quit_again = keep.is_some() && state.bindings.resolve(&event.logical_key, Some(&event.key_without_modifiers()),
        mods, false, |a| a == Action::Quit) == Some(Action::Quit);
    input_continuation(state, &event.logical_key, event.repeat, is_synthetic, event.state == ElementState::Pressed,
        keep, quit_again, |state| prepare_keyboard_input(state, mods, &pressed),
        |state| state.reply_bar_key(bar_key_kind(&event.logical_key, event.repeat, modifiers), std::time::Instant::now()),
        |state, route| match route {
            InputRoute::Prompt(step) => confirm_quit_key(state, event_loop, step),
            InputRoute::Next(action, (texts, context, was_destroy_pending)) => {
                let key = KeyPress { event: &pressed, action, ctrl: modifiers.control_key(), alt: modifiers.alt_key(),
                    shift: modifiers.shift_key(), super_: modifiers.super_key() };
                let _ = route_key(state, event_loop, key, texts, context, was_destroy_pending);
            }
        });
}

/// A modifier, lock or mode key pressed alone (Control, Shift, Alt, Super, Meta, AltGraph, Fn, Hyper, ModeChange, Caps Lock,
/// Num Lock, Scroll Lock, Fn Lock, Symbol Lock): no binding, no line in the log and no change to the last-key cell. The quit
/// prompt ignores the same keys.
pub(in crate::ui) fn is_modifier_or_lock(key: &Key) -> bool {
    matches!(key, Key::Named(NamedKey::Control | NamedKey::Shift | NamedKey::Alt | NamedKey::Super | NamedKey::Meta
        | NamedKey::AltGraph | NamedKey::CapsLock | NamedKey::NumLock | NamedKey::ScrollLock | NamedKey::FnLock
        | NamedKey::SymbolLock | NamedKey::ModeChange | NamedKey::Fn | NamedKey::Hyper))
}

/// The raw-event boundary used by KeyboardInput and headless routing tests. The quit prompt takes a key first; then
/// the reply bar, if one is in view, takes it before any binding or pane (`bar` says whether it did).
pub(in crate::ui) fn input_continuation<S, P>(
    state: &mut S, logical: &Key, repeat: bool, synthetic: bool, pressed: bool, keep: Option<bool>, quit_again: bool,
    resolve: impl FnOnce(&mut S) -> (Option<Action>, P), bar: impl FnOnce(&mut S) -> bool,
    next: impl FnOnce(&mut S, InputRoute<P>),
) {
    if synthetic || !pressed { return; }
    if let Some(keep) = keep {
        next(state, InputRoute::Prompt(quit_prompt_step(keep, logical, repeat, quit_again)));
        return;
    }
    if is_modifier_or_lock(logical) { return; }
    let (action, prepared) = resolve(state);
    if bar(state) { return; }
    next(state, InputRoute::Next(action, prepared));
}

pub(in crate::ui) enum InputRoute<P> { Prompt(QuitPromptStep), Next(Option<Action>, P) }

fn prepare_keyboard_input(state: &mut State, modifiers: Modifiers, event: &Pressed) -> (Option<Action>, (KeyTexts, help::Context, Option<WsKey>)) {
    // Escape can restore layout before reaching the preview's pane handler.
    // While a session is held for placing, Escape lets it go and does nothing else.
    if state.projects.held().is_none() && state.focus_prompts.focus() == PaneFocus::Preview && event.logical_key == Key::Named(NamedKey::Escape) {
        state.shaped.clear_selection();
        state.pdf_select.clear();
    }
    // A real, non-synthetic keypress, past this point — presence
    // reporting (design point A) precedes and is independent of
    // whatever action this key resolves to below. A held key's repeats
    // are not new presses.
    state.report_presence(!event.repeat);
    if !event.repeat {
        state.projects.places().person_acted();
    }
    // Snapshot-and-clear the destroy arm. The D handler
    // re-arms on first press; any other key (cursor move,
    // mode switch, etc.) clears it, and the line that asked
    // for the second press goes with it. A held key's
    // repeats are no other key. Same pattern
    // as the now-retired exit-confirm.
    let armed = if event.repeat { None } else { state.selected.take_destroy_arm() };
    let was_destroy_pending = armed.map(|(target, line)| {
        state.unsay(&line);
        target
    });
    let ctrl = modifiers.ctrl;
    let alt = modifiers.alt;
    let shift = modifiers.shift;
    let super_ = modifiers.super_;
    let texts = key_texts(&event.logical_key, modifiers);
    let base_key = event.key_without_modifiers();
    let context = state.help_context();
    let action = context.resolve(&state.bindings, &event.logical_key, Some(&base_key), Modifiers { ctrl, alt, shift, super_ });
    (action, (texts, context, was_destroy_pending))
}

/// Whether a key types text: every key but a named one other than Space, and a character only in a chord that types
/// (`chord_types_text`, the window's one rule). Ctrl+k and Cmd+c (macOS) are chords, not text; a letter, a shifted letter,
/// a digit, Space, the Compose key (it marks a composed character, as a dead key does), a character typed with AltGr or Option, a dead key and an unidentified key are text.
pub(in crate::ui) fn key_types_text(logical: &Key, ctrl: bool, alt: bool, super_: bool) -> bool {
    match logical {
        Key::Named(NamedKey::Space | NamedKey::Compose) => chord_types_text(ctrl, alt, super_),
        Key::Named(_) => false,
        _ => chord_types_text(ctrl, alt, super_),
    }
}

/// What the last-key cell shows. Its text is private to this module and only `key_texts` makes one from a pressed key
/// (the one place that decides a typed key says `<typed>`); the one other constructor is `binding`, which takes a keymap
/// and an action and says the keymap's words for that action's chord, where the window shows a binding and no key was
/// pressed. Tests make one with `for_test`, which exists only under `cfg(test)`.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct KeyCell(String);

impl KeyCell {
    /// The keymap's own words for an action's chord, never a pressed key's.
    pub(in crate::ui) fn binding(bindings: &KeyBindings, action: Action) -> Self { Self(bindings.first_label(action)) }
    #[cfg(test)]
    pub(in crate::ui) fn for_test(label: &str) -> Self { Self(label.to_string()) }
    pub(in crate::ui) fn text(&self) -> &str { &self.0 }
}

/// What a log line may say of a key: its logged form and its label, made only by `key_texts`, and only for a key that
/// does not type text.
pub(in crate::ui) struct KeyLog { key: String, label: String }

impl KeyLog {
    pub(in crate::ui) fn key(&self) -> &str { &self.key }
    pub(in crate::ui) fn label(&self) -> &str { &self.label }
}

/// The cell's text and the log's words for a key (`key_texts`).
pub(in crate::ui) type KeyTexts = (KeyCell, Option<KeyLog>);

/// A key as the last-key cell and the log say it: its label, and its logged form, which is `None` for a key that types
/// text. The one place that decides: a typed key's cell says `<typed>` and it writes no log line at all, so a password
/// typed in any session leaves no character, no modifier and no repeat flag in the log; a key said as itself (Ctrl+k,
/// Enter, Escape, the arrows) keeps its line, and its cell says the chord, the held modifiers first as the key tables
/// write them (`Ctrl+=`, `Shift+Left`); the log's label is the key alone, the modifiers being fields of its line. Every log line that carries a key goes through here
/// (`typed_keys_are_never_logged_or_shown`, `no_log_line_names_a_key_but_through_key_texts`); the types hold the cell and the two lines that take a `KeyLog`: only this function makes either from a key.
pub(in crate::ui) fn key_texts(logical: &Key, modifiers: Modifiers) -> KeyTexts {
    if key_types_text(logical, modifiers.ctrl, modifiers.alt, modifiers.super_) {
        (KeyCell("<typed>".into()), None)
    } else {
        let label = key_label(logical);
        // A letter is written small, as a binding's label writes it: a capital reads as Shift.
        let key = if matches!(logical, Key::Character(s) if s.chars().count() == 1) { label.to_ascii_lowercase() } else { label.clone() };
        let cell = chord_words(modifiers, key, cfg!(target_os = "macos"));
        (KeyCell(cell), Some(KeyLog { key: format!("{logical:?}"), label }))
    }
}

/// Routes one keypress through the layers in their fixed order; `Break` ends the keypress, `Continue` hands it on.
fn route_key(state: &mut State, event_loop: &ActiveEventLoop, key: KeyPress<'_>, texts: KeyTexts, context: help::Context, was_destroy_pending: Option<WsKey>) -> ControlFlow<()> {
    let dismissed = state.focus_prompts.dismiss_stay_key(context.consumes_text());
    let covered = state.reply_bar.covered();
    covered_key_continuation(state, covered, dismissed, |state| state.window.request_redraw(), |state| {
        route_key_layers(state, event_loop, key, texts, context, was_destroy_pending)
    })
}

/// Under a dialog that covers an open reply bar, the dialog takes the key or the key is swallowed: a stayed notice
/// is dismissed (eaten or not), a leave's line takes none, and no pane under the covered bar gets one. With no
/// covered bar the key goes on as `stayed_key_continuation` says.
pub(in crate::ui) fn covered_key_continuation<S>(state: &mut S, covered: bool, dismissed: Option<bool>,
    redraw: impl FnOnce(&mut S), next: impl FnOnce(&mut S) -> ControlFlow<()>) -> ControlFlow<()> {
    stayed_key_continuation(state, dismissed, redraw, |state| if covered { Break(()) } else { next(state) })
}

pub(in crate::ui) fn stayed_key_continuation<S>(state: &mut S, dismissed: Option<bool>,
    redraw: impl FnOnce(&mut S), next: impl FnOnce(&mut S) -> ControlFlow<()>) -> ControlFlow<()> {
    if let Some(eaten) = dismissed {
        redraw(state);
        if eaten { return Break(()); }
    }
    next(state)
}

fn route_key_layers(state: &mut State, event_loop: &ActiveEventLoop, key: KeyPress<'_>, (label, logged): KeyTexts,
    context: help::Context, was_destroy_pending: Option<WsKey>) -> ControlFlow<()> {
    let KeyPress { event, ctrl, alt, shift, super_, .. } = key;
    state.held_press.press(event, key.action);
    // Before any binding runs: four keys typed in a pane that takes no text go to the agent pane instead.
    if state.burst_key(key, &context).is_break() {
        state.last_key = Some(label);
        state.window.request_redraw();
        return Break(());
    }
    help_key(state, key, context.clone())?;
    if state.held_press.repeat_ends_here(event, key.action) {
        return Break(());
    }

    if let Some(logged) = logged {
        tracing::debug!(
            key = %logged.key(),
            label = %logged.label(),
            repeat = event.repeat,
            ctrl,
            shift,
            alt,
            super_,
            "key pressed"
        );
    }
    if key.action == Some(Action::Cancel) && context.lets_go() && state.projects.held().is_some() {
        let held = state.projects.let_go();
        state.say_let_go(held, "");
        state.last_key = Some(label);
        return Break(());
    }
    window_chords(state, key, label.clone())?;
    quit_chord(state, event_loop, key)?;
    // Escape closes the Queue before it undoes a layer beneath it.
    if matches!(key.action, Some(Action::RestoreLayout | Action::ReturnNav)) && state.close_queue() {
        state.last_key = Some(label);
        return Break(());
    }
    navigation_chords(state, key, label.clone())?;
    // Maximise / restore the focused pane via Alt+= (maximise)
    // and Esc (restore) — defaults, overridable in the
    // keybindings file. The visible pane follows `focus`, so
    // Ctrl+Arrow while maximised swaps which pane is on screen —
    // what "I'm zoomed in but want to peek at another pane" wants.
    // Maximise is intercepted globally including LLM focus (user
    // picked pane-management consistency over forwarding Alt+= to
    // the shell). Restore is gated on `state.maximized` so Esc
    // only un-maximises when a pane is actually maximised —
    // otherwise Esc falls through to the pty / edit mode / etc.
    layout_chords(state, key, label.clone())?;
    drawer_chords(state, key, label.clone())?;
    // The overview's keys are the page's: one that reaches the window acts on no pane beneath it.
    if state.overview_has_keys() {
        if key.action == Some(Action::ReturnNav) && !event.repeat {
            state.set_focus(PaneFocus::NavTree);
        }
        state.last_key = Some(label);
        state.window.request_redraw();
        return Break(());
    }
    scroll_line_chords(state, key, label.clone())?;
    table_scroll_key(state, key, label.clone())?;
    // Focus-dispatched handling. NavTree = tree nav + mode
    // switches; Repl = code typing + Enter to submit. Preview
    // and Llm are passive today — Escape returns focus to the
    // tree so the user is never stranded with no input target.
    match state.focus_prompts.focus() {
        PaneFocus::NavTree => {
            nav_tree_key(state, key, label.clone(), was_destroy_pending)?;
        }
        PaneFocus::Repl => {
            drawer_pane_key(state, key, label.clone())?;
        }
        PaneFocus::Preview => {
            preview_key(state, key, label.clone())?;
        }
        PaneFocus::Llm => {
            agent_pane_key(state, key, label.clone())?;
        }
    }
    state.last_key = Some(label);
    state.window.request_redraw();
    Continue(())
}

#[cfg(test)]
#[path = "keypress_tests.rs"]
mod tests;
