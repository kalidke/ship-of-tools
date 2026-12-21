//! The project a daemon's own session belongs to, as `states` and `workspace.list` answer it (wire guarantee 20): the
//! person's word, kept on the row (rows' contract, Identity).

use sot_protocol::ProjectRef;

use crate::rows::Workspace;

/// The project of the session whose row is `row`, `None` for a session outside any row or one with no project.
pub(crate) fn project_of(row: Option<&Workspace>) -> Option<ProjectRef> {
    row.and_then(Workspace::project)
}
