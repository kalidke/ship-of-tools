use super::*;

#[test]
fn prompt_pinned_cells_have_attention_style() {
    let prompts = [
        NavPrompt::CreateFile { dir_node_id: "files:".into(), input: "name".into() },
        NavPrompt::ConfirmDelete { node_id: "files:a".into(), label: "a".into() },
        NavPrompt::ConfirmQuit { keep: false },
        NavPrompt::ScaleEntry { node_id: "files:a".into(), input: "1".into() },
    ];
    for prompt in prompts.iter().map(Some).chain(std::iter::once(None)) {
        for (width, height) in [(80, 8), (16, 8), (16, 1), (16, 0)] {
            let text = prompt.map(|p| match p {
                NavPrompt::ConfirmQuit { keep } => quit_prompt_line(*keep),
                _ => ("a wrapped navigation prompt with a choice".into(), "[choice]".into()),
            });
            let (list_h, rows, _) = nav_pinned_rows(text.as_ref().map(|(a,b)| (a.as_str(),b.as_str())),
                Some("notice"), None, width, height);
            let rect = ratatui::layout::Rect::new(0, 0, width as u16, height as u16);
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(width as u16, height as u16)).unwrap();
            let body = NavBody {
                list_h,
                pinned: rows.clone(),
                header: (ratatui::layout::Rect::default(), Paragraph::new("")),
                tree: (ratatui::layout::Rect { height: list_h as u16, ..rect }, Paragraph::new("")),
                foot: (ratatui::layout::Rect::default(), Paragraph::new("")),
            };
            term.draw(|frame| render_nav_widgets(frame, body, rect, prompt.is_some())).unwrap();
            for (i, row) in rows.iter().enumerate() {
                for x in 0..row.chars().count().min(width) {
                    let cell = &term.backend().buffer()[(x as u16, (list_h + i) as u16)];
                    assert_eq!(cell.fg, if prompt.is_some() { Color::Yellow } else { Color::LightGreen }, "prompt foreground");
                    assert_eq!(cell.modifier.contains(Modifier::BOLD), prompt.is_some(), "prompt weight");
                }
            }
            if height == 1 && prompt.is_some() { assert!(rows[0].contains('['), "whole choice survives clipping"); }
            if height == 0 { assert!(rows.is_empty()); }
        }
    }
}

/// The REPL log's lines for `untrusted_lines_stay_apart_in_the_chrome`: code holding a tab, output and an error
/// holding a `\r\n`, and a value's MIME, an image's MIME and a page's address holding a `\n`.
fn untrusted_repl_lines() -> Vec<RtLine<'static>> {
    use crate::ui::drawer::repl::{presentation::ReplPresentation, log::ReplEntry};
    use sot_protocol::ReplFrame::{Browser, Error, Image, Stdout, Value};
    let frames = vec![
        Stdout {
            text: "AA10\r\nBB10\n".to_string(),
        },
        Error {
            message: "AA11\r\nBB11".to_string(),
            stacktrace: Vec::new(),
        },
        Value {
            mime: "AA14\nBB14".to_string(),
            text: "v".to_string(),
        },
        Image {
            mime: "AA15\nBB15".to_string(),
            data_base64: String::new(),
            bytes: 3,
        },
        Browser {
            url: "http://AA16\nBB16/x".to_string(),
            open: false,
            fe: None,
        },
    ];
    let log = vec![ReplEntry {
        eval_id: 1,
        code: "AA09\tBB09".to_string(),
        frames,
        elapsed_ms: 0,
        in_flight: false,
        pkg_mode: false,
        origin: None,
        own_frames: Vec::new(),
    }];
    let row = ("host".into(), "row".into());
    ReplPresentation::<()>::default().build(&row, &log, false, 8.0, 16.0, 0).0
}

/// The chrome painted into a `size` buffer, row by row, with `status` and the nav rows `tree`, and every other
/// text from outside the window holding a line break or a tab between a marker `AAnn` and its `BBnn`. The pinned
/// preview's file name holds sixty more breaks, so its title is cut to fit.
fn paint_chrome(size: (u16, u16), status: &str, tree: Vec<NavRow>) -> Vec<String> {
    paint_chrome_repl(size, status, tree,
        ("x = AA08\tBB08\ny".into(), untrusted_repl_lines(), 0, DrawerContent::Repl)).0
}

fn paint_chrome_repl(
    size: (u16, u16),
    status: &str,
    tree: Vec<NavRow>,
    repl: (String, Vec<RtLine<'static>>, u16, DrawerContent),
) -> (Vec<String>, u16, ratatui::layout::Rect, (usize, usize)) {
    let (rows, scroll, area, window, ..) = paint_chrome_chat(size, status, tree, repl, None);
    (rows, scroll, area, window)
}

/// `paint_chrome_repl` with the Chat drawer's compose text, and the drawer's rect and compose rows drawn besides.
fn paint_chrome_chat(
    size: (u16, u16),
    status: &str,
    tree: Vec<NavRow>,
    repl: (String, Vec<RtLine<'static>>, u16, DrawerContent),
    chat_compose: Option<&crate::ui::drawer::chat::ComposeText>,
) -> (Vec<String>, u16, ratatui::layout::Rect, (usize, usize), ratatui::layout::Rect, u16) {
    let (rows, scroll, area, window, cells, foot, ..) =
        paint_chrome_nav(size, status, tree, repl, chat_compose, NavFrame::default());
    (rows, scroll, area, window, cells, foot)
}

/// What a frame of the nav pane starts from: the spill on or off, the nav scroll, and, for `alone: Some(h)`, the
/// nav pane painted alone, 36 columns by `h` rows with no prompt at its foot, so its list is `h` rows.
#[derive(Clone, Copy, Default)]
struct NavFrame<'a> {
    spill: bool,
    scroll: u16,
    alone: Option<u16>,
    /// What the Chat drawer shows in its body instead of records.
    body: Option<&'a crate::ui::drawer::chat::Body>,
    /// The drawer at full height instead of its own.
    full: bool,
    /// The pane that has the focus; the nav's by default.
    focus: Option<PaneFocus>,
    /// The focused pane's help context, which names it on its border (`Files` by default).
    context_pane: Option<crate::ui::input::help::Pane>,
    /// The Chat drawer's title, instead of `chat · C1 reading…`.
    chat_title: Option<&'a str>,
    /// The preview's file and whether it is pinned, instead of a long file name, pinned.
    preview: Option<(&'a str, bool)>,
    /// A word answering a key holds the status line.
    held: bool,
    /// The pane that fills the window.
    maximize: Option<crate::ui::persist::settings::Slot>,
    /// Where to leave the pane rects the frame drew.
    panes: Option<&'a std::cell::RefCell<PaneRects>>,
    /// The REPL drawer has the focus, and is in pkg mode.
    repl_focused: bool,
    repl_pkg: bool,
    /// Where to leave the painted buffer, for a test that reads cell colors.
    keep: Option<&'a std::cell::RefCell<Option<ratatui::buffer::Buffer>>>,
    /// The update's mark, drawn after the version stamp.
    update: Option<&'a sot_protocol::Mark>,
    /// The count of new chat posts, drawn after the version stamp and before the update's mark.
    new_posts: crate::ui::drawer::chat::NewPosts,
    /// The annotation line's text, instead of `c AA06` and `BB06`.
    concept: Option<&'a str>,
    /// The Projects mode's overview is drawn over the preview and the agent pane: whether it has the keys.
    overview: Option<bool>,
    /// The bottom drawer is closed, so the preview and the agent pane stand side by side at one height.
    drawer_closed: bool,
    /// The overview is the open Queue.
    queue: bool,
    /// The words of a session held for placing.
    placing: Option<&'a str>,
    /// Projects mode, whose tree the pane holds, with what the cursor's row says and the question that stands.
    projects: Option<(Option<&'a str>, Option<&'a str>)>,
    /// Where to leave what the frame says it drew of the tree's rows and of the question.
    drawn: Option<&'a std::cell::RefCell<(Vec<(usize, String)>, String)>>,
}

/// `paint_chrome_chat` from `nav`, and the nav pane's rect, the spill's segments and the nav scroll the frame ends
/// on besides.
fn paint_chrome_nav(
    size: (u16, u16),
    status: &str,
    tree: Vec<NavRow>,
    repl: (String, Vec<RtLine<'static>>, u16, DrawerContent),
    chat_compose: Option<&crate::ui::drawer::chat::ComposeText>,
    nav: NavFrame<'_>,
) -> (Vec<String>, u16, ratatui::layout::Rect, (usize, usize), ratatui::layout::Rect, u16, ratatui::layout::Rect, Vec<NavSpillSeg>, u16) {
    let (repl_input, repl_lines, scroll, drawer) = repl;
    let preset = crate::ui::persist::settings::LayoutPreset::default_laptop();
    let status = status.to_string();
    let prompt = nav.alone.is_none().then(|| ("delete AA05\rBB05? [y/N]".to_string(), String::new()));
    let none: Option<String> = None;
    let no_key: Option<KeyCell> = None;
    let placing = nav.placing.map(String::from);
    let (cursor_row, asked) = nav.projects.map_or((None, None), |(row, asked)| (row.map(String::from), asked));
    let prompt = if nav.projects.is_some() { asked.map(|line| (line.to_string(), String::new())) } else { prompt };
    let concept = nav.concept.unwrap_or("c AA06\nBB06").to_string();
    let (preview_name, pinned) = match nav.preview {
        Some((name, pinned)) => (Some(name.to_string()), pinned.then(|| "files:dir".to_string())),
        None => (Some(format!("dir/AA07\nBB07{}.jl", "\nzz".repeat(60))), Some("files:dir".to_string())),
    };
    let host: HostKey = "local".to_string();
    let (help_state, bindings, context) = (
        help::Help::default(),
        KeyBindings::defaults(),
        help::Context { pane: nav.context_pane.unwrap_or_default(), queue: nav.queue, ..help::Context::default() },
    );
    let (battery, stamp) = (None, " fe 0 · be 0 ".to_string());
    let screen = crate::ui::agent_pane::blank_pane_screen(80, 24);
    let overlay = vec!["pty.open failed: AA12\nBB12".to_string()];
    let mut view = ChromeView {
        layout_preset: &preset,
        drawer_open: !nav.drawer_closed,
        drawer_full: nav.full,
        maximize_slot: nav.maximize,
        queue: maximize_slot(nav.queue, PaneFocus::Preview, false),
        nav_logo_row: false,
        focus: nav.focus.unwrap_or(if nav.repl_focused { PaneFocus::Repl } else { PaneFocus::NavTree }),
        overview: nav.overview,
        mode: if nav.projects.is_some() { Mode::Projects } else { Mode::default() },
        placing: &placing,
        cursor_row: &cursor_row,
        nav_prompt_line: &prompt,
        lease_notice: None,
        nav_line: &none,
        owed_line: &none,
        status: &status,
        status_held: nav.held,
        tree_empty: tree.is_empty(),
        contrast_dim: false,
        concept_status: &concept,
        last_key: &no_key,
        nav_spill_active: nav.spill,
        preview_name: &preview_name,
        pinned_preview_node_id: &pinned,
        drawer,
        chat_body: nav.body,
        chat_title: nav.chat_title.unwrap_or(" chat · C1 reading… "),
        chat_compose,
        chat_foot: 0,
        chat_body_end: (0, 0),
        widgets: None,
        monitor_host_connected: true,
        monitor_host_label: &host,
        repl_input: &repl_input,
        repl_lines: &repl_lines,
        repl_pkg_mode: nav.repl_pkg,
        help_state: &help_state,
        help_bindings: &bindings,
        help_context: &context,
        clock_now: chrono::NaiveDate::from_ymd_opt(2024, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap(),
        battery: &battery,
        version_stamp: &stamp,
        version_skew: false,
        update_mark: nav.update,
        new_posts: nav.new_posts,
        pty_screen: &screen,
        pane_overlay: &overlay,
        term_screen: None,
        owed_drawn: false,
        leaving_drawn: false,
        nav_scroll: nav.scroll,
        preview_cells: Default::default(),
        repl_cells: Default::default(),
        new_pane_rects: PaneRects::default(),
        new_repl_scroll: scroll,
        repl_scrollback_cells: Default::default(),
        repl_window: (0, 0),
        term_size_observed: (0, 0),
        nav_drawn: Vec::new(),
        prompt_drawn: String::new(),
    };
    let (w, h) = nav.alone.map_or(size, |h| (36, h));
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    let mut segs = Vec::new();
    match nav.alone {
        None => term.draw(|frame| view.paint(frame, tree, &mut segs)).unwrap(),
        Some(_) => term.draw(|frame| {
            let area = frame.area();
            view.new_pane_rects.nav = area;
            let body = view.nav_body(area, ratatui::layout::Rect::default(), tree, &mut segs);
            render_nav_widgets(frame, body, area, false);
        }).unwrap(),
    };
    let buf = term.backend().buffer();
    if let Some(keep) = nav.keep {
        *keep.borrow_mut() = Some(buf.clone());
    }
    if let Some(drawn) = nav.drawn {
        *drawn.borrow_mut() = (view.nav_drawn.clone(), view.prompt_drawn.clone());
    }
    if let Some(panes) = nav.panes {
        *panes.borrow_mut() = view.new_pane_rects;
    }
    let rows = (0..h)
        .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect())
        .collect();
    (rows, view.new_repl_scroll, view.repl_scrollback_cells, view.repl_window, view.repl_cells, view.chat_foot, view.new_pane_rects.nav, segs, view.nav_scroll)
}

#[test]
fn repl_drawer_layout_uses_the_owner_window() {
    for drawer in [DrawerContent::Repl, DrawerContent::Monitor, DrawerContent::Help, DrawerContent::Terminal] {
        for proposed in [4, 999] {
            let lines = (0..100).map(|i| RtLine::from(format!("log{i:02}"))).collect();
            let (rows, scroll, area, window) = paint_chrome_repl((200, 60), "ready", Vec::new(),
                ("aa\nbb\ncc".into(), lines, proposed, drawer));
            let height = area.height as usize;
            assert!(height > 0);
            let expected = proposed.min((100 - height) as u16);
            assert_eq!(scroll, expected);
            let end = 100 - expected as usize;
            assert_eq!(window, (end - height, end));
            let mut model = ReplModel::default();
            model.commit_rendered_scroll(proposed, scroll);
            assert_eq!(model.scroll(), expected);
            if drawer == DrawerContent::Repl {
                for (i, y) in (area.y..area.bottom()).enumerate() {
                    assert!(rows[y as usize].contains(&format!("log{:02}", window.0 + i)));
                }
                assert!(rows[area.bottom() as usize].contains("julia> aa"), "input starts after scrollback");
            }
        }
    }
}

/// The live prompt as the chrome paints it, in the REPL drawer's rows: Julia's color and weight for each mode while
/// the pane has the focus (the cursor block in the prompt's color), the unfocused gray without it.
#[test]
fn the_live_prompt_is_painted_in_julias_color_and_weight() {
    for (pkg, focused, text, color, cursor) in [
        (false, true, "julia> xy", Color::Green, Some(Color::Green)),
        (true, true, "pkg> xy", Color::Blue, Some(Color::Blue)),
        (false, false, "julia> xy", Color::DarkGray, None),
        (true, false, "pkg> xy", Color::DarkGray, None),
    ] {
        let kept = std::cell::RefCell::new(None);
        let nav = NavFrame { repl_focused: focused, repl_pkg: pkg, keep: Some(&kept), ..NavFrame::default() };
        let (rows, ..) = paint_chrome_nav((120, 40), "ready", Vec::new(),
            ("xy".into(), Vec::new(), 0, DrawerContent::Repl), None, nav);
        let buf = kept.borrow().clone().unwrap();
        let y = rows.iter().position(|r| r.contains(text)).unwrap_or_else(|| panic!("no {text:?} row in {rows:?}"));
        let x = rows[y].find(text).map(|byte| rows[y][..byte].chars().count()).unwrap() as u16;
        let prompt = &buf[(x, y as u16)];
        assert_eq!((prompt.fg, prompt.modifier.contains(Modifier::BOLD)), (color, true), "{text} focused={focused}");
        let block = (0..120u16).find(|&bx| buf[(bx, y as u16)].symbol() == "\u{2588}");
        assert_eq!(block.map(|bx| buf[(bx, y as u16)].fg), cursor, "{text} focused={focused}: cursor");
    }
}

/// The input rows, the cursor cell and the scrollback's height of the REPL drawer for `draft`, painted at `size`.
fn row_at(rows: &[String], cells: ratatui::layout::Rect, y: usize) -> String {
    rows[y].chars().skip(cells.x as usize).collect()
}

fn paint_input(size: (u16, u16), draft: &str) -> (Vec<String>, ratatui::layout::Rect, ratatui::layout::Rect, Option<(u16, u16)>) {
    let kept = std::cell::RefCell::new(None);
    let nav = NavFrame { repl_focused: true, keep: Some(&kept), ..NavFrame::default() };
    let (rows, _, scrollback, _, cells, ..) =
        paint_chrome_nav(size, "ready", Vec::new(), (draft.into(), Vec::new(), 0, DrawerContent::Repl), None, nav);
    let buf = kept.borrow().clone().unwrap();
    let cursor = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y))).find(|&(x, y)| buf[(x, y)].symbol() == "\u{2588}");
    (rows, scrollback, cells, cursor)
}

