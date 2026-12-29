use super::*;
#[test]
fn nav_title_and_default_mode() {
    assert_eq!(Context::default().mode, Mode::Files);
    for (mode, title) in [
        (Mode::Files, "Files"),
        (Mode::Modules, "Modules"),
        (Mode::Sessions, "Sessions"),
        (Mode::Hosts, "Hosts"),
    ] {
        let c = Context { pane: Pane::Nav, mode, ..Context::default() };
        assert_eq!(c.title(), title);
    }
}
#[test]
fn fade_holds_for_five_seconds_and_expires() {
    let start = Instant::now();
    let mut owner = super::super::layout_help::LayoutHelp::new(crate::ui::DrawerContent::Closed, false, false, false);
    owner.start_peek(Context::default(), start);
    let p = owner.peek().unwrap();
    assert_eq!(p.opacity(start + PEEK_HOLD), 1.0);
    assert!((p.opacity(start + PEEK_HOLD + PEEK_FADE / 2) - 0.5).abs() < 0.01);
    assert_eq!(p.opacity(start + PEEK_HOLD + PEEK_FADE), 0.0);
}
#[test]
fn pane_context_controls_actions_and_binding_search() {
    let mut b = KeyBindings::defaults();
    b.merge_text("preview.png.zoom_in = \"Cmd+z\"");
    let c = Context {
        pane: Pane::Preview,
        image: true,
        ..Context::default()
    };
    assert!(c.allows(Action::PreviewPngZoomIn));
    assert!(!c.allows(Action::RunFresh));
    assert!(!c.allows(Action::CopyCode));
    use crate::ui::input::layout_help::{LayoutHelp, HelpKey};
    use crate::ui::{DrawerContent, PaneFocus, Key};
    let mut owner = LayoutHelp::new(DrawerContent::Closed, false, false, false);
    owner.open_help(c.clone(), PaneFocus::Preview);
    owner.help_key(HelpKey { from: PaneFocus::Preview, logical_key: &Key::Character("zoom".into()), action: None,
        repeat: false, modifiers: crate::ui::Modifiers { ctrl: false, alt: false, shift: false, super_: false } }, c.clone(), PaneFocus::Repl, &b, Instant::now);
    let h = owner.help();
    assert!(h.actions(&b).contains(&Action::PreviewPngZoomIn));
    assert_eq!(h.context(), &c); // searching doesn't replace the origin context
    assert!(border(&c, &b, 100).unwrap().contains(&b.first_label(Action::PreviewPngZoomIn)));
}
/// A hidden folder (e.g. a Julia depot) is a legitimate workspace root,
/// so the picker must offer the same hidden toggle Files mode has --
/// and only Files mode among the nav modes.
#[test]
fn hidden_toggle_is_allowed_in_files_nav_and_in_the_picker_only() {
    let files = Context { pane: Pane::Nav, mode: Mode::Files, ..Context::default() };
    assert!(files.allows(Action::ToggleHidden));
    let picker = Context { pane: Pane::Nav, mode: Mode::Sessions, picker: true, ..Context::default() };
    assert!(picker.allows(Action::ToggleHidden));
    let modules = Context { pane: Pane::Nav, mode: Mode::Modules, ..Context::default() };
    assert!(!modules.allows(Action::ToggleHidden));
    let preview = Context { pane: Pane::Preview, ..Context::default() };
    assert!(!preview.allows(Action::ToggleHidden));
}

