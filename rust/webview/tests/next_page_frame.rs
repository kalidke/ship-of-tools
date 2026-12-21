//! What the view's rectangle shows between a `Show` and the next page, read off the X screen: a view that stands, hidden,
//! emptied and given the next page, as the preview pane does with it, shows the window's own frame until the next page has
//! drawn, never the page it left and never white; and what it shows of a page that fails, and of one that never finishes
//! loading, of a page that redirects, of an address with a fragment and of a navigation inside the page held, and what
//! becomes of a parked view no show asks for, and of a rectangle given to one. Run as the helper's tests are:
//! `scripts/build-webview-helper.sh test -p sot-webview --features helper --test next_page_frame -- --test-threads 1`
//! (the stand-in window is built with them; alone, build it first with `--example stand_in_window`). The eleven tests take
//! about 35 seconds in all, of one thread. They assert the order and the absence of a wrong frame, and a margin against the
//! bound of 1.5 s; the tight times are printed (`-- --nocapture`).
#![cfg(target_os = "linux")]

mod common;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use common::*;
use sot_webview::wire::Command as Tell;

const ONE: [u8; 3] = [220, 20, 60];
const TWO: [u8; 3] = [30, 144, 255];
const WHITE: [u8; 3] = [255, 255, 255];

/// A page that is moved in by its own load is at the rectangle by this many milliseconds from the show: far from the bound
/// of 2000 that a page not told apart waits, and from the tens of milliseconds a page takes, so only a move at the bound
/// fails it. The measured times are printed.
const BY_ITS_LOAD: f64 = 1500.0;
/// A page moved in at the bound is not at the rectangle before this many milliseconds from the show (the bound is 2000).
const NOT_BEFORE_THE_BOUND: f64 = 1500.0;

fn hex(c: [u8; 3]) -> String {
    format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// A page server of this test's own: `/c/RRGGBB?delay=MS` answers, after MS, a page all of that color, which with `&img=hang`
/// holds an image that is never answered (the page draws, and its load never finishes), with `&beat=1` asks `/beat` every
/// 50 ms from a script (the count of those asks is the returned counter), and with `&drop=1` closes the connection after the
/// delay with no answer (the load fails). `/r/RRGGBB?delay=MS` answers, after MS, a redirect to the page `/c/RRGGBB`.
/// `/v?...` answers the page `ONE` the first time that address (query included) is asked and the page `TWO` at each time after:
/// the page as it was and the page as it changed.
fn serve() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let beats = Arc::new(AtomicUsize::new(0));
    let counted = beats.clone();
    let versions: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let beats = counted.clone();
            let versions = versions.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = head.split(' ').nth(1).unwrap_or("/").to_string();
                let delay = path.split("delay=").nth(1).and_then(|d| d.split('&').next()).and_then(|d| d.parse::<u64>().ok()).unwrap_or(0);
                std::thread::sleep(Duration::from_millis(delay));
                if path.contains("drop=1") {
                    return;
                }
                if path.starts_with("/beat") {
                    beats.fetch_add(1, Ordering::SeqCst);
                    let _ = write!(s, "HTTP/1.1 204 No Content\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n");
                    return;
                }
                if path.starts_with("/hang") {
                    std::thread::sleep(Duration::from_secs(120));
                    return;
                }
                let color = if path.starts_with("/v") {
                    let asked = *versions.lock().unwrap().entry(path.clone()).and_modify(|n| *n += 1).or_insert(0);
                    hex(if asked == 0 { ONE } else { TWO })
                } else {
                    path.get(3..9).unwrap_or("ffffff").to_string()
                };
                if path.starts_with("/r/") {
                    let _ = write!(s, "HTTP/1.1 302 Found\r\nLocation: /c/{color}?n={}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", path.len());
                    return;
                }
                let img = if path.contains("img=hang") { format!("<img src='/hang?n={}' width=1 height=1>", path.len()) } else { String::new() };
                let beat = if path.contains("beat=1") { "<script>setInterval(() => fetch('/beat?t=' + Date.now()), 50)</script>" } else { "" };
                let body = format!("<!doctype html><html style='background:#{color}'><body style='margin:0;background:#{color}'>{img}{beat}</body></html>");
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    (port, beats)
}

