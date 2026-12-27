//! The bottom drawer and its tenants: the REPL, the terminal, the monitor view, the chat and the widgets.

pub(in crate::ui) mod keys;
pub(in crate::ui) mod chat;
pub(crate) mod monitor;
mod monitor_drive;
pub(in crate::ui) mod repl;
pub(crate) mod terminal;
pub(in crate::ui) mod widgets;
