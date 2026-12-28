//! Tests for the key-binding catalog: defaults, chord parsing, merging, literal-text and shifted punctuation.
use super::*;

/// Test helper: the modifiers `Primary` resolves to on this OS (Ctrl on
/// Windows/Linux, Cmd/Super on macOS) -- mirrors `Chord::parse`'s own
/// "primary" branch so tests stay honest about what a respelled default
/// actually requires on each platform.
#[cfg(test)]
fn primary() -> Modifiers {
    Modifiers {
        ctrl: !cfg!(target_os = "macos"),
        super_: cfg!(target_os = "macos"),
        ..Modifiers::default()
    }
}



#[test]
fn defaults_parse_clean() {
    // The defaults() unwraps must never fire — guard here.
    let _ = KeyBindings::defaults();
}

/// Ctrl with Alt is AltGr on Windows and types a character on several layouts; a bound chord wins over that rule, so no
/// default may be one (Alt with Shift or Super is not AltGr), but the two arrow chords of `workspace.first` and
/// `workspace.last` named below: an arrow types nothing, and the windowing library drops Ctrl and Alt from the modifiers
/// it reports while AltGr is held, so AltGr with an arrow is a plain arrow.
#[test]
fn no_default_chord_is_ctrl_or_primary_with_alt_but_the_two_arrow_chords() {
    let named_key_exceptions = ["Ctrl+Alt+ArrowLeft", "Ctrl+Alt+ArrowRight"];
    for spec in ACTIONS {
        for chord in spec.defaults {
            let parts: Vec<&str> = chord.split('+').collect();
            let ctrl = parts.contains(&"Primary") || parts.contains(&"Ctrl");
            assert!(
                !(ctrl && parts.contains(&"Alt")) || named_key_exceptions.contains(chord),
                "{} binds {chord}", spec.name
            );
        }
    }
}

#[test]
fn the_first_and_last_session_keys_are_ctrl_alt_arrows_in_the_workspace_scope() {
    use crate::ui::input::help::{Context, Pane};
    let b = KeyBindings::defaults();
    let ctrl_alt = Modifiers { ctrl: true, alt: true, ..Modifiers::default() };
    let resolve = |name: NamedKey, m: Modifiers, context: &Context| {
        b.resolve(&Key::Named(name), None, m, context.consumes_text(), |a| context.allows(a))
    };
    let shown = Context::default();
    assert_eq!(resolve(NamedKey::ArrowLeft, ctrl_alt, &shown), Some(Action::WorkspaceFirst));
    assert_eq!(resolve(NamedKey::ArrowRight, ctrl_alt, &shown), Some(Action::WorkspaceLast));
    // The cycle keys and the pane focus keys keep their chords: the modifiers are matched whole.
    assert_eq!(resolve(NamedKey::ArrowRight, Modifiers { shift: true, ..Modifiers::default() }, &shown), Some(Action::WorkspaceCycleNext));
    assert_eq!(resolve(NamedKey::ArrowLeft, primary(), &shown), Some(Action::FocusPaneLeft));
    // Whatever stops the cycle keys stops these: in the editor neither resolves.
    let editor = Context { editing: true, ..Context::default() };
    assert_ne!(resolve(NamedKey::ArrowLeft, Modifiers { shift: true, ..Modifiers::default() }, &editor), Some(Action::WorkspaceCyclePrev));
    assert_eq!(resolve(NamedKey::ArrowLeft, ctrl_alt, &editor), None);
    assert_eq!(resolve(NamedKey::ArrowRight, ctrl_alt, &editor), None);
    // Every pane that takes the cycle keys takes these.
    for pane in [Pane::Nav, Pane::Preview, Pane::Agent, Pane::Repl, Pane::Terminal, Pane::Chat] {
        let context = Context { pane, ..Context::default() };
        assert_eq!(
            context.allows(Action::WorkspaceFirst), context.allows(Action::WorkspaceCycleNext), "{pane:?}"
        );
        assert_eq!(context.allows(Action::WorkspaceLast), context.allows(Action::WorkspaceCyclePrev), "{pane:?}");
    }
}

#[test]
fn copy_as_one_line_is_primary_shift_l_in_the_agent_pane() {
    use crate::ui::input::help::{Context, Pane};
    let b = KeyBindings::defaults();
    let context = Context { pane: Pane::Agent, ..Context::default() };
    let resolve = |key: &str| {
        b.resolve(&Key::Character(key.into()), None, Modifiers { shift: true, ..primary() }, context.consumes_text(), |a| context.allows(a))
            .map(|a| a.spec().name)
    };
    assert_eq!(resolve("L"), Some("agent.copy_line"));
    assert_eq!(resolve("C"), Some("agent.copy"));
}

#[test]
fn preview_copy_selection_wins_only_its_two_chords_in_text_context() {
    use crate::ui::input::help::{Context, Pane};
    let b = KeyBindings::defaults();
    let context = Context { pane: Pane::Preview, file: Some("example.txt".into()), ..Context::default() };
    let resolve = |context: &Context, key: &str, modifiers| {
        b.resolve(&Key::Character(key.into()), None, modifiers, context.consumes_text(), |a| context.allows(a))
            .map(|a| a.spec().name)
    };
    for bits in 0..16 {
        let m = Modifiers { ctrl: bits & 1 != 0, alt: bits & 2 != 0, shift: bits & 4 != 0, super_: bits & 8 != 0 };
        for key in ["c", "C", "v", "y"] {
            let expected = key.eq_ignore_ascii_case("c") && !m.alt
                && m.ctrl == primary().ctrl && m.super_ == primary().super_;
            assert_eq!(resolve(&context, key, m) == Some("preview.copy_selection"), expected, "{key}, {m:?}");
        }
    }
    for other in [
        Context { pane: Pane::Nav, ..context.clone() },
        Context { pane: Pane::Agent, ..context.clone() },
        Context { pane: Pane::Repl, ..context.clone() },
        Context { image: true, ..context.clone() },
        Context { editing: true, ..context.clone() },
    ] {
        for shift in [false, true] {
            assert_ne!(resolve(&other, "c", Modifiers { shift, ..primary() }), Some("preview.copy_selection"));
        }
    }
    assert_eq!(resolve(&context, "y", primary()), Some("preview.copy_code"));
    assert_eq!(resolve(&context, "y", Modifiers::default()), None);
}

/// On a PDF page (the preview is in the image context) the copy chords copy the selected words: with words selected both
/// resolve to `preview.copy_selection`, ahead of the region copy that holds `Primary+c` there; with none, `Primary+c`
/// is still the region copy and `Primary+Shift+c` nothing; with the canvas over the page, in another pane or while editing, neither.
#[test]
fn a_pdf_page_with_words_selected_copies_them_with_the_copy_chords() {
    use crate::ui::input::help::{Context, Pane};
    let b = KeyBindings::defaults();
    let page = Context { pane: Pane::Preview, file: Some("a.pdf".into()), image: true, ..Context::default() };
    let resolve = |context: &Context, shift: bool| {
        b.resolve(&Key::Character("c".into()), None, Modifiers { shift, ..primary() }, context.consumes_text(), |a| context.allows(a))
            .map(|a| a.spec().name)
    };
    let selected = Context { pdf_text: true, ..page.clone() };
    assert_eq!((resolve(&selected, false), resolve(&selected, true)), (Some("preview.copy_selection"), Some("preview.copy_selection")));
    assert_eq!((resolve(&page, false), resolve(&page, true)), (Some("preview.capture_copy"), None));
    for other in [Context { canvas: true, ..selected.clone() }, Context { pane: Pane::Nav, ..selected.clone() }, Context { editing: true, ..selected.clone() }] {
        assert_ne!(resolve(&other, false), Some("preview.copy_selection"), "{other:?}");
    }
}

/// On a picture `c` alone sends the visible region to the agent and the copy chord copies the line that names it; neither
/// is the other's, so the copy chord never types into the agent pane and `c` never writes the clipboard. On a text file
/// the same chord is the selection's copy, and the region actions are not there at all.
#[test]
fn on_a_picture_the_capture_chord_sends_the_region_and_the_copy_chord_copies_it_and_a_text_file_keeps_its_copy() {
    use crate::ui::input::help::{Context, Pane};
    let b = KeyBindings::defaults();
    let resolve = |context: &Context, key: &str, m: Modifiers| {
        b.resolve(&Key::Character(key.into()), None, m, context.consumes_text(), |a| context.allows(a)).map(|a| a.spec().name)
    };
    let picture = Context { pane: Pane::Preview, file: Some("a.png".into()), image: true, ..Context::default() };
    assert_eq!(resolve(&picture, "A", Modifiers { shift: true, ..primary() }), Some("preview.capture"));
    assert_eq!(resolve(&picture, "c", Modifiers::default()), None);
    assert_eq!(resolve(&picture, "c", primary()), Some("preview.capture_copy"));
    let text = Context { pane: Pane::Preview, file: Some("a.txt".into()), ..Context::default() };
    assert_eq!(resolve(&text, "c", primary()), Some("preview.copy_selection"));
    assert_eq!(resolve(&text, "c", Modifiers::default()), None);
}

