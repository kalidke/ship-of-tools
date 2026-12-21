//! The widget of a daemon's own session, as `states` and `workspace.list` answer it (wire guarantee 20): the one the row's
//! session set with `session.widget`, while that session runs (`rows/widget.rs`).

use sot_protocol::Widget;

use crate::rows::Workspace;

/// The widget of the session whose row is `row`, `None` for a session outside any row or one with no widget.
pub(crate) fn widget_of(row: Option<&Workspace>) -> Option<Widget> {
    row.and_then(Workspace::widget)
}
