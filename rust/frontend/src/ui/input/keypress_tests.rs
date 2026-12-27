use super::*;
use crate::ui::keybindings::{Scope, ACTIONS};

fn route(keep: Option<bool>, logical: Key, m: Modifiers, repeat: bool, synthetic: bool,
    pressed: bool, rebound: bool) -> (Option<QuitPromptStep>, usize, Vec<u8>) {
    route_q(keep, logical, m, repeat, synthetic, pressed, rebound, false)
}

fn route_q(keep: Option<bool>, logical: Key, m: Modifiers, repeat: bool, synthetic: bool,
    pressed: bool, rebound: bool, quit_again: bool) -> (Option<QuitPromptStep>, usize, Vec<u8>) {
    let mut bindings = KeyBindings::defaults();
    if rebound { bindings.merge_text("input.confirm = \"F11\""); }
    let mut prompts = FocusPrompts::new(PaneFocus::NavTree);
    if let Some(keep) = keep { prompts.ask_quit(keep); }
    let keep = prompts.quit_choice();
    let context = help::Context { prompt: keep.is_some(), ..Default::default() };
    let mut observed = (None, 0, Vec::new());
    input_continuation(&mut observed, &logical, repeat, synthetic, pressed, keep, quit_again,
        |_| (bindings.resolve(&logical, Some(&logical), m, context.consumes_text(), |a| context.allows(a)), ()),
        |_| false,
        |seen, route| match route {
            InputRoute::Prompt(step) => seen.0 = Some(step),
            InputRoute::Next(_, ()) => {
                seen.1 += 1;
                if let Key::Character(c) = &logical { seen.2.extend_from_slice(c.as_bytes()); }
            }
        });
    observed
}

fn modifiers() -> Modifiers { Modifiers { ctrl: false, alt: false, shift: false, super_: false } }

#[test]
fn quit_other_keys_cancel_and_are_consumed() {
    for keep in [false, true] {
        for key in [Key::Character("typed-fixture-text".into()), Key::Named(NamedKey::F12), Key::Named(NamedKey::Escape)] {
            let (step, calls, bytes) = route(Some(keep), key, modifiers(), false, false, true, false);
            assert_eq!(step, Some(QuitPromptStep::Cancel), "other key must cancel");
            assert_eq!((calls, bytes), (0, vec![]), "trigger reached downstream input");
        }
    }
}

#[test]
fn quit_enter_and_tab_use_identity_with_modifiers_and_rebindings() {
    for keep in [false, true] {
        for rebound in [false, true] {
            for bits in 0..16 {
                let m = Modifiers { ctrl: bits & 1 != 0, alt: bits & 2 != 0,
                    shift: bits & 4 != 0, super_: bits & 8 != 0 };
                for (key, want) in [(NamedKey::Tab, QuitPromptStep::Stay { keep: !keep }),
                    (NamedKey::Enter, QuitPromptStep::Leave(if keep { LeaveIntent::Keep } else { LeaveIntent::Close }))] {
                    let (step, calls, bytes) = route(Some(keep), Key::Named(key), m, false, false, true, rebound);
                    assert_eq!(step, Some(want), "logical Tab/Enter must win");
                    assert_eq!((calls, bytes), (0, vec![]));
                }
            }
        }
    }
}

/// A second Ctrl+Shift+Q is its modifiers' presses and then the chord: none changes the open question, so it stays open
/// instead of cancelling at the Ctrl and reopening at the Q.
#[test]
fn a_second_quit_chord_leaves_the_question_open() {
    for keep in [false, true] {
        for key in [NamedKey::Control, NamedKey::Shift, NamedKey::Alt, NamedKey::Super, NamedKey::Meta, NamedKey::AltGraph] {
            let seen = route(Some(keep), Key::Named(key), modifiers(), false, false, true, false);
            assert_eq!(seen, (Some(QuitPromptStep::Ignore), 0, vec![]), "a modifier alone changes nothing");
        }
        let ctrl = Modifiers { ctrl: true, ..modifiers() };
        let seen = route_q(Some(keep), Key::Character("q".into()), ctrl, false, false, true, false, true);
        assert_eq!(seen, (Some(QuitPromptStep::Ignore), 0, vec![]), "the chord is consumed and changes nothing");
        let seen = route_q(Some(keep), Key::Character("q".into()), modifiers(), false, false, true, false, false);
        assert_eq!(seen.0, Some(QuitPromptStep::Cancel), "a bare q is any other key");
    }
}