/// What the rectangle's middle row reads: `left` (the page the pane left), `next`, `white`, `frame` (the window's own),
/// another color, or a mix.
fn read_row(shot: &Shot, left: [u8; 3], next: [u8; 3]) -> String {
    let mut counts: HashMap<[u8; 3], usize> = HashMap::new();
    for x in 0..RECT.width {
        *counts.entry(shot.at(x, 0)).or_default() += 1;
    }
    let name = |c: [u8; 3]| match c {
        c if c == left => "left".to_string(),
        c if c == next => "next".to_string(),
        WHITE => "white".to_string(),
        FRAME_B => "frame".to_string(),
        c => format!("#{}", hex(c)),
    };
    if counts.len() == 1 {
        return name(*counts.keys().next().unwrap());
    }
    let mut v: Vec<_> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    format!("mix[{}]", v.iter().take(3).map(|(c, k)| format!("{}x{k}", name(*c))).collect::<Vec<_>>().join(","))
}

/// A reader of the screen on its own connection: the rectangle's middle row, read as often as the server answers (about
/// every 0.2 ms), each change kept with its time since `origin`.
struct Sampler {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<Vec<(Duration, String)>>>,
}

impl Sampler {
    fn start(display: String, origin: Instant, left: [u8; 3], next: [u8; 3]) -> Sampler {
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let handle = std::thread::spawn(move || {
            let screen = Screen::open(&display);
            let mut seen: Vec<(Duration, String)> = Vec::new();
            while !quit.load(Ordering::SeqCst) {
                let read = read_row(&screen.shot(0, RECT.height as i32 / 2, RECT.width, 1), left, next);
                if seen.last().map(|(_, s)| s != &read).unwrap_or(true) {
                    seen.push((origin.elapsed(), read));
                }
            }
            seen
        });
        Sampler { stop, handle: Some(handle) }
    }

    fn finish(mut self) -> Vec<(Duration, String)> {
        self.stop.store(true, Ordering::SeqCst);
        self.handle.take().unwrap().join().unwrap()
    }
}

fn row_is(rig: &Rig, c: [u8; 3]) -> bool {
    let shot = rig.screen.shot(0, RECT.height as i32 / 2, RECT.width, 1);
    (0..RECT.width).all(|x| shot.at(x, 0) == c)
}

/// What `observe` reads of the rectangle: each change of what the middle row shows, with its time from the first read.
struct Reads {
    seen: Vec<(Duration, String)>,
    origin: Instant,
}

impl Reads {
    /// The reads from the hide on, as what breaks the rule: the row reads the window's frame until it reads the next page,
    /// and the next page then. `shown` is the moment of the show the times are told from; `next` false for a page that
    /// is never shown.
    fn faults(&self, shown: Instant, next: bool) -> Vec<String> {
        let at = |t: Duration| {
            let moment = self.origin + t;
            if moment >= shown {
                (moment - shown).as_secs_f64() * 1000.0
            } else {
                -(shown - moment).as_secs_f64() * 1000.0
            }
        };
        let Some(hidden) = self.seen.iter().position(|(_, s)| s == "frame") else { return vec!["the hide never showed the window's frame".into()] };
        let mut arrived = false;
        let mut bad = Vec::new();
        for (t, s) in &self.seen[hidden..] {
            match (arrived, s.as_str()) {
                (false, "frame") => {}
                (_, "next") if next => arrived = true,
                _ => bad.push(format!("{} at {:+.1} ms from the show", s, at(*t))),
            }
        }
        if next && !arrived {
            bad.push("the next page never showed".into());
        }
        bad
    }

    /// When the row first reads `what` after `shown`, in milliseconds from it.
    fn first(&self, shown: Instant, what: &str) -> Option<f64> {
        self.seen.iter().find(|(t, s)| s == what && self.origin + *t >= shown).map(|(t, _)| (self.origin + *t).duration_since(shown).as_secs_f64() * 1000.0)
    }
}

