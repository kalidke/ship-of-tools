//! A row's widget: the one labeled value, progress or series its session set with `sot-fe widget`, kept in memory beside the
//! row's work-state (rows' contract, Widget). It belongs to one run of the row's agent: it is answered only while the row is
//! Ready on the run it was set under, so it is gone when the session ends or its agent starts again, and no sweep makes it
//! so. Nothing writes it to a file, and no set is refused for how often it comes or how long its text is.

use std::sync::Mutex;

use sot_protocol::{Widget, WidgetForm, WidgetSet};
use uuid::Uuid;

/// No session runs in the row: a set has no run to belong to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NoSession;

/// The widget a row's session set and the run it set it under.
#[derive(Default)]
pub(crate) struct WidgetCell(Mutex<Option<(Uuid, Widget)>>);

impl WidgetCell {
    /// Keeps the widget `set` makes at the Unix second `now`, for the session running as `run`; the widget kept, or `None`
    /// (nothing is changed) for a progress with a number JSON cannot carry. A `series` adds its points to the series the
    /// session already has under the same label and unit, keeping the last [`sot_protocol::MAX_WIDGET_POINTS`]; any other
    /// set replaces what was there, and so starts a series over.
    pub(crate) fn set(&self, run: Uuid, set: WidgetSet, now: u64) -> Option<Widget> {
        let mut widget = set.at(now)?;
        let mut held = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, old)) = held.as_ref().filter(|(held_run, old)| *held_run == run && old.label == widget.label) {
            if let (WidgetForm::Series { points: before, unit: held_unit }, WidgetForm::Series { points, unit }) =
                (&old.form, &mut widget.form)
            {
                if held_unit == unit {
                    points.splice(0..0, before.iter().copied());
                }
            }
        }
        // Applied again: the merged series is cut to its last points by the one function of the bounds.
        let widget = widget.bounded()?;
        *held = Some((run, widget.clone()));
        Some(widget)
    }

    /// Drops the widget.
    pub(crate) fn clear(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// The widget, while the session it was set under still runs: `run` is the row's observed ready run.
    pub(crate) fn get(&self, run: Option<Uuid>) -> Option<Widget> {
        let held = self.0.lock().unwrap_or_else(|e| e.into_inner());
        held.as_ref().filter(|(held_run, _)| Some(*held_run) == run).map(|(_, widget)| widget.clone())
    }
}
