//! The Linux view: the window's end of the helper (`sot-webview`, beside the window's own program), which builds the page's
//! view as a child of the window's X window. Every call writes one line of `wire` to the helper and returns at once; what
//! the helper says comes back through the window's `Events`. The helper ends with its view: the window closes its
//! standard input, and a helper that has not ended a second later is killed and reaped.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::wire::{self, Hello};
use crate::{Bounds, Event, Events, Spec, Unavailable, View};

/// How long the helper has to say hello: a loader's refusal or a missing display comes at once, a slow start in seconds.
const HELLO_BOUND: Duration = Duration::from_secs(10);
/// How long a helper has to end after its standard input closes, before it is killed.
const END_GRACE: Duration = Duration::from_secs(1);

/// The helper's file name beside the window's program.
const HELPER: &str = "sot-webview";

/// The helper that stands in `dir`, or why there is none.
fn helper_beside(dir: &Path) -> Result<PathBuf, Unavailable> {
    let path = dir.join(HELPER);
    if path.is_file() { Ok(path) } else { Err(Unavailable(format!("the web view helper ({HELPER}) is not installed beside this program"))) }
}

/// The helper that stands beside the running program, or why there is none.
pub(crate) fn helper_beside_exe() -> Result<PathBuf, Unavailable> {
    let dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)).unwrap_or_default();
    helper_beside(&dir)
}

/// The helper's standard error: its last line, which is the reason it gives for ending, and whether it has ended.
#[derive(Default)]
struct Said {
    last: Mutex<String>,
    ended: AtomicBool,
}

impl Said {
    /// The last line, once the helper's standard error has ended or `wait` has passed.
    fn last_line(&self, wait: Duration) -> String {
        let end = Instant::now() + wait;
        while !self.ended.load(Ordering::SeqCst) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.last.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

pub(crate) struct LinuxView {
    child: Child,
    stdin: Option<ChildStdin>,
    /// Set before the window lets the helper go, so its end is not told as a loss.
    letting_go: Arc<AtomicBool>,
}

/// Starts the helper at `helper` for the X window `parent` and returns once it has said hello and been told to build the
/// page: the view is built hidden. A helper that is not there, does not start, speaks another protocol or says nothing
/// within `hello_bound` is the answer in words.
pub(crate) fn open_with(parent: u64, spec: Spec, helper: &Path, hello_bound: Duration) -> Result<LinuxView, Unavailable> {
    let mut command = Command::new(helper);
    // A window under XWayland has an X window and must get an X helper.
    command.env("GDK_BACKEND", "x11").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[allow(clippy::disallowed_methods, reason = "the window's web view helper: its stdin closes with the view, it is killed a second later and reaped, its wait is bounded")]
    let mut child = {
        let _fork = sot_platform::host::fd::fork_guard();
        command.spawn().map_err(|why| Unavailable(format!("the web view helper could not start: {why}")))?
    };
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (Some(stdin), Some(stdout), Some(stderr)) = (stdin, stdout, stderr) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Unavailable("the web view helper could not start: it has no pipes".into()));
    };
    let said = Arc::new(Said::default());
    let kept = said.clone();
    std::thread::spawn(move || keep_last_line(stderr, &kept));
    let letting_go = Arc::new(AtomicBool::new(false));
    let mut view = LinuxView { child, stdin: Some(stdin), letting_go: letting_go.clone() };

    let (hello_tx, hello_rx) = channel();
    let (events, told_said, going) = (spec.events.clone(), said.clone(), letting_go);
    std::thread::spawn(move || read_helper(stdout, &hello_tx, &events, &told_said, &going));
    let refused = |view: &mut LinuxView, words: String| {
        view.end(Duration::ZERO);
        Err(Unavailable(words))
    };
    match hello_rx.recv_timeout(hello_bound) {
        Ok(Some(hello)) if hello.protocol == wire::PROTOCOL => {}
        Ok(Some(hello)) => {
            return refused(&mut view, format!("the web view helper speaks protocol {}, this window {}", hello.protocol, wire::PROTOCOL));
        }
        Ok(None) | Err(RecvTimeoutError::Disconnected) => {
            let why = said.last_line(Duration::from_millis(500));
            let why = if why.is_empty() { "it ended before it said hello".to_string() } else { why };
            return refused(&mut view, format!("the web view helper did not start: {why}"));
        }
        Err(RecvTimeoutError::Timeout) => {
            return refused(&mut view, format!("the web view helper said nothing in {} s", hello_bound.as_secs_f64()));
        }
    }
    view.send(&wire::Command::Open { parent, url: spec.url, bounds: spec.bounds, chords: spec.chords, by_title: spec.by_title, named_are_told: spec.named_are_told, quiet: spec.quiet });
    Ok(view)
}

