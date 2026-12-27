//! Tests of the time a running bar has left.

use super::*;
use sot_protocol::WidgetState;

const T: u64 = 1_000_000;

fn key(host: &str) -> WidgetKey {
    ((host.into(), "alpha".into()), "epoch".into())
}

fn bar(at: u64, value: f64, of: f64) -> Widget {
    Widget { name: "epoch".into(), label: String::new(), at: T + at, state: None, form: WidgetForm::Progress { value, of } }
}

/// The bar as lists brought it, each with the second of its write, its value and its whole.
fn seen(lists: &[(u64, f64, f64)]) -> TimesLeft {
    let mut times = TimesLeft::default();
    for (at, value, of) in lists { times.see("hub", [(key("hub"), &bar(*at, *value, *of))].into_iter()); }
    times
}

fn says(times: &TimesLeft, now: u64) -> Option<String> {
    times.words(&key("hub"), T + now)
}

/// The value a bar is first seen at is no move, however long it stood; two moves a minute apart give a pace, and the time since the
/// last one is taken off.
#[test]
fn the_time_left_takes_two_moves_a_minute_apart() {
    assert_eq!(says(&seen(&[(0, 3.0, 10.0)]), 0), None);
    assert_eq!(says(&seen(&[(0, 3.0, 10.0), (600, 4.0, 10.0)]), 600), None, "one move");
    assert_eq!(says(&seen(&[(0, 3.0, 10.0), (600, 4.0, 10.0), (659, 5.0, 10.0)]), 659), None, "two moves 59 s apart");
    let times = seen(&[(0, 3.0, 10.0), (600, 4.0, 10.0), (660, 5.0, 10.0)]);
    assert_eq!(says(&times, 660).as_deref(), Some("about 5 min left"), "a minute a step, and not the ten before the first move");
    assert_eq!(says(&times, 720).as_deref(), Some("about 4 min left"));
    assert_eq!(says(&seen(&[(0, 3.0, 10.0), (5, 3.0, 10.0), (600, 4.0, 10.0), (630, 4.0, 10.0)]), 630), None, "a write of the same value is no move");
}

/// It is gone when the bar goes back or has another whole, when it stands still for three times its longest wait, when its time is
/// over, and when it ended or its widget is gone; another computer's list leaves it.
#[test]
fn the_time_left_is_gone_where_the_pace_does_not_hold() {
    let steady = [(0, 1.0, 100.0), (100, 2.0, 100.0), (200, 3.0, 100.0), (300, 4.0, 100.0)];
    let after = |more: &[(u64, f64, f64)]| seen(&[&steady[..], more].concat());
    assert_eq!(says(&after(&[]), 300).as_deref(), Some("about 3 h left"));
    assert_eq!((says(&after(&[]), 600).is_some(), says(&after(&[]), 601)), (true, None), "still for three waits");
    for (what, next) in [("back", (400, 1.0, 100.0)), ("another whole", (400, 5.0, 50.0)), ("a write from before", (250, 5.0, 100.0))] {
        assert_eq!(says(&after(&[next]), 400), None, "{what}");
        let (at, value, of) = next;
        let again = after(&[next, (at + 100, value + 1.0, of), (at + 200, value + 2.0, of)]);
        assert!(says(&again, at + 200).is_some(), "{what}: it is told again after two moves");
    }
    let last = seen(&[(0, 7.0, 10.0), (100, 8.0, 10.0), (200, 9.0, 10.0)]);
    assert_eq!((says(&last, 290).as_deref(), says(&last, 300)), (Some("about 1 min left"), None), "its time is over");
    assert_eq!(says(&seen(&[(0, 8.0, 10.0), (100, 9.0, 10.0), (200, 10.0, 10.0)]), 200), None, "all is done");
    let fast = seen(&[(0, 1.0, 1000.0), (3, 2.0, 1000.0), (33, 12.0, 1000.0), (63, 22.0, 1000.0)]);
    assert_eq!((says(&fast, 153).is_some(), says(&fast, 154)), (true, None));

    let mut times = after(&[]);
    times.see("far", [(key("far"), &bar(300, 1.0, 9.0))].into_iter());
    assert!(says(&times, 300).is_some(), "another computer's list");
    times.see("hub", [(key("hub"), &Widget { state: Some(WidgetState::Failed), ..bar(310, 4.0, 100.0) })].into_iter());
    assert_eq!((says(&times, 310), times.0.len()), (None, 1), "it failed");
    let mut times = after(&[]);
    times.see("hub", std::iter::empty());
    assert!(times.0.is_empty(), "its widget is gone");
}

/// The pace is that of the last ten minutes, and of the last five moves where they are slower; what is held stays small.
#[test]
fn the_pace_is_the_recent_one() {
    // A slow start of an hour, then a step a second for 20 minutes.
    let slow = [(0, 0.0, 10_000.0), (1800, 1.0, 10_000.0), (3600, 2.0, 10_000.0)];
    let fast: Vec<_> = (1..=400).map(|n| (3600 + 3 * n, 2.0 + 3.0 * n as f64, 10_000.0)).collect();
    let times = seen(&[&slow[..], &fast].concat());
    assert_eq!(says(&times, 4800).as_deref(), Some("about 2 h left"), "8,798 steps at one a second");
    assert!(times.0[&key("hub")].moves.len() <= 202, "{}", times.0[&key("hub")].moves.len());
    let hourly: Vec<_> = (0..9).map(|n| (3600 * n + if n % 2 == 0 { 0 } else { 900 }, n as f64, 20.0)).collect();
    let times = seen(&hourly);
    assert_eq!((says(&times, 3600 * 8).as_deref(), times.0[&key("hub")].moves.len()), (Some("about 12 h left"), 5));
}

#[test]
fn the_words_are_no_more_exact_than_a_pace() {
    for (secs, text) in [
        (4.0, "about 1 min left"), (100.0, "about 2 min left"), (560.0, "about 9 min left"), (640.0, "about 10 min left"), (2500.0, "about 40 min left"),
        (5300.0, "about 90 min left"), (5400.0, "about 2 h left"), (11_000.0, "about 3 h left"), (180_000.0, "about 2 days left"),
    ] {
        assert_eq!(words(secs), text, "{secs}");
    }
}
