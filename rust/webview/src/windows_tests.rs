//! The Windows view on a real desktop. Every test here is `#[ignore]`d: it needs a logged-in Windows 11 session (an ssh
//! session has no desktop) and the WebView2 runtime, and it opens a window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::window::{Window, WindowId};
use wry::WebViewExtWindows;

use super::{open, WindowsView};
use crate::{Arrow, Bounds, Chord, ChordKey, Event, Events, Spec, View, BLANK};

// The page server of the helper's tests, which serves these tests' pages too.
#[allow(dead_code, reason = "the helper's tests use what these do not")]
#[path = "../tests/common/server.rs"]
mod server;
use server::{lan_address, Server};

const BACKGROUND: [u8; 3] = [5, 9, 23];

/// The window the view is built in, and what it has seen. `job` runs once at the first redraw, inside winit's callback,
/// where the window builds the view in the product.
struct App {
    window: Option<Window>,
    log: Vec<String>,
    job: Option<Box<dyn FnOnce(&mut App)>>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title("sot-webview desktop test")
            .with_inner_size(PhysicalSize::new(800, 600));
        self.window.get_or_insert_with(|| el.create_window(attrs).expect("a window"));
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::RedrawRequested => {
                self.log.push("redraw".into());
                if let Some(job) = self.job.take() {
                    job(self);
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                self.log.push(format!("key {:?}", event.physical_key));
            }
            _ => {}
        }
    }
}

struct Desk {
    event_loop: EventLoop<()>,
    app: App,
    /// The events `wait_event` read past, for the failure's words.
    seen: Vec<Event>,
}

impl Desk {
    fn new() -> Desk {
        let event_loop = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        let mut desk = Desk { event_loop, app: App { window: None, log: Vec::new(), job: None }, seen: Vec::new() };
        desk.pump_until("a window", |app| app.window.is_some());
        desk
    }

    /// Handles the window's events for `ms`: one `pump_app_events` returns at the first event, however long it was given.
    fn pump(&mut self, ms: u64) {
        let end = std::time::Instant::now() + Duration::from_millis(ms);
        loop {
            let left = end.saturating_duration_since(std::time::Instant::now());
            let _ = self.event_loop.pump_app_events(Some(left), &mut self.app);
            if left.is_zero() {
                return;
            }
        }
    }

    fn pump_until(&mut self, what: &str, done: impl Fn(&App) -> bool) {
        for _ in 0..1000 {
            if done(&self.app) {
                return;
            }
            self.pump(10);
        }
        panic!("no {what} in 10 s; the log is {:?}", self.app.log);
    }

    fn window(&self) -> &Window {
        self.app.window.as_ref().expect("a window")
    }

    fn spec(&self, url: &str, events: &Events, chords: Vec<Chord>) -> Spec {
        let size = self.window().inner_size();
        let bounds = Bounds { x: 0, y: 0, width: size.width, height: size.height };
        Spec { url: url.into(), bounds, chords, by_title: Vec::new(), named_are_told: false, quiet: false, background: BACKGROUND, events: events.clone() }
    }

    /// A hidden view of `url`, built and loaded.
    fn view(&mut self, url: &str) -> (WindowsView, Events) {
        self.view_taking(url, Vec::new())
    }

    /// The same, taking `chords` from the page.
    fn view_taking(&mut self, url: &str, chords: Vec<Chord>) -> (WindowsView, Events) {
        let events = Events::new(Arc::new(|| {}));
        let view = open(self.window(), self.spec(url, &events, chords)).expect("a view");
        self.eval_until(&view, "document.readyState", "\"complete\"");
        (view, events)
    }