#[test]
fn raw_admission_and_repeat_controls() {
    for keep in [false, true] {
        for key in [Key::Named(NamedKey::Enter), Key::Named(NamedKey::Control), Key::Character("text".into())] {
            assert_eq!(route(Some(keep), key.clone(), modifiers(), false, true, true, false), (None, 0, vec![]));
            assert_eq!(route(Some(keep), key.clone(), modifiers(), false, false, false, false), (None, 0, vec![]));
            // Modifier repeats are rejected before the prompt at the parent; every accepted repeat ignores.
            let seen = route(Some(keep), key, modifiers(), true, false, true, false);
            assert!(seen.0.is_none() || seen.0 == Some(QuitPromptStep::Ignore));
            assert_eq!((seen.1, seen.2), (0, vec![]));
        }
    }
    assert_eq!(route(None, Key::Named(NamedKey::Control), modifiers(), false, false, true, false), (None, 0, vec![]));
    assert_eq!(route(None, Key::Character("text".into()), modifiers(), false, false, true, false), (None, 1, b"text".to_vec()));
}

/// Keys follow what is drawn on top. The quit dialog takes a key before the reply bar is asked, so an Enter given to
/// the dialog is never the bar's; a bar that is in view takes a key before any binding or pane; and once the dialog
/// closes the bar's wait starts again, so an Enter right after it sends nothing.
#[test]
fn the_quit_dialog_takes_a_key_before_the_reply_bar_and_the_bar_before_the_panes() {
    use std::time::{Duration, Instant};
    struct Seen { bar: ReplyBar, at: Instant, panes: usize, asked: usize, sent: usize, prompt: Option<QuitPromptStep> }
    let t0 = Instant::now();
    let mut seen = Seen { bar: ReplyBar::default(), at: t0, panes: 0, asked: 0, sent: 0, prompt: None };
    seen.bar.offer(ReplyOffer {
        host: "<host-b>".into(), workspace_id: "id-7".into(), handle: "repo__box".into(), name: "project".into(),
        line: "[sot-page] approve".into(),
    }, Sight::Whole(ratatui::layout::Rect::new(0, 0, 60, 9))).expect("the offer opens the bar");
    seen.bar.presented(t0);
    // Enter, as `keyboard_input` hands it: the bar reads the logical key, never a binding.
    let press = |seen: &mut Seen, quit: Option<bool>| {
        let enter = Key::Named(NamedKey::Enter);
        input_continuation(seen, &enter, false, false, true, quit, false, |_| (None, ()),
            |s| {
                s.asked += 1;
                match s.bar.key(bar_key_kind(&Key::Named(NamedKey::Enter), false, ModifiersState::empty()), s.at) {
                    BarKey::Pass => false,
                    BarKey::Send(_) => { s.sent += 1; true }
                    _ => true,
                }
            },
            |s, route| match route {
                InputRoute::Prompt(step) => s.prompt = Some(step),
                InputRoute::Next(..) => s.panes += 1,
            });
    };

    // The quit question opens at 5 s over an armed bar and takes the Enter; the bar is not asked.
    seen.bar.observe(Sight::Covered);
    seen.at = t0 + Duration::from_secs(6);
    press(&mut seen, Some(false));
    assert_eq!((seen.prompt.as_ref(), seen.asked, seen.panes, seen.sent),
        (Some(&QuitPromptStep::Leave(LeaveIntent::Close)), 0, 0, 0));

    // It closes at 8 s. An Enter 0.3 s later is the bar's, and sends nothing; no pane sees it.
    seen.bar.observe(Sight::Whole(ratatui::layout::Rect::new(0, 0, 60, 9)));
    seen.bar.presented(t0 + Duration::from_secs(8));
    seen.at = t0 + Duration::from_millis(8300);
    press(&mut seen, None);
    assert_eq!((seen.asked, seen.panes, seen.sent), (1, 0, 0));

    // A second after it came back, Enter sends once; the next Enter finds no bar and reaches the panes.
    seen.at = t0 + Duration::from_secs(9);
    press(&mut seen, None);
    assert_eq!((seen.asked, seen.panes, seen.sent), (2, 0, 1));
    seen.at = t0 + Duration::from_secs(10);
    press(&mut seen, None);
    assert_eq!((seen.asked, seen.panes, seen.sent), (3, 1, 1));
}