/// A long draft wraps at the drawer's width with its rows under the code, the cursor on the last of them, and the
/// scrollback gives up the rows the input takes.
#[test]
fn the_live_input_wraps_at_the_drawers_width_and_keeps_its_cursor_in_view() {
    let draft = "x".repeat(200);
    for size in [(100, 40), (140, 40), (200, 40)] {
        let (rows, scrollback, cells, cursor) = paint_input(size, &draft);
        let (cols, per) = (cells.width as usize, cells.width as usize - 7);
        let n = 200_usize.div_ceil(per);
        assert!(n >= 1 && (cols < 207) == (n > 1), "{size:?}: {cols} columns, {n} rows");
        let top = cells.bottom() as usize - n;
        assert!(row_at(&rows, cells, top).starts_with(&format!("julia> {}", "x".repeat(per.min(200)))), "{size:?}: {:?}", row_at(&rows, cells, top));
        for r in 1..n {
            let want = format!("{}{}", " ".repeat(7), "x".repeat(per.min(200 - r * per)));
            assert!(row_at(&rows, cells, top + r).starts_with(&want), "{size:?} row {r}: {:?}", row_at(&rows, cells, top + r));
        }
        let last = 200 - per * (n - 1);
        assert_eq!(cursor, Some((cells.x + 7 + last as u16, cells.bottom() - 1)), "{size:?}: the cursor ends the last row");
        assert_eq!(scrollback.height, cells.height - n as u16, "{size:?}: the scrollback gives up the input's rows");
    }
}

/// A last row that is full leaves no cell for the cursor, which takes a row of its own under the code.
#[test]
fn the_cursor_takes_its_own_row_when_the_last_row_is_full() {
    let (_, _, cells, _) = paint_input((100, 40), "");
    let per = cells.width as usize - 7;
    let (rows, scrollback, cells, cursor) = paint_input((100, 40), &"y".repeat(per * 2));
    assert_eq!(cursor, Some((cells.x + 7, cells.bottom() - 1)));
    assert!(row_at(&rows, cells, cells.bottom() as usize - 3).starts_with(&format!("julia> {}", "y".repeat(per))));
    assert_eq!(scrollback.height, cells.height - 3);
}

/// Explicit newlines and a long line count each its rows, the input's height is capped at the drawer's height less
/// one row of scrollback, and past the cap the last rows show, the cursor with them.
#[test]
fn the_inputs_rows_count_wrapped_rows_and_are_capped() {
    let (_, _, cells, _) = paint_input((100, 40), "");
    let per = cells.width as usize - 7;
    let draft = format!("a\n{}\nb", "x".repeat(per + 5));
    let (rows, scrollback, cells, cursor) = paint_input((100, 40), &draft);
    assert_eq!(scrollback.height, cells.height - 4, "one row, a two-row line and one row");
    assert!(row_at(&rows, cells, cells.bottom() as usize - 4).starts_with("julia> a"));
    assert!(row_at(&rows, cells, cells.bottom() as usize - 3).starts_with(&format!("{}{}", " ".repeat(7), "x".repeat(per))));
    assert!(row_at(&rows, cells, cells.bottom() as usize - 1).starts_with(&format!("{}b", " ".repeat(7))));
    assert_eq!(cursor, Some((cells.x + 8, cells.bottom() - 1)));
    let (rows, scrollback, cells, cursor) = paint_input((100, 40), &"z".repeat(per * 100));
    assert_eq!((scrollback.height, cursor.is_some()), (1, true), "the cap leaves the scrollback one row and the cursor in view");
    assert!(row_at(&rows, cells, cells.y as usize + 1).starts_with(&format!("{}z", " ".repeat(7))), "the last rows show, not the first");
}

