//! The system web view the window shows a granted page in: the surface the window drives and the events it drains. The
//! window links no GTK or WebKit through this crate.

mod chord;
mod rules;
pub mod wire;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
mod linux_client;

/// The Linux helper's code, for its binary; the window never calls it.
#[cfg(all(target_os = "linux", feature = "helper"))]
pub mod helper;

use std::collections::VecDeque;
use std::fmt::Display;
use std::sync::{Arc, Mutex, PoisonError};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};

pub use chord::{unshifted, Arrow, Chord, ChordKey, US_SHIFTED};
pub use rules::{Origin, BLANK};

/// Said when the window is neither a Windows window nor an X11 one.
pub const WHERE_VIEWS_WORK: &str =
    "this window shows web pages inside it only on Windows and on Linux under X11";

/// A rectangle in physical pixels of the window's client area: where the view's top left corner is, and its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// What a view tells the window. `Chord` is the index into [`Spec::chords`] of the chord the view took from the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Chord(usize),
    /// A chord the view took that the page's title names, where the window has such a chord told so ([`Spec::named_are_told`]).
    Named(usize),
    /// The page's title is another now, told where the window has the chords it names told as named ([`Spec::named_are_told`]).
    Titled(String),
    /// The page answered [`View::ask`]: whether it holds a frame.
    Answered { framed: bool },
    /// The view has the keys by a pointer press in it, which the window did not see: the window's record of which pane has the
    /// keys follows. On Linux told for each such press, whether or not the view already had them; on Windows each time the
    /// view gets the focus, the window's own `focus_view` included.
    TookKeys,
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

/// The chords of the view a page's title can leave to the page, by the names it gives them.
pub type ByTitle = Vec<(String, Vec<Chord>)>;

/// What a view is built with. It is built hidden.
pub struct Spec {
    pub url: String,
    pub bounds: Bounds,
    /// The chords the view takes from the page, in the order `Event::Chord` indexes them.
    pub chords: Vec<Chord>,
    /// What the page may keep out of `chords` by its title, while the title stands (`rules::left_by_title`). The window gives any to
    /// its own overview alone, so no page a person opens can keep the window's keys.
    pub by_title: ByTitle,
    /// A chord the title names is taken from the page as any other and told as [`Event::Named`], in place of being left to it: for a page
    /// that holds frames of others, any of which would have the key before it.
    pub named_are_told: bool,
    /// The page is quiet while the view is hidden: it makes no sound, and WebView2 is asked to suspend it, which stops its scripts too;
    /// a show brings both back with the page as it was. For the pages of the preview, which the window keeps while others are shown.
    pub quiet: bool,
    /// The window's own background (red, green, blue): what WebView2 draws where it has no page. The Linux view is not in the window
    /// until its page is, so it has no use for it.
    pub background: [u8; 3],
    pub events: Events,
}

/// The surface the window drives. Every call returns at once; what the engine answers comes back as an [`Event`].
pub trait View {
    fn show(&mut self);
    fn hide(&mut self);
    fn set_bounds(&mut self, bounds: Bounds);
    /// The window's scale factor, sent again at each change.
    fn set_zoom(&mut self, scale: f64);
    /// Loads `url`; one with no fragment keeps the current page's (`rules::keep_fragment`). `rules::BLANK` empties the view:
    /// its page stops (no fetch, script or sound), and the view stays for the next.
    fn navigate(&mut self, url: &str);
    /// Gives the view the keyboard.
    fn focus_view(&mut self);
    /// Gives the window the keyboard.
    fn focus_parent(&mut self);
    /// Asks the page whether it holds a frame, which is told as [`Event::Answered`]. One whose script does not end, or whose frame's does
    /// not, answers nothing.
    fn ask(&mut self);
}

/// The engine's own words for a build that failed (no WebView2 runtime, say), for the status line.
#[cfg_attr(not(windows), allow(dead_code))]
fn failed(why: &dyn Display) -> Unavailable {
    Unavailable(format!("the system web view could not start: {why}"))
}

/// Why no view can be made for a window of this kind.
fn no_view() -> Unavailable {
    Unavailable(WHERE_VIEWS_WORK.into())
}

/// Whether any view can be made for `window`, before one is asked for: the window asks a page's grant only if so. On
/// Linux that is an X11 window and the helper beside the program.
pub fn available(window: &dyn HasWindowHandle) -> Result<(), Unavailable> {
    let raw = window.window_handle().map(|h| h.as_raw());
    #[cfg(windows)]
    if let Ok(RawWindowHandle::Win32(_)) = raw {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if let Ok(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_)) = raw {
        return linux_client::helper_beside_exe().map(drop);
    }
    let _ = raw;
    Err(no_view())
}

/// Builds the view for `window`, or says why none can be made: WebView2 on Windows, the helper on Linux under X11.
pub fn open(window: &dyn HasWindowHandle, spec: Spec) -> Result<Box<dyn View>, Unavailable> {
    let raw = window.window_handle().map(|h| h.as_raw());
    #[cfg(windows)]
    if let Ok(RawWindowHandle::Win32(_)) = raw {
        return windows::open(window, spec).map(|view| Box::new(view) as Box<dyn View>);
    }
    #[cfg(target_os = "linux")]
    {
        let parent = match raw {
            Ok(RawWindowHandle::Xlib(h)) => Some(h.window as u64),
            Ok(RawWindowHandle::Xcb(h)) => Some(u64::from(h.window.get())),
            _ => None,
        };
        if let Some(parent) = parent {
            let helper = linux_client::helper_beside_exe()?;
            return linux_client::open(parent, spec, &helper).map(|view| Box::new(view) as Box<dyn View>);
        }
    }
    let _ = spec;
    Err(no_view())
}

#[cfg(test)]
mod lib_tests;
