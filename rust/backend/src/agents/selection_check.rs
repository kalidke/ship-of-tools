//! The pure half of sharing a window's selection with a row's agent: the check that it is the file's own text (or the
//! page's own words), and its rendering as the hook's output. No I/O; `selection.rs` reads the file or has the row's
//! kernel read the page, publishes and answers.

use sot_protocol::ops::{PageWords, SelectedText, SelectedWords};
use sot_protocol::selection_digest;

/// The most UTF-16 code units of the range's text the agent is given.
const TEXT_CUT: usize = 2000;
/// The most UTF-16 code units of the whole `additionalContext` (Claude Code moves one over 10,000 into a file).
const CONTEXT_CAP: usize = 9_000;
/// The most UTF-16 code units of the path inside `additionalContext`.
const PATH_CAP: usize = 4096;
/// The most UTF-16 code units of the `systemMessage`.
const MESSAGE_CAP: usize = 200;
/// The fixed words of the context: its lead around two line numbers (at most 20 digits each), its tail, and the
/// cut's suffix around the range's size (at most 20 digits).
const LEAD_WORDS: &str = "The user selected lines  to  of  in the Ship of Tools window:\n";
const TAIL: &str = "\nThis may or may not be related to the current task.";
const CUT_WORDS: &str = "... (truncated; the range holds  characters)";
// the context never passes the cap, whatever the paths, text and line numbers (all ASCII words: bytes are units)
const _: () = assert!(LEAD_WORDS.len() + 40 + PATH_CAP + TEXT_CUT + CUT_WORDS.len() + 20 + TAIL.len() <= CONTEXT_CAP);
/// The lead of a PDF page's selected text, around the page's number (at most 10 digits) and the path.
const PAGE_TEXT_LEAD: &str = "The user selected text on page  of  in the Ship of Tools window:\n";
const _: () = assert!(PAGE_TEXT_LEAD.len() + 10 + PATH_CAP + TEXT_CUT + CUT_WORDS.len() + 20 + TAIL.len() <= CONTEXT_CAP);

/// The fixed words of a drawing's context, in order around its two paths and its digest (16 hex digits).
const FIGURE_WORDS: [&str; 4] = [
    "The user drew over the image ",
    " in the Ship of Tools window. The image with the drawing over it is ",
    " (drawing ",
    "); read that image to see what the user marked.",
];
/// What stands in place of `FIGURE_WORDS[0]` for a page: these around its number (at most 10 digits).
const PAGE_WORDS: [&str; 2] = ["The user drew over page ", " of "];
const SKETCH_WORDS: [&str; 3] = ["The user drew a sketch in the Ship of Tools window. The sketch is the image ", " (drawing ", "); read that image to see it."];
const _: () = assert!(
    FIGURE_WORDS[0].len() + PAGE_WORDS[0].len() + PAGE_WORDS[1].len() + 10 + FIGURE_WORDS[1].len() + FIGURE_WORDS[2].len() + FIGURE_WORDS[3].len() + 2 * PATH_CAP + 16 + TAIL.len() <= CONTEXT_CAP
);
const _: () = assert!(SKETCH_WORDS[0].len() + SKETCH_WORDS[1].len() + SKETCH_WORDS[2].len() + PATH_CAP + 16 + TAIL.len() <= CONTEXT_CAP);

/// A range the file's own text matched: its text and the 1-based inclusive lines it covers.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct FileText {
    pub(crate) text: String,
    pub(crate) first_line: usize,
    pub(crate) last_line: usize,
}

