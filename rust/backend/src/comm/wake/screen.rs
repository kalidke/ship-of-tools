//! Whether a captured screen is a free prompt: the glyph, box, panel and typed-line tests, and the rows the wake holds;
//! and whether it shows a dialog that waits on a person, read from the same box test (`dialog_of`).

use super::*;
use crate::daemon_log::Typed;

/// The rule drawn above and below Claude Code's input box.
const RULE: char = '\u{2500}';

/// The prompt glyphs of an agent the daemon can read, none for one it cannot.
/// Claude Code draws `❯`, or a bare `>` when its unicode check fails, which on
/// Windows depends on the environment. Codex ships OFF, and a glyph is never
/// guessed: a Codex composer that reads empty on the served screen can hold a
/// paste, so a Codex row counts as a row the daemon cannot type into. Its wake
/// is a request through Codex's own queue (`super::codex`).
pub(super) fn prompt_glyphs(agent: &str, windows: bool) -> &'static [char] {
    match agent {
        "claude" if windows => &['\u{276f}', '>'],
        "claude" => &['\u{276f}'],
        _ => &[],
    }
}

/// A line of nothing but [`RULE`] (trailing spaces aside).
fn is_rule(line: &str) -> bool {
    let line = line.trim_end_matches(' ');
    !line.is_empty() && line.chars().all(|c| c == RULE)
}

/// An input-box border: a rule, or a rule with one ` label ` set into it, as Claude Code draws a named
/// session's box top (`───── name ─`; seen 2026-10-02, v2.1.285) and the box of an agent being viewed
/// (`──── task ─`, v2.1.287). A label does not say whose box it is; [`panel_refusal`] does. Known limits, both
/// fail closed: a label containing `─` is not a border, and neither is a label as wide as the line (no rule
/// left on one side).
fn is_border(line: &str) -> bool {
    let line = line.trim_end_matches(' ');
    if is_rule(line) {
        return true;
    }
    let Some(inner) = line.strip_prefix(RULE).and_then(|l| l.strip_suffix(RULE)) else {
        return false;
    };
    let label = inner.trim_matches(RULE);
    label.len() > 2 && label.starts_with(' ') && label.ends_with(' ') && !label.contains(RULE)
}

/// Whether the input prompt's own separator, U+00A0 after the glyph, is required on Windows. On Linux it always
/// is. Off until a Windows screen read shows the NBSP survives ConPTY; while off, a bare glyph also counts there,
/// and an agents-view task box with an empty placeholder (a voice state) reads free: a named Windows-only gap.
const NBSP_ON_WINDOWS: bool = false;

fn nbsp_required(windows: bool) -> bool {
    !windows || NBSP_ON_WINDOWS
}

/// The agents panel's mark for the agent the input reaches, and for every other agent.
const PANEL_DOT: char = '\u{25cf}';
const PANEL_RING: char = '\u{25ef}';

/// What the screen is as a prompt for the wake: `Ok(Empty)` when it is free, `Ok(HoldsLine)` when the box holds just
/// the supplied line (the rest of the structural test passing), else the reason it is neither. Free is all of: (a) only spaces before
/// the glyph; (b) the cursor just after the glyph, or one more; (c) the line directly between the input box's
/// two borders (a rule, optionally labelled); (d) after the glyph U+00A0, the main prompt's own mark (menus and
/// dialog inputs draw an ASCII space), then nothing but spaces, or, where the NBSP is not required
/// ([`NBSP_ON_WINDOWS`]), nothing but spaces at all; (e) the input reaches the main agent ([`panel_refusal`]).
/// The pane's width is not asked: a line wider than the box wraps, and the gate before Enter reads it across its rows
/// ([`holds_wrapped`]).
/// The wake reads the cursor's row with dim cells blank (`screen::free_test_lines`), so Claude Code's dim
/// suggestion or placeholder reads empty and a typed draft reads not free wherever its cursor sits. One frame
/// cannot tell a working row, whose input box is live too; the hold in `wake_if_free` does.
pub(super) fn prompt_of(lines: &[String], cursor: Option<(u16, u16)>, agent: &str, windows: bool, text: &str) -> Result<Prompt, &'static str> {
    match input_refused(lines, cursor, agent, windows, Expect::Empty) {
        None => Ok(Prompt::Empty),
        // A caller may recognize its own line already in the box; only the wake may complete it.
        Some(_) if typed_refusal(lines, cursor, agent, windows, text).is_none() => Ok(Prompt::HoldsLine),
        Some(reason) => Err(reason),
    }
}