/// Reads the rectangle while `drive` makes the window's calls, from the window's frame under the page through the hide.
/// `drive` returns the moment of its last show.
fn observe(rig: &mut Rig, left: [u8; 3], next: [u8; 3], drive: impl FnOnce(&mut Rig) -> Instant) -> (Reads, Instant) {
    let origin = Instant::now();
    let sampler = Sampler::start(rig.xvfb.name.clone(), origin, left, next);
    std::thread::sleep(Duration::from_millis(30));
    rig.host.send("present B");
    std::thread::sleep(Duration::from_millis(50));
    let shown = drive(rig);
    (Reads { seen: sampler.finish(), origin }, shown)
}

/// Waits until the row has read `c` for 300 ms, at most `secs`.
fn wait_row(rig: &Rig, c: [u8; 3], secs: u64) {
    let end = Instant::now() + Duration::from_secs(secs);
    let mut since: Option<Instant> = None;
    while Instant::now() < end && since.is_none_or(|s| s.elapsed() < Duration::from_millis(300)) {
        since = if row_is(rig, c) { since.or(Some(Instant::now())) } else { None };
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One page change in the preview pane's order: the window's frame under the page, the view hidden and emptied, the grant
/// `gap` later navigating it to the next page (answered after `delay`), and a frame `frame` later the show. Returns what
/// breaks the rule from the hide on: the row reads the window's frame until it reads the next page, and the next page then.
fn page_change(rig: &mut Rig, port: u16, left: [u8; 3], next: [u8; 3], gap: u64, frame: u64, delay: u64, tag: usize) -> Vec<String> {
    let (reads, shown) = observe(rig, left, next, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate("about:blank".into()));
        std::thread::sleep(Duration::from_millis(gap));
        rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?delay={delay}&n={tag}", hex(next))));
        std::thread::sleep(Duration::from_millis(frame));
        let shown = Instant::now();
        rig.tell(Tell::Show);
        wait_row(rig, next, 5);
        shown
    });
    reads.faults(shown, true)
}

/// A rig whose view shows the page `ONE` (at the address `tail` follows), with the page server's port and its count of beats.
fn rig_on_one_at(tail: &str) -> (Rig, u16, Arc<AtomicUsize>) {
    let (port, beats) = serve();
    let mut rig = Rig::start(None);
    rig.open_helper_with(&[], RECT, &format!("http://127.0.0.1:{port}/c/{}{tail}", hex(ONE)), vec![]);
    rig.tell(Tell::Show);
    let end = Instant::now() + Duration::from_secs(30);
    while !row_is(&rig, ONE) {
        assert!(Instant::now() < end, "the first page never showed");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(500));
    (rig, port, beats)
}

/// A rig whose view shows the page `ONE`, with the page server's port.
fn rig_on_one() -> (Rig, u16) {
    let (rig, port, _) = rig_on_one_at("");
    (rig, port)
}

/// Six page changes in the window's order, three with the grant and the show at once, two whose next page answers after
/// 400 ms, and one whose next page is given 1 ms after the empty page with the show at once and the answer after 400 ms
/// (the empty page's late load events name the page given, and settling on them shows white): after each show the
/// rectangle reads the window's frame until the next page.
#[test]
fn the_next_page_shows_no_frame_of_the_page_left() {
    let (mut rig, port) = rig_on_one();
    let rounds = [(20, 8, 0); 6].into_iter().chain([(1, 0, 0); 3]).chain([(20, 8, 400); 2]).chain([(1, 0, 400)]);
    let mut failed = Vec::new();
    let mut left = ONE;
    for (i, (gap, frame, delay)) in rounds.enumerate() {
        let next = if left == ONE { TWO } else { ONE };
        let bad = page_change(&mut rig, port, left, next, gap, frame, delay, i);
        if !bad.is_empty() {
            failed.push(format!("change {i} (grant {gap} ms, show {frame} ms, answer {delay} ms): {}", bad.join(", ")));
        }
        left = next;
    }
    assert!(failed.is_empty(), "{} of 12 page changes showed something but the window's frame before the next page:\n{}", failed.len(), failed.join("\n"));
}

