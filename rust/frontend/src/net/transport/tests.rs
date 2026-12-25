//! Tests of the connection task: backoff, the host's link, a closed local connection.

use super::steady::read_owned;
use super::*;

#[test]
fn a_down_ssh_host_costs_the_hub_at_most_two_logins_a_minute() {
    let count = |dial: &Dial| {
        let mut redial = redial_for(dial);
        let (mut t, mut n) = (std::time::Duration::ZERO, 0u32);
        while t < std::time::Duration::from_secs(3_600) {
            n += 1;
            t += redial.after(std::time::Duration::ZERO);
        }
        n
    };
    let ssh = Dial::Ssh(sot_topology::ssh_bridge::SshRecipe::new("hub", Some("gamma")).unwrap());
    let n = count(&ssh);
    assert!(n <= 130, "{n} logins per hour on the hub for one down host");
    let n = count(&Dial::Relay(std::path::PathBuf::from(
        "/run/user/1000/sot-host-gamma.sock",
    )));
    assert!(
        n <= 130,
        "{n} relay connects per hour: each one makes the hub log in to the far host"
    );
    let n = count(&Dial::Pipe(std::path::PathBuf::from("/x")));
    assert!(n >= 700, "a local socket keeps its 5 s cap, got {n} probes per hour");
}

