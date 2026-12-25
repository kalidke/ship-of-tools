//! The row ops clients call: workspace.create, destroy, list, activate, place and restart, and pty.open, pty.input and pty.screen.

pub(crate) mod create;
pub(crate) mod destroy;
pub(crate) mod join;
pub(crate) mod kept_chats;
pub(crate) mod lane_bridge;
pub(crate) mod list;
pub(crate) mod page_reply;
pub(crate) mod place;
pub(crate) mod project_chat;
pub(crate) mod pty;
pub(crate) mod restart;
pub(crate) mod widget;
