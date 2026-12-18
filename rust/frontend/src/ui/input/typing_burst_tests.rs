use super::*;
use crate::ui::input::help::{Context, Pane};
use crate::ui::nav::Mode;

/// A view that records what a burst did to it: the nav pane's mode, the focus and the terminal's bytes.
struct View { shown: bool, mode: Mode, focus: Pane, sent: Vec<u8>, ran: Vec<u8> }

impl View {
    fn new(focus: Pane) -> Self { Self { shown: true, mode: Mode::Files, focus, sent: vec![], ran: vec![] } }
    /// One key the way `route_key_layers` meets it: the burst first, then, unless it took the key, the binding (`s`
    /// switches the nav pane to Sessions; any key is recorded as run).
    fn press(&mut self, burst: &mut TypingBurst<Mode>, key: BurstKey, at: Instant, c: u8) {
        if burst_key(self, burst, key, at).is_continue() {
            self.ran.push(c);
            if c == b's' { self.mode = Mode::Sessions; }
        }
    }
}

impl BurstView for View {
    type Memo = Mode;
    fn session_shown(&self) -> bool { self.shown }
    fn memo(&self) -> Mode { self.mode }
    fn put_back(&mut self, memo: Mode) { self.mode = memo; }
    fn to_agent(&mut self, bytes: &[u8]) { self.focus = Pane::Agent; self.sent.extend_from_slice(bytes); }
}

fn text(c: u8) -> BurstKey { BurstKey::Text(vec![c]) }
fn ms(t0: Instant, n: u64) -> Instant { t0 + Duration::from_millis(n) }

fn type_at(view: &mut View, burst: &mut TypingBurst<Mode>, t0: Instant, keys: &[(u8, u64)]) {
    for &(c, at) in keys { view.press(burst, text(c), ms(t0, at), c); }
}

fn burst_in(focus: Pane) {
    let (t0, mut burst) = (Instant::now(), TypingBurst::default());
    let mut v = View::new(focus);
    type_at(&mut v, &mut burst, t0, &[(b's', 0), (b't', 100), (b'a', 200), (b'r', 300)]);
    assert_eq!(v.mode, Mode::Files, "the first key's mode change is put back");
    assert_eq!(v.focus, Pane::Agent, "the focus is in the agent pane");
    assert_eq!(v.sent, b"star", "the four characters, in the order typed");
    assert_eq!(v.ran, b"sta", "the fourth key runs no binding");
}

#[test]
fn four_keys_in_the_nav_pane_go_to_the_agent_pane_and_undo_the_first_three() { burst_in(Pane::Nav); }

#[test]
fn four_keys_in_the_preview_pane_go_to_the_agent_pane() { burst_in(Pane::Preview); }

#[test]
fn four_of_one_key_each_run_their_binding() {
    let (t0, mut burst) = (Instant::now(), TypingBurst::default());
    let mut v = View::new(Pane::Nav);
    type_at(&mut v, &mut burst, t0, &[(b'n', 0), (b'n', 100), (b'n', 200), (b'n', 300), (b'n', 400)]);
    assert_eq!((v.focus, v.sent.len(), v.ran.len()), (Pane::Nav, 0, 5));
}

#[test]
fn four_keys_over_more_than_a_second_each_run_their_binding() {
    let (t0, mut burst) = (Instant::now(), TypingBurst::default());
    let mut v = View::new(Pane::Nav);
    type_at(&mut v, &mut burst, t0, &[(b'x', 0), (b'y', 400), (b'z', 800), (b'w', 1200)]);
    assert_eq!((v.focus, v.sent.len(), v.ran.clone()), (Pane::Nav, 0, b"xyzw".to_vec()));
    // The window slides: y, z, w and u are 1000 ms from the first to the fourth, a burst.
    type_at(&mut v, &mut burst, t0, &[(b'u', 1400)]);
    assert_eq!((v.focus, v.sent.clone()), (Pane::Agent, b"yzwu".to_vec()));
}

#[test]
fn another_key_between_them_starts_the_count_over() {
    let (t0, mut burst) = (Instant::now(), TypingBurst::default());
    let mut v = View::new(Pane::Nav);
    type_at(&mut v, &mut burst, t0, &[(b'a', 0), (b'b', 100), (b'c', 200)]);
    v.press(&mut burst, BurstKey::Other, ms(t0, 250), b'>');
    type_at(&mut v, &mut burst, t0, &[(b'd', 300)]);
    assert_eq!((v.focus, v.sent.len(), v.ran.len()), (Pane::Nav, 0, 5), "an arrow, Enter, a chord or a press between them");
}

#[test]
fn with_no_session_shown_nothing_changes() {
    let (t0, mut burst) = (Instant::now(), TypingBurst::default());
    let mut v = View::new(Pane::Nav);
    v.shown = false;
    type_at(&mut v, &mut burst, t0, &[(b's', 0), (b't', 100), (b'a', 200), (b'r', 300)]);
    assert_eq!((v.mode, v.focus, v.sent.len(), v.ran.clone()), (Mode::Sessions, Pane::Nav, 0, b"star".to_vec()));
}

/// The count reads a key through the window's one decider of where text is typed, so a pane that takes text never
/// counts, and neither does a chord or a held key's repeat.
#[test]
fn a_key_counts_only_where_the_pane_takes_no_text() {
    let a = Key::Character("a".into());
    let counts = |c: &Context, key: &Key, repeat, ctrl, alt, shift, super_| {
        matches!(burst_key_of(c, key, repeat, ctrl, alt, shift, super_), BurstKey::Text(_))
    };
    for pane in [Pane::Nav, Pane::Preview, Pane::Monitor] {
        let c = Context { pane, ..Default::default() };
        assert!(counts(&c, &a, false, false, false, false, false), "{pane:?}");
        assert!(counts(&c, &Key::Character("A".into()), false, false, false, true, false), "Shift counts");
        assert!(counts(&c, &Key::Named(NamedKey::Space), false, false, false, false, false), "Space counts");
        assert!(!counts(&c, &a, true, false, false, false, false), "a repeat is not a new key");
        assert!(!counts(&c, &a, false, true, false, false, false) && !counts(&c, &a, false, false, true, false, false)
            && !counts(&c, &a, false, false, false, false, true), "Ctrl, Alt, Super");
        assert!(!counts(&c, &Key::Named(NamedKey::ArrowDown), false, false, false, false, false));
        assert!(!counts(&c, &Key::Named(NamedKey::Enter), false, false, false, false, false));
    }
    for c in [Context { pane: Pane::Agent, ..Default::default() }, Context { pane: Pane::Terminal, ..Default::default() },
        Context { pane: Pane::Repl, ..Default::default() }, Context { pane: Pane::Chat, ..Default::default() },
        Context { pane: Pane::Help, ..Default::default() }, Context { pane: Pane::Preview, editing: true, ..Default::default() },
        Context { pane: Pane::Nav, prompt: true, ..Default::default() }, Context { pane: Pane::Preview, web_page: true, ..Default::default() }] {
        assert!(!counts(&c, &a, false, false, false, false, false), "{c:?} takes the key itself");
        assert_eq!(c.consumes_text() || c.web_page, true);
    }
}
