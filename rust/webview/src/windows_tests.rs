//! The Windows view on a real desktop. Every test here is `#[ignore]`d: it needs a logged-in Windows 11 session (an ssh
//! session has no desktop) and the WebView2 runtime, and it opens a window. They have not been run yet; the run sheet
//! `dev/output/briefs/home-base-windows-run.md` of the main checkout names the commands and what each result means.

use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::window::{Window, WindowId};

use super::{open, WindowsView};
use crate::{Bounds, Chord, ChordKey, Event, Events, Spec, View};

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
}

impl Desk {
    fn new() -> Desk {
        let event_loop = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        let mut desk = Desk { event_loop, app: App { window: None, log: Vec::new(), job: None } };
        desk.pump_until("a window", |app| app.window.is_some());
        desk
    }

    fn pump(&mut self, ms: u64) {
        let _ = self.event_loop.pump_app_events(Some(Duration::from_millis(ms)), &mut self.app);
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
        Spec { url: url.into(), bounds, chords, events: events.clone() }
    }

    /// A hidden view of `url`, built and loaded.
    fn view(&mut self, url: &str) -> (WindowsView, Events) {
        self.view_taking(url, Vec::new())
    }

    /// The same, taking `chords` from the page.
    fn view_taking(&mut self, url: &str, chords: Vec<Chord>) -> (WindowsView, Events) {
        let events = Events::new(Arc::new(|| {}));
        let view = open(self.window(), self.spec(url, &events, chords)).expect("a view");
        self.wait_event(&events, |e| *e == Event::Ready);
        (view, events)
    }

    /// The first queued event `is` accepts, within 10 s.
    fn wait_event(&mut self, events: &Events, is: impl Fn(&Event) -> bool) -> Event {
        for _ in 0..1000 {
            if let Some(found) = events.take().into_iter().find(|e| is(e)) {
                return found;
            }
            self.pump(10);
        }
        panic!("no such event in 10 s");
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

/// A page server on `bind`, `0` for its port: every path answers `page`, and each request's path is kept.
struct Server {
    port: u16,
    hits: Arc<Mutex<Vec<String>>>,
}

fn serve(bind: &str, page: &'static str) -> Server {
    let listener = std::net::TcpListener::bind((bind, 0)).expect("a port");
    listener.set_nonblocking(true).expect("non-blocking");
    let port = listener.local_addr().expect("an address").port();
    let hits = Arc::new(Mutex::new(Vec::new()));
    let kept = hits.clone();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener).expect("a listener");
            sot_platform::identity::peer_owner::serve_own(listener, "webview-desktop-test", move |mut stream| {
                let kept = kept.clone();
                async move {
                    let mut head = [0u8; 2048];
                    let n = stream.read(&mut head).await.unwrap_or(0);
                    let path = String::from_utf8_lossy(&head[..n]).split(' ').nth(1).unwrap_or("").to_string();
                    let download = path.starts_with("/download");
                    kept.lock().expect("hits").push(path);
                    let (kind, extra) = if download {
                        ("application/octet-stream", "Content-Disposition: attachment; filename=x.bin\r\n")
                    } else {
                        ("text/html", "")
                    };
                    let body = if download { "x" } else { page };
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes()).await;
                    let _ = stream.shutdown().await;
                }
            })
            .await;
        });
    });
    Server { port, hits }
}

const PAGE: &str = "<!doctype html><title>desktop test</title><body>page";

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_shows_hides_and_keeps_its_page() {
    let mut desk = Desk::new();
    let (mut view, _events) = desk.view(&format!("http://127.0.0.1:{}/", serve("127.0.0.1", PAGE).port));
    assert_eq!(desk.eval(&view, "window.__kept = 41"), "41");
    view.show();
    desk.pump(300);
    view.hide();
    desk.pump(300);
    view.show();
    desk.pump(300);
    assert_eq!(desk.eval(&view, "window.__kept"), "41", "the page kept its state across a hide and a show");
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_reaches_loopback_only() {
    let mut desk = Desk::new();
    let page = serve("127.0.0.1", PAGE);
    // A listener on every address of this computer, so a request that left the loopback would arrive.
    let elsewhere = serve("0.0.0.0", PAGE);
    let lan = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("192.0.2.1:9").and_then(|()| s.local_addr()))
        .map(|a| a.ip().to_string())
        .expect("this computer has an address off the loopback; the test cannot tell without one");
    let (view, _events) = desk.view(&format!("http://127.0.0.1:{}/", page.port));
    let ask = |name: &str, host: &str, port: u16| {
        format!("fetch('http://{host}:{port}/{name}', {{mode: 'no-cors'}}).then(() => window.__{name} = 'ok', () => window.__{name} = 'failed')")
    };
    for js in [ask("loop", "127.0.0.1", page.port), ask("name", "localhost", page.port), ask("lan", &lan, elsewhere.port)] {
        desk.eval(&view, &js);
    }
    for (name, want) in [("loop", "\"ok\""), ("name", "\"ok\""), ("lan", "\"failed\"")] {
        desk.eval_until(&view, &format!("window.__{name} || null"), want);
    }
    assert!(elsewhere.hits.lock().expect("hits").is_empty(), "a request left the loopback");
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn view_has_no_host_channel() {
    let mut desk = Desk::new();
    let (view, _events) = desk.view(&format!("http://127.0.0.1:{}/", serve("127.0.0.1", PAGE).port));
    assert_eq!(desk.eval(&view, "typeof window.ipc"), "\"undefined\"", "wry gave the page an ipc object");
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn a_key_pressed_during_the_build_is_kept() {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_KEYDOWN, WM_KEYUP};

    let mut desk = Desk::new();
    let url = format!("http://127.0.0.1:{}/", serve("127.0.0.1", PAGE).port);
    let events = Events::new(Arc::new(|| {}));
    let spec = desk.spec(&url, &events, Vec::new());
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
        });
        let window = app.window.as_ref().expect("a window");
        let _view = open(window, spec).expect("a view");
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
    let (mut view, _events) = desk.view(&format!("http://127.0.0.1:{}/", serve("127.0.0.1", PAGE).port));
    view.show();
    desk.pump(300);
    desk.app.log.clear();
    for asked in 1..=3 {
        desk.window().request_redraw();
        desk.pump_until("a redraw under the full view", |app| app.log.len() >= asked);
    }
}

