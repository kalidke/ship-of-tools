//! The window's end of the Linux helper, with the real helper: a winit window of this process on a private X server (Xvfb,
//! no window manager), the page server of the helper's tests, and `sot_webview::open` finding the helper beside the program.
//! Run as the helper's tests are: `scripts/build-webview-helper.sh test -p sot-webview --features helper`.
#![cfg(target_os = "linux")]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use sot_webview::{available, open, Bounds, Events, Spec};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::platform::x11::EventLoopBuilderExtX11;
use winit::window::{Window, WindowId};

struct App {
    window: Option<Window>,
    painter: Option<Painter>,
    redraws: usize,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title("sot-webview client test")
            .with_resizable(false)
            .with_inner_size(PhysicalSize::new(RECT.width, RECT.height))
            .with_position(PhysicalPosition::new(0, 0));
        self.window.get_or_insert_with(|| el.create_window(attrs).expect("a window"));
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let WindowEvent::RedrawRequested = event {
            self.redraws += 1;
            if let Some(painter) = &self.painter {
                painter.paint();
            }
        }
    }
}

/// The window's own frame, drawn on its X window as the product's pass draws it.
struct Painter {
    xlib: x11_dl::xlib::Xlib,
    dpy: *mut x11_dl::xlib::Display,
    win: u64,
    gc: x11_dl::xlib::GC,
}

impl Painter {
    fn new(window: &Window) -> Painter {
        let RawWindowHandle::Xlib(handle) = window.window_handle().expect("a handle").as_raw() else { panic!("not an Xlib window") };
        let xlib = x11_dl::xlib::Xlib::open().expect("libX11");
        // SAFETY: a connection of the test's own and a graphics context on the window it was given.
        let (dpy, gc) = unsafe {
            let dpy = (xlib.XOpenDisplay)(std::ptr::null());
            (dpy, (xlib.XCreateGC)(dpy, handle.window, 0, std::ptr::null_mut()))
        };
        Painter { xlib, dpy, win: handle.window, gc }
    }

    fn paint(&self) {
        let [r, g, b] = FRAME_A;
        // SAFETY: fills the window the context was made on.
        unsafe {
            (self.xlib.XSetForeground)(self.dpy, self.gc, (u64::from(r) << 16) | (u64::from(g) << 8) | u64::from(b));
            (self.xlib.XFillRectangle)(self.dpy, self.win, self.gc, 0, 0, RECT.width, RECT.height);
            (self.xlib.XSync)(self.dpy, 0);
        }
    }
}

/// The helper stands beside the test program for the length of the test, as it does beside the window's.
struct Beside(std::path::PathBuf);

impl Beside {
    fn helper() -> Beside {
        let link = std::env::current_exe().unwrap().with_file_name("sot-webview");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_sot-webview"), &link).expect("the helper beside the test");
        Beside(link)
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The helper processes that are children of this one.
fn helper_children() -> Vec<u32> {
    let me = std::process::id();
    let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
    dir.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            let after = stat.rsplit_once(") ").map(|(_, rest)| rest.to_string()).unwrap_or_default();
            stat.contains("(sot-webview)") && after.split(' ').nth(1).and_then(|p| p.parse::<u32>().ok()) == Some(me)
        })
        .collect()
}