/// What a prompt [`prompt_of`] accepts holds: nothing (the free test), or exactly the supplied line, typed by an earlier
/// attempt and not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Prompt {
    Empty,
    HoldsLine,
}

/// Whether the box's rows hold exactly `want`, as Claude Code wraps a line wider than its box (measured on 2.1.312,
/// 2026-10-27, at 60 and 83 columns, up to 505 bytes, drawn inline): `first` is the glyph's row after its separator,
/// and each row in `wrapped` after it is indented to `indent`, two columns past the glyph. A row breaks at a run of
/// spaces, which the break drops (two spaces were dropped whole), or inside a word longer than a row. So each row
/// holds the next text exactly, and only at a break may the text's spaces be missing from the rows; a row that is
/// blank holds nothing. Anything else in the box (a person's text, a second line) fails.
fn holds_wrapped(first: &[char], wrapped: &[Vec<char>], indent: usize, want: &[char]) -> bool {
    let space = |c: &char| *c == ' ';
    let trimmed = |cs: &[char]| cs.len() - cs.iter().rev().take_while(|c| space(c)).count();
    let Some(mut left) = want.strip_prefix(&first[..trimmed(first)]) else {
        return false;
    };
    for row in wrapped {
        let row = &row[..trimmed(row)];
        let held = if row.is_empty() {
            row
        } else {
            match row.get(..indent) {
                Some(pad) if pad.iter().all(space) => &row[indent..],
                _ => return false,
            }
        };
        let skip = |cs: &[char]| cs.iter().position(|c| !space(c)).unwrap_or(cs.len());
        let (held, rest) = (&held[skip(held)..], &left[skip(left)..]);
        let Some(after) = rest.strip_prefix(held) else {
            return false;
        };
        left = after;
    }
    left.iter().all(space)
}

/// What the input box is expected to hold: nothing (the free test), or exactly the typed wake line (the gate
/// before Enter).
enum Expect<'a> {
    Empty,
    Typed(&'a str),
}

/// Why `text`, just typed, does not sit alone in main's input box (`None` when it does): every structural check of [`prompt_of`] (a box,
/// the glyph, nothing before it, [`panel_refusal`] below) except the cursor column, then after the glyph the
/// NBSP (a space where the NBSP is not required), exactly `text`, and spaces. A `text` wider than the box wraps: the
/// glyph's row is then the first under the upper rule, the cursor's the last above the lower, and the rows between
/// hold `text` as [`holds_wrapped`] reads it. On Windows the console host can repaint the typed text directly after
/// the glyph, replacing the separator; that exact text also passes. Enter goes only when this holds.
pub(crate) fn typed_refusal(lines: &[String], cursor: Option<(u16, u16)>, agent: &str, windows: bool, text: &str) -> Option<&'static str> {
    input_refused(lines, cursor, agent, windows, Expect::Typed(text))
}

fn input_refused(lines: &[String], cursor: Option<(u16, u16)>, agent: &str, windows: bool, expect: Expect) -> Option<&'static str> {
    let glyphs = prompt_glyphs(agent, windows);
    if glyphs.is_empty() {
        return Some("no wake predicate for this agent");
    }
    let Some((row, col)) = cursor else {
        return Some("no cursor");
    };
    let (row, col) = (row as usize, col as usize);
    if row == 0 || row + 1 >= lines.len() || !is_border(&lines[row + 1]) {
        return Some("not in an input box");
    }
    // The glyph's row: the cursor's own in an empty box; a typed line may wrap, with the cursor after it on the last.
    let first = match expect {
        Expect::Empty => row,
        Expect::Typed(_) => (1..=row).rev().take_while(|r| !is_border(&lines[*r])).last().unwrap_or(row),
    };
    if !is_border(&lines[first - 1]) {
        return Some("not in an input box");
    }
    let cells: Vec<char> = lines[first].chars().collect();
    let Some(g) = cells.iter().position(|c| glyphs.contains(c)) else {
        return Some("no prompt glyph");
    };
    if !cells[..g].iter().all(|c| *c == ' ') {
        return Some("text before the glyph");
    }
    let rest = &cells[g + 1..];
    let blank = |cs: &[char]| cs.iter().all(|c| *c == ' ');
    match expect {
        Expect::Empty => {
            if col != g + 1 && col != g + 2 {
                return Some("cursor not at the prompt");
            }
            let empty = (rest.first() == Some(&'\u{a0}') && blank(&rest[1..])) || (!nbsp_required(windows) && blank(rest));
            if !empty {
                return Some("input not empty");
            }
        }
        Expect::Typed(text) => {
            let after = match rest.first() {
                Some('\u{a0}') => &rest[1..],
                Some(' ') if !nbsp_required(windows) => &rest[1..],
                _ if windows => rest,
                _ => return Some("typed text not in main's input box"),
            };
            let want: Vec<char> = text.chars().collect();
            let wrapped: Vec<Vec<char>> = lines[first + 1..=row].iter().map(|l| l.chars().collect()).collect();
            if !holds_wrapped(after, &wrapped, g + 2, &want) {
                return Some("typed text not in main's input box");
            }
        }
    }
    panel_refusal(&lines[row + 2..])
}

