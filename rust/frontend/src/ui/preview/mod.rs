// preview/ — preview-layer surface (parallel to ratatui chrome).
//
// Per ADR 0011: takes a Rect from ratatui's layout pass plus a PreviewPayload
// from the kernel; draws directly into the wgpu surface inside that rect,
// bypassing the cell stream entirely.

pub(crate) mod image;
pub(crate) mod markdown;
pub(crate) mod editor;
pub(crate) mod pane;
pub(crate) mod concept;
mod concept_follow;
mod fetch;
pub(in crate::ui) mod keys;
pub(in crate::ui) mod layout;
pub(in crate::ui) mod notice;
mod open;
mod replies;
pub(in crate::ui) mod requests;
pub(in crate::ui) mod shaped;
pub(in crate::ui) mod share;
pub(in crate::ui) mod shown;
mod shown_view;
pub(in crate::ui) mod source;
pub(in crate::ui) mod web;
pub(in crate::ui) mod web_drive;