#[test]
fn input_and_pagination_suppress_unrelated_actions() {
    let c = Context {
        pane: Pane::Preview,
        image: true,
        pages: true,
        ..Context::default()
    };
    assert!(c.allows(Action::PageNext));
    assert!(!c.allows(Action::ScrollPageDown));
    let c = Context {
        pane: Pane::Nav,
        picker: true,
        ..Context::default()
    };
    assert!(c.allows(Action::SessionCreate));
    assert!(!c.allows(Action::Quit));
}
#[test]
fn border_is_whole_or_nothing_and_never_overflows() {
    let b = KeyBindings::defaults();
    // The label is OS-rendered (glyphs on macOS), so derive the expectation.
    let help = format!("{} Help", b.first_label(Action::ToggleHelp));
    let help_w = unicode_width::UnicodeWidthStr::width(help.as_str());
    for width in 0..100 {
        let s = border(&Context::default(), &b, width);
        assert_eq!(s.is_some(), width >= help_w, "{width} columns");
        assert!(s.is_none_or(|s| unicode_width::UnicodeWidthStr::width(s.as_str()) <= width));
    }
    assert_eq!(border(&Context::default(), &b, help_w), Some(help));
}
#[test]
fn confirmation_help_exposes_only_the_active_decision() {
    let mut c = Context {
        pane: Pane::Nav,
        prompt: true,
        confirmation: Confirmation::Delete,
        ..Default::default()
    };
    assert!(c.allows(Action::DeleteConfirm));
    assert!(!c.allows(Action::Confirm)); // Enter cancels deletion; it must not say confirm.
    assert!(!c.allows(Action::NavOpen));
    c.pane = Pane::Preview;
    c.editing = true;
    c.confirmation = Confirmation::Discard;
    assert!(c.allows(Action::DiscardConfirm));
    assert!(!c.allows(Action::Cancel)); // Escape now means discard, not cancel.
    assert!(!c.allows(Action::EditSave));
    c.confirmation = Confirmation::Stale;
    assert!(c.allows(Action::StaleReload));
    assert!(c.allows(Action::StaleKeep));
    assert!(!c.allows(Action::EditSave));
    assert!(!c.allows(Action::DiscardConfirm));
}

#[test]
fn annotation_editing_and_terminal_paging_match_the_active_view() {
    let c = Context {
        pane: Pane::Preview,
        editable: true,
        ..Default::default()
    };
    assert!(
        c.allows(Action::EditFile),
        "Annotations need not have a files-mode path"
    );
    for pane in [Pane::Agent, Pane::Terminal] {
        let mut c = Context {
            pane,
            ..Default::default()
        };
        assert!(c.allows(Action::ScrollPageUp));
        c.alternate_screen = true;
        assert!(!c.allows(Action::ScrollPageUp));
    }
}

#[test]
fn cheat_sheet_lists_every_action() {
    let b = KeyBindings::defaults();
    let html = cheat_sheet_html(&b);
    for spec in ACTIONS.iter() {
        assert!(html.contains(spec.name), "missing action {}", spec.name);
    }
}
#[test]
fn html_escape_covers_the_five_special_characters() {
    assert_eq!(
        html_escape("<script>&\"'"),
        "&lt;script&gt;&amp;&quot;&#39;"
    );
    assert_eq!(html_escape("plain text"), "plain text");
}

#[test]
fn the_drawing_keys_resolve_only_where_drawing_is() {
    use winit::keyboard::Key;
    let b = KeyBindings::defaults();
    let chars = |k: &str| Key::Character(k.into());
    let plain = crate::ui::Modifiers { ctrl: false, alt: false, shift: false, super_: false };
    let press = |c: &Context, key: &Key, m: crate::ui::Modifiers| b.resolve(key, Some(key), m, c.consumes_text(), |a| c.allows(a));
    let drawing = Context { pane: Pane::Preview, image: true, drawing: true, ..Context::default() };
    let image = Context { drawing: false, ..drawing.clone() };
    let text = Context { image: false, drawing: false, ..drawing.clone() };
    let editing = Context { editing: true, ..drawing.clone() };
    let nav = Context { pane: Pane::Nav, mode: Mode::Files, file: Some("a.png".into()), ..Context::default() };
    let primary = crate::ui::Modifiers { ctrl: !cfg!(target_os = "macos"), super_: cfg!(target_os = "macos"), ..plain };
    // `d` turns drawing on over an image only; Delete and the undo keys need drawing on as well.
    assert_eq!(press(&image, &chars("d"), plain), Some(Action::PreviewDraw));
    assert_eq!(press(&drawing, &chars("d"), plain), Some(Action::PreviewDraw));
    assert_ne!(press(&text, &chars("d"), plain), Some(Action::PreviewDraw));
    assert_ne!(press(&image, &chars("u"), plain), Some(Action::PreviewInkUndo));
    assert_eq!(press(&drawing, &chars("u"), plain), Some(Action::PreviewInkUndo));
    assert_eq!(press(&drawing, &chars("z"), primary), Some(Action::PreviewInkUndo));
    assert_eq!(press(&drawing, &Key::Named(winit::keyboard::NamedKey::Delete), plain), Some(Action::PreviewInkClear));
    assert_ne!(press(&image, &Key::Named(winit::keyboard::NamedKey::Delete), plain), Some(Action::PreviewInkClear));
    // Editing keeps its own Undo and Delete; the navigation pane keeps upload, download and delete.
    for (key, m) in [("u", plain), ("z", primary)] {
        assert_ne!(press(&editing, &chars(key), m), Some(Action::PreviewInkUndo));
    }
    assert_ne!(press(&editing, &Key::Named(winit::keyboard::NamedKey::Delete), plain), Some(Action::PreviewInkClear));
    let primary_shift = crate::ui::Modifiers { shift: true, ..primary };
    assert_eq!(press(&nav, &chars("D"), primary_shift), Some(Action::Download));
    assert_eq!(press(&nav, &chars("u"), primary), Some(Action::Upload));
    assert!(!nav.allows(Action::PreviewInkUndo) && !nav.allows(Action::PreviewInkClear) && !nav.allows(Action::PreviewDraw));
}