/// Whether the input reaches the main agent, read from the rows below the box. If no line there carries
/// [`PANEL_DOT`] or [`PANEL_RING`], there is no agents panel and it does. Otherwise every panel line starts with two
/// spaces (a focused panel draws `❯ ` on the line under its cursor) and the one dotted line is `  ● main`. Claude
/// Code's footer is not read: its wording changes with the version, the permission mode, the background tasks and
/// the width, so it is no evidence of focus. With
/// agent view off, as the daemon runs every new capsule row, focus on the panel draws the panel cursor at once and
/// moves the terminal cursor off the prompt (Claude Code 2.1.288, 2026-10-03). Known gap, fails open: with agent view
/// on, 2.1.287's first ↓ moves focus to the panel and draws nothing (capture 05), and that frame reads free; there
/// the line types into the prompt and, if it shows, Enter opens the selected footer item rather than sending it
/// (Claude Code docs, keybindings, "Footer actions"), so the line is left unsent.
fn panel_refusal(below: &[String]) -> Option<&'static str> {
    let panel: Vec<&str> = below.iter().map(|l| l.trim_end_matches(' ')).filter(|l| l.contains(PANEL_DOT) || l.contains(PANEL_RING)).collect();
    if panel.is_empty() {
        return None;
    }
    if panel.iter().any(|l| !l.starts_with("  ")) {
        return Some("agents panel focused or unrecognised");
    }
    let dotted: Vec<&str> = panel.iter().copied().filter(|l| l.contains(PANEL_DOT)).collect();
    if dotted != ["  \u{25cf} main"] {
        return Some("the panel's dot is not on main");
    }
    None
}

/// How many rows [`dialog_of`] reads for a dialog's own text, after dropping trailing empty or space-only rows.
const DIALOG_ROWS: usize = 30;

/// The longest `dialog` summary [`dialog_of`] returns, in characters.
const DIALOG_TEXT_MAX: usize = 120;

/// The main input box's glyph row, wherever the cursor is: a line directly between two borders whose glyph,
/// after nothing but spaces, is followed by U+00A0, the main prompt's own mark, or, where the NBSP is not required
/// ([`NBSP_ON_WINDOWS`]), by a space or nothing. Menus and dialog inputs draw an ASCII space after the glyph.
fn main_box_row(lines: &[String], glyphs: &[char], windows: bool) -> Option<usize> {
    (1..lines.len().saturating_sub(1)).find(|&row| {
        if !is_border(&lines[row - 1]) || !is_border(&lines[row + 1]) {
            return false;
        }
        let cells: Vec<char> = lines[row].chars().collect();
        let Some(g) = cells.iter().position(|c| glyphs.contains(c)) else {
            return false;
        };
        cells[..g].iter().all(|c| *c == ' ')
            && match cells.get(g + 1) {
                Some('\u{a0}') => true,
                Some(' ') | None => !nbsp_required(windows),
                Some(_) => false,
            }
    })
}

/// Whether `line` is a dialog's own footer: it starts, after spaces, with "Enter to select" or "Esc to cancel" and a
/// middle dot joining the next key hint (`Enter to select · Tab/Arrow keys to navigate · Esc to cancel`, `Esc to cancel
/// · Tab to amend`), or with another "Enter to" hint in a run of hints joined by middle dots, one of them "Esc to
/// cancel" (the model menu's `Enter to set as default · s to use this session only · Esc to cancel`, Claude Code
/// 2.1.316). Prose that quotes the words lacks the dot or does not start the line with them: a reply holding "Do you
/// want to", and one quoting the whole footer mid-line, each false-alarmed a screen watcher that matched less.
fn is_dialog_footer(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("Enter to select \u{b7}")
        || line.starts_with("Esc to cancel \u{b7}")
        || (line.starts_with("Enter to ") && line.split(" \u{b7} ").any(|hint| hint.trim_end() == "Esc to cancel"))
}