    /// The keys go to the foreground window: the person clicks the test window's title bar once, within 60 s.
    fn wait_in_front(&mut self) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        let Ok(RawWindowHandle::Win32(handle)) = self.window().window_handle().map(|h| h.as_raw()) else { panic!("not Win32") };
        let hwnd = HWND(handle.hwnd.get() as *mut std::ffi::c_void);
        // SAFETY: reads which window is in front.
        let in_front = || unsafe { GetForegroundWindow() } == hwnd;
        for _ in 0..6000 {
            if in_front() {
                break;
            }
            self.pump(10);
        }
        assert!(in_front(), "the test window was not in front after 60 s, so the keys would go to another window");
    }

    /// The first queued event `is` accepts, within 10 s.
    fn wait_event(&mut self, events: &Events, is: impl Fn(&Event) -> bool) -> Event {
        for _ in 0..1000 {
            for event in events.take() {
                if is(&event) {
                    return event;
                }
                self.seen.push(event);
            }
            self.pump(10);
        }
        panic!("no such event in 10 s; the others were {:?} and the window's log is {:?}", self.seen, self.app.log);
    }

    /// Whether `is` accepts an event that comes within `ms`.
    fn event_within(&mut self, events: &Events, ms: u64, is: impl Fn(&Event) -> bool) -> bool {
        for _ in 0..ms / 10 {
            self.pump(10);
            if events.take().iter().any(&is) {
                return true;
            }
        }
        false
    }

    /// The latest report `server` has under `name` that `want` accepts, within 10 s.
    fn report(&mut self, server: &Server, name: &str, want: impl Fn(&str) -> bool) -> String {
        for _ in 0..1000 {
            if let Some(found) = server.reports(name).into_iter().rev().find(|v| want(v)) {
                return found;
            }
            self.pump(10);
        }
        panic!("no report {name:?} that fits in 10 s; the reports are {:?}", server.reports(name));
    }

    /// Waits until the page itself reports that it has the keyboard, the way it reports its keys, within 10 s.
    fn wait_page_has_keys(&mut self, server: &Server, view: &WindowsView) {
        let old = server.reports("focused").len();
        for _ in 0..100 {
            self.eval(view, "rep('focused', String(document.hasFocus())); 0");
            self.pump(100);
            if server.reports("focused").iter().skip(old).any(|f| f == "true") {
                return;
            }
        }
        panic!("the page never said it has the keyboard in 10 s; it said {:?}", server.reports("focused").iter().skip(old).collect::<Vec<_>>());
    }

    /// What `js` answers, as the engine writes it (a string comes with its quotes).
    fn eval(&mut self, view: &WindowsView, js: &str) -> String {
        let (tx, rx) = mpsc::channel();
        view.view.evaluate_script_with_callback(js, move |answer| drop(tx.send(answer))).expect("a script");
        for _ in 0..1000 {
            if let Ok(answer) = rx.try_recv() {
                return answer;
            }
            self.pump(10);
        }
        panic!("no answer to {js} in 10 s");
    }

    /// Asks `js` until it answers `want`, within 10 s.
    fn eval_until(&mut self, view: &WindowsView, js: &str, want: &str) {
        for _ in 0..100 {
            if self.eval(view, js) == want {
                return;
            }
            self.pump(100);
        }
        panic!("{js} never answered {want}; it answers {}", self.eval(view, js));
    }
}

fn url(server: &Server, path: &str) -> String {
    format!("http://127.0.0.1:{}{path}", server.port)
}

#[test]
fn no_runtime_is_said_in_words() {
    let missing = wry::Error::WebView2Error(webview2_com::Error::WindowsError(windows::core::Error::from(
        windows::core::HRESULT(0x8007_0002_u32 as i32),
    )));
    assert_eq!(super::build_failed(&missing).0, "this computer has no WebView2 runtime");
    let other = wry::Error::WebView2Error(webview2_com::Error::TaskCanceled);
    assert!(super::build_failed(&other).0.starts_with("the system web view could not start: "));
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_has_the_windows_background_where_it_has_no_page() {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Controller2, COREWEBVIEW2_COLOR};
    use windows::core::Interface;
    let under = |view: &WindowsView| {
        let mut c = COREWEBVIEW2_COLOR::default();
        // SAFETY: reads a property of the view's own controller.
        unsafe { view.view.controller().cast::<ICoreWebView2Controller2>().unwrap().DefaultBackgroundColor(&mut c).unwrap() };
        [c.R, c.G, c.B]
    };
    let mut desk = Desk::new();
    let server = Server::start();
    let events = Events::new(Arc::new(|| {}));
    let mut view = open(desk.window(), desk.spec(&url(&server, "/page"), &events, Vec::new())).expect("a view");
    assert_eq!(under(&view), BACKGROUND, "before the first page");
    desk.eval_until(&view, "document.readyState", "\"complete\"");
    assert_eq!(under(&view), [255; 3], "under a page");
    view.navigate(BLANK);
    desk.eval_until(&view, "location.href + document.readyState", "\"about:blankcomplete\"");
    assert_eq!(under(&view), BACKGROUND, "under the empty page");
    view.navigate(&url(&server, "/page?next"));
    desk.eval_until(&view, "location.search + document.readyState", "\"?nextcomplete\"");
    assert_eq!(under(&view), [255; 3], "under the next page");
}

