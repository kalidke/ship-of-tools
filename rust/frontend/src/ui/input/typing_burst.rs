//! Fast typing in a pane that takes no text goes to the agent pane: four keys that each type text, not all the same
//! character, within one second, in a pane where a bare key runs a binding or nothing. And what is typed so while the overview covers
//! the agent pane, or after the shown session has ended, goes nowhere, until the person acts.

use super::*;
use std::ops::ControlFlow::{self, Break, Continue};
use crate::ui::input::keypress::{key_types_text, KeyPress};
use crate::ui::nav::Mode;
use std::time::{Duration, Instant};

/// The keys of a burst and the time from its first to its last (one place for both numbers; no setting).
pub(in crate::ui) const BURST_KEYS: usize = 4;
pub(in crate::ui) const BURST_WINDOW: Duration = Duration::from_secs(1);

/// One counted key: when it was processed, its bytes as the agent pane's terminal gets them, whether it ran no action
/// in its context, and how the nav pane stood before its binding ran (the one thing a burst puts back: each mode keeps its
/// own cursor row, and no bare key moves it).
struct Counted { at: Instant, bytes: Vec<u8>, unbound: bool, stood: Stood }

/// How the nav pane stands, which the tree's own letters change: its mode, the shown session's mode beneath Projects mode, and the
/// pane that gets the keys when that mode is left; and whether the overview covers the agent pane there, or did at a key less than
/// `BURST_WINDOW` before, since a sentence's own letter can leave the mode and uncover it.
#[derive(Clone, Copy)]
struct Stood { mode: Mode, session_mode: Mode, entry: Option<(PaneFocus, DrawerContent)>, covered: bool }

/// Why what is typed goes nowhere until the person acts.
#[derive(Clone)]
enum Nowhere {
    /// The shown session of this name ended, the window having gone on by itself: it was for that session, and reaches no other.
    Ended(String),
    /// A burst while the overview covered the agent pane: the person did not see whose agent would get it.
    OutOfSight,
}

/// The last keys typed in a pane that takes no text, for the session shown when they were typed.
#[derive(Default)]
pub(in crate::ui) struct TypingBurst {
    keys: Vec<Counted>,
    target: Option<WsKey>,
    /// Text was typed since the person last did anything else, whichever pane had the keys: an Enter now would end that sentence.
    typed: bool,
    nowhere: Option<Nowhere>,
    /// The status line that said so last.
    said: Option<String>,
}

impl TypingBurst {
    /// A key that is not text in such a pane.
    pub(in crate::ui) fn reset(&mut self) { self.keys.clear(); }

    /// The person did something that is no part of a sentence: a key that is not text, a chord, a click, a session they chose.
    /// Gives the line that said typing goes nowhere, which is true no longer (`State::person_acted` takes it back).
    pub(in crate::ui) fn person_acted(&mut self) -> Option<String> {
        self.reset();
        (self.typed, self.nowhere) = (false, None);
        self.said.take()
    }

    /// The shown session `name` ended and the window went on by itself.
    pub(in crate::ui) fn session_ended(&mut self, name: String) { self.nowhere = Some(Nowhere::Ended(name)); }

    /// Whether this key belongs to a sentence: a key that types text, Backspace, and an Enter after text.
    fn takes(&mut self, key: KeyPress<'_>) -> bool {
        let KeyPress { event, ctrl, alt, super_, .. } = key;
        let text = key_types_text(&event.logical_key, ctrl, alt, super_);
        self.typed |= text;
        text
            || event.logical_key == Key::Named(NamedKey::Backspace)
            || (self.typed && event.logical_key == Key::Named(NamedKey::Enter) && !(ctrl || alt || super_))
    }

    /// Counts one key. At the fourth key of a burst (the last four within `BURST_WINDOW`, not all alike, at least one of
    /// them bound to nothing: prose has letters that do nothing there, `fmsh` or `nnnp` do not) returns the four keys'
    /// bytes in order and how the nav pane stood before the first. Otherwise the oldest key leaves once four are held.
    fn push(&mut self, target: Option<WsKey>, now: Instant, bytes: Vec<u8>, unbound: bool, mut stood: Stood) -> Option<(Vec<Vec<u8>>, Stood)> {
        if self.target != target { self.keys.clear(); }
        self.target = target;
        stood.covered |= self.keys.last().is_some_and(|k| k.stood.covered && now.duration_since(k.at) <= BURST_WINDOW);
        self.keys.push(Counted { at: now, bytes, unbound, stood });
        if self.keys.len() < BURST_KEYS { return None; }
        let keys = &self.keys;
        let burst = now.duration_since(keys[0].at) <= BURST_WINDOW
            && keys.iter().any(|k| k.bytes != keys[0].bytes)
            && keys.iter().any(|k| k.unbound);
        let sentence = std::mem::take(&mut self.keys);
        if burst {
            let stood = sentence[0].stood;
            return Some((sentence.into_iter().map(|k| k.bytes).collect(), stood));
        }
        // The oldest key leaves the window; the rest may still be the start of a burst.
        self.keys = sentence.into_iter().skip(1).collect();
        None
    }
}