/// What the screen shows that waits on a person, as the row's `dialog` summary, or `None`. A main input box
/// ([`main_box_row`]) with "Not logged in · Run /login" below its lower rule waits on a login; output above the box
/// is never read for those words. Otherwise a dialog is positively identified, both of: (a) no main input box is on
/// screen: a dialog replaces it; (b) one of the last [`DIALOG_ROWS`] rows, trailing empty or space-only rows aside, is
/// the dialog's footer ([`is_dialog_footer`]), anywhere in them, since an agents panel can sit below it. The summary
/// is the "Do you want to" line nearest the footer when those rows hold one (a reply's line above the dialog is not it);
/// the line alone identifies nothing. An agent with no prompt glyphs is never read. The dialog footers come from real
/// captures, each a fixture.
pub(crate) fn dialog_of(lines: &[String], agent: &str, windows: bool) -> Option<String> {
    let glyphs = prompt_glyphs(agent, windows);
    if glyphs.is_empty() {
        return None;
    }
    if let Some(row) = main_box_row(lines, glyphs, windows) {
        return lines[row + 2..]
            .iter()
            .any(|l| l.contains("Not logged in · Run /login"))
            .then(|| "claude: not logged in; run /login in this row".to_string());
    }
    let tail = dialog_tail(lines)?;
    Some(match tail.iter().map(trimmed).rfind(|l| l.starts_with("Do you want to")) {
        Some(ask) => format!("claude dialog: {ask}").chars().take(DIALOG_TEXT_MAX).collect(),
        None => "claude dialog open".to_string(),
    })
}

/// The last [`DIALOG_ROWS`] rows, trailing empty rows dropped, when one of them is a dialog's footer.
fn dialog_tail(lines: &[String]) -> Option<&[String]> {
    let end = lines.iter().rposition(|l| !l.trim_matches(' ').is_empty()).map_or(0, |row| row + 1);
    let tail = &lines[end.saturating_sub(DIALOG_ROWS)..end];
    tail.iter().any(|l| is_dialog_footer(l)).then_some(tail)
}

/// A dialog row without surrounding whitespace or box-drawing bars.
fn trimmed(line: &String) -> String {
    line.trim_matches(|c: char| c.is_whitespace() || c == '\u{2502}').to_string()
}

/// What a Claude row's screen shows at its start.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Startup {
    /// The main input box: the leg is past its start dialogs.
    MainBox,
    /// The folder-trust dialog, one a recorded trust would have answered.
    TrustDialog,
    /// Anything else, including a dialog this does not know.
    Neither,
}

/// [`Startup`] of the screen. `TrustDialog` needs a dialog ([`dialog_of`]'s test) whose rows hold a `Quick safety
/// check:` line and an option reading `Yes, I trust this folder` (after an optional cursor mark and `N.`) followed
/// by nothing but the dialog's footer, and no option `No, continue without these permissions`: that second form is
/// read from Claude Code's strings, never seen drawn, for a folder already trusted, and a restart cannot clear it.
/// The anchors are fixtures: the Windows 11 and Linux captures.
pub(crate) fn startup_of(lines: &[String], agent: &str, windows: bool) -> Startup {
    let glyphs = prompt_glyphs(agent, windows);
    if glyphs.is_empty() {
        return Startup::Neither;
    }
    if main_box_row(lines, glyphs, windows).is_some() {
        return Startup::MainBox;
    }
    let Some(tail) = dialog_tail(lines) else { return Startup::Neither };
    let rows: Vec<String> = tail.iter().map(trimmed).collect();
    let option_at = |text: &str| {
        rows.iter().position(|row| {
            let row = row.trim_start_matches(['\u{276f}', '>']).trim_start();
            let row = row.trim_start_matches(|c: char| c.is_ascii_digit());
            row.strip_prefix('.').unwrap_or(row).trim() == text
        })
    };
    // The genuine dialog ends with the trust option and then its footer; quoted rows above another dialog do not.
    let footed = option_at("Yes, I trust this folder").is_some_and(|at| {
        let rest: Vec<&String> = rows[at + 1..].iter().filter(|r| !r.is_empty()).collect();
        rest.len() == 1 && is_dialog_footer(rest[0])
    });
    if rows.iter().any(|row| row.starts_with("Quick safety check:"))
        && footed
        && option_at("No, continue without these permissions").is_none()
    {
        Startup::TrustDialog
    } else {
        Startup::Neither
    }
}

/// The screen lines as the headless client reads them (`current_lines` in
/// rows/run/headless.rs), trimming ASCII spaces only: the no-break space after the
/// glyph is the main input prompt's own mark, and `trim_end` would strip it.
pub(crate) fn wake_lines(screen: &vt100_ctt::Screen) -> Vec<String> {
    let (_, cols) = screen.size();
    screen.rows(0, cols).map(|line| line.trim_end_matches(' ').to_string()).collect()
}