/// Under a dialog that covers an open reply bar, no key reaches a pane: a stayed notice is dismissed whether or not
/// the dismissal eats the key, and a leave's line, which takes no key, swallows it. With the bar not covered the key
/// goes on as before.
#[test]
fn nothing_reaches_a_pane_under_a_covered_bar() {
    use std::ops::ControlFlow::{Break, Continue};
    for dismissed in [None, Some(false), Some(true)] {
        let (mut redraws, mut panes) = (0, 0);
        let flow = covered_key_continuation(&mut (), true, dismissed, |_| redraws += 1, |_| { panes += 1; Continue(()) });
        assert_eq!((flow, panes, redraws), (Break(()), 0, usize::from(dismissed.is_some())), "{dismissed:?}");
    }
    let mut panes = 0;
    let flow = covered_key_continuation(&mut (), false, None, |_| (), |_| { panes += 1; Continue(()) });
    assert_eq!((flow, panes), (Continue(()), 1), "no covered bar: the key goes on");
}

/// The one rule of what a key log line and the last-key cell may say: a key that types text says `<typed>` in the cell and
/// has no log line (`None`); a chord that does not type, and a named key other than Space, are said as they are.
#[test]
fn typed_keys_are_never_logged_or_shown() {
    use winit::keyboard::{Key, NamedKey, NativeKey};
    let mac = cfg!(target_os = "macos");
    let ch = |c: &str| Key::Character(c.into());
    // (key, ctrl, alt, super_, typed). Shift changes nothing in the rule, so it has no column. A Super chord types
    // everywhere but on a Mac, where it is the Command chord.
    let rows: Vec<(Key, bool, bool, bool, bool)> = vec![
        (ch("x"), false, false, false, true), (ch("X"), false, false, false, true), (ch("7"), false, false, false, true),
        (ch(";"), false, false, false, true), (Key::Named(NamedKey::Space), false, false, false, true),
        (Key::Dead(Some('`')), false, false, false, true), (Key::Dead(None), false, false, false, true),
        (Key::Unidentified(NativeKey::Unidentified), false, false, false, true),
        (ch("x"), true, false, false, false), (ch("x"), true, true, false, true), (ch("x"), false, true, false, true),
        (ch("x"), false, false, true, !mac), (Key::Named(NamedKey::Space), true, false, false, false),
        (Key::Named(NamedKey::Enter), false, false, false, false), (Key::Named(NamedKey::Escape), true, true, true, false),
        (Key::Named(NamedKey::ArrowLeft), false, false, false, false), (Key::Named(NamedKey::F5), false, true, false, false),
        (Key::Named(NamedKey::Backspace), false, false, false, false), (Key::Named(NamedKey::Compose), false, false, false, true),
    ];
    for (key, ctrl, alt, super_, typed) in rows {
        // Shift changes nothing in the rule: each row is held with it and without it.
        for shift in [false, true] {
            let (label, logged) = key_texts(&key, Modifiers { ctrl, alt, shift, super_ });
            if typed {
                assert_eq!((label.text(), logged.is_some()), ("<typed>", false), "{key:?} {ctrl} {alt} {shift} {super_}");
            } else {
                assert_eq!(logged.as_ref().map(|l| l.label.as_str()), Some(key_label(&key).as_str()), "{key:?} {ctrl} {alt} {shift} {super_}");
                assert_eq!(logged.map(|l| l.key), Some(format!("{key:?}")), "{key:?} {ctrl} {alt} {shift} {super_}");
            }
        }
    }
}