/// The page of the chord and origin tests: it records every key it is given.
const KEYS_PAGE: &str = "<!doctype html><title>keys</title><script>window.__keys = []; addEventListener('keydown', e => __keys.push(e.key));</script><body>page";

fn input(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY, up: bool) -> windows::Win32::UI::Input::KeyboardAndMouse::INPUT {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    };
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

/// Presses `keys` together and lets them go, as the keyboard does: the keyboard focus gets them.
fn press(keys: &[u16]) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, VIRTUAL_KEY};
    let events: Vec<INPUT> = keys
        .iter()
        .map(|k| input(VIRTUAL_KEY(*k), false))
        .chain(keys.iter().rev().map(|k| input(VIRTUAL_KEY(*k), true)))
        .collect();
    // SAFETY: sends a keyboard event for each element, of the size the call is told.
    let sent = unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, events.len(), "the desktop took none of the keys");
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime, and a click on the test window"]
fn windows_view_takes_its_chord_before_the_page() {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    let mut desk = Desk::new();
    let url = format!("http://127.0.0.1:{}/", serve("127.0.0.1", KEYS_PAGE).port);
    let home = Chord { ctrl: true, alt: false, shift: true, super_: false, key: ChordKey::Char('h') };
    let (mut view, events) = desk.view_taking(&url, vec![home]);
    view.show();
    // The keys go to the foreground window: the person clicks the test window's title bar once.
    let Ok(RawWindowHandle::Win32(handle)) = desk.window().window_handle().map(|h| h.as_raw()) else { panic!("not Win32") };
    let hwnd = HWND(handle.hwnd.get() as *mut std::ffi::c_void);
    for _ in 0..6000 {
        // SAFETY: reads which window is in front.
        if unsafe { GetForegroundWindow() } == hwnd {
            break;
        }
        desk.pump(10);
    }
    view.focus_view();
    desk.pump(300);
    press(&[0x11, 0x10, 0x48]);
    assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Chord(_))), Event::Chord(0));
    assert_eq!(desk.eval(&view, "__keys.includes('H') || __keys.includes('h')"), "false", "the page saw the chord's key");
    // The page does have the keys: a plain h reaches it.
    press(&[0x48]);
    desk.eval_until(&view, "__keys.includes('h')", "true");
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_view_sends_other_origins_outside() {
    let mut desk = Desk::new();
    let server = serve("127.0.0.1", PAGE);
    let (view, events) = desk.view(&format!("http://127.0.0.1:{}/", server.port));
    // localhost is another origin than 127.0.0.1, though the proxy would let it through.
    let other = format!("http://localhost:{}/other", server.port);
    desk.eval(&view, &format!("location.href = '{other}'"));
    assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Outside(_))), Event::Outside(other));
    desk.pump(500);
    assert_eq!(desk.eval(&view, "location.origin"), format!("\"http://127.0.0.1:{}\"", server.port));
    assert!(!server.hits.lock().expect("hits").iter().any(|p| p == "/other"), "the view asked for the other page");
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_new_window_goes_outside() {
    let mut desk = Desk::new();
    let server = serve("127.0.0.1", PAGE);
    let (view, events) = desk.view(&format!("http://127.0.0.1:{}/", server.port));
    let page = format!("http://127.0.0.1:{}/new", server.port);
    desk.eval(&view, &format!("window.open('{page}'); 0"));
    assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Outside(_))), Event::Outside(page));
    desk.pump(500);
    assert!(!server.hits.lock().expect("hits").iter().any(|p| p == "/new"), "a window of the engine's own opened");
}

#[test]
#[ignore = "needs a logged-in Windows desktop with the WebView2 runtime"]
fn windows_download_goes_outside() {
    let mut desk = Desk::new();
    let server = serve("127.0.0.1", PAGE);
    let (view, events) = desk.view(&format!("http://127.0.0.1:{}/", server.port));
    let file = format!("http://127.0.0.1:{}/download.bin", server.port);
    desk.eval(&view, "{ const a = document.createElement('a'); a.href = '/download.bin'; a.download = 'x.bin'; document.body.appendChild(a); a.click(); }");
    assert_eq!(desk.wait_event(&events, |e| matches!(e, Event::Outside(_))), Event::Outside(file));
}
