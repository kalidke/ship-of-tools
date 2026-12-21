//! The widget of a daemon's own session, as `states` and `workspace.list` answer it (wire guarantee 20). No session has one yet: nothing
//! sets a widget, so this answers none until the piece that keeps it beside the row's work-state replaces the body.

use sot_protocol::Widget;

use crate::rows::Workspace;

/// The widget of the session whose row is `row`, `None` for a session outside any row or one with no widget.
pub(crate) fn widget_of(_row: Option<&Workspace>) -> Option<Widget> {
    None
}