/// What the last-key cell says of a key that types no text: the chord, its held modifiers first as the key tables write
/// them, so Ctrl+= does not read as a bare `=`. A key that types text says `<typed>` whatever else is held with it, and
/// Shift alone never makes a typed character a chord.
#[test]
fn the_cell_says_the_whole_chord_of_a_key_that_types_no_text() {
    use winit::keyboard::{Key, NamedKey};
    let ch = |c: &str| Key::Character(c.into());
    let named = |n: NamedKey| Key::Named(n);
    let none = Modifiers::default();
    let m = |ctrl, alt, shift, super_| Modifiers { ctrl, alt, shift, super_ };
    let rows: Vec<(Key, Modifiers, &str)> = vec![
        // bare keys that type text, with Shift or without: never the text itself
        (ch("a"), none, "<typed>"), (ch("A"), m(false, false, true, false), "<typed>"), (ch("7"), none, "<typed>"),
        (ch("="), none, "<typed>"), (ch("+"), m(false, false, true, false), "<typed>"), (named(NamedKey::Space), none, "<typed>"),
        // a character chord with Alt or with Ctrl and Alt types too (Option, AltGr)
        (ch("e"), m(false, true, false, false), "<typed>"), (ch("q"), m(true, true, false, false), "<typed>"),
        // chords with each modifier
        (ch("="), m(true, false, false, false), "Ctrl+="), (ch("-"), m(true, false, false, false), "Ctrl+-"),
        (ch("k"), m(true, false, true, false), "Ctrl+Shift+k"), (ch("K"), m(true, false, true, false), "Ctrl+Shift+k"),
        (named(NamedKey::Space), m(true, false, false, false), "Ctrl+Space"),
        // named keys, bare and with modifiers
        (named(NamedKey::Enter), none, "Enter"), (named(NamedKey::Escape), none, "Escape"), (named(NamedKey::ArrowUp), none, "Up"),
        (named(NamedKey::ArrowLeft), m(false, false, true, false), "Shift+Left"),
        (named(NamedKey::ArrowRight), m(true, false, false, false), "Ctrl+Right"),
        (named(NamedKey::ArrowUp), m(true, true, true, false), "Ctrl+Alt+Shift+Up"),
        (named(NamedKey::F5), m(false, true, false, false), "Alt+F5"),
        (named(NamedKey::Tab), m(false, false, true, false), "Shift+Tab"),
    ];
    // The chord rows are written in the key tables' words off a Mac; a Mac's glyphs are made by `chord_words`, below.
    for (key, mods, want) in rows {
        if want != "<typed>" && cfg!(target_os = "macos") { continue; }
        let (cell, _) = key_texts(&key, mods);
        assert_eq!(cell.text(), want, "{key:?} {mods:?}");
    }
    // A Super chord types on Linux and Windows and is the Command chord on a Mac.
    let (cell, logged) = key_texts(&ch("x"), m(false, false, false, true));
    if cfg!(target_os = "macos") { assert_eq!((cell.text(), logged.is_some()), ("\u{2318}x", true)); } else { assert_eq!((cell.text(), logged.is_some()), ("<typed>", false)); }
    // The words and the glyphs of a chord, from the one function that makes them.
    assert_eq!(chord_words(m(true, true, true, false), "x".into(), false), "Ctrl+Alt+Shift+x");
    assert_eq!(chord_words(m(true, false, true, false), "x".into(), true), "\u{2303}\u{21e7}x");
    // A chord's cell is never the character: no row above that types text shows one.
    for typed in ["a", "A", "7", "=", "+"] {
        for shift in [false, true] {
            let (cell, logged) = key_texts(&ch(typed), Modifiers { shift, ..none });
            assert_eq!((cell.text(), logged.is_some()), ("<typed>", false), "{typed} {shift}");
        }
    }
}

/// A tripwire, not a proof: a `tracing::` macro in the window's crate that names `logical_key`, `event.text`,
/// `text_with_all_modifiers` or `Key::Character` must have a `key_texts(` call in it, in the line the macro starts on or in
/// the two lines before that.
#[test]
fn no_log_line_names_a_key_but_through_key_texts() {
    let mut folders = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut scanned = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
                let code: String = std::fs::read_to_string(&path).unwrap().lines()
                    .filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
                let mut rest = code.as_str();
                while let Some(at) = rest.find("tracing::") {
                    rest = &rest[at + 9..];
                    let before: String = code[..code.len() - rest.len()].lines().rev().take(3).collect::<Vec<_>>().join("\n");
                    let Some(open) = rest.find('(') else { break };
                    if !rest[..open].ends_with('!') { continue; }
                    let (mut depth, mut end) = (0usize, rest.len());
                    for (i, c) in rest[open..].char_indices() {
                        match c { '(' => depth += 1, ')' => { depth -= 1; if depth == 0 { end = open + i; break; } } _ => {} }
                    }
                    let call = format!("{before}\n{}", &rest[open..end]);
                    scanned += 1;
                    let names_key = ["logical_key", "event.text", "text_with_all_modifiers", "Key::Character"].iter().any(|k| call.contains(k));
                    assert!(!names_key || call.contains("key_texts("), "{} logs a key but not through key_texts: {call}", path.display());
                }
            }
        }
    }
    assert!(scanned > 20, "the scan found only {scanned} log macros");
}

