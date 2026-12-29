//! The Linux helper against a window of another process, on a private X server (Xvfb, no window manager); each test starts
//! its own. Run on a computer with the WebKitGTK 4.1 libraries and Xvfb, under a session bus:
//! `scripts/build-webview-helper.sh test -p sot-webview --features helper -- --test-threads 1`
//! (the hosted Linux job runs it under `xvfb-run`).
#![cfg(target_os = "linux")]

mod common;

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use sot_webview::wire::{self, Command as Tell, Hello};
use sot_webview::{Arrow, Chord, ChordKey, Event};

/// The granted page has loaded: it has reported to the server what it sees of the view.
fn loaded(rig: &mut Rig) {
    rig.server.wait_report("chan", |_| true, 30.0);
}

// ---------------------------------------------------------------------------------------------------------------
// The example page

/// The example page's math is drawn by the script library beside it: the page loads KaTeX from its own folder, and its
/// finished document holds KaTeX's output.
#[test]
fn helper_draws_the_example_pages_math_from_the_library_beside_it() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/example/sample.html");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    let n = rig.server.wait_report("katex", |_| true, 30.0);
    assert!(n.parse::<u32>().unwrap() > 0, "the page holds no KaTeX output; the server saw {:?}", rig.server.requests());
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

/// The hello comes before GTK starts. A display that takes the connection and never answers (where GTK would wait) delays
/// no hello, and one that refuses the connection is told as `Gone` after the hello, with words, and the helper ends.
#[test]
fn helper_says_hello_before_gtk_starts() {
    let on = |display: &str| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_sot-webview"));
        cmd.env_clear().env("PATH", "/usr/bin:/bin").env("DISPLAY", display).env("GDK_BACKEND", "x11");
        Proc::spawn(cmd)
    };
    let display_of = |listener: &std::net::TcpListener| {
        let port = listener.local_addr().unwrap().port();
        assert!(port >= 6000, "an X display number needs a port from 6000");
        format!("127.0.0.1:{}", port - 6000)
    };
    // never answers
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut helper = on(&display_of(&silent));
    let hello = helper.line(5.0).expect("no hello in 5 s from a helper whose display never answered");
    assert_eq!(serde_json::from_str::<Hello>(&hello).unwrap().protocol, wire::PROTOCOL);
    drop(helper);
    // refuses
    let refusing = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let display = display_of(&refusing);
    drop(refusing);
    let mut helper = on(&display);
    helper.hello();
    let Event::Gone(words) = helper.wait_event(|e| matches!(e, Event::Gone(_)), 20.0) else { unreachable!() };
    assert!(words.contains("no display for GTK"), "{words}");
    assert!(helper.end_by_eof(5.0), "the helper did not end after it said Gone");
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
            let (w, h) = (RECT.width, RECT.height);
            let mut bad = Vec::new();
            let begun = Instant::now();
            while !quit.load(Ordering::SeqCst) {
                let reads = [
                    ("row", screen.shot(0, h as i32 / 2, w, 1).class()),
                    ("column", screen.shot(w as i32 / 2, 0, 1, h).class()),
                    ("margin", screen.shot(0, h as i32 + 10, w, 1).class()),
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
        let row = rig.screen.shot(0, 100, RECT.width, 1).class();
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
    loaded(&mut rig);
    rig.wait_page(RECT);
    std::thread::sleep(Duration::from_millis(300));

    // the rectangle, pixel by pixel, from the window's top left corner, and the one-pixel ring right of it and below it
    // that stays the window's
    let (w, h) = (RECT.width, RECT.height);
    let shot = rig.screen.shot(0, 0, w + 1, h + 1);
    assert_eq!(shot.at(0, 0), RED, "top left corner of the rectangle");
    assert_eq!(shot.at(7, 7), RED);
    assert_eq!(shot.at(8, 8), PAGE);
    assert_eq!(shot.at(w - 1, h - 1), BLUE, "bottom right corner of the rectangle");
    assert_eq!(shot.at(w - 9, h - 9), PAGE);
    for k in 0..w + 1 {
        assert_eq!(shot.at(k, h), FRAME_A, "the row below the rectangle at {k}");
    }
    for k in 0..h + 1 {
        assert_eq!(shot.at(w, k), FRAME_A, "the column right of the rectangle at {k}");
    }
    assert_eq!(shot.count(PAGE), (w * h) as usize - 2 * 64, "every pixel of the rectangle is page, bar the two squares");

    // new bounds resize it
    rig.tell(Tell::Bounds(sot_webview::Bounds { x: 0, y: 0, width: 400, height: 300 }));
    std::thread::sleep(Duration::from_millis(400));
    let resized = rig.screen.shot(0, 0, 401, 301);
    assert_eq!(resized.at(0, 0), RED);
    assert_eq!(resized.at(399, 299), BLUE);
    assert_eq!(resized.at(400, 300), FRAME_A);
    assert_eq!(resized.at(400, 0), FRAME_A);
    // an offset moves its top left corner: the view fills the rectangle given and leaves the window's frame around it
    rig.tell(Tell::Bounds(sot_webview::Bounds { x: 40, y: 30, width: 400, height: 300 }));
    std::thread::sleep(Duration::from_millis(400));
    let placed = rig.screen.shot(0, 0, 441, 331);
    assert_eq!(placed.at(40, 30), RED, "top left corner of the rectangle at its offset");
    assert_eq!(placed.at(439, 329), BLUE, "bottom right corner");
    assert_eq!(placed.at(39, 30), FRAME_A, "the column left of it");
    assert_eq!(placed.at(40, 29), FRAME_A, "the row above it");
    assert_eq!(placed.at(440, 329), FRAME_A, "the column right of it");
    rig.tell(Tell::Bounds(RECT));
    std::thread::sleep(Duration::from_millis(400));
    rig.wait_page(RECT);

    cut(&mut rig, 0, 20);
    cut(&mut rig, 20, 20);
}

/// A view built hidden shows nothing from its build until it is shown, and then shows the page it loaded meanwhile. The
/// rectangle is read at short intervals from before the helper starts, so a frame of black while it builds is seen.
#[test]
fn helper_built_hidden_shows_nothing_until_shown() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    let poller = Poller::start(rig.xvfb.name.clone());
    rig.open_helper(&url);
    loaded(&mut rig);
    std::thread::sleep(Duration::from_millis(1500));
    let bad = poller.finish();
    assert!(bad.is_empty(), "{} reads of something but the window's frame while the view was hidden: {:?}", bad.len(), &bad[..bad.len().min(8)]);
    let shot = rig.screen.shot(0, 0, RECT.width, RECT.height);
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

/// A navigation to the held page's address with a new fragment is a move inside the page, shown or hidden: the page is
/// asked for once, it hears one `hashchange` for each move, a variable it set at load is still set and the document is the
/// same one. The window tells an overview which row the cursor is on in no other way.
#[test]
fn helper_moves_inside_the_page_on_a_new_fragment() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/frag");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("fragload", |_| true, 30.0);
    rig.wait_page(RECT);
    let loads = |rig: &Rig| rig.server.requests().iter().filter(|r| r.path.starts_with("/frag")).count();
    assert_eq!(loads(&rig), 1, "the page was asked for once at the start");
    let moves = ["#projects", "#project=a%2Fb/c&open", "#others"];
    for (n, frag) in moves.iter().enumerate() {
        rig.tell(Tell::Navigate(format!("{url}{frag}")));
        let end = Instant::now() + Duration::from_secs(20);
        while rig.server.reports("moved").len() < n + 1 {
            assert!(Instant::now() < end, "no hashchange for {frag}: {:?}", rig.server.reports("moved"));
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    // the same moves while the view is hidden are heard too
    rig.tell(Tell::Hide);
    for (n, frag) in ["#hidden-a", "#hidden-b"].iter().enumerate() {
        rig.tell(Tell::Navigate(format!("{url}{frag}")));
        let end = Instant::now() + Duration::from_secs(20);
        while rig.server.reports("moved").len() < moves.len() + n + 1 {
            assert!(Instant::now() < end, "a move made while hidden was not heard: {:?}", rig.server.reports("moved"));
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let heard = rig.server.reports("moved");
    let want: Vec<String> =
        ["#projects", "#project=a%2Fb/c&open", "#others", "#hidden-a", "#hidden-b"].iter().map(|f| format!("{f} set true")).collect();
    assert_eq!(heard, want, "one hashchange for each move, the page's variable still set, the same document");
    assert_eq!(loads(&rig), 1, "the page was asked for again after a move");
}

/// A page the window lets go of stops, and the view stays for the next: sent to `about:blank` its timers and fetches end
/// (a hidden view's page goes on, slowed), and the same helper loads the next page, which the grant's origin does not
/// bar.
#[test]
fn a_page_sent_to_about_blank_stops_fetching_and_the_view_loads_the_next() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/ticker");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("tick", |_| true, 30.0);
    // hidden, it goes on, slowed to about a fetch a second (WebKit throttles the timers of a page nobody sees)
    rig.tell(Tell::Hide);
    std::thread::sleep(Duration::from_millis(500));
    let hidden = rig.server.reports("tick").len();
    std::thread::sleep(Duration::from_millis(3500));
    assert!(rig.server.reports("tick").len() > hidden, "a hidden page stopped by itself: the view need not be emptied for it");
    // sent to about:blank, it stops
    rig.tell(Tell::Navigate("about:blank".into()));
    std::thread::sleep(Duration::from_millis(500));
    let blank = rig.server.reports("tick").len();
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(rig.server.reports("tick").len(), blank, "the page fetched after it was sent to about:blank");
    // the view stands, and takes the next page
    assert!(rig.helper().child.try_wait().unwrap().is_none(), "the helper ended with its page");
    rig.tell(Tell::Navigate(rig.page_url("/page")));
    rig.server.wait_report("chan", |_| true, 20.0);
    let said = rig.helper().drain_for(0.3);
    assert!(said.is_empty(), "the view said something for a page the window asked it to load: {said:?}");
}

/// The page lays out at the rectangle of the pane from its first draw: the view is built at another rectangle (the window's,
/// as the window builds it before any frame has laid the pane out) and placed in the pane before it is shown, and every page
/// it loads afterward (a second page, and a page after an emptied view, as a return to a session loads one, in a pane that
/// has moved meanwhile) reports the pane's width and height at its first report, never the build's.
#[test]
fn a_page_lays_out_at_the_panes_size_from_its_first_report() {
    let pane = sot_webview::Bounds { x: 120, y: 60, width: 400, height: 300 };
    let size = |b: sot_webview::Bounds| format!("{}x{}", b.width, b.height);
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.tell(Tell::Bounds(pane));
    rig.tell(Tell::Show);
    rig.server.wait_report("size", |_| true, 30.0);
    std::thread::sleep(Duration::from_millis(1000));
    assert_eq!(rig.server.reports("size"), vec![size(pane)], "the first page's layout sizes: the window's, then the pane's, or never the pane's");
    // a second page in the same pane
    rig.tell(Tell::Navigate(rig.page_url("/page?second")));
    rig.server.wait_report("size", |_| true, 30.0);
    std::thread::sleep(Duration::from_millis(1000));
    assert_eq!(rig.server.reports("size"), vec![size(pane); 2], "the second page's layout size");
    // a return to the session: the page is hidden and emptied, the pane has changed meanwhile, and the next page loads
    // hidden and is placed and shown
    let moved = sot_webview::Bounds { x: 60, y: 40, width: 300, height: 200 };
    rig.tell(Tell::Hide);
    rig.tell(Tell::Navigate("about:blank".into()));
    rig.tell(Tell::Navigate(rig.page_url("/page?third")));
    rig.tell(Tell::Bounds(moved));
    rig.tell(Tell::Show);
    std::thread::sleep(Duration::from_millis(1500));
    let mut want = vec![size(pane); 2];
    want.push(size(moved));
    assert_eq!(rig.server.reports("size"), want, "the page after a return, in the pane as it is then");
}

/// A page that sizes itself once reads the pane's size, from a script in its head and again at its load, in each order the
/// window loads a page in: the view built at the pane's rectangle, placed and shown a frame after the page has loaded
/// (`frame`, longer than a page from this computer takes to load); and a page loaded into a view that the pane dropped
/// (hidden, emptied), after the window gave the view the pane's rectangle while it was hidden, for a second page in the same
/// pane and for a return in a pane that moved meanwhile.
#[test]
fn a_page_that_measures_itself_once_reads_the_panes_size_in_every_order_of_the_window() {
    let size = |b: sot_webview::Bounds| format!("{}x{}", b.width, b.height);
    let (pane, moved) = (sot_webview::Bounds { x: 120, y: 60, width: 400, height: 300 }, sot_webview::Bounds { x: 60, y: 40, width: 300, height: 200 });
    let frame = Duration::from_millis(600);
    let mut rig = Rig::start(None);
    // what each case should read, and what its page read: (case, head, load)
    let mut wanted = Vec::new();
    let mut read = Vec::new();
    let mut loaded_pages = 0;
    let mut settle = |rig: &mut Rig, case: &str, at: sot_webview::Bounds| {
        loaded_pages += 1;
        let end = Instant::now() + Duration::from_secs(30);
        while rig.server.reports("load").len() < loaded_pages {
            assert!(Instant::now() < end, "the {case} page never loaded");
            std::thread::sleep(Duration::from_millis(50));
        }
        let (head, load) = (rig.server.reports("head"), rig.server.reports("load"));
        wanted.push((case.to_string(), size(at), size(at)));
        read.push((case.to_string(), head.last().cloned().unwrap_or_default(), load.last().cloned().unwrap_or_default()));
    };
    // a first selection: built at the pane's rectangle, shown a frame later
    let url = rig.page_url("/measure?first");
    rig.open_helper_with(&[], pane, &url, vec![]);
    std::thread::sleep(frame);
    rig.tell(Tell::Show);
    settle(&mut rig, "first selection", pane);
    // a second page in a pane that shows one, and a page after a return to the session in a pane that has moved: the pane
    // drops its page (the view hidden and emptied), the next page is loaded into the hidden view, and a frame later the view
    // is placed and shown
    for (case, name, at) in [("second page", "second", pane), ("return, pane moved", "third", moved)] {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate("about:blank".into()));
        rig.tell(Tell::Bounds(at));
        rig.tell(Tell::Navigate(rig.page_url(&format!("/measure?{name}"))));
        std::thread::sleep(frame);
        rig.tell(Tell::Show);
        settle(&mut rig, case, at);
    }
    assert_eq!(read, wanted, "what each page read from a script in its head and at its load: (case, head, load)");
}

/// A view built at another rectangle than the pane's (the window's whole area, before a frame has laid the pane out) and
/// given the pane's while it is hidden has the page it loads in the meantime laid out at the pane's: a script in the page's
/// head and its load event read the pane's size, with the load finished before the show.
#[test]
fn a_view_built_at_another_rectangle_has_its_page_measure_the_rectangle_it_is_given_while_hidden() {
    let pane = sot_webview::Bounds { x: 120, y: 60, width: 400, height: 300 };
    let mut rig = Rig::start(None);
    let url = rig.page_url("/measure?built-elsewhere");
    rig.open_helper(&url);
    rig.tell(Tell::Bounds(pane));
    std::thread::sleep(Duration::from_millis(600));
    rig.tell(Tell::Show);
    rig.server.wait_report("load", |_| true, 30.0);
    let want = format!("{}x{}", pane.width, pane.height);
    assert_eq!((rig.server.reports("head"), rig.server.reports("load")), (vec![want.clone()], vec![want]), "what the page read in its head and at its load");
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
    loaded(&mut rig);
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

/// A view given the keys before its first page has loaded, as the window gives them with the show, is not mapped yet, so the window
/// keeps them until the page shows, and the page has them then; taken back meanwhile, they stay the window's.
#[test]
fn keys_given_before_the_first_page_has_loaded_are_the_pages_as_it_shows() {
    for taken_back in [false, true] {
        let mut rig = Rig::start(None);
        let url = rig.page_url("/page");
        rig.open_helper(&url);
        rig.tell(Tell::Show);
        rig.tell(Tell::FocusView);
        if taken_back {
            rig.tell(Tell::FocusParent);
        }
        rig.wait_page(RECT);
        std::thread::sleep(Duration::from_millis(150));
        rig.screen.key("a", &[]);
        let at_window = host_keys(&mut rig).len();
        let at_page = rig.server.reports("key");
        assert_eq!((at_window, at_page.len()), if taken_back { (1, 0) } else { (0, 1) }, "taken back {taken_back}: the page got {at_page:?}");
    }
}

/// A view that does not hold the keys takes none, though the pointer rests over it: X gives a key to the deepest window under
/// the pointer that selects it, so the view's X windows select none until the window gives the view the keys (a click into
/// the page gives them, `a_click_into_the_page_gives_it_the_keys`). The view is at a pane's rectangle, offset in the window.
#[test]
fn a_view_without_the_keys_takes_none_under_the_pointer() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    let pane = sot_webview::Bounds { x: 40, y: 30, width: 400, height: 300 };
    rig.open_helper_with(&[], pane, &url, vec![]);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    std::thread::sleep(Duration::from_millis(500));
    let over = (pane.x + pane.width as i32 / 2, pane.y + pane.height as i32 / 2);
    assert_eq!(rig.screen.shot(over.0, over.1, 1, 1).at(0, 0), PAGE, "the page is under the pointer");
    rig.screen.motion(over.0, over.1);

    // the window has the keys, as a window manager gives them, and the pointer rests over the page
    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(rig.screen.focus(), rig.xid, "the X focus is on the window");
    rig.screen.key("j", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key with the pointer over a page that does not hold the keys");
    assert!(rig.server.reports("key").is_empty(), "the page took a key under the pointer: {:?}", rig.server.reports("key"));

    // given the keys, the page takes them; and the window has them again when they are given back
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));
    rig.screen.key("a", &[]);
    rig.server.wait_report("key", |k| k == "a", 10.0);
    assert_eq!(host_keys(&mut rig).len(), 0, "the window saw a key that went to the page");
    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    rig.screen.key("b", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key after the page gave the keys back");
    assert_eq!(rig.server.reports("key"), ["a"], "the page took a key after it gave the keys back");
}

/// A press in the page gives it the keyboard, with no window manager to do it: the page then takes the keys, and the chords of
/// the window are told from it; the window's call gives the keyboard back.
#[test]
fn a_click_into_the_page_gives_it_the_keys() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    let pane = sot_webview::Bounds { x: 40, y: 30, width: 400, height: 300 };
    let chord = Chord { ctrl: true, alt: false, shift: true, super_: false, key: ChordKey::Char('h') };
    rig.open_helper_with(&[], pane, &url, vec![chord]);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    std::thread::sleep(Duration::from_millis(500));
    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    let over = (pane.x + pane.width as i32 / 2, pane.y + pane.height as i32 / 2);
    rig.screen.click(over.0, over.1);
    std::thread::sleep(Duration::from_millis(300));
    rig.screen.key("a", &[]);
    rig.server.wait_report("key", |k| k == "a", 10.0);
    rig.screen.key("h", &["Control_L", "Shift_L"]);
    rig.helper().wait_event(|e| *e == Event::Chord(0), 10.0);
    assert!(host_keys(&mut rig).is_empty(), "the window saw keys that went to the page after a click");
    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    rig.screen.key("b", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get the keys back");
}

/// Waits until the page has reported `kind` more than `before` times, and says how many it has.
fn heard_more(rig: &Rig, kind: &str, before: usize, what: &str) -> usize {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let n = rig.server.reports(kind).len();
        if n > before {
            return n;
        }
        assert!(Instant::now() < end, "{what}: the page reported {:?} as {kind}", rig.server.reports(kind));
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The page hears `focus` when the window gives the view the keys (`FocusView`) and `blur` when it takes them back
/// (`FocusParent`), with `document.hasFocus()` saying the same, in rounds as a person moves between the tree and the page;
/// a click into the page gives it the focus with the keys. WebKit tells a
/// page `focus` for the view's focus and again for its window's activation when the two come in one change (and once more
/// the first time, for its frame), so only the blurs are counted.
#[test]
fn helper_page_hears_focus_and_blur_when_the_window_moves_the_keys() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    let (mut focus, mut blur) = (0, 0);
    for round in 1..=3 {
        if round < 3 {
            rig.tell(Tell::FocusView);
        } else {
            rig.screen.click(RECT.width as i32 / 2, RECT.height as i32 / 2);
        }
        heard_more(&rig, "focus", focus, &format!("round {round}: no focus when the view was given the keys"));
        std::thread::sleep(Duration::from_millis(300));
        focus = rig.server.reports("focus").len();
        rig.tell(Tell::FocusParent);
        blur = heard_more(&rig, "blur", blur, &format!("round {round}: no blur after FocusParent"));
    }
    std::thread::sleep(Duration::from_millis(300));
    let (focus, blur) = (rig.server.reports("focus"), rig.server.reports("blur"));
    assert!(focus.iter().all(|v| v == "true"), "the document was not focused at a focus: {focus:?}");
    assert_eq!(blur, ["false"; 3], "one blur for each taking back, with the document not focused");
}

/// A press in the page tells the window it took the keys (`TookKeys`), once for each press, a press while the view has them
/// already included (the window drops that one); the window's own `FocusView` tells nothing. The page ends as after the window's
/// call: it hears `focus` with its document focused, and the next press takes nothing of that away.
#[test]
fn a_press_in_the_page_tells_the_window_it_took_the_keys_and_focuses_the_page() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    // how many times the window has been told in all, once `want` have come, and any more that follow
    let told = |rig: &mut Rig, want: usize| {
        let count = |rig: &mut Rig| rig.helper().events.iter().filter(|e| **e == Event::TookKeys).count();
        let end = Instant::now() + Duration::from_secs(10);
        while count(rig) < want && Instant::now() < end {
            rig.helper().drain_for(0.1);
        }
        rig.helper().drain_for(0.5);
        count(rig)
    };
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", 0, "no focus after FocusView");
    rig.tell(Tell::FocusParent);
    heard_more(&rig, "blur", 0, "no blur after FocusParent");
    assert_eq!(told(&mut rig, 0), 0, "the window's own focus calls were told back as a press");
    let focus = rig.server.reports("focus").len();
    // the second press falls within the double click's time of the first, where GTK sends one more event of its own
    for (presses, all) in [(1, 1), (2, 3)] {
        for _ in 0..presses {
            rig.screen.click(RECT.width as i32 / 2, RECT.height as i32 / 2);
        }
        assert_eq!(told(&mut rig, all), all, "a press told the window other than once");
    }
    heard_more(&rig, "focus", focus, "no focus after the press");
    assert!(rig.server.reports("focus").iter().all(|v| v == "true"), "the document was not focused at a focus");
    assert_eq!(rig.server.reports("blur").len(), 1, "a press took the focus from the page");
}

/// A person clicks into the page, goes to another program and comes back: the window manager puts the keys on the window, and
/// the window, which the press told, gives them to the view again (`FocusView`): the next key typed is the page's.
#[test]
fn a_page_clicked_into_takes_the_keys_again_after_the_window_was_given_them_from_outside() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    let pane = sot_webview::Bounds { x: 40, y: 30, width: 400, height: 300 };
    rig.open_helper_with(&[], pane, &url, vec![]);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    std::thread::sleep(Duration::from_millis(500));
    rig.screen.click(pane.x + pane.width as i32 / 2, pane.y + pane.height as i32 / 2);
    rig.helper().wait_event(|e| *e == Event::TookKeys, 10.0);
    rig.screen.key("a", &[]);
    rig.server.wait_report("key", |k| k == "a", 10.0);
    // the return: the pointer outside the page, the keys on the window, where a key goes until the window gives them on
    rig.screen.motion(pane.x + pane.width as i32 + 40, pane.y + 20);
    rig.screen.other_window_takes_the_keys(1500, 900);
    rig.screen.focus_on(rig.xid);
    host_keys(&mut rig);
    rig.screen.key("b", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window given the keys from outside did not get one");
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));
    rig.screen.key("c", &[]);
    rig.server.wait_report("key", |k| k == "c", 10.0);
    assert_eq!(rig.server.reports("key"), ["a", "c"], "the page took a key typed while the window had them");
}