/// A pinch is on in the view as it is built and at the next page, and the engine's own zoom keys and Ctrl with the wheel are off.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_lets_a_pinch_through_and_keeps_the_zoom_keys_off() {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings5;
    use windows::core::{Interface, BOOL};
    let zooms = |view: &WindowsView| {
        let (mut pinch, mut keys) = (BOOL(0), BOOL(1));
        // SAFETY: reads two properties of the view's own settings.
        unsafe {
            let settings = view.view.webview().Settings().unwrap().cast::<ICoreWebView2Settings5>().unwrap();
            settings.IsPinchZoomEnabled(&mut pinch).unwrap();
            settings.IsZoomControlEnabled(&mut keys).unwrap();
        }
        (pinch.as_bool(), keys.as_bool())
    };
    let mut desk = Desk::new();
    let server = Server::start();
    let (mut view, _events) = desk.view(&url(&server, "/page"));
    assert_eq!(zooms(&view), (true, false), "at the first page");
    view.navigate(&url(&server, "/page?next"));
    desk.eval_until(&view, "location.search + document.readyState", "\"?nextcomplete\"");
    assert_eq!(zooms(&view), (true, false), "at the next page");
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_shows_hides_and_keeps_its_page() {
    let mut desk = Desk::new();
    let server = Server::start();
    let (mut view, _events) = desk.view(&url(&server, "/page"));
    assert_eq!(desk.eval(&view, "window.__kept = 41"), "41");
    assert_eq!(desk.eval(&view, "typeof window.ipc"), "\"undefined\"", "wry gave the page an ipc object");
    for (show, state) in [(true, "visible"), (false, "hidden"), (true, "visible")] {
        if show {
            view.show();
        } else {
            view.hide();
        }
        desk.eval_until(&view, "document.visibilityState", &format!("\"{state}\""));
    }
    assert_eq!(desk.eval(&view, "window.__kept"), "41", "the page kept its state across a hide and a show");

    // the window's rectangle is the page's, in the window's own pixels
    view.set_bounds(Bounds { x: 0, y: 0, width: 400, height: 300 });
    desk.eval_until(&view, "Math.round(innerWidth * devicePixelRatio)", "400");
    let ratio: f64 = desk.eval(&view, "devicePixelRatio").parse().expect("a number");
    assert!((ratio - desk.window().scale_factor()).abs() < 0.01, "the page's scale {ratio} is not the window's");

    // a page of another server keeps the place the first one was at
    desk.eval(&view, "location.hash = '#/session/7'");
    let second = Server::start();
    view.navigate(&url(&second, "/page"));
    desk.eval_until(&view, "location.origin", &format!("\"http://127.0.0.1:{}\"", second.port));
    assert_eq!(desk.eval(&view, "location.href"), format!("\"{}#/session/7\"", url(&second, "/page")));
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_reaches_loopback_only() {
    let mut desk = Desk::new();
    let server = Server::start();
    let lan = lan_address().expect("this computer has an address off the loopback; the test cannot tell without one");
    let (view, _events) = desk.view(&url(&server, "/page"));
    let ask = |name: &str, address: &str| {
        format!("fetch('http://{address}/probe?via={name}', {{mode: 'no-cors'}}).then(() => window.__{name} = 'ok', () => window.__{name} = 'failed')")
    };
    let port = server.port;
    for js in [
        ask("loop", &format!("127.0.0.1:{port}")),
        ask("name", &format!("localhost:{port}")),
        ask("lan", &format!("{lan}:{port}")),
        // refused by the dead proxy at once; sent direct, it would wait out a connection that never completes
        ask("linklocal", "169.254.1.1"),
    ] {
        desk.eval(&view, &js);
    }
    for (name, want) in [("loop", "\"ok\""), ("name", "\"failed\""), ("lan", "\"failed\""), ("linklocal", "\"failed\"")] {
        desk.eval_until(&view, &format!("window.__{name} || null"), want);
    }
    assert!(!server.saw("/probe?via=name") && !server.saw("/probe?via=lan"), "a request left the loopback: {:?}", server.requests());

    // WebRTC: a socket of the test's at this computer's own address, named as the page's STUN server, hears nothing
    if desk.eval(&view, "typeof RTCPeerConnection") != "\"function\"" {
        // with no RTCPeerConnection the page sends nothing whatever the setting is, so a pass here would show nothing
        println!("SKIPPED the STUN part: the engine's pages have no RTCPeerConnection");
        return;
    }
    let stun = std::net::UdpSocket::bind((lan.as_str(), 0)).expect("a UDP socket");
    stun.set_nonblocking(true).expect("non-blocking");
    desk.eval(&view, &format!(
        "var pc = new RTCPeerConnection({{iceServers: [{{urls: 'stun:{lan}:{}'}}]}}); pc.createDataChannel('x'); pc.createOffer().then(o => pc.setLocalDescription(o)); 0",
        stun.local_addr().expect("an address").port()
    ));
    for _ in 0..500 {
        desk.pump(10);
        assert!(stun.recv_from(&mut [0u8; 512]).is_err(), "the page sent a datagram to {lan}");
    }
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn a_key_pressed_during_the_build_is_kept() {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_KEYDOWN, WM_KEYUP};

    let mut desk = Desk::new();
    let events = Events::new(Arc::new(|| {}));
    let spec = desk.spec(&url(&Server::start(), "/page"), &events, Vec::new());
    let posted = Arc::new(AtomicBool::new(false));
    let flag = posted.clone();
    desk.app.job = Some(Box::new(move |app| {
        let Ok(RawWindowHandle::Win32(handle)) = app.window.as_ref().expect("a window").window_handle().map(|h| h.as_raw())
        else {
            panic!("not a Win32 window");
        };
        let hwnd = handle.hwnd.get();
        // The key is posted while wry pumps the window's messages inside the build: K, scan code 0x25.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            let hwnd = HWND(hwnd as *mut std::ffi::c_void);
            // SAFETY: posts two messages to a window that outlives the test's pump.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(0x4B), LPARAM(0x0025_0001));
                let _ = PostMessageW(Some(hwnd), WM_KEYUP, WPARAM(0x4B), LPARAM(0xC025_0001u32 as isize));
            }
            flag.store(true, Ordering::SeqCst);
        });
        let window = app.window.as_ref().expect("a window");
        let _view = open(window, spec).expect("a view");
        assert!(posted.load(Ordering::SeqCst), "the build ended before the key was posted");
        app.log.push("built".into());
    }));
    desk.window().request_redraw();
    desk.pump_until("the build", |app| app.log.iter().any(|l| l == "built"));
    desk.pump_until("the key", |app| app.log.iter().any(|l| l.contains("KeyK")));
    let at = |what: &str| desk.app.log.iter().position(|l| l.contains(what)).expect("in the log");
    assert!(at("KeyK") > at("built"), "the key came during the build: {:?}", desk.app.log);
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn redraw_arrives_under_the_full_view() {
    let mut desk = Desk::new();
    let (mut view, _events) = desk.view(&url(&Server::start(), "/page"));
    view.show();
    desk.pump(300);
    desk.app.log.clear();
    for asked in 1..=3 {
        desk.window().request_redraw();
        desk.pump_until("a redraw under the full view", |app| app.log.len() >= asked);
    }
}

