//! The Linux client against stand-in helpers: small shell scripts that say what a helper would, or fail as one can.
//! The real helper is the integration test `tests/linux_client.rs`.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::*;
use crate::{Chord, ChordKey};

const HELLO: &str = r#"echo '{"protocol":6,"webkit":"2.52.6"}'"#;
const BOUND: Duration = Duration::from_secs(10);

static FOLDERS: AtomicU32 = AtomicU32::new(0);

/// A folder of the test's own, removed when it ends, holding stand-in helpers.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        let dir = std::env::temp_dir().join(format!("sotwv-client-{}-{}", std::process::id(), FOLDERS.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&dir).expect("a folder");
        Folder(dir)
    }

    /// A helper that runs `body` under `sh`, with `$DIR` its folder.
    fn helper(&self, body: &str) -> PathBuf {
        let path = self.0.join(HELPER);
        std::fs::write(&path, format!("#!/bin/sh\nDIR={}\n{body}\n", self.0.display())).expect("a script");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("executable");
        path
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap_or_default()
    }

    /// The pid a stand-in wrote to `pid`, once it has; the file is gone after, for the next stand-in's.
    fn pid(&self) -> u32 {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(pid) = self.read("pid").trim().parse() {
                let _ = std::fs::remove_file(self.0.join("pid"));
                return pid;
            }
            assert!(Instant::now() < end, "the stand-in wrote no pid");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn gone(pid: u32) -> bool {
    !std::path::Path::new(&format!("/proc/{pid}")).exists()
}

fn spec(events: &Events) -> Spec {
    let chord = Chord { ctrl: true, alt: false, shift: true, super_: false, key: ChordKey::Char('h') };
    Spec { url: "http://127.0.0.1:1236/nonce/a.html#top".into(), bounds: Bounds { x: 0, y: 0, width: 800, height: 500 }, chords: vec![chord], by_title: Vec::new(), named_are_told: false, quiet: false, background: [0; 3], events: events.clone() }
}

fn new_events() -> Events {
    Events::new(Arc::new(|| {}))
}

/// Starts `helper` for `events`. A script the test has just written can be refused for a moment (`ETXTBSY`) while another
/// test's fork still holds its descriptor, so that one refusal is tried again.
fn start(events: &Events, helper: &Path, bound: Duration) -> Result<LinuxView, Unavailable> {
    for _ in 0..50 {
        match open_with(0x40_0001, spec(events), helper, bound) {
            Err(Unavailable(words)) if words.contains("Text file busy") => std::thread::sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
    open_with(0x40_0001, spec(events), helper, bound)
}

fn open_at(helper: &Path, bound: Duration) -> Result<LinuxView, Unavailable> {
    start(&new_events(), helper, bound)
}

/// Waits up to 5 s for `events` to hold a queued event `is` accepts.
fn wait_for(events: &Events, is: impl Fn(&Event) -> bool) -> Vec<Event> {
    let end = Instant::now() + Duration::from_secs(5);
    let mut seen = Vec::new();
    while Instant::now() < end {
        seen.extend(events.take());
        if seen.iter().any(&is) {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the event never came; seen {seen:?}");
}

#[test]
fn a_missing_helper_is_unavailable_with_words() {
    let folder = Folder::new();
    let Err(Unavailable(words)) = open_at(&folder.0.join(HELPER), BOUND) else { panic!("a helper that is not there started") };
    assert!(words.contains("could not start"), "{words}");
    let Err(Unavailable(words)) = helper_beside(&folder.0) else { panic!("a folder with no helper has one") };
    assert!(words.contains(HELPER) && words.contains("not installed"), "{words}");
    folder.helper("exit 0");
    assert_eq!(helper_beside(&folder.0).as_deref(), Ok(folder.0.join(HELPER).as_path()));
}

#[test]
fn a_missing_library_reaches_the_person_as_the_loaders_line() {
    let folder = Folder::new();
    let loader = "sot-webview: error while loading shared libraries: libwebkit2gtk-4.1.so.0: cannot open shared object file: No such file or directory";
    let helper = folder.helper(&format!("echo '{loader}' >&2\nexit 127"));
    let Err(Unavailable(words)) = open_at(&helper, BOUND) else { panic!("a helper that did not load started") };
    assert!(words.contains(loader), "the loader's line is in the words: {words}");
}

#[test]
fn another_protocol_is_refused_with_words() {
    let folder = Folder::new();
    let helper = folder.helper(&format!("echo $$ > $DIR/pid\necho '{{\"protocol\":99,\"webkit\":\"x\"}}'\nexec sleep 30"));
    let Err(Unavailable(words)) = open_at(&helper, BOUND) else { panic!("a helper of another protocol started") };
    assert!(words.contains("protocol 99") && words.contains("this window 6"), "{words}");
    assert!(gone(folder.pid()), "the refused helper was left running");
}

#[test]
fn a_silent_helper_is_ended_after_its_bound() {
    let folder = Folder::new();
    let helper = folder.helper("echo $$ > $DIR/pid\nexec sleep 30");
    let begun = Instant::now();
    let Err(Unavailable(words)) = open_at(&helper, Duration::from_millis(400)) else { panic!("a silent helper started") };
    assert!(words.contains("said nothing"), "{words}");
    assert!(begun.elapsed() < Duration::from_secs(5), "the wait was not bounded: {:?}", begun.elapsed());
    assert!(gone(folder.pid()), "the silent helper was left running");
}

#[test]
fn the_helper_ends_with_its_view() {
    let folder = Folder::new();
    // one that ends when its standard input does, as the real one does
    let ends = folder.helper(&format!("echo $$ > $DIR/pid\n{HELLO}\ncat > $DIR/said"));
    let view = open_at(&ends, BOUND).expect("a view");
    let begun = Instant::now();
    drop(view);
    assert!(begun.elapsed() < END_GRACE, "a helper that ends at once was waited for: {:?}", begun.elapsed());
    assert!(gone(folder.pid()), "the helper was left behind");

    // one that ignores the end of its input is killed after a second, and reaped
    let stubborn = folder.helper(&format!("echo $$ > $DIR/pid\n{HELLO}\nexec sleep 30"));
    let view = open_at(&stubborn, BOUND).expect("a view");
    let begun = Instant::now();
    drop(view);
    let took = begun.elapsed();
    assert!(took >= END_GRACE && took < END_GRACE + Duration::from_secs(3), "killed after its second: {took:?}");
    assert!(gone(folder.pid()), "the stubborn helper was left behind");
}

#[test]
fn every_call_is_one_line_to_the_helper_in_order() {
    let folder = Folder::new();
    let helper = folder.helper(&format!("{HELLO}\ncat > $DIR/said"));
    let mut view = open_at(&helper, BOUND).expect("a view");
    view.show();
    view.set_bounds(Bounds { x: 0, y: 0, width: 400, height: 300 });
    view.set_zoom(1.5);
    view.navigate("http://127.0.0.1:1236/nonce/b.html");
    view.focus_view();
    view.focus_parent();
    view.ask();
    view.hide();
    drop(view);
    let said = folder.read("said");
    let lines: Vec<&str> = said.lines().collect();
    assert!(lines[0].starts_with(r#"{"Open":{"parent":4194305,"url":"http://127.0.0.1:1236/nonce/a.html#top","bounds":{"x":0,"y":0,"width":800,"height":500},"chords":[{"#), "{}", lines[0]);
    assert_eq!(
        lines[1..],
        [
            r#""Show""#,
            r#"{"Bounds":{"x":0,"y":0,"width":400,"height":300}}"#,
            r#"{"Zoom":1.5}"#,
            r#"{"Navigate":"http://127.0.0.1:1236/nonce/b.html"}"#,
            r#""FocusView""#,
            r#""FocusParent""#,
            r#""Ask""#,
            r#""Hide""#,
        ]
    );
}

#[test]
fn what_the_helper_says_reaches_the_events_and_an_unreadable_line_is_dropped_unsaid() {
    let folder = Folder::new();
    // a line that is not of the protocol and carries an address, between two events
    let helper = folder.helper(&format!(
        "{HELLO}\necho '{{\"Chord\":0}}'\necho 'not json http://127.0.0.1:1236/secret-grant/a.html'\necho '{{\"Outside\":\"https://example.org/\"}}'\ncat > /dev/null"
    ));
    let events = new_events();
    let view = start(&events, &helper, BOUND).expect("a view");
    let seen = wait_for(&events, |e| matches!(e, Event::Outside(_)));
    assert_eq!(seen, [Event::Chord(0), Event::Outside("https://example.org/".into())]);
    std::thread::sleep(Duration::from_millis(100));
    assert!(events.take().is_empty(), "the unreadable line became an event");
    drop(view);
    assert!(events.take().is_empty(), "the end the window asked for was told as a loss");
}

#[test]
fn a_helper_that_ends_unasked_is_told_once_in_its_own_words() {
    let folder = Folder::new();
    // the helper's own Gone is the only end told
    let says = folder.helper(&format!("{HELLO}\necho '{{\"Gone\":\"the page closed its window\"}}'\nexit 0"));
    let events = new_events();
    let _view = start(&events, &says, BOUND).expect("a view");
    wait_for(&events, |e| matches!(e, Event::Gone(_)));
    std::thread::sleep(Duration::from_millis(700));
    assert!(events.take().is_empty(), "a second end was told");

    // one that dies saying nothing of the protocol is told in the last line it wrote
    let dies = folder.helper(&format!("{HELLO}\necho 'a warning' >&2\necho 'the display went away' >&2\nexit 3"));
    let events = new_events();
    let _view = start(&events, &dies, BOUND).expect("a view");
    let seen = wait_for(&events, |e| matches!(e, Event::Gone(_)));
    assert_eq!(seen, [Event::Gone("the web view's helper ended: the display went away".into())]);
}

#[test]
fn the_helper_is_started_for_x11_and_keeps_the_rest_of_the_windows_environment() {
    let folder = Folder::new();
    let helper = folder.helper(&format!("{HELLO}\necho \"$GDK_BACKEND $SOT_WEBVIEW_TEST_KEPT\" > $DIR/env\ncat > /dev/null"));
    std::env::set_var("SOT_WEBVIEW_TEST_KEPT", "kept");
    drop(open_at(&helper, BOUND).expect("a view"));
    assert_eq!(folder.read("env").trim(), "x11 kept");
}