/// The window's calls move the keyboard only where its own program has it. A person clicks into the page and types in another
/// program: the page hidden and shown again with `FocusView`, and `FocusParent`, leave the keys there, and the page is not told it
/// has them. Back at the window `FocusView` gives them to the page; so it does from another view of the window; and a click into
/// the page takes them from the other program, since it is the person who moves them.
#[test]
fn the_windows_calls_leave_the_keys_with_another_program() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    let container = rig.screen.children(rig.xid)[0];
    let inner = rig.screen.children(container)[0];
    let middle = (RECT.width as i32 / 2, RECT.height as i32 / 2);
    rig.screen.click(middle.0, middle.1);
    heard_more(&rig, "focus", 0, "no focus after the click");
    rig.screen.motion(1500, 900);
    let other = rig.screen.other_window_takes_the_keys(1500, 900);

    for (calls, what) in [(vec![Tell::Hide, Tell::Show, Tell::FocusView], "a hide, a show and FocusView"), (vec![Tell::FocusParent], "FocusParent")] {
        for call in calls {
            rig.tell(call);
        }
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(rig.screen.focus(), other, "{what} took the keys from the other program");
    }
    let (focus, blur) = (rig.server.reports("focus").len(), rig.server.reports("blur").len());
    assert_eq!(blur, 1, "the page heard blur other than once, when the other program took the keys");

    // the person comes back to the window, and the window gives the page the keys
    rig.screen.focus_on(rig.xid);
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", focus, "no focus once the person was back");
    assert_eq!(rig.screen.focus(), inner, "the page was not given the keys once the person was back");
    // another view of the window has them: its program is the window's
    let view = rig.screen.window_takes_the_keys(rig.xid, 0, 0);
    assert_eq!(rig.screen.focus(), view, "the window's other view was not given the keys");
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(rig.screen.focus(), inner, "the page was not given the keys another view of the window had");
    // a person's click into the page takes them from anyone
    rig.screen.focus_on(other);
    rig.screen.click(middle.0, middle.1);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(rig.screen.focus(), inner, "a click into the page did not take the keys from the other program");
}

