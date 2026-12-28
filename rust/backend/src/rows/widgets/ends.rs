//! When a bar that runs will be full, from how the looks have seen it move: nothing of it is in the widget's file.

use std::collections::{HashMap, VecDeque};

use sot_protocol::{Widget, WidgetForm};

/// The shortest time between the first and the last move that a pace is read from, in seconds.
const APART: u64 = 60;
/// A pace is that of the last ten minutes, or of the last moves where those are further apart.
const RECENT: u64 = 600;
const FEWEST: usize = 5;

/// A running bar as the looks have seen it. The value it was first seen at is no move: it may have stood there for long.
struct Seen {
    value: f64,
    of: f64,
    /// Its moves: when the file with the new value was written, a Unix second, and the value.
    moves: VecDeque<(u64, f64)>,
}

impl Seen {
    /// The Unix second it is full at its pace, asked at `now`. None before two moves a minute apart; none where the bar has stood
    /// still for three times its longest wait between moves; and none once that second has come.
    fn ends(&self, now: u64) -> Option<u64> {
        let ((first, from), (last, to)) = (*self.moves.front()?, *self.moves.back()?);
        let longest = self.moves.iter().zip(self.moves.iter().skip(1)).map(|(a, b)| b.0 - a.0).max()?;
        if last - first < APART || now.saturating_sub(last) > (3 * longest).max(APART) {
            return None;
        }
        let ends = last + ((self.of - to) * (last - first) as f64 / (to - from)).clamp(0.0, 1e10) as u64;
        (ends > now).then_some(ends)
    }
}

/// The running bars of one folder, by name.
#[derive(Default)]
pub(super) struct Ends(HashMap<String, Seen>);

impl Ends {
    /// The widgets of the folder's new look, each running bar of which is told when it will be full. A bar that ended or is there
    /// no more is forgotten; one that went back, or has another whole, starts anew.
    pub(super) fn tell(&mut self, widgets: &mut [Widget], now: u64) {
        let mut running = HashMap::new();
        for widget in widgets {
            widget.ends = None;
            let (WidgetForm::Progress { value, of }, None) = (&widget.form, widget.state) else { continue };
            let (value, of) = (*value, *of);
            let mut seen = self.0.remove(&widget.name).unwrap_or_else(|| Seen { value, of, moves: VecDeque::new() });
            if value < seen.value || of != seen.of || seen.moves.back().is_some_and(|(at, _)| widget.at < *at) {
                seen = Seen { value, of, moves: VecDeque::new() };
            } else if value > seen.value {
                seen.value = value;
                seen.moves.push_back((widget.at, value));
                while seen.moves.len() > FEWEST && widget.at - seen.moves[1].0 >= RECENT { seen.moves.pop_front(); }
            }
            widget.ends = seen.ends(now);
            running.insert(widget.name.clone(), seen);
        }
        self.0 = running;
    }
}

#[cfg(test)]
#[path = "ends_tests.rs"]
mod tests;