/// The key's bytes when the count reads it as text: `Context::consumes_text`, the window's one decider of where a bare key
/// is typed instead of bound, is false, the key is a character or Space with no Ctrl, Alt or Super, and it is not a held
/// key's repeat. Over the overview and its Queue nothing counts: the words were for the page, and the agent pane is out of sight.
pub(in crate::ui) fn burst_key_of(context: &help::Context, logical: &Key, repeat: bool, ctrl: bool, alt: bool, shift: bool, super_: bool) -> Option<Vec<u8>> {
    let typed = matches!(logical, Key::Character(_) | Key::Named(NamedKey::Space));
    if context.consumes_text() || context.overview || repeat || !typed || ctrl || alt || super_ { return None; }
    key_to_pty_bytes(logical, ctrl, shift, super_)
}

impl State {
    /// Called for every key before its binding runs. `Break` at a burst's fourth key: the nav pane's mode, and the way
    /// back out of Projects mode, are put back to before the first key, the focus and the four characters are in the agent pane, and the fourth key runs no binding. Where the overview covers the agent pane the four
    /// go nowhere, and so does the rest of the sentence. While the
    /// start of a project's chat is out, every such key is `Break`: the words are for a session no pane shows yet, so they go
    /// neither to the session shown now nor to the tree's own letters. A question that stands meanwhile takes its answer. After the
    /// shown session's end, and after such a covered burst, every key of a sentence is `Break` in every pane, until the person acts, and the status line says so.
    pub(in crate::ui) fn burst_key(&mut self, key: KeyPress<'_>, context: &help::Context) -> ControlFlow<()> {
        let KeyPress { event, action, ctrl, alt, shift, super_ } = key;
        let sentence = self.typing_burst.takes(key);
        // Any other key is the person's act, but for the repeats of one held.
        if !sentence && !event.repeat {
            self.person_acted();
        }
        if let Some(why) = self.typing_burst.nowhere.clone().filter(|_| sentence) {
            self.typing_burst.reset();
            return self.typed_nowhere(&why);
        }
        let target = self.agent_pane.target();
        let typed = burst_key_of(context, &event.logical_key, event.repeat, ctrl, alt, shift, super_);
        if typed.is_some() && self.projects.starting() && self.focus_prompts.prompt().is_none() {
            self.typing_burst.reset();
            return Break(());
        }
        let Some(bytes) = typed.filter(|_| target.is_some()) else {
            self.typing_burst.reset();
            return Continue(());
        };
        let stood = Stood { mode: self.nav.mode(), session_mode: self.nav.session_mode(), entry: self.projects.entry(), covered: self.agent_out_of_sight() };
        let Some((keys, stood)) = self.typing_burst.push(target, Instant::now(), bytes, action.is_none(), stood) else { return Continue(()) };
        self.enter_mode(stood.mode);
        self.nav.set_session_mode(stood.session_mode);
        self.projects.set_entry(stood.entry);
        if stood.covered {
            self.typing_burst.nowhere = Some(Nowhere::OutOfSight);
            return self.typed_nowhere(&Nowhere::OutOfSight);
        }
        self.projects_follow_shown_session();
        if let Some(focus) = self.layout_help.reveal_agent().focus { self.set_focus(focus); }
        self.agent_pane.reset_scroll();
        for bytes in keys { self.send_pane_input(&bytes); }
        Break(())
    }

    /// The person did something that is no part of a sentence (`TypingBurst::person_acted`): the line that said typing goes nowhere goes
    /// with it, where it still stands.
    pub(in crate::ui) fn person_acted(&mut self) {
        if let Some(line) = self.typing_burst.person_acted() {
            self.unsay(&line);
        }
    }

    /// A key of a sentence ends here, and the status line says why.
    fn typed_nowhere(&mut self, why: &Nowhere) -> ControlFlow<()> {
        const NOWHERE: &str = "what you type goes nowhere until you press an arrow or Escape, or click";
        let words = match why {
            Nowhere::Ended(name) => format!("{name} has ended and {}: {NOWHERE}", self.shown_now()),
            Nowhere::OutOfSight => format!("no agent is in sight: {NOWHERE}; {} goes to a project's chat", self.bindings.first_label(Action::ProjectsChat)),
        };
        self.status.set(words.as_str());
        self.typing_burst.said = Some(words);
        self.window.request_redraw();
        Break(())
    }
}

#[cfg(test)]
#[path = "typing_burst_tests.rs"]
mod tests;
