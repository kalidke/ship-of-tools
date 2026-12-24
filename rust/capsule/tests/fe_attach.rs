#![cfg(target_os = "linux")]
//! `FeAttachClient` over the row socket (pass 6c-1a2): the window's and the wake's one client, against a row served
//! the way the supervisor serves it. A fake main loop owns a parser and answers the requests, as the real loop does.

use sot_capsule::attach_client::attach::{AttachWorker, WorkerEvent};
use sot_capsule::attach_client::client::FeAttachClient;
use sot_capsule::endpoint::PlatformEndpoint;
use sot_capsule::row::{row_socket_path, RowRequest, RowRun, RowServer};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

const BOUND: Duration = Duration::from_secs(5);

/// One private runtime folder for the whole binary; each test names its own row by a hash of its own.
fn runtime_dir() -> PathBuf {
    static ONCE: Once = Once::new();
    static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
    ONCE.call_once(|| {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::Builder::new().prefix("sot-f").tempdir_in("/tmp").unwrap().keep();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::env::set_var("SOT_RUNTIME_DIR", &dir);
        // The challenge refuses a peer that started in the clock tick it is dialed in, and a test binary is both ends.
        std::thread::sleep(Duration::from_millis(50));
        *DIR.lock().unwrap() = Some(dir);
    });
    DIR.lock().unwrap().clone().unwrap()
}

/// A row hash no other test in this binary uses.
fn fresh_row() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    runtime_dir();
    format!("{:016x}", 0xfe00_0000_0000_0000u64 + NEXT.fetch_add(1, Ordering::SeqCst))
}

struct FakeLoop {
    run: Arc<RowRun>,
    parser: Arc<Mutex<vt100_ctt::Parser>>,
    written: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl FakeLoop {
    fn new(screen: &[u8]) -> Self {
        Self::with_run(screen, "run-one")
    }

    fn with_run(screen: &[u8], run_id: &str) -> Self {
        let run = RowRun::new(run_id, "ready");
        let parser = Arc::new(Mutex::new(vt100_ctt::Parser::new(24, 80, 200)));
        parser.lock().unwrap().process(screen);
        let written = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (run, parser, written, stop) = (Arc::clone(&run), Arc::clone(&parser), Arc::clone(&written), Arc::clone(&stop));
            std::thread::spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    {
                        let mut p = parser.lock().unwrap();
                        run.tick(&p);
                        for req in run.take_requests(16) {
                            match req {
                                RowRequest::Input { bytes, reply, .. } => {
                                    written.lock().unwrap().extend_from_slice(&bytes);
                                    let _ = reply.send(Ok(bytes.len()));
                                }
                                RowRequest::Resize { cols, rows, reply } => {
                                    p.screen_mut().set_size(rows, cols);
                                    let _ = reply.send(Ok(()));
                                }
                            }
                        }
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            })
        };
        Self { run, parser, written, stop, thread: Some(thread) }
    }

    fn written(&self) -> Vec<u8> {
        self.written.lock().unwrap().clone()
    }

    /// The terminal's size, `(rows, cols)`.
    fn size(&self) -> (u16, u16) {
        self.parser.lock().unwrap().screen().size()
    }
}