fn input(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY, up: bool) -> windows::Win32::UI::Input::KeyboardAndMouse::INPUT {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    };
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

/// Sends `(key, is_up)` events as the keyboard does: the keyboard focus gets them.
fn send(events: &[(u16, bool)]) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, VIRTUAL_KEY};
    let events: Vec<INPUT> = events.iter().map(|(k, up)| input(VIRTUAL_KEY(*k), *up)).collect();
    // SAFETY: sends a keyboard event for each element, of the size the call is told.
    let sent = unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, events.len(), "the desktop took none of the keys");
}

/// Presses `keys` together and lets them go.
fn press(keys: &[u16]) {
    let down = keys.iter().map(|k| (*k, false));
    let up = keys.iter().rev().map(|k| (*k, true));
    send(&down.chain(up).collect::<Vec<_>>());
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime, and a click on the test window"]
fn windows_view_takes_its_chord_before_the_page() {
    let mut desk = Desk::new();
    let server = Server::start();
    let home = Chord { ctrl: true, alt: false, shift: true, super_: false, key: ChordKey::Char('h') };
    let (mut view, events) = desk.view_taking(&url(&server, "/page"), vec![home]);
    view.show();
    desk.wait_in_front();
    view.focus_view();
    desk.pump(300);
    press(&[0x11, 0x10, 0x48]);
    assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Chord(_))), Event::Chord(0));

    // a plain h reaches the page, so the page does have the keys, and it is the only h it saw
    press(&[0x48]);
    let h = |keys: &[String]| keys.iter().filter(|k| k.len() <= 3 && k.to_ascii_lowercase().ends_with('h')).count();
    desk.report(&server, "key", |k| k.eq_ignore_ascii_case("h"));
    assert_eq!(h(&server.reports("key")), 1, "the page saw the chord's key: {:?}", server.reports("key"));

    // a held chord acts once: H goes down twice with no release between
    let _ = events.take();
    send(&[(0x11, false), (0x10, false), (0x48, false), (0x48, false), (0x48, true), (0x10, true), (0x11, true)]);
    desk.wait_event(&events, |e| matches!(e, Event::Chord(_)));
    assert!(!desk.event_within(&events, 500, |e| matches!(e, Event::Chord(_))), "a held chord acted twice");

    // after the chord the window has the keys again
    view.hide();
    view.focus_parent();
    desk.pump(300);
    press(&[0x4B]);
    desk.pump_until("the key in the window", |app| app.log.iter().any(|l| l.contains("KeyK")));
}