/// The catalog's order is dispatch precedence, and the PDF copy moved it only between actions that share no context: a
/// person's own binding of the code copy to the copy chord still wins over the selection copy in a markdown preview, as it
/// did before a PDF page could copy, and the code copy and the capture, which never share one, resolve as ever.
#[test]
fn the_copy_chord_bound_to_the_code_copy_still_resolves_to_it_in_a_markdown_preview() {
    use crate::ui::input::help::{Context, Pane};
    let mut b = KeyBindings::defaults();
    b.merge_text("preview.copy_code = \"Primary+c\"\n");
    let markdown = Context { pane: Pane::Preview, file: Some("notes.md".into()), ..Context::default() };
    let resolve = |b: &KeyBindings, context: &Context, key: &str| {
        b.resolve(&Key::Character(key.into()), None, primary(), context.consumes_text(), |a| context.allows(a)).map(|a| a.spec().name)
    };
    assert_eq!(resolve(&b, &markdown, "c"), Some("preview.copy_code"));
    let picture = Context { image: true, ..markdown.clone() };
    assert_eq!(resolve(&b, &picture, "c"), Some("preview.capture_copy"), "a picture's region copy keeps its chord");
    let defaults = KeyBindings::defaults();
    assert_eq!(resolve(&defaults, &markdown, "c"), Some("preview.copy_selection"));
    let order = |name: &str| ACTIONS.iter().position(|s| s.name == name).unwrap();
    assert!(order("preview.copy_code") < order("preview.copy_selection") && order("preview.copy_selection") < order("preview.capture_copy"));
}

/// The Chat drawer takes `Primary+k` alone, like its siblings `drawer.repl` (`Primary+j`), `drawer.terminal` and
/// `drawer.monitor`, in every context; `Primary+Shift+k` is `chat.setup`, the Chat tenant's channel picker, and resolves to
/// nothing in any other pane, and no other action holds either chord.
#[test]
fn primary_k_opens_the_chat_drawer_and_primary_shift_k_chooses_its_channel_in_the_chat_alone() {
    use crate::ui::input::help::{Context, Pane};
    let b = KeyBindings::defaults();
    let k = Key::Character("k".into());
    let shifted = Modifiers { shift: true, ..primary() };
    assert_eq!(b.resolve(&k, None, primary(), false, |_| true), Some(Action::ToggleChatDrawer));
    assert_eq!(b.resolve(&k, None, primary(), true, |_| true), Some(Action::ToggleChatDrawer));
    let pane = |pane| Context { pane, ..Context::default() };
    let setup = |p| {
        let context = pane(p);
        b.resolve(&k, None, shifted, context.consumes_text(), |a| context.allows(a)).map(|a| a.spec().name)
    };
    assert_eq!(setup(Pane::Chat), Some("chat.setup"));
    for p in [Pane::Repl, Pane::Terminal, Pane::Agent, Pane::Nav, Pane::Help, Pane::Monitor, Pane::Preview] {
        assert_eq!(setup(p), None, "{p:?}");
    }
    for chord in ["Primary+k", "Primary+Shift+k"] {
        let holders = ACTIONS.iter().filter(|s| s.defaults.iter().any(|d| d.eq_ignore_ascii_case(chord))).count();
        assert_eq!(holders, 1, "{chord}");
    }
}

/// A letter past ASCII is a letter: it names its Shift, by the word or by a capital alone, is written small, and matches the press whichever
/// form the system hands over. A web view can say no such key, so it takes none from a page.
#[test]
fn a_letter_past_ascii_is_a_letter() {
    let key = |s: &str| Key::Character(s.into());
    for (written, label, shift, ctrl) in [("ö", "ö", false, false), ("Ö", "Shift+ö", true, false), ("Shift+ö", "Shift+ö", true, false), ("Ctrl+Ö", "Ctrl+ö", false, true), ("Ctrl+Shift+ö", "Ctrl+Shift+ö", true, true)] {
        let chord = Chord::parse(written).expect("a chord");
        assert_eq!(chord.label(false), label, "{written}");
        assert_eq!(chord.to_view(), None, "{written}");
        for pressed in ["ö", "Ö"] {
            assert!(chord.matches(&key(pressed), ctrl, false, shift), "{written} on {pressed}");
            assert!(!chord.matches(&key(pressed), ctrl, false, !shift), "{written} on {pressed}, its Shift the other way");
        }
    }
}

#[test]
fn preview_reference_rows_match_catalog() {
    let manual = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/src/ref/keybindings.md"));
    for name in ["agent.copy", "agent.copy_line", "preview.copy_selection", "preview.capture", "preview.capture_copy", "preview.draw", "preview.ink_undo", "preview.ink_clear", "drawer.chat", "drawer.widgets", "widgets.next", "widgets.prev", "widgets.open", "widgets.large", "chat.latest", "chat.mark_older", "chat.mark_newer", "chat.thread_open", "chat.thread_close", "chat.open_image", "chat.copy_selection", "chat.setup", "chat.send", "chat.newline", "workspace.first", "workspace.last", "chat.next_posts", "home.toggle", "mode.projects", "projects.toggle", "queue.toggle", "quit", "projects.place", "projects.chat", "projects.chat_new", "projects.chat_claude", "projects.chat_codex", "session.destroy", "files.confirm_delete",
        "overview.queue", "overview.tasks", "overview.new_task", "overview.keys", "overview.task_done", "queue.next", "queue.previous", "queue.page.open", "queue.dismiss",
        "queue.page.close", "queue.page.line_down", "queue.page.line_up", "queue.page.page_down", "queue.page.page_up"] {
        let spec = ACTIONS.iter().find(|s| s.name == name).expect("preview action");
        let row = manual.lines().find(|line| line.starts_with(&format!("| `{name}` |"))).expect("manual row");
        let shortcuts = spec.defaults.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(" / ");
        assert_eq!(row, format!("| `{}` | {shortcuts} | {} |", spec.name, spec.detail));
    }
}

/// Enter and Shift+Enter belong to one action per context (D2, D3, K1): the Chat's post and newline reach the Chat alone,
/// and every other pane keeps its own, because catalog order is dispatch precedence. The Chat border names them.
#[test]
fn enter_and_shift_enter_resolve_in_every_context_and_the_chat_border_names_them() {
    use crate::ui::input::help::{border, Context, Pane};
    use winit::keyboard::NamedKey;
    let b = KeyBindings::defaults();
    let resolve = |context: &Context, shift: bool| {
        let m = Modifiers { shift, ..Modifiers::default() };
        b.resolve(&Key::Named(NamedKey::Enter), None, m, context.consumes_text(), |a| context.allows(a)).map(|a| a.spec().name)
    };
    let pane = |pane| Context { pane, ..Context::default() };
    let file = || Context { pane: Pane::Preview, file: Some("example.txt".into()), ..Context::default() };
    for (name, context, enter, shift_enter) in [
        ("Chat", pane(Pane::Chat), Some("chat.send"), Some("chat.newline")),
        ("Repl", pane(Pane::Repl), Some("repl.submit"), Some("repl.newline")),
        ("Nav", pane(Pane::Nav), Some("nav.open"), None),
        ("Help", pane(Pane::Help), Some("help.manual"), None),
        ("prompt", Context { prompt: true, ..pane(Pane::Nav) }, Some("input.confirm"), None),
        ("picker", Context { picker: true, ..pane(Pane::Nav) }, Some("session.create"), Some("session.create_bare")),
        ("editing", Context { editing: true, ..file() }, Some("edit.newline"), None),
        ("Preview", file(), None, None),
        ("Terminal", pane(Pane::Terminal), None, None),
        ("Monitor", pane(Pane::Monitor), None, None),
        ("Agent", pane(Pane::Agent), None, None),
    ] {
        assert_eq!((resolve(&context, false), resolve(&context, true)), (enter, shift_enter), "{name}");
    }
    let picker = Context { picker: true, ..pane(Pane::Nav) };
    let action = b.resolve(&Key::Named(NamedKey::Enter), None, primary(), picker.consumes_text(), |a| picker.allows(a));
    assert_eq!(action, Some(Action::SessionCreateCodex));
    let hint = format!("{} {}", b.first_label(Action::ChatSend), Action::ChatSend.spec().label);
    assert!(border(&pane(Pane::Chat), &b, 100).unwrap().starts_with(&hint), "the Chat border names Enter first");
}

/// The Primary+c chords belong to the Chat's copy in the Chat tenant alone (K1): the agent pane's, the Terminal's, the
/// REPL's and every other context's resolve as they did.
#[test]
fn the_chat_copy_chords_resolve_in_the_chat_tenant_alone() {
    use crate::ui::input::help::{Context, Pane};
    let b = KeyBindings::defaults();
    let mac = cfg!(target_os = "macos");
    let resolve = |context: &Context, shift: bool| {
        let m = Modifiers { ctrl: !mac, super_: mac, shift, ..Modifiers::default() };
        b.resolve(&Key::Character("c".into()), None, m, context.consumes_text(), |a| context.allows(a)).map(|a| a.spec().name)
    };
    let pane = |pane| Context { pane, ..Context::default() };
    assert_eq!((resolve(&pane(Pane::Chat), false), resolve(&pane(Pane::Chat), true)), (Some("chat.copy_selection"), Some("chat.copy_selection")));
    for p in [Pane::Repl, Pane::Terminal, Pane::Agent, Pane::Nav, Pane::Help, Pane::Monitor] {
        for shift in [false, true] {
            assert_ne!(resolve(&pane(p), shift), Some("chat.copy_selection"), "{p:?} {shift}");
        }
    }
}