impl Drop for FakeLoop {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn window(row: &str) -> FeAttachClient {
    FeAttachClient::attach(PlatformEndpoint::default(), row.to_string(), 80, 24, Box::new(|| {})).expect("start the window's client")
}

fn wake(row: &str) -> FeAttachClient {
    FeAttachClient::attach_headless(PlatformEndpoint::default(), row.to_string()).expect("start the wake's client")
}

fn pump_until(client: &mut FeAttachClient, what: &str, mut done: impl FnMut(&mut FeAttachClient) -> bool) {
    let deadline = Instant::now() + BOUND;
    loop {
        client.pump();
        if done(client) {
            return;
        }
        assert!(Instant::now() < deadline, "no {what} within {BOUND:?}; status {:?}", client.status_line());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn attach_shows_the_screen_at_once() {
    let row = fresh_row();
    let looped = FakeLoop::new(b"\x1b[2J\x1b[Hthe screen that was already there\r\n$ ");
    let server = RowServer::bind(&row_socket_path(&row).unwrap(), Arc::clone(&looped.run)).expect("bind");
    let mut client = window(&row);
    let started = Instant::now();
    pump_until(&mut client, "checkpoint", |c| c.is_checkpointed());
    assert!(started.elapsed() < Duration::from_secs(2), "the screen shows with no new output: {:?}", started.elapsed());
    assert!(client.screen().contents().contains("the screen that was already there"), "{}", client.screen().contents());
    pump_until(&mut client, "attached", |c| c.status_line() == "attached");
    client.shutdown(Duration::from_millis(500));
    server.shutdown();
}

#[test]
fn a_demoted_window_types_again_after_a_wake() {
    let row = fresh_row();
    let looped = FakeLoop::new(b"");
    let server = RowServer::bind(&row_socket_path(&row).unwrap(), Arc::clone(&looped.run)).expect("bind");
    let mut win = window(&row);
    pump_until(&mut win, "the window's checkpoint", |c| c.is_checkpointed());
    // The wake attaches as a watcher, takes the pen to type, and leaves.
    let mut waker = wake(&row);
    pump_until(&mut waker, "the wake's checkpoint", |c| c.is_checkpointed());
    waker.send_input(b"w");
    pump_until(&mut waker, "the wake's input recorded", |c| c.recorded_bytes() == 1);
    waker.shutdown(Duration::from_millis(500));
    // The window was demoted by the wake's take; its next keystroke takes the pen back and is written.
    win.send_input(b"x");
    pump_until(&mut win, "the window's input recorded", |c| c.recorded_bytes() == 1);
    assert_eq!(win.unsent_inputs(), 0, "an input the worker took is still counted as waiting");
    assert_eq!(looped.written(), b"wx");
    assert_eq!(win.status_line(), "attached", "the window never left the row");
    win.shutdown(Duration::from_millis(500));
    server.shutdown();
}

/// A program that draws three rows at the foot of the screen by row numbers, each with the terminal's rows in it.
const BOX_AT_THE_FOOT: &str =
    "stty -echo </dev/tty; while :; do set -- $(stty size </dev/tty); printf '\\033[%d;1H\\033[Ktop %d' $(($1 - 2)) $1; \
     printf '\\033[%d;1H\\033[Kmid %d' $(($1 - 1)) $1; printf '\\033[%d;1H\\033[Kbot %d' $1 $1; sleep 0.1; done";

/// The last three rows of a client's screen.
fn foot(c: &FeAttachClient) -> Vec<String> {
    c.screen().rows(0, 80).map(|l| l.trim_end().to_string()).collect::<Vec<_>>().split_off(c.screen().size().0 as usize - 3)
}

/// A window whose person last typed in it goes on sizing the terminal after a wake, with no key: a program that draws a
/// box at the foot of the screen by row numbers draws it whole in the shorter pane, on a real supervisor.
#[test]
fn a_window_sizes_the_terminal_after_a_wake_with_no_key() {
    let (_supervisor, _dir, row) = supervise(BOX_AT_THE_FOOT);
    let mut win = window(&row);
    pump_until(&mut win, "the box in the tall pane", |c| c.is_checkpointed() && foot(c) == ["top 24", "mid 24", "bot 24"]);
    let mut waker = wake(&row);
    pump_until(&mut waker, "the wake's checkpoint", |c| c.is_checkpointed());
    waker.send_input(b"\r");
    pump_until(&mut waker, "the wake's input recorded", |c| c.recorded_bytes() == 1);
    waker.shutdown(Duration::from_millis(500));
    win.resize(80, 16);
    let deadline = Instant::now() + BOUND;
    while foot(&win) != ["top 16", "mid 16", "bot 16"] {
        win.pump();
        assert!(Instant::now() < deadline, "the box is torn in the shorter pane:\n{}", win.screen().contents());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!win.screen().contents().contains("24"), "a piece of the taller box stayed:\n{}", win.screen().contents());
    win.shutdown(Duration::from_millis(500));
}

/// The daemon's own copy of the screen follows a size a window gives the terminal while it is attached: a program that
/// draws a box by row numbers is on the same rows there as in the terminal, on a real supervisor.
#[test]
fn a_headless_client_has_the_terminals_size_after_a_window_sizes_it() {
    let (_supervisor, _dir, row) = supervise(BOX_AT_THE_FOOT);
    let mut win = window(&row);
    pump_until(&mut win, "the box in the window", |c| c.is_checkpointed() && foot(c) == ["top 24", "mid 24", "bot 24"]);
    let mut waker = wake(&row);
    pump_until(&mut waker, "the box in the headless copy", |c| c.is_checkpointed() && foot(c) == ["top 24", "mid 24", "bot 24"]);
    for rows in [32u16, 16] {
        win.resize(80, rows);
        let whole = ["top", "mid", "bot"].map(|part| format!("{part} {rows}"));
        let deadline = Instant::now() + BOUND;
        while waker.screen().size() != (rows, 80) || foot(&waker) != whole {
            win.pump();
            waker.pump();
            assert!(Instant::now() < deadline, "{rows} rows; the headless copy is {:?}:\n{}", waker.screen().size(), waker.screen().contents());
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    assert_eq!(win.screen().size(), (16, 80));
    waker.shutdown(Duration::from_millis(500));
    win.shutdown(Duration::from_millis(500));
}

/// A second window, scrolled back, keeps its history and its place when the first gives the terminal another size, on a
/// real supervisor: a window is sent no screen for a size, whose history is 200 rows at most.
#[test]
fn a_second_window_scrolled_back_keeps_its_history_and_place_when_the_first_is_sized() {
    // 600 lines at the first Enter; at the second a copy request, which tells the reader that what came before it is read.
    let (_supervisor, _dir, row) = supervise(
        "read x; i=0; while [ $i -lt 600 ]; do i=$((i+1)); echo \"line $i.\"; done; read x; printf '\\033]52;c;eA==\\007'; exec sleep 600",
    );
    let mut second = window(&row);
    pump_until(&mut second, "the second window's checkpoint", |c| c.is_checkpointed());
    let mut first = window(&row);
    pump_until(&mut first, "the first window's checkpoint", |c| c.is_checkpointed());
    first.send_input(b"\r");
    pump_until(&mut second, "the lines", |c| c.screen().contents().contains("line 600."));
    second.screen_mut().set_scrollback(500);
    let view = second.screen().contents();
    assert!(view.contains("line 90."), "the premise: the view is more than 200 rows back:\n{view}");
    first.resize(80, 16);
    first.send_input(b"\r");
    pump_until(&mut second, "the output after the size", |c| c.take_copy().is_some());
    assert_eq!(second.screen().contents(), view, "the second window lost its place");
    assert!(second.screen().scrollback() >= 500, "the second window lost its history");
    first.shutdown(Duration::from_millis(500));
    second.shutdown(Duration::from_millis(500));
}

/// A window narrower than the one before it is sent the session's history whole, on a real supervisor: a program that
/// draws its screen again draws no line that has left it, so the end of one cut there would be gone for good.
#[test]
fn a_narrower_window_is_sent_the_history_whole() {
    let line = |i: usize| format!("line {i:02} {} end", "x".repeat(138)); // 150 characters
    let (_supervisor, _dir, row) = supervise(&format!(
        "read x; i=0; while [ $i -lt 60 ]; do i=$((i+1)); printf 'line %02d {} end\\n' $i; done; exec sleep 600",
        "x".repeat(138)
    ));
    let attach = |cols| FeAttachClient::attach(PlatformEndpoint::default(), row.clone(), cols, 24, Box::new(|| {})).expect("start a window's client");
    let mut wide = attach(200);
    pump_until(&mut wide, "the wide window's checkpoint", |c| c.is_checkpointed());
    wide.send_input(b"\r");
    pump_until(&mut wide, "the lines", |c| c.screen().contents().contains(&line(60)));
    wide.shutdown(Duration::from_millis(500));

    let mut narrow = attach(70);
    pump_until(&mut narrow, "the narrow window's checkpoint", |c| c.is_checkpointed());
    narrow.screen_mut().set_scrollback(usize::MAX);
    let rows = narrow.screen().scrollback();
    let mut history = String::new();
    for back in (1..=rows).rev() {
        narrow.screen_mut().set_scrollback(back);
        history.extend(narrow.screen().rows(0, 70).next());
        if !narrow.screen().row_wrapped(0) {
            history.push('\n');
        }
    }
    let lines: Vec<&str> = history.lines().filter(|l| l.starts_with("line ")).collect();
    assert!(lines.len() > 30, "the premise: most lines are in the history:\n{history}");
    for (i, got) in lines.iter().enumerate() {
        assert_eq!(*got, line(i + 1), "a line of the history lost its end");
    }
    narrow.shutdown(Duration::from_millis(500));
}

/// A resize during the wake's line sizes the terminal and takes no pen, so the wake types on; the keys a person types
/// during the line are written after it, in order, and the wake's Enter is then refused.
#[test]
fn a_window_resized_during_a_wake_leaves_it_the_pen_and_keys_land_after_its_line() {
    use sot_capsule::attach_client::attach::InputOutcome;
    let row = fresh_row();
    let looped = FakeLoop::new(b"");
    let server = RowServer::bind(&row_socket_path(&row).unwrap(), Arc::clone(&looped.run)).expect("bind");
    let mut win = window(&row);
    pump_until(&mut win, "the window's checkpoint", |c| c.is_checkpointed());
    let mut waker = wake(&row);
    pump_until(&mut waker, "the wake's checkpoint", |c| c.is_checkpointed());
    waker.send_input(b"you have ");
    pump_until(&mut waker, "the line's start recorded", |c| c.recorded_bytes() == 9);
    win.resize(70, 20);
    pump_until(&mut win, "the terminal at the window's size", |_| looped.size() == (20, 70));
    waker.send_input(b"mail");
    pump_until(&mut waker, "the line's end recorded", |c| c.recorded_bytes() == 13);
    for key in [b"a", b"b", b"c"] {
        win.send_input(key);
    }
    pump_until(&mut win, "the keys recorded", |c| c.recorded_bytes() == 3);
    waker.send_input(b"\r");
    pump_until(&mut waker, "the wake's Enter refused", |c| c.last_input_outcome() == Some(InputOutcome::RefusedStale));
    assert_eq!(looped.written(), b"you have mailabc");
    waker.shutdown(Duration::from_millis(500));
    win.shutdown(Duration::from_millis(500));
    server.shutdown();
}

#[test]
fn a_redial_waits_on_the_doubling_pace() {
    use std::os::unix::net::UnixListener;
    let row = fresh_row();
    // A row that accepts and hangs up: every attempt fails the same way, so the gaps are the pace.
    let listener = UnixListener::bind(row_socket_path(&row).unwrap()).expect("bind the stand-in");
    let accepts = Arc::new(Mutex::new(Vec::<Instant>::new()));
    {
        let accepts = Arc::clone(&accepts);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                drop(stream);
                accepts.lock().unwrap().push(Instant::now());
            }
        });
    }
    let mut client = window(&row);
    let deadline = Instant::now() + Duration::from_secs(10);
    while accepts.lock().unwrap().len() < 4 {
        client.pump();
        assert!(Instant::now() < deadline, "the client redialed {} times in 10 s", accepts.lock().unwrap().len());
        std::thread::sleep(Duration::from_millis(20));
    }
    let at = accepts.lock().unwrap().clone();
    let gaps: Vec<Duration> = at.windows(2).map(|w| w[1] - w[0]).collect();
    for (gap, floor) in gaps.iter().zip([250u64, 500, 1000]) {
        assert!(*gap >= Duration::from_millis(floor * 9 / 10), "redialed after {gap:?}, before the {floor} ms pace");
        assert!(*gap < Duration::from_millis(floor * 3 + 500), "redialed after {gap:?}, past the {floor} ms pace");
    }
    client.shutdown(Duration::from_millis(500));
}

#[test]
fn input_queued_for_an_earlier_run_is_never_written_into_the_next() {
    let row = fresh_row();
    let path = row_socket_path(&row).unwrap();
    let first = FakeLoop::new(b"");
    let server = RowServer::bind(&path, Arc::clone(&first.run)).expect("bind");
    let mut win = window(&row);
    pump_until(&mut win, "the checkpoint of the first run", |c| c.is_checkpointed());
    server.shutdown();
    pump_until(&mut win, "the client noticing the row is gone", |c| c.status_line().contains("redialing"));
    // Typed while the connection is down: it was typed into the first run.
    win.send_input(b"stale");
    let second = FakeLoop::with_run(b"", "run-two");
    let server = RowServer::bind(&path, Arc::clone(&second.run)).expect("bind the replacement");
    pump_until(&mut win, "the attach to the second run", |c| c.status_line() == "attached" && c.run() == "run-two");
    pump_until(&mut win, "the stale input counted", |c| c.inputs_discarded() >= 1);
    assert!(second.written().is_empty(), "input typed into the first run reached the second: {:?}", second.written());
    // Input typed in the second run goes through.
    win.send_input(b"fresh");
    pump_until(&mut win, "the fresh input recorded", |c| c.recorded_bytes() == 5);
    assert_eq!(second.written(), b"fresh");
    win.shutdown(Duration::from_millis(500));
    server.shutdown();
    drop(first);
}

/// A headless client (the wake's) takes the pen once in a run: after the window took it back it does not fight for it,
/// and in a replacement run, where it has not typed, it takes it again.
#[test]
fn a_headless_client_takes_the_pen_once_per_run() {
    use sot_capsule::attach_client::attach::InputOutcome;
    let row = fresh_row();
    let path = row_socket_path(&row).unwrap();
    let first = FakeLoop::new(b"");
    let server = RowServer::bind(&path, Arc::clone(&first.run)).expect("bind");
    let mut win = window(&row);
    pump_until(&mut win, "the window's checkpoint", |c| c.is_checkpointed());
    let mut waker = wake(&row);
    pump_until(&mut waker, "the wake's checkpoint", |c| c.is_checkpointed());
    waker.send_input(b"a");
    pump_until(&mut waker, "the wake's first input recorded", |c| c.recorded_bytes() == 1);
    // The window takes the pen back; the wake's second input in the same run is refused, not forced through.
    win.send_input(b"b");
    pump_until(&mut win, "the window's input recorded", |c| c.recorded_bytes() == 1);
    waker.send_input(b"c");
    pump_until(&mut waker, "the wake's second input refused", |c| c.last_input_outcome() == Some(InputOutcome::RefusedStale));
    assert_eq!(first.written(), b"ab", "the wake took the pen twice in one run");
    win.shutdown(Duration::from_millis(500));
    server.shutdown();
    pump_until(&mut waker, "the wake noticing the row is gone", |c| c.status_line().contains("redialing"));
    let second = FakeLoop::with_run(b"", "run-two");
    let server = RowServer::bind(&path, Arc::clone(&second.run)).expect("bind the replacement");
    pump_until(&mut waker, "the attach to the second run", |c| c.status_line() == "attached" && c.run() == "run-two");
    waker.send_input(b"d");
    pump_until(&mut waker, "the wake's input in the new run recorded", |c| c.recorded_bytes() == 2);
    assert_eq!(second.written(), b"d");
    waker.shutdown(Duration::from_millis(500));
    server.shutdown();
    drop(first);
}

/// A dial that takes `delay` before it hands the connection over, as a slow ssh login does.
struct SlowEndpoint {
    inner: PlatformEndpoint,
    delay: Duration,
}

impl sot_capsule::endpoint::Endpoint for SlowEndpoint {
    type Client = <PlatformEndpoint as sot_capsule::endpoint::Endpoint>::Client;
    type Process = <PlatformEndpoint as sot_capsule::endpoint::Endpoint>::Process;

    fn connect_row_unchallenged(&self, row: &str) -> Result<Self::Client, sot_platform::transport::TransportError> {
        std::thread::sleep(self.delay);
        self.inner.connect_row_unchallenged(row)
    }

    fn challenge(
        &self,
        conn: &Self::Client,
        exchange: &mut dyn sot_platform::identity::exchange::IdentityExchange,
        reply_deadline: Instant,
    ) -> sot_platform::identity::challenge::ChallengeOutcome<Self::Process> {
        self.inner.challenge(conn, exchange, reply_deadline)
    }

    fn authenticate_server(&self, conn: &Self::Client) -> sot_platform::identity::challenge::PeerAuthOutcome {
        self.inner.authenticate_server(conn)
    }
}

#[test]
fn a_login_that_takes_twelve_seconds_still_attaches() {
    use sot_capsule::endpoint::Endpoint as _;
    let _ = PlatformEndpoint::default().link_up();
    let row = fresh_row();
    let looped = FakeLoop::new(b"slow but there");
    let server = RowServer::bind(&row_socket_path(&row).unwrap(), Arc::clone(&looped.run)).expect("bind");
    let slow = SlowEndpoint { inner: PlatformEndpoint::default(), delay: Duration::from_secs(12) };
    let mut client = FeAttachClient::attach(slow, row.clone(), 80, 24, Box::new(|| {})).expect("start");
    let deadline = Instant::now() + Duration::from_secs(40);
    while !client.is_checkpointed() {
        client.pump();
        assert!(Instant::now() < deadline, "a 12 s login never attached; status {:?}", client.status_line());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(client.screen().contents().contains("slow but there"));
    client.shutdown(Duration::from_millis(500));
    server.shutdown();
}

/// A row stand-in that demotes the attaching driver before it sends the snapshot, and records the ops it is sent.
fn demoting_standin(path: &std::path::Path) -> Arc<Mutex<Vec<String>>> {
    use sot_protocol::codec::{read_frame_blocking_blob, write_frame_blocking_blob};
    use sot_protocol::Frame;
    let listener = std::os::unix::net::UnixListener::bind(path).expect("bind the stand-in");
    let ops = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&ops);
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
        let mut out = stream;
        while let Ok((frame, blob)) = read_frame_blocking_blob(&mut reader) {
            seen.lock().unwrap().push(frame.op.clone());
            let id = frame.id;
            let mut send = |f: Frame, blob: Option<&[u8]>| write_frame_blocking_blob(&mut out, &f, blob).is_ok();
            let ok = match frame.op.as_str() {
                "row.hello" => {
                    let (pid, created) = sot_capsule::row::self_identity().expect("own identity");
                    send(
                        Frame::res(
                            id,
                            "row.hello",
                            serde_json::json!({"pid": pid, "created": created, "phase": "ready", "run": "run-one", "row": sot_capsule::row::ROW_PROTOCOL}),
                        ),
                        None,
                    )
                }
                "row.attach" => {
                    let mut parser = vt100_ctt::Parser::new(24, 80, 0);
                    parser.process(b"taken while the snapshot was on its way");
                    let checkpoint = parser.screen().checkpoint().expect("a checkpoint");
                    send(Frame::res(id, "row.attach", serde_json::json!({"run": "run-one"})), None)
                        && send(Frame::evt("row.demoted", serde_json::json!({})), None)
                        && send(
                            Frame::evt(
                                "row.snapshot",
                                serde_json::json!({"last": true, "blob": {"len": checkpoint.len(), "mime": "application/octet-stream"}}),
                            ),
                            Some(&checkpoint),
                        )
                }
                "row.input" => send(Frame::res(id, "row.input", serde_json::json!({"written": blob.map_or(0, |b| b.len())})), None),
                _ => send(Frame::res(id, &frame.op, serde_json::json!({})), None),
            };
            if !ok {
                break;
            }
        }
    });
    ops
}

