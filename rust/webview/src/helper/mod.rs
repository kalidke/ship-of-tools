//! The Linux helper: wry's view on WebKitGTK 4.1 as a child X window of the window of another process, on this process's
//! own GTK main loop, so the window itself links no GTK or WebKit. It reads [`Command`] lines from standard input, writes a
//! [`Hello`] and then one [`Event`] line each to standard output, and ends when standard input does.

mod x11;

use std::cell::RefCell;
use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::{ObjectExt, WidgetExt};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle};
use webkit2gtk::{
    NetworkProxyMode, NetworkProxySettings, SettingsExt, WebContextExt, WebViewExt, WebsiteDataManagerExt,
};
use wry::WebViewExtUnix;

use crate::chord::from_gdk_key;
use crate::wire::{Command, Hello, PROTOCOL};
use crate::rules::{keep_fragment, DEAD_PROXY};
use crate::{Bounds, Chord, Event, Origin};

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
    /// The origin the view admits; `Navigate` moves it before it loads, since the handler sees that load too.
    origin: Rc<RefCell<Origin>>,
}

impl Live {
    /// Built hidden, in `parent`, with no page and no host channel (no IPC handler, so no `window.ipc`), that loads
    /// `origin` only, takes `chords` from the page, and reaches this computer only.
    fn build(parent: u64, bounds: Bounds, origin: Origin, chords: Vec<Chord>) -> Result<Live, String> {
        let x = X::open()?;
        let before = x.children(parent);
        let origin = Rc::new(RefCell::new(origin));
        let admit = origin.clone();
        let view = wry::WebViewBuilder::new()
            .with_bounds(rect(bounds))
            .with_incognito(true)
            // A navigation off the granted origin, a new window and a download are refused and told to the window.
            .with_navigation_handler(move |url| {
                let admitted = admit.borrow().admits(&url);
                if !admitted {
                    say(&Event::Outside(url));
                }
                admitted
            })
            .with_new_window_req_handler(|url, _| {
                say(&Event::Outside(url));
                wry::NewWindowResponse::Deny
            })
            .with_download_started_handler(|url, _| {
                say(&Event::Outside(url));
                false
            })
            .with_on_page_load_handler(|event, _| {
                if matches!(event, wry::PageLoadEvent::Finished) {
                    say(&Event::Ready);
                }
            })
            .build_as_child(&Foreign(parent))
            .map_err(|e| e.to_string())?;
        // The proxy is set before the first address, so nothing is asked of the network before it is in force. wry's own
        // setting gives WebKit no exempt names, so loopback would go to the dead proxy too.
        let wk = view.webview();
        let manager = wk.context().and_then(|c| c.website_data_manager()).ok_or("the view has no data manager")?;
        let exempt = ["127.0.0.1"];
        manager.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut NetworkProxySettings::new(Some(DEAD_PROXY), &exempt)));
        // The proxy carries http and https only; a page's WebRTC would send UDP to any address, so it is off.
        WebViewExt::settings(&wk).ok_or("the view has no settings")?.set_enable_webrtc(false);
        // A chord of the window's is taken before the page: GTK runs this handler before the widget's own, and stopping
        // it keeps the key from the page.
        wk.connect_key_press_event(move |_, key| {
            use gtk::gdk::ModifierType as Held;
            let held = key.state();
            let chord = from_gdk_key(
                *key.keyval(),
                held.contains(Held::CONTROL_MASK),
                held.contains(Held::MOD1_MASK),
                held.contains(Held::SHIFT_MASK),
                held.contains(Held::SUPER_MASK),
            );
            match chord.and_then(|c| chords.iter().position(|taken| *taken == c)) {
                Some(index) => {
                    say(&Event::Chord(index));
                    glib::Propagation::Stop
                }
                None => glib::Propagation::Proceed,
            }
        });
        // wry's container and WebKit's window both paint black when mapped; with no background the server keeps what is
        // on the screen, so a cut back to the page shows no black frame.
        let container = x.children(parent).into_iter().find(|c| !before.contains(c)).ok_or("the view has no window")?;
        let inner = x.children(container).first().copied().ok_or("the view has no inner window")?;
        x.background_none(container);
        x.background_none(inner);
        let mut live = Live { view, x, parent, inner, origin };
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
                let Some(origin) = Origin::of(&url) else { return };
                *self.origin.borrow_mut() = origin;
                let current = self.view.webview().uri().map(|u| u.to_string()).unwrap_or_default();
                let _ = self.view.load_url(&keep_fragment(&current, &url));
            }
            Command::FocusView => self.x.focus(self.inner),
            Command::FocusParent => self.x.focus(self.parent),
            // WebKit lays a page out at the scale of the resource database's Xft.dpi by itself, so the zoom is what the
            // window's scale has over that.
            Command::Zoom(scale) => {
                let dpi = gtk::Settings::default().map(|s| s.property::<i32>("gtk-xft-dpi")).filter(|d| *d > 0);
                let _ = self.view.zoom(scale / (f64::from(dpi.unwrap_or(96 * 1024)) / 1024.0 / 96.0));
            }
            Command::Open { .. } => {}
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
    if let Command::Open { parent, url, bounds, chords } = command {
        if LIVE.with(|live| live.borrow().is_some()) {
            return;
        }
        let built = Origin::of(&url).ok_or("the page's address names no origin".to_string()).and_then(|o| Live::build(parent, bounds, o, chords));
        match built {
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
    // Either one scales the page's layout though winit reads neither, so the window's scale is the only one in force.
    std::env::remove_var("GDK_SCALE");
    std::env::remove_var("GDK_DPI_SCALE");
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