#[test]
fn chord_parses_alt_equals() {
    let c = Chord::parse("Alt+=").unwrap();
    assert!(!c.ctrl);
    assert!(c.alt);
    assert_eq!(c.key, ChordKey::Char("=".into()));
}

#[test]
fn chord_parses_named() {
    let c = Chord::parse("Ctrl+ArrowRight").unwrap();
    assert!(c.ctrl);
    assert_eq!(c.key, ChordKey::Named(NamedKey::ArrowRight));
}

#[test]
fn chord_parses_function_key() {
    let c = Chord::parse("F11").unwrap();
    assert!(!c.ctrl && !c.alt && !c.shift);
    assert_eq!(c.key, ChordKey::Named(NamedKey::F11));
}

/// ADR 0034: the scalebar toggle is Primary+S (Ctrl on Windows/Linux, Cmd
/// on macOS; decided 2026-07-20, respelled 2026-09-18). Pin it
/// against the two neighbours that make it a live collision risk — bare `s`
/// is the Sessions-mode switch and Primary+Shift+S is the selfie — so a
/// future rebind can't silently make one of them fire the scalebar (or
/// vice versa).
#[test]
fn scalebar_toggle_is_ctrl_s_and_does_not_collide() {
    let b = KeyBindings::defaults();
    let s = Key::Character("s".into());

    // Primary+S fires the toggle.
    assert_eq!(
        b.resolve(&s, None, primary(), false, |_| true),
        Some(Action::PreviewScalebarToggle)
    );
    // Bare `s` does NOT (that's Sessions mode).
    assert!(!b.matches(Action::PreviewScalebarToggle, &s, false, false, false));
    // ...and bare `s` still reaches Sessions mode.
    assert!(b.matches(Action::ModeSessions, &s, false, false, false));
    // Primary+S must not fire Sessions mode.
    assert_ne!(b.resolve(&s, None, primary(), false, |_| true), Some(Action::ModeSessions));
    // Primary+Shift+S is the selfie, not the scalebar.
    assert_eq!(
        b.resolve(&s, None, Modifiers { shift: true, ..primary() }, false, |_| true),
        Some(Action::Selfie)
    );
}

#[test]
fn chord_parses_literal_plus_after_modifier() {
    // "Ctrl++" — the trailing literal '+' must survive the '+'-delimited
    // modifier split (the font-zoom-in chord on US layouts).
    let c = Chord::parse("Ctrl++").unwrap();
    assert!(c.ctrl && !c.alt && !c.shift);
    assert_eq!(c.key, ChordKey::Char("+".into()));
    let plus = Key::Character("+".into());
    assert!(c.matches(&plus, true, false, false));
}

#[test]
fn merge_overrides_default() {
    let mut b = KeyBindings::defaults();
    b.merge_text("[keys]\npane.maximize = \"Ctrl+m\"\n");
    let key = Key::Character("m".into());
    assert!(b.matches(Action::MaximizePane, &key, true, false, false));
    // Default Alt+= is replaced, not extended:
    let alt_eq = Key::Character("=".into());
    assert!(!b.matches(Action::MaximizePane, &alt_eq, false, true, false));
}

#[test]
fn merge_supports_list() {
    let mut b = KeyBindings::defaults();
    b.merge_text("pane.maximize = [\"Alt+=\", \"Ctrl+m\"]\n");
    let m = Key::Character("m".into());
    let eq = Key::Character("=".into());
    assert!(b.matches(Action::MaximizePane, &m, true, false, false));
    assert!(b.matches(Action::MaximizePane, &eq, false, true, false));
}

#[test]
fn restore_default_is_escape_not_alt_minus() {
    let b = KeyBindings::defaults();
    let esc = Key::Named(NamedKey::Escape);
    assert!(b.matches(Action::RestoreLayout, &esc, false, false, false));
    // Alt+- is no longer the restore binding.
    let minus = Key::Character("-".into());
    assert!(!b.matches(Action::RestoreLayout, &minus, false, true, false));
}

#[test]
fn unknown_action_ignored() {
    let mut b = KeyBindings::defaults();
    b.merge_text("nonsense.action = \"x\"\n");
    // Defaults still intact.
    let eq = Key::Character("=".into());
    assert!(b.matches(Action::MaximizePane, &eq, false, true, false));
}

#[test]
fn wide_preview_default_is_alt_plus_and_stays_off_maximize() {
    let b = KeyBindings::defaults();
    let plus = Key::Character("+".into());
    let eq = Key::Character("=".into());
    // Alt+Shift+= reports character "+" with shift held on US layouts;
    // the chord doesn't declare shift so both report states match.
    assert!(b.matches(Action::ToggleWidePreview, &plus, false, true, true));
    assert!(b.matches(Action::ToggleWidePreview, &plus, false, true, false));
    // Same keycap, unshifted: that's maximize, not wide-preview…
    assert!(!b.matches(Action::ToggleWidePreview, &eq, false, true, false));
    assert!(b.matches(Action::MaximizePane, &eq, false, true, false));
    // …and the shifted "+" must not fire maximize.
    assert!(!b.matches(Action::MaximizePane, &plus, false, true, true));
    // Ctrl++ is font zoom, not wide-preview.
    assert!(!b.matches(Action::ToggleWidePreview, &plus, true, false, false));
}

#[test]
fn selfie_default_is_ctrl_shift_s() {
    let b = KeyBindings::defaults();
    let s = Key::Character("S".into());
    let shift_primary = Modifiers { shift: true, ..primary() };
    assert_eq!(b.resolve(&s, None, shift_primary, false, |_| true), Some(Action::Selfie));
    // Lowercase (caps-lock / layouts that don't upcase) still matches.
    let lower = Key::Character("s".into());
    assert_eq!(b.resolve(&lower, None, shift_primary, false, |_| true), Some(Action::Selfie));
    // Primary without Shift must NOT trigger it.
    assert_ne!(b.resolve(&s, None, primary(), false, |_| true), Some(Action::Selfie));
}
#[test]
fn help_supports_control_question_mark_and_remapping() {
    let mut b = KeyBindings::defaults();
    let q = Key::Character("?".into());
    // The default differs by OS (finding 4, v0.6.5 macOS field
    // report): everywhere else it's Primary+? i.e. Ctrl+Shift+?; on
    // macOS it's the BARE Cmd+/ instead, because Cmd+Shift+/ is the
    // system's own reserved "Show Help menu" shortcut and never
    // reaches the app at all.
    if cfg!(target_os = "macos") {
        let cmd = Modifiers { super_: true, ..Modifiers::default() };
        assert_eq!(
            b.resolve(&Key::Character("/".into()), None, cmd, false, |_| true),
            Some(Action::ToggleHelp)
        );
        let reserved = Modifiers { super_: true, shift: true, ..Modifiers::default() };
        assert_ne!(
            b.resolve(&q, Some(&Key::Character("/".into())), reserved, false, |_| true),
            Some(Action::ToggleHelp)
        );
    } else {
        let default_mods = Modifiers { shift: true, ..primary() };
        assert_eq!(
            b.resolve(&q, Some(&Key::Character("/".into())), default_mods, false, |_| true),
            Some(Action::ToggleHelp)
        );
    }
    assert_ne!(b.resolve(&q, None, Modifiers::default(), false, |_| true), Some(Action::ToggleHelp));
    b.merge_text("help.toggle = \"Cmd+Shift+/\"");
    let cmd_shift = Modifiers {
        super_: true,
        shift: true,
        ..Modifiers::default()
    };
    assert_eq!(
        b.resolve(&q, Some(&Key::Character("/".into())), cmd_shift, false, |_| true),
        Some(Action::ToggleHelp)
    );
    // An override REPLACES the whole default chord list (finding 5):
    // once help.toggle is remapped, whichever OS-specific default it
    // used to resolve through no longer fires.
    if cfg!(target_os = "macos") {
        let cmd = Modifiers { super_: true, ..Modifiers::default() };
        assert_ne!(
            b.resolve(&Key::Character("/".into()), None, cmd, false, |_| true),
            Some(Action::ToggleHelp)
        );
    } else {
        let default_mods = Modifiers { shift: true, ..primary() };
        assert_ne!(
            b.resolve(&q, None, default_mods, false, |_| true),
            Some(Action::ToggleHelp)
        );
    }
    assert_eq!(b.labels_for(Action::ToggleHelp, true), "⇧⌘/");
}
#[test]
fn control_command_shift_and_text_case_are_distinct() {
    let b = KeyBindings::defaults();
    let c = crate::ui::input::help::Context {
        file: Some("fit.jl".into()),
        ..Default::default()
    };
    assert_eq!(
        b.resolve(
            &Key::Character("r".into()),
            None,
            primary(),
            false,
            |a| c.allows(a)
        ),
        Some(Action::RunFresh)
    );
    assert_eq!(
        b.resolve(
            &Key::Character("R".into()),
            None,
            Modifiers {
                shift: true,
                ..primary()
            },
            false,
            |a| c.allows(a)
        ),
        Some(Action::RunCurrent)
    );
    let image = crate::ui::input::help::Context {
        pane: crate::ui::input::help::Pane::Preview,
        image: true,
        ..Default::default()
    };
    // Bare Super+S: on macOS that IS Primary+S (the scalebar toggle's
    // own default, respelled 2026-09-18); everywhere else Super+S binds
    // nothing.
    assert_eq!(
        b.resolve(
            &Key::Character("s".into()),
            None,
            Modifiers {
                super_: true,
                ..Modifiers::default()
            },
            false,
            |a| image.allows(a)
        ),
        if cfg!(target_os = "macos") {
            Some(Action::PreviewScalebarToggle)
        } else {
            None
        }
    );
    assert_eq!(
        b.resolve(
            &Key::Character("S".into()),
            None,
            Modifiers { shift: true, ..primary() },
            false,
            |a| image.allows(a)
        ),
        Some(Action::Selfie)
    );
    assert_eq!(
        b.resolve(
            &Key::Named(NamedKey::ArrowUp),
            None,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
            false,
            |a| image.allows(a)
        ),
        Some(Action::PreviewPngZoomIn)
    );
}
#[test]
fn remapped_file_actions_and_conflicts_are_honest() {
    let mut b = KeyBindings::defaults();
    // Override with the same "Primary" spelling drawer.monitor's own
    // default now uses, so the collision holds on every OS (Ctrl+m on
    // Windows/Linux, Cmd+m on macOS) instead of only on the ones where
    // Primary still happens to mean Ctrl.
    b.merge_text("files.run_fresh = \"F8\"\npane.maximize = \"Primary+m\"");
    let c = crate::ui::input::help::Context {
        file: Some("fit.jl".into()),
        ..Default::default()
    };
    assert_eq!(
        b.resolve(&Key::Named(NamedKey::F8), None, Modifiers::default(), false, |a| c
            .allows(a)),
        Some(Action::RunFresh)
    );
    assert_eq!(
        b.resolve(
            &Key::Character("r".into()),
            None,
            Modifiers::default(),
            false,
            |a| c.allows(a)
        ),
        None
    );
    assert!(b
        .active_labels(Action::ToggleMonitorDrawer, false, |a| c.allows(a))
        .is_empty());
    assert_eq!(
        b.active_labels(Action::MaximizePane, false, |a| c.allows(a)).len(),
        1
    );
}
#[test]
fn option_letter_uses_layout_base_and_punctuation_keeps_identity() {
    let c = Chord::parse("Option+z").unwrap();
    assert!(c.matches_input(
        &Key::Character("Ω".into()),
        Some(&Key::Character("z".into())),
        Modifiers {
            alt: true,
            ..Modifiers::default()
        }
    ));
    assert!(!Chord::parse("Alt+=").unwrap().matches_input(
        &Key::Character("+".into()),
        Some(&Key::Character("=".into())),
        Modifiers {
            alt: true,
            shift: true,
            ..Modifiers::default()
        }
    ));
    let mut b = KeyBindings::defaults();
    b.merge_text("help.toggle = [\"Ctrl+,\", \"#\"] # comment");
    assert_eq!(b.labels_for(Action::ToggleHelp, false), "Ctrl+, / #");
}