#[test]
fn a_demotion_during_attach_leaves_a_watcher_whose_next_key_takes_the_pen() {
    let row = fresh_row();
    let ops = demoting_standin(&row_socket_path(&row).unwrap());
    let mut win = window(&row);
    pump_until(&mut win, "the checkpoint", |c| c.is_checkpointed());
    win.send_input(b"k");
    pump_until(&mut win, "the key recorded", |c| c.recorded_bytes() == 1);
    let ops = ops.lock().unwrap().clone();
    let take = ops.iter().position(|o| o == "row.take").unwrap_or(usize::MAX);
    let input = ops.iter().position(|o| o == "row.input").expect("the key was sent");
    assert!(take < input, "the client was demoted before its snapshot, so its key takes the pen first: {ops:?}");
    win.shutdown(Duration::from_millis(500));
}

/// A row stand-in whose driver was changed under the client: it refuses the first `refusals` `row.input`s as from a
/// connection that is not the driver (the wake took the pen, and the window has not read its demotion), and writes the
/// bytes of every input it accepts, answering each after `answer_after`. Returns the ops it was sent, in order, and what it wrote.
fn demoted_unaware_standin(path: &std::path::Path, refusals: usize, answer_after: Duration) -> (Arc<Mutex<Vec<String>>>, Arc<Mutex<Vec<u8>>>) {
    use sot_protocol::codec::{read_frame_blocking_blob, write_frame_blocking_blob};
    use sot_protocol::Frame;
    let listener = std::os::unix::net::UnixListener::bind(path).expect("bind the stand-in");
    let ops = Arc::new(Mutex::new(Vec::new()));
    let written = Arc::new(Mutex::new(Vec::new()));
    let (seen, wrote) = (Arc::clone(&ops), Arc::clone(&written));
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
        let mut out = stream;
        let mut refused = 0;
        while let Ok((frame, blob)) = read_frame_blocking_blob(&mut reader) {
            seen.lock().unwrap().push(frame.op.clone());
            let id = frame.id;
            let mut send = |f: Frame, blob: Option<&[u8]>| write_frame_blocking_blob(&mut out, &f, blob).is_ok();
            let ok = match frame.op.as_str() {
                "row.hello" => {
                    let (pid, created) = sot_capsule::row::self_identity().expect("own identity");
                    send(
                        Frame::res(
                            id,
                            "row.hello",
                            serde_json::json!({"pid": pid, "created": created, "phase": "ready", "run": "run-one", "row": sot_capsule::row::ROW_PROTOCOL}),
                        ),
                        None,
                    )
                }
                "row.attach" => {
                    let mut parser = vt100_ctt::Parser::new(24, 80, 0);
                    parser.process(b"a window that drives");
                    let checkpoint = parser.screen().checkpoint().expect("a checkpoint");
                    send(Frame::res(id, "row.attach", serde_json::json!({"run": "run-one"})), None)
                        && send(
                            Frame::evt(
                                "row.snapshot",
                                serde_json::json!({"last": true, "blob": {"len": checkpoint.len(), "mime": "application/octet-stream"}}),
                            ),
                            Some(&checkpoint),
                        )
                }
                "row.input" if refused < refusals => {
                    refused += 1;
                    send(Frame::res(id, "row.input", serde_json::json!({"error": sot_capsule::row::NOT_DRIVER, "code": "refused"})), None)
                }
                "row.input" => {
                    let bytes = blob.unwrap_or_default();
                    wrote.lock().unwrap().extend_from_slice(&bytes);
                    std::thread::sleep(answer_after);
                    send(Frame::res(id, "row.input", serde_json::json!({"written": bytes.len()})), None)
                }
                _ => send(Frame::res(id, &frame.op, serde_json::json!({})), None),
            };
            if !ok {
                break;
            }
        }
    });
    (ops, written)
}