/// Text from outside the window (a daemon's error, an agent's summary, a file name, a paste) that holds a line
/// break or another control character keeps its pieces apart wherever the chrome draws it: no cell holds a
/// control character, and each `AAnn` is followed by its `BBnn` on the next row, or on the same row after the
/// separator only one row has room for (`⏎` for a line break, a space for a tab). A title cut to fit keeps its
/// marker.
#[test]
fn untrusted_lines_stay_apart_in_the_chrome() {
    let status = "s AA01\nBB01 AA02\r\nBB02 AA03\rBB03 AA04\tBB04";
    let row = "> . AA13\nBB13".to_string();
    let rows = paint_chrome(
        (200, 60),
        status,
        vec![(row, true, false, false, None, 0.0, false, false, None, false)],
    );
    let mut failures: Vec<String> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.contains(char::is_control))
        .map(|(y, row)| format!("row {y} holds a control character: {row:?}"))
        .collect();
    // (marker, how its two pieces must sit): None = on consecutive rows, Some(sep) = on one row around `sep`.
    let cases: &[(u8, Option<&str>)] = &[
        (1, None),
        (2, None),
        (3, None),
        (4, Some(" ")),
        (5, None),
        (6, Some(" ⏎ ")),
        (7, Some(" ⏎ ")),
        (8, Some(" ")),
        (9, Some(" ")),
        (10, None),
        (11, None),
        (12, Some(" ⏎ ")),
        (13, Some(" ⏎ ")),
        (14, Some(" ⏎ ")),
        (15, Some(" ⏎ ")),
        (16, Some(" ⏎ ")),
    ];
    for &(n, sep) in cases {
        let (a, b) = (format!("AA{n:02}"), format!("BB{n:02}"));
        let ra = rows.iter().position(|r| r.contains(&a));
        let rb = rows.iter().position(|r| r.contains(&b));
        let apart = match sep {
            None => rows.windows(2).any(|w| w[0].contains(&a) && !w[0].contains(&b) && w[1].contains(&b)),
            Some(sep) => rows.iter().any(|r| r.contains(&format!("{a}{sep}{b}"))),
        };
        if !apart {
            let shown: Vec<&String> = ra.iter().chain(rb.iter()).map(|&r| &rows[r]).collect();
            failures.push(format!("{a} and {b} are not apart: {shown:?}"));
        }
    }
    if !rows.iter().any(|r| r.contains("[pinned *]")) {
        failures.push("the preview title lost its `[pinned *]` marker".to_string());
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A status longer than the nav pane (a Quarto failure keeps up to 64 KiB: what failed, its ERROR lines with the
/// root cause first, Quarto's last lines, then a hint) shows its lines whole by priority, never rows of one: at
/// a 36-cell nav (200x60) what failed, the whole root-cause line and the whole hint; at a 21-cell nav (120x36,
/// seventeen rows under the status) what failed and the start of the root cause, and no piece of the hint. The tree keeps
/// the rest.
#[test]
fn a_long_status_keeps_what_failed_its_cause_and_its_hint_whole() {
    const HINT: &str = "Quarto read an incomplete Julia server transport line. Quarto 1.9.38 and later wait up to two seconds for the newline, so slow server startup can still cause this error. If using an older Quarto, upgrading to 1.9.38 or later may help.";
    let cause = "ERROR: Julia server returned error after receiving \"isready\" command: Read invalid transport file that did not end with a newline";
    let flood: Vec<String> = (0..300).map(|n| format!("ERROR flood {n:03}")).collect();
    let frames: Vec<String> = (0..10).map(|n| format!("stack frame {n:02}")).collect();
    let status = format!(
        "quarto.open failed · quarto render failed (execute=true):\n{cause}\n{}\n{}\n{HINT}",
        flood.join("\n"),
        frames.join("\n")
    );
    // (window, the texts that must show, the texts that must not)
    let cases: [((u16, u16), &[&str], &[&str]); 2] = [
        ((200, 60), &["status: quarto.open", "ERROR: Julia server", "newline", "not shown", "Quarto read", "may help.", "(no tree yet)"], &[]),
        ((120, 36), &["status: quarto.open", "ERROR: Julia", "not shown", "(no tree yet)"], &["Quarto read", "may help."]),
    ];
    for (size, shown, hidden) in cases {
        let rows = paint_chrome(size, &status, Vec::new());
        let missing: Vec<&str> = shown.iter().copied().filter(|w| !rows.iter().any(|r| r.contains(w))).collect();
        let leaked: Vec<&str> = hidden.iter().copied().filter(|w| rows.iter().any(|r| r.contains(w))).collect();
        assert!(missing.is_empty() && leaked.is_empty(), "{size:?}: not shown {missing:?}, shown {leaked:?} in {rows:#?}");
    }
}

#[test]
fn the_chat_drawer_draws_its_body_and_no_other_drawer_does() {
    use crate::ui::drawer::chat::Body;
    let body = Body::words("this project has no channel: press Enter to pick one");
    let drawn = |drawer| {
        let frame = NavFrame { body: Some(&body), ..NavFrame::default() };
        let (rows, ..) = paint_chrome_nav((200, 60), "ready", Vec::new(), (String::new(), Vec::new(), 0, drawer), None, frame);
        rows.iter().any(|r| r.contains("this project has no channel: press Enter to pick one"))
    };
    assert!(drawn(DrawerContent::Chat));
    for other in [DrawerContent::Repl, DrawerContent::Terminal, DrawerContent::Monitor, DrawerContent::Help] {
        assert!(!drawn(other), "{other:?}");
    }
}

/// The Chat drawer's list rows take the nav tree's styles: the cursor's row what the nav's cursor row has, any other row
/// what its plain row has, and the head's words neither.
#[test]
fn the_channel_lists_rows_take_the_nav_trees_cursor_and_plain_styles() {
    use crate::ui::drawer::chat::Body;
    let body = Body::listing("these are the channels", &["> . #cursored", "  . #plainrow"], 0);
    let nav = |text: &str, selected| (text.to_string(), selected, false, false, None, 0.0, false, false, None, false);
    let tree = vec![nav("> navcursor", true), nav("  navplain", false)];
    let kept = std::cell::RefCell::new(None);
    let frame = NavFrame { body: Some(&body), keep: Some(&kept), ..NavFrame::default() };
    let (rows, ..) = paint_chrome_nav((200, 60), "ready", tree, (String::new(), Vec::new(), 0, DrawerContent::Chat), None, frame);
    let buf = kept.borrow().clone().unwrap();
    let style_of = |text: &str| {
        let y = rows.iter().position(|r| r.contains(text)).unwrap_or_else(|| panic!("no {text:?} row in {rows:?}"));
        let x = rows[y].find(text).map(|byte| rows[y][..byte].chars().count()).unwrap() as u16;
        let cell = &buf[(x, y as u16)];
        (cell.fg, cell.modifier)
    };
    let (nav_cursor, nav_plain) = (style_of("> navcursor"), style_of("  navplain"));
    assert_eq!(nav_cursor.0, Color::LightYellow);
    assert!(nav_plain.1.contains(Modifier::DIM));
    assert_eq!(style_of("> . #cursored"), nav_cursor);
    assert_eq!(style_of("  . #plainrow"), nav_plain);
    let head = style_of("these are the channels");
    assert!(head != nav_cursor && head != nav_plain && head.1.is_empty(), "{head:?}");
}

#[test]
fn the_chat_drawer_draws_its_compose_rows_at_its_foot_and_no_other_drawer_does() {
    use crate::ui::drawer::chat::ComposeText;
    let text = ComposeText::Draft { lines: vec!["hello".into(), "wo".into()], to: Some("to C1".into()) };
    let drawn = |drawer, short: u16| {
        let (rows, _, _, _, cells, foot) =
            paint_chrome_chat((120, 40 - short), "ready", Vec::new(), (String::new(), Vec::new(), 0, drawer), Some(&text));
        (rows, cells, foot)
    };
    let (rows, cells, foot) = drawn(DrawerContent::Chat, 0);
    assert_eq!(foot, 3);
    let last = cells.bottom() as usize;
    for (row, want) in [(last - 3, "> hello"), (last - 2, "  wo"), (last - 1, "to C1")] {
        assert!(rows[row].contains(want), "{row}: {:?}", rows[row]);
    }
    assert!(!rows[last - 4].contains("hello"), "above the foot is the records' room");
    for other in [DrawerContent::Repl, DrawerContent::Monitor, DrawerContent::Help, DrawerContent::Terminal] {
        let (rows, _, foot) = drawn(other, 0);
        assert_eq!(foot, 0, "{other:?}");
        assert!(!rows.iter().any(|r| r.contains("> hello")), "{other:?}");
    }
}

/// Each tenant draws into the rect it is given, so a full-height drawer is drawn as the rect it stands in: the
/// Terminal's size is read from that rect on every frame (`term_size_observed`), the Chat's foot sits at its bottom,
/// the REPL's input follows its scrollback, and the Monitor's chart is planned from it.
#[test]
fn every_tenant_fills_the_rect_a_full_height_drawer_stands_in() {
    use crate::ui::drawer::chat::ComposeText;
    let text = ComposeText::Draft { lines: vec!["hello".into()], to: Some("to C1".into()) };
    let lines: Vec<RtLine<'static>> = (0..100).map(|i| RtLine::from(format!("log{i:02}"))).collect();
    for drawer in [DrawerContent::Repl, DrawerContent::Terminal, DrawerContent::Monitor, DrawerContent::Chat] {
        let mut heights = Vec::new();
        for full in [false, true] {
            let frame = NavFrame { full, ..NavFrame::default() };
            let compose = (drawer == DrawerContent::Chat).then_some(&text);
            let (rows, _, _, window, cells, foot, ..) = paint_chrome_nav((200, 60), "ready", Vec::new(),
                ("aa".into(), lines.clone(), 0, drawer), compose, frame);
            heights.push(cells.height);
            if !full { continue; }
            assert_eq!((cells.y, cells.height, cells.x), (1, 58, 1), "{drawer:?}: the columns' whole height");
            let last = cells.bottom() as usize;
            match drawer {
                DrawerContent::Repl => {
                    assert_eq!(window.1 - window.0, 57, "the scrollback fills the taller rect");
                    assert!(rows[last - 1].contains("julia> aa"), "{:?}", rows[last - 1]);
                }
                DrawerContent::Chat => {
                    assert_eq!(foot, 2);
                    assert!(rows[last - 2].contains("> hello") && rows[last - 1].contains("to C1"));
                }
                _ => {}
            }
        }
        assert!(heights[1] > heights[0] * 2, "{drawer:?}: {heights:?}");
    }
}

/// The nav pane carries the status line; where the drawer covers the nav (full height) the same words are on the drawer's
/// top border, right of its title, and at the drawer's own height they are in the nav alone.
#[test]
fn the_status_line_is_on_the_full_drawers_border_and_in_the_nav_otherwise() {
    for drawer in [DrawerContent::Repl, DrawerContent::Terminal, DrawerContent::Monitor, DrawerContent::Chat] {
        for full in [false, true] {
            let frame = NavFrame { full, ..NavFrame::default() };
            let (rows, _, _, _, cells, ..) = paint_chrome_nav((200, 60), "not posted: the post was refused", Vec::new(),
                (String::new(), Vec::new(), 0, drawer), None, frame);
            let border = &rows[cells.y as usize - 1];
            assert_eq!(border.contains("not posted: the post was refused"), full, "{drawer:?} full={full}: {border:?}");
            assert!(full || rows.iter().any(|r| r.contains("status: not posted")), "{drawer:?}: the words are in the nav at the drawer's height");
            if full {
                let (at, end) = (border.find("not posted").unwrap(), border.find('┬').unwrap());
                assert!(border[..at].contains("──") && at < end, "the words are right of the drawer's title and inside its border: {border:?}");
            }
        }
    }
}

/// Words longer than the border's half are cut after the first row of the status line's own wrapping, with `…`, and
/// never run into the next pane's border; the nav shows them whole at the drawer's height.
#[test]
fn a_long_status_is_cut_on_the_border_and_whole_in_the_nav() {
    let words = "not posted: ".to_string() + &"the channel refused this post for a reason with many words ".repeat(4);
    let paint = |full| {
        let frame = NavFrame { full, ..NavFrame::default() };
        let (rows, _, _, _, cells, ..) = paint_chrome_nav((200, 60), &words, Vec::new(), (String::new(), Vec::new(), 0, DrawerContent::Chat), None, frame);
        (rows[cells.y as usize - 1].clone(), rows)
    };
    let (border, _) = paint(true);
    let at = border.find("not posted").unwrap();
    let shown: String = border[at..].chars().take_while(|c| *c != '┬').collect();
    assert!(shown.contains('…') && shown.chars().count() <= 100, "{shown:?}");
    assert!(!border.contains("many words the channel refused this post for a reason with many words the channel"), "{border:?}");
    let (_, rows) = paint(false);
    assert!(rows.iter().filter(|r| r.contains("many words")).count() >= 2, "the nav wraps them whole");
}

/// The border gives the words the room from the end of the drawer's title to the next pane's border, and the marker always
/// fits: a cut message ends in `…` (never mid-word with none), a room with no word to show shows nothing, and at 200
/// columns a chat refusal fits whole.
#[test]
fn the_borders_words_fill_their_room_and_keep_their_marker() {
    let refusal = "not posted: you are not in that channel in Slack; join it there first";
    let border = |width: u16, words: &str, focus: PaneFocus| {
        let frame = NavFrame { full: true, focus: Some(focus), ..NavFrame::default() };
        let (rows, _, _, _, cells, ..) = paint_chrome_nav((width, 60), words, Vec::new(), (String::new(), Vec::new(), 0, DrawerContent::Chat), None, frame);
        rows[cells.y as usize - 1].clone()
    };
    for focus in [PaneFocus::Repl, PaneFocus::NavTree] {
        assert!(border(200, refusal, focus).contains(refusal), "200 columns, {focus:?}: {}", border(200, refusal, focus));
        for width in [46, 60, 80, 100, 120, 200] {
            for (words, start) in [("copied chat text", "copi"), (refusal, "not p")] {
                let b = border(width, words, focus);
                let b = b.split('┬').next().unwrap().trim_end_matches('─').trim_end().to_string();
                if b.contains(start) {
                    assert!(b.contains(words) || b.ends_with('…'), "{width} columns, {focus:?}: cut with no marker: {b}");
                }
            }
        }
    }
    for width in [46, 60] {
        let b = border(width, "copied chat text", PaneFocus::Repl);
        assert!(!b.contains("copi") || b.contains("copied chat text") || b.contains('…'), "{width} columns: {b}");
    }
    assert!(!border(30, "copied chat text", PaneFocus::Repl).contains("copi"), "30 columns: no room for a word: {}", border(30, "copied chat text", PaneFocus::Repl));
}

/// A word that answers a key is claimed before the drawer's title, and the idle connection line after it: beside the agent
/// pane at 56 to 70 columns the held word shows whole, and the same width with the connection line there keeps the title
/// whole and cuts the line.
#[test]
fn a_held_word_outranks_the_drawers_title_and_the_idle_line_does_not() {
    let border = |width: u16, held: bool| {
        let frame = NavFrame { full: true, focus: Some(PaneFocus::Llm), held, ..NavFrame::default() };
        let (rows, _, _, _, cells, ..) = paint_chrome_nav((width, 60), "copied chat text", Vec::new(), (String::new(), Vec::new(), 0, DrawerContent::Chat), None, frame);
        rows[cells.y as usize - 1].split('┬').next().unwrap().to_string()
    };
    for width in [56, 62, 70, 90] {
        assert!(border(width, true).contains("copied chat text"), "{width} columns, held: {}", border(width, true));
        assert!(border(width, false).contains(" chat · C1 reading…"), "{width} columns, idle: {}", border(width, false));
    }
}

#[test]
fn the_chat_drawer_title_is_the_one_it_is_given_and_no_other_drawer_shows_it() {
    let titled = |drawer| {
        let (rows, ..) = paint_chrome_repl((200, 60), "ready", Vec::new(), (String::new(), Vec::new(), 0, drawer));
        rows.iter().any(|r| r.contains("chat · C1 reading…"))
    };
    assert!(titled(DrawerContent::Chat));
    for other in [DrawerContent::Repl, DrawerContent::Terminal, DrawerContent::Monitor, DrawerContent::Help] {
        assert!(!titled(other), "{other:?}");
    }
}

/// One pane's border row under test: which pane has the keys, the pane's names and titles with and without them, and the
/// drawer it stands in.
struct BorderCase {
    label: &'static str,
    slot: PaneFocus,
    pane: crate::ui::input::help::Pane,
    drawer: DrawerContent,
    chat_title: Option<&'static str>,
    preview: Option<(&'static str, bool)>,
    /// The name with the keys, the title with them and without them (text, kept tail, last character of a file's name).
    name_keys: &'static str,
    name_short: &'static str,
    title_keys: (&'static str, &'static str),
    title_short: (&'static str, &'static str),
}

const CONNECTION: &str = "connected · demo-box:DemoProject · rev 29";
const HELD: &str = "copied chat text";
const SETUP: &str = "set up Slack · step 1 of 3: make your Slack app";
const WIDE: &str = "ファイル名の例の長い名前.md";
const LONG: &str = "very/long/dir/path/to/a/file_with_a_long_name_0123456789.md";

fn border_cases() -> Vec<BorderCase> {
    use crate::ui::input::help::Pane;
    let mode = Mode::default().label();
    let case = |label, slot, pane, drawer, name_keys, name_short| BorderCase {
        label, slot, pane, drawer, chat_title: None, preview: None, name_keys, name_short, title_keys: ("", ""), title_short: ("", ""),
    };
    let mut cases = vec![
        BorderCase { title_short: ("mode: ", ""), ..case("nav", PaneFocus::NavTree, Pane::Nav, DrawerContent::Repl, "Files", "nav") },
        case("agent pane", PaneFocus::Llm, Pane::Agent, DrawerContent::Repl, "Agent", "llm"),
        BorderCase { title_short: ("julia", ""), ..case("julia drawer", PaneFocus::Repl, Pane::Repl, DrawerContent::Repl, "Julia", "repl") },
        case("terminal drawer", PaneFocus::Repl, Pane::Terminal, DrawerContent::Terminal, "Terminal", "terminal"),
        case("help drawer", PaneFocus::Repl, Pane::Help, DrawerContent::Help, "Help", "help"),
        BorderCase { title_keys: ("local", ""), title_short: ("local", ""), ..case("monitor drawer", PaneFocus::Repl, Pane::Monitor, DrawerContent::Monitor, "Monitor", "monitor") },
    ];
    cases[0].title_short.0 = Box::leak(format!("mode: {mode}").into_boxed_str());
    for (label, title) in [("chat, a setup step", SETUP), ("chat, a channel", "C1"), ("chat, double-width", "日本語のチャンネル名と長い状態の言葉")] {
        let chat = Box::leak(format!(" chat · {title} ").into_boxed_str());
        cases.push(BorderCase { chat_title: Some(chat), title_keys: (title, ""), title_short: (title, ""), ..case(label, PaneFocus::Repl, Pane::Chat, DrawerContent::Chat, "Chat", "chat") });
    }
    for (label, name, pinned) in [("preview, long name, pinned", LONG, true), ("preview, short name", "a/b.md", false), ("preview, double-width name, pinned", WIDE, true)] {
        let keep = if pinned { " · [pinned *]" } else { "" };
        cases.push(BorderCase { preview: Some((name, pinned)), title_keys: (name, keep), title_short: (name, keep), ..case(label, PaneFocus::Preview, Pane::Preview, DrawerContent::Repl, "Preview · text", "preview") });
    }
    cases
}

/// The frame the unfocused window draws, for what a border row's uncovered cells must equal.
fn bare_frame(size: (u16, u16), full: bool, maximize: Option<crate::ui::persist::settings::Slot>) -> ratatui::buffer::Buffer {
    let area = ratatui::layout::Rect::new(0, 0, size.0, size.1);
    let preset = crate::ui::persist::settings::LayoutPreset::default_laptop();
    let geom = crate::ui::chrome::layout::compute(area, &preset, true, full, maximize);
    let mut buf = ratatui::buffer::Buffer::empty(area);
    draw_wireframe(&mut buf, area, &geom.vlines, &geom.hlines, geom.drawer_x_end, geom.llm_left_vline, Style::default());
    buf
}

/// Every pane's top border row is fitted once, by one rule, whatever the pane, its title, the state of the window and the
/// width: the name whole; the pieces in the order of claim (name, the status words a key was answered with, the title, the
/// idle status words, the hint); the hint a whole entry or absent; a cut piece ends in the mark and a file's name holds it
/// in the middle, with its end and its pin; nothing under the clock; and every cell no piece covers is the frame's, a
/// junction included. Swept over every pane and drawer, with and without the keys, each kind of title, a window at its own
/// height, at full height with the connection line and with a held word, and maximized against the clock, at every fourth
/// width from 40 to 230 columns.
#[test]
fn every_panes_border_row_is_fitted_once_by_one_rule() {
    use crate::ui::persist::settings::Slot;
    use unicode_width::UnicodeWidthStr;
    const GLYPHS: &str = "─│┌┐└┘├┤┬┴┼";
    let slot_of = |f: PaneFocus| match f { PaneFocus::NavTree => Slot::Nav, PaneFocus::Preview => Slot::Preview, PaneFocus::Llm => Slot::Llm, PaneFocus::Repl => Slot::Repl };
    let bindings = KeyBindings::defaults();
    let mut failures: Vec<String> = Vec::new();
    let mut frames = 0;
    for case in border_cases() {
        // (state, full height, maximized, status, held)
        let states: [(&str, bool, bool, &str, bool); 4] = [
            ("own height", false, false, CONNECTION, false),
            ("full height, connection line", true, false, CONNECTION, false),
            ("full height, held word", true, false, HELD, true),
            ("maximized", false, true, CONNECTION, false),
        ];
        for (state, full, maxed, status, held) in states {
            if (full && case.slot != PaneFocus::Repl) || (full && maxed) { continue; }
            for keys in [true, false] {
                let focus = if keys { case.slot } else if case.slot == PaneFocus::NavTree { PaneFocus::Llm } else { PaneFocus::NavTree };
                let (name, (title, keep)) = if keys { (case.name_keys, case.title_keys) } else { (case.name_short, case.title_short) };
                let ctx = help::Context { pane: case.pane, ..help::Context::default() };
                let hints: Vec<String> = (0..=140).filter_map(|k| help::border(&ctx, &bindings, k)).collect();
                for width in (40..=230u16).step_by(4) {
                    let size = (width, 12);
                    let maximize = maxed.then(|| slot_of(case.slot));
                    let (buf, panes) = (std::cell::RefCell::new(None), std::cell::RefCell::new(PaneRects::default()));
                    let frame = NavFrame {
                        focus: Some(focus), context_pane: keys.then_some(case.pane), chat_title: case.chat_title, preview: case.preview,
                        full, held, maximize, keep: Some(&buf), panes: Some(&panes), ..NavFrame::default()
                    };
                    paint_chrome_nav(size, status, Vec::new(), (String::new(), Vec::new(), 0, case.drawer), None, frame);
                    frames += 1;
                    let (buf, panes) = (buf.borrow().clone().unwrap(), *panes.borrow());
                    let rect = match case.slot { PaneFocus::NavTree => panes.nav, PaneFocus::Preview => panes.preview, PaneFocus::Llm => panes.llm, PaneFocus::Repl => panes.repl };
                    if rect.width < 3 { continue; }
                    let reference = bare_frame(size, full, maximize);
                    let at = format!("{}, {state}, keys {keys}, {width} columns", case.label);
                    let y = rect.y - 1;
                    // The cells the clock holds on the top row are not the row's.
                    let clock_cells = format!(" {} ", clock_label(chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap(), width)).chars().count() as u16;
                    let limit = if y == 0 && width > clock_cells + 2 { width - 1 - clock_cells } else { u16::MAX };
                    let end_x = (rect.x + rect.width - 1).min(limit);
                    let cell = |x: u16| buf[(x, y)].symbol().to_string();
                    let is_frame = |s: &str| !s.is_empty() && s.chars().all(|c| GLYPHS.contains(c));
                    // a cell that is not text is the frame's, over the whole width of the pane's row
                    for x in rect.x..(rect.x + rect.width).min(limit) {
                        let s = cell(x);
                        if is_frame(&s) && s != reference[(x, y)].symbol() {
                            failures.push(format!("{at}: cell {x} is {s:?}, the frame has {:?}", reference[(x, y)].symbol()));
                        }
                    }
                    // the text runs of the interior: the left group, and the status words at the right
                    let mut runs: Vec<(u16, String)> = Vec::new();
                    let mut x = rect.x + 1;
                    while x < end_x {
                        let s = cell(x);
                        let w = s.width().max(1) as u16;
                        if !is_frame(&s) {
                            match runs.last_mut() { Some((start, t)) if *start as usize + t.width() == x as usize => t.push_str(&s), _ => runs.push((x, s)) }
                        }
                        x += w;
                    }
                    let name_w = format!(" {name}").width();
                    let cells = (end_x.saturating_sub(rect.x + 1)) as usize;
                    if cells < name_w + 1 { continue; }
                    // wherever text meets a frame glyph (or the clock's cells) one blank cell stands between them, at either end of a run
                    for (_, run) in &runs {
                        if !run.starts_with(' ') || !run.ends_with(' ') { failures.push(format!("{at}: text touches the frame or the clock: {run:?}")); }
                    }
                    let wants_status = case.slot == PaneFocus::Repl && panes.nav.width == 0;
                    let Some((first_x, mut left)) = runs.first().cloned() else { failures.push(format!("{at}: no text on the row")); continue };
                    if runs.len() > 2 { failures.push(format!("{at}: more than two groups: {runs:?}")); }
                    let mut status_run: Option<(u16, String)> = runs.get(1).cloned();
                    // the two groups touch where the row is full: the status words end the run, whole or cut at a mark
                    if wants_status && status_run.is_none() {
                        let n = status.chars().count();
                        let piece = (3..=n).rev().map(|k| if k == n { format!(" {status} ") } else { format!(" {}… ", status.chars().take(k).collect::<String>()) }).find(|p| left.ends_with(p.as_str()));
                        if let Some(p) = piece {
                            failures.push(format!("{at}: the status words touch the pieces at the left: {left:?}"));
                            left.truncate(left.len() - p.len());
                            status_run = Some((end_x - p.width() as u16, p));
                        }
                    }
                    // (c) the name is whole, first
                    if first_x != rect.x + 1 || !left.starts_with(&format!(" {name}")) { failures.push(format!("{at}: the name is not whole and first: {left:?}")); continue; }
                    let after = &left[format!(" {name}").len()..];
                    // (d) the hint is a whole entry or absent, last; the title between
                    let hint = hints.iter().filter(|h| after.trim_end().ends_with(&format!(" · {h}"))).max_by_key(|h| h.len());
                    if keys && hint.is_none() && hints.iter().any(|h| h.width() > 0 && after.contains(&h[..h.len().min(6)]) && after.contains("Hel")) {
                        failures.push(format!("{at}: a hint is shown cut: {after:?}"));
                    }
                    if !keys && after.contains(" Help") { failures.push(format!("{at}: a hint without the keys: {after:?}")); }
                    let title_part = hint.map_or(after.trim_end(), |h| after.trim_end().strip_suffix(&format!(" · {h}")).unwrap());
                    let hint_w = hint.map_or(0, |h| h.width() + 3);
                    if title.is_empty() {
                        if !title_part.is_empty() { failures.push(format!("{at}: a title where there is none: {title_part:?} in {left:?} hint {hint:?}")); }
                    } else if !title_part.is_empty() {
                        let whole = format!(" · {title}{keep}");
                        if title_part != whole {
                            // a cut one: the mark, the pin, and for a file's name its end
                            let body = title_part.strip_prefix(" · ").unwrap_or(title_part);
                            let body = body.strip_suffix(keep).unwrap_or(body);
                            let head: String = body.chars().take_while(|c| *c != '…').collect();
                            let last = title.chars().last().unwrap();
                            if !body.contains('…') || !title.starts_with(&head) || (!keep.is_empty() && !title_part.ends_with(keep)) {
                                failures.push(format!("{at}: a cut title with no mark or no pin: {title_part:?}"));
                            }
                            if case.preview.is_some() && !body.ends_with(last) { failures.push(format!("{at}: the file's end is lost: {title_part:?}")); }
                            if body.width() + 1 < crate::ui::chrome::border_row::MIN_CUT { failures.push(format!("{at}: a cut of {} cells: {title_part:?}", body.width())); }
                        }
                    }
                    // (e) the status words: on the drawer's border while the nav is not laid out, whole or cut with the mark, at the right
                    match (wants_status, &status_run) {
                        (false, Some(r)) => failures.push(format!("{at}: status words where the nav carries them: {r:?}")),
                        (true, Some((_, t))) => {
                            let words = t.trim();
                            if words != status && !(words.ends_with('…') && status.starts_with(&words[..words.len() - '…'.len_utf8()])) {
                                failures.push(format!("{at}: the status words are neither whole nor cut with the mark: {t:?}"));
                            }
                            if !t.starts_with(' ') || !t.ends_with(' ') { failures.push(format!("{at}: status piece unpadded: {t:?}")); }
                        }
                        _ => {}
                    }
                    let title_w = title_part.width();
                    let room_after_name = cells - name_w;
                    // the order of claim
                    if wants_status && held && status_run.is_none() && room_after_name >= 2 + 4 {
                        failures.push(format!("{at}: a held word is not shown with {room_after_name} cells free"));
                    }
                    let min_title = 3 + (keep.width() + crate::ui::chrome::border_row::MIN_CUT).min(title.width() + keep.width());
                    if wants_status && !held && !title.is_empty() && title_part.is_empty() && status_run.is_some() && room_after_name >= min_title {
                        failures.push(format!("{at}: the idle status took the room of a title that would fit"));
                    }
                    if wants_status && hint.is_some() && status_run.is_none() && room_after_name - title_w - hint_w >= 2 + 4 {
                        failures.push(format!("{at}: the hint took the room of the status words"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} failures in {frames} frames, the first 40: {:#?}", failures.len(), &failures[..failures.len().min(40)]);
}

/// The nav pane's cells of each of its rows, the trailing blanks cut.
fn nav_cells(rows: &[String], nav: ratatui::layout::Rect) -> Vec<String> {
    rows[nav.y as usize..nav.bottom() as usize]
        .iter()
        .map(|r| r.chars().skip(nav.x as usize).take(nav.width as usize).collect::<String>().trim_end().to_string())
        .collect()
}

/// `n` tree rows, `file000.jl` on, each name `pad` x's longer, with the cursor on row `cursor`.
fn file_rows(n: usize, cursor: usize, pad: usize) -> Vec<NavRow> {
    (0..n)
        .map(|i| {
            let caret = if i == cursor { ">" } else { " " };
            (format!("{caret} · file{i:03}{}.jl", "x".repeat(pad)), i == cursor, false, false, None, 0.0, false, false, None, false)
        })
        .collect()
}

/// One frame of the nav pane from `scroll`: the rows painted, the pane's rect, the spill's segments and the scroll
/// the frame ends on. The nav rows are mode-independent (a mode reaches them only through the Sessions contrast
/// lever, off here), so the fixture paints in the default mode.
fn paint_nav(size: (u16, u16), status: &str, tree: Vec<NavRow>, nav: NavFrame) -> (Vec<String>, ratatui::layout::Rect, Vec<NavSpillSeg>, u16) {
    let repl = (String::new(), Vec::new(), 0, DrawerContent::Repl);
    let (rows, .., rect, segs, scroll) = paint_chrome_nav(size, status, tree, repl, None, nav);
    (rows, rect, segs, scroll)
}

/// The nav pane alone, its list `list` rows, from `scroll`.
fn paint_list(list: u16, status: &str, tree: Vec<NavRow>, scroll: u16) -> (Vec<String>, ratatui::layout::Rect, Vec<NavSpillSeg>, u16) {
    paint_nav((0, 0), status, tree, NavFrame { scroll, alone: Some(list), ..NavFrame::default() })
}

/// With a tree longer than the pane and the cursor on its last row, the status's lines and the spacer under them
/// are the pane's first rows and the cursor's row is drawn beneath them.
#[test]
fn a_long_tree_keeps_the_status_on_the_panes_first_rows_and_draws_the_cursor() {
    for size in [(200, 60), (120, 30)] {
        let (rows, nav, ..) = paint_nav(size, "ready\nsecond line", file_rows(300, 299, 0), NavFrame::default());
        let shown = nav_cells(&rows, nav);
        assert_eq!(&shown[..3], ["status: ready", "second line", ""], "{size:?}: {shown:#?}");
        let cursor = shown.iter().position(|r| r == "> · file299.jl");
        assert!(cursor.is_some_and(|y| y > 2), "{size:?}: the cursor's row is not drawn: {shown:#?}");
        assert!(!shown[3..].iter().any(|r| r.starts_with("status:")), "{size:?}: a second status");
    }
}

/// The spill's segments name the tree rows actually drawn, each at the row it is drawn on, and never a status
/// row, whatever the scroll.
#[test]
fn the_spill_names_the_tree_rows_drawn_where_they_are_drawn() {
    for cursor in [0, 40, 150, 299] {
        let (rows, nav, segs, _) = paint_nav((200, 60), "ready\nsecond line", file_rows(300, cursor, 80), NavFrame { spill: true, ..NavFrame::default() });
        let shown = nav_cells(&rows, nav);
        let drawn: Vec<u16> = (0..shown.len()).filter(|&y| shown[y].contains(" · file")).map(|y| nav.y + y as u16).collect();
        let named: Vec<u16> = segs.iter().map(|s| s.row).collect();
        assert!(!drawn.is_empty() && named == drawn, "{cursor}: segments {named:?}, drawn tree rows {drawn:?}");
        for seg in &segs {
            let cells = &shown[(seg.row - nav.y) as usize];
            assert_eq!(seg.x, nav.x);
            assert!(seg.text.starts_with(cells.trim_end_matches('\u{2026}')), "{cursor}: {:?} over {cells:?}", seg.text);
        }
        let cursor_row = format!("> · file{cursor:03}");
        assert!(shown.iter().any(|r| r.starts_with(&cursor_row)), "{cursor}: cursor not drawn");
    }
}

/// A nav row longer than the pane ends at the pane's edge with the mark the border row uses: its marks at the start (the
/// cursor, the tree's signs, a session's count) stay and its name is cut, in cells, so a double-width letter is never
/// drawn half and nothing passes the edge. The annotation line is cut the same way, and a row that fits is as it was.
#[test]
fn a_row_longer_than_the_pane_ends_at_its_edge_with_the_mark() {
    let latin = format!("{}_long_name_here.txt", "abcdefghij".repeat(8));
    let japanese = "日本語のとても長いファイル名のテスト用ファイルですよ.txt";
    let row = |text: String, selected, count| (text, selected, false, false, None, 0.0, false, false, count, false);
    let began = std::time::Instant::now();
    for size in [(200, 60), (120, 40), (80, 30), (50, 30), (30, 30)] {
        let named = format!("  . {latin}");
        let end = named.len();
        let tree = vec![
            row(format!("> v {latin}"), true, None),
            row(format!("  . {latin}"), false, None),
            row(format!("> . {japanese}"), true, None),
            row(format!("    . {japanese}"), false, None),
            row(format!("{named} · idle"), false, Some((end, " #3".to_string()))),
            row("  . short.txt".to_string(), false, None),
        ];
        let kept = std::cell::RefCell::new(None);
        let (_, nav, ..) = paint_nav(size, "ready", tree, NavFrame { keep: Some(&kept), concept: Some(&format!("annotation: (none) \u{2014} files/{latin}")), ..NavFrame::default() });
        let buf = kept.borrow().clone().unwrap();
        // Each row's text, a double-width letter's second cell skipped, as `cells` of the pane's row.
        let cells: Vec<String> = (nav.y..nav.bottom())
            .map(|y| {
                let mut row = String::new();
                let mut x = nav.x;
                while x < nav.right() {
                    let symbol = buf[(x, y)].symbol();
                    row.push_str(symbol);
                    x += unicode_width::UnicodeWidthStr::width(symbol).max(1) as u16;
                }
                row
            })
            .collect();
        let edge = nav.width as usize;
        // The six tree rows follow the status and its spacer, a blank row and the annotation line follow them.
        let first = cells.iter().position(|r| r.starts_with("> v")).unwrap_or_else(|| panic!("{size:?}: no tree in {cells:#?}"));
        let width_of = |r: &str| unicode_width::UnicodeWidthStr::width(r);
        for (at, what) in [(0, "a Latin name"), (1, "a Latin name"), (2, "a Japanese name"), (3, "a Japanese name"), (4, "a session's name"), (7, "the annotation")] {
            let r = cells[first + at].trim_end();
            // A session's count and glance follow the cut name where there is room for them.
            let marked = if at == 4 { r.contains('\u{2026}') } else { r.ends_with('\u{2026}') };
            assert!(marked, "{size:?}: {what}, {r:?}, is not cut with the mark in {edge} cells");
            assert!(width_of(r) <= edge, "{size:?}: {r:?} passes the pane's {edge} cells");
        }
        // The marks at the start stay where the pane has room for them and a few letters of the name.
        if edge >= 8 {
            for (at, marks) in [(0, "> v a"), (1, "  . a"), (2, "> . "), (3, "    . "), (4, "  . a")] {
                assert!(cells[first + at].starts_with(marks), "{size:?}: {:?} lost its marks", cells[first + at]);
            }
        }
        // A session's count stays whole behind a cut name where the pane has room for both.
        if edge >= 16 {
            let counted = cells[first + 4].trim_end();
            assert!(counted.contains('\u{2026}') && counted.ends_with("#3 \u{b7} idle"), "{size:?}: {counted:?}");
        }
        // A row that fits is not cut.
        if edge >= 13 {
            assert_eq!(cells[first + 5].trim_end(), "  . short.txt", "{size:?}");
        }
    }
    assert!(began.elapsed() < std::time::Duration::from_secs(3), "the sweep took {:?}", began.elapsed());
}

/// The Projects tree's own rows, made from an answer with a long workspace name, a long status sentence on the root and long
/// project, part, goal and task names, end at the pane's edge with the mark in every pane width, and a row that fits is not cut. A
/// task's state is whole before its cut title wherever the pane has 20 cells or more.
#[test]
fn a_long_projects_row_ends_at_the_panes_edge_with_the_mark() {
    use crate::net::transport::{ProjectGoal, ProjectNode, ProjectTask, ProjectsRead, SharedProjectsReply};
    use crate::ui::nav::{format_tree_row, is_finished, Hub, ProjectsView};
    let long = |what: &str| format!("{what} {}", "with a name far longer than any pane of the window is wide ".repeat(2));
    let node = |name: String, parts: &[&str]| ProjectNode { name, kind: "project".into(), parts: parts.iter().map(|p| p.to_string()).collect(), ..ProjectNode::default() };
    let task = |id: &str, state: &str| ProjectTask { id: id.into(), title: long("A task"), state: state.into() };
    let goal = ProjectGoal { id: "g".into(), title: long("A goal"), state: "met".into(), tasks: vec![task("t", "ready"), task("u", "done")] };
    let mut view = ProjectsView::default();
    view.told(SharedProjectsReply::Tree(ProjectsRead {
        revision: 1,
        connected: false,
        goals_listed: "all".into(),
        workspace: "7f3a9c01d5e24b68a0c3f1e9b2d47a56".into(),
        workspace_name: long("A workspace"),
        chosen: true,
        top: vec!["a".into()],
        nodes: [("a", ProjectNode { goals: vec![goal], ..node(long("A project"), &["b"]) }), ("b", node(long("A part"), &[]))].into_iter().map(|(id, n)| (id.to_string(), n)).collect(),
        ..ProjectsRead::default()
    }));
    let open: std::collections::HashSet<String> =
        ["projects:", "projects:t/a", "projects:t/a#goals", "projects:t/a#goals/g", "projects:t/a#subprojects"].into_iter().map(String::from).collect();
    let rows = view.rows(&Hub::Up, &open, Vec::new());
    let texts: Vec<String> = rows.iter().enumerate().map(|(i, r)| format_tree_row(r, i == 0, false)).collect();
    // The root, the project, its group of goals, the goal, its two tasks, its group of parts, the part, its groups of chats and of
    // places and the Sandbox.
    assert_eq!(texts.len(), 14, "{texts:#?}");
    for size in [(200, 60), (120, 40), (80, 40), (50, 40), (30, 40)] {
        let tree: Vec<NavRow> = texts.iter().enumerate().map(|(i, t)| (t.clone(), i == 0, false, false, None, 0.0, false, false, None, is_finished(&rows[i].node))).collect();
        let (painted, nav, ..) = paint_nav(size, "ready", tree, NavFrame::default());
        let shown = nav_cells(&painted, nav);
        let edge = nav.width as usize;
        let first = shown.iter().position(|r| r.starts_with("> v")).unwrap_or_else(|| panic!("{size:?}: no root row in {shown:#?}"));
        let width_of = |r: &str| unicode_width::UnicodeWidthStr::width(r);
        for (at, what) in [(0, "the root row's status sentence"), (1, "the project's name"), (3, "the goal's title"), (4, "the task's title"), (5, "the done task's title"), (7, "the part's name")] {
            let r = shown[first + at].trim_end();
            assert!(r.ends_with('\u{2026}'), "{size:?}: {what}, {r:?}, is not cut with the mark in {edge} cells");
            assert!(width_of(r) <= edge, "{size:?}: {r:?} passes the pane's {edge} cells");
        }
        // The groups' rows and the Sandbox's fit a pane of this width or are cut the same way, and never pass it.
        for at in [2, 6, 8, 9, 10, 11, 12, 13] {
            let r = shown[first + at].trim_end();
            assert!(width_of(r) <= edge && (width_of(&texts[at]) <= edge) == !r.ends_with('\u{2026}'), "{size:?}: {r:?}");
        }
        assert!(edge < 20 || shown[first + 4].starts_with("          . ready · "), "{size:?}: {:?} lost its state", shown[first + 4]);
    }
}

/// A finished row's title is crossed out, to the mark that cuts it where the pane is too narrow for it, and the cursor's caret, the
/// indent and the sign before it are not; the letters keep the row's color. A row that is not finished has no cell crossed out.
#[test]
fn a_finished_rows_title_is_crossed_out_and_its_signs_are_not() {
    let row = |text: String, cursor, finished| -> NavRow { (text, cursor, false, false, None, 0.0, false, false, None, finished) };
    let long = "Fit the drift data ".repeat(4);
    let title = "a b c"; // read by its spaces alone it would begin as a row's signs do
    let kept = std::cell::RefCell::new(None);
    let tree = vec![
        row(format!(">       > {title}"), true, true),
        row(format!("        . {title}"), false, true),
        row(format!("        . {title}"), false, false),
        row(format!("          . {long}"), false, true),
    ];
    let (_, nav, ..) = paint_nav((0, 0), "ready", tree, NavFrame { alone: Some(30), keep: Some(&kept), ..NavFrame::default() });
    let buf = kept.borrow().clone().expect("the painted buffer");
    let line = |y: u16| (nav.x..nav.right()).map(|x| buf[(x, y)].clone()).collect::<Vec<_>>();
    let text = |cells: &[ratatui::buffer::Cell]| cells.iter().map(|c| c.symbol()).collect::<String>().trim_end().to_string();
    let first = (nav.y..nav.bottom()).find(|&y| text(&line(y)).starts_with('>')).expect("the cursor's row");
    let struck = |y: u16| text(&line(y).into_iter().skip_while(|c| !c.modifier.contains(Modifier::CROSSED_OUT)).take_while(|c| c.modifier.contains(Modifier::CROSSED_OUT)).collect::<Vec<_>>());
    let count = |y: u16| line(y).iter().filter(|c| c.modifier.contains(Modifier::CROSSED_OUT)).count();
    assert_eq!((struck(first), count(first)), (title.to_string(), title.len()));
    assert_eq!((struck(first + 1), count(first + 1)), (title.to_string(), title.len()));
    assert_eq!(count(first + 2), 0, "a row that is not finished");
    let cut = text(&line(first + 3));
    assert!(cut.ends_with('\u{2026}') && struck(first + 3) == cut.trim_start_matches(['.', ' ']), "{cut:?}: {:?}", struck(first + 3));
    assert_eq!(count(first + 3), nav.width as usize - 12, "the line ends with the text");
    assert!(line(first)[10..15].iter().all(|c| c.fg == Color::LightYellow) && line(first + 1)[10..15].iter().all(|c| c.modifier.contains(Modifier::DIM)));
}

/// A tree that fits sits under the status's two rows (an empty status is its label alone) and a spacer, then the annotation
/// and key lines, each with a blank row before it.
#[test]
fn a_short_tree_sits_under_the_statuss_two_rows() {
    for (status, first) in [("ready", "status: ready"), ("", "status:")] {
        let (rows, nav, ..) = paint_nav((200, 60), status, file_rows(5, 4, 0), NavFrame::default());
        let shown = nav_cells(&rows, nav);
        let want = [first, "", "", "  · file000.jl", "  · file001.jl", "  · file002.jl", "  · file003.jl", "> · file004.jl", "", "c AA06 ⏎ BB06", "", "key: (none)"];
        assert_eq!(&shown[..want.len()], want, "{status:?}: {shown:#?}");
    }
}

/// In a pane too short for the status, its spacer and a tree row, the status gives way from its foot: the tree
/// keeps a row and the cursor is drawn on it, wherever it is.
#[test]
fn a_short_pane_keeps_a_tree_row_for_the_cursor() {
    for h in 8..=14 {
        for cursor in [0, 150, 299] {
            let (rows, nav, ..) = paint_nav((200, h), "ready\nsecond line", file_rows(300, cursor, 0), NavFrame::default());
            let shown = nav_cells(&rows, nav);
            let cursor_row = format!("> · file{cursor:03}.jl");
            assert!(shown.iter().any(|r| *r == cursor_row), "{h} {cursor}: {shown:#?}");
            assert!(shown[0].starts_with("status: ready") || shown[0] == cursor_row, "{h} {cursor}: {shown:#?}");
        }
    }
}

/// Frame to frame, with the scroll carried as the window carries it: over list heights 1 to 20, statuses of 0, 1
/// and 3 lines, stale starting scrolls (an older build's, past the end) and a cursor that walks down, up and
/// jumps, every frame draws the cursor (or, with no cursor, the tree's first row), and painting again from the
/// scroll a frame ends on ends on that same scroll.
#[test]
fn the_cursor_is_drawn_every_frame_and_the_scroll_settles() {
    let walk = [Some(30), Some(31), Some(32), Some(31), Some(30), Some(29), Some(0), Some(1), Some(59), Some(58), None, Some(0), Some(59), Some(0)];
    for list in 1..=20u16 {
        for status in ["", "ready", "one\ntwo\nthree"] {
            for start in [0u16, 5, 30, u16::MAX] {
                let mut scroll = start;
                for (step, cursor) in walk.iter().enumerate() {
                    let tree = file_rows(60, cursor.unwrap_or(usize::MAX), 0);
                    let (rows, nav, _, end) = paint_list(list, status, tree.clone(), scroll);
                    let shown = nav_cells(&rows, nav);
                    let want = match cursor {
                        Some(c) => format!("> · file{c:03}.jl"),
                        None => "  · file000.jl".to_string(),
                    };
                    let at = format!("list {list}, status {status:?}, start {start}, step {step} ({cursor:?}), scroll {scroll} -> {end}");
                    assert!(shown.iter().any(|r| *r == want), "{at}: {want:?} not drawn in {shown:#?}");
                    let (.., again) = paint_list(list, status, tree, end);
                    assert_eq!(again, end, "{at}: a repaint moved the scroll");
                    scroll = end;
                }
            }
        }
    }
}

/// The workspace picker's rows (its path, the two legend rows, the account row when an account is shown, then the
/// entries) sit ahead of its cursor in the scrolled body: the cursor's entry is drawn wherever it is, in a list of
/// one row up, frame to frame.
#[test]
fn the_pickers_cursor_is_drawn_under_its_own_header_rows() {
    let row = |text: String, selected: bool, attention: bool| -> NavRow { (text, selected, false, false, None, 0.0, false, attention, None, false) };
    let picker = |cursor: usize, account: bool| -> Vec<NavRow> {
        let mut rows = vec![
            row("workspace picker · /home/dir".into(), false, false),
            row("  → into · ← up · ↓ move · Esc cancel".into(), false, false),
            row("  n Claude · b bare · x Codex".into(), false, false),
        ];
        if account {
            rows.push(row("  account: work · a next".into(), false, true));
        }
        rows.extend((0..300).map(|i| row(format!("{} ▸ dir{i:03}/", if i == cursor { ">" } else { " " }), i == cursor, false)));
        rows
    };
    for list in 1..=8u16 {
        for account in [false, true] {
            let mut scroll = 0;
            for cursor in [0, 1, 2, 150, 299, 0] {
                let (rows, nav, _, end) = paint_list(list, "ready", picker(cursor, account), scroll);
                let shown = nav_cells(&rows, nav);
                let want = format!("> ▸ dir{cursor:03}/");
                assert!(shown.iter().any(|r| *r == want), "list {list}, account {account}, cursor {cursor}: {shown:#?}");
                scroll = end;
            }
        }
    }
}

/// The update's mark is on the bottom border, one border cell after the version stamp, in the color of its kind, and
/// it is only cells of that border: every other row of the frame, every rect the frame lays out, the nav's status
/// rows (with a word held on them) and the stamp itself are the same with and without it. It takes its long words,
/// its short ones or none by the room left before the corner, and is not drawn where the stamp is not.
#[test]
fn the_mark_is_on_the_bottom_border_after_the_stamp_and_moves_no_pane() {
    use sot_protocol::{Mark, MarkKind};
    let kept = std::cell::RefCell::new(None);
    let frame = |width: u16, update: Option<&Mark>| {
        let repl = ("draft".to_string(), Vec::new(), 0, DrawerContent::Repl);
        paint_chrome_nav((width, 30), "pinned", file_rows(3, 0, 0), repl, None, NavFrame { update, keep: Some(&kept), ..Default::default() })
    };
    let ready = Mark { long: "update 0.7.4 ready: quit keeping sessions, then start again".into(), short: "0.7.4 ready".into(), kind: MarkKind::Ready };
    let stamp = " fe 0 · be 0 ";
    // A bare bottom row with `words`, a space either side, written over it one border cell after the stamp: the only
    // cells a mark may change.
    let with_words = |bare: &[String], words: &str| {
        let mut row: Vec<char> = bare[29].chars().collect();
        let at = 2 + stamp.chars().count() + 1;
        for (i, c) in format!(" {words} ").chars().enumerate() {
            row[at + i] = c;
        }
        row.into_iter().collect::<String>()
    };

    let (plain, marked) = (frame(120, None), frame(120, Some(&ready)));
    assert_eq!(plain.0[..29], marked.0[..29], "a row above the bottom border changed");
    assert!(plain.0.iter().any(|row| row.contains("pinned")), "the held word is on the status rows: {:#?}", plain.0);
    assert_eq!((plain.1, plain.2, plain.3, plain.4, plain.5, plain.6, plain.8), (marked.1, marked.2, marked.3, marked.4, marked.5, marked.6, marked.8), "a rect or a scroll moved");
    assert!(plain.0[29].chars().skip(2).collect::<String>().starts_with(&format!("{stamp}─")), "{}", plain.0[29]);
    assert_eq!(marked.0[29], with_words(&plain.0, &ready.long));

    // The color is the kind's: the stamp's own gray for a release on its way, green for ready, yellow for a warning.
    for (kind, color) in [(MarkKind::Coming, Color::DarkGray), (MarkKind::Ready, Color::LightGreen), (MarkKind::Warning, Color::Yellow)] {
        frame(120, Some(&Mark { kind, ..ready.clone() }));
        let buf = kept.borrow_mut().take().expect("the painted buffer");
        let first = 2 + stamp.chars().count() as u16 + 2;
        assert_eq!((buf[(first, 29)].symbol(), buf[(first, 29)].fg), ("u", color), "{kind:?}");
        assert_eq!(buf[(3, 29)].fg, Color::DarkGray, "the stamp keeps its own color beside a {kind:?} mark");
    }

    // The words by the room: 16 cells are the corner, the stamp and one border cell, 2 the mark's spaces, and the
    // row's last 2 (one border cell and the corner) are left alone.
    for (width, want) in [(79, Some(ready.long.as_str())), (78, Some(ready.short.as_str())), (31, Some(ready.short.as_str())), (30, None)] {
        let (rows, bare) = (frame(width, Some(&ready)).0, frame(width, None).0);
        match want {
            Some(words) => assert_eq!(rows[29], with_words(&bare, words), "{width} cells"),
            None => assert_eq!(rows[29], bare[29], "{width} cells: no words fit, so the border is the bare one"),
        }
        let end = |rows: &[String]| rows[29].chars().rev().take(2).collect::<String>();
        assert_eq!(end(&rows), end(&bare), "{width} cells: the row's last two cells were written over: {}", rows[29]);
    }
    // Too narrow for the stamp: neither is drawn.
    let narrow = frame(15, Some(&ready)).0;
    assert!(!narrow[29].contains("fe") && !narrow[29].contains("ready"), "{}", narrow[29]);
}

/// A Sessions row's count is its own span right after the session's name: the name keeps the row's color, the count has the
/// strip's ink in every row (the cursor's too), and the glance follows it in the row's color again.
#[test]
fn a_sessions_row_shows_its_count_after_its_name() {
    let row = |text: &str, selected: bool, count: Option<(usize, String)>| (text.to_string(), selected, false, false, None, 0.0, false, false, count, false);
    let tree = vec![
        row("  . alpha · idle", false, Some((9, " #3".to_string()))),
        row("> . bravo · idle", true, Some((9, " #99+".to_string()))),
        row("  . charlie · idle", false, None),
    ];
    let kept = std::cell::RefCell::new(None);
    let frame = NavFrame { keep: Some(&kept), ..NavFrame::default() };
    let (rows, ..) = paint_chrome_nav((120, 40), "ready", tree, (String::new(), Vec::new(), 0, DrawerContent::Repl), None, frame);
    let buf = kept.borrow().clone().unwrap();
    let find = |text: &str| {
        let y = rows.iter().position(|r| r.contains(text)).unwrap_or_else(|| panic!("no {text:?} in {rows:?}"));
        let x = rows[y].find(text).map(|byte| rows[y][..byte].chars().count()).unwrap() as u16;
        (x, y as u16)
    };
    for text in ["  . alpha #3 · idle", "> . bravo #99+ · idle", "  . charlie · idle"] {
        find(text);
    }
    let (r, g, b) = crate::ui::chrome::STRIP_COUNT_RGB;
    let ink = Color::Rgb(r, g, b);
    for (name, count, glance) in [("alpha", "#3", "idle"), ("bravo", "#99+", "idle")] {
        let (x, y) = find(&format!("{name} {count}"));
        let name_style = (buf[(x, y)].fg, buf[(x, y)].modifier);
        let count_cell = &buf[(x + name.len() as u16 + 1, y)];
        assert_eq!(count_cell.fg, ink, "{name}: the count has its own ink");
        assert_ne!(name_style.0, ink, "{name}: the name keeps the row's color");
        let (gx, gy) = find(&format!("{count} · {glance}"));
        let glance_cell = &buf[(gx + count.len() as u16 + 3, gy)];
        assert_eq!((glance_cell.fg, glance_cell.modifier), name_style, "{name}: what follows the count is the row's own style again");
    }
}

/// The total is on the bottom border one cell after the stamp, in the strip's ink, and the update's mark follows it a border
/// cell later; with no new posts the border is the bare one, and a total that does not fit before the corner is not drawn.
#[test]
fn the_total_follows_the_version_and_the_update_mark_follows_it() {
    use sot_protocol::{Mark, MarkKind};
    let kept = std::cell::RefCell::new(None);
    let frame = |width: u16, new_posts: u16, update: Option<&Mark>| {
        let repl = ("draft".to_string(), Vec::new(), 0, DrawerContent::Repl);
        let (rows, ..) = paint_chrome_nav((width, 30), "pinned", file_rows(3, 0, 0), repl, None, NavFrame { new_posts: crate::ui::drawer::chat::NewPosts { posts: new_posts, mentions: 0 }, update, keep: Some(&kept), ..Default::default() });
        rows
    };
    let ready = Mark { long: "update 0.7.4 ready".into(), short: "0.7.4 ready".into(), kind: MarkKind::Ready };
    let stamp = " fe 0 · be 0 ";
    let (bare, counted, both) = (frame(120, 0, None), frame(120, 7, None), frame(120, 7, Some(&ready)));
    assert_eq!(bare[..29], counted[..29], "a row above the bottom border changed");
    assert!(counted[29].chars().skip(2).collect::<String>().starts_with(&format!("{stamp}─ #7 ─")), "{}", counted[29]);
    assert!(both[29].chars().skip(2).collect::<String>().starts_with(&format!("{stamp}─ #7 ─ update 0.7.4 ready ")), "{}", both[29]);
    assert!(frame(120, 250, None)[29].contains(" #99+ "), "a total past 99 reads 99+");
    assert_eq!(frame(120, 0, None)[29], bare[29]);
    // The count's own ink, and the stamp keeps its own.
    frame(120, 7, None);
    let buf = kept.borrow_mut().take().expect("the painted buffer");
    let first = 2 + stamp.chars().count() as u16 + 2;
    assert_eq!((buf[(first, 29)].symbol(), buf[(first, 29)].fg), ("#", Color::Rgb(233, 178, 61)));
    assert_eq!(buf[(3, 29)].fg, Color::DarkGray);
    // 16 cells are the corner, the stamp and one border cell; the total needs 4 more and the row's last 2 cells stay alone.
    assert!(frame(22, 7, None)[29].contains("#7") && !frame(21, 7, None)[29].contains("#7"), "{} / {}", frame(22, 7, None)[29], frame(21, 7, None)[29]);
}

/// A mention's badge is filled in the Sessions list and on the border, the space round it is not, and the counts of
/// the other rows keep their plain ink.
#[test]
fn a_mention_fills_the_rows_and_the_totals_badge() {
    use crate::ui::drawer::chat::NewPosts;
    let row = |text: &str, count: Option<(usize, String)>| (text.to_string(), false, false, false, None, 0.0, false, false, count, false);
    let tree = vec![
        row("  . alpha · idle", Some((9, " @2".to_string()))),
        row("  . bravo · idle", Some((9, " #5".to_string()))),
    ];
    let kept = std::cell::RefCell::new(None);
    let frame = NavFrame { new_posts: NewPosts { posts: 7, mentions: 2 }, keep: Some(&kept), ..NavFrame::default() };
    let (rows, ..) = paint_chrome_nav((120, 40), "ready", tree, (String::new(), Vec::new(), 0, DrawerContent::Repl), None, frame);
    let buf = kept.borrow().clone().unwrap();
    let (fill, ink, plain) = (Color::Rgb(250, 250, 215), Color::Rgb(24, 24, 24), Color::Rgb(233, 178, 61));
    let at = |text: &str| {
        let y = rows.iter().position(|r| r.contains(text)).unwrap_or_else(|| panic!("no {text:?} in {rows:?}"));
        (rows[y][..rows[y].find(text).unwrap()].chars().count() as u16, y as u16)
    };
    let (x, y) = at("alpha @2");
    let badge = &buf[(x + 6, y)];
    assert_eq!((badge.symbol(), badge.fg, badge.bg), ("@", ink, fill), "the list's badge is filled");
    assert_ne!(buf[(x + 5, y)].bg, fill, "the space before it is not");
    assert_ne!(buf[(x + 8, y)].bg, fill, "nor the space after it");
    let (x, y) = at("bravo #5");
    assert_eq!((buf[(x + 6, y)].fg, buf[(x + 6, y)].bg == fill), (plain, false), "a plain count is not filled");
    // The border's total is the mentions alone, filled, with the border's own cells round it.
    let total = rows.iter().position(|r| r.contains("─ @2 ─")).expect("the total on the border");
    let col = rows[total].find("@2").map(|b| rows[total][..b].chars().count()).unwrap() as u16;
    assert_eq!((buf[(col, total as u16)].fg, buf[(col, total as u16)].bg), (ink, fill), "the total's badge is filled");
    assert_ne!(buf[(col - 1, total as u16)].bg, fill, "the border cell before it is not");
}

/// The overview is drawn as one pane: one title, `overview`, over the preview's and the agent pane's cells, the divider
/// between them gone from the border rows, and the focused pane's color while it has the keys; no pane changes its rectangle,
/// so no terminal is resized. Where the panes are not at one height (the drawer under the preview alone), the title stands over
/// the preview alone, the divider stays, and the agent pane keeps its own title.
#[test]
fn the_overview_is_one_pane_titled_overview_and_resizes_no_terminal() {
    let paint = |overview: Option<bool>, focus: PaneFocus, drawer_closed: bool, maximize: Option<crate::ui::persist::settings::Slot>| {
        let (kept, panes) = (std::cell::RefCell::new(None), std::cell::RefCell::new(PaneRects::default()));
        let nav = NavFrame { keep: Some(&kept), panes: Some(&panes), overview, maximize, focus: Some(focus), drawer_closed, ..NavFrame::default() };
        let (rows, ..) = paint_chrome_nav((200, 50), "ready", Vec::new(), (String::new(), Vec::new(), 0, DrawerContent::Repl), None, nav);
        (rows, kept.into_inner().expect("a painted buffer"), panes.into_inner())
    };
    let nav = PaneFocus::NavTree;
    let (plain_rows, plain_buf, plain) = paint(None, nav, true, None);
    let (rows, buf, over) = paint(Some(false), nav, true, None);
    assert_eq!((over.preview, over.llm, over.nav), (plain.preview, plain.llm, plain.nav), "no pane changes its rectangle");
    let top = over.preview.y - 1;
    let divider = over.preview.x + over.preview.width;
    assert!(plain_rows[top as usize].contains("preview") && plain_rows[top as usize].contains("llm"), "two titles without it: {}", plain_rows[top as usize]);
    assert_eq!(plain_buf[(divider, top)].symbol(), "\u{252c}", "a junction at the divider without it");
    let title = &rows[top as usize];
    assert!(title.contains("overview") && !title.contains("preview") && !title.contains("llm"), "one title: {title}");
    assert_eq!(buf[(divider, top)].symbol(), "\u{2500}", "no junction where the divider was");
    assert_eq!(plain_buf[(divider, top + 1)].symbol(), "\u{2502}");
    assert_ne!(buf[(divider, top + 1)].symbol(), "\u{2502}", "no divider through the overview");
    let at = title[..title.find("overview").unwrap()].chars().count() as u16;
    assert_eq!(buf[(at, top)].fg, Color::DarkGray, "an idle pane's color while the tree has the keys");
    // the keys in the overview: its title in the focused color, from either pane it covers
    for focus in [PaneFocus::Preview, PaneFocus::Llm] {
        assert_eq!(paint(Some(true), focus, true, None).1[(at, top)].fg, Color::LightCyan, "the focused color with the keys, focus {focus:?}");
    }
    // the drawer open under the preview alone: the overview covers the preview, and the agent pane keeps its title and divider
    let (rows, buf, over) = paint(Some(false), nav, false, None);
    let title = &rows[(over.preview.y - 1) as usize];
    assert!(title.contains("overview") && title.contains("llm"), "the agent pane keeps its title: {title}");
    assert_eq!(buf[(over.preview.x + over.preview.width, over.preview.y - 1)].symbol(), "\u{252c}", "the divider stays");
    // the agent pane maximized leaves no preview: the overview has no rectangle and draws nothing
    let (rows, ..) = paint(Some(false), nav, true, Some(crate::ui::persist::settings::Slot::Llm));
    assert!(!rows[0].contains("overview"), "no overview over a window with no preview: {}", rows[0]);
}

/// The open Queue is drawn over the whole window, in the rectangle every session's widgets have, whatever stands beneath it: its rows are the
/// same over any drawer and any maximized pane, with no navigation pane, and the status line's words are on its top border. The preview and the
/// agent pane keep the cells they have without it.
#[test]
fn the_queue_has_the_whole_window_and_the_panes_beneath_it_keep_their_cells() {
    use crate::ui::persist::settings::Slot;
    let paint = |queue: bool, drawer_closed: bool, full: bool, maximize: Option<Slot>| {
        let panes = std::cell::RefCell::new(PaneRects::default());
        let nav = NavFrame { panes: Some(&panes), overview: queue.then_some(true), queue, maximize, focus: Some(PaneFocus::Preview), drawer_closed, full, ..NavFrame::default() };
        let drawer = if drawer_closed || queue { DrawerContent::Closed } else { DrawerContent::Repl };
        let (rows, ..) = paint_chrome_nav((200, 50), "ready", Vec::new(), (String::new(), Vec::new(), 0, drawer), None, nav);
        (rows, panes.into_inner())
    };
    let whole = paint(false, false, false, Some(Slot::Repl)).1.repl;
    let (alone, _) = paint(true, true, false, None);
    assert!(alone[0].contains(" queue "), "its title: {}", alone[0]);
    assert!(alone[0].contains(" ready "), "the status line's words: {}", alone[0]);
    for (full, maximize) in [(false, None), (true, None), (false, Some(Slot::Llm)), (false, Some(Slot::Preview)), (false, Some(Slot::Repl)), (false, Some(Slot::Nav))] {
        let (_, plain) = paint(false, false, full, maximize);
        let (rows, over) = paint(true, false, full, maximize);
        assert_eq!(rows, alone, "the drawer full: {full}, {maximize:?} maximized");
        assert_eq!((over.queue, over.preview, over.llm), (whole, plain.preview, plain.llm), "the drawer full: {full}, {maximize:?} maximized");
        assert_eq!((over.nav.area(), over.repl.area()), (0, 0), "the drawer full: {full}, {maximize:?} maximized");
    }
}

/// A navigation pane that is not laid out, under the Queue, a drawer at full height or a maximized pane, keeps its place in the tree.
#[test]
fn a_covered_navigation_pane_keeps_its_place_in_the_tree() {
    use crate::ui::persist::settings::Slot;
    let tree = |cursor: usize| (0..200).map(|i| (format!("row {i}"), i == cursor, false, false, None, 0.0, false, false, None, false)).collect::<Vec<NavRow>>();
    let scroll = |from: u16, queue: bool, maximize: Option<Slot>, full: bool| {
        let nav = NavFrame { overview: queue.then_some(true), queue, maximize, scroll: from, drawer_closed: !full, full, ..NavFrame::default() };
        paint_chrome_nav((200, 50), "ready", tree(100), (String::new(), Vec::new(), 0, DrawerContent::Closed), None, nav).8
    };
    let stands = scroll(80, false, None, false);
    assert_eq!(scroll(stands, false, None, false), stands);
    for (queue, maximize, full) in [(true, None, false), (false, Some(Slot::Llm), false), (false, Some(Slot::Repl), false), (false, None, true)] {
        assert_eq!(scroll(stands, queue, maximize, full), stands, "the Queue {queue}, {maximize:?} maximized, a full drawer {full}");
    }
}

/// A session held for placing in Projects mode is the navigation pane's title on its top border, with the keys in the pane and
/// without them, in place of the mode's words.
#[test]
fn a_held_session_is_the_navigation_panes_title() {
    let top = |placing: Option<&str>, focus: PaneFocus| {
        let nav = NavFrame { placing, focus: Some(focus), drawer_closed: true, ..NavFrame::default() };
        let (rows, ..) = paint_chrome_nav((200, 50), "ready", Vec::new(), (String::new(), Vec::new(), 0, DrawerContent::Repl), None, nav);
        rows[0].clone()
    };
    for focus in [PaneFocus::NavTree, PaneFocus::Preview] {
        assert!(top(Some("placing alpha"), focus).contains("placing alpha"), "{focus:?}: {:?}", top(Some("placing alpha"), focus));
        assert!(!top(Some("placing alpha"), focus).contains("mode:") && !top(None, focus).contains("placing"), "{focus:?}");
    }
    assert!(top(None, PaneFocus::Preview).contains("mode: files"), "{:?}", top(None, PaneFocus::Preview));
}

/// In a pane 36 cells wide the cursor's row in Projects mode is cut, so what it says is read whole at the pane's foot, whatever the
/// row is of: why a place does not open, the command that joins a workspace, what a long listing left out. A row that fits says it
/// itself and nothing is added; and a row the cursor is not on is not shown. An open question has the row's place. The frame says which
/// rows' text it drew, as it drew it, and the question whole only where the pane holds it.
#[test]
fn a_cut_row_of_the_mode_is_read_whole_at_the_foot_and_the_frame_says_what_it_drew() {
    let words = "no folder at this address on the hub host-a; it may be gone or on another computer";
    let address = "/mnt/storage/lab/Projects/atlas/2026/run3";
    let says = format!("{address} · {words}");
    let paint = |rows: Vec<NavRow>, says: Option<&str>, asked: Option<&str>, height: u16| {
        let drawn = std::cell::RefCell::default();
        let frame = NavFrame { alone: Some(height), projects: Some((says, asked)), drawn: Some(&drawn), ..NavFrame::default() };
        let lines = paint_nav((0, 0), "ready", rows, frame).0;
        (lines.iter().map(|l| l.trim_end().to_string()).collect::<Vec<_>>(), drawn.into_inner())
    };
    let row = |text: &str, cursor: bool| -> NavRow { (text.to_string(), cursor, false, false, None, 0.0, false, false, None, false) };
    let tight = |text: &str| text.split_whitespace().collect::<String>();

    let cut = format!(">       . {says}");
    let (lines, (rows, _)) = paint(vec![row("  Data (2)", false), row(&cut, true)], Some(&says), None, 30);
    assert!(lines[..3] == ["status: ready", "", ""] && tight(&lines.concat()).ends_with(&tight(&says)), "{lines:#?}");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[1].0 == 1 && rows[1].1.ends_with('…') && !rows[1].1.contains(address) && lines.contains(&rows[1].1), "{rows:?} {lines:#?}");

    for says in [
        "Projects · this daemon has joined no shared workspace; join one with `sotd shared join`, giving the invitation on standard input",
        "Demo lab · the hub's link to the server is down; this may be out of date",
        "2205 of 7000 entries are not listed, those after frame_04794_of_the_series.txt",
        "alpha · suggested Atlas · [running] [mail waits] /projects/alpha",
    ] {
        let lines = paint(vec![row(&format!("> v {says}"), true)], Some(says), None, 30).0;
        assert!(tight(&lines.concat()).ends_with(&tight(says)), "{lines:#?}");
        // The rows it needs beyond the foot's three are taken from the tree's end; a shorter one starts at the place's first row.
        let at = lines.iter().rposition(|l| l.starts_with(says.split(' ').next().unwrap())).unwrap();
        assert!(at == 27 || (at < 27 && !lines[29].is_empty()), "{at}: {lines:#?}");
    }

    let (lines, (rows, _)) = paint(vec![row("> . /srv/x · opening", true)], Some("/srv/x · opening"), None, 30);
    assert_eq!((lines.concat().matches("opening").count(), rows), (1, vec![(0, "> . /srv/x · opening".to_string())]), "{lines:#?}");

    let question = format!("open {address} in the project's chat on host-a? y: open · any other key leaves it");
    let (lines, (_, asked)) = paint(vec![row(&cut, true)], Some(&says), Some(&question), 30);
    let shown = tight(&lines.concat());
    assert!(tight(&asked).contains(&tight(&question)) && shown.ends_with(&tight(&question)) && !shown.contains(&tight(words)), "{asked:?} {lines:#?}");
    let (_, (_, asked)) = paint(vec![row(&cut, true)], Some(&says), Some(&question), 3);
    assert!(!tight(&asked).contains(&tight(address)), "a pane too short for the question drew {asked:?}");
}

/// Five rows of a status in a pane 36 cells wide.
const FIVE_ROWS: &str = "The quick brown fox jumps over the lazy dog while the build finishes and every suite reports back to the lane that started it before noon today";

/// No row of the tree moves for what stands above or below it. In Files and in Projects mode, in panes of few rows and of many, the
/// cursor walks down a tree of short and long names and up again, and at each place the frame is painted with no status, a short
/// one, one of two rows and one of five, and with a question open: the tree's rows are where the status's two rows and the spacer
/// put them, the scroll is what the same walk over short names alone has, and only the rows at the tree's end give way to what the
/// foot holds, but where the cursor's own row would be covered. (A question in a pane of four rows takes one of the status's.) In a
/// pane of twenty rows or more the status at the foot does not move for the cursor either.
#[test]
fn no_row_of_the_tree_moves_for_the_words_above_and_below_it() {
    let row = |i: usize, cursor: usize, long: bool| -> NavRow {
        let name = format!("row{i:02}{}", if long && i % 3 != 0 { " with a name that is longer than the pane is wide".repeat(1 + i % 3 / 2) } else { String::new() });
        (format!("{} . {name}", if i == cursor { ">" } else { " " }), i == cursor, false, false, None, 0.0, false, false, None, false)
    };
    let label = |i: usize| row(i, usize::MAX, true).0[4..].to_string();
    // The tree's rows as painted: each one's number and the pane's row it is on.
    let places = |rows: &[String]| -> Vec<(usize, usize)> {
        rows.iter().enumerate().filter_map(|(y, r)| Some((r.strip_prefix("> . row").or_else(|| r.strip_prefix("  . row"))?.get(..2)?.parse().ok()?, y))).collect()
    };
    let walk = |n: usize| (0..n).chain((0..n - 1).rev()).collect::<Vec<_>>();
    for projects in [false, true] {
        for (h, n) in [(4u16, 6), (7, 6), (12, 30), (20, 6), (20, 30)] {
            let paint = |cursor: usize, long: bool, status: &str, asked: Option<&str>, scroll: u16| {
                let says = label(cursor);
                let frame = NavFrame { alone: Some(h), scroll, projects: projects.then_some((Some(says.as_str()), asked)), ..NavFrame::default() };
                let (rows, .., end) = paint_nav((0, 0), status, (0..n).map(|i| row(i, cursor, long)).collect(), frame);
                (places(&rows), end, rows)
            };
            let mut scroll = 0;
            let mut foots = std::collections::HashSet::new();
            for cursor in walk(n) {
                let (rest, end, _) = paint(cursor, false, "", None, scroll);
                let question = Some("open it? y: open").filter(|_| h > 4);
                for (status, asked) in [("", None), ("ready", None), ("ready\nsecond line", None), (FIVE_ROWS, None), ("ready", question)] {
                    let (drawn, at, rows) = paint(cursor, true, status, asked, scroll);
                    let what = format!("projects {projects}, {n} rows in {h}, cursor {cursor}, status {status:?}, asked {asked:?}: {rows:#?}");
                    if status == FIVE_ROWS {
                        foots.insert(rows.iter().rposition(|r| r.starts_with("status: The quick")));
                    }
                    let top = 3.min(h as usize - 1);
                    assert!(drawn.iter().all(|&(i, y)| y + at as usize == top + i), "a row is not where the scroll puts it: {what}");
                    let (_, y) = *drawn.iter().find(|(i, _)| *i == cursor).unwrap_or_else(|| panic!("no cursor: {what}"));
                    if at != end {
                        // Every row the tree has left is above the cursor's, whose own row would have been covered.
                        assert!(drawn.last().is_some_and(|last| last.1 == y) && rest.iter().any(|&(i, r)| i == cursor && r > y), "the tree scrolled: {what}");
                    } else {
                        assert!(rest.starts_with(&drawn), "a row moved from {rest:?}: {what}");
                    }
                }
                scroll = end;
            }
            assert!(h < 20 || (foots.len() == 1 && !foots.contains(&Some(0))), "projects {projects}, {n} rows in {h}: the status stood at the rows {foots:?}");
        }
    }
}

/// The status has two rows at the pane's top. One that is longer ends its second row with the mark and stands whole at the pane's
/// foot, over the tree's last rows; one that is not has nothing there. In Projects mode it stands above the place of the cursor's
/// row; and one that says the open question is not said there a second time.
#[test]
fn a_status_longer_than_its_two_rows_is_whole_at_the_foot() {
    let tight = |text: &str| text.split_whitespace().collect::<String>();
    let paint = |status: &str, tree, projects| {
        let (rows, nav, ..) = paint_nav((0, 0), status, tree, NavFrame { alone: Some(30), projects, ..NavFrame::default() });
        nav_cells(&rows, nav)
    };
    let shown = paint(FIVE_ROWS, file_rows(60, 0, 0), None);
    assert_eq!(shown[..4], ["status: The quick brown fox jumps", "over the lazy dog while the build …", "", "> · file000.jl"], "{shown:#?}");
    assert!(tight(&shown[25..].concat()) == tight(&format!("status: {FIVE_ROWS}")) && shown[24] == "  · file021.jl", "{shown:#?}");
    let shown = paint("ready\nsecond line", file_rows(60, 0, 0), None);
    assert!(shown[..3] == ["status: ready", "second line", ""] && shown[29] == "  · file026.jl", "{shown:#?}");
    let says = "a name far longer than the thirty-six cells this pane has";
    let row = |text: String| -> NavRow { (text, true, false, false, None, 0.0, false, false, None, false) };
    let shown = paint(FIVE_ROWS, vec![row(format!("> . {says}"))], Some((Some(says), None)));
    assert_eq!(tight(&shown[22..].concat()), tight(&format!("status: {FIVE_ROWS}{says}")), "{shown:#?}");
    let shown = paint(FIVE_ROWS, vec![row(format!("> . {says}"))], Some((Some(says), Some(FIVE_ROWS))));
    assert!(tight(&shown[4..].concat()).ends_with(&tight(&format!("key: (none){FIVE_ROWS}"))), "{shown:#?}");
}