/// A view hidden while it holds the keys gives them back, as X gives the window the focus when it unmaps the view: its page
/// hears `blur`, and a show with no `FocusView` after it gives the page no `focus`, since the keys are the window's.
#[test]
fn a_page_hidden_with_the_keys_hears_blur_and_no_focus_at_the_next_show() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", 0, "no focus after FocusView");
    std::thread::sleep(Duration::from_millis(300));
    let focus = rig.server.reports("focus").len();
    rig.tell(Tell::Hide);
    heard_more(&rig, "blur", 0, "no blur when the view that held the keys was hidden");
    rig.tell(Tell::Show);
    rig.wait_page(RECT);
    std::thread::sleep(Duration::from_millis(1000));
    assert_eq!(rig.server.reports("focus").len(), focus, "the page was told it had the focus at a show, with the keys at the window");
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", focus, "no focus after FocusView once the view was shown again");
}

/// A view hidden with the keys gives up its key selection with them: X gives the keys back to the window at the unmap, and a
/// view shown again with no `FocusView` takes no key under the pointer, the window does (the rule of
/// `a_view_without_the_keys_takes_none_under_the_pointer`, after a hide that no `FocusParent` came before).
#[test]
fn a_view_hidden_with_the_keys_takes_none_under_the_pointer_when_shown_again() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    let pane = sot_webview::Bounds { x: 40, y: 30, width: 400, height: 300 };
    rig.open_helper_with(&[], pane, &url, vec![]);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    std::thread::sleep(Duration::from_millis(500));
    let over = (pane.x + pane.width as i32 / 2, pane.y + pane.height as i32 / 2);
    rig.screen.motion(over.0, over.1);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));
    rig.screen.key("a", &[]);
    rig.server.wait_report("key", |k| k == "a", 10.0);

    // hidden with the keys, and no FocusParent before it; shown again with the pointer still over the view
    rig.tell(Tell::Hide);
    std::thread::sleep(Duration::from_millis(300));
    rig.tell(Tell::Show);
    let end = Instant::now() + Duration::from_secs(20);
    while rig.screen.shot(over.0, over.1, 1, 1).at(0, 0) != PAGE {
        assert!(Instant::now() < end, "the page did not show again");
        std::thread::sleep(Duration::from_millis(30));
    }
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(rig.screen.focus(), rig.xid, "the X focus is on the window after the hide");
    assert!(host_keys(&mut rig).is_empty(), "the window saw keys before any was typed");
    rig.screen.key("y", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key typed over a view shown again without the keys");
    assert_eq!(rig.server.reports("key"), ["a"], "the page took a key under the pointer after a hide that gave the keys back");

    // given the keys again, it takes them
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));
    rig.screen.key("z", &[]);
    rig.server.wait_report("key", |k| k == "z", 10.0);
}

/// A rig whose page is busy with each `Control` until the server answers it (`/slowkeys`), given the keys, with `Ctrl+H` the
/// window's chord.
fn page_slow_with_control() -> Rig {
    page_slow_with_control_at("/slowkeys", vec![CTRL_H])
}

const CTRL_H: Chord = Chord { ctrl: true, alt: false, shift: false, super_: false, key: ChordKey::Char('h') };
const ESCAPE: Chord = Chord { ctrl: false, alt: false, shift: false, super_: false, key: ChordKey::Escape };

/// What the Queue's page may keep: Escape while its title says that a decision page is open.
fn escape_by_title() -> sot_webview::ByTitle {
    [("queue", vec![]), ("queue queue.page", vec![ESCAPE])].map(|(name, chords)| (name.to_string(), chords)).into()
}

fn page_slow_with_control_at(path: &str, chords: Vec<Chord>) -> Rig {
    let mut rig = Rig::start(None);
    let url = rig.page_url(path);
    rig.open_helper_allowing(&[], RECT, &url, chords, (escape_by_title(), false));
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.screen.motion(1500, 900);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));
    rig
}

/// The first key after a view is shown again reaches its page, though the page answered an earlier key only once the view was
/// hidden: `Ctrl+H` hides the page that holds the keys, and the page is told the `Control` of that chord and answers it when it
/// can. The page is held busy until the view is unmapped, so its answer comes after the hide in every round.
#[test]
fn the_first_key_after_a_show_again_reaches_the_page_that_answered_the_last_one_late() {
    let mut rig = page_slow_with_control();
    let container = rig.screen.children(rig.xid)[0];
    let mut typed = Vec::new();
    for (round, letter) in ["m", "n", "o"].into_iter().enumerate() {
        rig.server.answer_held(false);
        rig.screen.key("h", &["Control_L"]);
        wait_until("the page was not told the chord's Control", || rig.server.requests().iter().filter(|r| r.path == "/held").count() > round);
        assert_eq!(told(&mut rig), round + 1, "the chord was not told");
        // the window's answer to the chord, then the page's to the key
        rig.tell(Tell::FocusParent);
        rig.tell(Tell::Hide);
        wait_until("the view was not hidden", || !rig.screen.mapped(container));
        rig.server.answer_held(true);
        wait_until("the page did not answer the key", || rig.server.reports("answered").len() > round);
        std::thread::sleep(Duration::from_millis(300));

        rig.tell(Tell::Show);
        rig.tell(Tell::FocusView);
        rig.wait_page(RECT);
        std::thread::sleep(Duration::from_millis(150));
        rig.screen.key(letter, &[]);
        rig.screen.key("x", &[]);
        typed.extend(["Control", letter, "x"]);
        let got = rig.server.wait_report("typed", |t| t.matches('x').count() > round, 20.0);
        assert_eq!(got, typed.join(" "), "the page did not get each key once, in round {round}");
    }
    assert!(host_keys(&mut rig).is_empty(), "the window saw keys typed at the page");
}

/// Escape held into its repeats with the caret in a page's text box shuts what the page has open and leaves the caret where it is.
#[test]
fn an_escape_held_in_a_text_box_leaves_the_caret_there() {
    let mut rig = page_slow_with_control_at("/slowkeys?reply", vec![ESCAPE]);
    rig.screen.key_event("Escape", true);
    std::thread::sleep(Duration::from_millis(1500));
    rig.screen.key_event("Escape", false);
    rig.screen.key("d", &[]);
    let typed = rig.server.wait_report("typed", |t| t.ends_with('d'), 20.0);
    let reply = rig.server.wait_report("reply", |r| r.ends_with('d') || r.starts_with("out"), 20.0);
    assert_eq!((typed.as_str(), reply.as_str(), chords_told(&mut rig)), ("Escape d", "in d", vec![]));
}

/// Two Escapes at a page that is busy, one to shut what it has open and one for the window: the page has not changed its title when the
/// second comes, which is the window's all the same, so the caret stays in the page's text box and the next letter is typed there.
#[test]
fn two_escapes_at_a_busy_page_are_one_for_the_page_and_one_for_the_window() {
    let mut rig = page_slow_with_control_at("/slowkeys?reply", vec![ESCAPE]);
    rig.screen.key("Control_L", &[]);
    wait_until("the page was not told Control", || rig.server.saw("/held"));
    rig.screen.key("Escape", &[]);
    std::thread::sleep(Duration::from_millis(100));
    rig.screen.key("Escape", &[]);
    std::thread::sleep(Duration::from_millis(300));
    rig.server.answer_held(true);
    rig.server.wait_report("answered", |_| true, 10.0);
    std::thread::sleep(Duration::from_millis(300));
    rig.screen.key("d", &[]);
    let typed = rig.server.wait_report("typed", |t| t.ends_with('d'), 20.0);
    let reply = rig.server.wait_report("reply", |r| r.ends_with('d') || r.starts_with("out"), 20.0);
    assert_eq!((typed.as_str(), reply.as_str(), chords_told(&mut rig)), ("Control Escape d", "in d", vec![0]));
}

/// The first key after a show may be given to the view twice: an Escape left to the page is one press then too, and reaches it. The next, under
/// the same title, is the window's.
#[test]
fn an_escape_given_to_the_view_again_is_the_pages_press_still() {
    let mut rig = page_slow_with_control_at("/slowkeys?paged", vec![CTRL_H, ESCAPE]);
    let container = rig.screen.children(rig.xid)[0];
    rig.screen.key("h", &["Control_L"]);
    wait_until("the page was not told the chord's Control", || rig.server.saw("/held"));
    assert_eq!(chords_told(&mut rig), [0]);
    rig.tell(Tell::FocusParent);
    rig.tell(Tell::Hide);
    wait_until("the view was not hidden", || !rig.screen.mapped(container));
    rig.server.answer_held(true);
    rig.server.wait_report("answered", |_| true, 10.0);
    std::thread::sleep(Duration::from_millis(300));
    rig.tell(Tell::Show);
    rig.tell(Tell::FocusView);
    rig.wait_page(RECT);
    std::thread::sleep(Duration::from_millis(150));
    for _ in 0..2 {
        rig.screen.key("Escape", &[]);
        std::thread::sleep(Duration::from_millis(300));
    }
    rig.screen.key("x", &[]);
    assert_eq!((rig.server.wait_report("typed", |t| t.ends_with('x'), 20.0).as_str(), chords_told(&mut rig)), ("Control Escape x", vec![0, 1]));
}

/// Keys typed while the page is busy with an earlier one reach it once each: the earlier one comes back to the view when the page
/// has answered it, after newer presses, and is not given to the page again.
#[test]
fn keys_typed_at_a_busy_page_reach_it_once() {
    let rig = page_slow_with_control();
    rig.screen.key("Control_L", &[]);
    wait_until("the page was not told Control", || rig.server.saw("/held"));
    rig.screen.key("a", &[]);
    rig.screen.key("b", &[]);
    std::thread::sleep(Duration::from_millis(300));
    rig.server.answer_held(true);
    rig.server.wait_report("typed", |t| t.ends_with('b'), 20.0);
    std::thread::sleep(Duration::from_millis(300)); // the page's answers come back to the view
    rig.screen.key("c", &[]);
    assert_eq!(rig.server.wait_report("typed", |t| t.ends_with('c'), 20.0), "Control a b c");
}

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A view hidden while it is parked gives up the keys it was given there, before it is unmapped: a session left for one whose
/// page is slow (an image of it is never answered), and that one left before its page has come. The page that had the keys
/// hears `blur`, the X focus is on the window and a typed key reaches it, with the view still parked, so none of it waits for
/// the unmap at the bound.
#[test]
fn a_view_hidden_while_parked_gives_up_the_keys_at_once() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    let container = rig.screen.children(rig.xid)[0];
    let inner = rig.screen.children(container)[0];
    rig.screen.motion(1500, 900); // the pointer rests outside the window
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", 0, "no focus after FocusView");

    rig.tell(Tell::Hide);
    rig.tell(Tell::Navigate("about:blank".into()));
    rig.tell(Tell::Navigate(rig.page_url("/focus?slow")));
    rig.tell(Tell::Show);
    rig.tell(Tell::FocusView);
    rig.server.wait_report("focusload", |held| held == "true", 30.0);
    assert_eq!(rig.screen.focus(), inner, "the parked view was not given the keys");
    let blur = rig.server.reports("blur").len();
    rig.tell(Tell::Hide);
    while rig.server.reports("blur").len() == blur {
        assert!(rig.screen.mapped(container), "the page heard no blur before the hidden view was unmapped at its bound");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(rig.screen.focus(), rig.xid, "the X focus stayed on a view that was hidden while it was parked");
    assert!(rig.screen.mapped(container), "the view gave up the keys only when it was unmapped at its bound");
    rig.tell(Tell::Navigate("about:blank".into()));
    rig.screen.key("a", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key typed after the parked view was hidden");
}

/// How many times the page has heard `focus` and `blur`, once what is on its way has come.
fn heard(rig: &Rig) -> (usize, usize) {
    std::thread::sleep(Duration::from_millis(500));
    (rig.server.reports("focus").len(), rig.server.reports("blur").len())
}

/// The page hears `blur`, once, with its document not focused, when another program takes the keys it holds, with no call of
/// the window's; and `focus` when they are back: when the window, given them by the window manager, gives them on, and when they
/// come straight back to the view. WebKit tells a page `focus` more than once for one change (as in
/// `helper_page_hears_focus_and_blur_when_the_window_moves_the_keys`), so a return is held to what a give of the window's tells;
/// a second give tells nothing.
#[test]
fn a_page_hears_another_program_take_the_keys_and_give_them_back() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    let inner = rig.screen.children(rig.screen.children(rig.xid)[0])[0];
    rig.screen.motion(1500, 900);
    // the first give tells one `focus` more than the later ones, so the second is the measure
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", 0, "no focus after FocusView");
    rig.tell(Tell::FocusParent);
    let (before, _) = heard(&rig);
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", before, "no focus after the second FocusView");
    let (mut focus, mut blur) = heard(&rig);
    let give = focus - before;
    rig.tell(Tell::FocusView);
    assert_eq!(heard(&rig), (focus, blur), "a second give told the page again");

    for back_to_the_window in [true, false, true] {
        let other = rig.screen.other_window_takes_the_keys(1500, 900);
        assert_eq!(rig.screen.focus(), other, "the other program was not given the keys");
        heard_more(&rig, "blur", blur, "no blur when another program took the keys");
        blur += 1;
        assert_eq!(heard(&rig), (focus, blur), "one blur and no focus for the keys taken");
        if back_to_the_window {
            rig.screen.focus_on(rig.xid);
            assert_eq!(heard(&rig), (focus, blur), "the page was told of keys the window has");
            rig.tell(Tell::FocusView);
        } else {
            rig.screen.focus_on(inner);
        }
        heard_more(&rig, "focus", focus, "no focus when the keys were back");
        focus += give;
        assert_eq!(heard(&rig), (focus, blur), "the return told the page other than a give does");
    }
    assert!(rig.server.reports("focus").iter().all(|v| v == "true"), "the document was not focused at a focus");
    assert!(rig.server.reports("blur").iter().all(|v| v == "false"), "the document was focused at a blur");
}

