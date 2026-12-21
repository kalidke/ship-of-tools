//! The project a daemon's own session belongs to, as `states` and `workspace.list` answer it (wire guarantee 20). No session has one yet:
//! nothing sets a project, so this answers none until the piece that keeps it in the row replaces the body.

use sot_protocol::ProjectRef;

use crate::rows::Workspace;

/// The project of the session whose row is `row`, `None` for a session outside any row or one with no project.
pub(crate) fn project_of(_row: Option<&Workspace>) -> Option<ProjectRef> {
    None
}
