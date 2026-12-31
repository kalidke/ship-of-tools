//! The lines between the window and the Linux helper, JSON, one value to a line. The window is the only writer of the
//! helper's standard input; the helper's first line on its standard output is its [`Hello`], then one [`Event`] per line.
//! There is one command for each call of [`crate::View`] and one event for each of [`crate::Event`], and nothing else.

use serde::{Deserialize, Serialize};

use crate::{Bounds, ByTitle, Chord};

/// Changes with any change to the lines below; the window refuses a helper that says another. It counts from the first
/// release that carries the helper, so a helper and a window of one release always agree. 6 since a page can be quiet
/// while it is hidden.
pub const PROTOCOL: u32 = 6;

/// What the helper says first, and the whole of what `sot-webview --probe` prints: the protocol it speaks and the
/// WebKitGTK it is linked to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub webkit: String,
}

/// What the window tells the helper. `Open` comes first and builds the view hidden in the X window `parent`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    Open { parent: u64, url: String, bounds: Bounds, chords: Vec<Chord>, by_title: ByTitle, named_are_told: bool, quiet: bool },
    Show,
    Hide,
    Bounds(Bounds),
    Zoom(f64),
    Navigate(String),
    FocusView,
    FocusParent,
    Ask,
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