/// macOS Option transforms non-letter keys too (⌥= delivers "≠", base
/// "="), so `pane.maximize` (Alt+=) needs the layout base on that OS.
/// `matches_input_on`'s explicit `mac` argument lets this run on any
/// host: pass `true` for the branch macOS gets, `false` for the branch
/// every other OS gets (they must both hold, since CI only runs Linux).
#[test]
fn option_equals_uses_layout_base_on_macos_only() {
    let c = Chord::parse("Alt+=").unwrap();
    let ne = Key::Character("≠".into());
    let base = Some(Key::Character("=".into()));
    let alt = Modifiers { alt: true, ..Modifiers::default() };
    assert!(c.matches_input_on(&ne, base.as_ref(), alt, true));
    assert!(!c.matches_input_on(&ne, base.as_ref(), alt, false));
    // The existing negative case (Alt+= must not claim Alt+Shift+=)
    // holds either way -- Shift mismatches the chord on both branches.
    let alt_shift = Modifiers { alt: true, shift: true, ..Modifiers::default() };
    assert!(!c.matches_input_on(&ne, base.as_ref(), alt_shift, true));
}

/// ⌥⇧= delivers "±" on a Mac; this already fires on every OS today
/// through the pre-existing Windows shifted-base path (`us_shifted("=")
/// == "+"` against the base), not the new macOS-only branch above --
/// pinned here so that stays true once that branch exists alongside it.
#[test]
fn option_shift_equals_fires_via_shifted_base_on_every_os() {
    let c = Chord::parse("Alt++").unwrap();
    let pm = Key::Character("±".into());
    let base = Some(Key::Character("=".into()));
    let alt_shift = Modifiers { alt: true, shift: true, ..Modifiers::default() };
    assert!(c.matches_input_on(&pm, base.as_ref(), alt_shift, true));
    assert!(c.matches_input_on(&pm, base.as_ref(), alt_shift, false));
}

#[test]
fn primary_uses_frontend_os_and_control_never_becomes_command() {
    let primary = Chord::parse("Primary+p").unwrap();
    assert_eq!(primary.super_, cfg!(target_os = "macos"));
    assert_eq!(primary.ctrl, !cfg!(target_os = "macos"));
    let control = Chord::parse("Control+p").unwrap();
    assert!(control.ctrl && !control.super_);
    assert_eq!(control.label(true), "⌃p");
    let command = Chord::parse("Command+p").unwrap();
    assert!(command.super_ && !command.ctrl);
    assert_eq!(command.label(true), "⌘p");
    let win = Chord::parse("Win+p").unwrap();
    assert_eq!(win, command);
    assert_eq!(
        win.label(false),
        if cfg!(windows) { "Win+p" } else { "Super+p" }
    );
}

#[cfg(test)]
mod literal_text_tests {
    use super::*;
    use winit::keyboard::Key;

    /// Field case (2026-09-06): a machine's keybindings.toml binds bare `?`
    /// to help; after the Help rollout that override must not steal a typed
    /// `?` from a terminal or agent pane, while a chord with a modifier
    /// still fires there.
    #[test]
    fn a_bare_character_override_stays_text_where_the_pane_types() {
        let mut b = KeyBindings::defaults();
        b.merge_text("help.toggle = \"?\"");
        let q = Key::Character("?".into());
        // Navigation focus: the override fires.
        assert_eq!(b.resolve(&q, None, Modifiers::default(), false, |_| true), Some(Action::ToggleHelp));
        // A text-consuming pane: the character is typed, nothing fires.
        assert_eq!(b.resolve(&q, None, Modifiers::default(), true, |_| true), None);
        // ...but a modified chord (Primary+t, the terminal drawer) still does.
        let t = Key::Character("t".into());
        assert_eq!(b.resolve(&t, None, primary(), true, |_| true), Some(Action::ToggleTerminalDrawer));
        // Help advertises accordingly: no label for the bare override in a text pane.
        assert!(b.active_labels(Action::ToggleHelp, true, |_| true).is_empty());
        assert!(!b.active_labels(Action::ToggleHelp, false, |_| true).is_empty());
    }
}

#[cfg(test)]
mod windows_shifted_punctuation_tests {
    use super::*;
    use winit::keyboard::Key;

    /// Field (2026-09-06), verbatim from a Windows frontend log: pressing
    /// Ctrl+Shift+/ delivers `Character("/")` with ctrl held -- never "?".
    /// The shipped default `Ctrl+?` must fire on it, and the unshifted chord
    /// `Ctrl+/` must not (the user typed "?").
    #[test]
    fn windows_delivers_the_unshifted_key_and_ctrl_question_still_fires() {
        let mut b = KeyBindings::defaults();
        // This test documents literal Windows delivery, independent of
        // whatever Primary resolves to on the OS actually running it --
        // bind the literal chord instead of relying on the (now
        // OS-resolved) default.
        b.merge_text("help.toggle = \"Ctrl+?\"");
        let slash = Key::Character("/".into());
        let ctrl_shift = Modifiers { ctrl: true, shift: true, ..Modifiers::default() };
        assert_eq!(
            b.resolve(&slash, Some(&slash), ctrl_shift, false, |_| true),
            Some(Action::ToggleHelp)
        );
        let mut c = KeyBindings::defaults();
        c.merge_text("preview.table_reset = \"Ctrl+/\"");
        // Ctrl+Shift+/ (typed "?") is NOT the unshifted chord...
        assert_ne!(c.resolve(&slash, Some(&slash), ctrl_shift, false, |_| true), Some(Action::TableReset));
        // ...but plain Ctrl+/ is, and it is not Help.
        let ctrl = Modifiers { ctrl: true, ..Modifiers::default() };
        assert_eq!(c.resolve(&slash, Some(&slash), ctrl, false, |_| true), Some(Action::TableReset));
        assert_ne!(b.resolve(&slash, Some(&slash), ctrl, false, |_| true), Some(Action::ToggleHelp));
    }

