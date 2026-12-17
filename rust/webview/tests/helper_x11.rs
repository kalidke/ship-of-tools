//! The Linux helper against a window of another process, on a private X server (Xvfb, no window manager); each test starts
//! its own. Run on a computer with the WebKitGTK 4.1 libraries and Xvfb, under a session bus:
//! `scripts/build-webview-helper.sh SYSROOT test -p sot-webview --features helper --test helper_x11 -- --test-threads 1`
//! (the hosted Linux job runs it under `xvfb-run`).
#![cfg(target_os = "linux")]

mod common;

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use sot_webview::wire::{self, Command as Tell};
use sot_webview::Event;

fn ready(rig: &mut Rig) {
    rig.helper().wait_event(|e| *e == Event::Ready, 30.0);
}

// ---------------------------------------------------------------------------------------------------------------
// The hello

/// `--probe` says the protocol and the linked WebKitGTK and ends, with no display to open.
#[test]
fn probe_prints_protocol_and_webkit_version() {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sot-webview"));
    cmd.arg("--probe").env_clear();
    let mut probe = Proc::spawn(cmd);
    let hello = probe.hello();
    assert_eq!(hello.protocol, wire::PROTOCOL);
    let parts: Vec<&str> = hello.webkit.split('.').collect();
    assert!(parts.len() == 3 && parts.iter().all(|p| p.parse::<u32>().is_ok()), "a WebKitGTK version: {:?}", hello.webkit);
    assert!(probe.end_by_eof(10.0), "--probe ends by itself");
}

// ---------------------------------------------------------------------------------------------------------------
// The rectangle and the cut

/// A reader of the X screen on its own connection: as often as the server answers it reads the rectangle's middle row, its
/// middle column and a strip of the window's margin, and keeps each read that is neither the page nor a frame of the window.
struct Poller {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<Vec<String>>>,
}

impl Poller {
    fn start(display: String) -> Poller {
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let handle = std::thread::spawn(move || {
            let screen = Screen::open(&display);
            let (x, y, w, h) = (RECT.x, RECT.y, RECT.width, RECT.height);
            let mut bad = Vec::new();
            let begun = Instant::now();
            while !quit.load(Ordering::SeqCst) {
                let reads = [
                    ("row", screen.shot(x, y + h as i32 / 2, w, 1).class()),
                    ("column", screen.shot(x + w as i32 / 2, y, 1, h).class()),
                    ("margin", screen.shot(x, 10, w, 1).class()),
                ];
                for (name, class) in reads {
                    if matches!(class, Class::Black | Class::Mixed | Class::Other) {
                        bad.push(format!("+{} ms the {name} reads {class:?}", begun.elapsed().as_millis()));
                    }
                }
            }
            bad
        });
        Poller { stop, handle: Some(handle) }
    }

    fn finish(mut self) -> Vec<String> {
        self.stop.store(true, Ordering::SeqCst);
        self.handle.take().unwrap().join().unwrap()
    }
}

/// The page fills the rectangle to the pixel, a new rectangle moves it, and `n` cuts to the window's frame and back, in the
/// order the window uses (its frame presented, then the view hidden, `delay_ms` apart), show no black and no mixed frame.
fn cut(rig: &mut Rig, delay_ms: u64, n: usize) {
    rig.tell(Tell::Show);
    rig.host.send("present A");
    rig.wait_page(RECT);
    let poller = Poller::start(rig.xvfb.name.clone());
    for i in 0..n {
        let frame = if i % 2 == 0 { 'B' } else { 'A' };
        rig.host.send(&format!("present {frame}"));
        std::thread::sleep(Duration::from_millis(delay_ms));
        rig.tell(Tell::Hide);
        std::thread::sleep(Duration::from_millis(250));
        let want = if frame == 'A' { Class::A } else { Class::B };
        let row = rig.screen.shot(RECT.x, RECT.y + 100, RECT.width, 1).class();
        assert_eq!(row, want, "cut {i}: the hidden view left the window's frame {frame}");
        rig.tell(Tell::Show);
        std::thread::sleep(Duration::from_millis(300));
    }
    let bad = poller.finish();
    assert!(bad.is_empty(), "{} reads of black or a mix at {delay_ms} ms: {:?}", bad.len(), &bad[..bad.len().min(8)]);
}