/// The page fills the window under the real client, a redraw the window asks for arrives while it does (the window's frame
/// work goes on under a full view), a hide gives the window back, and the helper ends with the view.
#[test]
fn the_window_shows_hides_and_ends_a_page_through_the_client() {
    let xvfb = Xvfb::start();
    std::env::set_var("DISPLAY", &xvfb.name);
    std::env::set_var("HOME", xvfb.dir.join("home"));
    std::env::set_var("XDG_DATA_HOME", xvfb.dir.join("data"));
    std::env::set_var("XDG_CACHE_HOME", xvfb.dir.join("cache"));
    std::env::set_var("XDG_CONFIG_HOME", xvfb.dir.join("config"));
    std::env::set_var("XDG_RUNTIME_DIR", xvfb.dir.join("runtime"));
    std::env::set_var("GSETTINGS_BACKEND", "memory");
    std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
    let screen = Screen::open(&xvfb.name);
    let server = Server::start();

    let mut event_loop = EventLoop::builder().with_any_thread(true).with_x11().build().expect("an event loop");
    let mut app = App { window: None, painter: None, redraws: 0 };
    let mut pump = |app: &mut App, ms: u64| {
        let _ = event_loop.pump_app_events(Some(Duration::from_millis(ms)), app);
    };
    while app.window.is_none() {
        pump(&mut app, 10);
    }
    let window = app.window.take().expect("a window");
    pump(&mut app, 200);
    app.painter = Some(Painter::new(&window));
    window.request_redraw();
    pump(&mut app, 200);

    // with no helper beside the program, nothing is asked of the page's server
    let words = available(&window).expect_err("no helper beside the test");
    assert!(words.0.contains("not installed"), "{}", words.0);
    let _beside = Beside::helper();
    available(&window).expect("an X window with the helper beside");

    let woken = Arc::new(AtomicUsize::new(0));
    let counter = woken.clone();
    let events = Events::new(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    let size = window.inner_size();
    let spec = Spec { url: format!("http://127.0.0.1:{}/page", server.port), bounds: Bounds { x: 0, y: 0, width: size.width, height: size.height }, chords: Vec::new(), by_title: Vec::new(), named_are_told: false, quiet: false, background: [0; 3], events: events.clone() };
    let mut view = open(&window, spec).expect("a view");
    assert_eq!(helper_children().len(), 1, "one helper for one view");
    server.wait_report("chan", |_| true, 30.0);

    let page_at_center = |screen: &Screen| screen.shot(RECT.width as i32 / 2, RECT.height as i32 / 2, 1, 1).class() == Class::Page;
    // built hidden: the page is not on the screen until it is shown
    std::thread::sleep(Duration::from_millis(500));
    assert!(!page_at_center(&screen), "a view built hidden showed");
    view.show();
    view.set_zoom(window.scale_factor());
    let end = Instant::now() + Duration::from_secs(20);
    while !page_at_center(&screen) {
        assert!(Instant::now() < end, "the page never showed");
        pump(&mut app, 30);
    }
    let corner = screen.shot(0, 0, RECT.width, RECT.height);
    assert_eq!((corner.at(0, 0), corner.at(RECT.width - 1, RECT.height - 1)), (RED, BLUE), "the page fills the window to its corners");

    // the window's redraws arrive under the full view
    for asked in 1..=3 {
        window.request_redraw();
        let end = Instant::now() + Duration::from_secs(5);
        while app.redraws < asked {
            assert!(Instant::now() < end, "redraw {asked} never arrived under the page");
            pump(&mut app, 10);
        }
    }

    // the cut: the view is hidden, and the window presents its own frame again where it was covered
    view.hide();
    let end = Instant::now() + Duration::from_secs(5);
    while screen.shot(RECT.width as i32 / 2, RECT.height as i32 / 2, 1, 1).at(0, 0) != FRAME_A {
        assert!(Instant::now() < end, "a hidden view still showed");
        pump(&mut app, 30);
    }
    let said = events.take();
    assert!(said.is_empty(), "the helper said something unasked: {said:?}");
    // a page is emptied and the next loaded in the view that stands: one helper throughout, and the window's thread waits
    // for neither the helper's end nor a new one's hello
    let helper = helper_children();
    let began = Instant::now();
    view.navigate(sot_webview::BLANK);
    view.navigate(&format!("http://127.0.0.1:{}/page?again", server.port));
    assert!(began.elapsed() < Duration::from_millis(20), "navigating blocked the window's thread for {:?}", began.elapsed());
    let end = Instant::now() + Duration::from_secs(20);
    while server.reports("chan").len() < 2 {
        assert!(Instant::now() < end, "the second page never loaded");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(helper_children(), helper, "the helper was not the one that stood");
    assert!(events.take().is_empty(), "the view said something for a page the window asked it to load");
    drop(view);
    assert!(helper_children().is_empty(), "the helper outlived its view: {:?}", helper_children());
    assert!(woken.load(Ordering::SeqCst) == 0, "the end the window asked for woke the loop");
}
