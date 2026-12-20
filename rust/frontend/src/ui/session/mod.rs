//! The session view: which session row the window is on, its key, strip order, snapshots, switch, picker and presence.

use super::*;

mod badge;
pub(in crate::ui) mod hub_link_marks;
pub(in crate::ui) mod keys;
mod parked;
mod picker;
mod picker_flow;
mod presence;
mod replies;
mod result_ledger;
mod row_directory;
mod row_presentation;
mod selected;
mod snapshot;
mod switch;
mod workspace_key;
mod workspace_list;

pub(in crate::ui) use result_ledger::{AttemptStart, ResultEffects, ResultLedger, ResultRowOutcome};
pub(in crate::ui) use picker::*;
pub(in crate::ui) use presence::*;
pub(in crate::ui) use snapshot::*;
pub(in crate::ui) use parked::ParkedViews;
#[cfg(test)]
pub(in crate::ui) use workspace_key::ws_key_of;
pub(in crate::ui) use row_directory::{
    Gone, Leave, ResolvedWorkspace, ResultRowIdentity, RowDirectory, RowDirectoryUpdate,
};
pub(in crate::ui) use workspace_list::*;
pub(in crate::ui) use row_presentation::{RowPresentation, StripOrder};
pub(in crate::ui) use selected::SelectedRow;