/// A view hidden under a dialog and given the next page with no empty page between (a computer's link came back, or the
/// home page's address changed while it was cut away), then shown: the same as a page change, the window's frame until the
/// next page.
#[test]
fn a_hidden_view_given_the_next_page_shows_none_of_the_page_it_left() {
    let (mut rig, port) = rig_on_one();
    let mut left = ONE;
    for tag in 0..3 {
        let next = if left == ONE { TWO } else { ONE };
        let (reads, shown) = observe(&mut rig, left, next, |rig| {
            rig.tell(Tell::Hide);
            rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?delay={}&n={tag}", hex(next), if tag == 2 { 400 } else { 0 })));
            std::thread::sleep(Duration::from_millis(30));
            let shown = Instant::now();
            rig.tell(Tell::Show);
            wait_row(rig, next, 5);
            shown
        });
        let bad = reads.faults(shown, true);
        assert!(bad.is_empty(), "change {tag}: {}", bad.join(", "));
        left = next;
    }
}

/// A parked view that is hidden again (a dialog opens before its page has come) stays out of the window, and shown again
/// later it shows its page: the row reads the window's frame throughout, and then the next page at once.
#[test]
fn a_view_hidden_while_it_waits_for_its_page_shows_that_page_when_shown_again() {
    let (mut rig, port) = rig_on_one();
    let (reads, shown) = observe(&mut rig, ONE, TWO, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate("about:blank".into()));
        std::thread::sleep(Duration::from_millis(20));
        rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?delay=300", hex(TWO))));
        rig.tell(Tell::Show);
        std::thread::sleep(Duration::from_millis(50));
        rig.tell(Tell::Hide);
        // the page answers and draws while the view is covered
        std::thread::sleep(Duration::from_millis(700));
        assert!(row_is(rig, FRAME_B), "the covered view shows something of its page");
        let shown = Instant::now();
        rig.tell(Tell::Show);
        wait_row(rig, TWO, 5);
        shown
    });
    let bad = reads.faults(shown, true);
    assert!(bad.is_empty(), "{}", bad.join(", "));
    let at = reads.first(shown, "next").expect("the page never showed");
    println!("the covered page was at the rectangle {at:.0} ms from the show");
    assert!(at < BY_ITS_LOAD, "the page was at the rectangle {at:.0} ms from the show, not as drawn while covered");
}

/// A page whose load fails (its connection closes unanswered, 300 ms after the grant) ends the view (`Gone`, as the contract
/// says): until then the rectangle reads the window's frame, the page left never and white never.
#[test]
fn a_page_whose_load_fails_shows_no_frame_of_the_page_left() {
    let (mut rig, port) = rig_on_one();
    let (reads, shown) = observe(&mut rig, ONE, TWO, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate("about:blank".into()));
        std::thread::sleep(Duration::from_millis(20));
        rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?delay=300&drop=1", hex(TWO))));
        std::thread::sleep(Duration::from_millis(8));
        let shown = Instant::now();
        rig.tell(Tell::Show);
        rig.helper().wait_event(|e| matches!(e, sot_webview::Event::Gone(_)), 10.0);
        std::thread::sleep(Duration::from_millis(300));
        shown
    });
    let bad = reads.faults(shown, false);
    assert!(bad.is_empty(), "{}", bad.join(", "));
}