#[test]
fn the_canvas_key_is_the_previews_and_the_canvas_takes_the_images_and_the_texts_keys() {
    use winit::keyboard::Key;
    let b = KeyBindings::defaults();
    let shift_d = Key::Character("D".into());
    let shift = crate::ui::Modifiers { ctrl: false, alt: false, shift: true, super_: false };
    let press = |c: &Context| b.resolve(&shift_d, Some(&shift_d), shift, c.consumes_text(), |a| c.allows(a));
    let preview = Context { pane: Pane::Preview, ..Context::default() };
    // over text, over an image and over the canvas alike; not in the editor, nor in the tree (where Shift+d destroys)
    for c in [preview.clone(), Context { image: true, ..preview.clone() }, Context { canvas: true, drawing: true, ..preview.clone() }] {
        assert_eq!(press(&c), Some(Action::PreviewCanvas));
    }
    assert_ne!(press(&Context { editing: true, ..preview.clone() }), Some(Action::PreviewCanvas));
    assert_ne!(press(&Context { pane: Pane::Nav, mode: Mode::Sessions, session: true, ..Context::default() }), Some(Action::PreviewCanvas));
    // the canvas is neither text nor image, and its drawing keys are live
    let canvas = Context { canvas: true, drawing: true, image: true, pages: true, editable: true, ..preview };
    assert!(!canvas.allows(Action::PreviewUp) && !canvas.allows(Action::PreviewPngZoomIn) && canvas.allows(Action::PreviewInkUndo));
    // the page and edit keys do not reach the hidden preview
    assert!(!canvas.allows(Action::PageNext) && !canvas.allows(Action::EditFile));
}
/// The Widgets' key and Escape are named by what they do next, on the drawer's border and in Help: every session's from the drawer,
/// closed from the wall.
#[test]
fn the_widgets_key_and_escape_say_what_they_do_next() {
    let words = |wall| {
        let context = Context { pane: Pane::Widgets, wall, ..Context::default() };
        let hint = border_hints(&context, &KeyBindings::defaults(), 200);
        ([Action::ToggleWidgetsDrawer, Action::ReturnNav].map(|a| context.words(a).0), hint.contains("Every session"), hint.contains(" Close"))
    };
    assert_eq!(words(false), (["Every session", Action::ReturnNav.spec().label], true, false));
    assert_eq!(words(true), (["Close", "Close"], false, true));
    let enter = |no_cards| Context { pane: Pane::Widgets, no_cards, ..Context::default() }.words(Action::WidgetsOpen).0;
    assert_eq!([enter(false), enter(true)], ["Open the card", "Go to the session"], "where nothing draws a full card");
}
#[test]
fn the_chat_drawer_is_a_tenant_whose_keys_reach_no_repl_handler() {
    use crate::ui::{DrawerContent, PaneFocus};
    use crate::ui::input::global_keys::{line_scroll_target, LineScroll};
    // Every tenant: its pane, and who its keys, paste, wheel and line scroll reach.
    use DrawerContent::*;
    for (drawer, pane, input) in [
        (Closed, Pane::Repl, DrawerInput::Repl), (Repl, Pane::Repl, DrawerInput::Repl),
        (Terminal, Pane::Terminal, DrawerInput::Terminal), (Monitor, Pane::Monitor, DrawerInput::Inert),
        (Help, Pane::Help, DrawerInput::Inert), (Chat, Pane::Chat, DrawerInput::Chat),
        (Widgets, Pane::Widgets, DrawerInput::Widgets),
    ] {
        assert_eq!(Pane::of_drawer(drawer), pane, "{drawer:?}");
        assert_eq!(DrawerInput::of(drawer), input, "{drawer:?}");
        let want = match (input, drawer) {
            (DrawerInput::Repl, _) => LineScroll::Repl,
            (DrawerInput::Chat, _) => LineScroll::Chat,
            _ => LineScroll::Nowhere,
        };
        assert_eq!(line_scroll_target(PaneFocus::Repl, drawer), want, "{drawer:?} line scroll");
        assert_eq!(line_scroll_target(PaneFocus::Preview, drawer), LineScroll::Preview);
        assert_eq!(line_scroll_target(PaneFocus::NavTree, drawer), LineScroll::Nowhere, "{drawer:?} without the focus");
        assert_eq!(line_scroll_target(PaneFocus::Llm, drawer), LineScroll::Nowhere);
    }
    let chat = Context { pane: Pane::Chat, ..Context::default() };
    for a in [Action::ReplSubmit, Action::ReplClear, Action::ReplInterrupt, Action::ReplHistoryPrev, Action::ReplNewline] {
        assert!(!chat.allows(a), "{a:?} reached the REPL from the chat drawer");
    }
    for a in [Action::Paste, Action::ScrollPageUp, Action::ScrollLineUp, Action::ReturnNav, Action::Quit, Action::ToggleChatDrawer] {
        assert!(chat.allows(a), "{a:?} is refused in the chat drawer");
    }
    assert!(chat.consumes_text());
}
/// The Chat screens send a person to the setup page through Help: Enter on `chat.setup`, "Choose channel", opens it. The other
/// chat actions keep the keybindings reference.
#[test]
fn enter_on_the_chat_setup_action_opens_the_setup_page() {
    let page = "https://kalidke.github.io/ship-of-tools/dev/guide/chat-setup/";
    assert_eq!(manual_url(Action::ChatSetup), page);
    assert_eq!(Action::ChatSetup.spec().label, "Choose channel", "the screens quote this name");
    for other in [Action::ChatSend, Action::ChatThreadOpen, Action::ChatPostFile] {
        assert_eq!(manual_url(other), "https://kalidke.github.io/ship-of-tools/dev/ref/keybindings/", "{other:?}");
    }
}