/// The view tells the window that it got the focus (`TookKeys`) at the window's own `focus_view` and at a click into the page,
/// each once, and nothing when the window takes the keys back; the click's keys are then the page's.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime, and a click on the test window's page"]
fn windows_view_tells_that_it_took_the_keys() {
    let mut desk = Desk::new();
    let server = Server::start();
    let (mut view, events) = desk.view(&url(&server, "/page"));
    view.show();
    desk.pump(500);
    let told = |desk: &mut Desk, events: &Events| {
        desk.pump(1000);
        events.take().iter().filter(|e| **e == Event::TookKeys).count()
    };
    let _ = events.take();
    view.focus_view();
    assert_eq!(told(&mut desk, &events), 1, "focus_view was told other than once");
    view.focus_parent();
    assert_eq!(told(&mut desk, &events), 0, "the keys taken back were told as taken by the view");
    // the person clicks into the page, within 60 s
    println!("click into the page of the test window");
    let clicked = (0..60).any(|_| desk.event_within(&events, 1000, |e| *e == Event::TookKeys));
    assert!(clicked, "no click into the page was told in 60 s");
    desk.pump(300);
    press(&[0x48]);
    desk.report(&server, "key", |k| k.eq_ignore_ascii_case("h"));
}

/// Every key the window's own table takes from a page, as the window sends them (a symbol is its unshifted key with Shift
/// held), is told from the page as its chord, once, and never reaches it: the accelerator key event gives each, symbols
/// included, on the US layout (a layout whose symbol keys sit elsewhere tells other chords: a stated limit).
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime, and a click on the test window"]
fn windows_view_passes_every_window_chord() {
    let mut desk = Desk::new();
    let server = Server::start();
    let chord = |key, ctrl, alt, shift| Chord { ctrl, alt, shift, super_: false, key };
    let c = ChordKey::Char;
    // (the chord, the virtual keys that press it)
    let table: [(Chord, &[u16]); 18] = [
        (chord(c('/'), true, false, true), &[0x11, 0x10, 0xBF]),
        (chord(c('='), true, false, false), &[0x11, 0xBB]),
        (chord(c('='), true, false, true), &[0x11, 0x10, 0xBB]),
        (chord(c('-'), true, false, false), &[0x11, 0xBD]),
        (chord(c('-'), true, false, true), &[0x11, 0x10, 0xBD]),
        (chord(c('0'), true, false, false), &[0x11, 0x30]),
        (chord(c('='), false, true, false), &[0x12, 0xBB]),
        (chord(c('='), false, true, true), &[0x12, 0x10, 0xBB]),
        (chord(ChordKey::Function(1), false, false, false), &[0x70]),
        (chord(ChordKey::Function(5), false, false, false), &[0x74]),
        (chord(ChordKey::Function(11), false, false, false), &[0x7A]),
        (chord(ChordKey::Escape, false, false, false), &[0x1B]),
        (chord(ChordKey::Arrow(Arrow::Left), true, false, false), &[0x11, 0x25]),
        (chord(c('j'), true, false, false), &[0x11, 0x4A]),
        (chord(c('q'), true, false, false), &[0x11, 0x51]),
        (chord(c('q'), true, false, true), &[0x11, 0x10, 0x51]),
        (chord(c('h'), true, false, false), &[0x11, 0x48]),
        (chord(c('h'), true, false, true), &[0x11, 0x10, 0x48]),
    ];
    let (mut view, events) = desk.view_taking(&url(&server, "/page"), table.iter().map(|(chord, _)| *chord).collect());
    view.show();
    desk.wait_in_front();
    view.focus_view();
    desk.pump(300);
    for (index, (_, keys)) in table.iter().enumerate() {
        press(keys);
        assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Chord(_))), Event::Chord(index), "{keys:x?}");
    }
    assert!(server.reports("key").is_empty(), "the page saw a window chord's key: {:?}", server.reports("key"));
}

