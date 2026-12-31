//! Tests of the free-prompt screen reading: captured frames, menus, glyphs and the typed-line gate.

// Existing wake fixtures all use the wake line; supplied-line behavior is tested separately.
fn prompt_of(lines: &[String], cursor: Option<(u16, u16)>, agent: &str, windows: bool) -> Result<Prompt, &'static str> {
    super::prompt_of(lines, cursor, agent, windows, WAKE_LINE)
}

use super::*;

fn prompt_free_on(lines: &[String], cursor: Option<(u16, u16)>, agent: &str, windows: bool) -> bool {
    prompt_of(lines, cursor, agent, windows) == Ok(Prompt::Empty)
}

fn lines(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

fn free(l: &[&str], cur: Option<(u16, u16)>) -> bool {
    prompt_free_on(&lines(l), cur, "claude", false)
}

const R: &str = "\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}";

fn boxed(line: &str) -> Vec<String> {
    vec![rule80(), line.to_string(), rule80()]
}

#[test]
fn a_box_holding_the_wake_line_names_it() {
    let held = format!("\u{276f}\u{a0}{WAKE_LINE}");
    assert_eq!(prompt_of(&boxed(&held), Some((1, 2)), "claude", false), Ok(Prompt::HoldsLine));
    // As a wake leaves it: the cursor at the END of the text.
    let end = 2 + WAKE_LINE.chars().count() as u16;
    assert_eq!(prompt_of(&boxed(&held), Some((1, end)), "claude", false), Ok(Prompt::HoldsLine));
    assert_eq!(prompt_of(&boxed("\u{276f}\u{a0}"), Some((1, 2)), "claude", false), Ok(Prompt::Empty));
    assert_eq!(prompt_of(&boxed("\u{276f}\u{a0}hello"), Some((1, 2)), "claude", false), Err("input not empty"));
}

#[test]
fn a_windows_10_repaint_without_the_separator_holds_the_typed_line() {
    // Captured on Windows 10 build 19045: the console host overwrote the prompt's NBSP with the typed line.
    let rule = "\u{2500}".repeat(116);
    let cursor = Some((1, 43));
    for glyph in [">", "\u{276f}"] {
        let row = format!("{glyph}{WAKE_LINE}");
        let rows = vec![rule.clone(), format!("{row:<116}"), rule.clone()];
        assert_eq!(typed_refusal(&rows, cursor, "claude", true, WAKE_LINE), None);
        // Both an owed Enter and a restarted daemon's boot look use this exact-line check.
        assert_eq!(prompt_of(&rows, cursor, "claude", true), Ok(Prompt::HoldsLine));
        assert!(typed_refusal(&rows, cursor, "claude", false, WAKE_LINE).is_some());
        assert!(prompt_of(&rows, cursor, "claude", false).is_err());
        assert!(!prompt_free_on(&rows, cursor, "claude", true));
        for other in [format!("{WAKE_LINE} and more"), WAKE_LINE[..WAKE_LINE.len() - 1].to_string()] {
            assert!(typed_refusal(&rows, cursor, "claude", true, &other).is_some());
        }
    }
    // Page replies share the supplied-text gate, including this repaint.
    let reply = "[sot-page] Continue with the change.";
    let rows = vec![rule.clone(), format!(">{reply:<115}"), rule];
    assert_eq!(typed_refusal(&rows, Some((1, 1 + reply.len() as u16)), "claude", true, reply), None);
}

fn bfree(line: &str, col: u16, windows: bool) -> bool {
    prompt_free_on(&boxed(line), Some((1, col)), "claude", windows)
}

#[test]
fn free_prompts() {
    for windows in [false, true] {
        // A suggestion as the wake reads it: the dim text blank.
        assert!(bfree("\u{276f}\u{a0}", 2, windows));
    }
}

#[test]
fn drafts_dialogs_and_missing_cursors_are_not_free() {
    for w in [false, true] {
        // The cursor at the draft's end (clause b), and text before the glyph (clause a).
        assert!(!bfree("\u{276f}\u{a0}hello", 7, w));
        assert!(!bfree("x\u{276f}\u{a0}", 3, w));
    }
    assert!(!free(&["\u{276f}", "Allow this action? (y/n)"], Some((1, 24))));
    assert!(!free(&["\u{276f}"], None));
    assert!(!free(&["\u{276f}"], Some((5, 1))));
}

#[test]
fn an_agent_without_a_predicate_is_never_free() {
    for windows in [false, true] {
        assert!(!prompt_free_on(&lines(&["\u{203a}"]), Some((0, 1)), "codex", windows));
        assert!(!prompt_free_on(&lines(&["\u{276f}"]), Some((0, 1)), "codex", windows));
    }
}

fn on(l: &[&str], cur: (u16, u16), windows: bool) -> bool {
    prompt_free_on(&lines(l), Some(cur), "claude", windows)
}

/// A claude row at rest, captured live on Linux (2026-10-01): cursor (8, 2), after a grey suggestion. Identifying text scrubbed.
const LINUX_IDLE: [&str; 13] = [
    "● Monitor event: a watched row changed state                                                                     │",
    "                                                                                                                 │",
    "● Nothing to act on; staying idle.                                                                               │",
    "  Waiting for the next case.                                                                                     │",
    "                                                                                                                 │",
    "✻ Sautéed for 3s · done 9:21 AM · 2 monitors still running                                                       │",
    "                                                                         ✔ Update installed · Restart to update  │",
    "───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────",
    "❯\u{a0}ready for the next case",
    "───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────",
    "  Opus 5.5 [00000000] acct ·think:xhigh | v2.1.285 | demo:main | 0 uncommitted",
    "  Session: 1k (in:1k out:1k) | $0.00",
    "  ⏵⏵ auto mode on · 2 monitors · ← for agents",
];

/// A claude row mid-turn, captured live on Linux (2026-10-01): the spinner is live above the box and the cursor still sits at (8, 2). Line 2 is a queued input echoed with the glyph OUTSIDE the box.
const LINUX_TURN_A: [&str; 13] = [
    "     (ctrl+b to run in background)                                                                               │",
    "                                                                                                                 │",
    "❯ [sot-comm] you have mail: run comm-poll.sh                                                                     │",
    "  ctrl+x ctrl+s to send now                                                                                      │",
    "                                                                                                                 │",
    "✢ Levitating… (56s · ↓ 3.4k tokens)                                                                              │",
    "                                                                         ✔ Update installed · Restart to update  │",
    "───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────",
    "❯\u{a0}Press up to edit queued messages",
    "───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────",
    "  Opus 5.5 [00000000] acct ·think:xhigh | v2.1.285 | demo:main | 0 uncommitted",
    "  Session: 1k (in:1k out:1k) | $0.00",
    "  ⏵⏵ auto mode on · 2 monitors · ← for agents",
];

// Windows: REAL captures of a claude row mid-turn on Windows (2026-10-01, Claude Code 2.1.282, the row's own
// screen read, trailing spaces trimmed by the reader), statusline id and cost scrubbed. rows 75, cols 203,
// cursor (69, 2) = row 7 here, col 2. The prompt is the single byte '>' and the rules are U+2500 x 203: Claude
// Code's `figures` fallback, chosen when its unicode check fails (on Windows: no WT_SESSION, TERM other than
// xterm-256color, ...); the statusline's '√' is the same fallback for '✔'.
const WIN_RULE: &str = "───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────";
/// Mid-turn: the spinner and the running tool are live above the box.
const WIN_TURN_A: [&str; 13] = [
    "  ⎿  Running… (8s)",
    "     (ctrl+b to run in background)",
    "",
    "✢ Prestidigitating… (38s · ↓ 584 tokens)",
    "  ⎿  Tip: Hit shift+tab to cycle between manual mode, auto-accept edit mode, and plan mode",
    "",
    WIN_RULE,
    ">",
    WIN_RULE,
    "  Opus 5.5 (1M context) [00000000] think:medium | v2.1.282 | demo:main | 0 uncommitted                                                                    √ Update installed · Restart to update",
    "  Session: 197k (in:197k out:471) | $0.00",
    "  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents",
    "",
];
/// DERIVED from WIN_TURN_A (not captured): the turn ended; lines 0, 1 and 3 replaced by finished-turn text.
const WIN_REST: [&str; 13] = [
    "  ⎿  Done.",
    "",
    "",
    "✻ Worked for 38s",
    "  ⎿  Tip: Hit shift+tab to cycle between manual mode, auto-accept edit mode, and plan mode",
    "",
    WIN_RULE,
    ">",
    WIN_RULE,
    "  Opus 5.5 (1M context) [00000000] think:medium | v2.1.282 | demo:main | 0 uncommitted                                                                    √ Update installed · Restart to update",
    "  Session: 197k (in:197k out:471) | $0.00",
    "  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents",
    "",
];
/// DERIVED from WIN_REST: a quoted ">" output line at row 1 (put the cursor on it at (1, 2)).
const WIN_QUOTED: [&str; 13] = [
    "  ⎿  Done.",
    "> quoted text",
    "",
    "✻ Worked for 38s",
    "  ⎿  Tip: Hit shift+tab to cycle between manual mode, auto-accept edit mode, and plan mode",
    "",
    WIN_RULE,
    ">",
    WIN_RULE,
    "  Opus 5.5 (1M context) [00000000] think:medium | v2.1.282 | demo:main | 0 uncommitted                                                                    √ Update installed · Restart to update",
    "  Session: 197k (in:197k out:471) | $0.00",
    "  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents",
    "",
];

#[test]
fn linux_rest_capture_is_free() {
    // The grey suggestion as the wake reads it: blank.
    let mut idle = LINUX_IDLE;
    idle[8] = "\u{276f}\u{a0}";
    assert!(on(&idle, (8, 2), false));
}

/// Two live captures of a claude row at rest, scrubbed, one second apart: a background agent's footer below the box ticks (`3m 9s` to `3m 11s`); every other row is identical.
fn footer_frame(text: &str) -> Vec<String> {
    text.lines().filter(|l| !l.starts_with("cols=")).map(String::from).collect()
}

/// REAL: Claude Code 2.1.288, agent view off, one background sub-agent, 80x24 (2026-10-03), scrubbed. The screen
/// reader that took them trims U+00A0 (`str::trim_end`); the wake's reader keeps the prompt's, so with `nbsp` a row
/// that is the bare `❯` gets it back. The trailer gives the cursor.
fn cc288(text: &str, nbsp: bool) -> (Vec<String>, (u16, u16)) {
    let mut lines = Vec::new();
    let mut cursor = None;
    for l in text.lines() {
        if let Some(rest) = l.strip_prefix("cols=") {
            let at = rest.split_whitespace().find_map(|w| w.strip_prefix("cursor=")).expect("cursor= in the trailer");
            let (r, c) = at.split_once(',').expect("row,col");
            cursor = Some((r.parse().unwrap(), c.parse().unwrap()));
        } else if nbsp && l == "\u{276f}" {
            lines.push("\u{276f}\u{a0}".to_string());
        } else {
            lines.push(l.to_string());
        }
    }
    (lines, cursor.expect("a trailer"))
}

#[test]
fn cc288_agent_view_off_rest_reads_free() {
    let rests = [
        include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-1-rest.txt"),
        include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-4-esc.txt"),
        include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-5-esc2.txt"),
    ];
    for text in rests {
        let (l, cur) = cc288(text, true);
        assert_eq!((l.len(), cur), (24, (15, 2)));
        for windows in [false, true] {
            assert_eq!(prompt_of(&l, Some(cur), "claude", windows), Ok(Prompt::Empty));
        }
    }
}

#[test]
fn cc288_rest_with_the_one_agent_footer_reads_free() {
    // DERIVED from the f6 rest capture, with the footer of the live M4 failure on rc9.12 (agent view on, 2.1.288).
    let (mut l, cur) = cc288(include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-1-rest.txt"), true);
    l[19] = "  ⏵⏵ auto mode on (shift+tab to cycle) · /tasks to see subagents · ← 1 agent".to_string();
    for windows in [false, true] {
        assert_eq!(prompt_of(&l, Some(cur), "claude", windows), Ok(Prompt::Empty));
    }
}

/// A box of `rows` between two rules `width` wide, and the cursor after the last row's text, as Claude Code leaves it.
fn wrapped_box(width: usize, rows: &[&str]) -> (Vec<String>, Option<(u16, u16)>) {
    let mut l = vec!["\u{2500}".repeat(width)];
    l.extend(rows.iter().map(|r| r.to_string()));
    l.push("\u{2500}".repeat(width));
    let last = rows.len();
    (l, Some((last as u16, rows[last - 1].chars().count() as u16)))
}

/// REAL (Claude Code 2.1.312, 2026-10-27, typed into a live box and never sent): a line wider than the box is drawn
/// inline and word-wrapped, each further row indented two columns; a break drops its run of spaces (two here), and a
/// path longer than a row moves to the next row and breaks inside itself. A pane narrower than the line is free, and
/// the gate before Enter reads the line across its rows; one character more, less or changed in any row refuses.
#[test]
fn a_line_wider_than_the_pane_wraps_and_passes_the_gate() {
    let n = |w: usize| vec!["\u{2500}".repeat(w), "\u{276f}\u{a0}".to_string(), "\u{2500}".repeat(w)];
    let page83 = "[sot-page] Make a decision page for your question with /decision-page, then stamp blocked again with the same question and its Page: the card asked for one at 19:05 from the Radiant.";
    let rows83 = [
        "\u{276f}\u{a0}[sot-page] Make a decision page for your question with /decision-page, then",
        "  stamp blocked again with the same question and its Page: the card asked for one",
        "  at 19:05 from the Radiant.",
    ];
    let page60 = "[sot-page] (b) Keep /srv/data/example-project/results/run-2026-10-27/figure-03-recovery-versus-signal-to-noise.png and check it.  Two spaces before this, then ordinary prose that wraps.";
    let rows60 = [
        "\u{276f}\u{a0}[sot-page] (b) Keep",
        "  /srv/data/example-project/results/run-2026-10-27/figure-",
        "  03-recovery-versus-signal-to-noise.png and check it.",
        "  Two spaces before this, then ordinary prose that wraps.",
    ];
    for windows in [false, true] {
        assert_eq!(prompt_of(&n(20), Some((1, 2)), "claude", windows), Ok(Prompt::Empty), "a narrow pane is free");
        for (width, text, rows) in [(83, page83, &rows83[..]), (60, page60, &rows60[..])] {
            let (l, cur) = wrapped_box(width, rows);
            assert_eq!(typed_refusal(&l, cur, "claude", windows, text), None, "{width} columns");
            assert_eq!(super::prompt_of(&l, cur, "claude", windows, text), Ok(Prompt::HoldsLine), "{width} columns");
            // The 100th character lies in a middle row of both lines.
            let changed: String = text.chars().enumerate().map(|(i, c)| if i == 100 { '#' } else { c }).collect();
            assert_ne!(changed, text);
            for other in [format!("{text} and more"), text[..text.len() - 1].to_string(), changed] {
                assert!(typed_refusal(&l, cur, "claude", windows, &other).is_some(), "{width} columns: {other}");
            }
            // A person's word added in a middle row, and the cursor moved off the last row.
            let mut edited = l.clone();
            edited[2].push_str(" and");
            assert!(typed_refusal(&edited, cur, "claude", windows, text).is_some(), "{width} columns");
            assert!(typed_refusal(&l, Some((1, 2)), "claude", windows, text).is_some(), "{width} columns");
        }
    }
    // The wake line in a box too narrow for it: left typed and not sent, a later tick completes it with Enter alone.
    let (l, cur) = wrapped_box(30, &["\u{276f}\u{a0}[sot-comm] you have mail: run", "  comm-poll.sh"]);
    assert_eq!(prompt_of(&l, cur, "claude", false), Ok(Prompt::HoldsLine));
}

#[test]
fn the_agent_footer_is_not_watched() {
    let a = footer_frame(include_str!("../../../tests/fixtures/comm_wake/footer-frame-a.txt"));
    let b = footer_frame(include_str!("../../../tests/fixtures/comm_wake/footer-frame-b.txt"));
    assert_eq!((a.len(), b.len()), (75, 75));
    for windows in [false, true] {
        assert!(prompt_free_on(&a, Some((67, 2)), "claude", windows));
    }
    assert_ne!(a, b, "the whole-frame hold saw the footer tick");
    assert_eq!(held_rows(&a, 67), held_rows(&b, 67));
    assert_eq!(held_rows(&a, 67).len(), 69);
    assert!(is_rule(&held_rows(&a, 67)[68]));
}

#[test]
fn the_spinner_above_the_box_is_watched() {
    let mut linux = LINUX_TURN_A;
    linux[5] = "✢ Levitating… (57s · ↓ 3.4k tokens)";
    assert_ne!(held_rows(&lines(&linux), 8), held_rows(&lines(&LINUX_TURN_A), 8));
    let mut win = WIN_TURN_A;
    win[3] = "✢ Prestidigitating… (39s · ↓ 584 tokens)";
    assert_ne!(held_rows(&lines(&win), 7), held_rows(&lines(&WIN_TURN_A), 7));
}

#[test]
fn one_turn_frame_reads_free() {
    // One frame of a working row reads free (its box shows the glyph, NBSP and a queued-message hint); only
    // the hold in `wake_if_free` protects it (itest `a_working_row_is_not_typed_into_until_it_rests`). The
    // queued-message hint read blank if it is dim (unverified); either way the hold protects the row.
    let mut turn = LINUX_TURN_A;
    turn[8] = "\u{276f}\u{a0}";
    assert!(on(&turn, (8, 2), false));
    assert_eq!(on(&WIN_TURN_A, (7, 2), true), !nbsp_required(true));
    let mut nbsp = WIN_TURN_A;
    nbsp[7] = ">\u{a0}";
    assert!(on(&nbsp, (7, 2), true));
}

#[test]
fn windows_takes_both_glyphs_inside_the_box() {
    assert_eq!(on(&WIN_REST, (7, 2), true), !nbsp_required(true));
    let mut nbsp = WIN_REST;
    nbsp[7] = ">\u{a0}";
    assert!(on(&nbsp, (7, 2), true));
    let mut bare = WIN_REST;
    bare[7] = "\u{276f}";
    assert_eq!(on(&bare, (7, 2), true), !nbsp_required(true));
    bare[7] = "\u{276f}\u{a0}";
    assert!(on(&bare, (7, 2), true));
    let mut idle = LINUX_IDLE;
    idle[8] = "\u{276f}\u{a0}";
    assert!(on(&idle, (8, 2), true));
}

#[test]
fn windows_quoted_lines_are_not_free() {
    assert!(!on(&WIN_QUOTED, (1, 2), true));
    let mut quoted = WIN_QUOTED;
    quoted[1] = "\u{276f} quoted text";
    assert!(!on(&quoted, (1, 2), true));
}

/// SYNTHETIC, from the layout of Claude Code's permission dialog: every option is `[pointer-or-space, " ", label]`.
const PERM_MENU: [&str; 10] = [
    "Bash command",
    "",
    "  rm -rf build",
    "  Remove the build directory",
    "",
    "Do you want to proceed?",
    "",
    "\u{276f} 1. Yes",
    "  2. Yes, and don't ask again for rm commands",
    "  3. No, and tell Claude what to do differently (esc)",
];
/// SYNTHETIC, from the layout of the AskUserQuestion dialog.
const ASKQ_MENU: [&str; 6] = [
    "Which approach?",
    "",
    "\u{276f} 1. Fast path",
    "     Skip the cache",
    "  2. Safe path",
    "  3. Type something.",
];

fn with_rules<const N: usize>(menu: [&str; N], rows: [usize; 2]) -> [&str; N] {
    let mut m = menu;
    m[rows[0]] = R;
    m[rows[1]] = R;
    m
}

#[test]
fn menus_are_never_free() {
    let perm_boxed = with_rules(PERM_MENU, [6, 8]);
    let askq_boxed = with_rules(ASKQ_MENU, [1, 3]);
    for windows in [false, true] {
        assert!(!on(&PERM_MENU, (7, 2), windows));
        assert!(!on(&perm_boxed, (7, 2), windows));
        assert!(!on(&ASKQ_MENU, (2, 2), windows));
        assert!(!on(&askq_boxed, (2, 2), windows));
    }
    let mut perm_gt = PERM_MENU;
    perm_gt[7] = "> 1. Yes";
    let mut perm_gt_boxed = perm_boxed;
    perm_gt_boxed[7] = "> 1. Yes";
    let mut askq_gt = ASKQ_MENU;
    askq_gt[2] = "> 1. Fast path";
    let mut askq_gt_boxed = askq_boxed;
    askq_gt_boxed[2] = "> 1. Fast path";
    assert!(!on(&perm_gt, (7, 2), true));
    assert!(!on(&perm_gt_boxed, (7, 2), true));
    assert!(!on(&askq_gt, (2, 2), true));
    assert!(!on(&askq_gt_boxed, (2, 2), true));
    assert!(!free(&["\u{276f} 1. Yes"], Some((0, 2))));
}

#[test]
fn dialog_inputs_are_never_free() {
    for windows in [false, true] {
        let ask = "\u{276f} press 1-3 or type your answer";
        assert!(!prompt_free_on(&lines(&[ask]), Some((0, 2)), "claude", windows));
        assert!(!bfree(ask, 2, windows));
        assert!(!bfree("\u{276f} describe a task for a new session", 2, windows));
    }
}

#[test]
fn an_empty_idle_prompt_as_the_wake_reads_it_is_free() {
    let mut idle = LINUX_IDLE;
    idle[8] = "\u{276f}\u{a0}";
    for windows in [false, true] {
        assert!(on(&idle, (8, 2), windows));
        assert!(on(&idle, (8, 1), windows));
        assert!(bfree("\u{276f}\u{a0}", 2, windows));
        assert!(bfree("\u{276f}\u{a0}", 1, windows));
    }
}

#[test]
fn a_glyph_then_a_space_is_not_free() {
    for windows in [false, true] {
        assert!(!bfree("\u{276f} text", 2, windows));
    }
    assert!(!bfree("> text", 2, true));
}

#[test]
fn output_lines_are_not_free() {
    // The real queued-input echo of a working row: the glyph sits outside the box.
    for windows in [false, true] {
        assert!(!on(&LINUX_TURN_A, (2, 2), windows));
    }
}

#[test]
fn a_bare_glyph_follows_the_switch() {
    for windows in [false, true] {
        assert_eq!(bfree("\u{276f}", 1, windows), !nbsp_required(windows));
        assert_eq!(bfree("\u{276f}", 2, windows), !nbsp_required(windows));
        // The agents-view task box with an empty placeholder (a voice state) reads as a bare glyph: free
        // wherever the NBSP is not required, the named Windows-only gap.
        assert_eq!(bfree("\u{276f}", 2, windows), !nbsp_required(windows));
    }
}

/// REAL, 2026-10-02 journal, Claude Code 2.1.285, 83 columns, cursor 41;3: a named session's box.
#[test]
fn a_named_session_box_is_free() {
    let rule = |n: usize| "\u{2500}".repeat(n);
    let top = format!("{} named-session \u{2500}", rule(49));
    let prompt = "\u{276f}\u{a0}".to_string();
    for windows in [false, true] {
        assert!(prompt_free_on(&[top.clone(), prompt.clone(), rule(83)], Some((1, 2)), "claude", windows));
    }
    let glued = format!("{}label\u{2500}", rule(10)); // no spaces around the label: not a border
    let two = format!("{} a {} b \u{2500}", rule(10), rule(10)); // two labels: not a border
    let inner = format!("{} a\u{2500}b \u{2500}", rule(10)); // a label containing the rule glyph
    let wide = " a label as wide as the line ".to_string(); // no rule left on either side
    for bad in [glued, two, inner, wide] {
        assert!(!prompt_free_on(&[bad, prompt.clone(), rule(83)], Some((1, 2)), "claude", false));
    }
}
const P_MAIN: &str = "  ● main";
const P_SUB: &str = "  ◯ general-purpose  background task                    13s · ↓ 41.0k tokens";
const F_LEADER: &str = "  ⏵⏵ auto mode on · 1 shell · ← for agents";
const F_DOWN: &str = "  ⏵⏵ auto mode on · 1 shell";
const F_SELECT: &str = "  ↑/↓ to select";
const F_VIEW: &str = "  Enter to view · x to stop";
/// The cursor in the probe frames' prompt row, where Claude Code leaves it in an empty prompt.
const AT: (u16, u16) = (16, 2);

fn rule80() -> String {
    "\u{2500}".repeat(80)
}

/// REAL layout, scrubbed: the 2026-10-02 probe captures (Claude Code 2.1.287, 80 columns, one background
/// agent). Rows 15-17 are the box, 18-19 the statusline, 20 the footer, 22-23 the agents panel.
fn probe(top: &str, prompt: &str, footer: &str, panel: [&str; 2]) -> Vec<String> {
    let rule = rule80();
    let mut f = vec![String::new(); 15];
    for l in [top, prompt, rule.as_str(), "  Opus 5.5 [00000000] acct ·think:xhigh | v2.1.287 | demo:main", "  Session: 51k (in:51k out:1k) | $0.00", footer, "", panel[0], panel[1], ""] {
        f.push(l.to_string());
    }
    f
}

/// The stuck-wake record's shape: a 4x80 screen, the prompt between two rules, the cursor at column 3 (1-based).
fn parsed(prompt: &str) -> vt100_ctt::Parser {
    let rule = "\u{2500}".repeat(80);
    let mut p = vt100_ctt::Parser::new(4, 80, 0);
    p.process(format!("{rule}\r\n{prompt}\r\n{rule}\x1b[2;3H").as_bytes());
    p
}

#[test]
fn the_leader_view_reads_free() {
    // Capture 10, and the same box with a named session's label in its top border.
    let named = format!("{} named-session \u{2500}", "\u{2500}".repeat(64));
    for top in [rule80(), named] {
        for windows in [false, true] {
            assert_eq!(prompt_of(&probe(&top, "\u{276f}\u{a0}", F_LEADER, [P_MAIN, P_SUB]), Some(AT), "claude", windows), Ok(Prompt::Empty));
        }
    }
}

#[test]
fn typed_into_main_table() {
    const L: &str = "[sot-comm] you have mail: run comm-poll.sh";
    let at = |col: u16| Some((16, col));
    let typed = |top: &str, prompt: &str, footer: &str, panel: [&str; 2], cur, windows| typed_refusal(&probe(top, prompt, footer, panel), cur, "claude", windows, L).is_none();
    let line = format!("\u{276f}\u{a0}{L}");
    // The line in a leader box, wherever the cursor sits on the prompt row.
    assert!(typed(&rule80(), &line, F_LEADER, [P_MAIN, P_SUB], at(2 + L.len() as u16), false));
    assert!(typed(&rule80(), &line, F_LEADER, [P_MAIN, P_SUB], at(2), false));
    assert!(typed_refusal(&boxed(&line), Some((1, 44)), "claude", false, L).is_none());
    // A focused panel under the box.
    assert!(!typed(&rule80(), &line, F_SELECT, [P_MAIN, "❯ ◯ general-purpose"], at(2), false));
    // The cursor on a panel row, off the box.
    assert!(!typed(&rule80(), &line, F_LEADER, [P_MAIN, P_SUB], Some((22, 0)), false));
    // The box empty, the line plus more, other text, no NBSP.
    assert!(!typed(&rule80(), "\u{276f}\u{a0}", F_LEADER, [P_MAIN, P_SUB], at(2), false));
    assert!(!typed(&rule80(), &format!("{line} and more"), F_LEADER, [P_MAIN, P_SUB], at(2), false));
    assert!(!typed(&rule80(), &format!("\u{276f}\u{a0}hello {L}"), F_LEADER, [P_MAIN, P_SUB], at(2), false));
    assert!(!typed(&rule80(), &format!("\u{276f} {L}"), F_LEADER, [P_MAIN, P_SUB], at(2), false));
    // A sub-agent's labelled box, its panel focused on it.
    let top = format!("{} background task \u{2500}", "\u{2500}".repeat(62));
    let viewing = ["  ◯ main", "❯ ● general-purpose  background task                    13s · ↓ 41.0k tokens"];
    assert!(!typed(&top, &line, F_SELECT, viewing, at(2), false));
    // Windows: either glyph; the NBSP, a space while it is not required, or a repaint without the separator.
    for glyph in ["\u{276f}", ">"] {
        assert!(typed(&rule80(), &format!("{glyph}\u{a0}{L}"), F_LEADER, [P_MAIN, P_SUB], at(2), true));
        assert_eq!(typed(&rule80(), &format!("{glyph} {L}"), F_LEADER, [P_MAIN, P_SUB], at(2), true), !nbsp_required(true));
        assert!(typed(&rule80(), &format!("{glyph}{L}"), F_LEADER, [P_MAIN, P_SUB], at(2), true));
        assert!(!typed(&rule80(), &format!("{glyph}\u{a0}{L} x"), F_LEADER, [P_MAIN, P_SUB], at(2), true));
    }
    // The line followed by Claude Code's dim suggestion: dim cells read blank, so the line still sits alone.
    let rule = "\u{2500}".repeat(80);
    let mut p = vt100_ctt::Parser::new(3, 80, 0);
    p.process(format!("{rule}\r\n\u{276f}\u{a0}{L}\x1b[2m try this\x1b[22m\r\n{rule}\x1b[2;{}H", 3 + L.len()).as_bytes());
    let seen = free_test_lines(p.screen());
    assert_eq!(typed_refusal(&seen, Some(p.screen().cursor_position()), "claude", false, L), None);
}

#[test]
fn a_view_of_another_agent_is_refused() {
    // Capture 08: the agent's task in the top border, the dot and the panel cursor on the agent. The
    // placeholder `Message @general-purpose…` as the wake reads it if dim (blank), and as plain text.
    let top = format!("{} background task \u{2500}", "\u{2500}".repeat(62));
    let viewing = ["  ◯ main", "❯ ● general-purpose  background task                    13s · ↓ 41.0k tokens"];
    assert_eq!(prompt_of(&probe(&top, "\u{276f}\u{a0}", F_SELECT, viewing), Some(AT), "claude", false), Err("agents panel focused or unrecognised"));
    assert_eq!(prompt_of(&probe(&top, "\u{276f}\u{a0}Message @general-purpose…", F_SELECT, viewing), Some(AT), "claude", false), Err("input not empty"));
}

#[test]
fn the_dot_on_another_agent_is_refused() {
    // DERIVED from capture 08 with no panel cursor, under the leader footer.
    let dot_on_sub = ["  ◯ main", "  ● general-purpose  background task                    13s · ↓ 41.0k tokens"];
    assert_eq!(prompt_of(&probe(&rule80(), "\u{276f}\u{a0}", F_LEADER, dot_on_sub), Some(AT), "claude", false), Err("the panel's dot is not on main"));
}

#[test]
fn panel_focus_is_refused() {
    // Captures 06 and 09 (the panel cursor on main) and 07 (on the agent): an Enter there opens a view.
    let on_sub = "❯ ◯ general-purpose  background task                    13s · ↓ 41.0k tokens";
    for (footer, panel) in [(F_SELECT, ["❯ ● main", P_SUB]), (F_VIEW, [P_MAIN, on_sub])] {
        assert_eq!(prompt_of(&probe(&rule80(), "\u{276f}\u{a0}", footer, panel), Some(AT), "claude", false), Err("agents panel focused or unrecognised"));
    }
}

#[test]
fn an_unknown_panel_layout_is_refused() {
    // DERIVED: a panel with no line for main, and a dot on a name other than main.
    for panel in [[P_SUB, ""], ["  ● team-lead", P_SUB]] {
        assert_eq!(prompt_of(&probe(&rule80(), "\u{276f}\u{a0}", F_LEADER, panel), Some(AT), "claude", false), Err("the panel's dot is not on main"));
    }
}

#[test]
fn a_draft_reads_not_free_wherever_its_cursor_sits() {
    // At Home the cursor sits where an empty prompt's does (col 2); only the text after the NBSP tells.
    for windows in [false, true] {
        assert_eq!(prompt_of(&boxed("\u{276f}\u{a0}hello"), Some((1, 2)), "claude", windows), Err("input not empty"));
        assert_eq!(prompt_of(&probe(&rule80(), "\u{276f}\u{a0}hello", F_LEADER, [P_MAIN, P_SUB]), Some(AT), "claude", windows), Err("input not empty"));
    }
    // On Windows, where the NBSP is not required (`NBSP_ON_WINDOWS`), a draft after a plain space, or after the ASCII
    // glyph, is still not free: only blanks after the glyph are.
    for line in ["\u{276f} hello", "> hello", "\u{276f} \u{a0}x"] {
        assert_eq!(prompt_of(&boxed(line), Some((1, 2)), "claude", true), Err("input not empty"), "{line:?}");
    }
    assert_eq!(prompt_of(&boxed("\u{276f} "), Some((1, 2)), "claude", true), Ok(Prompt::Empty), "the empty prompt, as ConPTY may draw it");
}

#[test]
fn a_dim_suggestion_reads_empty_and_a_draft_does_not() {
    let p = parsed("\u{276f}\u{a0}\x1b[2mtry this\x1b[22m");
    let seen = free_test_lines(p.screen());
    assert_eq!(seen[1], "\u{276f}\u{a0}");
    assert_eq!(prompt_of(&seen, Some(p.screen().cursor_position()), "claude", false), Ok(Prompt::Empty));
    let p = parsed("\u{276f}\u{a0}try this");
    let seen = free_test_lines(p.screen());
    assert_eq!(seen[1], "\u{276f}\u{a0}try this");
    assert_eq!(prompt_of(&seen, Some(p.screen().cursor_position()), "claude", false), Err("input not empty"));
    // Only the cursor's row is read this way: a dim line elsewhere keeps its text.
    let mut p = parsed("\u{276f}\u{a0}");
    p.process(b"\x1b[4;1H\x1b[2mfooter\x1b[22m\x1b[2;3H");
    assert_eq!(free_test_lines(p.screen())[3], "footer");
}

/// Claude Code 2.1.288's suggested reply, as captured from a live session on Linux (`run it` after a turn): the text after
/// the prompt's NBSP is SGR 2 and ends with a full reset (`ESC[0m`), not `ESC[22m`, and the cursor sits at column 2.
#[test]
fn cc288_a_suggested_reply_reads_empty() {
    let p = parsed("\u{276f}\u{a0}\x1b[2mrun it\x1b[0m\x1b[2;3H");
    let seen = free_test_lines(p.screen());
    assert_eq!(seen[1], "\u{276f}\u{a0}");
    assert_eq!(prompt_of(&seen, Some(p.screen().cursor_position()), "claude", false), Ok(Prompt::Empty));
}

#[test]
fn cc288_agent_view_off_panel_focus_is_refused() {
    for text in [
        include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-2-down1.txt"),
        include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-3-down2.txt"),
    ] {
        let (l, cur) = cc288(text, true);
        assert_eq!(cur, (23, 0));
        assert_eq!(prompt_of(&l, Some(cur), "claude", false), Err("not in an input box"));
        // The cursor put back on the prompt: the panel cursor alone refuses.
        assert_eq!(prompt_of(&l, Some((15, 2)), "claude", false), Err("agents panel focused or unrecognised"));
    }
}

#[test]
fn cc288_the_ticking_panel_is_not_held() {
    let (rest, _) = cc288(include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-1-rest.txt"), true);
    let (later, _) = cc288(include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-5-esc2.txt"), true);
    assert_ne!(rest, later);
    assert_eq!(held_rows(&rest, 15), held_rows(&later, 15));
}

#[test]
fn agent_view_focus_that_draws_nothing_reads_free() {
    // Capture 05 (2.1.287, agent view ON, the first ↓): focus left the input and nothing shows it. The named gap
    // of `panel_refusal`.
    assert_eq!(prompt_of(&probe(&rule80(), "\u{276f}\u{a0}", F_DOWN, [P_MAIN, P_SUB]), Some(AT), "claude", false), Ok(Prompt::Empty));
    assert_eq!(typed_refusal(&probe(&rule80(), &format!("\u{276f}\u{a0}{WAKE_LINE}"), F_DOWN, [P_MAIN, P_SUB]), Some(AT), "claude", false, WAKE_LINE), None);
}

#[test]
fn a_wake_line_with_more_or_less_is_a_draft() {
    for text in [format!("{WAKE_LINE} and more"), WAKE_LINE[..WAKE_LINE.len() - 5].to_string()] {
        let held = format!("\u{276f}\u{a0}{text}");
        assert_eq!(prompt_of(&boxed(&held), Some((1, 2)), "claude", false), Err("input not empty"));
        assert!(typed_refusal(&boxed(&held), Some((1, 2)), "claude", false, WAKE_LINE).is_some());
    }
}

#[test]
fn free_test_lines_trims_spaces_and_keeps_a_no_break_space() {
    // A row off the cursor: the trailing ASCII spaces go, the no-break space after the glyph stays.
    let mut p = vt100_ctt::Parser::new(3, 80, 0);
    p.process("\x1b[3;1Ha\u{a0}  \x1b[1;1H".as_bytes());
    assert_eq!(free_test_lines(p.screen())[2], "a\u{a0}");
}

// ---- dialog_of: a dialog that waits on a person, for the dialog tick (dialog.rs) ----

/// The footers of real dialogs: a permission prompt's (a capture, `real-permission-dialog.txt`), and a question menu's
/// (a capture, `real-askq-menu.txt`).
const PERM_FOOTER: &str = "Esc to cancel \u{b7} Tab to amend";
const ASKQ_FOOTER: &str = "Enter to select \u{b7} \u{2191}/\u{2193} to navigate \u{b7} Esc to cancel";

fn dialog(l: &[&str], windows: bool) -> Option<String> {
    dialog_of(&lines(l), "claude", windows)
}

/// Output above, then `menu` (PERM_MENU, synthetic around the captured footer) where the input box was.
fn perm_screen(menu: &[&str]) -> Vec<String> {
    lines(&[&LINUX_TURN_A[..5], menu, &["", PERM_FOOTER]].concat())
}

/// A real capture read as `sot-fe screen` prints it, which trims the prompt's NBSP; `nbsp` puts it back on a bare
/// glyph line, as the daemon's own reader keeps it.
fn real(text: &str, nbsp: bool) -> Vec<String> {
    text.lines().map(|l| if nbsp && l == "\u{276f}" { "\u{276f}\u{a0}".to_string() } else { l.to_string() }).collect()
}

/// REAL (2026-10-19, every word replaced by x's, layout, glyphs and footer kept): a question menu with a tab bar,
/// no main input box, its footer the last dialog line and nine blank rows below it.
#[test]
fn a_real_question_menu_reads_as_a_dialog() {
    let menu = real(include_str!("../../../tests/fixtures/comm_wake/real-askq-menu.txt"), true);
    assert_eq!(dialog_of(&menu, "claude", false), Some("claude dialog open".to_string()));
}

/// REAL (2026-11-01, Claude Code 2.1.316, a row's `/model` opened at rest): a select menu whose footer leads with its
/// own Enter hint and ends `Esc to cancel`, drawn where the input box was. Read before the footer rule took an Enter-led
/// run of hints, it was no dialog and the row stayed as it was while the menu waited.
#[test]
fn a_real_model_menu_reads_as_a_dialog() {
    let menu = real(include_str!("../../../tests/fixtures/comm_wake/real-model-menu.txt"), true);
    assert_eq!(dialog_of(&menu, "claude", false), Some("claude dialog open".to_string()));
    assert_eq!(dialog(&["\u{25cf} Enter to set it, then Esc to cancel.", "  done."], false), None, "prose with no middle dot");
}

/// REAL (Windows 11, ConPTY, 80x24): the folder-trust dialog has an ASCII menu cursor and an Enter-led footer.
#[test]
fn a_real_folder_trust_dialog_reads_on_windows() {
    let screen = real(include_str!("../../../tests/fixtures/comm_wake/win11-trust-dialog.txt"), true);
    assert_eq!(screen.len(), 24);
    for windows in [false, true] {
        assert_eq!(dialog_of(&screen, "claude", windows), Some("claude dialog open".to_string()));
    }
}

/// First-run dialogs stay at the top of a tall pane. Trailing blanks cannot hide the footer or its question.
#[test]
fn a_dialog_at_the_top_of_a_tall_pane_reads_with_its_summary() {
    let trust = real(include_str!("../../../tests/fixtures/comm_wake/win11-trust-dialog.txt"), true);
    for (screen, summary) in [(trust, "claude dialog open"), (perm_screen(&PERM_MENU), "claude dialog: Do you want to proceed?")] {
        for blank in [String::new(), " ".repeat(186)] {
            let mut tall = screen.clone();
            tall.resize(68, blank);
            for windows in [false, true] {
                assert_eq!(dialog_of(&tall, "claude", windows).as_deref(), Some(summary));
            }
        }
    }
}

/// REAL (Linux, Claude Code 2.1.317): the main box is empty, but its footer asks the person to log in.
#[test]
fn a_not_logged_in_footer_waits_on_the_person() {
    let screen = real(include_str!("../../../tests/fixtures/comm_wake/linux-not-logged-in.txt"), true);
    for windows in [false, true] {
        assert_eq!(dialog_of(&screen, "claude", windows).as_deref(), Some("claude: not logged in; run /login in this row"));
    }
}

#[test]
fn a_main_box_without_the_login_footer_shows_no_dialog() {
    let mut screen = real(include_str!("../../../tests/fixtures/comm_wake/linux-not-logged-in.txt"), true);
    screen.retain(|l| !l.contains("Not logged in · Run /login"));
    for windows in [false, true] {
        assert_eq!(dialog_of(&screen, "claude", windows), None);
    }
}

/// A reply can quote the login notice above the box; only the footer is evidence that this row needs a login.
#[test]
fn login_words_in_output_above_the_box_show_no_dialog() {
    let text = include_str!("../../../tests/fixtures/comm_wake/linux-not-logged-in.txt").replace("Not logged in · Run /login", "");
    let mut screen = real(&text, true);
    screen.insert(0, "Not logged in · Run /login".to_string());
    for windows in [false, true] {
        assert_eq!(dialog_of(&screen, "claude", windows), None);
    }
}

/// REAL (captured 2026-10-17, scrubbed the same way, the question, options, countdown and footer kept): a permission
/// dialog for a Bash command with auto mode's deny countdown, drawn where the input box was. It has no main input box and
/// its footer is `Esc to cancel · Tab to amend`; the summary is its "Do you want to" line.
#[test]
fn a_real_permission_dialog_reads_with_its_question() {
    let text = include_str!("../../../tests/fixtures/comm_wake/real-permission-dialog.txt");
    let ask = Some("claude dialog: Do you want to proceed?".to_string());
    assert_eq!(dialog_of(&real(text, true), "claude", false), ask);
    assert_eq!(dialog_of(&real(text, false), "claude", false), ask);
}

/// REAL (2026-10-19, scrubbed the same way): a reply that quotes the whole footer, wrapped so its second half starts a
/// line, above a live input box. Not a dialog by the box, and not by the footer either: the quoted text starts no line
/// with the footer's opening words (as captured, the prompt's NBSP is trimmed and the box is not seen).
#[test]
fn a_real_reply_quoting_the_footer_is_not_a_dialog() {
    let text = include_str!("../../../tests/fixtures/comm_wake/real-reply-quotes-footer.txt");
    assert_eq!(dialog_of(&real(text, true), "claude", false), None);
    assert_eq!(dialog_of(&real(text, false), "claude", false), None);
}

#[test]
fn a_permission_dialog_reads_with_its_question() {
    let ask = Some("claude dialog: Do you want to proceed?".to_string());
    for windows in [false, true] {
        assert_eq!(dialog_of(&perm_screen(&PERM_MENU), "claude", windows), ask);
    }
    // Inside a rule frame: the selected option is a glyph and an ASCII space, never the main prompt's NBSP.
    let framed = with_rules(PERM_MENU, [6, 8]);
    assert_eq!(dialog_of(&perm_screen(&framed), "claude", false), ask);
    // Where the NBSP is not required that frame reads as an input box: no red, as before this tick (fails closed).
    assert_eq!(dialog_of(&perm_screen(&framed), "claude", true), None);
    // Auto mode adds a countdown that changes while the dialog stays open: still the one dialog.
    let mut counting = perm_screen(&PERM_MENU);
    counting.insert(counting.len() - 1, "Claude Code will automatically deny this request in 0:57".to_string());
    assert_eq!(dialog_of(&counting, "claude", false), ask);
}

/// A reply's own "Do you want to" line above the dialog is not the summary: the line nearest the footer is.
#[test]
fn the_summary_is_the_ask_nearest_the_footer() {
    let mut screen = perm_screen(&PERM_MENU);
    screen.insert(0, "  Do you want to keep the old logs? Say so and I will.".to_string());
    assert_eq!(dialog_of(&screen, "claude", false), Some("claude dialog: Do you want to proceed?".to_string()));
}

#[test]
fn a_question_menu_reads_by_its_footer() {
    assert_eq!(dialog(&[&ASKQ_MENU[..], &["", ASKQ_FOOTER]].concat(), false), Some("claude dialog open".to_string()));
    assert_eq!(dialog(&ASKQ_MENU, false), None, "no footer: not positively identified");
}

/// An agents panel can sit below the footer: the footer is read anywhere in the last rows.
#[test]
fn a_footer_with_the_agents_panel_below_it_reads() {
    let screen = [&PERM_MENU[..], &["", PERM_FOOTER, "", P_MAIN, P_SUB, F_LEADER]].concat();
    assert_eq!(dialog(&screen, false), Some("claude dialog: Do you want to proceed?".to_string()));
}

/// A reply that quotes the dialog's words is never a dialog: not above a live input box, and not with no box on screen
/// either, for "Do you want to" identifies nothing, the words without the middle dot are no footer, and a footer quoted
/// mid-line starts no line.
#[test]
fn a_reply_quoting_the_dialog_is_not_one() {
    let quoted = format!("\u{25cf} The menu's footer reads \"{ASKQ_FOOTER}\", as quoted.");
    let mut idle = LINUX_IDLE;
    idle[2] = &quoted;
    idle[3] = "Do you want to proceed?";
    idle[8] = "\u{276f}\u{a0}";
    assert_eq!(dialog(&idle, false), None, "above a live input box");
    let mut turn = LINUX_TURN_A;
    turn[1] = "Do you want to proceed?";
    assert_eq!(dialog(&turn, false), None);
    // No input box at all.
    assert_eq!(dialog(&["\u{25cf} Do you want to proceed with the release?", "  It asks first."], false), None);
    assert_eq!(dialog(&["\u{25cf} Do you want to proceed?", "  Press Esc to cancel, or Enter to select one."], false), None);
    assert_eq!(dialog(&["\u{25cf} Esc to cancel closes it.", "  Enter to select picks one."], false), None);
    assert_eq!(dialog(&[quoted.as_str(), "  done."], false), None, "a whole footer quoted mid-line");
}

#[test]
fn free_prompts_and_other_agents_show_no_dialog() {
    let mut idle = LINUX_IDLE;
    idle[8] = "\u{276f}\u{a0}";
    assert_eq!(dialog(&idle, false), None);
    assert_eq!(dialog(&WIN_REST, true), None);
    for text in [
        include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-1-rest.txt"),
        include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-4-esc.txt"),
    ] {
        let (l, _) = cc288(text, true);
        assert_eq!(dialog_of(&l, "claude", false), None);
    }
    assert_eq!(dialog_of(&perm_screen(&PERM_MENU), "codex", false), None);
}

/// Only the last rows are read: a footer far above them is old output.
#[test]
fn only_the_last_rows_hold_a_dialog() {
    let mut screen = vec![PERM_FOOTER];
    screen.extend(std::iter::repeat("output").take(DIALOG_ROWS));
    assert_eq!(dialog(&screen, false), None);
    screen.push(ASKQ_FOOTER);
    assert_eq!(dialog(&screen, false), Some("claude dialog open".to_string()));
}

/// The box's shape tells each kind of box apart in counts, and names no character but the prompt's mark and its separator: an empty box, a
/// draft, one with the agent's dim suggestion behind it, one that wraps or holds a line break, a dialog, and Windows' own mark.
#[test]
fn the_shape_of_a_box_tells_its_kind_and_no_word_of_it() {
    let rule = "\u{2500}".repeat(40);
    let shape = |drawn: &str, windows: bool| {
        let mut p = vt100_ctt::Parser::new(8, 40, 0);
        p.process(drawn.as_bytes());
        shape_of(p.screen(), "claude", windows).to_string()
    };
    let boxed = |rows: &str, at: &str| format!("{rule}\r\n{rows}\r\n{rule}\x1b[{at}H");
    for (drawn, windows, read) in [
        (boxed("\u{276f}\u{a0}", "2;3"), false, "cursor at 2, the prompt U+276F and U+00A0, 0 characters, 0 dim, a border 1 above, a border 1 below"),
        (boxed("\u{276f}\u{a0}hunter two", "2;13"), false, "cursor at 12, the prompt U+276F and U+00A0, 10 characters, 0 dim, a border 1 above, a border 1 below"),
        (boxed("\u{276f}\u{a0}w\x1b[2m try it\x1b[0m", "2;4"), false, "cursor at 3, the prompt U+276F and U+00A0, 8 characters, 5 dim, a border 1 above, a border 1 below"),
        (boxed("\u{276f}\u{a0}hunter\r\n  two", "3;6"), false, "cursor at 5, no prompt, 3 characters, 0 dim, a border 2 above, a border 1 below"),
        (boxed("\u{276f}\u{a0}hunter\r\n", "3;3"), false, "cursor at 2, no prompt, 0 characters, 0 dim, a border 2 above, a border 1 below"),
        ("Allow hunter two?\r\n".to_string(), false, "cursor at 0, no prompt, 0 characters, 0 dim, no border above, no border below"),
        (boxed("> \u{4e2d}", "2;5"), true, "cursor at 4, the prompt U+003E and a space, 1 characters, 0 dim, a border 1 above, a border 1 below"),
    ] {
        assert_eq!(shape(&drawn, windows), read, "{drawn:?}");
    }
}

/// The draft is the cursor's row after the glyph and its no-break space, a dim cell blank: a typed "w" beside a dim
/// suggestion reads "w", a dim suggestion alone reads empty, and a row with no glyph reads whole. On Windows the ASCII
/// `>` is a glyph too, followed by a plain space.
#[test]
fn the_draft_is_the_undimmed_text_after_the_prompt() {
    let draft = |bytes: &str, windows: bool| {
        let mut p = vt100_ctt::Parser::new(2, 40, 0);
        p.process(bytes.as_bytes());
        draft_of(p.screen(), "claude", windows).words().to_string()
    };
    assert_eq!(draft("\u{276f}\u{a0}w\x1b[2m try a suggestion\x1b[0m", false), "w");
    assert_eq!(draft("\u{276f}\u{a0}\x1b[2mtry a suggestion\x1b[0m", false), "");
    assert_eq!(draft("  \u{276f}\u{a0}unsent words  ", false), "unsent words");
    assert_eq!(draft("no glyph here", false), "no glyph here");
    assert_eq!(draft("> w\x1b[2m try a suggestion\x1b[0m", true), "w");
    assert_eq!(draft("> w", false), "> w", "the ASCII glyph is Windows' alone");
}

// ---- startup_of: the folder-trust dialog, told from other dialogs and the main box ----

/// `text` cut into rows no wider than `width` characters, as a narrow pane wraps them.
fn narrow(text: &str, width: usize) -> Vec<String> {
    text.lines()
        .flat_map(|l| {
            let cells: Vec<char> = l.chars().collect();
            if cells.is_empty() { vec![String::new()] } else { cells.chunks(width).map(|c| c.iter().collect()).collect() }
        })
        .collect()
}

#[test]
fn the_trust_dialog_is_told_from_other_dialogs_and_the_main_box() {
    let win = include_str!("../../../tests/fixtures/comm_wake/win11-trust-dialog.txt");
    let plain = include_str!("../../../tests/fixtures/comm_wake/linux-trust-dialog.txt");
    let grants = include_str!("../../../tests/fixtures/comm_wake/linux-trust-dialog-grants.txt");
    // Not a capture: the trusted-folder form (Claude Code 2.1.319's bundle strings, never seen drawn), made from the
    // grants capture with the second option replaced.
    let trusted = grants.replace("Yes, I trust this folder", "No, continue without these permissions");
    // The same form with the trust option kept beside it.
    let both = grants.replace("Yes, I trust this folder", "Yes, I trust this folder\n   No, continue without these permissions");
    let mut tall = real(grants, true);
    tall.resize(68, String::new());
    // Numbered options, the cursor on the second.
    let numbered = win.replace("> No, exit", "  1. No, exit").replace("   Yes, I trust", " > 2. Yes, I trust");
    let quoting = {
        let mut screen = real(include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-1-rest.txt"), true);
        screen.insert(0, " Quick safety check: Is this a project you created or one you trust?".to_string());
        screen.insert(1, "   Yes, I trust this folder".to_string());
        screen
    };
    // One anchor missing at a time, from the grants capture.
    let without_safety_row = grants.replace("Quick safety check:", "Quick check:");
    let reworded_option = grants.replace("Yes, I trust this folder", "Yes, proceed");
    let without_footer = grants.replace("Enter to confirm \u{b7} Esc to cancel", "");
    // The fixture printed above another dialog, and two bare rows.
    let above = |menu: Vec<String>, quoted: &str| {
        let mut screen = real(quoted, true);
        screen.extend(menu);
        screen
    };
    let perm = perm_screen(&PERM_MENU);
    let model = real(include_str!("../../../tests/fixtures/comm_wake/real-model-menu.txt"), true);
    let bare = " Quick safety check: Is this a project you created or one you trust?\n   Yes, I trust this folder";
    for windows in [false, true] {
        let at = |screen: &[String]| startup_of(screen, "claude", windows);
        for quoted in [above(perm.clone(), plain), above(perm.clone(), bare), above(model.clone(), plain)] {
            assert_eq!(at(&quoted), Startup::Neither, "quoted anchors above another dialog");
        }
        for missing in [&without_safety_row, &reworded_option, &without_footer] {
            assert_eq!(at(&real(missing, true)), Startup::Neither, "one anchor missing");
        }
        for dialog in [real(win, true), real(plain, true), real(grants, true), tall.clone(), narrow(grants, 50), real(&numbered, true)] {
            assert_eq!(at(&dialog), Startup::TrustDialog);
        }
        for other in [real(&trusted, true), real(&both, true)] {
            assert_eq!(at(&other), Startup::Neither, "the trusted-folder form is not restarted");
        }
        for name in [
            real(include_str!("../../../tests/fixtures/comm_wake/real-permission-dialog.txt"), true),
            real(include_str!("../../../tests/fixtures/comm_wake/real-model-menu.txt"), true),
        ] {
            assert_eq!(at(&name), Startup::Neither);
        }
        for main in [
            real(include_str!("../../../tests/fixtures/comm_wake/cc288-avoff-1-rest.txt"), true),
            real(include_str!("../../../tests/fixtures/comm_wake/linux-not-logged-in.txt"), true),
            quoting.clone(),
        ] {
            assert_eq!(at(&main), Startup::MainBox);
        }
        assert_eq!(startup_of(&real(plain, true), "codex", windows), Startup::Neither);
        // A new run starts from the old screen with a restart line below it (capsule guarantee 8): the predecessor's
        // dialog is not restarted again before the new agent draws.
        let mut replayed = real(plain, true);
        while replayed.last().is_some_and(|l| l.is_empty()) {
            replayed.pop();
        }
        replayed.push("[restarted 2026-11-08 17:00:00 UTC]".to_string());
        assert_eq!(at(&replayed), Startup::Neither, "a replayed dialog with a restart line below it");
    }
}