/// A daemon that answers every hello and then closes is redialed on the doubling wait, not every 200 ms: an answered
/// hello is not a working connection. The reconnect loop `spawn` runs dials a local endpoint this test serves (an
/// in-process Unix socket, or a named pipe on Windows; the window is lease-exempt) and names, in each `Disconnected` event, the wait it is about
/// to sleep. The first three are 200, 400 and 800 ms: three attempts happened and each wait doubled. The daemon stamps
/// each connection, and the gaps between the first three are at least the 200 and 400 ms the loop reported: it slept
/// what it said. Those are lower bounds, which a slow machine can only widen; the deadline only fails a loop that stops
/// redialing.
#[test]
fn a_daemon_that_answers_the_hello_and_drops_is_redialed_on_the_doubling_wait() {
    use interprocess::local_socket::{tokio::prelude::*, GenericFilePath, ListenerOptions};
    let _env = crate::net::state::test_env::set_test_env();
    #[cfg(windows)]
    let sock_path = std::path::PathBuf::from(format!(r"\\.\pipe\sot-redial-test-{}", std::process::id()));
    #[cfg(not(windows))]
    let sock_path = {
        use std::os::unix::fs::DirBuilderExt;
        let dir = std::path::PathBuf::from(format!("/tmp/sot-redial-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::DirBuilder::new().mode(0o700).create(&dir).expect("private folder");
        dir.join("s.sock")
    };
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let accepts = Arc::new(std::sync::Mutex::new(Vec::new()));
    let stamped = Arc::clone(&accepts);
    rt.block_on(async {
        let name = sock_path.to_str().unwrap().to_fs_name::<GenericFilePath>().unwrap();
        let listener = ListenerOptions::new().name(name).create_tokio().expect("bind test endpoint");
        tokio::spawn(async move {
            while let Ok(conn) = listener.accept().await {
                stamped.lock().unwrap().push(std::time::Instant::now());
                tokio::spawn(async move {
                    let (rx, mut tx) = conn.split();
                    let mut rx = codec::buffered(rx);
                    if let Ok((hello, _)) = codec::read_frame(&mut rx).await {
                        let reply = Frame::res(hello.id, op::HELLO, hello_ok()).with_rev(0);
                        let _ = codec::write_frame(&mut tx, &reply, None).await;
                    }
                    // Both halves drop here: the daemon closes right after its answer.
                });
            }
        });
    });
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let (_out_tx, out_rx) = outgoing_channel();
    let config = TransportConfig { dial: Dial::Pipe(sock_path.clone()), token: None };
    spawn(
        &rt,
        "redial-test".to_string(),
        config,
        evt_tx,
        out_rx,
        NoWindow,
        Arc::new(tokio::sync::Notify::new()),
        sot_topology::link::LinkHandle::default(),
        crate::lease::Leases::new(true, Vec::new()),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut waits: Vec<u64> = Vec::new();
    while waits.len() < 3 {
        match evt_rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
            Ok((_, IncomingEvt::Disconnected { reason, .. })) => {
                let ms = reason.rsplit_once("retry in ").and_then(|(_, rest)| rest.split_once("ms")).and_then(|(n, _)| n.parse().ok());
                waits.push(ms.unwrap_or_else(|| panic!("no wait named in {reason:?}")));
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    rt.shutdown_timeout(std::time::Duration::from_secs(2));
    #[cfg(not(windows))]
    let _ = std::fs::remove_dir_all(sock_path.parent().unwrap());
    println!("redial: waits {waits:?} ms against a daemon that answers the hello and closes");
    assert_eq!(waits, [200, 400, 800], "the reconnect loop's first three waits: an answered hello restarted the doubling, or the loop stopped redialing");
    let accepts = accepts.lock().unwrap().clone();
    let gaps: Vec<std::time::Duration> = accepts.windows(2).map(|w| w[1] - w[0]).collect();
    println!("redial: gaps between connections {gaps:?}");
    assert!(gaps.len() >= 2, "{} connections for three reported waits", accepts.len());
    for (gap, wait) in gaps.iter().zip([200, 400]) {
        assert!(*gap >= std::time::Duration::from_millis(wait), "a gap of {gap:?} after the loop reported a {wait} ms wait: it slept less than it said");
    }
}

/// A host that refused the hello and then stops answering reads unreachable, not "daemon out of date": the first end
/// is a refusal (the `Disconnected` says so), the redial after the daemon is gone is a failed dial (it says not). The
/// reconnect loop `spawn` runs dials an endpoint this test serves once, with a protocol refusal, and then closes.
#[test]
fn a_refusal_and_then_a_failed_dial_are_told_apart() {
    use interprocess::local_socket::{tokio::prelude::*, GenericFilePath, ListenerOptions};
    let _env = crate::net::state::test_env::set_test_env();
    #[cfg(windows)]
    let sock_path = std::path::PathBuf::from(format!(r"\\.\pipe\sot-refusal-test-{}", std::process::id()));
    #[cfg(not(windows))]
    let sock_path = {
        use std::os::unix::fs::DirBuilderExt;
        let dir = std::path::PathBuf::from(format!("/tmp/sot-refusal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::DirBuilder::new().mode(0o700).create(&dir).expect("private folder");
        dir.join("s.sock")
    };
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    rt.block_on(async {
        let name = sock_path.to_str().unwrap().to_fs_name::<GenericFilePath>().unwrap();
        let listener = ListenerOptions::new().name(name).create_tokio().expect("bind test endpoint");
        tokio::spawn(async move {
            if let Ok(conn) = listener.accept().await {
                let (rx, mut tx) = conn.split();
                let mut rx = codec::buffered(rx);
                if let Ok((hello, _)) = codec::read_frame(&mut rx).await {
                    let reply = serde_json::json!({ "error": "protocol mismatch: update the older side", "code": "protocol_mismatch" });
                    let _ = codec::write_frame(&mut tx, &Frame::res(hello.id, op::HELLO, reply).with_rev(0), None).await;
                }
            }
            // The listener drops here: the next dial finds nothing.
        });
    });
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let (_out_tx, out_rx) = outgoing_channel();
    let config = TransportConfig { dial: Dial::Pipe(sock_path.clone()), token: None };
    spawn(
        &rt,
        "refusal-test".to_string(),
        config,
        evt_tx,
        out_rx,
        NoWindow,
        Arc::new(tokio::sync::Notify::new()),
        sot_topology::link::LinkHandle::default(),
        crate::lease::Leases::new(true, Vec::new()),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut ends: Vec<bool> = Vec::new();
    while ends.len() < 2 {
        match evt_rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
            Ok((_, IncomingEvt::Disconnected { refused, .. })) => ends.push(refused),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    rt.shutdown_timeout(std::time::Duration::from_secs(2));
    #[cfg(not(windows))]
    let _ = std::fs::remove_dir_all(sock_path.parent().unwrap());
    assert_eq!(ends, [true, false], "the refusal ends as a refusal, the dial after the daemon is gone does not");
}

// --- The fake daemon, and the host's link handle. ---

#[derive(Clone, Copy)]
struct NoWindow;
impl Redraw for NoWindow {
    fn request_redraw(&self) {}
}

/// A fake daemon on one end of an in-memory stream: answers the first
/// `answered` requests (the hello with `hello_reply`, then the tree.root
/// and preview.get preamble with an `{error}` payload), then falls silent
/// and holds the stream open until `hold` is dropped. `early` is what it
/// writes right after its reply to request `n` (0 the hello, 1 tree.root),
/// before it reads the next request: an event replayed at the hello, or a
/// live one.
async fn run_against_fake_daemon(
    host: &str,
    hello_reply: serde_json::Value,
    early: Vec<(usize, Frame)>,
    answered: usize,
    uplink: Option<Uplink>,
) -> (
    tokio::task::JoinHandle<Result<()>>,
    tokio::task::JoinHandle<()>,
    std::sync::mpsc::Receiver<(HostKey, IncomingEvt)>,
    tokio::sync::oneshot::Sender<()>,
) {
    run_against_fake_daemon_counting(host, hello_reply, early, answered, uplink, Default::default()).await
}

/// A host's link handle and the link its session runs over, as `connect_and_run` hands them to `run_protocol`. The
/// link is a fixture's (its channels go nowhere); the session itself runs over the fake daemon's stream.
type Uplink = (sot_topology::link::LinkHandle, sot_topology::link::Link);

async fn uplink() -> Uplink {
    let made = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (link, _) = crate::net::link_fixture::link_to(std::path::PathBuf::from("/nonexistent/d.sock"), made).await;
    (sot_topology::link::LinkHandle::default(), link)
}

/// A window that counts its wakes.
#[derive(Clone, Default)]
struct CountingWindow(std::sync::Arc<std::sync::atomic::AtomicUsize>);
impl Redraw for CountingWindow {
    fn request_redraw(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// `run_against_fake_daemon` with the window's wakes counted in `window`.
async fn run_against_fake_daemon_counting(
    host: &str,
    hello_reply: serde_json::Value,
    early: Vec<(usize, Frame)>,
    answered: usize,
    uplink: Option<Uplink>,
    window: CountingWindow,
) -> (
    tokio::task::JoinHandle<Result<()>>,
    tokio::task::JoinHandle<()>,
    std::sync::mpsc::Receiver<(HostKey, IncomingEvt)>,
    tokio::sync::oneshot::Sender<()>,
) {
    let (near, far) = tokio::io::duplex(1 << 16);
    let (hold_tx, hold_rx) = tokio::sync::oneshot::channel::<()>();
    let daemon = tokio::spawn(async move {
        let (rx, mut tx) = tokio::io::split(far);
        let mut rx = codec::buffered(rx);
        for n in 0..answered {
            let (req, _) = codec::read_frame(&mut rx).await.unwrap();
            let reply = if n == 0 {
                hello_reply.clone()
            } else {
                serde_json::json!({ "error": "cannot read the default directory", "code": "io" })
            };
            codec::write_frame(&mut tx, &Frame::res(req.id, &req.op, reply).with_rev(0), None).await.unwrap();
            for (_, frame) in early.iter().filter(|(at, _)| *at == n) {
                codec::write_frame(&mut tx, frame, None).await.unwrap();
            }
        }
        let _ = hold_rx.await;
    });
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let host = host.to_string();
    let session = tokio::spawn(async move {
        let (rx, tx) = tokio::io::split(near);
        let (_out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
        let result = run_protocol(
            host.clone(),
            codec::buffered(rx),
            tx,
            None,
            &evt_tx,
            &mut Outbox::new(out_rx),
            &window,
            ResolvedDial::Local,
            uplink.as_ref().map(|(handle, link)| (handle, link)),
        )
        .await;
        result
    });
    (session, daemon, evt_rx, hold_tx)
}

fn hello_ok() -> serde_json::Value {
    serde_json::json!({ "session_id": "sess-1", "revision": 0, "snapshot_pending": false })
}

/// Every event of a session against the fake daemon, as text, once the daemon has answered `answered` requests and
/// then closed: the session's end included.
async fn events_until_the_daemon_closes(host: &str, hello_reply: serde_json::Value, early: Vec<(usize, Frame)>) -> Vec<String> {
    let (session, daemon, evt_rx, hold) = run_against_fake_daemon(host, hello_reply, early, 3, None).await;
    drop(hold);
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), daemon).await.expect("the fake daemon ends");
    let ended = tokio::time::timeout(std::time::Duration::from_secs(5), session).await.expect("the session ends");
    assert!(ended.expect("the session task").is_err(), "the daemon's close ends the session");
    evt_rx.try_iter().map(|(_, e)| format!("{e:?}")).collect()
}

/// A hello reply that names the window's runs still running on the daemon (`repl_running`, by the window's numbers)
/// reopens them: the `Connected` event carries them to the drawer, with what a run a REPL's host carried over a restart
/// printed before (`repl_text`), and the connection waits on each as on any run, so its own end closes them again. A
/// daemon that predates the fields names none, and a connection's end then closes nothing it did not send.
#[tokio::test]
async fn a_hello_naming_runs_still_running_reopens_them_and_an_old_daemon_names_none() {
    let _env = crate::net::state::test_env::set_test_env();
    let mut named = hello_ok();
    named["repl_running"] = serde_json::json!([5]);
    named["repl_text"] = serde_json::json!([{ "eval_id": 5, "text": "gap" }]);
    let mut seen = Vec::new();
    for (host, reply) in [("named-runs", named), ("old-daemon", hello_ok())] {
        let events = events_until_the_daemon_closes(host, reply, Vec::new()).await;
        let reopened = events.iter().any(|e| e.starts_with("Connected") && e.contains("repl_running: [5]"));
        let text = events.iter().any(|e| e.starts_with("Connected") && e.contains(r#"repl_text: [ReplText { eval_id: 5, text: "gap", workspace_id: None }]"#));
        let ended: Vec<&str> = events.iter().filter(|e| e.starts_with("ReplEvalDone")).map(String::as_str).collect();
        println!("hello-runs: {host} -> reopened={reopened} text={text} ended={ended:?}");
        seen.push((host, reopened, text, ended.iter().map(|e| e.contains("eval_id: 5,")).collect::<Vec<_>>()));
    }
    assert_eq!(seen, [("named-runs", true, true, vec![true]), ("old-daemon", false, false, vec![])]);
}

/// The hello's word on whether the daemon posts a person's chat post under their own token reaches the window in the
/// `Connected` event, and a daemon that predates it reads as posting as the app.
#[tokio::test]
async fn a_hello_says_whether_the_daemon_posts_as_the_person_and_an_old_daemon_does_not() {
    let _env = crate::net::state::test_env::set_test_env();
    let mut says = hello_ok();
    says["posts_as_person"] = serde_json::json!(true);
    let mut seen = Vec::new();
    for (host, reply) in [("posts-as-person", says), ("old-daemon-chat", hello_ok())] {
        let events = events_until_the_daemon_closes(host, reply, Vec::new()).await;
        let flagged = events.iter().any(|e| e.starts_with("Connected") && e.contains("posts_as_person: true"));
        seen.push((host, flagged));
    }
    assert_eq!(seen, [("posts-as-person", true), ("old-daemon-chat", false)]);
}

/// The hello's word that the daemon keeps a page place (`keeps_page_slots`) is the window's word that it does: the
/// `Connected` event says so, and a daemon that predates it reads as keeping none, one that answers `takes_shown` but not
/// the new word (the candidate before the places) included.
#[tokio::test]
async fn a_hello_says_whether_the_daemon_keeps_page_places_and_an_old_daemon_does_not() {
    let _env = crate::net::state::test_env::set_test_env();
    let mut says = hello_ok();
    says["keeps_page_slots"] = serde_json::json!(true);
    let mut before_places = hello_ok();
    before_places["takes_shown"] = serde_json::json!(true);
    let mut seen = Vec::new();
    for (host, reply) in [("keeps-places", says), ("old-daemon-places", hello_ok()), ("takes-shown-only", before_places)] {
        let events = events_until_the_daemon_closes(host, reply, Vec::new()).await;
        let flagged = events.iter().any(|e| e.starts_with("Connected") && e.contains("keeps_page_slots: true"));
        seen.push((host, flagged));
    }
    assert_eq!(seen, [("keeps-places", true), ("old-daemon-places", false), ("takes-shown-only", false)]);
}

/// The hello's word that the daemon keeps a session's project (`keeps_projects`) is the window's word that it may send
/// one: the `Connected` event says so, and a daemon that predates it reads as keeping none.
#[tokio::test]
async fn a_hello_says_whether_the_daemon_keeps_projects_and_an_old_daemon_does_not() {
    let _env = crate::net::state::test_env::set_test_env();
    let mut says = hello_ok();
    says["keeps_projects"] = serde_json::json!(true);
    let mut seen = Vec::new();
    for (host, reply) in [("keeps-projects", says), ("old-daemon-projects", hello_ok())] {
        let events = events_until_the_daemon_closes(host, reply, Vec::new()).await;
        let flagged = events.iter().any(|e| e.starts_with("Connected") && e.contains("keeps_projects: true"));
        seen.push((host, flagged));
    }
    assert_eq!(seen, [("keeps-projects", true), ("old-daemon-projects", false)]);
}

/// `workspace.place`'s answer is the row and the project it now has, or the daemon's words; an older daemon's unknown-op
/// error reads as the refusal it is.
#[test]
fn a_place_reply_is_the_row_and_its_project_or_the_daemons_words() {
    let events = std::cell::RefCell::new(Vec::new());
    let emit = |e: IncomingEvt| events.borrow_mut().push(e);
    let res = |payload: serde_json::Value| Frame::res(7, op::WORKSPACE_PLACE, payload);
    on_workspace_place(res(serde_json::json!({"workspace_id": "ws-a", "slug": "a", "project": {"workspace": "ws-1", "node": "Atlas"}})), &emit);
    on_workspace_place(res(serde_json::json!({"workspace_id": "ws-a", "slug": "a"})), &emit);
    on_workspace_place(res(serde_json::json!({"error": "a project's ids are at most 128 characters each", "code": "bad_project"})), &emit);
    on_workspace_place(res(serde_json::json!({"error": "unknown op workspace.place"})), &emit);
    let got: Vec<_> = events.borrow().iter().map(|e| match e {
        IncomingEvt::WorkspacePlaced { result: Ok(i) } => format!("ok {} {:?}", i.workspace_id, i.project.as_ref().map(|p| p.node.as_str())),
        IncomingEvt::WorkspacePlaced { result: Err(m) } => format!("err {m}"),
        other => panic!("unexpected {other:?}"),
    }).collect();
    assert_eq!(got, [
        r#"ok ws-a Some("Atlas")"#.to_string(),
        "ok ws-a None".to_string(),
        "err a project's ids are at most 128 characters each".to_string(),
        "err unknown op workspace.place".to_string(),
    ]);
}

/// `workspace.create`'s answer says whether the project's chat existed (wire guarantee 22): an answer without the word is
/// a session made, and one that carries it names the session that was there.
#[test]
fn a_create_reply_says_whether_the_projects_chat_existed() {
    let seen = std::cell::RefCell::new(Vec::new());
    let emit = |e: IncomingEvt| match e {
        IncomingEvt::WorkspaceCreated { result: Ok(i) } => seen.borrow_mut().push((i.workspace_id, i.existed)),
        other => panic!("unexpected {other:?}"),
    };
    let res = |extra: serde_json::Value| {
        let mut base = serde_json::json!({"workspace_id": "ws-a", "slug": "a", "label": "a", "project_root": "/p", "session_name": "s"});
        base.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        Frame::res(3, op::WORKSPACE_CREATE, base)
    };
    on_workspace_create(res(serde_json::json!({})), &emit);
    on_workspace_create(res(serde_json::json!({"existed": true})), &emit);
    assert_eq!(*seen.borrow(), [("ws-a".to_string(), false), ("ws-a".to_string(), true)]);
}

/// A hello that carries the state of the daemon's update gives it to the window as the one typed event, right after
/// that connection's `Connected`. A daemon that predates the field gives none, and neither does a hello whose field is
/// no state: both still connect.
#[tokio::test]
async fn a_hello_with_an_update_state_emits_it_after_connected_and_an_old_daemons_emits_none() {
    let _env = crate::net::state::test_env::set_test_env();
    let mut says = hello_ok();
    says["update"] = serde_json::json!({"phase": "ready", "version": "0.7.4", "detail": "applies at the next start"});
    let mut garbled = hello_ok();
    garbled["update"] = serde_json::json!({"phase": 7});
    let mut seen = Vec::new();
    for (host, reply) in [("update-state", says), ("update-old-daemon", hello_ok()), ("update-garbled", garbled)] {
        let events = events_until_the_daemon_closes(host, reply, Vec::new()).await;
        let connected = events.iter().position(|e| e.starts_with("Connected")).expect("the hello was accepted");
        let updates: Vec<(usize, bool)> = events
            .iter()
            .enumerate()
            .filter(|(_, e)| e.starts_with("Update"))
            .map(|(at, e)| (at - connected, e.contains("phase: Ready") && e.contains("version: \"0.7.4\"")))
            .collect();
        seen.push((host, updates));
    }
    assert_eq!(seen, [("update-state", vec![(1, true)]), ("update-old-daemon", vec![]), ("update-garbled", vec![])]);
}

/// The accepted hello sets the connection's `takes_drawing`, `draws_pages` and `posts_plain_text` each from what the
/// daemon said; a hello without a field leaves it false. An earlier release's hello (a drawing taken, no word on plain
/// text or on pages) tells them apart: the window may send it a picture's drawing and must not post to it or send it a
/// page's.
#[test]
fn the_accepted_hello_sets_whether_the_connection_takes_a_drawing_and_posts_plain_text() {
    let _env = crate::net::state::test_env::set_test_env();
    let with = |drawing: bool, plain: bool| {
        let mut says = hello_ok();
        if drawing {
            says["takes_drawing"] = serde_json::json!(true);
        }
        if plain {
            says["posts_plain_text"] = serde_json::json!(true);
        }
        // the word on pages is told apart from both: it is said exactly when the two others differ
        if drawing != plain {
            says["draws_pages"] = serde_json::json!(true);
        }
        says
    };
    for (reply, want) in [(with(true, true), (true, true)), (with(false, false), (false, false)), (with(true, false), (true, false)), (with(false, true), (false, true))] {
        let host: HostKey = "takes-drawing".to_string();
        let mut session = SessionState { host: host.clone(), memory: crate::net::state::SessionMemory::fresh(), gate: StateSaveGate::new(), takes_drawing: !want.0, draws_pages: want.0 == want.1, posts_plain_text: !want.1, serves_page_words: false, takes_page_words: false, takes_shown: false, counted: false };
        accept_hello(Frame::res(1, op::HELLO, reply), &host, &mut session, ResolvedDial::Local, &|_| {}, &NoWindow).unwrap();
        assert_eq!((session.takes_drawing, session.posts_plain_text, session.draws_pages), (want.0, want.1, want.0 != want.1));
    }
}

/// The accepted hello sets the connection's `serves_page_words` from what the daemon said; a hello without the field
/// leaves it false, so a window sends no words request to an older daemon.
#[test]
fn the_accepted_hello_sets_whether_the_connection_serves_page_words() {
    let _env = crate::net::state::test_env::set_test_env();
    for says in [true, false] {
        let mut reply = hello_ok();
        if says {
            reply["serves_page_words"] = serde_json::json!(true);
        }
        let host: HostKey = "serves-words".to_string();
        let mut session = SessionState { host: host.clone(), memory: crate::net::state::SessionMemory::fresh(), gate: StateSaveGate::new(), takes_drawing: false, draws_pages: false, posts_plain_text: false, serves_page_words: !says, takes_page_words: false, takes_shown: false, counted: false };
        accept_hello(Frame::res(1, op::HELLO, reply), &host, &mut session, ResolvedDial::Local, &|_| {}, &NoWindow).unwrap();
        assert_eq!(session.serves_page_words, says);
    }
}

/// The accepted hello sets the connection's `takes_page_words` from what the daemon said, apart from `serves_page_words`
/// (a release that serves a page's words reads no selected words); a hello without the field leaves it false.
#[test]
fn the_accepted_hello_sets_whether_the_connection_takes_page_words() {
    let _env = crate::net::state::test_env::set_test_env();
    for says in [true, false] {
        let mut reply = hello_ok();
        reply["serves_page_words"] = serde_json::json!(true);
        if says {
            reply["takes_page_words"] = serde_json::json!(true);
        }
        let host: HostKey = "takes-words".to_string();
        let mut session = SessionState { host: host.clone(), memory: crate::net::state::SessionMemory::fresh(), gate: StateSaveGate::new(), takes_drawing: false, draws_pages: false, posts_plain_text: false, serves_page_words: false, takes_page_words: !says, takes_shown: false, counted: false };
        accept_hello(Frame::res(1, op::HELLO, reply), &host, &mut session, ResolvedDial::Local, &|_| {}, &NoWindow).unwrap();
        assert_eq!((session.serves_page_words, session.takes_page_words), (true, says));
    }
}

/// The accepted hello sets the connection's `takes_shown` from what the daemon said; a hello without the field leaves it false.
#[test]
fn the_accepted_hello_sets_whether_the_connection_takes_a_shown_report() {
    let _env = crate::net::state::test_env::set_test_env();
    for says in [true, false] {
        let mut reply = hello_ok();
        if says {
            reply["takes_shown"] = serde_json::json!(true);
        }
        let host: HostKey = "takes-shown".to_string();
        let mut session = SessionState { host: host.clone(), memory: crate::net::state::SessionMemory::fresh(), gate: StateSaveGate::new(), takes_drawing: false, draws_pages: false, posts_plain_text: false, serves_page_words: false, takes_page_words: false, takes_shown: !says, counted: false };
        accept_hello(Frame::res(1, op::HELLO, reply), &host, &mut session, ResolvedDial::Local, &|_| {}, &NoWindow).unwrap();
        assert_eq!(session.takes_shown, says);
    }
}

/// Every frame the daemon writes while the window waits on either step of its connect preamble reaches its handler, as
/// in the steady loop: an event replayed after the hello and a REPL run's output, written before the tree.root reply
/// (step 0) or before the preview.get reply (step 1), arrive, and each preamble reply is still read as its own
/// (neither comes back later as an event).
#[tokio::test]
async fn frames_written_before_a_preamble_reply_reach_their_handlers() {
    let _env = crate::net::state::test_env::set_test_env();
    for step in [0, 1] {
        let early = vec![
            (step, Frame::evt("tree.invalidate", serde_json::json!({ "workspace_id": null })).with_rev(1)),
            (step, Frame::evt(op::REPL_FRAME, serde_json::json!({ "eval_id": 5, "frame": { "kind": "stdout", "text": "early" } }))),
        ];
        let events = events_until_the_daemon_closes("preamble-early", hello_ok(), early).await;
        println!("preamble-early: step {step} events={events:?}");
        let has = |prefix: &str| events.iter().any(|e| e.starts_with(prefix));
        let delivered = (has("Event { op: \"tree.invalidate\""), has("ReplFrameStreamed { eval_id: 5"));
        let stray = (has("Event { op: \"tree.root\""), has("Event { op: \"preview.get\""));
        let want = ((true, true), (false, false));
        assert_eq!((delivered, stray), want, "step {step}: (replayed and live frames delivered), (a preamble reply read late)");
    }
}

/// A daemon that tells its counts while the window waits on either step of its preamble, as a hub that holds counts does right
/// after the hello, takes a seen: the window's first one is written.
#[tokio::test]
async fn counts_told_before_a_preamble_reply_let_a_seen_out() {
    let _env = crate::net::state::test_env::set_test_env();
    for step in [0, 1] {
        let (near, far) = tokio::io::duplex(1 << 16);
        let (evt_tx, evt_rx) = std::sync::mpsc::channel();
        let (out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
        let session = tokio::spawn(async move {
            let (rx, tx) = tokio::io::split(near);
            run_protocol("preamble-counts".to_string(), codec::buffered(rx), tx, None, &evt_tx, &mut Outbox::new(out_rx), &CountingWindow::default(), ResolvedDial::Local, None).await
        });
        let (rx, mut tx) = tokio::io::split(far);
        let mut rx = codec::buffered(rx);
        for n in 0..3 {
            let (req, _) = codec::read_frame(&mut rx).await.unwrap();
            let reply = if n == 0 { hello_ok() } else { serde_json::json!({ "error": "cannot read the default directory", "code": "io" }) };
            codec::write_frame(&mut tx, &Frame::res(req.id, &req.op, reply), None).await.unwrap();
            if n == step {
                codec::write_frame(&mut tx, &Frame::evt(op::CHAT_COUNTS, serde_json::json!({ "channels": [] })), None).await.unwrap();
            }
        }
        let seen = serde_json::json!({ "target": { "row": "r", "workspace": "T1", "channel": "C1" }, "ts": "1700000000.000100" });
        out_tx.send(OutgoingReq::ChatSeen { req: serde_json::from_value(seen).unwrap() }).unwrap();
        out_tx.send(OutgoingReq::ChatResolve { row: "r".into() }).unwrap();
        let (req, _) = tokio::time::timeout(std::time::Duration::from_secs(5), codec::read_frame(&mut rx)).await.expect("a request reaches the daemon").unwrap();
        assert_eq!(req.op, op::CHAT_SEEN, "step {step}: the first frame written after the preamble");
        assert!(evt_rx.try_iter().any(|(_, e)| matches!(e, IncomingEvt::ChatCounts(_))), "step {step}: the counts reached the window");
        session.abort();
    }
}

/// The window is woken for each frame handled during the preamble, and for each preamble step's reply, a refused one
/// included, as the steady loop wakes it: a frame handled in silence waits on the screen until something else wakes it.
/// Against a daemon that refuses both steps the wakes are the hello's, one per refused step, and one per early frame.
#[tokio::test]
async fn the_preamble_wakes_the_window_for_each_frame_and_each_reply() {
    let _env = crate::net::state::test_env::set_test_env();
    let mut wakes = Vec::new();
    for early in [Vec::new(), vec![
        (0, Frame::evt("tree.invalidate", serde_json::json!({ "workspace_id": null })).with_rev(1)),
        (0, Frame::evt(op::REPL_FRAME, serde_json::json!({ "eval_id": 5, "frame": { "kind": "stdout", "text": "early" } }))),
    ]] {
        let window = CountingWindow::default();
        let (session, daemon, _evt_rx, hold) =
            run_against_fake_daemon_counting("preamble-wakes", hello_ok(), early, 3, None, window.clone()).await;
        drop(hold);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), daemon).await.expect("the fake daemon ends");
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), session).await.expect("the session ends");
        wakes.push(window.0.load(std::sync::atomic::Ordering::SeqCst));
    }
    assert_eq!(wakes, [3, 5], "(no early frame), (two early frames): the hello, two refused steps, and each early frame");
}

/// fe-net: the host's link handle is up from an accepted hello, so the host's pages and rows open channels only on a
/// session the daemon admitted, and down by the time the session has ended.
#[tokio::test]
async fn the_link_is_up_after_an_accepted_hello_and_down_when_the_session_ends() {
    let _env = crate::net::state::test_env::set_test_env();
    let (handle, link) = uplink().await;
    let watched = handle.clone();
    assert!(!watched.is_up(), "down before the session");
    let (session, daemon, evt_rx, hold) =
        run_against_fake_daemon("link-up-down", hello_ok(), Vec::new(), 3, Some((handle, link))).await;
    let t0 = std::time::Instant::now();
    while evt_rx.try_recv().map_or(true, |(_, e)| !matches!(e, IncomingEvt::Connected { .. })) {
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "no Connected event");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(watched.is_up(), "an accepted hello puts the host's link up");
    drop(hold);
    tokio::time::timeout(std::time::Duration::from_secs(30), daemon)
        .await
        .expect("the fake daemon's end within 30 s")
        .unwrap();
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), session).await.unwrap().unwrap();
    assert!(result.is_err(), "the daemon closing ends the session");
    assert!(!watched.is_up(), "the link is down by the time run_protocol has returned");
}

/// A refused hello never puts the host's link up: the session ends with the refusal, and the link with it.
#[tokio::test]
async fn a_refused_hello_leaves_the_link_down() {
    let _env = crate::net::state::test_env::set_test_env();
    let (handle, link) = uplink().await;
    let watched = handle.clone();
    let reply = serde_json::json!({ "error": "protocol skew", "code": "protocol_mismatch" });
    let (session, _daemon, _evt_rx, _hold) =
        run_against_fake_daemon("link-refused", reply, Vec::new(), 1, Some((handle, link))).await;
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), session).await.unwrap().unwrap();
    assert!(result.unwrap_err().is::<HelloRefused>());
    assert!(!watched.is_up(), "a refusal opens nothing on the link");
}

/// ADR 0049 `## User isolation`: a daemon's refusal reaches the person whatever its code. The blocking screen shows
/// the daemon's own message, and a version skew its built "update needed" body.
#[tokio::test]
async fn a_refused_hello_is_shown_whatever_its_code() {
    let _env = crate::net::state::test_env::set_test_env();
    for (code, error) in [
        ("os_user_conflict", "host h said hello to this daemon first as another OS account"),
        ("identity_missing", "a hello must name its host and the OS account it runs as"),
        ("unauthenticated", "send a hello first"),
        ("protocol_mismatch", "protocol mismatch: update the older side"),
    ] {
        let reply = serde_json::json!({ "error": error, "code": code });
        let (session, _daemon, evt_rx, _hold) =
            run_against_fake_daemon("hello-refused", reply, Vec::new(), 1, None).await;
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), session).await.unwrap().unwrap();
        assert!(result.unwrap_err().is::<HelloRefused>(), "{code}");
        let mut shown = None;
        while let Ok((_, evt)) = evt_rx.try_recv() {
            if let IncomingEvt::HelloRefused { message } = evt {
                shown = Some(message);
            }
        }
        let shown = shown.unwrap_or_else(|| panic!("{code}: the refusal never reached the chrome"));
        if code == "protocol_mismatch" {
            assert!(shown.contains("out of date"), "{shown}");
        } else {
            assert_eq!(shown, error, "{code}");
        }
    }
}

#[tokio::test]
async fn a_tree_root_error_reply_does_not_end_the_session() {
    let _env = crate::net::state::test_env::set_test_env();
    let (handle, link) = uplink().await;
    let watched = handle.clone();
    let (session, _daemon, _evt_rx, _hold) =
        run_against_fake_daemon("link-tree-root", hello_ok(), Vec::new(), 3, Some((handle, link))).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert!(!session.is_finished(), "the session must still be connected after 1 s");
    assert!(watched.is_up());
    session.abort();
    let _ = session.await;
}

/// An old daemon answers an op it does not know with the generic unknown-op payload (server/dispatch.rs: only
/// `error`, the op echoed). That ends the one request as outcome `unsupported`, the connection stays up, and the next
/// request on it gets its ordinary answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_op_reply_ends_only_that_request_as_unsupported() {
    let _env = crate::net::state::test_env::set_test_env();
    let (near, far) = tokio::io::duplex(1 << 16);
    let daemon = tokio::spawn(async move {
        let (rx, mut tx) = tokio::io::split(far);
        let mut rx = codec::buffered(rx);
        for n in 0..5 {
            let (req, _) = codec::read_frame(&mut rx).await.unwrap();
            let reply = match n {
                0 => hello_ok(),
                1 | 2 => serde_json::json!({ "error": "cannot read the default directory", "code": "io" }),
                3 => serde_json::json!({ "error": format!("unknown op: {}", req.op) }),
                _ => serde_json::json!({ "outcome": "sent", "detail": "the marked line and Enter were recorded" }),
            };
            codec::write_frame(&mut tx, &Frame::res(req.id, &req.op, reply).with_rev(0), None).await.unwrap();
        }
        std::future::pending::<()>().await
    });
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let (out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
    let session = tokio::spawn(async move {
        let (rx, tx) = tokio::io::split(near);
        run_protocol("old-daemon".into(), codec::buffered(rx), tx, None, &evt_tx, &mut Outbox::new(out_rx), &NoWindow, ResolvedDial::Local, None).await
    });
    let reply = |line: &str| OutgoingReq::PageReply { workspace_id: "w".into(), handle: "repo__box".into(), line: line.into() };
    // A reply queued before the connection's hello belongs to an earlier connection: send once it is connected.
    loop {
        if let (_, IncomingEvt::Connected { .. }) = evt_rx.recv_timeout(std::time::Duration::from_secs(10)).expect("Connected") {
            break;
        }
    }
    let mut replied = Vec::new();
    for line in ["first", "second"] {
        out_tx.send(reply(line)).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match evt_rx.recv_timeout(left).expect("a page.reply answer") {
                (_, IncomingEvt::PageReplied { outcome, detail, .. }) => {
                    replied.push((outcome, detail));
                    break;
                }
                _ => {}
            }
        }
    }
    assert_eq!(
        replied,
        [
            ("unsupported".to_string(), "unknown op: page.reply".to_string()),
            ("sent".to_string(), "the marked line and Enter were recorded".to_string()),
        ]
    );
    assert!(!session.is_finished(), "the connection goes on serving");
    session.abort();
    daemon.abort();
}

/// Every reply the connect path waits for arrives within `SSH_LOGIN_BOUND`, or the attempt ends with an error
/// naming its step; `spawn` shows that error as the `Disconnected` reason, and the status line as `disconnected ·
/// <reason>`. The daemon falls silent after answering `answered` requests: before the hello's reply, before
/// tree.root's, before preview.get's. On a paused clock the bound runs at its real 30 s; a read with no bound never
/// returns, and the row fails at twice the bound.
#[tokio::test(start_paused = true)]
async fn a_daemon_that_falls_silent_during_connect_ends_the_attempt_naming_the_step() {
    let _env = crate::net::state::test_env::set_test_env();
    // The fe-net charter promises 30 s: `SSH_LOGIN_BOUND`.
    let bound = sot_topology::ssh_bridge::SSH_LOGIN_BOUND;
    assert_eq!(bound, std::time::Duration::from_secs(30));
    for (answered, step) in [(0, "hello"), (1, "tree.root"), (2, "preview.get")] {
        let started = tokio::time::Instant::now();
        let (session, _daemon, evt_rx, _hold) =
            run_against_fake_daemon("connect-silent", hello_ok(), Vec::new(), answered, None).await;
        let waited = bound * 2;
        let result = tokio::time::timeout(waited, session)
            .await
            .unwrap_or_else(|_| panic!("silent before the {step} reply: still waiting after {waited:?}"))
            .unwrap();
        let elapsed = started.elapsed();
        let err = format!("{:#}", result.expect_err("a silent daemon cannot end the attempt in success"));
        assert_eq!(err, format!("{step} reply timed out after {bound:?}"));
        let late = std::time::Duration::from_secs(1);
        assert!(elapsed >= bound && elapsed < bound + late, "{step}: ended after {elapsed:?}");
        let connected =
            std::iter::from_fn(|| evt_rx.try_recv().ok()).any(|(_, e)| matches!(e, IncomingEvt::Connected { .. }));
        assert_eq!(connected, answered > 0, "{step}: Connected is shown exactly when the hello was answered");
        println!("connect-silent: silent before the {step} reply -> \"{err}\" after {elapsed:?}");
    }
}





// --- fe-net: one login per remote host. ---

/// A fake daemon on one connection the far router made: a control session's hello is answered and every request after
/// it (a ping with `ok`, anything else with an error); a handoff's `proxy.connect` or `lane.connect` is answered as the
/// daemon's handlers answer it, and the connection then ends.
#[cfg(unix)]
async fn fake_far_daemon(conn: tokio::io::DuplexStream) {
    let (rx, mut tx) = tokio::io::split(conn);
    let mut rx = codec::buffered(rx);
    let Ok((hello, _)) = codec::read_frame(&mut rx).await else { return };
    // It posts plain text, so the chat post this test sends is written.
    let hello_res = serde_json::json!({ "session_id": "sess-1", "revision": 0, "snapshot_pending": false, "posts_plain_text": true });
    if codec::write_frame(&mut tx, &Frame::res(hello.id, op::HELLO, hello_res).with_rev(0), None).await.is_err() {
        return;
    }
    if hello.payload["role"] == sot_protocol::HANDOFF_ROLE {
        if let Ok((req, _)) = codec::read_frame(&mut rx).await {
            let reply = if req.op == op::PROXY_CONNECT { serde_json::json!({ "ok": true }) } else { serde_json::json!({ "ok": true, "pid": 1, "created": 1 }) };
            let _ = codec::write_frame(&mut tx, &Frame::res(req.id, &req.op, reply), None).await;
        }
        return;
    }
    while let Ok((req, _)) = codec::read_frame(&mut rx).await {
        let reply = match req.op.as_str() {
            op::PING => serde_json::json!({ "ok": true }),
            op::CHAT_RESOLVE => serde_json::json!({ "state": "unmapped" }),
            _ => serde_json::json!({ "error": "not here", "code": "io" }),
        };
        if codec::write_frame(&mut tx, &Frame::res(req.id, &req.op, reply), None).await.is_err() {
            return;
        }
    }
}

/// fe-net and topology 5: a remote host costs the window one login for its control connection, two page connections
/// and three lane dials, and its chat adds neither (M7). The host is reached through a hub relay socket this test serves, where each connection is one
/// hub-to-far login; behind it a far router in this process carries the link's channels to a fake daemon.
#[cfg(unix)]
#[test]
fn a_remote_host_costs_one_login_for_control_pages_and_rows() {
    use interprocess::local_socket::{tokio::prelude::*, GenericFilePath, ListenerOptions};
    use sot_capsule::endpoint::Endpoint;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let _env = crate::net::state::test_env::set_test_env();
    let sock_path = {
        use std::os::unix::fs::DirBuilderExt;
        let dir = std::path::PathBuf::from(format!("/tmp/sot-one-login-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::DirBuilder::new().mode(0o700).create(&dir).expect("private folder");
        dir.join("sot-host-far.sock")
    };
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let logins = Arc::new(AtomicUsize::new(0));
    let channels = Arc::new(AtomicUsize::new(0));
    rt.block_on(async {
        let name = sock_path.to_str().unwrap().to_fs_name::<GenericFilePath>().unwrap();
        let listener = ListenerOptions::new().name(name).create_tokio().expect("bind the relay stand-in");
        let (logins, channels) = (logins.clone(), channels.clone());
        tokio::spawn(async move {
            while let Ok(conn) = listener.accept().await {
                logins.fetch_add(1, Ordering::SeqCst);
                let (control, far) = tokio::io::duplex(1 << 16);
                tokio::spawn(fake_far_daemon(far));
                let channels = channels.clone();
                let connect: sot_topology::link::router::Connector = Arc::new(move || {
                    channels.fetch_add(1, Ordering::SeqCst);
                    let (near, far) = tokio::io::duplex(1 << 16);
                    tokio::spawn(fake_far_daemon(far));
                    Box::pin(async move { Ok(Box::new(near) as Box<dyn sot_topology::link::router::Duplex>) })
                });
                tokio::spawn(crate::net::link_fixture::route(conn, Box::new(control), connect));
            }
        });
    });
    let handle = sot_topology::link::LinkHandle::default();
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let (out_tx, out_rx) = outgoing_channel();
    let config = TransportConfig { dial: Dial::Relay(sock_path.clone()), token: None };
    spawn(&rt, "one-login".to_string(), config, evt_tx, out_rx, NoWindow, Arc::new(tokio::sync::Notify::new()), handle.clone(), crate::lease::Leases::new(true, Vec::new()));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match evt_rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
            Ok((_, IncomingEvt::Connected { .. })) => break,
            Ok((_, IncomingEvt::Disconnected { reason, .. })) => panic!("the control session over the link ended: {reason}"),
            Ok(_) => {}
            Err(_) => panic!("no Connected over the link within 10 s"),
        }
    }
    while !handle.is_up() {
        assert!(std::time::Instant::now() < deadline, "the host's link never came up");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    rt.block_on(async {
        for _ in 0..2 {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let _client = tokio::net::TcpStream::connect(listener.local_addr().unwrap()).await.unwrap();
            let (browser, _) = listener.accept().await.unwrap();
            let answer = tokio::time::timeout(std::time::Duration::from_secs(10), crate::pages::pipe_one(browser, &handle, 7000, None)).await.expect("the page connection ends");
            assert!(matches!(answer, Ok(crate::pages::Answer::Piped)), "a page over the link: {answer:?}");
        }
        for n in 0..3 {
            let endpoint = sot_topology::lane_client::DaemonLaneEndpoint::new(sot_topology::lane_client::LaneDial::Link(handle.clone()), None);
            let dialed = tokio::task::spawn_blocking(move || endpoint.connect_row_unchallenged(&format!("row-{n}")).map(|_| ())).await.unwrap();
            assert!(dialed.is_ok(), "a lane dial over the link: {:?}", dialed.err());
        }
    });
    // Chat is requests on the same control connection: three more requests, three answers, no login or channel.
    let target: sot_protocol::ops::ChatTarget = serde_json::from_value(serde_json::json!({ "row": "r", "workspace": "T1", "channel": "C1" })).unwrap();
    let post = serde_json::json!({ "target": target, "kind": "person", "name": "n", "text": "t" });
    out_tx.send(OutgoingReq::ChatResolve { row: "r".into() }).unwrap();
    out_tx.send(OutgoingReq::ChatWatch { target }).unwrap();
    out_tx.send(OutgoingReq::ChatPost { req: serde_json::from_value(post).unwrap() }).unwrap();
    let mut answered = Vec::new();
    while answered.len() < 3 {
        match evt_rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
            Ok((_, IncomingEvt::Chat(evt))) => answered.push(format!("{evt:?}")),
            Ok(_) => {}
            Err(_) => panic!("chat answers over the link within 10 s, got {answered:?}"),
        }
    }
    assert!(answered[0].contains("Resolved") && answered[0].contains("Done(Unmapped)"), "{answered:?}");
    println!("one login: logins={} channels={}", logins.load(Ordering::SeqCst), channels.load(Ordering::SeqCst));
    assert_eq!(logins.load(Ordering::SeqCst), 1, "control, two pages and three rows cost one login");
    assert_eq!(channels.load(Ordering::SeqCst), 5, "each page connection and each lane dial is a channel");
    rt.shutdown_timeout(std::time::Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(sock_path.parent().unwrap());
}

/// M6: an older daemon answers a chat op with its generic unknown-op answer. That ends only that request, as
/// unsupported, and the connection goes on: an ordinary request after it, and a chat request the daemon does know,
/// get their own answers.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn old_daemon_chat_refusal_preserves_other_requests() {
    let _env = crate::net::state::test_env::set_test_env();
    let (near, far) = tokio::io::duplex(1 << 16);
    let daemon = tokio::spawn(async move {
        let (rx, mut tx) = tokio::io::split(far);
        let mut rx = codec::buffered(rx);
        for n in 0..6 {
            let (req, _) = codec::read_frame(&mut rx).await.unwrap();
            let reply = match (n, req.op.as_str()) {
                (0, _) => hello_ok(),
                (_, op::CHAT_WATCH) => serde_json::json!({ "error": "unknown op: chat.watch" }),
                (_, op::CHAT_RESOLVE) => serde_json::json!({ "state": "unmapped" }),
                (_, op::PAGE_REPLY) => serde_json::json!({ "outcome": "sent", "detail": "recorded" }),
                _ => serde_json::json!({ "error": "cannot read the default directory", "code": "io" }),
            };
            codec::write_frame(&mut tx, &Frame::res(req.id, &req.op, reply).with_rev(0), None).await.unwrap();
        }
        std::future::pending::<()>().await
    });
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let (out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
    let session = tokio::spawn(async move {
        let (rx, tx) = tokio::io::split(near);
        run_protocol("old-chat".into(), codec::buffered(rx), tx, None, &evt_tx, &mut Outbox::new(out_rx), &NoWindow, ResolvedDial::Local, None).await
    });
    let target: sot_protocol::ops::ChatTarget =
        serde_json::from_value(serde_json::json!({ "row": "r", "workspace": "T1", "channel": "C1" })).unwrap();
    loop {
        if let (_, IncomingEvt::Connected { .. }) = evt_rx.recv_timeout(std::time::Duration::from_secs(10)).expect("Connected") {
            break;
        }
    }
    out_tx.send(OutgoingReq::ChatWatch { target }).unwrap();
    out_tx.send(OutgoingReq::PageReply { workspace_id: "w".into(), handle: "repo__box".into(), line: "l".into() }).unwrap();
    out_tx.send(OutgoingReq::ChatResolve { row: "r".into() }).unwrap();
    let mut answers = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while answers.len() < 3 {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match evt_rx.recv_timeout(left).expect("the three answers") {
            (_, IncomingEvt::Chat(evt)) => answers.push(format!("{evt:?}")),
            (_, IncomingEvt::PageReplied { outcome, .. }) => answers.push(outcome),
            _ => {}
        }
    }
    assert!(answers[0].contains("Watched") && answers[0].contains("Unsupported"), "{answers:?}");
    assert_eq!(answers[1], "sent");
    assert!(answers[2].contains("Resolved") && answers[2].contains("Done(Unmapped)"), "{answers:?}");
    assert!(!session.is_finished(), "the connection goes on serving");
    session.abort();
    daemon.abort();
}

// --- Field incident 2026-09-08: a peer closing the LOCAL connection
// must surface as an error, not a silent hang. ---

/// End-to-end regression: when the PEER closes its end of the local
/// connection, the transport's read path must surface that as an `Err`
/// promptly — never hang — so
/// `run_protocol`'s `read?` (see the steady-state loop's read arm)
/// propagates it and `spawn`'s reconnect loop ("transport task ended;
/// reconnecting") takes over. Drives a REAL `interprocess` local-socket
/// listener/stream pair — the exact `connect_pipe`/`read_owned`
/// functions `run_protocol` itself calls (a Unix domain socket on this
/// platform, a Windows named pipe there, same code path) — not a mock.
#[tokio::test]
async fn a_closed_local_connection_surfaces_as_an_error_not_a_silent_hang() {
    use interprocess::local_socket::{tokio::prelude::*, GenericFilePath, ListenerOptions};

    // A named-pipe path on Windows, a socket file elsewhere, each bound by
    // its path (`GenericFilePath`).
    #[cfg(windows)]
    let unique = format!(
        "sot-transport-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    #[cfg(windows)]
    let sock_path = std::path::PathBuf::from(format!(r"\\.\pipe\{unique}"));
    // A private folder of the test's own, so no other account on a shared host reaches the socket, at a short path
    // (macOS's `sun_path` is 104 bytes).
    #[cfg(not(windows))]
    let sock_path = {
        use std::os::unix::fs::DirBuilderExt;
        let dir = std::path::PathBuf::from(format!("/tmp/sot-t-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::DirBuilder::new().mode(0o700).create(&dir).expect("private folder");
        dir.join("s.sock")
    };
    let _ = std::fs::remove_file(&sock_path);
    let name = sock_path
        .to_str()
        .unwrap()
        .to_fs_name::<GenericFilePath>()
        .unwrap();
    let listener = ListenerOptions::new()
        .name(name)
        .create_tokio()
        .expect("bind test socket");

    // Server: accept once, answer the hello handshake (so this exercises
    // a connection that was genuinely live, not merely refused), then
    // DROP the connection — standing in for the daemon closing its end
    // ("frame write exceeded 10s; dropping connection (peer not
    // draining)") in the field incident.
    let server = tokio::spawn(async move {
        let conn = listener.accept().await.expect("accept");
        let (rx, mut tx) = conn.split();
        let mut rx = codec::buffered(rx);
        let (hello, _) = codec::read_frame(&mut rx).await.expect("read hello");
        let hello_res = serde_json::json!({
            "session_id": "sess-1",
            "revision": 0,
            "snapshot_pending": false,
        });
        codec::write_frame(
            &mut tx,
            &Frame::res(hello.id, op::HELLO, hello_res).with_rev(0),
            None,
        )
        .await
        .expect("write hello res");
        // Connection drops here (both halves go out of scope) — the
        // simulated server-side close.
    });

    let stream = connect_pipe(&sock_path).await.expect("client connect");
    let (client_rx, mut client_tx) = stream.split();
    let mut client_rx = codec::buffered(client_rx);
    codec::write_frame(
        &mut client_tx,
        &Frame::req(
            1,
            op::HELLO,
            serde_json::to_value(HelloReq {
                client_id: "test-client".into(),
                session_id: None,
                last_seen_revision: 0,
                token: None,
                protocol: sot_protocol::PROTOCOL_VERSION,
                app_version: sot_protocol::app_version(),
                host: None,
                role: String::new(),
                instance: None,
                name: None,
                os_user: None,
                reads_terminal_color: false,
                reads_chat_counts: false,
            })
            .unwrap(),
        ),
        None,
    )
    .await
    .expect("write hello req");
    let (hello_frame, _) = codec::read_frame(&mut client_rx).await.expect("read hello res");
    assert_eq!(hello_frame.id, 1);
    server.await.expect("server task must not panic");

    // The peer has now closed. `read_owned` is EXACTLY what the
    // steady-state select! loop polls (see `run_protocol`) — its next
    // completion must be an `Err` (EOF), bounded by a short timeout so
    // this test itself proves "promptly", not just "eventually".
    let (_rx_back, result) = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        read_owned(client_rx),
    )
    .await
    .expect("the read must complete promptly once the peer has closed, not hang");

    assert!(
        result.is_err(),
        "a closed peer connection must surface as an Err, not hang forever"
    );

    let _ = std::fs::remove_file(&sock_path);
    #[cfg(not(windows))]
    let _ = std::fs::remove_dir(sock_path.parent().unwrap());
}

/// ADR 0049, User isolation: `connect_pipe` returns within `CONNECT_BOUND` plus 2 s of slack against a socket whose
/// backlog another OS account has filled, and its error is not the account refusal, so the backlog was full.
#[cfg(unix)]
#[tokio::test]
async fn a_full_foreign_backlog_ends_connect_pipe_within_its_bound() {
    if !sot_platform::test_isolated::run_isolated(
        "net::transport::tests::a_full_foreign_backlog_ends_connect_pipe_within_its_bound",
    ) {
        return;
    }
    let Some(foreign) = sot_platform::test_foreign::ForeignListener::start(true) else {
        return;
    };
    let result = tokio::time::timeout(
        sot_platform::transport::CONNECT_BOUND + std::time::Duration::from_secs(2),
        connect_pipe(&foreign.path),
    )
    .await
    .expect("connect_pipe did not end within its bound");
    let err = result.err().expect("connected through a full backlog");
    let text = format!("{err:#}");
    assert!(
        !text.contains("not connecting"),
        "the connect went through, so the backlog was not full: {text}"
    );
    assert_eq!(
        foreign.finish(),
        0,
        "connect_pipe sent another account's listener bytes"
    );
}

/// ADR 0049, User isolation: `connect_pipe` refuses a socket another OS account listens on, and that listener gets no
/// byte.
#[cfg(unix)]
#[tokio::test]
async fn connect_pipe_refuses_a_socket_another_account_listens_on() {
    if !sot_platform::test_isolated::run_isolated(
        "net::transport::tests::connect_pipe_refuses_a_socket_another_account_listens_on",
    ) {
        return;
    }
    let Some(foreign) = sot_platform::test_foreign::ForeignListener::start(false) else {
        return;
    };
    let refused = match connect_pipe(&foreign.path).await {
        Ok(_) => String::from("connected"),
        Err(e) => format!("{e:#}"),
    };
    assert_eq!(
        foreign.finish(),
        0,
        "connect_pipe sent another account's listener bytes"
    );
    assert!(
        refused.contains("another OS account listens on this socket"),
        "{refused}"
    );
}

/// ADR 0049, User isolation: `connect_pipe` refuses a pipe another account serves (`epmapper`, SYSTEM's).
#[cfg(windows)]
#[tokio::test]
async fn connect_pipe_refuses_a_pipe_another_account_serves() {
    let refused = match connect_pipe(std::path::Path::new(r"\\.\pipe\epmapper")).await {
        Ok(_) => String::from("connected"),
        Err(e) => format!("{e:#}"),
    };
    assert!(refused.contains("not connecting"), "{refused}");
}

#[tokio::test]
async fn the_preamble_and_retirement_bound_a_return_to_one_connection() {
    let host = "return-connection-lifetime".to_string();
    let (events, _) = std::sync::mpsc::channel();
    let (requests, rx) = outgoing_channel();
    let mut outbox = Outbox::new(rx);
    let mut phase = outbox.preview_link.subscribe();
    let (near, far) = tokio::io::duplex(16 * 1024);
    let (rx, tx) = tokio::io::split(near);
    let session = run_protocol(host.clone(), codec::buffered(rx), tx, None, &events, &mut outbox, &NoWindow, ResolvedDial::Local, None);
    let daemon = async {
        let (rx, mut tx) = tokio::io::split(far);
        let mut rx = codec::buffered(rx);
        for op in [op::HELLO, op::TREE_ROOT, op::PREVIEW_GET] {
            let (request, _) = codec::read_frame(&mut rx).await.unwrap();
            assert_eq!(request.op, op);
            assert_eq!(*phase.borrow(), PreviewLink::Preamble);
            let reply = if op == op::HELLO { hello_ok() } else { serde_json::json!({"error":"refused"}) };
            codec::write_frame(&mut tx, &Frame::res(request.id, op, reply), None).await.unwrap();
        }
        phase.wait_for(|p| *p == PreviewLink::Ready).await.unwrap();
    };
    let (_, ended) = tokio::time::timeout(std::time::Duration::from_secs(5), async { tokio::join!(daemon, session) })
        .await.expect("the session ends when the fixture drops its live stream");
    assert!(ended.is_err());
    assert_eq!(*phase.borrow(), PreviewLink::Down);

    // The next hello retires even a request that raced the previous connection's end.
    requests.send(OutgoingReq::ReturnPreview { node_id: "check".into(), workspace_id: None, fit_w: None, fit_h: None, generation: 1 }).unwrap();
    requests.send(OutgoingReq::PreviewGet { node_id: "queued".into(), workspace_id: None, page: Some(2), fit_w: None, fit_h: None, generation: 2 }).unwrap();
    drop(requests);
    outbox.retire(&events, &host).await;
    assert!(matches!(outbox.recv().await, Some(OutgoingReq::PreviewGet { page: Some(2), generation: 2, .. })));
    assert!(outbox.recv().await.is_none());
}