/// A window manager puts the keys on the window at a click into the page that has them, and the press, or the window's `FocusView`,
/// gives them back: the page hears nothing of it, however far apart the two moves are. The window may keep them instead
/// (`FocusParent`), and they may go on from the window to another program: the page then hears one `blur`.
#[test]
fn a_page_whose_keys_pass_through_the_window_hears_only_where_they_end() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    let inner = rig.screen.children(rig.screen.children(rig.xid)[0])[0];
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", 0, "no focus after FocusView");
    let (mut focus, mut blur) = heard(&rig);
    let middle = (RECT.width as i32 / 2, RECT.height as i32 / 2);
    for click in [true, false, true] {
        rig.screen.focus_on(rig.xid);
        assert_eq!(heard(&rig), (focus, blur), "the page was told of keys on their way through the window");
        if click {
            rig.screen.click(middle.0, middle.1);
        } else {
            rig.tell(Tell::FocusView);
        }
        assert_eq!(heard(&rig), (focus, blur), "the page was told of keys that came back to it (click: {click})");
        assert_eq!(rig.screen.focus(), inner, "the page was not given the keys back");
    }
    rig.screen.motion(1500, 900);
    for to_another in [true, false] {
        rig.screen.focus_on(rig.xid);
        assert_eq!(heard(&rig), (focus, blur), "the page was told of keys on their way through the window");
        if to_another {
            rig.screen.other_window_takes_the_keys(1500, 900);
        } else {
            rig.tell(Tell::FocusParent);
        }
        heard_more(&rig, "blur", blur, "no blur when the keys did not come back");
        blur += 1;
        assert_eq!(heard(&rig), (focus, blur), "one blur for the keys that did not come back");
        rig.screen.focus_on(rig.xid);
        assert_eq!(heard(&rig), (focus, blur), "the page was told of keys the window has");
        rig.tell(Tell::FocusView);
        heard_more(&rig, "focus", focus, "no focus when the keys were back");
        focus = heard(&rig).0;
    }
}

/// Two moves in quick succession, the second at steps of twenty microseconds after the first, which gives the view the keys or
/// passes them through it: the page is told where the keys end, though the second move comes while the helper is asking the X
/// server about the first, whose answer takes the second's event off the socket.
#[test]
fn a_page_is_told_of_a_move_that_comes_while_the_helper_reads_the_one_before() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    let inner = rig.screen.children(rig.screen.children(rig.xid)[0])[0];
    let other = rig.screen.other_window_takes_the_keys(1500, 900);
    rig.screen.motion(1500, 700);
    for round in 0..60 {
        let (focus, blur) = (rig.server.reports("focus").len(), rig.server.reports("blur").len());
        rig.screen.focus_on(inner);
        heard_more(&rig, "focus", focus, "no focus when the view was given the keys");
        rig.screen.grab_the_keys(true);
        let first = Instant::now();
        while first.elapsed() < Duration::from_micros(20 * (round % 20)) {}
        rig.screen.focus_on(other);
        heard_more(&rig, "blur", blur, &format!("no blur {} us after a grab", 20 * (round % 20)));
        rig.screen.grab_the_keys(false);
    }
}

/// The view selects key events while its page is told it has the keys, and only then: with the pointer over the page, a key goes to
/// the window from another program's return until the window gives the view the keys; and a program that puts the keys straight
/// back on the view the window took them from has the page both told and given them.
#[test]
fn the_view_takes_keys_only_while_its_page_is_told_it_has_them() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    let inner = rig.screen.children(rig.screen.children(rig.xid)[0])[0];
    rig.screen.motion(RECT.width as i32 / 2, RECT.height as i32 / 2);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(300));

    let other = rig.screen.other_window_takes_the_keys(1500, 900);
    std::thread::sleep(Duration::from_millis(300));
    rig.screen.focus_on(rig.xid);
    std::thread::sleep(Duration::from_millis(300));
    host_keys(&mut rig);
    rig.screen.key("a", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key typed with the pointer over a page that has not the keys");
    assert!(rig.server.reports("key").is_empty(), "the page took a key it was told it does not have");

    rig.screen.focus_on(other);
    std::thread::sleep(Duration::from_millis(300));
    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(300));
    rig.screen.focus_on(inner);
    std::thread::sleep(Duration::from_millis(300));
    rig.screen.key("b", &[]);
    rig.server.wait_report("key", |k| k == "b", 10.0);
}

/// A hide and a show the window sends together tell the page one `blur` and no `focus`: the move of the keys at the hide is told
/// before the show, where GTK, still taking the page to have the keys, would give it the focus again.
#[test]
fn a_page_hidden_and_shown_at_once_hears_one_blur_and_no_focus() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", 0, "no focus after FocusView");
    for _ in 0..3 {
        let (focus, blur) = heard(&rig);
        rig.tell(Tell::Hide);
        rig.tell(Tell::Show);
        heard_more(&rig, "blur", blur, "no blur when the view that held the keys was hidden");
        assert_eq!(heard(&rig), (focus, blur + 1), "the page was told of keys it does not have");
        rig.tell(Tell::FocusView);
        heard_more(&rig, "focus", focus, "no focus once the view was given the keys again");
    }
}

/// X tells the view's window of the pointer resting over it when the keys come to the window around it or leave it, and of a
/// grab of the keyboard while the view has them, and neither moves the keys: the page hears nothing.
#[test]
fn a_page_hears_nothing_of_the_pointer_over_it_or_of_a_grab_of_the_keyboard() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("focusload", |_| true, 30.0);
    rig.wait_page(RECT);
    rig.tell(Tell::FocusParent);
    rig.screen.motion(RECT.width as i32 / 2, RECT.height as i32 / 2);
    for _ in 0..2 {
        rig.screen.other_window_takes_the_keys(1500, 900);
        rig.screen.focus_on(rig.xid);
    }
    assert_eq!(heard(&rig), (0, 0), "the page was told of a pointer that rests over it");

    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", 0, "no focus after FocusView");
    let before = heard(&rig);
    for held in [true, false] {
        rig.screen.grab_the_keys(held);
        assert_eq!(heard(&rig), before, "the page was told of a grab of the keyboard (held: {held})");
    }

    // a window manager's switcher moves the focus while it holds its grab: that is a move, told when it is made
    rig.screen.grab_the_keys(true);
    rig.screen.other_window_takes_the_keys(1500, 900);
    heard_more(&rig, "blur", before.1, "no blur when the keys were moved during a grab");
    rig.screen.grab_the_keys(false);
    assert_eq!(heard(&rig), (before.0, before.1 + 1), "the page was told of the end of a grab");
}

/// A hide takes the X focus from the view alone: where another program has taken the keys from the page, they stay with it.
#[test]
fn a_hide_leaves_the_keys_with_another_program_that_took_them() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/focus");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.wait_page(RECT);
    rig.tell(Tell::FocusView);
    heard_more(&rig, "focus", 0, "no focus after FocusView");
    let other = rig.screen.other_window_takes_the_keys(1500, 900);
    assert_eq!(rig.screen.focus(), other, "the other program was not given the keys");
    heard_more(&rig, "blur", 0, "no blur when the other program took the keys");
    rig.tell(Tell::Hide);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(rig.screen.focus(), other, "the hide took the keys from the other program");
}