/// A page that never finishes loading is shown at the bound, as far as it has come (this one has drawn its color), and an
/// address that is never answered at the bound shows the empty page's white: never the page left, and not before the
/// bound. Two page changes of about 3 seconds each, the bound being 2.
#[test]
fn a_page_that_never_finishes_is_shown_at_the_bound() {
    let (mut rig, port) = rig_on_one();
    // the page draws and an image of it is never answered
    let (reads, shown) = observe(&mut rig, ONE, TWO, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate("about:blank".into()));
        std::thread::sleep(Duration::from_millis(20));
        rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?img=hang", hex(TWO))));
        std::thread::sleep(Duration::from_millis(8));
        let shown = Instant::now();
        rig.tell(Tell::Show);
        wait_row(rig, TWO, 12);
        shown
    });
    let bad = reads.faults(shown, true);
    assert!(bad.is_empty(), "the page that never finishes: {}", bad.join(", "));
    let at = reads.first(shown, "next").expect("shown");
    println!("a page that never finishes: at the rectangle {at:.0} ms from the show");
    assert!(at >= NOT_BEFORE_THE_BOUND, "the page that never finishes was shown at {at:.0} ms from the show, before its load could have ended");
    // the address that is never answered: the empty page
    let (reads, shown) = observe(&mut rig, TWO, ONE, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate("about:blank".into()));
        std::thread::sleep(Duration::from_millis(20));
        rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?delay=60000", hex(ONE))));
        std::thread::sleep(Duration::from_millis(8));
        let shown = Instant::now();
        rig.tell(Tell::Show);
        wait_row(rig, WHITE, 12);
        shown
    });
    let hidden = reads.seen.iter().position(|(_, s)| s == "frame").expect("the hide never showed the window's frame");
    assert!(reads.seen[hidden..].iter().all(|(_, s)| s != "left"), "the page left showed: {:?}", reads.seen);
    let at = reads.first(shown, "white").expect("the empty page was never shown");
    println!("an address never answered: the empty page at the rectangle {at:.0} ms from the show");
    assert!(at >= NOT_BEFORE_THE_BOUND, "the empty page was shown at {at:.0} ms from the show, before the bound of 2000: {:?}", reads.seen);
}

/// One page change in the window's order to `address` (the page `next`): the row reads the window's frame until the
/// next page, which it reads well before the bound (the page's own load told the helper); the time is printed.
fn change_is_shown_by_its_load(rig: &mut Rig, left: [u8; 3], next: [u8; 3], address: &str, what: &str) {
    let (reads, shown) = observe(rig, left, next, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate("about:blank".into()));
        std::thread::sleep(Duration::from_millis(20));
        rig.tell(Tell::Navigate(address.to_string()));
        std::thread::sleep(Duration::from_millis(8));
        let shown = Instant::now();
        rig.tell(Tell::Show);
        wait_row(rig, next, 6);
        shown
    });
    let bad = reads.faults(shown, true);
    assert!(bad.is_empty(), "{what}: {}", bad.join(", "));
    let at = reads.first(shown, "next").expect("shown");
    assert!(at < BY_ITS_LOAD, "{what}: the page was at the rectangle {at:.0} ms from the show, not by its load (the bound is 2000)");
    println!("{what}: the page was at the rectangle {at:.0} ms from the show");
}

/// A page that redirects (a redirect of the load in flight, as a person's page may answer) is moved in at its own draw,
/// not at the bound, with the window's frame before it, also when the redirect is answered after 300 ms and when the
/// address given has a fragment.
#[test]
fn a_page_that_redirects_is_shown_at_its_draw_and_not_at_the_bound() {
    let (mut rig, port) = rig_on_one();
    change_is_shown_by_its_load(&mut rig, ONE, TWO, &format!("http://127.0.0.1:{port}/r/{}", hex(TWO)), "a redirect");
    change_is_shown_by_its_load(&mut rig, TWO, ONE, &format!("http://127.0.0.1:{port}/r/{}?delay=300", hex(ONE)), "a redirect after 300 ms");
    change_is_shown_by_its_load(&mut rig, ONE, TWO, &format!("http://127.0.0.1:{port}/r/{}?n=3#section", hex(TWO)), "a redirect, with a fragment");
}

/// An address given with a fragment (the window keeps the fragment of the page it returns to): the engine's main resource
/// may carry none, and the page is moved in at its draw all the same.
#[test]
fn an_address_with_a_fragment_is_shown_at_its_draw_and_not_at_the_bound() {
    let (mut rig, port) = rig_on_one();
    change_is_shown_by_its_load(&mut rig, ONE, TWO, &format!("http://127.0.0.1:{port}/c/{}?n=1#section", hex(TWO)), "a fragment");
}

