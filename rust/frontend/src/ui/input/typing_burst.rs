//! Fast typing in a pane that takes no text goes to the agent pane: four keys that each type text, not all the same
//! character, within one second, in a pane where a bare key runs a binding or nothing.

use super::*;
use std::ops::ControlFlow::{self, Break, Continue};
use std::time::{Duration, Instant};

/// The keys of a burst and the time from its first to its last (one place for both numbers; no setting).
pub(in crate::ui) const BURST_KEYS: usize = 4;
pub(in crate::ui) const BURST_WINDOW: Duration = Duration::from_secs(1);

/// What a key is to the count: text typed in a pane that takes none (its bytes, as the agent pane's terminal gets them),
/// or anything else, which starts the count over.
pub(in crate::ui) enum BurstKey { Text(Vec<u8>), Other }

/// The last keys typed in such a pane, each with the view's memo taken before its binding ran.
pub(in crate::ui) struct TypingBurst<M> { keys: Vec<(Instant, Vec<u8>, M)> }

impl<M> Default for TypingBurst<M> {
    fn default() -> Self { Self { keys: Vec::new() } }
}

impl<M> TypingBurst<M> {
    /// A mouse press, or a key that is not text in such a pane.
    pub(in crate::ui) fn reset(&mut self) { self.keys.clear(); }
}

/// What the window lets a burst read and change; `State` is the one implementation, a test's recorder the other.
pub(in crate::ui) trait BurstView {
    /// What the keys of a burst can change of the view and a burst puts back (the nav pane's mode and selection).
    type Memo;
    fn session_shown(&self) -> bool;
    fn memo(&self) -> Self::Memo;
    fn put_back(&mut self, memo: Self::Memo);
    /// The focus goes to the shown session's agent pane and the bytes go where a key typed there goes.
    fn to_agent(&mut self, bytes: &[u8]);
}

/// Called for every key before its binding runs. `Break` at a burst's fourth key: the view is put back to before the
/// first key, the focus and the four characters are in the agent pane, and the fourth key runs no binding.
pub(in crate::ui) fn burst_key<V: BurstView>(view: &mut V, burst: &mut TypingBurst<V::Memo>, key: BurstKey, now: Instant) -> ControlFlow<()> {
    let BurstKey::Text(bytes) = key else {
        burst.reset();
        return Continue(());
    };
    if !view.session_shown() {
        burst.reset();
        return Continue(());
    }
    burst.keys.push((now, bytes, view.memo()));
    if burst.keys.len() < BURST_KEYS { return Continue(()); }
    let sentence = std::mem::take(&mut burst.keys);
    let (first, last) = (sentence[0].0, now);
    let distinct = sentence.iter().any(|(_, b, _)| *b != sentence[0].1);
    if last.duration_since(first) > BURST_WINDOW || !distinct {
        // The oldest key leaves the window; the rest may still be the start of a burst.
        burst.keys = sentence.into_iter().skip(1).collect();
        return Continue(());
    }
    let mut typed = Vec::new();
    let mut first_memo = None;
    for (_, bytes, memo) in sentence {
        typed.extend_from_slice(&bytes);
        first_memo.get_or_insert(memo);
    }
    view.put_back(first_memo.expect("a burst has keys"));
    view.to_agent(&typed);
    Break(())
}

/// The key as the count reads it: text only when the pane takes none (`Context::consumes_text`, the window's one
/// decider) and the key types a character or Space with no Ctrl, Alt or Super. A key repeated by a held key is not new.
pub(in crate::ui) fn burst_key_of(context: &help::Context, logical: &Key, repeat: bool, ctrl: bool, alt: bool, shift: bool, super_: bool) -> BurstKey {
    let typed = matches!(logical, Key::Character(_) | Key::Named(NamedKey::Space));
    if context.consumes_text() || context.web_page || repeat || !typed || ctrl || alt || super_ { return BurstKey::Other; }
    match key_to_pty_bytes(logical, ctrl, shift, super_) {
        Some(bytes) => BurstKey::Text(bytes),
        None => BurstKey::Other,
    }
}

/// The nav pane's mode and cursor row.
pub(in crate::ui) struct NavMemo { mode: crate::ui::nav::Mode, selected: usize }

impl BurstView for State {
    type Memo = NavMemo;
    fn session_shown(&self) -> bool { self.agent_pane.target().is_some() }
    fn memo(&self) -> NavMemo { NavMemo { mode: self.nav.mode(), selected: self.nav.tree().selected() } }
    fn put_back(&mut self, memo: NavMemo) {
        self.enter_mode(memo.mode);
        self.nav.select_clamped(memo.selected);
    }
    fn to_agent(&mut self, bytes: &[u8]) {
        if let Some(focus) = self.layout_help.reveal_agent().focus { self.set_focus(focus); }
        self.agent_pane.reset_scroll();
        self.send_pane_input(bytes);
    }
}

#[cfg(test)]
#[path = "typing_burst_tests.rs"]
mod tests;