/// A lock or mode key pressed alone is dropped like a modifier: no route, so no line and no change to the last-key cell; under the
/// quit prompt it is ignored, so no prompt line either.
#[test]
fn a_lock_key_leaves_no_line_and_no_cell() {
    for named in [NamedKey::CapsLock, NamedKey::NumLock, NamedKey::ScrollLock, NamedKey::FnLock, NamedKey::SymbolLock,
        NamedKey::ModeChange, NamedKey::Fn, NamedKey::Hyper] {
        assert_eq!(route(None, Key::Named(named), modifiers(), false, false, true, false), (None, 0, vec![]), "{named:?}");
        let (step, calls, _) = route(Some(false), Key::Named(named), modifiers(), false, false, true, false);
        assert_eq!((step, calls), (Some(QuitPromptStep::Ignore), 0), "{named:?}");
    }
}

/// The chords a page in the preview takes are the defaults of the actions the one decider lets run there (the window's own
/// keys, Global, Quit and the session keys, and the preview pane's Escape), and every one of them converts to the view's form: none of those
/// actions is left out. The defaults are the bindings' own, so a platform's extra default (macOS's second fullscreen chord)
/// is counted too.
#[test]
fn every_default_window_chord_maps_to_a_view_chord() {
    let (bindings, context) = (KeyBindings::defaults(), help::Context::web_chords());
    let mut actions = 0;
    for spec in ACTIONS.iter().filter(|s| context.allows(s.action)) {
        assert!(matches!(spec.scope, Scope::Global | Scope::Quit | Scope::Restore | Scope::Reading | Scope::Workspace), "{} is not a window key", spec.name);
        assert!(bindings.chord_count(spec.action) >= spec.defaults.len(), "{} lost a catalog default", spec.name);
        assert_eq!(bindings.view_chords(spec.action).len(), bindings.chord_count(spec.action), "{} has a default the page cannot take", spec.name);
        actions += 1;
    }
    assert!(actions >= 20, "only {actions} actions are window keys");
    // a chord two actions share (Escape) is one chord of the view
    let mut each: Vec<sot_webview::Chord> = Vec::new();
    for chord in ACTIONS.iter().filter(|s| context.allows(s.action)).flat_map(|s| bindings.view_chords(s.action)) {
        if !each.contains(&chord) { each.push(chord); }
    }
    assert_eq!(bindings.view_chords_where(|a| context.allows(a)), each);
}

/// A chord the view tells from the page runs the action that names it: for every chord of every action a page in the
/// preview lets run (the chords the pane's border and the Help text name for it), the key the window builds from the told
/// chord (`Pressed::of_chord`) resolves, in the page's context, to an action that holds that chord. A symbol typed with
/// Shift (`Ctrl+?`) is the case that reads the key through the layout's pairs.
#[test]
fn every_chord_a_page_tells_runs_an_action_that_names_it() {
    let (bindings, context) = (KeyBindings::defaults(), help::Context::web_chords());
    let mut told = 0;
    for spec in ACTIONS.iter().filter(|s| context.allows(s.action)) {
        for chord in bindings.view_chords(spec.action) {
            let (pressed, mods) = Pressed::of_chord(chord).expect("a view chord is a key the table names");
            let resolved = bindings.resolve(&pressed.logical_key, Some(&pressed.key_without_modifiers()), mods, false, |a| context.allows(a));
            let holds = resolved.is_some_and(|a| bindings.view_chords(a).contains(&chord));
            assert!(holds, "{} told as {chord:?} resolved to {resolved:?}", spec.name);
            told += 1;
        }
    }
    assert!(told >= 20, "only {told} chords were told");
}

/// A page in the preview pane takes Escape from its view, as the preview pane's own, and runs it as the pane's Escape (it
/// undoes the maximized pane, then the wide preview, and with nothing to undo leaves the pane); the home page's view takes
/// only the home key, so its page keeps Escape.
#[test]
fn the_preview_pages_view_takes_escape_and_the_home_pages_does_not() {
    use sot_webview::{Chord, ChordKey};
    let (bindings, context) = (KeyBindings::defaults(), help::Context::web_chords());
    let escape = Chord { ctrl: false, alt: false, shift: false, super_: false, key: ChordKey::Escape };
    let preview = bindings.view_chords_where(|a| context.allows(a));
    assert_eq!(preview.iter().filter(|c| **c == escape).count(), 1, "the preview page's view takes Escape once");
    assert!(!bindings.view_chords(Action::HomeToggle).contains(&escape), "the home page's view takes Escape");
    let (pressed, mods) = Pressed::of_chord(escape).expect("Escape is a key the table names");
    let resolve = |restore| {
        let context = help::Context { restore, ..help::Context::web_chords() };
        bindings.resolve(&pressed.logical_key, Some(&pressed.key_without_modifiers()), mods, false, |a| context.allows(a))
    };
    assert_eq!(resolve(true), Some(Action::RestoreLayout), "with a layer to undo, Escape undoes it");
    assert_eq!(resolve(false), Some(Action::ReturnNav), "with none, Escape leaves the pane as in the text preview");
}

