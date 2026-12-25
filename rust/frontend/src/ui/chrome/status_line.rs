//! The status line's text, the hold every word keeps on it, and the note a disconnect line carries.

use super::status::NOTIFY_STICKY;
use std::time::Instant;

/// One-line status string for the chrome. A word (`set`) replaces the text at once and holds it for `NOTIFY_STICKY`
/// from its own write; the same words written again while they hold the line keep their first hold, so no writer that
/// repeats them holds the line for longer. A state line (`show_state`: one re-said by a timer, a frame, a redial, a
/// re-list or a transfer's chunks) is written only while no hold is live and holds nothing, so it never replaces a word
/// before the word's hold ends.
pub(in crate::ui) struct StatusLine {
    text: String,
    /// While `Some(t)` and `now < t`, the line holds the last word written, and a state line leaves it. Cleared, and
    /// the connection line rebuilt, once elapsed (`State::expire_status_hold`, on the idle tick); a clear ends it.
    sticky_until: Option<Instant>,
    /// The held text a disconnect line carries (a reply's outcome, a notify): kept on its own, so each further
    /// disconnect line carries it and not the previous disconnect line. Any other write drops it.
    note: Option<String>,
    /// The words are about the session shown (`set_for_session`): a switch to another ends them, also where a disconnect
    /// line carries them. Any other write drops the mark.
    for_session: bool,
}

impl StatusLine {
    pub(in crate::ui) fn new(text: impl Into<String>) -> Self { Self { text: text.into(), sticky_until: None, note: None, for_session: false } }

    pub(in crate::ui) fn text(&self) -> &str { &self.text }

    /// A word: replaces the text at once and holds it for `NOTIFY_STICKY`.
    pub(in crate::ui) fn set(&mut self, text: impl Into<String>) { self.set_at(text, Instant::now()); }

    /// `set` at `now`. The same words again, while they still hold the line, keep their first hold.
    pub(in crate::ui) fn set_at(&mut self, text: impl Into<String>, now: Instant) {
        let text = text.into();
        let again = self.held(now) && self.text == text;
        self.text = text;
        self.note = None;
        self.for_session = false;
        if !again {
            self.hold(now);
        }
    }

    /// A word about the session shown, which no other session's view may stand under: a switch ends it.
    pub(in crate::ui) fn set_for_session(&mut self, text: impl Into<String>) {
        self.set(text);
        self.for_session = true;
    }

    /// The window goes to another session: words about the one left are taken back.
    pub(in crate::ui) fn end_session_words(&mut self) {
        if self.for_session { self.clear(); }
    }

    /// A state line: written only while no word is held, and holds nothing.
    pub(in crate::ui) fn show_state(&mut self, text: impl Into<String>) { self.show_state_at(text, Instant::now()); }

    /// `show_state` at `now`.
    pub(in crate::ui) fn show_state_at(&mut self, text: impl Into<String>, now: Instant) {
        if !self.held(now) {
            self.text = text.into();
            self.note = None;
            self.for_session = false;
        }
    }

    /// Empties the line and ends its hold.
    pub(in crate::ui) fn clear(&mut self) {
        self.text.clear();
        self.note = None;
        self.for_session = false;
        self.sticky_until = None;
    }

    /// Takes these words back, where the line still says them or a disconnect line carries them; whether it did.
    pub(in crate::ui) fn take_back(&mut self, words: &str) -> bool {
        let said = self.note.as_deref().unwrap_or(&self.text) == words;
        if said { self.clear(); }
        said
    }

    /// The text a disconnect line must carry: the note an earlier one carried, else the text held now, while the hold
    /// lasts. A disconnect line is held only with its note, so a held text with no note is a word, whatever it says.
    pub(in crate::ui) fn carried(&mut self, now: Instant) -> Option<String> {
        if !self.held(now) {
            return None;
        }
        self.note.clone().or_else(|| Some(self.text.clone()))
    }

    /// Write `text` carrying `note`, and hold it.
    pub(in crate::ui) fn set_carrying(&mut self, text: impl Into<String>, note: String, now: Instant) {
        self.text = text.into();
        self.note = Some(note);
        self.hold(now);
    }

    /// A disconnect line that carries a word no longer describes what is shown (its computer reconnected, or the shown row
    /// moved to another computer): its hold ends and the next state line (the connection line) is written; the word it
    /// carried was on the line all along.
    pub(in crate::ui) fn end_carry(&mut self) {
        if self.note.take().is_some() {
            self.sticky_until = None;
        }
    }

    /// Hold the text just written for `NOTIFY_STICKY` from `now`.
    fn hold(&mut self, now: Instant) { self.sticky_until = Some(now + NOTIFY_STICKY); }

    /// Whether a word still holds the line at `now`; an elapsed hold is dropped.
    fn held(&mut self, now: Instant) -> bool {
        if let Some(until) = self.sticky_until {
            if now < until {
                return true;
            }
            self.sticky_until = None;
        }
        false
    }

    /// Whether a word holds the line at `now`, as `held` says, without dropping an elapsed hold.
    pub(in crate::ui) fn is_held(&self, now: Instant) -> bool { self.sticky_until.is_some_and(|until| now < until) }

    /// The idle tick: true once, when a hold has elapsed at `now` (the caller rebuilds the line).
    pub(in crate::ui) fn expire_hold(&mut self, now: Instant) -> bool {
        match self.sticky_until {
            Some(until) if now >= until => {
                self.sticky_until = None;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "status_line_tests.rs"]
mod tests;