/// Reads the helper's standard error to its end, keeping the last line, cut at 200 bytes: the reason it gives for ending.
fn keep_last_line(mut stderr: impl Read, said: &Said) {
    let (mut line, mut chunk) = (Vec::<u8>::new(), [0u8; 4096]);
    while let Ok(n @ 1..) = stderr.read(&mut chunk) {
        for byte in &chunk[..n] {
            match byte {
                b'\n' => {
                    *said.last.lock().unwrap_or_else(PoisonError::into_inner) = String::from_utf8_lossy(&line).into_owned();
                    line.clear();
                }
                _ if line.len() < 200 => line.push(*byte),
                _ => {}
            }
        }
    }
    if !line.is_empty() {
        *said.last.lock().unwrap_or_else(PoisonError::into_inner) = String::from_utf8_lossy(&line).into_owned();
    }
    said.ended.store(true, Ordering::SeqCst);
}

/// The lines of the helper's standard output, none longer than `LINE_BOUND`: a longer one ends the stream, since a helper
/// of ours writes none.
struct Lines<R>(BufReader<R>);

const LINE_BOUND: u64 = 1 << 20;

impl<R: Read> Iterator for Lines<R> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let mut line = Vec::new();
        let read = (&mut self.0).take(LINE_BOUND).read_until(b'\n', &mut line).ok()?;
        if read == 0 || (line.last() != Some(&b'\n') && read as u64 == LINE_BOUND) {
            return None;
        }
        Some(String::from_utf8_lossy(&line).trim_end().to_string())
    }
}

/// Reads the helper's standard output: its hello first, then one event a line. A line that is not of the protocol is
/// dropped unsaid (it can carry a grant's address), and the helper's end, when it did not say so itself, is a `Gone` in the
/// helper's own last words.
fn read_helper(stdout: impl Read, hello: &std::sync::mpsc::Sender<Option<Hello>>, events: &Events, said: &Said, going: &AtomicBool) {
    let mut lines = Lines(BufReader::new(stdout));
    let first = lines.next().and_then(|line| serde_json::from_str::<Hello>(&line).ok());
    let _ = hello.send(first.clone());
    if first.is_none() {
        return;
    }
    let mut ended = false;
    for line in lines {
        let Ok(event) = serde_json::from_str::<Event>(&line) else { continue };
        ended |= matches!(event, Event::Gone(_));
        if !going.load(Ordering::SeqCst) {
            events.push(event);
        }
    }
    if !ended && !going.load(Ordering::SeqCst) {
        let why = said.last_line(Duration::from_millis(500));
        events.push(Event::Gone(if why.is_empty() { "the web view's helper ended".into() } else { format!("the web view's helper ended: {why}") }));
    }
}

impl LinuxView {
    fn send(&mut self, command: &wire::Command) {
        let Some(stdin) = self.stdin.as_mut() else { return };
        let Ok(mut line) = serde_json::to_vec(command) else { return };
        line.push(b'\n');
        // A helper that has ended is told as `Gone` by the reader; the write has nobody to tell.
        let _ = stdin.write_all(&line).and_then(|()| stdin.flush());
    }

    /// Closes the helper's standard input, waits up to `grace` for it to end, then kills it, and reaps it.
    fn end(&mut self, grace: Duration) {
        self.letting_go.store(true, Ordering::SeqCst);
        self.stdin.take();
        let end = Instant::now() + grace;
        while self.child.try_wait().ok().flatten().is_none() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for LinuxView {
    fn drop(&mut self) {
        self.end(END_GRACE);
    }
}

impl View for LinuxView {
    fn show(&mut self) {
        self.send(&wire::Command::Show);
    }

    fn hide(&mut self) {
        self.send(&wire::Command::Hide);
    }

    fn set_bounds(&mut self, bounds: Bounds) {
        self.send(&wire::Command::Bounds(bounds));
    }

    fn set_zoom(&mut self, scale: f64) {
        self.send(&wire::Command::Zoom(scale));
    }

    fn navigate(&mut self, url: &str) {
        self.send(&wire::Command::Navigate(url.into()));
    }

    fn focus_view(&mut self) {
        self.send(&wire::Command::FocusView);
    }

    fn focus_parent(&mut self) {
        self.send(&wire::Command::FocusParent);
    }

    fn ask(&mut self) {
        self.send(&wire::Command::Ask);
    }
}

/// The window's own bound for the helper's hello.
pub(crate) fn open(parent: u64, spec: Spec, helper: &Path) -> Result<LinuxView, Unavailable> {
    open_with(parent, spec, helper, HELLO_BOUND)
}

#[cfg(test)]
#[path = "linux_client_tests.rs"]
mod tests;
