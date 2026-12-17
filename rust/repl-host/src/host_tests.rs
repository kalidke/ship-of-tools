use std::path::Path;
use std::time::Duration;

use tokio::io::AsyncReadExt;

use super::*;

/// The longest a host here may take to end; its child's display alone may take 10 s to start.
const BOUND: Duration = Duration::from_secs(30);

/// A launch in `root` whose julia is a shell script running `body`, its REPL folder `root/repl`.
fn launch(root: &Path, body: &str) -> Launch {
    let julia = root.join("julia");
    sot_platform::test_exec::write_executable(&julia, format!("#!/bin/sh\n{body}\n"));
    let dir = root.join("repl");
    std::fs::create_dir(&dir).expect("the REPL folder");
    Launch {
        dir,
        workspace: "host-tests".into(),
        julia,
        shim: root.to_path_buf(),
        project: root.to_path_buf(),
        survives: false,
        previous_end: None,
    }
}

/// A signal of the test's own, so nothing here ends another test's children.
fn signal() -> &'static Signal {
    Box::leak(Box::new(Signal::new()))
}

/// The host records its child's end and returns: a child that writes 40 lines to its stderr and exits 3 is `died`, with
/// its status and its last 30 stderr lines, in the returned record and in `<dir>/ended`.
#[tokio::test]
async fn a_host_records_its_childs_end_and_exits() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let launch = launch(root.path(), "i=1; while [ $i -le 40 ]; do echo line $i >&2; i=$((i+1)); done; exit 3");
    let ended_at = launch.dir.join("ended");
    let ended = tokio::time::timeout(BOUND, serve(launch, signal(), std::future::pending()))
        .await
        .expect("the host ends with its child");
    assert_eq!(ended.cause, "died", "{ended:?}");
    assert!(ended.status.contains("exit status: 3"), "the child's status: {}", ended.status);
    assert_eq!(ended.stderr_tail.len(), 30, "the last 30 stderr lines: {:?}", ended.stderr_tail);
    assert_eq!(ended.stderr_tail.first().map(String::as_str), Some("line 11"));
    assert_eq!(ended.stderr_tail.last().map(String::as_str), Some("line 40"));
    let written: Ended = serde_json::from_slice(&std::fs::read(ended_at).expect("ended is written")).expect("ended");
    assert_eq!(written, ended, "the record on disk is the one returned");
}

/// A launch's arguments parse back as that launch, with and without its optional parts.
#[test]
fn a_launchs_arguments_parse_back_as_the_launch() {
    let (dir, julia, shim, project) = ("/r/repl".into(), "/j/julia".into(), "/s".into(), "/p".into());
    let mut launch = Launch { dir, workspace: "w".into(), julia, shim, project, survives: true, previous_end: Some("it died".into()) };
    for _ in 0..2 {
        let args: Vec<String> = launch.args().into_iter().map(|arg| arg.into_string().expect("text")).collect();
        let back = Launch::parse(&args).expect("the arguments parse");
        assert_eq!(format!("{back:?}"), format!("{launch:?}"));
        (launch.survives, launch.previous_end) = (false, None);
    }
}

/// A julia that cannot be started is named in the host's record, so the daemon's answer says which.
#[tokio::test]
async fn a_julia_that_cannot_start_is_named_in_the_record() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let mut launch = launch(root.path(), "exit 0");
    launch.julia = root.path().join("no-such-julia");
    let ended = tokio::time::timeout(BOUND, serve(launch, signal(), std::future::pending())).await.expect("the host ends");
    assert_eq!(ended.cause, "spawn_failed");
    assert!(ended.stderr_tail.iter().any(|line| line.contains("no-such-julia")), "{:?}", ended.stderr_tail);
}

/// Whether `pid` names no process (reaped and gone).
pub(super) fn gone(pid: i32) -> bool {
    // SAFETY: signal 0 checks for existence and sends nothing.
    unsafe { libc::kill(pid, 0) == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) }
}