/// The file's own text at the window's range, or `None` (`not_file_text`). `bytes` is a prefix of the file that may
/// end mid-character after the range; a range reaching past it is refused. Lines are LF-ended with a CR before the LF
/// dropped (see `TextPos`); a lone CR, U+2028, U+2029 or U+0085 before the range's end is refused (the
/// preview breaks a line there, the file does not), and anything after it, or bytes that are not UTF-8 after it, are
/// not read. A start not before the end (the wire's decode refuses it too; this function does not depend on the
/// decode), a position outside its line or inside a character, and a `len` or `digest` that differs from the file's
/// text, are refused.
pub(crate) fn check_selection(bytes: &[u8], sel: &SelectedText) -> Option<FileText> {
    let valid = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => std::str::from_utf8(&bytes[..e.valid_up_to()]).ok()?,
    };
    let (sl, sb) = (sel.start.line as usize, sel.start.byte as usize);
    let (el, eb) = (sel.end.line as usize, sel.end.byte as usize);
    if (sl, sb) >= (el, eb) {
        return None;
    }
    let mut lines: Vec<&str> = Vec::new();
    let (mut off, mut end_off) = (0, 0);
    for (i, raw) in valid.split('\n').enumerate() {
        let content = raw.strip_suffix('\r').unwrap_or(raw);
        if i == el {
            if !content.is_char_boundary(eb) {
                return None;
            }
            end_off = off + eb;
        }
        lines.push(content);
        if i == el {
            break;
        }
        off += raw.len() + 1;
    }
    if lines.len() <= el {
        return None;
    }
    let before_end = &valid[..end_off];
    for (i, c) in before_end.char_indices() {
        let bad = match c {
            '\r' => valid.as_bytes().get(i + 1) != Some(&b'\n'),
            '\u{85}' | '\u{2028}' | '\u{2029}' => true,
            _ => false,
        };
        if bad {
            return None;
        }
    }
    let first = lines[sl];
    if !first.is_char_boundary(sb) {
        return None;
    }
    let text = if sl == el {
        first[sb..eb].to_string()
    } else {
        let mut t = first[sb..].to_string();
        for l in &lines[sl + 1..el] {
            t.push('\n');
            t.push_str(l);
        }
        t.push('\n');
        t.push_str(&lines[el][..eb]);
        t
    };
    if u32::try_from(text.len()).ok()? != sel.len || selection_digest(&text) != sel.digest {
        return None;
    }
    Some(FileText { text, first_line: sl + 1, last_line: if eb == 0 { el } else { el + 1 } })
}

/// The text of the words a window selected on a page, from `page`, the page's words as the row's kernel reads them now,
/// joined by wire's one definition (`PageWords::text`, which the window's `len` and digest are of), or `None`
/// (`not_file_text`): a document of another page, a range past its words, and a `len` or `digest` that differs. The
/// text holds no control character but the LF between lines (wire's decoder refuses one in a word).
pub(crate) fn check_words(page: &PageWords, sel: &SelectedWords) -> Option<String> {
    let text = page.text(sel.first as usize, sel.last as usize).filter(|_| page.page == sel.page)?;
    (u32::try_from(text.len()).ok()? == sel.len && selection_digest(&text) == sel.digest).then_some(text)
}

fn units(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// The longest prefix of `s` of at most `max` UTF-16 code units, never splitting a character.
fn head(s: &str, max: usize) -> &str {
    let mut used = 0;
    for (i, c) in s.char_indices() {
        used += c.len_utf16();
        if used > max {
            return &s[..i];
        }
    }
    s
}

/// `s` with each control character (Unicode Cc), U+2028 and U+2029 a `?`: a file name never breaks a line or carries
/// an escape into the agent's prompt or the status line.
fn plain(s: &str) -> String {
    s.chars().map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { '?' } else { c }).collect()
}

/// `s` if it fits in `max` UTF-16 code units, else `...` and the longest tail that fits with it.
fn left_cut(s: &str, max: usize) -> String {
    if units(s) <= max {
        return s.to_string();
    }
    let keep = max.saturating_sub(3);
    let mut used = 0;
    let mut start = s.len();
    for (i, c) in s.char_indices().rev() {
        used += c.len_utf16();
        if used > keep {
            break;
        }
        start = i;
    }
    format!("...{}", &s[start..])
}