/// A parked view given the keys that no show asks for gives them up when it is unmapped at its bound: the next page shown in
/// it loads with the document not focused, and the window takes the key typed with the pointer over that page.
#[test]
fn a_parked_view_unmapped_at_its_bound_gives_up_the_keys() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    let container = rig.screen.children(rig.xid)[0];
    let inner = rig.screen.children(container)[0];
    rig.tell(Tell::Hide);
    rig.tell(Tell::Navigate("about:blank".into()));
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(rig.screen.focus(), inner, "the parked view was not given the keys");
    let end = Instant::now() + Duration::from_secs(20);
    while rig.screen.mapped(container) {
        assert!(Instant::now() < end, "the parked view was never unmapped");
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(rig.screen.focus(), rig.xid, "the X focus is on the window after the unmap");

    rig.tell(Tell::Navigate(rig.page_url("/focus")));
    rig.tell(Tell::Show);
    let focused = rig.server.wait_report("focusload", |_| true, 30.0);
    assert_eq!(focused, "false", "the next page loaded with its document focused, with the keys at the window");
    rig.wait_page(RECT);
    rig.screen.motion(RECT.width as i32 / 2, RECT.height as i32 / 2);
    std::thread::sleep(Duration::from_millis(150));
    rig.screen.key("y", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key typed over a view that gave up the keys at its unmap");
}

/// Every key the window's own table takes from a page, in the forms the window sends them (a symbol is its unshifted key with
/// Shift held), is told from the page as its chord and never reaches it: the text size, the help, the function keys, the
/// focus moves, the drawers and the preview pane's Escape, on the US layout.
#[test]
fn helper_passes_every_window_chord() {
    let mut rig = Rig::start(None);
    let chord = |key, ctrl, alt, shift| Chord { ctrl, alt, shift, super_: false, key };
    let (c, a) = (ChordKey::Char, ChordKey::Arrow);
    // each chord, and the keys that press it
    let table: Vec<(Chord, &str, Vec<&str>)> = vec![
        (chord(c('/'), true, false, true), "slash", vec!["Control_L", "Shift_L"]),
        (chord(c('='), true, false, false), "equal", vec!["Control_L"]),
        (chord(c('='), true, false, true), "equal", vec!["Control_L", "Shift_L"]),
        (chord(c('-'), true, false, false), "minus", vec!["Control_L"]),
        (chord(c('-'), true, false, true), "minus", vec!["Control_L", "Shift_L"]),
        (chord(c('0'), true, false, false), "0", vec!["Control_L"]),
        (chord(c('='), false, true, false), "equal", vec!["Alt_L"]),
        (chord(c('='), false, true, true), "equal", vec!["Alt_L", "Shift_L"]),
        (chord(ChordKey::Function(1), false, false, false), "F1", vec![]),
        (chord(ChordKey::Function(5), false, false, false), "F5", vec![]),
        (chord(ChordKey::Function(11), false, false, false), "F11", vec![]),
        (chord(ChordKey::Escape, false, false, false), "Escape", vec![]),
        (chord(a(Arrow::Left), true, false, false), "Left", vec!["Control_L"]),
        (chord(a(Arrow::Right), true, false, false), "Right", vec!["Control_L"]),
        (chord(a(Arrow::Up), true, false, false), "Up", vec!["Control_L"]),
        (chord(a(Arrow::Down), true, false, false), "Down", vec!["Control_L"]),
        (chord(c('s'), true, false, true), "s", vec!["Control_L", "Shift_L"]),
        (chord(c('o'), true, false, true), "o", vec!["Control_L", "Shift_L"]),
        (chord(c('t'), true, false, false), "t", vec!["Control_L"]),
        (chord(c('m'), true, false, false), "m", vec!["Control_L"]),
        (chord(c('k'), true, false, false), "k", vec!["Control_L"]),
        (chord(c('j'), true, false, false), "j", vec!["Control_L"]),
        (chord(c('q'), true, false, false), "q", vec!["Control_L"]),
        (chord(c('h'), true, false, false), "h", vec!["Control_L"]),
        (chord(c('h'), true, false, true), "h", vec!["Control_L", "Shift_L"]),
    ];
    let url = rig.page_url("/page");
    rig.open_helper_with(&[], RECT, &url, table.iter().map(|(chord, ..)| *chord).collect());
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.screen.motion(1500, 900);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));
    for (index, (_, key, mods)) in table.iter().enumerate() {
        rig.screen.key(key, mods);
        rig.helper().wait_event(|e| *e == Event::Chord(index), 10.0);
    }
    assert_eq!(told(&mut rig), table.len(), "a chord was told twice: {:?}", rig.helper().events);
    // the modifiers alone reach the page, as they must; the keys of the chords do not
    let seen: Vec<String> = rig.server.reports("key").into_iter().filter(|k| !k.ends_with("Control") && !k.ends_with("Shift") && !k.ends_with("Alt")).collect();
    assert!(seen.is_empty(), "the page saw a window chord's key: {seen:?}");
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
    while rig.screen.shot(0, 100, RECT.width, 1).class() != Class::A {
        assert!(Instant::now() < end, "the rectangle never went back to the window's frame");
        std::thread::sleep(Duration::from_millis(30));
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The guards

/// Whether this computer has a connection waiting for an answer from the link-local address the `/linklocal` page asks
/// (`/proc/net/tcp`: remote 169.254.1.1:80, state SYN_SENT).
fn waiting_on_link_local() -> bool {
    std::fs::read_to_string("/proc/net/tcp")
        .unwrap_or_default()
        .lines()
        .any(|l| l.split_whitespace().nth(2) == Some("0101FEA9:0050") && l.split_whitespace().nth(3) == Some("02"))
}

/// With nothing but the dead proxy and `127.0.0.1` exempt, a page loaded from loopback reaches the server by `127.0.0.1`
/// and not by `localhost`, and its request to this computer's own non-loopback address never arrives, though the same request
/// from outside the view does.
#[test]
fn helper_reaches_loopback_only() {
    let Some(lan) = lan_address() else {
        println!("SKIPPED: this computer has no address off the loopback, so the test cannot tell");
        return;
    };
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page5");
    rig.open_helper(&url);
    let end = Instant::now() + Duration::from_secs(20);
    while !rig.server.saw("/probe?via=loopback") {
        assert!(Instant::now() < end, "the loopback address never reached the server: {:?}", rig.server.requests());
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(3));
    assert!(!rig.server.saw("/probe?via=lan"), "a request to {lan} left the loopback: {:?}", rig.server.requests());
    assert!(!rig.server.saw("/probe?via=localhost"), "a request to localhost reached the server: {:?}", rig.server.requests());
    // the control: the same request, made from outside the view, does arrive
    let mut control = std::net::TcpStream::connect((lan.as_str(), rig.server.port)).expect("the server on this computer's address");
    std::io::Write::write_all(&mut control, format!("GET /probe?via=control HTTP/1.1\r\nHost: {lan}\r\n\r\n").as_bytes()).unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    while !rig.server.saw("/probe?via=control") {
        assert!(Instant::now() < end, "the control request never arrived, so the test cannot tell");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The page can reach no link-local address: the request fails at once, where one sent direct waits (this computer
/// shows it does, by a connection of the test's own to the same address).
#[test]
fn helper_reaches_no_link_local_address() {
    let asked = std::thread::spawn(|| std::net::TcpStream::connect_timeout(&"169.254.1.1:80".parse().unwrap(), Duration::from_secs(2)));
    std::thread::sleep(Duration::from_millis(500));
    let routed = waiting_on_link_local();
    let _ = asked.join();
    if !routed {
        println!("SKIPPED: this computer sends 169.254/16 nowhere, so the test cannot tell");
        return;
    }
    let mut rig = Rig::start(None);
    let url = rig.page_url("/linklocal");
    rig.open_helper(&url);
    rig.server.wait_report("llstart", |_| true, 30.0);
    // refused by the dead proxy at once; sent direct, it would wait for an answer from an address nothing answers at
    let said = rig.server.wait_report("ll", |_| true, 5.0);
    assert!(said.starts_with("failed"), "the page reached a link-local address: {said}");
}

/// The chords of the window are taken from the page: the helper says which one, in the order it was given, and the page
/// never sees the key; any other key goes to the page.
#[test]
fn helper_takes_its_chord_before_the_page() {
    let mut rig = Rig::start(None);
    let chord = |key, ctrl, alt, shift| Chord { ctrl, alt, shift, super_: false, key };
    let chords = vec![chord(ChordKey::Arrow(Arrow::Left), false, true, false), chord(ChordKey::Char('h'), true, false, true)];
    let url = rig.page_url("/page");
    rig.open_helper_with(&[], RECT, &url, chords);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.screen.motion(1500, 900);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));

    rig.screen.key("h", &["Control_L", "Shift_L"]);
    rig.helper().wait_event(|e| *e == Event::Chord(1), 10.0);
    rig.screen.key("Left", &["Alt_L"]);
    rig.helper().wait_event(|e| *e == Event::Chord(0), 10.0);
    // the modifiers alone reach the page, as they must; the keys of the chords do not
    rig.screen.key("h", &[]);
    rig.server.wait_report("key", |k| k == "h", 10.0);
    let keys = rig.server.reports("key");
    assert!(!keys.iter().any(|k| k == "CSH" || k == "CSh" || k == "ArrowLeft"), "the page saw a chord's key: {keys:?}");
    let chords_said = rig.helper().drain_for(0.3).into_iter().chain(rig.helper().events.clone()).filter(|e| matches!(e, Event::Chord(_))).count();
    assert_eq!(chords_said, 2, "a plain h was taken as a chord: {:?}", rig.helper().events);
    assert!(host_keys(&mut rig).is_empty(), "winit saw keys that went to the view");
}

/// The chords the held-key tests use: Ctrl+Shift+H, then Alt+Left.
fn held_chords() -> Vec<Chord> {
    let chord = |key, ctrl, alt, shift| Chord { ctrl, alt, shift, super_: false, key };
    vec![chord(ChordKey::Char('h'), true, false, true), chord(ChordKey::Arrow(Arrow::Left), false, true, false)]
}

/// How many chords the helper has told so far, after what is still arriving.
fn told(rig: &mut Rig) -> usize {
    rig.helper().drain_for(0.4);
    rig.helper().events.iter().filter(|e| matches!(e, Event::Chord(_))).count()
}

/// A chord held down is told once, though the X server repeats the key; pressed again after its release it is told again.
/// After the keyboard left the view and came back with the key still down, its repeats are the same press and are not told.
#[test]
fn helper_tells_a_held_chord_once() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper_with(&[], RECT, &url, held_chords());
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.screen.motion(1500, 900);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(150));

    let hold = |rig: &mut Rig, down: bool| {
        let keys = ["Control_L", "Shift_L", "h"];
        if down {
            keys.iter().for_each(|k| rig.screen.key_event(k, true));
        } else {
            keys.iter().rev().for_each(|k| rig.screen.key_event(k, false));
        }
    };
    hold(&mut rig, true);
    std::thread::sleep(Duration::from_millis(1800)); // the repeat starts after about 0.66 s and runs at 25 a second
    hold(&mut rig, false);
    assert_eq!(told(&mut rig), 1, "a held chord was told again at its repeats: {:?}", rig.helper().events);

    rig.screen.key("h", &["Control_L", "Shift_L"]);
    rig.helper().wait_event(|e| *e == Event::Chord(0), 5.0);
    assert_eq!(told(&mut rig), 2, "a chord pressed after its release was not told");

    // held while the keyboard goes to the window and back: the repeats that follow are the same press
    hold(&mut rig, true);
    std::thread::sleep(Duration::from_millis(100));
    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(1800));
    hold(&mut rig, false);
    assert_eq!(told(&mut rig), 3, "the chord held across a move of the keyboard was told {:?}", rig.helper().events);
}

/// A chord the window took (pressed with the keyboard at the window) and still held when the keyboard moves onto the page is
/// not a new press there: the page tells nothing for its repeats.
#[test]
fn helper_does_not_tell_the_repeats_of_a_chord_the_window_took() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper_with(&[], RECT, &url, held_chords());
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.screen.motion(1500, 900);
    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    let keys = ["Control_L", "Shift_L", "h"];
    keys.iter().for_each(|k| rig.screen.key_event(k, true));
    std::thread::sleep(Duration::from_millis(100));
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(1800));
    keys.iter().rev().for_each(|k| rig.screen.key_event(k, false));
    assert_eq!(told(&mut rig), 0, "the repeats of a chord the window took were told as a press: {:?}", rig.helper().events);
    // pressed again after its release, it is a new press
    rig.screen.key("h", &["Control_L", "Shift_L"]);
    rig.helper().wait_event(|e| *e == Event::Chord(0), 5.0);
}

/// A chord the window took is let go in the moment the view is given the keys, at steps of ten microseconds after the X focus is on
/// the view: whichever of the helper's readings the release falls between, the chord's next press in the page is a new one and is
/// told, once, and the press the window took is not.
#[test]
fn a_chord_let_go_as_the_view_is_given_the_keys_is_told_at_its_next_press() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper_with(&[], RECT, &url, held_chords());
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    let inner = rig.screen.children(rig.screen.children(rig.xid)[0])[0];
    rig.screen.motion(1500, 900);
    let chords = |rig: &mut Rig| rig.helper().events.iter().filter(|e| matches!(e, Event::Chord(_))).count();
    for round in 0..90 {
        let step = round % 30;
        rig.tell(Tell::FocusParent);
        std::thread::sleep(Duration::from_millis(30));
        ["Control_L", "Shift_L", "h"].iter().for_each(|k| rig.screen.key_event(k, true));
        rig.tell(Tell::FocusView);
        let end = Instant::now() + Duration::from_secs(20);
        while rig.screen.focus() != inner {
            assert!(Instant::now() < end, "the view was not given the keys");
        }
        let given = Instant::now();
        while given.elapsed() < Duration::from_micros(10 * step) {}
        ["h", "Shift_L", "Control_L"].iter().for_each(|k| rig.screen.key_event(k, false));
        std::thread::sleep(Duration::from_millis(30));
        rig.screen.key("h", &["Control_L", "Shift_L"]);
        let end = Instant::now() + Duration::from_secs(5);
        while chords(&mut rig) <= round as usize {
            assert!(Instant::now() < end, "the chord pressed again was lost, let go {} us after the give", 10 * step);
            rig.helper().drain_for(0.01);
        }
    }
    assert_eq!(told(&mut rig), 90, "a chord the window took was told, or one was told twice");
}

/// A chord told from the page is held while a window manager puts the focus on the window for a moment, as at a click, and let go
/// there: the hold is over with the release the view did not see, and the next press of the chord is told.
#[test]
fn a_chord_let_go_while_the_keys_pass_through_the_window_is_told_at_its_next_press() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper_with(&[], RECT, &url, held_chords());
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.screen.motion(1500, 900);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(300));
    let keys = ["Control_L", "Shift_L", "h"];
    for round in 1..=2 {
        keys.iter().for_each(|k| rig.screen.key_event(k, true));
        assert_eq!(told(&mut rig), 2 * round - 1, "the chord pressed in the page was not told in round {round}");
        rig.screen.focus_on(rig.xid);
        std::thread::sleep(Duration::from_millis(100));
        keys.iter().rev().for_each(|k| rig.screen.key_event(k, false));
        rig.tell(Tell::FocusView);
        std::thread::sleep(Duration::from_millis(300));
        rig.screen.key("h", &["Control_L", "Shift_L"]);
        assert_eq!(told(&mut rig), 2 * round, "the chord pressed again was lost in round {round}");
    }
}

/// The four arrows, by the names of their keys, and Ctrl with each as the window's chords, in this order; Ctrl+Shift+Up after them.
const ARROWS: [(&str, Arrow); 4] = [("Up", Arrow::Up), ("Down", Arrow::Down), ("Left", Arrow::Left), ("Right", Arrow::Right)];

/// A page titled `title` whose view has the keys and takes those chords, and may leave some to its page by its title where `allowed`.
fn titled_page(title: &str, extra: &str, allowed: bool) -> Rig {
    let mut rig = Rig::start(None);
    let url = titled_url(&rig, title, extra);
    let chord = |shift, a| Chord { ctrl: true, alt: false, shift, super_: false, key: ChordKey::Arrow(a) };
    let chords = ARROWS.iter().map(|(_, a)| chord(false, *a)).chain([chord(true, Arrow::Up)]).collect();
    let [up, down, left, right] = ARROWS.map(|(_, a)| chord(false, a));
    let by_title = [("up", vec![up]), ("down", vec![down]), ("left", vec![left]), ("right", vec![right]),
        ("overview", vec![chord(true, Arrow::Up)]), ("queue", vec![up, down]), ("queue.page", vec![left])];
    let by_title = by_title.into_iter().filter(|_| allowed).map(|(name, chords)| (name.to_string(), chords)).collect();
    rig.open_helper_allowing(&[], RECT, &url, chords, (by_title, false));
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.screen.motion(1500, 900);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(300));
    rig
}

fn titled_url(rig: &Rig, title: &str, extra: &str) -> String {
    rig.page_url(&format!("/titled?t={}{extra}", title.replace(' ', "%20")))
}

/// The held page takes another title.
fn retitle(rig: &mut Rig, title: &str) {
    let n = rig.server.reports("titled").len();
    let page = titled_url(rig, "Projects", "");
    rig.tell(Tell::Navigate(format!("{page}#{}", title.replace(' ', "%20"))));
    wait_until("the page did not take its title", || rig.server.reports("titled").len() > n);
    std::thread::sleep(Duration::from_millis(300)); // the engine tells of it on another road than the page's report
}

/// How often the page has got Ctrl with `arrow`.
fn page_got(rig: &Rig, arrow: &str) -> usize {
    rig.server.reports("key").iter().filter(|k| **k == format!("CArrow{arrow}")).count()
}

/// Presses Ctrl with each arrow, once: those in `pages` reach the page and are not told, the others are told and do not reach it.
fn arrows_go(rig: &mut Rig, pages: &[&str], case: &str) {
    for (index, (name, _)) in ARROWS.iter().enumerate() {
        let (told, got) = (chords_told(rig).len(), page_got(rig, name));
        rig.screen.key(name, &["Control_L"]);
        if pages.contains(name) {
            wait_until(&format!("{case}: the page did not get {name}"), || page_got(rig, name) > got);
        }
        let new = chords_told(rig)[told..].to_vec();
        let want = if pages.contains(name) { (vec![], got + 1) } else { (vec![index], got) };
        assert_eq!((new, page_got(rig, name)), want, "{case}: Ctrl with {name}, told and got by the page");
    }
}