/// The chords a page's title names are the page's while the title stands: the others are told, and all four are
/// again when the title goes back, at the next page and in a view that is given none.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime, and a click on the test window"]
fn windows_view_leaves_the_chords_a_title_names_to_the_page() {
    let mut desk = Desk::new();
    let server = Server::start();
    let arrows = [(0x26u16, Arrow::Up, "CArrowUp"), (0x28, Arrow::Down, "CArrowDown"), (0x25, Arrow::Left, "CArrowLeft"), (0x27, Arrow::Right, "CArrowRight")];
    let chords: Vec<Chord> = arrows.iter().map(|(_, a, _)| Chord { ctrl: true, alt: false, shift: false, super_: false, key: ChordKey::Arrow(*a) }).collect();
    desk.wait_in_front();
    for allowed in [true, false] {
        let events = Events::new(Arc::new(|| {}));
        let names = [("up", vec![chords[0]]), ("down", vec![chords[1]]), ("left", vec![chords[2]]), ("right", vec![chords[3]]), ("queue", vec![chords[0], chords[1]]), ("queue.page", vec![chords[2]])];
        let by_title = names.into_iter().filter(|_| allowed).map(|(name, chords)| (name.to_string(), chords)).collect();
        let spec = Spec { by_title, ..desk.spec(&url(&server, "/page"), &events, chords.clone()) };
        let mut view = open(desk.window(), spec).expect("a view");
        desk.eval_until(&view, "document.readyState", "\"complete\"");
        view.show();
        view.focus_view();
        desk.wait_page_has_keys(&server, &view);
        println!("RESULT allowed {allowed}: the page says it has the keyboard");
        let check = |desk: &mut Desk, pages: &[Arrow], case: &str| {
            desk.pump(300);
            for (index, (vk, arrow, name)) in arrows.iter().enumerate() {
                let got = |server: &Server| server.reports("key").iter().filter(|k| k == name).count();
                let (before, _) = (got(&server), events.take());
                press(&[0x11, *vk]);
                desk.pump(500);
                let told: Vec<Event> = events.take().into_iter().filter(|e| matches!(e, Event::Chord(_))).collect();
                let want = if allowed && pages.contains(arrow) { (vec![], before + 1) } else { (vec![Event::Chord(index)], before) };
                assert_eq!((told, got(&server)), want, "{case}, allowed: {allowed}: {name}, told and got by the page; every key the page saw: {:?}", server.reports("key"));
            }
        };
        let all = [Arrow::Up, Arrow::Down, Arrow::Left, Arrow::Right];
        for (title, pages) in [("Projects (arrows: up down right)", &[Arrow::Up, Arrow::Down, Arrow::Right][..]), ("Projects (arrows: up down left right)", &all), ("Projects", &[]), ("Projects (keys: queue)", &[Arrow::Up, Arrow::Down]), ("Projects (keys: queue queue.page)", &[Arrow::Up, Arrow::Down, Arrow::Left]), ("Projects (arrows: up down left right)", &all)] {
            desk.eval(&view, &format!("document.title = '{title}'"));
            check(&mut desk, pages, title);
        }
        view.navigate(&url(&server, "/page?next"));
        desk.eval_until(&view, "location.search", "\"?next\"");
        check(&mut desk, &[], "the next page");
    }
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_sends_other_origins_outside() {
    let mut desk = Desk::new();
    let (server, second) = (Server::start(), Server::start());
    let (view, events) = desk.view(&url(&server, "/page"));
    // another origin the proxy would let through: the same address, another port
    let other = url(&second, "/other");
    desk.eval(&view, &format!("location.href = '{other}'"));
    assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Outside(_))), Event::Outside(other));
    desk.pump(500);
    assert_eq!(desk.eval(&view, "location.origin"), format!("\"http://127.0.0.1:{}\"", server.port));
    assert!(second.requests().is_empty(), "the view asked for the other page: {:?}", second.requests());
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_new_window_goes_outside() {
    let mut desk = Desk::new();
    let server = Server::start();
    let (view, events) = desk.view(&url(&server, "/page"));
    let page = url(&server, "/new");
    desk.eval(&view, &format!("window.open('{page}'); 0"));
    assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Outside(_))), Event::Outside(page));
    desk.pump(500);
    assert!(!server.saw("/new"), "a window of the engine's own opened");
}

/// The sheet says no file is saved: a person looks in Downloads for `x.bin` if this passes and the sheet says otherwise.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_download_goes_outside() {
    let mut desk = Desk::new();
    let server = Server::start();
    let (view, events) = desk.view(&url(&server, "/page"));
    let file = url(&server, "/download");
    desk.eval(&view, "{ const a = document.createElement('a'); a.href = '/download'; a.download = 'x.bin'; document.body.appendChild(a); a.click(); }");
    assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Outside(_))), Event::Outside(file));
    desk.pump(500);
    let saved = std::env::var_os("USERPROFILE").map(|p| std::path::Path::new(&p).join("Downloads").join("x.bin"));
    assert!(!saved.is_some_and(|p| p.exists()), "the engine saved the file");
}

/// A page that does not load ends the view.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_failed_load_is_gone() {
    let mut desk = Desk::new();
    // a port nothing listens at
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a port").port();
    let events = Events::new(Arc::new(|| {}));
    let _view = open(desk.window(), desk.spec(&format!("http://127.0.0.1:{port}/"), &events, Vec::new())).expect("a view");
    println!("RESULT a refused load with nothing after it: {:?}", desk.wait_event(&events, |e| matches!(e, Event::Gone(_))));
}

