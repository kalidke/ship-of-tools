//! The window's pane chrome: focus and panes, the status line, nav spill, colours and the wireframe.

use super::*;

pub(crate) mod layout;
mod draw;
mod pixels;
mod nav_body;
mod panes;
mod replies;
mod spill;
mod battery_gauge;
mod border_row;
mod status;
mod status_line;
mod strip;
mod theme;
mod update_mark;
mod view;

pub(in crate::ui) use border_row::{cut, Cut};
pub(in crate::ui) use panes::*;
pub(in crate::ui) use spill::*;
pub(in crate::ui) use status::*;
pub(in crate::ui) use status_line::StatusLine;
pub(in crate::ui) use battery_gauge::BatteryGauge;
pub(in crate::ui) use strip::*;
pub(in crate::ui) use theme::*;
pub(in crate::ui) use update_mark::UpdateMark;
pub(in crate::ui) use layout::draw_wireframe;