/// The chords of the names in a title are the page's while the title stands, and all are the window's again when it goes
/// back, when it names them in no form of the grammar, and when the page goes, for another or for none.
#[test]
fn a_page_gets_the_chords_its_title_names_while_the_title_stands() {
    let mut rig = titled_page("Projects", "", true);
    let all = ["Up", "Down", "Left", "Right"];
    arrows_go(&mut rig, &[], "a title that names none");
    for (title, pages) in [("Projects (arrows: up down right)", &["Up", "Down", "Right"][..]), ("Projects (arrows: up down left right)", &all), ("Projects (arrows: up, down)", &[]), ("Projects (arrows: right)", &["Right"]), ("Projects", &[]),
        ("Projects (keys: queue)", &["Up", "Down"]), ("Projects (keys: overview queue queue.page)", &["Up", "Down", "Left"]), ("Projects (keys: elsewhere)", &[])] {
        retitle(&mut rig, title);
        arrows_go(&mut rig, pages, title);
    }
    retitle(&mut rig, "Projects (arrows: up down left right)");
    let told = chords_told(&mut rig).len();
    rig.screen.key("Up", &["Control_L", "Shift_L"]);
    assert_eq!(chords_told(&mut rig)[told..], [4], "the form with Shift is the window's");
    retitle(&mut rig, "Projects (keys: overview)");
    let told = chords_told(&mut rig).len();
    rig.screen.key("Up", &["Control_L", "Shift_L"]);
    assert_eq!(chords_told(&mut rig).len(), told, "a scope's chord with Shift is the page's while the scope holds");

    // another page of the same title, one with none, and the empty page
    let named = titled_url(&rig, "Projects (arrows: up down left right)", "&again");
    for (url, pages) in [(named.clone(), &all[..]), (rig.page_url("/page"), &[]), (named, &all), ("about:blank".to_string(), &[])] {
        rig.tell(Tell::Navigate(url.clone()));
        std::thread::sleep(Duration::from_millis(1000));
        arrows_go(&mut rig, pages, &url);
    }
}

/// A view that is not allowed it keeps all four from its page, whatever the title says.
#[test]
fn a_title_leaves_nothing_to_a_page_that_is_not_allowed_it() {
    let mut rig = titled_page("Projects (arrows: up down left right)", "", false);
    arrows_go(&mut rig, &[], "a page not allowed it");
    retitle(&mut rig, "Projects (arrows: up)");
    arrows_go(&mut rig, &[], "a page not allowed it, titled again");
}

/// A held arrow stays with the one that got its press, whatever the title says meanwhile, and the next press goes by the title.
#[test]
fn a_held_arrow_stays_with_the_one_that_got_its_press() {
    let hold = |rig: &Rig, down: bool| {
        let keys = if down { ["Control_L", "Up"] } else { ["Up", "Control_L"] };
        keys.iter().for_each(|k| rig.screen.key_event(k, down));
    };
    let mut rig = titled_page("Projects (arrows: up)", "", true);
    // the page's: its repeats go on after the title went back, and nothing is told
    hold(&rig, true);
    wait_until("the page did not get the press", || page_got(&rig, "Up") > 0);
    retitle(&mut rig, "Projects");
    let got = page_got(&rig, "Up");
    std::thread::sleep(Duration::from_millis(1500));
    hold(&rig, false);
    assert!(chords_told(&mut rig).is_empty(), "the repeats of the page's press were told");
    assert!(page_got(&rig, "Up") > got + 5, "the page lost the repeats of its press");
    // the window's: told once, and its repeats do not reach the page the title then names it for
    let got = page_got(&rig, "Up");
    hold(&rig, true);
    assert_eq!(chords_told(&mut rig), [0], "the press after the title went back is the window's");
    retitle(&mut rig, "Projects (arrows: up)");
    std::thread::sleep(Duration::from_millis(1500));
    hold(&rig, false);
    assert_eq!((chords_told(&mut rig), page_got(&rig, "Up")), (vec![0], got), "the repeats of the window's press");
    // pressed at the window and held as the page is given the keys: not the page's either
    rig.tell(Tell::FocusParent);
    std::thread::sleep(Duration::from_millis(150));
    hold(&rig, true);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(1500));
    hold(&rig, false);
    assert_eq!((chords_told(&mut rig), page_got(&rig, "Up")), (vec![0], got), "the repeats of a press the window got");
    rig.screen.key("Up", &["Control_L"]);
    wait_until("the page did not get the next press", || page_got(&rig, "Up") == got + 1);
}

/// A page that answers an arrow by naming it no more gets that press alone: the window is not told of it, and has the next.
#[test]
fn an_arrow_that_ends_its_own_name_is_the_pages_once() {
    let mut rig = titled_page("Projects (arrows: left right)", "&drop", true);
    rig.screen.key("Left", &["Control_L"]);
    rig.server.wait_report("titled", |t| t == "Projects", 10.0);
    assert_eq!((chords_told(&mut rig), page_got(&rig, "Left")), (vec![], 1), "the press that closed the page's own");
    arrows_go(&mut rig, &[], "after it");
}

/// An Escape its title leaves to the page is the page's once for each title, however long it is held: its repeats reach neither the page nor
/// the window, and the next press under the same title is the window's. One held over a menu is the menu's alone, and leaves the page its own.
#[test]
fn a_held_escape_left_to_the_page_is_the_pages_once() {
    let mut rig = Rig::start(None);
    let (paged, alone) = ("Projects (keys: queue queue.page)", "Projects (keys: queue)");
    let url = titled_url(&rig, paged, "");
    rig.open_helper_allowing(&[], RECT, &url, vec![ESCAPE], (escape_by_title(), false));
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(300));
    let got = |rig: &Rig, key: &str| rig.server.reports("key").iter().filter(|k| *k == key).count();
    // into the X server's repeats: the page keeps its title, or shuts what it had and has another
    for (n, (shuts, letter)) in [(false, "x"), (true, "y")].into_iter().enumerate() {
        let before = got(&rig, "Escape");
        rig.screen.key_event("Escape", true);
        wait_until("the page did not get the press", || got(&rig, "Escape") > before);
        if shuts {
            retitle(&mut rig, alone);
        }
        std::thread::sleep(Duration::from_millis(1500));
        rig.screen.key_event("Escape", false);
        assert_eq!((chords_told(&mut rig), got(&rig, "Escape")), (vec![0; n], before + 1), "a held Escape, the page shuts something at it: {shuts}");
        rig.screen.key(letter, &[]);
        wait_until("the page did not get the next key", || got(&rig, letter) == 1);
        rig.screen.key("Escape", &[]);
        assert_eq!((chords_told(&mut rig), got(&rig, "Escape")), (vec![0; n + 1], before + 1), "the next press is the window's, the page shuts something: {shuts}");
        retitle(&mut rig, alone);
        retitle(&mut rig, paged);
    }
    Opened::Menu.open(&rig);
    rig.screen.key_event("Escape", true);
    wait_until("Escape did not close the menu", || !rig.screen.popup_shows());
    std::thread::sleep(Duration::from_millis(1500));
    rig.screen.key_event("Escape", false);
    assert_eq!((chords_told(&mut rig), got(&rig, "Escape")), (vec![0, 0], 2), "an Escape held over a menu");
    rig.screen.key("Escape", &[]);
    assert_eq!((chords_told(&mut rig), got(&rig, "Escape")), (vec![0, 0], 3), "the press after it");
}

/// A page around another one's frame: the frame has the keys after a press in it, and the view takes Escape, which the title may name.
fn page_around_a_frame(title: &str) -> Rig {
    let mut rig = Rig::start(None);
    let escape = Chord { ctrl: false, alt: false, shift: false, super_: false, key: ChordKey::Escape };
    let url = rig.page_url(&format!("/around?t={}", title.replace(' ', "%20")));
    rig.open_helper_allowing(&[], RECT, &url, vec![escape], (vec![("back".into(), vec![escape])], true));
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.screen.click(400, 300);
    rig.server.wait_report("inside", |_| true, 10.0);
    rig.screen.key("a", &[]);
    rig.server.wait_report("key", |k| k == "a", 10.0);
    rig
}

/// Where the window has a named chord told, no frame of the page gets it, whatever the title says, and the title decides only what the
/// window is told.
#[test]
fn a_named_chord_is_told_as_named_and_reaches_no_frame() {
    for (title, told) in [("Around (keys: back)", Event::Named(0)), ("Around", Event::Chord(0))] {
        let mut rig = page_around_a_frame(title);
        rig.screen.key("Escape", &[]);
        rig.helper().wait_event(|e| *e == told, 5.0);
        rig.screen.key("b", &[]);
        rig.server.wait_report("key", |k| k == "b", 10.0);
        assert_eq!(rig.server.reports("key"), ["a", "b"], "{title}: what the frame got");
        rig.helper().drain_for(0.3);
        let chords = rig.helper().events.iter().filter(|e| matches!(e, Event::Chord(_) | Event::Named(_))).count();
        assert_eq!(chords, 1, "{title}: {:?}", rig.helper().events);
    }
}

/// A page answers the window's ask, saying whether it holds a frame, and one whose script does not end does not answer; the window's chord
/// is told from it all the same.
#[test]
fn a_page_whose_script_does_not_end_does_not_answer() {
    let mut rig = page_around_a_frame("Around");
    let answers = |rig: &mut Rig| {
        let had = rig.helper().events.len();
        rig.tell(Tell::Ask);
        rig.helper().drain_for(2.0);
        rig.helper().events[had..].iter().filter_map(|e| if let Event::Answered { framed } = e { Some(*framed) } else { None }).collect::<Vec<_>>()
    };
    assert_eq!(answers(&mut rig), [true]);
    let page = rig.page_url("/page");
    rig.tell(Tell::Navigate(page));
    std::thread::sleep(Duration::from_millis(1000));
    assert_eq!(answers(&mut rig), [false]);
    let url = rig.page_url("/around?t=Around");
    rig.tell(Tell::Navigate(url));
    std::thread::sleep(Duration::from_millis(1000));
    let url = rig.page_url("/around?t=Around#loop");
    rig.tell(Tell::Navigate(url));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(answers(&mut rig), [false; 0]);
    rig.screen.key("Escape", &[]);
    rig.helper().wait_event(|e| *e == Event::Chord(0), 5.0);
}

/// The two things a page or a person opens that hold the keyboard until they close.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opened {
    /// A select box's list, by a click on the box.
    List,
    /// A right click's menu.
    Menu,
}

impl Opened {
    fn open(self, rig: &Rig) {
        match self {
            Opened::List => rig.screen.click(170, 50),
            Opened::Menu => rig.screen.click_with(3, 400, 300),
        }
        wait_until(&format!("the {self:?} did not open"), || rig.screen.popup_shows());
        std::thread::sleep(Duration::from_millis(300)); // it takes the keyboard as it shows
    }
}

/// A rig on a page with a select box and a date's, whose view has the keys and takes Ctrl+H, Escape, F1 and Ctrl+Left, as the
/// preview pane's does.
fn page_with_lists() -> Rig {
    page_with_lists_at("/lists")
}

fn page_with_lists_at(path: &str) -> Rig {
    let mut rig = Rig::start(None);
    let url = rig.page_url(path);
    let chord = |ctrl, key| Chord { ctrl, alt: false, shift: false, super_: false, key };
    rig.open_helper_with(&[], RECT, &url, vec![chord(true, ChordKey::Char('h')), chord(false, ChordKey::Escape), chord(false, ChordKey::Function(1)), chord(true, ChordKey::Arrow(Arrow::Left))]);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    rig.wait_page(RECT);
    rig.tell(Tell::FocusView);
    std::thread::sleep(Duration::from_millis(300));
    rig
}

/// The chords told so far, by their index, after what is still arriving.
fn chords_told(rig: &mut Rig) -> Vec<usize> {
    rig.helper().drain_for(0.4);
    rig.helper().events.iter().filter_map(|e| if let Event::Chord(i) = e { Some(*i) } else { None }).collect()
}

/// A chord of the window's pressed while a select box's list or a right click's menu is open closes it and is told, once, held or
/// let go at once, and the page has the keys as before; and the window that hides the page at the chord gets the next key.
#[test]
fn a_window_chord_closes_a_pages_list_or_menu_and_is_told_once() {
    let mut rig = page_with_lists();
    let mut want = Vec::new();
    for opened in [Opened::List, Opened::Menu, Opened::List, Opened::Menu] {
        for held in [false, true] {
            opened.open(&rig);
            for (name, down) in [("Control_L", true), ("h", true)] {
                rig.screen.key_event(name, down);
            }
            if held {
                std::thread::sleep(Duration::from_millis(1200)); // into the X server's repeats
            }
            for name in ["h", "Control_L"] {
                rig.screen.key_event(name, false);
            }
            want.push(0);
            assert_eq!(chords_told(&mut rig), want, "{opened:?}, held: {held}");
            wait_until(&format!("the {opened:?} stayed open"), || !rig.screen.popup_shows());
            // with nothing open the same chord is told again, and a letter is the page's
            rig.screen.key("h", &["Control_L"]);
            want.push(0);
            assert_eq!(chords_told(&mut rig), want, "the chord after the {opened:?} closed, held: {held}");
        }
        let typed = rig.server.reports("key").iter().filter(|k| *k == "z").count();
        rig.screen.key("z", &[]);
        wait_until("the page did not get a letter after its list closed", || rig.server.reports("key").iter().filter(|k| *k == "z").count() == typed + 1);
        // the other chords the list has no use for: one with no Ctrl, and an arrow with it
        for (name, mods, index) in [("F1", vec![], 2), ("Left", vec!["Control_L"], 3)] {
            opened.open(&rig);
            rig.screen.key(name, &mods);
            want.push(index);
            assert_eq!(chords_told(&mut rig), want, "{name} with the {opened:?} open");
        }
        // the window's answer to a chord that hides the page
        opened.open(&rig);
        rig.screen.key("h", &["Control_L"]);
        want.push(0);
        assert_eq!(chords_told(&mut rig), want);
        rig.tell(Tell::FocusParent);
        rig.tell(Tell::Hide);
        std::thread::sleep(Duration::from_millis(300));
        host_keys(&mut rig);
        rig.screen.key("y", &[]);
        assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key after the page was hidden from its {opened:?}");
        rig.tell(Tell::Show);
        rig.tell(Tell::FocusView);
        rig.wait_page(RECT);
        std::thread::sleep(Duration::from_millis(300));
    }
    assert!(!rig.server.reports("key").iter().any(|k| k == "Ch"), "the page saw a chord's key");
}