/// The page is sent to another fragment while its load is out, in the frame that built the view and once the server has the request, as the
/// window does when it gives the page the keys: the first load is overtaken, which is not the view's end, and the page shows with the new
/// fragment. A load after it that is refused still ends the view.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_load_overtaken_by_another_is_not_the_views_end() {
    let mut desk = Desk::new();
    for asked_first in [false, true] {
        let server = Server::start();
        let page = url(&server, "/page?held");
        let events = Events::new(Arc::new(|| {}));
        let mut view = open(desk.window(), desk.spec(&format!("{page}#a"), &events, Vec::new())).expect("a view");
        for _ in 0..1000 {
            if !asked_first || server.saw("/page") {
                break;
            }
            desk.pump(10);
        }
        assert!(!asked_first || server.saw("/page"), "the view did not ask for its page in 10 s");
        view.navigate(&format!("{page}#a&keys"));
        view.show();
        let gone = |e: &Event| matches!(e, Event::Gone(_));
        assert!(!desk.event_within(&events, 1500, gone), "asked first {asked_first}: the overtaken load ended the view");
        assert!(server.reports("hash").is_empty(), "the page came before its answer was let go, so nothing was tried");
        server.answer_held(true);
        desk.report(&server, "hash", |hash| hash == "#a&keys");
        desk.eval_until(&view, "document.readyState + ' ' + document.visibilityState", "\"complete visible\"");
        assert_eq!(desk.eval(&view, "location.hash"), "\"#a&keys\"");
        assert!(!desk.event_within(&events, 500, gone), "asked first {asked_first}: the view ended after its page had loaded");
        println!("RESULT asked first {asked_first}: the page shows at #a&keys and no end was told; requests for it {}", server.requests().iter().filter(|r| r.path == "/page?held").count());

        // a port nothing listens at
        let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a port").port();
        view.navigate(&format!("http://127.0.0.1:{port}/"));
        println!("RESULT asked first {asked_first}: a refused load after it: {:?}", desk.wait_event(&events, gone));
    }
}

/// The engine's browser process ended from outside ends the view.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_browser_process_ended_is_gone() {
    let mut desk = Desk::new();
    let (view, events) = desk.view(&url(&Server::start(), "/page"));
    let mut pid = 0u32;
    // SAFETY: reads the view's own browser process id.
    unsafe { view.view.webview().BrowserProcessId(&mut pid) }.expect("a process id");
    let mut taskkill = std::process::Command::new("taskkill");
    sot_platform::test_wait::run_within(taskkill.args(["/F", "/PID", &pid.to_string()]), Duration::from_secs(20)).ok();
    assert!(matches!(desk.wait_event(&events, |e| matches!(e, Event::Gone(_))), Event::Gone(_)));
}

/// A navigate to the address the view holds, with a new fragment, is a move inside the page.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_moves_inside_the_page_on_a_new_fragment() {
    let mut desk = Desk::new();
    let server = Server::start();
    let page = url(&server, "/page");
    let (mut view, _events) = desk.view(&page);
    view.show();
    desk.pump(300);
    let loads = |s: &Server| s.requests().iter().filter(|r| r.path == "/page").count();
    let before = loads(&server);
    desk.eval(
        &view,
        "window.__kept = 41; window.__hc = 0; window.__moves = []; window.__origin = performance.timeOrigin; \
         addEventListener('hashchange', function (e) { window.__hc++; window.__moves.push(e.oldURL.split('#')[1] + '>' + e.newURL.split('#')[1]) }); 0",
    );
    let origin = desk.eval(&view, "window.__origin");
    for (n, frag) in ["#projects", "#project=a%2Fb/c&open", "#others"].into_iter().enumerate() {
        view.navigate(&format!("{page}{frag}"));
        desk.eval_until(&view, "location.hash", &format!("\"{frag}\""));
        desk.pump(200);
        println!("SHOWN after {frag}: hashchange count {}", desk.eval(&view, "window.__hc"));
        assert_eq!(desk.eval(&view, "window.__hc"), (n + 1).to_string(), "one hashchange for each move");
    }
    // the same moves while the view is hidden
    view.hide();
    desk.eval_until(&view, "document.visibilityState", "\"hidden\"");
    for frag in ["#hidden-a", "#hidden-b"] {
        view.navigate(&format!("{page}{frag}"));
        desk.eval_until(&view, "location.hash", &format!("\"{frag}\""));
    }
    desk.pump(200);
    let (kept, hc, moves, now) =
        (desk.eval(&view, "window.__kept"), desk.eval(&view, "window.__hc"), desk.eval(&view, "window.__moves.join(' | ')"), desk.eval(&view, "window.__origin"));
    println!("RESULT kept={kept} hashchange_count={hc} moves={moves} time_origin_before={origin} time_origin_after={now}");
    println!("RESULT page requests before the moves {before}, after {}", loads(&server));
    assert_eq!(kept, "41", "the page's state was kept");
    assert_eq!(hc, "5", "the page heard every move, hidden or shown");
    assert_eq!(now, origin, "the document is the one that was there");
    assert_eq!(loads(&server), before, "no request for the page was made again");
}

