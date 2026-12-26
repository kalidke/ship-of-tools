use super::*;
use crate::ui::input::help::{Context, Pane};
use crate::ui::nav::Mode;

fn stood(mode: Mode) -> Stood { Stood { mode, session_mode: mode, entry: None, covered: false } }

fn ms(t0: Instant, n: u64) -> Instant { t0 + Duration::from_millis(n) }

/// Counts the keys `(char, ms, unbound)` for one session and returns what the last one made.
fn run(keys: &[(u8, u64, bool)]) -> Option<(Vec<Vec<u8>>, Stood)> {
    let (t0, mut burst, mut out) = (Instant::now(), TypingBurst::default(), None);
    for &(c, at, unbound) in keys { out = burst.push(None, ms(t0, at), vec![c], unbound, stood(Mode::Files)); }
    out
}

#[test]
fn four_different_keys_within_a_second_with_one_unbound_are_a_burst() {
    let (keys, _) = run(&[(b's', 0, false), (b't', 100, true), (b'a', 200, true), (b'r', 300, true)]).expect("a burst");
    assert_eq!(keys, vec![b"s".to_vec(), b"t".to_vec(), b"a".to_vec(), b"r".to_vec()], "one entry per key, in order");
}

#[test]
fn the_same_key_four_times_is_not_a_burst() {
    assert!(run(&[(b'n', 0, true), (b'n', 100, true), (b'n', 200, true), (b'n', 300, true)]).is_none());
}

#[test]
fn four_keys_that_are_all_bound_are_not_a_burst() {
    assert!(run(&[(b'f', 0, false), (b'm', 100, false), (b's', 200, false), (b'h', 300, false)]).is_none());
}

#[test]
fn four_keys_over_more_than_a_second_are_not_a_burst_and_the_window_slides() {
    let keys = [(b'x', 0, true), (b'y', 400, true), (b'z', 800, true), (b'w', 1200, true)];
    assert!(run(&keys).is_none());
    let mut more = keys.to_vec();
    more.push((b'u', 1400, true));
    assert_eq!(run(&more).expect("y z w u, 1000 ms").0.concat(), b"yzwu");
}

#[test]
fn a_reset_or_another_session_starts_the_count_over() {
    let (t0, mut burst) = (Instant::now(), TypingBurst::default());
    for (i, c) in b"abc".iter().enumerate() { assert!(burst.push(None, ms(t0, i as u64), vec![*c], true, stood(Mode::Files)).is_none()); }
    burst.reset();
    assert!(burst.push(None, ms(t0, 10), b"d".to_vec(), true, stood(Mode::Files)).is_none(), "one key after a reset");
    for (i, c) in b"abc".iter().enumerate() { burst.push(None, ms(t0, 20 + i as u64), vec![*c], true, stood(Mode::Files)); }
    let other = Some(("h".into(), "s".into()));
    assert!(burst.push(other, ms(t0, 30), b"d".to_vec(), true, stood(Mode::Files)).is_none(), "a row switch");
}

#[test]
fn the_mode_put_back_is_the_one_before_the_first_key() {
    let (t0, mut burst) = (Instant::now(), TypingBurst::default());
    let modes = [Mode::Files, Mode::Sessions, Mode::Sessions, Mode::Sessions];
    let mut out = None;
    for (i, (c, m)) in b"star".iter().zip(modes).enumerate() { out = burst.push(None, ms(t0, i as u64), vec![*c], true, stood(m)); }
    assert!(out.expect("a burst").1.mode == Mode::Files);
}

/// The count reads a key through the window's one decider of where text is typed, so a pane that takes text never
/// counts, and neither does a chord or a held key's repeat.
#[test]
fn a_key_counts_only_where_the_pane_takes_no_text() {
    let a = Key::Character("a".into());
    let counts = |c: &Context, key: &Key, repeat, ctrl, alt, shift, super_| burst_key_of(c, key, repeat, ctrl, alt, shift, super_).is_some();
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
    // A page in the preview is not a reason to refuse: the pane test is `consumes_text` alone.
    assert!(counts(&Context { pane: Pane::Nav, web_page: true, ..Default::default() }, &a, false, false, false, false, false));
    for c in [Context { pane: Pane::Agent, ..Default::default() }, Context { pane: Pane::Terminal, ..Default::default() },
        Context { pane: Pane::Repl, ..Default::default() }, Context { pane: Pane::Chat, ..Default::default() },
        Context { pane: Pane::Help, ..Default::default() }, Context { pane: Pane::Preview, editing: true, ..Default::default() },
        Context { pane: Pane::Nav, prompt: true, ..Default::default() },
        // the overview, and the Queue in its place: words meant for a page go to no agent
        Context { overview: true, ..Context::web_chords() }, Context { overview: true, queue: true, ..Context::web_chords() }] {
        assert!(!counts(&c, &a, false, false, false, false, false), "{c:?} takes the key itself");
    }
}

#[test]
fn a_sentence_begun_under_the_overview_stays_covered_when_its_own_letter_uncovers_the_agent() {
    // each key's time and whether the agent pane was covered as it was typed; whether the burst is covered
    let table: [(&[(u64, bool)], bool); 4] = [
        (&[(0, true), (100, false), (200, false), (300, false)], true),
        (&[(0, true), (900, false), (1100, false), (1300, false), (1500, false)], true),
        (&[(0, true), (1500, false), (1600, false), (1700, false), (1800, false)], false),
        (&[(0, false), (100, true), (200, true), (300, true)], false),
    ];
    for (keys, covered) in table {
        let (t0, mut burst, mut out) = (Instant::now(), TypingBurst::default(), None);
        for (i, &(at, under)) in keys.iter().enumerate() { out = out.or(burst.push(None, ms(t0, at), vec![b'a' + i as u8], true, Stood { covered: under, ..stood(Mode::Projects) })); }
        assert_eq!(out.map(|(_, s)| s.covered), Some(covered), "{keys:?}");
    }
}