/// A navigation inside the page the view holds (the same address with a fragment, which the engine does with no load) of
/// a hidden view, then shown: the page, as it is, at once, never the window's frame for the bound.
#[test]
fn a_navigation_inside_the_same_page_is_shown_at_once() {
    let (mut rig, port, _) = rig_on_one_at("?n=0#start");
    let (reads, shown) = observe(&mut rig, ONE, ONE, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?n=0#elsewhere", hex(ONE))));
        std::thread::sleep(Duration::from_millis(30));
        let shown = Instant::now();
        rig.tell(Tell::Show);
        wait_row(rig, ONE, 6);
        shown
    });
    let at = reads.first(shown, "left").expect("the page never showed");
    println!("a move inside the page: the page was at the rectangle {at:.0} ms from the show");
    assert!(at < BY_ITS_LOAD, "the page was at the rectangle {at:.0} ms from the show, not at once: {:?}", reads.seen);
}

/// A parked view no show asks for (its page given while the pane is covered, and the page never finishing) does not stay
/// mapped for ever: at the bound it is unmapped as a settled one is, and a page that asks the server every 50 ms is slowed
/// as a hidden page is (about once a second) where a mapped view lets it ask about 20 times a second. The page's asks
/// are counted while the view is parked (it draws and asks) and over 3 s after the bound; both are printed.
#[test]
fn a_parked_view_that_no_show_asks_for_is_unmapped_at_the_bound() {
    let (mut rig, port, beats) = rig_on_one_at("");
    rig.tell(Tell::Hide);
    rig.tell(Tell::Navigate("about:blank".into()));
    std::thread::sleep(Duration::from_millis(20));
    rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?img=hang&beat=1", hex(TWO))));
    std::thread::sleep(Duration::from_millis(1500));
    let parked = beats.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(2000));
    let from = beats.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(3000));
    let after = beats.load(Ordering::SeqCst) - from;
    println!("the page asked {parked} times in the first 1.5 s while parked and {after} times in 3 s after the bound");
    assert!(parked >= 5, "the page asked only {parked} times in 1.5 s while the view was parked: it was not drawing");
    assert!(after <= 15, "the page asked {after} times in 3 s after the bound: the view is still mapped");
}

/// A rectangle given to a parked view (the pane laid out again while the page loads) stays where the view is parked: the
/// row reads the window's frame until the page, never white, and the page at the rectangle after the show.
#[test]
fn a_rectangle_given_to_a_parked_view_does_not_bring_it_into_the_window() {
    let (mut rig, port) = rig_on_one();
    let (reads, shown) = observe(&mut rig, ONE, TWO, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate("about:blank".into()));
        std::thread::sleep(Duration::from_millis(20));
        rig.tell(Tell::Navigate(format!("http://127.0.0.1:{port}/c/{}?delay=400", hex(TWO))));
        std::thread::sleep(Duration::from_millis(50));
        rig.tell(Tell::Bounds(RECT));
        std::thread::sleep(Duration::from_millis(50));
        let shown = Instant::now();
        rig.tell(Tell::Show);
        wait_row(rig, TWO, 6);
        shown
    });
    let bad = reads.faults(shown, true);
    assert!(bad.is_empty(), "{}", bad.join(", "));
}

/// A hidden view given the address and fragment it holds loads the page again (the file changed while the pane was
/// covered), and shown it draws the page as it is now, never the page as it was: the first fetch of the address answers
/// `ONE` and the second `TWO`.
#[test]
fn a_hidden_view_given_the_same_address_and_fragment_shows_the_page_as_it_changed() {
    let (port, _) = serve();
    let mut rig = Rig::start(None);
    let address = format!("http://127.0.0.1:{port}/v?n=1#start");
    rig.open_helper_with(&[], RECT, &address, vec![]);
    rig.tell(Tell::Show);
    let end = Instant::now() + Duration::from_secs(30);
    while !row_is(&rig, ONE) {
        assert!(Instant::now() < end, "the first page never showed");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(500));
    let (reads, shown) = observe(&mut rig, ONE, TWO, |rig| {
        rig.tell(Tell::Hide);
        rig.tell(Tell::Navigate(address.clone()));
        std::thread::sleep(Duration::from_millis(100));
        let shown = Instant::now();
        rig.tell(Tell::Show);
        wait_row(rig, TWO, 6);
        shown
    });
    let bad = reads.faults(shown, true);
    assert!(bad.is_empty(), "{}", bad.join(", "));
}