/// What the page's own document says about the keys, read after the window moves them to the view and back.
struct Heard {
    has_after_view: String,
    events_after_view: String,
    has_after_parent: String,
    events_after_parent: String,
}

fn foreground_words(desk: &Desk) -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let Ok(RawWindowHandle::Win32(handle)) = desk.window().window_handle().map(|h| h.as_raw()) else { return "no handle".into() };
    // SAFETY: reads the calling thread's window state.
    let (fore, focus) = unsafe { (GetForegroundWindow().0 as isize, GetFocus().0 as isize) };
    format!("the test window {:#x}, foreground {fore:#x}, the thread's focus {focus:#x}", handle.hwnd.get())
}

fn observe(desk: &mut Desk, view: &mut WindowsView, label: &str) -> Heard {
    desk.eval(view, "window.__ev = []; 0");
    println!("{label}: before focus_view: hasFocus {}; {}", desk.eval(view, "document.hasFocus()"), foreground_words(desk));
    view.focus_view();
    desk.pump(600);
    let (has_after_view, events_after_view) = (desk.eval(view, "document.hasFocus()"), desk.eval(view, "window.__ev.join(',')"));
    println!("{label}: after focus_view: hasFocus {has_after_view}, events {events_after_view}; {}", foreground_words(desk));
    view.focus_parent();
    desk.pump(600);
    let (has_after_parent, events_after_parent) = (desk.eval(view, "document.hasFocus()"), desk.eval(view, "window.__ev.join(',')"));
    println!("{label}: after focus_parent: hasFocus {has_after_parent}, events {events_after_parent}; {}", foreground_words(desk));
    Heard { has_after_view, events_after_view, has_after_parent, events_after_parent }
}

/// The page's document hears `focus` and `blur` when the window moves the keys to the view and takes them back.
#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_page_hears_focus_and_blur_when_the_window_moves_the_keys() {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

    let mut desk = Desk::new();
    let server = Server::start();
    let (mut view, _events) = desk.view(&url(&server, "/page"));
    view.show();
    desk.pump(300);
    desk.eval(
        &view,
        "window.__ev = []; addEventListener('focus', function () { __ev.push('focus') }); addEventListener('blur', function () { __ev.push('blur') }); 0",
    );
    println!("window log at start: {:?}", desk.app.log);
    // as the first thing after a build, with the window not asked to be the foreground one
    let loose = observe(&mut desk, &mut view, "A (window not asked for the foreground)");
    // as in the product, where the window is the one the person is in
    desk.window().focus_window();
    let Ok(RawWindowHandle::Win32(handle)) = desk.window().window_handle().map(|h| h.as_raw()) else { panic!("not a Win32 window") };
    // SAFETY: asks for the test's own window.
    let asked = unsafe { SetForegroundWindow(HWND(handle.hwnd.get() as *mut std::ffi::c_void)) };
    desk.pump(600);
    println!("SetForegroundWindow answered {}; window log {:?}; {}", asked.as_bool(), desk.app.log, foreground_words(&desk));
    let fore = observe(&mut desk, &mut view, "B (window in the foreground)");
    // a second round, as a person's second visit to the page
    let again = observe(&mut desk, &mut view, "C (second round, window in the foreground)");
    for (label, h) in [("A", &loose), ("B", &fore), ("C", &again)] {
        println!(
            "RESULT {label}: focus_view -> hasFocus {} events [{}]; focus_parent -> hasFocus {} events [{}]",
            h.has_after_view, h.events_after_view, h.has_after_parent, h.events_after_parent
        );
    }
    for (label, h) in [("B", &fore), ("C", &again)] {
        assert_eq!(h.has_after_view, "true", "{label}: the page has focus after focus_view");
        assert!(h.events_after_view.contains("focus"), "{label}: the page heard focus: {}", h.events_after_view);
        assert_eq!(h.has_after_parent, "false", "{label}: the page lost focus after focus_parent");
        // the evaluator returns a string quoted, so the quotes are not part of the events
        assert!(h.events_after_parent.trim_matches('"').ends_with("blur"), "{label}: the page heard blur last: {}", h.events_after_parent);
    }
}
