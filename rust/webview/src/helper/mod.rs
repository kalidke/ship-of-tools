//! The Linux helper: wry's view on WebKitGTK 4.1 as a child X window of the window of another process, on this process's
//! own GTK main loop, so the window itself links no GTK or WebKit. It reads [`Command`] lines from standard input, writes a
//! [`Hello`] and then one [`Event`] line each to standard output, and ends when standard input does.

mod x11;

use std::cell::RefCell;
use std::io::{BufRead, Write};
use std::process::ExitCode;

use gtk::glib;
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle};
use webkit2gtk::WebViewExt;
use wry::WebViewExtUnix;

use crate::wire::{Command, Hello, PROTOCOL};
use crate::{keep_fragment, Bounds, Event};

use x11::X;

fn say<T: serde::Serialize>(line: &T) {
    if let Ok(mut text) = serde_json::to_string(line) {
        text.push('\n');
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    }
}

/// A window of another process, given by its X id.
struct Foreign(u64);

impl HasWindowHandle for Foreign {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Xlib(XlibWindowHandle::new(self.0 as _));
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn rect(b: Bounds) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::PhysicalPosition::new(b.x, b.y).into(),
        size: wry::dpi::PhysicalSize::new(b.width, b.height).into(),
    }
}

/// The built view and the X windows the helper moves the keyboard between.
struct Live {
    view: wry::WebView,
    x: X,
    parent: u64,
    /// WebKit's own window, the first child of wry's container.
    inner: u64,
}

impl Live {
    /// Built hidden, in `parent`, with no page and no host channel (no IPC handler, so no `window.ipc`).
    fn build(parent: u64, bounds: Bounds) -> Result<Live, String> {
        let x = X::open()?;
        let before = x.children(parent);
        let view = wry::WebViewBuilder::new()
            .with_bounds(rect(bounds))
            .with_incognito(true)
            .with_on_page_load_handler(|event, _| {
                if matches!(event, wry::PageLoadEvent::Finished) {
                    say(&Event::Ready);
                }
            })
            .build_as_child(&Foreign(parent))
            .map_err(|e| e.to_string())?;
        // wry's container and WebKit's window both paint black when mapped; with no background the server keeps what is
        // on the screen, so a cut back to the page shows no black frame.
        let container = x.children(parent).into_iter().find(|c| !before.contains(c)).ok_or("the view has no window")?;
        let inner = x.children(container).first().copied().ok_or("the view has no inner window")?;
        x.background_none(container);
        x.background_none(inner);
        let mut live = Live { view, x, parent, inner };
        live.set_visible(false); // wry shows the view whatever was asked
        Ok(live)
    }

    fn set_visible(&mut self, on: bool) {
        let _ = self.view.set_visible(on);
        flush();
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::Show => self.set_visible(true),
            Command::Hide => self.set_visible(false),
            Command::Bounds(b) => {
                let _ = self.view.set_bounds(rect(b));
                flush();
            }
            Command::Navigate(url) => {
                let current = self.view.webview().uri().map(|u| u.to_string()).unwrap_or_default();
                let _ = self.view.load_url(&keep_fragment(&current, &url));
            }
            Command::FocusView => self.x.focus(self.inner),
            Command::FocusParent => self.x.focus(self.parent),
            Command::Open { .. } | Command::Zoom(_) => {}
        }
    }
}

/// A hide or a show reaches the X server before the window's next frame does.
fn flush() {
    if let Some(display) = gtk::gdk::Display::default() {
        display.flush();
    }
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

fn handle(command: Command) {
    if let Command::Open { parent, url, bounds, .. } = command {
        if LIVE.with(|live| live.borrow().is_some()) {
            return;
        }
        match Live::build(parent, bounds) {
            Ok(live) => {
                let _ = live.view.load_url(&url);
                LIVE.with(|slot| *slot.borrow_mut() = Some(live));
            }
            Err(why) => {
                say(&Event::Gone(format!("the system web view could not start: {why}")));
                gtk::main_quit();
            }
        }
    } else {
        LIVE.with(|live| {
            if let Some(live) = live.borrow_mut().as_mut() {
                live.apply(command);
            }
        });
    }
}

/// The end of standard input ends the helper: the window is gone, or has let go of it. A line that is not UTF-8 ends it too:
/// the window writes JSON.
fn read_commands() {
    #[allow(clippy::disallowed_methods, reason = "the helper's own standard input from the window, not a child's output")]
    let lines = std::io::stdin().lock().lines();
    for line in lines.map_while(Result::ok) {
        match serde_json::from_str::<Command>(&line) {
            Ok(command) => glib::MainContext::default().invoke(move || handle(command)),
            Err(why) => eprintln!("sot-webview: a line it cannot read ({why}): {line}"),
        }
    }
    glib::MainContext::default().invoke(gtk::main_quit);
}

/// `sot-webview --probe` prints its hello and ends, with no display opened; with no argument it serves one window.
pub fn main() -> ExitCode {
    let hello = Hello { protocol: PROTOCOL, webkit: wry::webview_version().unwrap_or_default() };
    if std::env::args().any(|a| a == "--probe") {
        say(&hello);
        return ExitCode::SUCCESS;
    }
    if let Err(why) = gtk::init() {
        eprintln!("sot-webview: no display for GTK: {why}");
        return ExitCode::FAILURE;
    }
    say(&hello);
    std::thread::spawn(read_commands);
    gtk::main();
    LIVE.with(|live| live.borrow_mut().take());
    ExitCode::SUCCESS
}