/// Under a page in the preview, of the actions only the window's own keys run (Global and Quit) and the preview pane's
/// Escape (Restore, then Reading), in the same context that decides everywhere else.
/// The help box and the drawer name what the preview's place shows: the overview, a web page, or the preview's text.
#[test]
fn help_names_the_overview_and_a_web_page_as_what_they_are() {
    let page = Context { pane: Pane::Preview, web_page: true, ..Default::default() };
    assert_eq!(page.title(), "Preview · web page");
    assert_eq!(Context { overview: true, image: true, pages: true, ..page.clone() }.title(), "Overview");
    let queue = Context { overview: true, queue: true, ..page.clone() };
    assert_eq!(queue.title(), "Queue");
    // the box says what Escape does there
    let b = KeyBindings::defaults();
    let says = |c: &Context, words: &str| peek_lines(c, &b).contains(&format!("{}  ·  {words}", b.first_label(Action::ReturnNav)));
    assert!(says(&queue, "Close the decision page or the Queue") && !says(&queue, "Return to navigation"), "{:?}", peek_lines(&queue, &b));
    assert!(says(&page, "Return to navigation"));
    assert_eq!(Context { pane: Pane::Preview, ..Default::default() }.title(), "Preview · text");
}

/// The border and the help box name a key that opens Help from where the keys are: one that only types is a program's text in its pane, and the
/// page's own over the overview, so there the drawer's key is named, or none.
#[test]
fn help_is_named_by_a_key_that_opens_it_here() {
    let overview = Context { overview: true, ..Context::web_chords() };
    let queue = Context { queue: true, ..overview.clone() };
    let agent = Context { pane: Pane::Agent, ..Context::default() };
    let words = |file: &str, c: &Context| {
        let mut b = KeyBindings::defaults();
        b.merge_text(file);
        (border(c, &b, 7), peek_lines(c, &b).pop().unwrap_or_default())
    };
    let bare = "help.toggle = \"?\"\n";
    assert_eq!(words(bare, &Context::default()), (Some("? Help".into()), "? again: drawer · Esc close".into()));
    for c in [&overview, &queue, &agent] {
        assert_eq!(words(bare, c), (Some("F1 Help".into()), "F1: drawer · Esc close".into()), "{c:?}");
        assert_eq!(words("help.toggle = [\"?\", \"F2\"]\n", c).1, "F2 again: drawer · Esc close", "{c:?}");
        assert_eq!(words("help.toggle = \"?\"\ndrawer.help = \"h\"\n", c), (None, "Esc close".into()), "{c:?}");
    }
}

