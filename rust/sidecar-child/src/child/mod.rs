//! What each child the daemon starts carries with it.

#[cfg(target_os = "linux")]
mod display;
mod stderr_tail;
mod tmp;

pub use stderr_tail::{last_lines, Start, StderrTail};
pub use tmp::{remove_own, sweep_gone, ChildTmp};