/// [`wake_lines`] as the wake's free test reads them: on the cursor's row a dim cell (SGR 2) reads as a
/// space. Claude Code draws its prompt suggestion and placeholders dim, and they are not input; a typed draft
/// is not dim. Only that row: the hold compares [`wake_lines`] whole.
pub(crate) fn free_test_lines(screen: &vt100_ctt::Screen) -> Vec<String> {
    let (row, _) = screen.cursor_position();
    let (_, cols) = screen.size();
    let mut lines = wake_lines(screen);
    if let Some(line) = lines.get_mut(row as usize) {
        *line = (0..cols)
            .filter_map(|col| screen.cell(row, col))
            .filter(|cell| !cell.is_wide_continuation())
            .map(|cell| if cell.dim() || !cell.has_contents() { " " } else { cell.contents() })
            .collect::<String>()
            .trim_end_matches(' ')
            .to_string();
    }
    lines
}

/// How the input box stood around the cursor, for the log, which has no other word of a screen: what stands there may be what a person typed.
/// Only [`shape_of`] makes one that says anything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shape(String);

impl std::fmt::Display for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The box around the cursor as the gate reads it, in counts: the cursor's column, the prompt's own mark with what separates it from the
/// text, how many characters stand after it on that row and how many of them are dim, as the agent draws its suggestion, and how far the
/// nearest border is above and below, so that a text of several rows shows as one. No character is named but the mark and its separator.
pub(crate) fn shape_of(screen: &vt100_ctt::Screen, agent: &str, windows: bool) -> Shape {
    let (lines, (row, col), (_, cols)) = (wake_lines(screen), screen.cursor_position(), screen.size());
    let (above, from) = lines.split_at((row as usize).min(lines.len()));
    let border = |at: Option<usize>| at.map_or("no border".to_string(), |rows| format!("a border {}", rows + 1));
    let up = border(above.iter().rev().position(|line| is_border(line)));
    let down = border(from.iter().skip(1).position(|line| is_border(line)));
    let cells: Vec<char> = from.first().map(|line| line.trim_start_matches(' ').chars().collect()).unwrap_or_default();
    let (mark, text) = match cells.split_first() {
        Some((glyph, text)) if prompt_glyphs(agent, windows).contains(glyph) => {
            let after = match text.first() {
                Some('\u{a0}') => "U+00A0",
                Some(' ') => "a space",
                Some(_) => "text",
                None => "nothing",
            };
            (format!("the prompt U+{:04X} and {after}", u32::from(*glyph)), text)
        }
        _ => ("no prompt".to_string(), &cells[..]),
    };
    let length = text.iter().collect::<String>().trim_matches([' ', '\u{a0}']).chars().count();
    let dim = (0..cols).filter_map(|c| screen.cell(row, c)).filter(|cell| cell.dim() && !cell.contents().trim().is_empty()).count();
    Shape(format!("cursor at {col}, {mark}, {length} characters, {dim} dim, {up} above, {down} below"))
}

/// What the person reads as unsent text on the cursor's row: the row as [`free_test_lines`] reads it (a dim cell is
/// blank), after the prompt glyph and the space or no-break space that follows it when the row has one, with blanks
/// trimmed. Empty when the row holds nothing else. A refusal at a draft quotes it, so the person sees the stray text and
/// not Claude Code's dim suggestion beside it.
pub(crate) fn draft_of(screen: &vt100_ctt::Screen, agent: &str, windows: bool) -> Typed {
    let row = screen.cursor_position().0 as usize;
    let lines = free_test_lines(screen);
    let line = lines.get(row).map(String::as_str).unwrap_or_default().trim_start_matches(' ');
    let line = match line.strip_prefix(prompt_glyphs(agent, windows)) {
        Some(rest) => rest.strip_prefix(['\u{a0}', ' ']).unwrap_or(rest),
        None => line,
    };
    line.trim_matches([' ', '\u{a0}']).to_string().into()
}

/// The rows the wake's hold compares: from the top of the screen through
/// the line under the cursor, which for claude is the input box's lower
/// rule. Claude Code draws a background-agent footer below the box that
/// ticks every second at rest, while a working turn's spinner is always
/// above the box.
pub(crate) fn held_rows(lines: &[String], cursor_row: u16) -> &[String] {
    &lines[..lines.len().min(cursor_row as usize + 2)]
}

#[cfg(test)]
#[path = "screen_tests.rs"]
mod tests;
