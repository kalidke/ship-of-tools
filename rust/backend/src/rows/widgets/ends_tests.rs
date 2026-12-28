//! Tests of when a running bar will be full.

use super::*;
use sot_protocol::{HowFar, WidgetForm, WidgetState};

const T: u64 = 1_000_000;

fn bar(at: u64, value: f64, of: f64) -> Widget {
    Widget::new("epoch", T + at, WidgetForm::Progress { value, of })
}

/// The bar as looks saw it, each with the second of its write, its value and its whole.
fn seen(looks: &[(u64, f64, f64)]) -> Ends {
    let mut ends = Ends::default();
    for (at, value, of) in looks { ends.tell(&mut [bar(*at, *value, *of)], T + at); }
    ends
}

/// The seconds left as a look at `now` tells them.
fn left(ends: &Ends, now: u64) -> Option<u64> {
    ends.0.get("epoch")?.ends(T + now).map(|at| at - T - now)
}

/// The value a bar is first seen at is no move, however long it stood; two moves a minute apart give a pace, and the time since the
/// last one is taken off.
#[test]
fn the_end_takes_two_moves_a_minute_apart() {
    assert_eq!(left(&seen(&[(0, 3.0, 10.0)]), 0), None);
    assert_eq!(left(&seen(&[(0, 3.0, 10.0), (600, 4.0, 10.0)]), 600), None, "one move");
    assert_eq!(left(&seen(&[(0, 3.0, 10.0), (600, 4.0, 10.0), (659, 5.0, 10.0)]), 659), None, "two moves 59 s apart");
    let ends = seen(&[(0, 3.0, 10.0), (600, 4.0, 10.0), (660, 5.0, 10.0)]);
    assert_eq!((left(&ends, 660), left(&ends, 720)), (Some(300), Some(240)), "a minute a step, and not the ten before the first move");
    assert_eq!(left(&seen(&[(0, 3.0, 10.0), (5, 3.0, 10.0), (600, 4.0, 10.0), (630, 4.0, 10.0)]), 630), None, "a write of the same value is no move");
}

/// It is gone when the bar goes back or has another whole, when it stands still for three times its longest wait, when its time is
/// over, and when it ended or its widget is gone; and a look tells it on the widget itself.
#[test]
fn the_end_is_gone_where_the_pace_does_not_hold() {
    let steady = [(0, 1.0, 100.0), (100, 2.0, 100.0), (200, 3.0, 100.0), (300, 4.0, 100.0)];
    let after = |more: &[(u64, f64, f64)]| seen(&[&steady[..], more].concat());
    assert_eq!(left(&after(&[]), 300), Some(9600));
    assert_eq!((left(&after(&[]), 600), left(&after(&[]), 601)), (Some(9300), None), "still for three waits");
    for (what, next) in [("back", (400, 1.0, 100.0)), ("another whole", (400, 5.0, 50.0)), ("a write from before", (250, 5.0, 100.0))] {
        assert_eq!(left(&after(&[next]), 400), None, "{what}");
        let (at, value, of) = next;
        let again = after(&[next, (at + 100, value + 1.0, of), (at + 200, value + 2.0, of)]);
        assert!(left(&again, at + 200).is_some(), "{what}: it is told again after two moves");
    }
    let last = seen(&[(0, 7.0, 10.0), (100, 8.0, 10.0), (200, 9.0, 10.0)]);
    assert_eq!((left(&last, 290), left(&last, 300)), (Some(10), None), "its time is over");
    assert_eq!(left(&seen(&[(0, 8.0, 10.0), (100, 9.0, 10.0), (200, 10.0, 10.0)]), 200), None, "all is done");
    let fast = seen(&[(0, 1.0, 1000.0), (3, 2.0, 1000.0), (33, 12.0, 1000.0), (63, 22.0, 1000.0)]);
    assert_eq!((left(&fast, 153).is_some(), left(&fast, 154)), (true, None));

    let mut ends = after(&[]);
    let mut look = [bar(300, 4.0, 100.0)];
    ends.tell(&mut look, T + 310);
    assert_eq!(look[0].ends, Some(T + 9900));
    let mut look = [Widget { state: Some(WidgetState::Failed), ends: Some(9), ..bar(310, 4.0, 100.0) }];
    ends.tell(&mut look, T + 310);
    assert_eq!((look[0].ends, ends.0.len()), (None, 0), "it failed");
    let mut ends = after(&[]);
    let mut look = [Widget { how_far: HowFar { value: Some(5.0), of: Some(100.0) }, ..Widget::new("epoch", T + 400, WidgetForm::Value { text: "fitting".into(), unit: None }) }];
    ends.tell(&mut look, T + 400);
    assert_eq!(look[0].ends, Some(T + 9900), "a widget of another form says how far it is beside it");
    let mut ends = after(&[]);
    ends.tell(&mut [], T + 310);
    assert!(ends.0.is_empty(), "its widget is gone");
}

/// The pace is that of the last ten minutes, and of the last five moves where they are slower; what is held stays small.
#[test]
fn the_pace_is_the_recent_one() {
    // A slow start of an hour, then a step a second for 20 minutes.
    let slow = [(0, 0.0, 10_000.0), (1800, 1.0, 10_000.0), (3600, 2.0, 10_000.0)];
    let fast: Vec<_> = (1..=400).map(|n| (3600 + 3 * n, 2.0 + 3.0 * n as f64, 10_000.0)).collect();
    let ends = seen(&[&slow[..], &fast].concat());
    assert_eq!(left(&ends, 4800), Some(8798), "8,798 steps at one a second");
    assert!(ends.0["epoch"].moves.len() <= 202, "{}", ends.0["epoch"].moves.len());
    let hourly: Vec<_> = (0..9).map(|n| (3600 * n + if n % 2 == 0 { 0 } else { 900 }, n as f64, 20.0)).collect();
    let ends = seen(&hourly);
    assert_eq!((left(&ends, 3600 * 8).map(|s| s / 3600), ends.0["epoch"].moves.len()), (Some(12), 5));
}