/// A list and a menu open from the keyboard too, where WebKit tells of no event that opened them, and a chord closes them the same way.
#[test]
fn a_pages_list_or_menu_opens_from_the_keyboard() {
    let mut rig = page_with_lists();
    rig.screen.key("Tab", &[]);
    let mut want = Vec::new();
    for (key, mods) in [("space", vec![]), ("F10", vec!["Shift_L"]), ("Menu", vec![])] {
        rig.screen.key(key, &mods);
        wait_until(&format!("{key} opened nothing"), || rig.screen.popup_shows());
        std::thread::sleep(Duration::from_millis(300));
        rig.screen.key("h", &["Control_L"]);
        want.push(0);
        assert_eq!(chords_told(&mut rig), want, "the chord over what {key} opened");
        wait_until(&format!("what {key} opened stayed"), || !rig.screen.popup_shows());
    }
}

/// The keys a list or a menu has a use for stay its own, those that are chords of the window too among them: the arrows and Enter
/// pick an item, a letter goes to it, and Escape closes it and is not told.
#[test]
fn a_pages_list_or_menu_keeps_its_own_keys() {
    let mut rig = page_with_lists();
    Opened::List.open(&rig);
    rig.screen.key("Down", &[]);
    rig.screen.key("Down", &[]);
    rig.screen.key("Return", &[]);
    rig.server.wait_report("picked", |v| v == "three", 10.0);
    wait_until("the list stayed open after Enter", || !rig.screen.popup_shows());
    Opened::List.open(&rig);
    rig.screen.key("f", &[]);
    rig.screen.key("Return", &[]);
    rig.server.wait_report("picked", |v| v == "four", 10.0);
    for opened in [Opened::List, Opened::Menu] {
        opened.open(&rig);
        rig.screen.key("Down", &[]);
        std::thread::sleep(Duration::from_millis(200));
        assert!(rig.screen.popup_shows(), "an arrow closed the {opened:?}");
        rig.screen.key("Escape", &[]);
        wait_until(&format!("Escape did not close the {opened:?}"), || !rig.screen.popup_shows());
        assert!(chords_told(&mut rig).is_empty(), "the window was told a key of the {opened:?}");
    }
    assert!(rig.server.reports("key").is_empty(), "the page saw a key of its list: {:?}", rig.server.reports("key"));
    // with nothing open Escape is the window's, as before
    rig.screen.key("Escape", &[]);
    assert_eq!(chords_told(&mut rig), [1]);
}

/// A chord held as a list or a menu opens and let go in it, where its release goes, is over: the next press of it is told, with the
/// list or the menu still open and after it closed.
#[test]
fn a_chord_let_go_in_a_pages_list_or_menu_is_told_at_its_next_press() {
    let mut rig = page_with_lists();
    let mut want = Vec::new();
    for opened in [Opened::List, Opened::Menu] {
        ["Control_L", "h"].iter().for_each(|k| rig.screen.key_event(k, true));
        want.push(0);
        assert_eq!(chords_told(&mut rig), want, "the chord before the {opened:?}");
        rig.screen.key_event("Control_L", false);
        opened.open(&rig);
        rig.screen.key_event("h", false);
        rig.screen.key("h", &["Control_L"]);
        want.push(0);
        assert_eq!(chords_told(&mut rig), want, "the chord with the {opened:?} open");
        wait_until(&format!("the chord did not close the {opened:?}"), || !rig.screen.popup_shows());
        rig.screen.key("h", &["Control_L"]);
        want.push(0);
        assert_eq!(chords_told(&mut rig), want, "the chord after the {opened:?}");
    }
}

/// A key held belongs to whoever took its press: Escape held until long after it closed a list, a menu or a calendar is not told to the
/// window, whose chord it is with nothing open, until it is pressed again.
#[test]
fn an_escape_held_over_a_pages_list_is_not_the_windows() {
    let mut rig = page_with_lists();
    let mut want = Vec::new();
    for opened in [Some(Opened::List), Some(Opened::Menu), None] {
        match opened {
            Some(opened) => opened.open(&rig),
            None => {
                rig.screen.click(400, 50);
                wait_until("no calendar was drawn", || calendar_shows(&rig));
            }
        }
        rig.screen.key_event("Escape", true);
        wait_until("Escape closed nothing", || !rig.screen.popup_shows() && !calendar_shows(&rig));
        std::thread::sleep(Duration::from_millis(1500)); // into the X server's repeats
        assert_eq!(chords_told(&mut rig), want, "a held Escape was told, {opened:?}");
        rig.screen.key_event("Escape", false);
        rig.screen.key("Escape", &[]);
        want.push(1);
        assert_eq!(chords_told(&mut rig), want, "the next Escape, {opened:?}");
    }
}

/// A list, a menu or a calendar that a busy page opens only after the window hid the page or took the keys does not stand: the window
/// has the next key, and the page shown again has it, with nothing open over it, and opens it at the next press.
#[test]
fn a_list_a_busy_page_opens_late_does_not_take_the_keyboard() {
    let mut rig = page_with_lists_at("/lists?busy");
    let presses = [(1, 170, 50), (3, 400, 300), (1, 400, 50)];
    let commands = [vec![Tell::FocusParent, Tell::Hide], vec![Tell::Hide], vec![Tell::FocusParent]];
    let mut clicks = 0;
    for ((button, x, y), taken) in presses.into_iter().flat_map(|p| commands.iter().map(move |c| (p, c))) {
        let what = format!("button {button} at {x}, {y}, then {taken:?}");
        rig.server.answer_held(false);
        rig.screen.click_with(button, x, y);
        clicks += 1;
        wait_until("the page was not busy", || rig.server.requests().iter().filter(|r| r.path.starts_with("/held")).count() == clicks);
        taken.iter().for_each(|c| rig.tell(c.clone()));
        wait_until("the window did not take the keys", || rig.screen.focus() == rig.xid);
        host_keys(&mut rig);
        rig.server.answer_held(true);
        wait_until("the page stayed busy", || rig.server.reports("answered").len() == clicks);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!rig.screen.popup_shows(), "something stands open: {what}");
        rig.screen.key("y", &[]);
        assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key: {what}");
        rig.tell(Tell::Show);
        rig.tell(Tell::FocusView);
        rig.wait_page(RECT);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!calendar_shows(&rig), "a calendar stands over the page shown again: {what}");
        let typed = rig.server.reports("key").len();
        rig.screen.key("z", &[]);
        wait_until(&format!("the page shown again did not get a key: {what}"), || rig.server.reports("key").len() == typed + 1);
        // the same press again, with none elsewhere on the page between
        rig.screen.click_with(button, x, y);
        clicks += 1;
        wait_until(&format!("the same press opened nothing: {what}"), || rig.screen.popup_shows() || calendar_shows(&rig));
        std::thread::sleep(Duration::from_millis(300));
        rig.screen.key("Escape", &[]);
        wait_until(&format!("Escape did not close it: {what}"), || !rig.screen.popup_shows() && !calendar_shows(&rig));
    }
}

/// Reads a corner of the page, over which nothing opens, until told to stop: the times at which it was not the page's color.
fn black_at(display: String, x: i32, y: i32) -> Poller {
    let stop = Arc::new(AtomicBool::new(false));
    let quit = stop.clone();
    let handle = std::thread::spawn(move || {
        let (screen, begun, mut bad) = (Screen::open(&display), Instant::now(), Vec::new());
        while !quit.load(Ordering::SeqCst) {
            if screen.shot(x, y, 20, 20).count(PAGE) != 400 {
                bad.push(format!("+{} ms", begun.elapsed().as_millis()));
            }
        }
        bad
    });
    Poller { stop, handle: Some(handle) }
}

/// What the page shows under its date's box is the page alone, or something over it: the calendar.
fn calendar_shows(rig: &Rig) -> bool {
    rig.screen.shot(460, 110, 100, 130).count(PAGE) < 6500
}

/// A date is entered in a page's date box, whose calendar GTK draws inside the page's toplevel: a click opens it under the box, a day
/// clicked in it is the date, Escape closes it, and what is typed then is the date too. No key is lost after it.
#[test]
fn a_date_is_entered_in_a_dates_calendar_or_typed_after_it_closes() {
    let mut rig = page_with_lists();
    assert!(!calendar_shows(&rig));
    for typed in ["2026-01-27", "2026-01-23"] {
        let picked = rig.server.reports("picked").len();
        let poller = black_at(rig.xvfb.name.clone(), 700, 450);
        rig.screen.click(400, 50);
        wait_until("no calendar was drawn under the date's box", || calendar_shows(&rig));
        rig.screen.click(510, 190);
        wait_until("a click on a day entered no date", || rig.server.reports("picked").len() > picked);
        rig.screen.key("Escape", &[]);
        wait_until("the calendar stayed on the screen after Escape", || !calendar_shows(&rig));
        std::thread::sleep(Duration::from_millis(100));
        let bad = poller.finish();
        assert!(bad.is_empty(), "black as the calendar opened, took a click or closed: {bad:?}");
        typed[8..].chars().for_each(|digit| rig.screen.key(&digit.to_string(), &[]));
        rig.server.wait_report("picked", |v| v == typed, 10.0);
    }
    assert!(chords_told(&mut rig).is_empty(), "the window was told a key of the calendar's");
    rig.screen.key("h", &["Control_L"]);
    assert_eq!(chords_told(&mut rig), [0]);
    rig.tell(Tell::FocusParent);
    rig.tell(Tell::Hide);
    std::thread::sleep(Duration::from_millis(300));
    host_keys(&mut rig);
    rig.screen.key("y", &[]);
    assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key after a date was entered");
}

/// A text box opens no emoji chooser, which would stay on the screen after it closed: GTK's two keys for it open nothing, and a right
/// click's menu has no item for it between Select All and the submenu after it (Paste is an item to pick where something was copied, so
/// the item was the second or the third). What is typed then is the page's.
#[test]
fn a_text_box_opens_no_emoji_chooser() {
    let mut rig = page_with_lists();
    let around = |rig: &Rig| rig.screen.shot(320, 100, 460, 290).count(PAGE);
    assert_eq!(around(&rig), 460 * 290);
    rig.screen.click(100, 417);
    for (what, key) in [("Ctrl+.", Some("period")), ("Ctrl+;", Some("semicolon")), ("the menu's second item", None), ("the menu's third item", None)] {
        if let Some(key) = key {
            rig.screen.key(key, &["Control_L"]);
        } else {
            rig.screen.click_with(3, 100, 417);
            wait_until("no menu opened", || rig.screen.popup_shows());
            std::thread::sleep(Duration::from_millis(300));
            for _ in 0..if what.contains("second") { 2 } else { 3 } {
                rig.screen.key("Down", &[]);
            }
            rig.screen.key("Return", &[]);
        }
        std::thread::sleep(Duration::from_millis(1000));
        // the submenu, and its menu
        for _ in 0..2 {
            if rig.screen.popup_shows() {
                rig.screen.key("Escape", &[]);
                std::thread::sleep(Duration::from_millis(300));
            }
        }
        assert_eq!(around(&rig), 460 * 290, "{what} opened something over the page");
        let typed = rig.server.reports("key").iter().filter(|k| *k == "z").count();
        rig.screen.key("z", &[]);
        wait_until(&format!("the page did not get a letter after {what}"), || rig.server.reports("key").iter().filter(|k| *k == "z").count() == typed + 1);
    }
    assert!(chords_told(&mut rig).is_empty());
}

/// The words over a box a form needs filled in are drawn, as the calendar is: they are the same kind of thing of GTK's.
#[test]
fn a_form_says_which_box_is_to_be_filled_in() {
    let rig = page_with_lists();
    let page = |rig: &Rig| rig.screen.shot(20, 340, 300, 55).count(PAGE);
    assert_eq!(page(&rig), 300 * 55);
    rig.screen.click(270, 417);
    wait_until("no words were drawn over the box", || page(&rig) < 300 * 55 - 1000);
}