/// Over the page the box takes any room: the list gives up its last actions, the last line names the drawer and its key and counts them, and no
/// line is wider than the box.
#[test]
fn the_box_over_the_page_is_cut_to_any_room() {
    let b = KeyBindings::defaults();
    let overview = Context { overview: true, ..Context::web_chords() };
    let full = peek_lines(&overview, &b);
    let (actions, last) = (&full[2..full.len() - 2], full.last().expect("a last line"));
    for rows in 1..=full.len() + 1 {
        let mut cut = full.clone();
        cut_to_the_page(&mut cut, 200, rows);
        let shown = cut.iter().filter(|line| actions.contains(line)).count();
        let more = actions.len() - shown;
        assert_eq!(cut.len(), rows.min(full.len()), "{rows} rows");
        assert_eq!(cut.last(), Some(&if more == 0 { last.clone() } else { last.replace("Esc close", &format!("{more} more · Esc close")) }), "{rows} rows");
        assert!(rows < 3 || cut[..rows.min(full.len()) - 2] == full[..rows.min(full.len()) - 2], "{rows} rows: {cut:?}");
        for width in 1..60 {
            let mut cut = full.clone();
            cut_to_the_page(&mut cut, width, rows);
            assert!(cut.iter().all(|line| unicode_width::UnicodeWidthStr::width(line.as_str()) <= width), "{width} columns: {cut:?}");
        }
    }
}

/// Help lists the page's actions with the person's own keys where the overview or the Queue has the keys, and nowhere else: all of them over the
/// overview, whose Queue may be open beside it, and the Queue's over the Queue. The window runs none of them. A window key the page takes there
/// is not listed as the window's, but a way out always is.
#[test]
fn help_lists_the_pages_keys_where_the_page_has_the_keys() {
    let mut b = KeyBindings::defaults();
    b.merge_text("overview.tasks = \"F6\"\nqueue.next = [\"Ctrl+j\", \"Ctrl+q\"]\nqueue.dismiss = \"Ctrl+F5\"\ntransport.reconnect = \"Ctrl+F5\"\n");
    let overview = Context { overview: true, restore: false, ..Context::web_chords() };
    let queue = Context { queue: true, ..overview.clone() };
    let pages = |c: &Context| -> Vec<&str> {
        ACTIONS.iter().filter(|s| c.lists(s.action) && s.scope.in_title().is_some()).map(|s| s.name).collect()
    };
    assert_eq!((pages(&overview).len(), pages(&queue).len()), (14, 9));
    assert!(pages(&queue).iter().all(|name| name.starts_with("queue.")), "{:?}", pages(&queue));
    for other in [Context::default(), Context::web_chords(), Context { pane: Pane::Preview, ..Context::default() }, Context { pane: Pane::Agent, ..Context::default() }] {
        assert!(pages(&other).is_empty(), "{other:?}");
    }
    let line = |c: &Context, action: Action| peek_lines(c, &b).into_iter().find(|l| l.ends_with(&format!("  ·  {}", c.words(action).0)));
    assert_eq!(line(&overview, Action::OverviewTasks), Some("F6  ·  Task list".into()));
    assert_eq!(line(&queue, Action::OverviewTasks), None);
    for c in [&overview, &queue] {
        assert_eq!(line(c, Action::QueueNext), Some(if cfg!(target_os = "macos") { "⌃j  ·  Next question" } else { "Ctrl+j  ·  Next question" }.into()), "Ctrl+q stays the window's");
        assert!(line(c, Action::ReturnNav).is_some());
        assert_eq!(c.keys(&b, Action::QueueToggle).len(), 1);
        for spec in ACTIONS.iter().filter(|s| s.scope.in_title().is_some()) {
            assert!(!c.allows(spec.action), "{} runs in the window", spec.name);
        }
    }
    assert_eq!((overview.keys(&b, Action::Reconnect).len(), queue.keys(&b, Action::Reconnect).len()), (1, 0), "a window key the Queue takes");
    use crate::ui::input::keybindings::Modifiers;
    for key in ["q", "t", "n", "?", "x", "d", " "] {
        assert_eq!(overview.resolve(&KeyBindings::defaults(), &winit::keyboard::Key::Character(key.into()), None, Modifiers::default()), None, "{key:?} runs in the window");
    }
    assert_eq!(manual_url(Action::QueueNext), manual_url(Action::NavOpen));
}