#[test]
fn helper_embeds_in_a_foreign_window() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    ready(&mut rig);
    rig.wait_page(RECT);
    std::thread::sleep(Duration::from_millis(300));

    // the rectangle, pixel by pixel, and the one-pixel ring around it that stays the window's
    let (x, y, w, h) = (RECT.x, RECT.y, RECT.width, RECT.height);
    let shot = rig.screen.shot(x - 1, y - 1, w + 2, h + 2);
    let inner = |dx: u32, dy: u32| shot.at(dx + 1, dy + 1);
    assert_eq!(inner(0, 0), RED, "top left corner of the rectangle");
    assert_eq!(inner(7, 7), RED);
    assert_eq!(inner(8, 8), PAGE);
    assert_eq!(inner(w - 1, h - 1), BLUE, "bottom right corner of the rectangle");
    assert_eq!(inner(w - 9, h - 9), PAGE);
    for k in 0..w + 2 {
        assert_eq!(shot.at(k, 0), FRAME_A, "the row above the rectangle at {k}");
        assert_eq!(shot.at(k, h + 1), FRAME_A, "the row below the rectangle at {k}");
    }
    for k in 0..h + 2 {
        assert_eq!(shot.at(0, k), FRAME_A, "the column left of the rectangle at {k}");
        assert_eq!(shot.at(w + 1, k), FRAME_A, "the column right of the rectangle at {k}");
    }
    assert_eq!(shot.count(PAGE), (w * h) as usize - 2 * 64, "every pixel of the rectangle is page, bar the two squares");

    // new bounds move it
    rig.tell(Tell::Bounds(sot_webview::Bounds { x: 50, y: 30, width: 400, height: 300 }));
    std::thread::sleep(Duration::from_millis(400));
    let moved = rig.screen.shot(49, 29, 402, 302);
    assert_eq!(moved.at(1, 1), RED);
    assert_eq!(moved.at(400, 300), BLUE);
    assert_eq!(moved.at(0, 0), FRAME_A);
    assert_eq!(moved.at(401, 301), FRAME_A);
    rig.tell(Tell::Bounds(RECT));
    std::thread::sleep(Duration::from_millis(400));
    rig.wait_page(RECT);

    cut(&mut rig, 0, 20);
    cut(&mut rig, 20, 20);
}

/// A view built hidden shows nothing until it is shown, and then shows the page it loaded meanwhile.
#[test]
fn helper_built_hidden_shows_nothing_until_shown() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    ready(&mut rig);
    std::thread::sleep(Duration::from_millis(1500));
    let shot = rig.screen.shot(RECT.x, RECT.y, RECT.width, RECT.height);
    assert_eq!(shot.class(), Class::A, "the rectangle still shows the window's frame after the page loaded");
    rig.tell(Tell::Show);
    rig.wait_page(RECT);
}

/// A navigation to an address with no fragment keeps the page's own.
#[test]
fn helper_navigate_keeps_the_fragment() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page#place");
    rig.open_helper(&url);
    rig.server.wait_report("hash", |h| h == "#place", 20.0);
    let first = rig.server.reports("hash").len();
    rig.tell(Tell::Navigate(rig.page_url("/page?again")));
    let end = Instant::now() + Duration::from_secs(20);
    while rig.server.reports("hash").len() == first {
        assert!(Instant::now() < end, "the second page never loaded");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(rig.server.saw("/page?again"));
    assert_eq!(rig.server.reports("hash").last().unwrap(), "#place", "the second page opened at the first one's fragment");
}

// ---------------------------------------------------------------------------------------------------------------
// The keyboard

fn host_keys(rig: &mut Rig) -> Vec<String> {
    let mut keys = Vec::new();
    while let Some(l) = rig.host.line(0.3) {
        if l.starts_with("key ") {
            keys.push(l);
        }
    }
    keys
}

/// The call to the window's own X window makes winit see Ctrl+Shift+H, and the call to WebKit's gives the page the keys.
#[test]
fn helper_focus_calls_move_the_keys() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    ready(&mut rig);
    rig.wait_page(RECT);
    let container = rig.screen.children(rig.xid)[0];
    let inner = rig.screen.children(container)[0];
    rig.screen.motion(1500, 900); // the pointer rests outside the window

    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(rig.screen.focus(), rig.xid, "the X focus is on the window");
    rig.screen.key("h", &["Control_L", "Shift_L"]);
    let keys = host_keys(&mut rig);
    assert!(keys.iter().any(|k| k.ends_with("ctrl=1 shift=1") && k.to_lowercase().contains(" h ")), "winit missed the chord: {keys:?}");
    assert!(rig.server.reports("key").is_empty(), "the page got keys with the focus on the window: {:?}", rig.server.reports("key"));

    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(rig.screen.focus(), inner, "the X focus is on WebKit's window");
    rig.screen.key("a", &[]);
    rig.server.wait_report("key", |k| k == "a", 10.0);
    assert_eq!(host_keys(&mut rig).len(), 0, "winit saw a key that went to the page");

    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    rig.screen.key("b", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "winit did not get the key after the focus came back");
    assert_eq!(rig.server.reports("key"), ["a"], "the page got a key after the focus left it");
}

// ---------------------------------------------------------------------------------------------------------------
// The end

/// The end of standard input, which is what the window's end is to the helper, ends it, and the rectangle is the
/// window's again.
#[test]
fn helper_ends_at_stdin_eof() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.wait_page(RECT);
    assert!(rig.helper().end_by_eof(5.0), "the helper did not end when its stdin closed");
    let end = Instant::now() + Duration::from_secs(5);
    while rig.screen.shot(RECT.x, RECT.y + 100, RECT.width, 1).class() != Class::A {
        assert!(Instant::now() < end, "the rectangle never went back to the window's frame");
        std::thread::sleep(Duration::from_millis(30));
    }
}