/// A window's key frame that reaches the row after a wake took the pen, before the window has read its demotion, is
/// refused with nothing written: the window takes the pen back and sends those bytes once, ahead of the next frame.
#[test]
fn a_window_key_refused_because_a_wake_took_the_pen_is_sent_once_after_taking_it_back() {
    use sot_capsule::attach_client::attach::InputOutcome;
    let row = fresh_row();
    let (ops, written) = demoted_unaware_standin(&row_socket_path(&row).unwrap(), 1, Duration::ZERO);
    let mut win = window(&row);
    pump_until(&mut win, "the checkpoint", |c| c.is_checkpointed());
    win.send_input(b"ab");
    win.send_input(b"c");
    // Both frames written, or the time a client that dropped the first one would need to show it.
    let deadline = Instant::now() + Duration::from_secs(3);
    while written.lock().unwrap().len() < 3 && Instant::now() < deadline {
        win.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(*written.lock().unwrap(), b"abc", "the refused bytes were lost, doubled or reordered");
    pump_until(&mut win, "both frames recorded", |c| c.recorded_bytes() == 3);
    assert_eq!(win.last_input_outcome(), Some(InputOutcome::Recorded));
    let ops: Vec<String> = ops.lock().unwrap().iter().filter(|o| o.as_str() == "row.input" || o.as_str() == "row.take").cloned().collect();
    assert_eq!(ops, ["row.input", "row.take", "row.input", "row.input"], "the window did not take the pen back and send again");
    win.shutdown(Duration::from_millis(500));
}

/// A row that refuses every input as not-driver: each frame is tried, the pen taken back and the bytes sent once more, then
/// given up as `RefusedStale`, so the worker never retakes without end and is alive for the next frame.
#[test]
fn a_window_key_the_row_refuses_twice_is_given_up_after_one_retake() {
    use sot_capsule::attach_client::attach::InputOutcome;
    let row = fresh_row();
    let (ops, written) = demoted_unaware_standin(&row_socket_path(&row).unwrap(), usize::MAX, Duration::ZERO);
    let mut win = window(&row);
    pump_until(&mut win, "the checkpoint", |c| c.is_checkpointed());
    win.send_input(b"ab");
    win.send_input(b"c");
    let inputs = |ops: &Arc<Mutex<Vec<String>>>| ops.lock().unwrap().iter().filter(|o| o.as_str() == "row.input").count();
    let deadline = Instant::now() + Duration::from_secs(5);
    while inputs(&ops) < 4 && Instant::now() < deadline {
        win.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
    pump_until(&mut win, "the refusal settled", |c| c.last_input_outcome() == Some(InputOutcome::RefusedStale));
    let ops: Vec<String> = ops.lock().unwrap().iter().filter(|o| o.as_str() == "row.input" || o.as_str() == "row.take").cloned().collect();
    let expected = ["row.input", "row.take", "row.input", "row.take", "row.input", "row.take", "row.input"];
    assert_eq!(ops, expected, "one retake per frame, the first frame's pen already taken, the second's taken at its start");
    assert!(written.lock().unwrap().is_empty(), "a refused frame was written");
    win.shutdown(Duration::from_millis(500));
}

#[test]
fn a_row_socket_path_too_long_ends_the_attach_with_a_named_error() {
    let mut client = window(&"x".repeat(300));
    let deadline = Instant::now() + BOUND;
    while !client.is_dead() {
        client.pump();
        assert!(Instant::now() < deadline, "a path that can never fit was retried: {:?}", client.status_line());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(client.status_line().contains("too long"), "{:?}", client.status_line());
}

struct Supervisor(std::process::Child);
impl Drop for Supervisor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A real supervisor whose agent is `sh -c script`, and the row it serves.
fn supervise(script: &str) -> (Supervisor, tempfile::TempDir, String) {
    let runtime = runtime_dir();
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().join("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_sot-capsule"));
    cmd.arg("supervise")
        .arg(&state_dir)
        .arg("--start")
        .arg("--")
        .args(["/bin/sh", "-c", script])
        .env("SOT_RUNTIME_DIR", &runtime)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let supervisor = Supervisor(cmd.spawn().expect("start a supervisor"));
    let row = sot_platform::host::state_dir::state_dir_hash(&state_dir);
    let socket = sot_capsule::row::socket_path_in(&runtime, &row).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !socket.exists() {
        assert!(Instant::now() < deadline, "the row socket was never bound");
        std::thread::sleep(Duration::from_millis(50));
    }
    (supervisor, dir, row)
}

/// What a worker's sink was given, and how much of its output its owner has acknowledged.
#[derive(Default)]
struct Seen {
    output: usize,
    acked: usize,
    checkpoints: Vec<Instant>,
    statuses: Vec<String>,
}

/// A worker whose owner is the test: a recording sink, and `settle` acknowledging what it has been given, as a pump does.
struct Recorded {
    worker: AttachWorker,
    seen: Arc<Mutex<Seen>>,
}

impl Recorded {
    fn start(row: &str) -> Self {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let sink = {
            let seen = Arc::clone(&seen);
            move |event: WorkerEvent| {
                let mut seen = seen.lock().unwrap();
                match event {
                    WorkerEvent::Output(bytes) => seen.output += bytes.len(),
                    WorkerEvent::Checkpoint { .. } => seen.checkpoints.push(Instant::now()),
                    WorkerEvent::Status(text) => seen.statuses.push(text),
                    WorkerEvent::Terminal(text) => seen.statuses.push(format!("terminal: {text}")),
                }
            }
        };
        let worker = AttachWorker::spawn(PlatformEndpoint::default(), row.to_string(), 80, 24, false, sink).expect("start a worker");
        Self { worker, seen }
    }

    fn checkpoints(&self) -> usize {
        self.seen.lock().unwrap().checkpoints.len()
    }

    fn output(&self) -> usize {
        self.seen.lock().unwrap().output
    }

    fn settle(&self) {
        let mut seen = self.seen.lock().unwrap();
        let fresh = seen.output - seen.acked;
        seen.acked = seen.output;
        drop(seen);
        self.worker.ack_output_consumed(fresh);
    }

    fn wait_for_checkpoints(&self, count: usize) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.checkpoints() < count {
            assert!(Instant::now() < deadline, "no checkpoint number {count}; statuses {:?}", self.seen.lock().unwrap().statuses);
            self.settle();
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// The sink's bound (4 MiB) and what one chunk or an in-flight read may add to it.
const SINK_BOUND: usize = 4 * 1024 * 1024;
const SINK_SLACK: usize = 1024 * 1024;

/// A client off screen is never cut for not being read: past its sink's bound it keeps reading the row and drops the
/// output, so the row's write bound (5 s) never ends its connection; shown again, its next key is recorded, not lost, and
/// it is sent the screen. A client on screen that is not pumped still stops reading at the bound, and is sent no screen
/// after that. While the agent writes, the row resyncs a client whose reader falls 256 frames behind (guarantee 5), which
/// sends it a screen it did not ask for and less output than the agent wrote, so the test waits for the sinks to fill
/// rather than for a time, and counts a parked client's screens from its show. That a parked client asks only once it is
/// shown, and once, is pinned on a quiet row (`a_parked_client_shown_again_asks_for_the_screen_at_once_on_a_quiet_row`).
#[test]
fn a_client_off_screen_and_never_pumped_keeps_its_connection() {
    let (_supervisor, _dir, row) = supervise("exec yes 'an agent that writes without pause'");
    let mut client = window(&row);
    let parked = Recorded::start(&row);
    let stuck = Recorded::start(&row);
    pump_until(&mut client, "attach", |c| c.is_checkpointed() && c.status_line() == "attached");
    parked.wait_for_checkpoints(1);
    stuck.wait_for_checkpoints(1);
    // Parked, as the window's warm pool parks a row it switched away from, and not pumped past the row's write bound.
    // `stuck` stays on screen and is never acknowledged.
    client.set_viewed(false);
    parked.worker.set_viewed(false);
    let parked_at = Instant::now();
    while parked.output() <= SINK_BOUND || stuck.output() <= SINK_BOUND {
        assert!(parked_at.elapsed() < Duration::from_secs(20), "the sinks never filled: parked {}, stuck {}", parked.output(), stuck.output());
        std::thread::sleep(Duration::from_millis(5));
    }
    // Full, `stuck` reads nothing more, so no screen reaches it from here.
    let stuck_screens = stuck.checkpoints();
    // Both full, past the row's write bound.
    std::thread::sleep(Duration::from_secs(6));
    // The bound holds off screen, where the output past it is dropped, and on screen, where reading stops.
    let (off, on) = (parked.output(), stuck.output());
    assert!(off <= SINK_BOUND + SINK_SLACK, "a parked sink held {off} bytes of output");
    assert!(on <= SINK_BOUND + SINK_SLACK, "a client on screen that is not pumped held {on} bytes of output");
    assert_eq!(stuck.checkpoints(), stuck_screens, "a client on screen that stopped reading was sent a screen");
    assert!(!parked.seen.lock().unwrap().statuses.iter().any(|s| s.contains("redialing")), "a parked client was cut");
    // The screens it was sent so far: the attach's and any resync's.
    let screens = parked.checkpoints();
    client.set_viewed(true);
    parked.worker.set_viewed(true);
    client.send_input(b"x");
    let deadline = Instant::now() + Duration::from_secs(10);
    let outcome = loop {
        client.pump();
        if let Some(outcome) = client.last_input_outcome() {
            break outcome;
        }
        assert!(Instant::now() < deadline, "the key was never answered; status {:?}", client.status_line());
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(
        outcome,
        sot_capsule::attach_client::attach::InputOutcome::Recorded,
        "the row cut the client while it was off screen; status {:?}",
        client.status_line()
    );
    // Shown again, it is sent the row's screen.
    parked.wait_for_checkpoints(screens + 1);
}

/// Shown again, a client that dropped output off screen is woken to ask for the screen, so it does not wait out the
/// worker's read tick (250 ms) on a row that has gone quiet, and it asks once. Six workers are shown 40 ms apart, so one
/// that happened to be near its tick does not pass for all. While the agent writes, the row resyncs a parked worker whose
/// reader falls 256 frames behind (guarantee 5), which sends it a screen it did not ask for and less output than the agent
/// wrote: so the agent writes until the test has seen every sink full, the screen a worker asked for is the first after
/// it was shown, and on a quiet row, where nothing is resynced, a screen after that one is one it asked for again.
#[test]
fn a_parked_client_shown_again_asks_for_the_screen_at_once_on_a_quiet_row() {
    let told = tempfile::tempdir().unwrap();
    let stop = told.path().join("stop");
    let script = format!("sleep 2; yes 'a screenful' & while [ ! -e '{}' ]; do sleep 0.05; done; kill $!; exec sleep 600", stop.display());
    let (_supervisor, _dir, row) = supervise(&script);
    let workers: Vec<Recorded> = (0..6).map(|_| Recorded::start(&row)).collect();
    for worker in &workers {
        worker.wait_for_checkpoints(1);
        worker.worker.set_viewed(false);
    }
    // The agent writes after the first attach until every sink is full, and on for a moment, so every worker has dropped
    // output; then it stops.
    let start = Instant::now();
    while workers.iter().any(|w| w.output() <= SINK_BOUND) {
        let outputs: Vec<usize> = workers.iter().map(Recorded::output).collect();
        assert!(start.elapsed() < Duration::from_secs(20), "the agent's output did not fill every parked sink: {outputs:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(200));
    std::fs::write(&stop, b"").unwrap();
    // Quiet: emptied, no sink is given more output for half a second.
    let start = Instant::now();
    loop {
        workers.iter().for_each(Recorded::settle);
        let before: Vec<usize> = workers.iter().map(Recorded::output).collect();
        std::thread::sleep(Duration::from_millis(500));
        if workers.iter().map(Recorded::output).eq(before) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "the agent did not stop writing");
    }
    // Shown 40 ms apart, so their ticks, which the flood's end set together, are met at every phase; each with the number
    // of screens it had been sent before.
    let start = Instant::now();
    let mut shown: Vec<Option<(Instant, usize)>> = vec![None; workers.len()];
    while workers.iter().zip(&shown).any(|(w, s)| s.is_none_or(|(_, screens)| w.checkpoints() <= screens)) {
        assert!(start.elapsed() < Duration::from_secs(10), "a shown client never asked for the screen");
        for (i, worker) in workers.iter().enumerate() {
            if shown[i].is_none() && start.elapsed() >= Duration::from_millis(40 * i as u64) {
                let screens = worker.checkpoints();
                worker.worker.set_viewed(true);
                shown[i] = Some((Instant::now(), screens));
            }
            worker.settle();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let shown: Vec<(Instant, usize)> = shown.into_iter().map(Option::unwrap).collect();
    let slowest = workers
        .iter()
        .zip(&shown)
        .map(|(w, (at, screens))| w.seen.lock().unwrap().checkpoints[*screens].duration_since(*at))
        .max()
        .unwrap();
    assert!(slowest < Duration::from_millis(100), "the screen came {slowest:?} after the client was shown on a quiet row");
    // Past two read ticks, none has asked again.
    let until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until {
        workers.iter().for_each(Recorded::settle);
        std::thread::sleep(Duration::from_millis(1));
    }
    for (worker, (_, screens)) in workers.iter().zip(&shown) {
        assert_eq!(worker.checkpoints(), screens + 1, "a shown client asked for the screen again on a quiet row");
    }
}

/// A client retired while its row is slow to answer the input in flight counts what its worker never took, and the
/// worker then takes none of it: the key counted as lost is never written.
#[test]
fn a_retired_client_writes_nothing_it_counted_as_lost() {
    let row = fresh_row();
    let (_, written) = demoted_unaware_standin(&row_socket_path(&row).unwrap(), 0, Duration::from_millis(400));
    let mut win = window(&row);
    pump_until(&mut win, "the checkpoint", |c| c.is_checkpointed());
    win.send_input(b"a");
    std::thread::sleep(Duration::from_millis(100));
    win.send_input(b"b");
    assert_eq!(win.retire("test"), 1, "the input behind the one in flight");
    // Past the row's answer to the first input, with no shutdown call: the retire alone stopped the worker.
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(*written.lock().unwrap(), b"a", "an input counted as lost was written");
    assert!(win.shutdown(Duration::from_secs(3)), "the worker did not end");
}
