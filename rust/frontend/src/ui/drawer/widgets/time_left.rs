//! How long a bar that runs has left, from how the window has seen it move: nothing of it is in the widget's file or its list.

use std::collections::{HashMap, HashSet, VecDeque};

use sot_protocol::{Widget, WidgetForm};

use super::body::WidgetKey;

/// The shortest time between the first and the last move that a pace is read from, in seconds.
const APART: u64 = 60;
/// A pace is that of the last ten minutes, or of the last moves where those are further apart.
const RECENT: u64 = 600;
const FEWEST: usize = 5;

/// A running bar as the window has seen it. The value it was first seen at is no move: it may have stood there for long.
struct Seen {
    value: f64,
    of: f64,
    /// Its moves: when the file with the new value was written, a Unix second, and the value.
    moves: VecDeque<(u64, f64)>,
}

impl Seen {
    /// The seconds left at the Unix second `now`. None before two moves a minute apart; none where the bar has stood still for three
    /// times its longest wait between moves; and none once the time it should have taken is over.
    fn left(&self, now: u64) -> Option<f64> {
        let ((first, from), (last, to)) = (*self.moves.front()?, *self.moves.back()?);
        let still = now.saturating_sub(last);
        let longest = self.moves.iter().zip(self.moves.iter().skip(1)).map(|(a, b)| b.0 - a.0).max()?;
        if last - first < APART || still > (3 * longest).max(APART) {
            return None;
        }
        let left = (self.of - to) * (last - first) as f64 / (to - from) - still as f64;
        (left > 0.0).then_some(left)
    }
}

#[derive(Default)]
pub(super) struct TimesLeft(HashMap<WidgetKey, Seen>);

impl TimesLeft {
    /// The widgets of a computer's new list. A bar that ended or is listed no more is forgotten; one that went back, or has another
    /// whole, starts anew.
    pub(super) fn see<'a>(&mut self, host: &str, listed: impl Iterator<Item = (WidgetKey, &'a Widget)>) {
        let mut running = HashSet::new();
        for (key, widget) in listed {
            let WidgetForm::Progress { value, of } = widget.form else { continue };
            if widget.state.is_some() { continue; }
            let seen = self.0.entry(key.clone()).or_insert_with(|| Seen { value, of, moves: VecDeque::new() });
            if value < seen.value || of != seen.of || seen.moves.back().is_some_and(|(at, _)| widget.at < *at) {
                *seen = Seen { value, of, moves: VecDeque::new() };
            } else if value > seen.value {
                seen.value = value;
                seen.moves.push_back((widget.at, value));
                while seen.moves.len() > FEWEST && widget.at - seen.moves[1].0 >= RECENT { seen.moves.pop_front(); }
            }
            running.insert(key);
        }
        self.0.retain(|key, _| key.0 .0 != host || running.contains(key));
    }

    pub(super) fn words(&self, key: &WidgetKey, now: u64) -> Option<String> {
        self.0.get(key)?.left(now).map(words)
    }
}

/// No more exact than a pace is: past ten minutes to five of them, then to the hour, then to the day.
fn words(secs: f64) -> String {
    let (minutes, hours) = (secs / 60.0, secs / 3600.0);
    match minutes {
        m if m < 10.0 => format!("about {} min left", m.round().max(1.0)),
        m if m < 90.0 => format!("about {} min left", (m / 5.0).round() * 5.0),
        _ if hours < 48.0 => format!("about {} h left", hours.round()),
        _ => format!("about {} days left", (hours / 24.0).round()),
    }
}

#[cfg(test)]
#[path = "time_left_tests.rs"]
mod tests;