/// The one JSON object the selection hook prints: exactly `hookSpecificOutput` and `systemMessage`. `path` is the
/// file's absolute path, `rel` its path in the project, each with control characters made `?`. Every cap counts
/// UTF-16 code units (Claude Code's `length`, never smaller than a character count): the range's text is cut at 2000,
/// the path in the context at 4096, the message at 200, and the context stays under 9,000 by the assertion above. The
/// suffix names the range's whole size in Unicode scalar values.
pub(crate) fn render_selection(f: &FileText, path: &str, rel: &str) -> String {
    let (a, b) = (f.first_line, f.last_line);
    let lead = format!("The user selected lines {a} to {b} of {} in the Ship of Tools window:\n", left_cut(&plain(path), PATH_CAP));
    hook_output(format!("{lead}{}{TAIL}", cut(&f.text)), "Selection: ", &plain(rel), &format!(" lines {a}-{b}"))
}

/// The hook's output for the text of a PDF page's selected words, in `render_selection`'s shape, cut and caps: the
/// context names the page and the file's absolute path, the message is `Selection: <rel> page <n>`.
pub(crate) fn render_page_text(text: &str, page: u32, path: &str, rel: &str) -> String {
    let lead = format!("The user selected text on page {page} of {} in the Ship of Tools window:\n", left_cut(&plain(path), PATH_CAP));
    hook_output(format!("{lead}{}{TAIL}", cut(text)), "Selection: ", &plain(rel), &format!(" page {page}"))
}

/// `text` as the agent is given it: whole up to `TEXT_CUT` UTF-16 units, else cut there, with the suffix that names its
/// whole size in Unicode scalar values.
fn cut(text: &str) -> String {
    if units(text) <= TEXT_CUT {
        return text.to_string();
    }
    format!("{}... (truncated; the range holds {} characters)", head(text, TEXT_CUT), text.chars().count())
}

/// The hook's one JSON object: `context`, and the message `pre`, `name` cut from the left to fit `MESSAGE_CAP`, `post`.
fn hook_output(context: String, pre: &str, name: &str, post: &str) -> String {
    let message = format!("{pre}{}{post}", left_cut(name, MESSAGE_CAP.saturating_sub(units(pre) + units(post))));
    serde_json::json!({
        "hookSpecificOutput": { "hookEventName": "UserPromptSubmit", "additionalContext": context },
        "systemMessage": message,
    })
    .to_string()
}

/// The hook's output for a drawing, in `render_selection`'s shape and caps. `figure` is the base image's absolute path,
/// its path in the project and, for a paged file, the page drawn on, or `None` for the canvas; `picture` is the picture's absolute path; `digest` names the
/// drawing, so a changed drawing reads as a new picture.
pub(crate) fn render_drawing(figure: Option<(&str, &str, Option<u32>)>, picture: &str, strokes: usize, digest: u64) -> String {
    let pic = left_cut(&plain(picture), PATH_CAP);
    let context = match figure {
        Some((abs, _, page)) => {
            let [a, b, c, d] = FIGURE_WORDS;
            let a = page.map_or_else(|| a.to_string(), |n| format!("{}{n}{}", PAGE_WORDS[0], PAGE_WORDS[1]));
            format!("{a}{}{b}{pic}{c}{digest:016x}{d}{TAIL}", left_cut(&plain(abs), PATH_CAP))
        }
        None => {
            let [a, b, c] = SKETCH_WORDS;
            format!("{a}{pic}{b}{digest:016x}{c}{TAIL}")
        }
    };
    let page = figure.and_then(|f| f.2).map_or_else(String::new, |n| format!(" page {n}"));
    let post = format!("{page} ({strokes} {})", if strokes == 1 { "stroke" } else { "strokes" });
    let name = figure.map_or_else(|| "sketch".to_string(), |(_, rel, _)| plain(rel));
    hook_output(context, "Drawing: ", &name, &post)
}

#[cfg(test)]
#[path = "selection_check_tests.rs"]
mod tests;
