//! The top border row of a pane: one function fits its pieces into the cells the row has, so no piece is measured or cut
//! by another's rule. `ChromeView::paint_border_row` is its one caller; it takes the cells away from what another painter
//! writes on the row (the clock and the battery) before it asks.
//!
//! The order of claim on the row: the pane's name, never cut; the status words a person's action is being answered with
//! (the status line's own hold); the pane's title; the idle status words (the connection line); the key hint. A piece that
//! does not fit whole is cut with `…` from its end, a file's name from its middle so its end and its pin stay, and is left
//! out when not even `MIN_CUT` cells of it would show; the key hint alone is never cut: it is whole or absent. Every
//! measure counts display cells.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The fewest cells a cut piece shows, its mark included: three letters and `…`. A piece that would show less is left out
/// where room for more is not there, so a cut is always something a person can read (a name cut to one letter and a mark
/// reads as a folder, and four was chosen as the least that tells a file's name from its folder).
pub(super) const MIN_CUT: usize = 4;

/// Where a cut is made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui) enum Cut {
    End,
    Middle,
}

/// `s` within `room` cells. A cut of any size carries the mark `…`: at the end (`Cut::End`), or between a head and a tail
/// that favors the tail (`Cut::Middle`), so a path's last part shows. `s` itself when it fits.
pub(in crate::ui) fn cut(s: &str, room: usize, how: Cut) -> String {
    if s.width() <= room {
        return s.to_string();
    }
    let Some(text) = room.checked_sub(1) else { return String::new() };
    let head_cells = match how {
        Cut::End => text,
        Cut::Middle => text / 2,
    };
    let mut head = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if used + w > head_cells {
            break;
        }
        head.push(c);
        used += w;
    }
    let mut tail: Vec<char> = Vec::new();
    let mut tail_used = 0;
    if how == Cut::Middle {
        for c in s.chars().rev() {
            let w = c.width().unwrap_or(0);
            if tail_used + w > text - head_cells {
                break;
            }
            tail.push(c);
            tail_used += w;
        }
        tail.reverse();
    }
    format!("{head}…{}", tail.into_iter().collect::<String>())
}

/// A pane's own words after its name: `text` is cut to fit, by `how`, and `keep` follows it and is never cut (a file's pin).
/// Both empty is no title.
pub(super) struct Title {
    pub(super) text: String,
    pub(super) keep: String,
    pub(super) how: Cut,
}

impl Title {
    pub(super) fn none() -> Self {
        Self { text: String::new(), keep: String::new(), how: Cut::End }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.text.is_empty() && self.keep.is_empty()
    }

    fn width(&self) -> usize {
        self.text.width() + self.keep.width()
    }

    /// The words within `room`, cut where they do not fit, or `None` where fewer than `MIN_CUT` cells of the text would show.
    fn within(&self, room: usize) -> Option<String> {
        if self.width() <= room {
            return Some(format!("{}{}", self.text, self.keep));
        }
        let text_room = room.checked_sub(self.keep.width()).filter(|r| *r >= MIN_CUT)?;
        Some(format!("{}{}", cut(&self.text, text_room, self.how), self.keep))
    }
}

/// What `fit` laid out: the left text (name, title, hint, then a blank cell where one is free, which it is whenever the name fits),
/// and the status words with the cell, from the row's first, where they start, a cell of the frame before them at least.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Fitted {
    pub(super) left: String,
    pub(super) status: Option<(usize, String)>,
}

/// `words` as the status's piece, ` words `, within `room` cells.
fn status_piece(words: &str, room: usize) -> Option<String> {
    let inside = room.checked_sub(2)?;
    if words.width() <= inside {
        return Some(format!(" {words} "));
    }
    (inside >= MIN_CUT).then(|| format!(" {} ", cut(words, inside, Cut::End)))
}

/// Fits the pieces into `cells`. `status` is the status words (one row, no control character) and whether a word holds the
/// line, which puts them before the title and not after it; `hint` gives the key hint for the room it is asked with, whole
/// or `None`. The pieces' cells never overlap and never pass `cells`.
pub(super) fn fit(
    cells: usize,
    name: &str,
    title: &Title,
    status: Option<(&str, bool)>,
    hint: impl FnOnce(usize) -> Option<String>,
) -> Fitted {
    let mut left = cut_plain(&format!(" {name}"), cells);
    // The left text always ends in a blank cell, so it never touches the frame glyph (or the clock) after it, whole or cut.
    let mut room = cells.saturating_sub(left.width() + 1);
    // A piece is taken if it fits what is left, and then takes it.
    fn claim(piece: Option<String>, room: &mut usize) -> Option<String> {
        let piece = piece.filter(|p| p.width() <= *room);
        *room -= piece.as_ref().map_or(0, |p| p.width());
        piece
    }
    let held = status.is_some_and(|(_, held)| held);
    // The status words keep one cell of the frame between them and the pieces at the left.
    let words = |room: usize| status.and_then(|(w, _)| status_piece(w, room.saturating_sub(1)));
    let mut state = if held { claim(words(room), &mut room) } else { None };
    room -= usize::from(state.is_some());
    let title = if title.is_empty() { None } else { claim(title.within(room.saturating_sub(3)).map(|t| format!(" · {t}")), &mut room) };
    if !held {
        state = claim(words(room), &mut room);
        room -= usize::from(state.is_some());
    }
    let hint = claim(room.checked_sub(3).and_then(hint).map(|h| format!(" · {h}")), &mut room);
    left.extend(title.iter().chain(hint.iter()).map(String::as_str));
    if left.width() < cells {
        left.push(' ');
    }
    let at = state.as_ref().map(|s| cells - s.width());
    Fitted { left, status: at.zip(state) }
}

/// `s` clamped to `cells` with no mark: the pane's name where the border is narrower than it.
fn cut_plain(s: &str, cells: usize) -> String {
    let mut used = 0;
    s.chars().take_while(|c| {
        used += c.width().unwrap_or(0);
        used <= cells
    }).collect()
}

#[cfg(test)]
#[path = "border_row_tests.rs"]
mod tests;
