//! The system web view the window shows a granted page in: the surface the window drives and the events it drains. The
//! window links no GTK or WebKit through this crate.

mod chord;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use raw_window_handle::HasWindowHandle;

pub use chord::{Arrow, Chord, ChordKey};

/// A rectangle in physical pixels of the window's client area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// What a view tells the window. `Chord` is the index into [`Spec::chords`] of the chord the view took from the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Ready,
    Chord(usize),
    /// A navigation off the granted origin, a new window or a download, refused in the view: its URL, for the browser.
    Outside(String),
    /// The view ended; the words say why. The window builds a new one at its next press.
    Gone(String),
}

/// Why no view could be made, in words for the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable(pub String);

/// The calls that wake the window's loop; a view calls it after each event it queues.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The one queue of a view's events. The window keeps a clone and drains it in its frame upkeep; a view pushes from
/// wherever its engine calls back, and every push wakes the loop.
#[derive(Clone)]
pub struct Events {
    queue: Arc<Mutex<VecDeque<Event>>>,
    wake: Wake,
}

impl Events {
    pub fn new(wake: Wake) -> Self {
        Self { queue: Arc::default(), wake }
    }

    pub fn push(&self, event: Event) {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).push_back(event);
        (self.wake)();
    }

    /// Every queued event, oldest first.
    pub fn take(&self) -> Vec<Event> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).drain(..).collect()
    }
}

/// What a view is built with. It is built hidden.
pub struct Spec {
    pub url: String,
    pub bounds: Bounds,
    /// The chords the view takes from the page, in the order `Event::Chord` indexes them.
    pub chords: Vec<Chord>,
    pub events: Events,
}

/// The surface the window drives. Every call returns at once; what the engine answers comes back as an [`Event`].
pub trait View {
    fn show(&mut self);
    fn hide(&mut self);
    fn set_bounds(&mut self, bounds: Bounds);
    /// The window's scale factor, sent again at each change.
    fn set_zoom(&mut self, scale: f64);
    /// Loads `url`.
    fn navigate(&mut self, url: &str);
    /// Gives the view the keyboard.
    fn focus_view(&mut self);
    /// Gives the window the keyboard.
    fn focus_parent(&mut self);
}

const NO_ENGINE: &str = "this build has no web view yet";

/// Whether any view can be made for `window`, before one is asked for: the window asks a page's grant only if so. No
/// platform builds one yet.
pub fn available(_window: &dyn HasWindowHandle) -> Result<(), Unavailable> {
    Err(Unavailable(NO_ENGINE.into()))
}

/// Builds the view for `window`, or says why none can be made. No platform builds one yet.
pub fn open(_window: &dyn HasWindowHandle, _spec: Spec) -> Result<Box<dyn View>, Unavailable> {
    Err(Unavailable(NO_ENGINE.into()))
}

#[cfg(test)]
mod lib_tests;