#[test]
fn a_web_page_pane_allows_only_the_window_keys() {
    let (page, text) = (Context::web_chords(), Context { pane: Pane::Preview, restore: true, ..Context::default() });
    for spec in ACTIONS {
        let window_key = matches!(spec.scope, Scope::Global | Scope::Quit | Scope::Restore | Scope::Reading);
        let session_key = spec.scope == Scope::Workspace;
        assert_eq!(page.allows(spec.action), (window_key || session_key) && text.allows(spec.action), "{}", spec.name);
        assert_eq!(Context::overview_chords().allows(spec.action), window_key && text.allows(spec.action), "{} over the overview, whose page does the session keys", spec.name);
    }
    assert!(text.allows(Action::ScrollLineDown) && !page.allows(Action::ScrollLineDown), "the text preview scrolls, the page does not");
    // Escape restores where there is something to restore, as in the text preview, and otherwise leaves the pane
    assert!(page.allows(Action::ReturnNav) && page.allows(Action::RestoreLayout));
    assert!(!Context { restore: false, ..Context::web_chords() }.allows(Action::RestoreLayout), "no layer to undo, nothing to restore");
}

/// The one-line questions name bare letters (`y`, `r`, `k`), and the panes that raise them (the editor, the navigation
/// pane's prompt) consume text, where a bare printable chord is kept as typed text. A standing question takes its own
/// keys through `Context::resolve`, the key path's one resolution, and answers every other key by not resolving it.
#[test]
fn a_standing_question_resolves_the_keys_its_line_names() {
    use winit::keyboard::{Key, NamedKey};
    let b = KeyBindings::defaults();
    let plain = crate::ui::Modifiers { ctrl: false, alt: false, shift: false, super_: false };
    let shift = crate::ui::Modifiers { shift: true, ..plain };
    let primary = crate::ui::Modifiers { ctrl: !cfg!(target_os = "macos"), super_: cfg!(target_os = "macos"), ..plain };
    let editing = Context { pane: Pane::Preview, editing: true, file: Some("a.txt".into()), editable: true, ..Context::default() };
    let discard = Context { confirmation: Confirmation::Discard, ..editing.clone() };
    let stale = Context { confirmation: Confirmation::Stale, ..editing.clone() };
    let delete = Context { pane: Pane::Nav, prompt: true, confirmation: Confirmation::Delete, ..Context::default() };
    let ch = |s: &str| Key::Character(s.into());
    let at = |c: &Context, key: Key, m| c.resolve(&b, &key, Some(&key), m);
    for (c, answers) in [
        (&discard, vec![(ch("y"), plain, Action::DiscardConfirm), (ch("Y"), shift, Action::DiscardConfirm),
            (Key::Named(NamedKey::Escape), plain, Action::DiscardConfirm), (ch("e"), primary, Action::DiscardConfirm)]),
        (&stale, vec![(ch("r"), plain, Action::StaleReload), (ch("R"), shift, Action::StaleReload),
            (ch("k"), plain, Action::StaleKeep), (ch("K"), shift, Action::StaleKeep)]),
        (&delete, vec![(ch("y"), plain, Action::DeleteConfirm), (ch("Y"), shift, Action::DeleteConfirm)]),
    ] {
        for (key, m, want) in answers { assert_eq!(at(c, key.clone(), m), Some(want), "{:?} {key:?}", c.confirmation); }
        // Another letter is no answer, so the question's own code keeps editing or cancels.
        assert_eq!(at(c, ch("x"), plain), None, "{:?}", c.confirmation);
    }
    // With no question standing, the editor keeps the same letters as text.
    for key in ["y", "r", "k"] { assert_eq!(at(&editing, ch(key), plain), None, "{key}"); }
    assert!(editing.literal_text() && !discard.literal_text() && !stale.literal_text() && !delete.literal_text());
    assert!(discard.consumes_text(), "the fast-typing redirect still sees these panes as taking text");
}