/// The pid a stand-in wrote to `path`, once it has.
pub(super) async fn pid_in(path: &Path) -> i32 {
    let deadline = tokio::time::Instant::now() + BOUND;
    loop {
        if let Some(pid) = std::fs::read_to_string(path).ok().and_then(|text| text.trim().parse().ok()) {
            return pid;
        }
        assert!(tokio::time::Instant::now() < deadline, "no pid in {}", path.display());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A stop ends the host as an asked end does: its child, still running, is ended and reaped, and the cause is `signal`.
#[tokio::test]
async fn a_stop_ends_the_host_and_its_child() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let pid_file = root.path().join("pid");
    let launch = launch(root.path(), &format!("echo $$ > '{}'; exec sleep 300", pid_file.display()));
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let host = tokio::spawn(serve(launch, signal(), async move { let _ = stopped.await; }));
    let pid = pid_in(&pid_file).await;
    assert!(!gone(pid), "the child runs");
    stop.send(()).expect("the host waits for its stop");
    let ended = tokio::time::timeout(BOUND, host).await.expect("the host ends at its stop").expect("the host's task");
    assert_eq!(ended.cause, "signal");
    assert!(gone(pid), "the child is ended and reaped");
}

/// A connection to the host serving `dir`, once its endpoint is bound.
pub(super) async fn connect(dir: &Path) -> tokio::net::UnixStream {
    let path = wire::endpoint(dir).expect("the endpoint's name");
    let deadline = tokio::time::Instant::now() + BOUND;
    loop {
        if let Ok(stream) = tokio::net::UnixStream::connect(&path).await {
            return stream;
        }
        assert!(tokio::time::Instant::now() < deadline, "the host's endpoint never answered");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Writes `op`'s line, as the daemon does, to `lane`.
pub(super) async fn send(lane: &mut tokio::net::UnixStream, op: &str) {
    let line = format!("{}\n", wire::line("req", op, serde_json::json!({})));
    lane.write_all(line.as_bytes()).await.expect("a line to the host");
}

/// Waits until `path` holds `text`, a line a stand-in wrote.
async fn holds(path: &Path, text: &str) {
    let deadline = tokio::time::Instant::now() + BOUND;
    while std::fs::read_to_string(path).map(|got| got.trim_end() != text).unwrap_or(true) {
        assert!(tokio::time::Instant::now() < deadline, "{} never held {text}", path.display());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// `host.end` on the lane ends the host and its child: the cause is `asked`, and the child is ended and reaped.
#[tokio::test]
async fn a_host_end_on_the_lane_ends_the_host_and_its_child() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let pid_file = root.path().join("pid");
    let launch = launch(root.path(), &format!("echo $$ > '{}'; exec sleep 300", pid_file.display()));
    let dir = launch.dir.clone();
    let host = tokio::spawn(serve(launch, signal(), std::future::pending()));
    let pid = pid_in(&pid_file).await;
    send(&mut connect(&dir).await, wire::END).await;
    let ended = tokio::time::timeout(BOUND, host).await.expect("the host ends when asked").expect("the host's task");
    assert_eq!(ended.cause, "asked");
    assert!(gone(pid), "the child is ended and reaped");
}

/// `host.interrupt` reaches the child: a stand-in that traps SIGINT says so, and keeps running. The host answers its
/// endpoint as soon as it has started its child, so the stand-in says when its trap is set: an interrupt before that ends
/// it, as any program that has not yet set one.
#[tokio::test]
async fn a_host_interrupt_reaches_the_child() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let said = root.path().join("said");
    let body = format!("trap 'echo interrupted > \"{0}\"' INT; echo ready > '{0}'; while :; do sleep 0.1; done", said.display());
    let launch = launch(root.path(), &body);
    let dir = launch.dir.clone();
    let host = tokio::spawn(serve(launch, signal(), std::future::pending()));
    let mut lane = connect(&dir).await;
    holds(&said, "ready").await;
    send(&mut lane, wire::INTERRUPT).await;
    holds(&said, "interrupted").await;
    send(&mut lane, wire::END).await;
    let ended = tokio::time::timeout(BOUND, host).await.expect("the host ends when asked").expect("the host's task");
    assert_eq!(ended.cause, "asked", "the interrupt ended nothing");
}

/// A line that is not the host's reaches the child as it is, and a `host.` line the host does not know does not.
#[tokio::test]
async fn a_lane_line_reaches_the_child_as_it_is() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let got = root.path().join("got");
    let launch = launch(root.path(), &format!("read line; printf '%s\\n' \"$line\" > '{}'; exec sleep 300", got.display()));
    let dir = launch.dir.clone();
    let host = tokio::spawn(serve(launch, signal(), std::future::pending()));
    let mut lane = connect(&dir).await;
    send(&mut lane, "host.later").await;
    let request = r#"{"v":1,"id":7,"kind":"req","op":"repl.eval","payload":{"code":"x = 41","eval_id":3}}"#;
    lane.write_all(format!("{request}\n").as_bytes()).await.expect("a request");
    holds(&got, request).await;
    send(&mut lane, wire::END).await;
    tokio::time::timeout(BOUND, host).await.expect("the host ends when asked").expect("the host's task");
}

/// One connection at a time: a new connection closes the one before it.
#[tokio::test]
async fn a_new_connection_closes_the_old() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let launch = launch(root.path(), "exec sleep 300");
    let dir = launch.dir.clone();
    let host = tokio::spawn(serve(launch, signal(), std::future::pending()));
    // The host accepts in the order of the connects, so the old one is accepted, then closed by the new.
    let mut old = connect(&dir).await;
    let mut new = connect(&dir).await;
    let mut byte = [0u8; 1];
    let read = tokio::time::timeout(BOUND, old.read(&mut byte)).await.expect("the old connection is closed");
    assert_eq!(read.expect("an end, not an error"), 0, "the old connection reads its end");
    send(&mut new, wire::END).await;
    tokio::time::timeout(BOUND, host).await.expect("the new connection ends the host").expect("the host's task");
}

/// The arguments name every required flag once, with its value; anything else is refused before the host starts.
#[test]
fn the_arguments_name_every_flag_once() {
    let words = |text: &str| text.split(' ').map(String::from).collect::<Vec<_>>();
    let base = "--dir /r --workspace w --julia /j --shim /s --project /p --survives 1";
    let launch = Launch::parse(&words(&format!("{base} --previous-end gone"))).expect("a whole launch");
    assert_eq!((launch.dir.to_str(), launch.survives, launch.previous_end.as_deref()), (Some("/r"), true, Some("gone")));
    assert!(!Launch::parse(&words(&base.replace("--survives 1", "--survives 0"))).expect("a launch").survives);
    for (case, args) in [
        ("a flag missing", base.replace("--shim /s ", "")),
        ("a flag twice", format!("{base} --dir /q")),
        ("an unknown flag", format!("{base} --later x")),
        ("a flag with no value", format!("{base} --previous-end")),
        ("a value with no flag", format!("{base} x y")),
    ] {
        assert!(Launch::parse(&words(&args)).is_err(), "{case} is refused");
    }
}

/// A daemon's attach: the platform's challenge with the host's exchange, its hello, then `host.go`. The client blocks,
/// so it runs on a blocking thread, and a read past the bound is cancelled.
struct Attached {
    client: Arc<sot_platform::transport::socket_unix::SocketClient>,
    hello: wire::Hello,
    buf: Vec<u8>,
}

async fn attach(dir: &Path) -> Attached {
    use sot_capsule::endpoint::Endpoint as _;
    drop(connect(dir).await);
    let path = wire::endpoint(dir).expect("the endpoint's name");
    let client = Arc::new(sot_platform::transport::connect_own::connect_own(&path).expect("a connection"));
    let challenged = Arc::clone(&client);
    let challenge = tokio::task::spawn_blocking(move || {
        let mut exchange = wire::HostExchange::default();
        let outcome = sot_capsule::endpoint::SocketEndpoint.challenge(&*challenged, &mut exchange, std::time::Instant::now() + BOUND);
        let proven = matches!(outcome, sot_platform::identity::challenge::ChallengeOutcome::Proven(_));
        (proven, exchange.hello().cloned())
    });
    let (proven, hello) = challenge.await.expect("the challenge's thread");
    assert!(proven, "the host is proven by the platform's challenge: {hello:?}");
    let go = format!("{}\n", wire::line("req", wire::GO, serde_json::json!({})));
    client.write_all(go.as_bytes()).expect("host.go");
    Attached { client, hello: hello.expect("the hello"), buf: Vec::new() }
}

impl Attached {
    /// The next line the host writes.
    async fn line(&mut self) -> String {
        let (client, mut buf) = (Arc::clone(&self.client), std::mem::take(&mut self.buf));
        let read = tokio::task::spawn_blocking(move || {
            let mut chunk = vec![0u8; 1 << 16];
            while !buf.contains(&b'\n') {
                let n = client.read(&mut chunk).expect("a read");
                assert!(n > 0, "the host closed the lane");
                buf.extend_from_slice(&chunk[..n]);
            }
            buf
        });
        let Ok(read) = tokio::time::timeout(BOUND, read).await else {
            self.client.cancel();
            panic!("no line from the host within the bound");
        };
        let mut buf = read.expect("the reader's thread");
        let end = buf.iter().position(|&b| b == b'\n').expect("a line");
        self.buf = buf.split_off(end + 1);
        String::from_utf8(buf[..end].to_vec()).expect("text")
    }
}

/// With no daemon attached the host reads its child to the end and keeps at most `QUEUE_BOUND` of droppable lines, and
/// an attach after it gets the run's `done` frame and its `res` though 10 MiB followed them, and a count of the drops.
#[tokio::test]
async fn a_host_keeps_reading_its_child_with_no_daemon_and_keeps_every_runs_end() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let finished = root.path().join("finished");
    let frame = |kind: &str, text: &str| format!(r#"{{"v":1,"id":0,"kind":"evt","op":"repl.frame","payload":{{"eval_id":3,"frame":{{"kind":"{kind}","text":"{text}"}}}}}}"#);
    let body = [
        "x=$(head -c 1048576 /dev/zero | tr '\\0' x); y=$(head -c 9437184 /dev/zero | tr '\\0' y)".to_string(),
        format!("for i in 1 2 3 4 5 6 7 8 9 10; do printf '%s\\n' '{}'; done", frame("stdout", "'\"$x\"'")),
        format!("printf '%s\\n' '{}'", frame("stdout", "'\"$y\"'")),
        format!("printf '%s\\n' '{}'", frame("done", "")),
        r#"printf '%s\n' '{"v":1,"id":5,"kind":"res","op":"repl.eval","payload":{}}'"#.to_string(),
        format!("for i in 1 2 3 4 5 6 7 8 9 10; do printf '%s\\n' '{}'; done", frame("stdout", "'\"$x\"'")),
        format!("touch '{}'; exec sleep 300", finished.display()),
    ];
    let launch = launch(root.path(), &body.join("\n"));
    let dir = launch.dir.clone();
    let host = tokio::spawn(serve(launch, signal(), std::future::pending()));
    let deadline = tokio::time::Instant::now() + BOUND;
    while !finished.exists() {
        assert!(tokio::time::Instant::now() < deadline, "the child was not read to its end with no daemon attached");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut lane = attach(&dir).await;
    assert!(lane.hello.dropped > 0, "the drops are counted: {}", lane.hello.dropped);
    let mut seen = Vec::new();
    while !seen.iter().any(|line: &String| line.contains(r#""kind":"res""#)) {
        let line = lane.line().await;
        assert!(line.len() <= crate::relay::QUEUE_BOUND, "a line over the bound is dropped whole");
        seen.push(line);
    }
    assert!(seen.iter().any(|line| line.contains(r#""kind":"done""#)), "the run's done frame came before its res");
    send(&mut connect(&dir).await, wire::END).await;
    tokio::time::timeout(BOUND, host).await.expect("the host ends when asked").expect("the host's task");
}

/// An attach's hello passes the platform's challenge and names the child's `repl.ready`, the next request id and, in
/// the order they were written, the requests whose `res` no daemon has had; nothing follows it before `host.go`.
#[tokio::test]
async fn a_host_names_the_requests_its_child_has_not_answered() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let ready = r#"{"v":1,"id":0,"kind":"evt","op":"repl.ready","payload":{"julia":"1.13"}}"#;
    let answer = r#"{"v":1,"id":6,"kind":"res","op":"repl.status","payload":{}}"#;
    let body = format!("printf '%s\\n' '{ready}'; read a; read b; printf '%s\\n' '{answer}'; read c; exec sleep 300");
    let launch = launch(root.path(), &body);
    let (dir, project) = (launch.dir.clone(), launch.project.clone());
    let host = tokio::spawn(serve(launch, signal(), std::future::pending()));
    let mut lane = attach(&dir).await;
    assert_eq!((lane.hello.host, lane.hello.version.as_str()), (wire::HOST, env!("CARGO_PKG_VERSION")));
    assert_eq!((lane.hello.project.as_path(), lane.hello.survives), (project.as_path(), false));
    let requests = [
        r#"{"v":1,"id":5,"kind":"req","op":"repl.eval","payload":{"eval_id":3,"code":"sleep(9)"}}"#,
        r#"{"v":1,"id":6,"kind":"req","op":"repl.status","payload":{}}"#,
        r#"{"v":1,"id":7,"kind":"req","op":"repl.eval","payload":{"eval_id":4,"code":"2"}}"#,
    ];
    lane.client.write_all(format!("{}\n", requests.join("\n")).as_bytes()).expect("three requests");
    while !lane.line().await.contains(r#""id":6,"kind":"res""#) {}
    let hello = attach(&dir).await.hello;
    assert_eq!(hello.ready, Some(serde_json::json!({ "julia": "1.13" })));
    assert_eq!(hello.next_id, 8);
    let in_flight: Vec<(u64, &str, Option<u64>)> =
        hello.in_flight.iter().map(|request| (request.id, request.op.as_str(), request.eval_id)).collect();
    assert_eq!(in_flight, [(5, "repl.eval", Some(3)), (7, "repl.eval", Some(4))]);
    send(&mut connect(&dir).await, wire::END).await;
    tokio::time::timeout(BOUND, host).await.expect("the host ends when asked").expect("the host's task");
}

/// `host.detach` (the daemon's end): `host.detached` follows the lines written before it, and what the child writes
/// after it waits for the next attach.
#[tokio::test]
async fn a_detach_follows_the_lines_written_and_keeps_the_rest_for_the_next_attach() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let go = root.path().join("go");
    let frame = |text: &str| format!(r#"{{"v":1,"id":0,"kind":"evt","op":"repl.frame","payload":{{"eval_id":3,"frame":{{"kind":"stdout","text":"{text}"}}}}}}"#);
    let body = format!(
        "printf '%s\\n' '{}'; while [ ! -e '{}' ]; do sleep 0.02; done; printf '%s\\n' '{}'; exec sleep 300",
        frame("before"),
        go.display(),
        frame("after")
    );
    let launch = launch(root.path(), &body);
    let dir = launch.dir.clone();
    let host = tokio::spawn(serve(launch, signal(), std::future::pending()));
    let mut lane = attach(&dir).await;
    assert!(lane.line().await.contains("before"), "the line the child wrote first");
    let detach = format!("{}\n", wire::line("req", wire::DETACH, serde_json::json!({})));
    lane.client.write_all(detach.as_bytes()).expect("host.detach");
    let marker = lane.line().await;
    assert!(marker.contains(wire::DETACHED), "the detach is marked: {marker}");
    std::fs::write(&go, "").expect("the child's go");
    let after = attach(&dir).await.line().await;
    assert!(after.contains("after"), "the next attach gets what followed the detach, and only that: {after}");
    send(&mut connect(&dir).await, wire::END).await;
    tokio::time::timeout(BOUND, host).await.expect("the host ends when asked").expect("the host's task");
}