/// A date's calendar has every key too: a chord of the window's closes it and is told once, one with an arrow too, which enters no
/// date; the arrows alone, Space and Escape are its own. That it is closed is told by Escape, which is the window's then.
#[test]
fn a_window_chord_closes_a_dates_calendar_which_keeps_its_own_keys() {
    let mut rig = page_with_lists();
    let mut want = Vec::new();
    let open = |rig: &Rig| {
        rig.screen.click(400, 50);
        std::thread::sleep(Duration::from_millis(600));
    };
    for (key, index) in [("h", 0), ("Left", 3), ("h", 0)] {
        open(&rig);
        rig.screen.key(key, &["Control_L"]);
        std::thread::sleep(Duration::from_millis(400));
        rig.screen.key("Escape", &[]);
        want.extend([index, 1]);
        assert_eq!(chords_told(&mut rig), want, "a chord, and Escape after it, with a calendar open");
    }
    open(&rig);
    let picked = rig.server.reports("picked").len();
    assert_eq!(picked, 0, "a chord entered a date");
    rig.screen.key("Right", &[]);
    rig.screen.key("space", &[]);
    wait_until("the calendar picked no day", || rig.server.reports("picked").len() > picked);
    rig.screen.key("Escape", &[]);
    assert_eq!(chords_told(&mut rig), want, "the window was told a key of the calendar's");
    std::thread::sleep(Duration::from_millis(400));
    rig.screen.key("Escape", &[]);
    want.push(1);
    assert_eq!(chords_told(&mut rig), want, "the calendar stayed open after its Escape");
}

/// A page hidden by the window while its list or menu is open leaves nothing open and no hold on the keyboard, whichever of its two
/// commands the window sends.
#[test]
fn a_page_hidden_with_its_list_open_lets_go_of_the_keyboard() {
    let mut rig = page_with_lists();
    let commands = [vec![Tell::FocusParent, Tell::Hide], vec![Tell::Hide], vec![Tell::FocusParent]];
    for (opened, taken) in [Opened::List, Opened::Menu].into_iter().flat_map(|o| commands.iter().map(move |c| (o, c))) {
        opened.open(&rig);
        taken.iter().for_each(|c| rig.tell(c.clone()));
        wait_until(&format!("the {opened:?} stayed open over a hidden page"), || !rig.screen.popup_shows());
        std::thread::sleep(Duration::from_millis(300));
        host_keys(&mut rig);
        rig.screen.key("y", &[]);
        assert_eq!(host_keys(&mut rig).len(), 1, "the window did not get a key after the page was hidden with its {opened:?} open");
        rig.tell(Tell::Show);
        rig.tell(Tell::FocusView);
        rig.wait_page(RECT);
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// A navigation off the granted origin, a new window and a download are refused and told to the window with their
/// addresses when a person started them; none of them reaches the network, and none replaces the page.
#[test]
fn helper_sends_other_origins_outside() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    let port = rig.server.port;

    // another origin that the proxy would let through: the same address, another port, by a link clicked
    let second = Server::start();
    rig.tell(Tell::Navigate(rig.page_url(&format!("/link?to=http://127.0.0.1:{}/elsewhere", second.port))));
    std::thread::sleep(Duration::from_secs(1));
    rig.screen.click(200, 200);
    let left = format!("http://127.0.0.1:{}/elsewhere", second.port);
    rig.helper().wait_event(|e| *e == Event::Outside(left.clone()), 20.0);

    // a link that opens a window, clicked as a person would (a page cannot open one unasked)
    rig.tell(Tell::Navigate(rig.page_url("/popup")));
    std::thread::sleep(Duration::from_secs(1));
    rig.screen.click(200, 200);
    let popped = format!("http://127.0.0.1:{port}/elsewhere");
    rig.helper().wait_event(|e| *e == Event::Outside(popped.clone()), 20.0);

    rig.tell(Tell::Navigate(rig.page_url("/get")));
    let download = format!("http://127.0.0.1:{port}/download");
    rig.helper().wait_event(|e| *e == Event::Outside(download.clone()), 20.0);

    std::thread::sleep(Duration::from_millis(500));
    assert!(second.requests().is_empty(), "the refused navigation reached the network: {:?}", second.requests());
    assert!(!rig.server.saw("/elsewhere"), "the refused window reached the network");

    // a navigation the window asks for moves the origin: the second server's page loads, and is not sent outside
    let other = format!("http://127.0.0.1:{}/other", second.port);
    rig.tell(Tell::Navigate(other.clone()));
    let end = Instant::now() + Duration::from_secs(20);
    while !second.saw("/other") {
        assert!(Instant::now() < end, "the window's own navigation to {other} was refused: {:?}", rig.helper().events);
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!rig.helper().events.contains(&Event::Outside(other)));
}

/// Only an http or https address is told outside: a link to one is told, and a link a person clicks to a `data` or
/// `mailto` address is refused and told to no one (the click is shown to reach the page by the first link).
#[test]
fn helper_tells_only_web_addresses_outside() {
    // a view of its own for each address: a click after a refusal does not always reach the page again
    for other in ["data:text/plain,hello", "mailto:someone@example.org"] {
        let mut rig = Rig::start(None);
        let url = rig.page_url("/page");
        rig.open_helper(&url);
        rig.tell(Tell::Show);
        loaded(&mut rig);
        let second = Server::start();
        let web = format!("http://127.0.0.1:{}/elsewhere", second.port);
        // the click reaches the page: a link to another http origin is told
        rig.tell(Tell::Navigate(rig.page_url(&format!("/link?to={web}"))));
        std::thread::sleep(Duration::from_secs(1));
        rig.screen.click(200, 200);
        rig.helper().wait_event(|e| *e == Event::Outside(web.clone()), 20.0);
        // a click is also told as the keys taken, which is not what is counted here
        let told = rig.helper().events.iter().filter(|e| **e != Event::TookKeys).count();
        rig.tell(Tell::Navigate(rig.page_url(&format!("/link?to={other}"))));
        std::thread::sleep(Duration::from_secs(1));
        rig.screen.click(200, 200);
        rig.helper().drain_for(2.0);
        let events = rig.helper().events.clone();
        assert_eq!(events.iter().filter(|e| **e != Event::TookKeys).count(), told, "{other} was told outside: {events:?}");
    }
}

/// What no person started is refused and told to no one: a page's frames (its own blank and `srcdoc` frames load, as does
/// one of its own origin; a frame of another origin and a `data` frame do not), a script that sets the address, and a
/// redirect to another origin. Nothing of it reaches the network.
#[test]
fn helper_refuses_what_no_person_started_and_says_nothing() {
    let mut rig = Rig::start(None);
    let second = Server::start();
    let url = rig.page_url(&format!("/frames?to=http://127.0.0.1:{}/in-frame", second.port));
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.server.wait_report("frames", |v| v == "loaded", 20.0);
    rig.server.wait_report("srcdoc", |v| v == "1", 20.0);
    assert!(rig.server.saw("/framed"), "the page's own frame never loaded");
    rig.tell(Tell::Navigate(rig.page_url(&format!("/leave?to=http://127.0.0.1:{}/scripted", second.port))));
    rig.helper().drain_for(2.0);
    rig.tell(Tell::Navigate(rig.page_url(&format!("/redirect?to=http://127.0.0.1:{}/redirected", second.port))));
    std::thread::sleep(Duration::from_secs(2));
    rig.helper().drain_for(0.5);
    let events = rig.helper().events.clone();
    assert!(!events.iter().any(|e| matches!(e, Event::Outside(_) | Event::Gone(_))), "a refusal nobody started was told: {events:?}");
    assert!(second.requests().is_empty(), "a refusal reached the network: {:?}", second.requests());
}

/// The end of the page is told once and the helper ends, so the window builds another: the page closes its window, the
/// web process is killed, or the page does not load.
#[test]
fn helper_says_gone_when_the_page_ends() {
    // the page closes its window
    let mut rig = Rig::start(None);
    let url = rig.page_url("/close");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    rig.helper().wait_event(|e| matches!(e, Event::Gone(_)), 20.0);
    assert!(rig.helper().end_by_eof(5.0));

    // the web process is killed
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.tell(Tell::Show);
    loaded(&mut rig);
    let me = rig.helper().child.id();
    let stat = |pid: &str| std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let kids: Vec<String> = std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|pid| pid.chars().all(|c| c.is_ascii_digit()))
        .filter(|pid| stat(pid).rsplit(") ").next().and_then(|s| s.split(' ').nth(1).map(|p| p == me.to_string())).unwrap_or(false))
        .filter(|pid| std::fs::read_to_string(format!("/proc/{pid}/cmdline")).unwrap_or_default().contains("WebKitWebProcess"))
        .collect();
    assert_eq!(kids.len(), 1, "the helper's web process: {kids:?}");
    Command::new("kill").args(["-9", &kids[0]]).spawn().unwrap().wait().unwrap();
    rig.helper().wait_event(|e| matches!(e, Event::Gone(_)), 20.0);

    // nothing listens at the address
    let mut rig = Rig::start(None);
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    rig.open_helper(&format!("http://127.0.0.1:{port}/page"));
    rig.tell(Tell::Show);
    rig.helper().wait_event(|e| matches!(e, Event::Gone(_)), 20.0);
}

/// Every session of an account on one computer can put its accessibility bus at one address, so a second session's bus answers
/// there for the first one's, with an id that is not the one in the address: the page comes up all the same. The test's
/// session bus stands for the second session's.
#[test]
fn a_page_comes_up_where_another_sessions_bus_answers_at_the_accessibility_address() {
    let bus = std::env::var("DBUS_SESSION_BUS_ADDRESS").expect("a session bus");
    let told = format!("{},guid={}", bus.split(",guid=").next().unwrap(), "0".repeat(32));
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper_with(&[("AT_SPI_BUS_ADDRESS", &told)], RECT, &url, vec![]);
    rig.tell(Tell::Show);
    let end = Instant::now() + Duration::from_secs(30);
    while rig.server.reports("chan").is_empty() {
        let ended = rig.helper().child.try_wait().unwrap();
        assert!(ended.is_none(), "the helper ended before its page reported: {ended:?}");
        assert!(Instant::now() < end, "the page never reported");
        std::thread::sleep(Duration::from_millis(20));
    }
    rig.wait_page(RECT);
}

/// A line the helper cannot read is said by where it went wrong, never by its text, which can hold a grant's address.
#[test]
fn helper_logs_no_address_of_a_line_it_cannot_read() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    rig.helper().send(r#"{"Zoom":"http://127.0.0.1:1236/n1-grant-token/home.html"}"#);
    std::thread::sleep(Duration::from_millis(800));
    let said = rig.helper().stderr.lock().unwrap().clone();
    assert!(said.contains("cannot read") && said.contains("column"), "the helper said nothing of the line: {said:?}");
    assert!(!said.contains("grant-token") && !said.contains("1236"), "the helper logged the line's text: {said:?}");
}

/// The page lays out at the rectangle's width over the window's scale, at each Xft.dpi, and with a GDK scale in the
/// environment the window started the helper in.
#[test]
fn helper_zoom_follows_the_window_scale() {
    let width = |report: &str| report.split('x').next().and_then(|w| w.parse::<f64>().ok()).unwrap_or(0.0);
    for (dpi, env) in [(96, vec![]), (144, vec![]), (192, vec![]), (96, vec![("GDK_SCALE", "2")]), (96, vec![("GDK_DPI_SCALE", "2")])] {
        let mut rig = Rig::start(Some(&format!("Xft.dpi: {dpi}\n")));
        let scale = rig.scale;
        let url = rig.page_url("/page");
        rig.open_helper_with(&env, RECT, &url, vec![]);
        rig.tell(Tell::Show);
        rig.tell(Tell::Zoom(scale));
        let want = (RECT.width as f64 / scale).floor();
        rig.server.wait_report("size", |s| (width(s) - want).abs() <= 1.0, 20.0);
        rig.wait_page(RECT);
        // the rectangle on the screen is the same, and the 8 CSS pixel square is 8 times the scale across
        let (w, h) = (RECT.width, RECT.height);
        let shot = rig.screen.shot(0, 0, w + 1, h + 1);
        assert_eq!((shot.at(0, 0), shot.at(w - 1, h - 1), shot.at(w, 0), shot.at(w, h)), (RED, BLUE, FRAME_A, FRAME_A), "Xft.dpi {dpi} {env:?}");
        let red = (0..40u32).take_while(|k| shot.at(*k, 0) == RED).count();
        assert_eq!(red as f64, 8.0 * scale, "Xft.dpi {dpi} {env:?}: the red square's width on the screen");
    }
}

/// The page has no way to the host: no `window.ipc`, no `window.webkit`, no `window.chrome`, and nothing it stores outlives
/// the helper.
#[test]
fn view_has_no_host_channel() {
    let mut rig = Rig::start(None);
    let url = rig.page_url("/page");
    rig.open_helper(&url);
    assert_eq!(rig.server.wait_report("chan", |_| true, 20.0), "undefined|undefined|undefined");
    rig.server.wait_report("store", |s| s == "null|", 20.0);
    std::thread::sleep(Duration::from_millis(500)); // the page stores after it reports
    drop(rig.helper.take());
    let before = rig.server.reports("store").len();
    rig.open_helper(&url);
    let end = Instant::now() + Duration::from_secs(20);
    while rig.server.reports("store").len() == before {
        assert!(Instant::now() < end, "the second view's page never reported");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(rig.server.reports("store").last().unwrap(), "null|", "a second view read what the first one's page stored");
    for folder in ["home", "data", "cache"] {
        let files: Vec<_> = std::fs::read_dir(rig.xvfb.dir.join(folder)).unwrap().flatten().map(|e| e.path()).collect();
        assert!(files.is_empty(), "the view left files under {folder}: {files:?}");
    }
}