/// The preview page's view takes `pane.restore`'s own chords, whatever the two Escape actions are bound to: with
/// `view.return_nav` rebound Escape still reaches the view (the maximized pane is still undone from a page), and a chord
/// `pane.restore` is rebound to reaches it too.
#[test]
fn the_preview_pages_view_takes_pane_restores_chords_whatever_is_bound() {
    use sot_webview::{Chord, ChordKey};
    let context = help::Context::web_chords();
    let key = |ctrl, alt, key| Chord { ctrl, alt, shift: false, super_: false, key };
    let mut missing = Vec::new();
    for (text, wanted) in [
        ("view.return_nav = \"Ctrl+e\"", [key(false, false, ChordKey::Escape), key(true, false, ChordKey::Char('e'))]),
        ("pane.restore = \"Alt+r\"", [key(false, true, ChordKey::Char('r')), key(false, false, ChordKey::Escape)]),
    ] {
        let mut bindings = KeyBindings::defaults();
        bindings.merge_text(text);
        let chords = bindings.view_chords_where(|a| context.allows(a));
        missing.extend(wanted.into_iter().filter(|c| !chords.contains(c)).map(|c| format!("{text}: {c:?}")));
    }
    assert!(missing.is_empty(), "chords that did not reach the view: {missing:?}");
}

/// A chord the page tells is the key the table resolves to its own action in the page's pane, for every default: the
/// symbols (`Ctrl+?`, `Ctrl++`) and the arrows included. Escape is two actions' chord, and the first of them in the
/// catalog is the one it resolves to.
#[test]
fn a_page_chord_resolves_to_the_action_it_came_from() {
    let (bindings, context) = (KeyBindings::defaults(), help::Context::web_chords());
    for spec in ACTIONS.iter().filter(|s| context.allows(s.action)) {
        for chord in bindings.view_chords(spec.action) {
            let (pressed, mods) = Pressed::of_chord(chord).expect("a key the table names");
            let got = bindings.resolve(&pressed.logical_key, Some(&pressed.key_without_modifiers()), mods, false, |a| context.allows(a));
            let first = ACTIONS.iter().find(|s| context.allows(s.action) && bindings.view_chords(s.action).contains(&chord)).map(|s| s.action);
            assert_eq!(got, first, "{} as {chord:?}", spec.name);
        }
    }
}

/// A chord told by a page, its key still down when the keyboard comes to the window: the system's repeats of it are that press
/// going on, whatever their own flag says, and end; let go, its next press is a new one. So is a press of any other key.
#[test]
fn a_key_that_was_down_when_the_keyboard_came_is_no_new_press_until_it_is_let_go() {
    use winit::keyboard::KeyCode;
    let (p, t) = (PhysicalKey::Code(KeyCode::KeyP), PhysicalKey::Code(KeyCode::KeyT));
    let key = Key::Character("p".into());
    let pressed = |repeat| Pressed { logical_key: key.clone(), base: key.clone(), repeat };
    let act = Some(Action::ProjectsToggle);
    let mut held = HeldPress::default();
    held.press(&pressed(false), act);
    assert!(!held.goes_on(p, ElementState::Pressed, true), "the system's word that it is down");
    for _ in 0..3 {
        let repeat = held.goes_on(p, ElementState::Pressed, false);
        held.press(&pressed(repeat), act);
        assert!(repeat && held.repeat_ends_here(&pressed(repeat), act), "a repeat of the page's chord acted again");
    }
    assert!(!held.goes_on(t, ElementState::Pressed, false), "another key");
    held.goes_on(p, ElementState::Released, false);
    assert!(!held.goes_on(p, ElementState::Pressed, false), "pressed again after its release");
}