    /// Linux delivers the shifted symbol itself; unchanged there. macOS's
    /// own default is no longer Primary+? at all (finding 4, v0.6.5 macOS
    /// field report: Cmd+Shift+/ is the system's reserved Help-menu
    /// shortcut), so this only holds off-macOS; macOS gets its own
    /// assertion of the bare Cmd+/ it actually defaults to.
    #[test]
    fn a_directly_delivered_question_mark_still_matches() {
        let b = KeyBindings::defaults();
        if cfg!(target_os = "macos") {
            let slash = Key::Character("/".into());
            let cmd = Modifiers { super_: true, ..Modifiers::default() };
            assert_eq!(b.resolve(&slash, None, cmd, false, |_| true), Some(Action::ToggleHelp));
        } else {
            let q = Key::Character("?".into());
            let m = Modifiers { shift: true, ..primary() };
            assert_eq!(b.resolve(&q, Some(&Key::Character("/".into())), m, false, |_| true), Some(Action::ToggleHelp));
        }
    }
}

#[test]
fn load_layered_reads_the_file_sot_keybindings_names() {
    struct Restore(Option<std::ffi::OsString>);
    impl Drop for Restore {
        fn drop(&mut self) {
            match self.0.take() {
                Some(v) => std::env::set_var("SOT_KEYBINDINGS", v),
                None => std::env::remove_var("SOT_KEYBINDINGS"),
            }
        }
    }
    let _restore = Restore(std::env::var_os("SOT_KEYBINDINGS"));
    let dir = std::env::temp_dir().join(format!("sot-keybindings-pin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("keybindings.toml");
    std::fs::write(&file, "[keys]\npane.maximize = \"Ctrl+Alt+j\"\n").unwrap();
    let j = Key::Character("j".into());

    std::env::set_var("SOT_KEYBINDINGS", &file);
    let b = KeyBindings::load_layered();
    assert!(b.matches(Action::MaximizePane, &j, true, true, false));

    // A variable naming a missing file falls through to the later sources.
    std::env::set_var("SOT_KEYBINDINGS", dir.join("missing.toml"));
    let b = KeyBindings::load_layered();
    assert!(!b.matches(Action::MaximizePane, &j, true, true, false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Input class -> result of `strip_quotes`; the settings reader pins the same table.
#[test]
fn strip_quotes_table() {
    let table: &[(&str, &str)] = &[
        ("a", "a"),
        ("\"a\"", "a"),
        ("'a'", "a"),
        (" \"a\" ", "a"),
        (" a ", "a"),
        ("\"a'", "\"a'"),
        ("'a\"", "'a\""),
        ("\"", "\""),
        ("'", "'"),
        ("\"a\"b\"", "a\"b"),
        ("''x''", "'x'"),
        ("", ""),
        ("  ", ""),
        ("\"\"", ""),
        ("''", ""),
    ];
    for (input, want) in table {
        assert_eq!(strip_quotes(input), *want, "strip_quotes({input:?})");
        // The reader's paths: a bare value and a one-item list.
        assert_eq!(parse_value(input), vec![want.to_string()], "parse_value({input:?})");
        let listed = parse_value(&format!("[{input}]"));
        let want_list = if input.trim().is_empty() { vec![] } else { vec![want.to_string()] };
        assert_eq!(listed, want_list, "parse_value([{input:?}])");
    }
}

/// The quit chord is Ctrl+Shift+Q on every system and closes the window from every pane, a program's too. A picker, a prompt, an
/// editor or a confirmation has the keys first.
#[test]
fn ctrl_shift_q_quits_from_every_pane() {
    use crate::ui::input::help::{Confirmation, Context, Pane};
    let b = KeyBindings::defaults();
    let resolves = |c: &Context| {
        c.resolve(&b, &Key::Character("Q".into()), Some(&Key::Character("q".into())), Modifiers { ctrl: true, shift: true, ..Modifiers::default() }) == Some(Action::Quit)
    };
    for pane in [Pane::Nav, Pane::Preview, Pane::Repl, Pane::Monitor, Pane::Chat, Pane::Help, Pane::Agent, Pane::Terminal] {
        assert!(resolves(&Context { pane, ..Context::default() }), "Ctrl+Shift+Q in the {pane:?} pane");
    }
    assert!(resolves(&Context::web_chords()), "Ctrl+Shift+Q in a page");
    for (what, c) in [
        ("a picker", Context { pane: Pane::Nav, picker: true, ..Context::default() }),
        ("a prompt", Context { pane: Pane::Nav, prompt: true, ..Context::default() }),
        ("the editor", Context { pane: Pane::Preview, editing: true, ..Context::default() }),
        ("a confirmation", Context { pane: Pane::Preview, confirmation: Confirmation::Delete, ..Context::default() }),
    ] {
        assert!(!resolves(&c), "Ctrl+Shift+Q with {what} open");
    }
}

/// The Queue's key is a window key, Ctrl+Q on every system: every pane gives it up, a program's, the editor and a page included,
/// and a question, a prompt or the folder picker keeps its own keys.
#[test]
fn ctrl_q_is_the_queues_key_in_every_pane() {
    use crate::ui::input::help::{Confirmation, Context, Pane};
    let spec = Action::QueueToggle.spec();
    assert_eq!((spec.name, spec.defaults, spec.scope), ("queue.toggle", &["Ctrl+q"][..], Scope::Global));
    let b = KeyBindings::defaults();
    let resolves = |c: &Context| {
        c.resolve(&b, &Key::Character("q".into()), None, Modifiers { ctrl: true, ..Modifiers::default() })
    };
    for pane in [Pane::Nav, Pane::Preview, Pane::Repl, Pane::Monitor, Pane::Chat, Pane::Help, Pane::Agent, Pane::Terminal] {
        assert_eq!(resolves(&Context { pane, ..Context::default() }), Some(Action::QueueToggle), "the {pane:?} pane");
    }
    let editor = Context { pane: Pane::Preview, editing: true, ..Context::default() };
    assert_eq!((resolves(&Context::web_chords()), resolves(&editor)), (Some(Action::QueueToggle), Some(Action::QueueToggle)), "a page and the editor");
    for c in [
        Context { picker: true, ..Context::default() },
        Context { prompt: true, ..Context::default() },
        Context { confirmation: Confirmation::Discard, ..editor },
    ] {
        assert_eq!(resolves(&c), None, "{c:?}");
    }
}

/// The Widgets drawer's key acts in every pane, a program's, a page's and the editor among them; its mark and Enter in its
/// drawer alone. A person who gives the drawer another chord gives the program its key back.
#[test]
fn primary_w_is_the_widgets_drawers_key_in_every_pane() {
    use crate::ui::input::help::{Context, Pane};
    let press = |b: &KeyBindings, c: &Context, key: Key, primary: bool| {
        let mac = cfg!(target_os = "macos");
        c.resolve(b, &key, None, Modifiers { ctrl: primary && !mac, super_: primary && mac, ..Modifiers::default() }).map(|a| a.spec().name)
    };
    let (b, w) = (KeyBindings::defaults(), || Key::Character("w".into()));
    let panes = [Pane::Nav, Pane::Preview, Pane::Repl, Pane::Monitor, Pane::Chat, Pane::Widgets, Pane::Help, Pane::Agent, Pane::Terminal];
    let editor = Context { pane: Pane::Preview, editing: true, ..Context::default() };
    for c in panes.map(|pane| Context { pane, ..Context::default() }).into_iter().chain([Context::web_chords(), editor]) {
        assert_eq!(press(&b, &c, w(), true), Some("drawer.widgets"), "{c:?}");
        let mark = [NamedKey::ArrowRight, NamedKey::ArrowLeft, NamedKey::ArrowDown, NamedKey::ArrowUp, NamedKey::Enter].map(|key| press(&b, &c, Key::Named(key), false));
        let inside = [Some("widgets.next"), Some("widgets.prev"), Some("widgets.down"), Some("widgets.up"), Some("widgets.open")];
        if c.pane == Pane::Widgets { assert_eq!(mark, inside) } else { assert!(mark.iter().zip(inside).all(|(a, b)| *a != b), "{c:?}: {mark:?}") }
    }
    let mut moved = KeyBindings::defaults();
    moved.merge_text("[keys]\ndrawer.widgets = \"F9\"\n");
    let agent = Context { pane: Pane::Agent, ..Context::default() };
    assert_eq!((press(&moved, &agent, w(), true), press(&moved, &agent, Key::Named(NamedKey::F9), false)), (None, Some("drawer.widgets")));
}

/// A person's keys file goes on working: the quit bound to Ctrl+Q, as the old default and the example file had it, closes the window with it
/// (from a program's pane too) and the Queue then has no key until it is given one; any other action bound to either chord has it in
/// its own pane, and elsewhere the chord is the window's; and either action moves to the chord it is given.
#[test]
fn a_keys_file_that_names_either_action_or_either_chord_goes_on_working() {
    use crate::ui::input::help::{Context, Pane};
    let (q, shift_q) = (Modifiers { ctrl: true, ..Modifiers::default() }, Modifiers { ctrl: true, shift: true, ..Modifiers::default() });
    let resolves = |file: &str, pane: Pane, key: &str, m: Modifiers| {
        let mut b = KeyBindings::defaults();
        b.merge_text(file);
        Context { pane, ..Context::default() }.resolve(&b, &Key::Character(key.into()), Some(&Key::Character(key.into())), m).map(|a| a.spec().name)
    };
    for pane in [Pane::Nav, Pane::Agent] {
        for (file, on_q, on_shift_q) in [
            ("", Some("queue.toggle"), Some("quit")),
            ("quit = \"Ctrl+q\"\n", Some("quit"), None),
            ("quit = \"Alt+F4\"\n", Some("queue.toggle"), None),
            ("queue.toggle = \"Alt+q\"\n", None, Some("quit")),
            ("quit = \"Ctrl+q\"\nqueue.toggle = \"Ctrl+Shift+q\"\n", Some("quit"), Some("queue.toggle")),
            ("view.selfie = \"Ctrl+q\"\n", Some("view.selfie"), Some("quit")),
        ] {
            assert_eq!((resolves(file, pane, "q", q), resolves(file, pane, "q", shift_q)), (on_q, on_shift_q), "{pane:?}, {file:?}");
        }
        let own = if pane == Pane::Agent { "agent.copy" } else { "quit" };
        assert_eq!(resolves("agent.copy = \"Ctrl+Shift+q\"\n", pane, "q", shift_q), Some(own), "{pane:?}: another action's own chord");
    }
}

/// The Chat border names the chord that changes the channel after the draft's keys, and, while the channel picker is open (where
/// Enter picks, not posts), names none of the draft's.
#[test]
fn the_chat_border_names_the_chord_and_goes_quiet_while_the_picker_is_open() {
    use crate::ui::input::help::{border, Context, Pane};
    let b = KeyBindings::defaults();
    let chat = Context { pane: Pane::Chat, ..Context::default() };
    let shown = border(&chat, &b, 200).unwrap();
    assert!(shown.contains(&format!("{} {}", b.first_label(Action::ChatSetup), Action::ChatSetup.spec().label)), "{shown}");
    let picking = border(&Context { chat_picking: true, ..chat }, &b, 200).unwrap();
    assert!(!picking.contains("Post") && !picking.contains(&Action::ChatSetup.spec().label.to_string()), "{picking}");
}

/// The rule for every key name a person reads: a letter key is written small after its modifier (`Ctrl+Shift+k`, `⌘c`), since a
/// capital reads as Shift; a named key keeps its form. The rule finds each way a capital is written, and none of the fine ones.
#[test]
fn the_capital_key_rule_finds_a_planted_capital() {
    let texts = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for planted in ["press Ctrl+Shift+K to move", "Cmd+C", "open it (Ctrl+Shift+K, or Cmd+Shift+K on a Mac)", "Ctrl+V  paste", "{x} Alt+K.", "Primary+K", "Win+K",
        "Super+Shift+K", "⌘Q", "⌃⇧K to move", "Ctrl+Q"] {
        assert_eq!(key_name_capitals(&texts(&[planted])).len(), 1, "{planted}");
    }
    for fine in ["press Ctrl+Shift+k to move", "Cmd+c", "Shift+Enter  Esc", "Ctrl+Shift+k, or Cmd+Shift+k", "Ctrl+K2", "Cmd+Kx", "⌘q", "⌃p", "Ctrl+?", "Ctrl+Shift+PageUp",
        "F5  Ctrl+F5", "Shift+ArrowDown", "Ctrl+Alt+Delete"] {
        assert!(key_name_capitals(&texts(&[fine])).is_empty(), "{fine}");
    }
}

/// No key name anywhere in the window has a capital letter key after a modifier: not a default binding's label (on either
/// notation, Help and every pane's hint border read it from `Chord::label`), not an action's name or description, and not
/// a word the window's own code spells by hand, which is every string literal in the frontend's product source.
#[test]
fn no_key_name_in_the_window_has_a_capital_letter_key() {
    use crate::ui::input::help::{border, Context, Pane};
    let b = KeyBindings::defaults();
    let mut texts = Vec::new();
    for spec in ACTIONS {
        for mac in [false, true] {
            texts.push(b.labels_for(spec.action, mac));
        }
        texts.push(spec.label.to_string());
        texts.push(spec.detail.to_string());
    }
    // The hint border of every pane, as the Help overlay and drawer name the same chords.
    for pane in [Pane::Nav, Pane::Preview, Pane::Repl, Pane::Agent, Pane::Terminal, Pane::Monitor, Pane::Chat, Pane::Help] {
        texts.push(border(&Context { pane, ..Context::default() }, &b, 300).unwrap());
    }
    // A binding a person spells with capitals is still shown small.
    for spelled in ["Ctrl+K", "Primary+Shift+S", "Shift+D", "R"] {
        let chord = Chord::parse(spelled).unwrap();
        texts.extend([chord.label(false), chord.label(true)]);
    }
    assert_eq!(key_name_capitals(&texts), Vec::<String>::new(), "a labeled key");

    let mut literals = Vec::new();
    let mut folders = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
                // Comment lines and trailing comments are not shown; what is between the quotes of the rest is.
                let code: String = std::fs::read_to_string(&path)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.trim_start().starts_with("//"))
                    .map(|l| l.split(" //").next().unwrap_or("").replace("'\"'", "").replace("\\\"", ""))
                    .collect::<Vec<_>>()
                    .join("\n");
                for (i, piece) in code.split('"').enumerate() {
                    if i % 2 == 1 && key_name_capitals(&[piece.to_string()]).len() == 1 {
                        literals.push(format!("{}: {piece}", path.display()));
                    }
                }
            }
        }
    }
    assert!(literals.is_empty(), "a capital letter key in a string a person reads:\n{}", literals.join("\n"));
}

/// The home key is a window key: one chord, the same in every pane (it is not bare text, so a pane that takes typed text
/// still gives it up, the agent pane and the Terminal drawer included), listed with the window's keys. It is Ctrl+H on every
/// system, Ctrl and not Primary, since Cmd+H hides the app on a Mac.
#[test]
fn home_toggle_is_a_window_key() {
    use crate::ui::input::help::{Context, Pane};
    let spec = Action::HomeToggle.spec();
    assert_eq!((spec.name, spec.defaults, spec.group, spec.scope), ("home.toggle", &["Ctrl+h"][..], "Window", Scope::Global));
    let b = KeyBindings::defaults();
    let ctrl = Modifiers { ctrl: true, ..Modifiers::default() };
    for pane in [Pane::Nav, Pane::Agent, Pane::Repl, Pane::Terminal, Pane::Preview, Pane::Chat, Pane::Monitor, Pane::Help] {
        let context = Context { pane, ..Context::default() };
        let key = Key::Character("h".into());
        assert_eq!(b.resolve(&key, Some(&key), ctrl, context.consumes_text(), |a| context.allows(a)), Some(Action::HomeToggle), "{pane:?}");
    }
    // the old chord is the home key no more, and Cmd+H stays the system's
    let (old, command) = (Modifiers { shift: true, ..primary() }, Modifiers { super_: true, ..Modifiers::default() });
    for m in [old, command] {
        assert_ne!(b.resolve(&Key::Character("h".into()), None, m, false, |a| Context::default().allows(a)), Some(Action::HomeToggle));
    }
}

/// A window key (Global scope) shadows every other action on its chord, because catalog order decides: no default of another
/// action may be the same chord, whatever its scope or its spelling (`Control+h` is `Ctrl+h`), with `Primary` read as Control
/// and as Command, so none is dead on either system. The one chord shared is the Projects mode's with Help's cheat sheet,
/// which no context allows together (`no_default_chord_is_shadowed_by_another_action_in_an_overlapping_scope`). The Projects page's own keys
/// are not the window's to run, and win over a window key while the page's title names their scope (`page_keys_tests.rs`).
#[test]
fn no_default_repeats_the_chord_of_a_window_key() {
    for primary in ["Ctrl", "Cmd"] {
        let parsed = |text: &str| Chord::parse(&text.replace("Primary", primary)).expect("a default parses");
        for window in ACTIONS.iter().filter(|s| s.scope == Scope::Global) {
            for chord in window.defaults {
                let window_chord = parsed(chord);
                let helps = |o: &ActionSpec| (window.name, o.name) == ("projects.toggle", "help.cheatsheet");
                for other in ACTIONS.iter().filter(|o| o.action != window.action && !helps(o) && o.scope.in_title().is_none()) {
                    if let Some(same) = other.defaults.iter().find(|d| parsed(d) == window_chord) {
                        panic!("{} repeats {chord} as {same}, the chord of the window key {}, with Primary as {primary}", other.name, window.name);
                    }
                }
            }
        }
    }
}

/// The view takes the chords the window resolved, on every OS: Primary is Ctrl or Command as the window's table reads it, an
/// override reaches the view, and a chord the view's form cannot say, or a bare key a page types, is not handed over.
#[test]
fn the_home_chord_converts_on_every_os() {
    use sot_webview::{Arrow, Chord as View, ChordKey as Key};
    let mut b = KeyBindings::defaults();
    assert_eq!(
        b.view_chords(Action::HomeToggle),
        [View { ctrl: true, alt: false, shift: false, super_: false, key: Key::Char('h') }],
        "the default, Ctrl on every OS"
    );
    b.merge_text("home.toggle = [\"Ctrl+Alt+ArrowLeft\", \"Cmd+Shift+H\", \"Alt+F5\", \"Ctrl+Enter\", \"j\", \"Ctrl+?\", \"Escape\"]\n");
    assert_eq!(
        b.view_chords(Action::HomeToggle),
        [
            View { ctrl: true, alt: true, shift: false, super_: false, key: Key::Arrow(Arrow::Left) },
            View { ctrl: false, alt: false, shift: true, super_: true, key: Key::Char('h') },
            View { ctrl: false, alt: true, shift: false, super_: false, key: Key::Function(5) },
            View { ctrl: true, alt: false, shift: true, super_: false, key: Key::Char('/') },
            View { ctrl: false, alt: false, shift: false, super_: false, key: Key::Escape },
        ],
        "an override reaches the view, a symbol as its unshifted key with Shift and Escape as itself; Enter has no form and a bare j is typed text"
    );
}

/// Editing starts with `Primary+e` in the preview pane alone: a bare `e` does nothing there, and the chord means nothing in a
/// prompt, the navigation pane or a drawer. In the editor the same chord is the exit, which Escape's `input.cancel` stays.
#[test]
fn primary_e_starts_the_edit_in_the_preview_and_stops_it_in_the_editor_and_a_bare_e_does_neither() {
    use crate::ui::input::help::{Context, Pane};
    let b = KeyBindings::defaults();
    let resolve = |context: &Context, key: &str, modifiers| {
        b.resolve(&Key::Character(key.into()), None, modifiers, context.consumes_text(), |a| context.allows(a))
            .map(|a| a.spec().name)
    };
    let preview = Context { pane: Pane::Preview, file: Some("example.txt".into()), editable: true, ..Context::default() };
    assert_eq!(resolve(&preview, "e", primary()), Some("preview.edit"));
    assert_eq!(resolve(&preview, "e", Modifiers::default()), None);
    let editor = Context { editing: true, ..preview.clone() };
    assert_eq!(resolve(&editor, "e", primary()), Some("edit.exit"));
    // At the discard question the chord answers as Escape does: discard and close.
    let asking = Context { confirmation: crate::ui::input::help::Confirmation::Discard, ..editor.clone() };
    assert_eq!(resolve(&asking, "e", primary()), Some("edit.confirm_discard"));
    for other in [
        Context { pane: Pane::Nav, prompt: true, ..preview.clone() },
        Context { pane: Pane::Nav, ..preview.clone() },
        Context { pane: Pane::Agent, ..preview.clone() },
        Context { pane: Pane::Repl, ..preview.clone() },
        Context { pane: Pane::Chat, ..preview.clone() },
        Context { picker: true, pane: Pane::Nav, ..preview.clone() },
    ] {
        assert_eq!(resolve(&other, "e", primary()), None, "{other:?}");
    }
    assert_eq!(resolve(&editor, "Escape", Modifiers::default()), None, "Escape is a named key, not a character");
}

/// A key that acts outside the window's own view (it runs, uploads, downloads, opens a browser, writes the clipboard or
/// the agent's input, or destroys a session) is a `Primary` chord in the panes that take no text, so fast typing there
/// runs none of them. Each such action's default is its chord, its chord resolves in its pane (the files view's
/// `Primary+r` starts the fresh run the bare `r` started), and the old bare keys run no binding there.
#[test]
fn the_keys_that_act_outside_the_window_are_primary_chords_and_their_bare_keys_run_nothing() {
    use crate::ui::input::help::{Context, Pane};
    use crate::ui::nav::Mode;
    let b = KeyBindings::defaults();
    let shift = Modifiers { shift: true, ..Modifiers::default() };
    let primary_shift = Modifiers { shift: true, ..primary() };
    let none = Modifiers::default();
    let jl = Context { pane: Pane::Nav, mode: Mode::Files, file: Some("fit.jl".into()), ..Context::default() };
    let qmd = Context { file: Some("a.qmd".into()), ..jl.clone() };
    let sessions = Context { mode: Mode::Sessions, session: true, file: None, ..jl.clone() };
    let png = Context { pane: Pane::Preview, file: Some("a.png".into()), image: true, ..Context::default() };
    let text = Context { pane: Pane::Preview, file: Some("a.md".into()), ..Context::default() };
    let resolve = |c: &Context, key: &str, m: Modifiers| {
        b.resolve(&Key::Character(key.into()), None, m, c.consumes_text(), |a| c.allows(a)).map(|a| a.spec().name)
    };
    // (context, action, its chord's key, with Shift)
    let projects = Context { mode: Mode::Projects, file: None, ..jl.clone() };
    let ended_or_session = Context { session: true, ..projects.clone() };
    let table: [(&Context, &str, &str, bool); 14] = [
        (&jl, "files.run_fresh", "r", false),
        (&jl, "files.run_current", "R", true),
        (&jl, "files.download", "D", true),
        (&jl, "files.upload", "u", false),
        (&jl, "file.open", "o", false),
        (&qmd, "file.execute", "G", true),
        (&jl, "file.docs", "W", true),
        (&sessions, "session.destroy", "X", true),
        (&projects, "projects.place", "P", true),
        (&projects, "projects.chat_new", "n", false),
        (&ended_or_session, "session.destroy", "X", true),
        (&png, "preview.capture", "A", true),
        (&text, "preview.copy_code", "y", false),
        (&jl, "files.copy_path", "c", false),
    ];
    for (c, name, key, with_shift) in table {
        let m = if with_shift { primary_shift } else { primary() };
        assert_eq!(resolve(c, key, m), Some(name), "{name}: its chord");
        let spec = ACTIONS.iter().find(|s| s.name == name).unwrap();
        assert!(spec.defaults.iter().all(|d| d.starts_with("Primary+")), "{name}: {:?}", spec.defaults);
    }
    let enter = |m: Modifiers| b.resolve(&Key::Named(winit::keyboard::NamedKey::Enter), None, m, false, |a| projects.allows(a)).map(|a| a.spec().name);
    assert_eq!((enter(primary()), enter(none)), (Some("projects.chat"), Some("nav.open")), "the key to a project's chat, and its bare key");
    // The capture belongs to the image scope: a text preview has no such chord.
    assert_eq!(resolve(&text, "A", primary_shift), None);
    for (c, key, m) in [(&jl, "r", none), (&jl, "R", shift), (&jl, "d", none), (&jl, "u", none), (&jl, "o", none),
                        (&jl, "W", shift), (&jl, "c", none), (&qmd, "O", shift), (&png, "c", none), (&text, "y", none),
                        (&sessions, "D", shift), (&projects, "P", shift), (&projects, "n", none), (&ended_or_session, "X", shift), (&projects, "X", primary_shift)] {
        assert_eq!(resolve(c, key, m), None, "bare {key} in {c:?}");
    }
}

/// No two actions that share a default chord are allowed in one context, so the catalog's order never decides between
/// them, except three older pairs that are named here. Contexts are every pane, nav mode, file kind and confirmation with
/// the flags that gate scopes: at most 8 x 5 x 3 x 6 x 2048 of them, all but 483 skipped before the check.
#[test]
fn no_default_chord_is_shadowed_by_another_action_in_an_overlapping_scope() {
    use crate::ui::input::help::{Confirmation, Context, Pane};
    use crate::ui::nav::Mode;
    use std::collections::BTreeMap;
    let mut by_chord: BTreeMap<&str, Vec<Action>> = BTreeMap::new();
    for spec in ACTIONS {
        for chord in spec.defaults {
            by_chord.entry(chord).or_default().push(spec.action);
        }
    }
    by_chord.retain(|_, actions| actions.len() > 1);
    assert_eq!(by_chord["Primary+n"], [Action::NewFile, Action::ProjectsChatNew], "a file is made in Files mode and a chat in Projects mode");
    let mut seen: BTreeMap<String, ()> = BTreeMap::new();
    for pane in [Pane::Nav, Pane::Preview, Pane::Repl, Pane::Terminal, Pane::Monitor, Pane::Chat, Pane::Agent, Pane::Help] {
        for mode in [Mode::Files, Mode::Modules, Mode::Sessions, Mode::Hosts, Mode::Projects] {
            for file in [None, Some("a.jl"), Some("a.qmd")] {
                for confirmation in [Confirmation::None, Confirmation::Delete, Confirmation::ChatStart, Confirmation::PlaceOpen, Confirmation::Discard, Confirmation::Stale] {
                    for bits in 0u32..2048 {
                        let on = |i: u32| bits & (1 << i) != 0;
                        // A flag only holds in the pane it belongs to: the preview's, the navigation pane's.
                        let preview_flags = on(0) || on(1) || on(2) || on(3) || on(6) || on(7);
                        let nav_flags = on(4) || on(5) || on(8);
                        if (preview_flags && pane != Pane::Preview) || (nav_flags && pane != Pane::Nav)
                            || (on(6) && (on(0) || on(1) || on(2) || on(3) || on(4) || on(5)))
                            || (on(1) && !on(0) && !on(2)) || (on(2) && on(0)) || (on(4) && on(5))
                            || (confirmation != Confirmation::None && bits != 0)
                            // A session is held in Projects mode only, whatever pane has the keys; a layer to undo is swept with it
                            // alone (outside it, and in Help, `pane.restore` comes before the pane's own Escape).
                            || (on(9) && (mode != Mode::Projects || on(4) || on(5) || on(6))) || (on(10) && (!on(9) || pane == Pane::Help))
                            || (pane != Pane::Nav && mode != Mode::Files && !on(9))
                        {
                            continue;
                        }
                        let c = Context {
                            pane, mode, file: file.map(Into::into), confirmation,
                            image: on(0), drawing: on(1), canvas: on(2), pages: on(3), picker: on(4), prompt: on(5),
                            editing: on(6), editable: on(7), session: on(8), placing: on(9), restore: on(10), ..Context::default()
                        };
                        for (chord, actions) in &by_chord {
                            let allowed: Vec<&str> = actions.iter().filter(|a| c.allows(**a)).map(|a| a.spec().name).collect();
                            if allowed.len() > 1 {
                                seen.insert(format!("{chord}: {}", allowed.join(" / ")), ());
                            }
                        }
                    }
                }
            }
        }
    }
    // the sweep holds Projects mode's two keys to its chats together, on a session's or an ended chat's row
    let row = Context { mode: Mode::Projects, session: true, ..Context::default() };
    assert!([Action::ProjectsChatNew, Action::SessionDestroy].iter().all(|a| row.allows(*a)));
    let found: Vec<String> = seen.into_keys().collect();
    assert!(found.is_empty(), "shadowed chords: {found:#?}");
}

/// `p` enters the Projects mode and Shift+p is the pin: the unshifted letter is no pin and the shifted one is no mode key.
#[test]
fn p_is_the_projects_mode_and_shift_p_is_the_pin() {
    let bindings = KeyBindings::defaults();
    let p = Key::Character("p".into());
    let any = |_: Action| true;
    let none = Modifiers::default();
    let shift = Modifiers { shift: true, ..none };
    assert_eq!(bindings.resolve(&p, Some(&p), none, false, any), Some(Action::ModeProjects));
    assert_eq!(bindings.resolve(&Key::Character("P".into()), Some(&p), shift, false, any), Some(Action::TogglePin));
    assert_eq!(bindings.resolve(&p, Some(&p), none, true, any), None, "a bare letter types where the pane takes text");
}

/// `Primary+p` is the window's key into Projects mode and out of it in every pane, in an editor and in a page, and acts once.
/// Help's cheat sheet keeps the chord there; a question, a prompt and the folder picker keep their own keys; and an action a
/// person binds to the chord wins it in its own pane alone.
#[test]
fn primary_p_is_the_key_into_the_projects_mode_and_out_of_it_but_in_help_and_at_a_question() {
    use crate::ui::input::help::{Confirmation, Context, Pane};
    let p = Key::Character("p".into());
    let of = |b: &KeyBindings, c: &Context| c.resolve(b, &p, Some(&p), primary()).map(|a| a.spec().name);
    let toggle = Some("projects.toggle");
    let mut b = KeyBindings::defaults();
    for pane in [Pane::Nav, Pane::Agent, Pane::Repl, Pane::Terminal, Pane::Preview, Pane::Chat, Pane::Monitor] {
        assert_eq!(of(&b, &Context { pane, ..Context::default() }), toggle, "{pane:?}");
    }
    let editor = Context { pane: Pane::Preview, editing: true, ..Context::default() };
    assert_eq!((of(&b, &editor), of(&b, &Context::web_chords())), (toggle, toggle), "an editor, and a page");
    assert_eq!(of(&b, &Context { pane: Pane::Help, ..Context::default() }), Some("help.cheatsheet"));
    for c in [
        Context { prompt: true, ..Context::default() },
        Context { picker: true, ..Context::default() },
        Context { prompt: true, confirmation: Confirmation::Delete, ..Context::default() },
        Context { confirmation: Confirmation::Discard, ..editor.clone() },
        Context { confirmation: Confirmation::Stale, ..editor },
    ] {
        assert_eq!(of(&b, &c), None, "{c:?}");
    }
    assert!(ACTIONS.iter().any(|s| Some(s.name) == toggle && !s.action.repeats()), "held, it acts once");
    b.merge_text("repl.history_prev = \"Primary+p\"\n");
    assert_eq!(of(&b, &Context { pane: Pane::Repl, ..Context::default() }), Some("repl.history_prev"));
    assert_eq!(of(&b, &Context { pane: Pane::Agent, ..Context::default() }), toggle);
}

/// The place key, the key to a project's chat and the one that starts another are primary chords of the navigation pane in Projects mode, with a session
/// held or not, and of nothing else: no other mode, no other pane, no page in the overview, no picker and no prompt. A held
/// chord acts once. The question that starts a chat has its two answers and Escape, the one that shows a place's whole address
/// its letter and Escape, and neither anything else of the pane's.
#[test]
fn the_projects_keys_are_primary_chords_of_the_projects_tree_and_act_once() {
    use crate::ui::input::help::{Confirmation, Context, Pane};
    use crate::ui::nav::Mode;
    use winit::keyboard::NamedKey;
    let b = KeyBindings::defaults();
    let none = Modifiers::default();
    let enter = Key::Named(NamedKey::Enter);
    let (p, big_p, n) = (Key::Character("p".into()), Key::Character("P".into()), Key::Character("n".into()));
    let at = |c: &Context, key: &Key, base: &Key, m: Modifiers| c.resolve(&b, key, Some(base), m).map(|a| a.spec().name);
    let keys = |c: &Context| (at(c, &big_p, &p, Modifiers { shift: true, ..primary() }), at(c, &enter, &enter, primary()), at(c, &n, &n, primary()));
    let tree = Context { pane: Pane::Nav, mode: Mode::Projects, ..Context::default() };
    let all = (Some("projects.place"), Some("projects.chat"), Some("projects.chat_new"));
    assert_eq!(keys(&tree), all);
    assert_eq!(keys(&Context { placing: true, ..tree.clone() }), all, "with a session held");
    assert_eq!(keys(&Context { mode: Mode::Files, ..tree.clone() }), (None, None, Some("files.new")), "Files mode");
    for (what, c) in [
        ("Sessions mode", Context { mode: Mode::Sessions, ..tree.clone() }),
        ("a page in the overview", Context { mode: Mode::Projects, ..Context::web_chords() }),
        ("the preview", Context { pane: Pane::Preview, ..tree.clone() }),
        ("the agent pane", Context { pane: Pane::Agent, ..tree.clone() }),
        ("a prompt", Context { prompt: true, ..tree.clone() }),
    ] {
        assert_eq!(keys(&c), (None, None, None), "{what}");
    }
    assert_eq!(keys(&Context { picker: true, ..tree.clone() }), (None, Some("session.create_codex"), None), "the picker keeps its own");
    // the end key, on a session's row or an ended chat's of this tree and of the Sessions tree, and nowhere else
    let big_x = Key::Character("X".into());
    let end = |c: &Context| at(c, &big_x, &Key::Character("x".into()), Modifiers { shift: true, ..primary() });
    let on_row = |mode| Context { mode, session: true, ..tree.clone() };
    assert_eq!([Mode::Projects, Mode::Sessions, Mode::Files].map(|mode| end(&on_row(mode))), [Some("session.destroy"), Some("session.destroy"), None]);
    assert_eq!((end(&tree), end(&Context { prompt: true, ..on_row(Mode::Projects) })), (None, None), "another row, and a prompt");
    let actions = [Action::SessionDestroy, Action::ProjectsPlace, Action::ProjectsChat, Action::ProjectsChatNew, Action::ProjectsChatClaude, Action::ProjectsChatCodex, Action::ProjectsOpenPlace];
    assert!(actions.iter().all(|a| !a.repeats()), "a held chord acts once");
    // the question
    let question = Context { prompt: true, confirmation: Confirmation::ChatStart, ..tree.clone() };
    assert_eq!(at(&question, &enter, &enter, none), Some("projects.chat_claude"));
    assert_eq!(at(&question, &enter, &enter, primary()), Some("projects.chat_codex"));
    let escape = Key::Named(NamedKey::Escape);
    assert_eq!(at(&question, &escape, &escape, none), Some("input.cancel"));
    for key in [&p, &Key::Character("y".into()), &Key::Named(NamedKey::ArrowDown)] {
        assert_eq!(at(&question, key, key, none), None, "{key:?} is no answer");
    }
    let address = Context { confirmation: Confirmation::PlaceOpen, ..question.clone() };
    let y = Key::Character("y".into());
    assert_eq!((at(&address, &y, &y, none), at(&address, &escape, &escape, none)), (Some("projects.open_place"), Some("input.cancel")));
    for (key, m) in [(&enter, none), (&enter, primary()), (&p, none)] {
        assert_eq!(at(&address, key, key, m), None, "{key:?} is no answer");
    }
    // Escape while a session is held: the tree's and the preview's, a page there included, and wherever a layer would go
    let held = Context { placing: true, ..tree.clone() };
    let page = Context { placing: true, mode: Mode::Projects, ..Context::web_chords() };
    for (what, c, want) in [
        ("nothing held", tree.clone(), None),
        ("the tree", held.clone(), Some("input.cancel")),
        ("the tree, a layer to undo", Context { restore: true, ..held.clone() }, Some("input.cancel")),
        ("a page in the overview", page, Some("input.cancel")),
        ("the agent pane", Context { pane: Pane::Agent, ..held.clone() }, None),
        ("the agent pane maximized", Context { pane: Pane::Agent, restore: true, ..held.clone() }, Some("input.cancel")),
        ("the question over it", Context { placing: true, ..question.clone() }, Some("input.cancel")),
    ] {
        assert_eq!(at(&c, &escape, &escape, none), want, "{what}");
    }
}
