#![cfg(target_os = "linux")]
//! The daemon's link to the hub (decision 0031): a real hub `sotd` and a real
//! `sotd` for a `frontend = true` host, joined by a stub `ssh` that relays
//! to the hub's socket with `nc -U` (the `lane_bridge/main.rs` pattern). A
//! `comm.file` the hub's own folder does not list is offered to the guest over
//! its link; the guest files for the handles its own registry lists, and the
//! hub's answer is the guest's.
//!
//! `Env`, `connect_and_hello` and `call` are `topology_set.rs`'s, trimmed.

mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use interprocess::local_socket::tokio::{prelude::*, Stream as LocalStream};
use interprocess::local_socket::GenericFilePath;
use sot_protocol::{codec, op, Frame, HelloReq, Kind};

const BOUND: Duration = Duration::from_secs(20);

const TOML: &str = "hub = \"hub-a\"\n\n[host.hub-a]\ndaemon = true\n\n[host.win-b]\ndaemon = true\nfrontend = true\n";

struct Env {
    _tmp: tempfile::TempDir,
    _runtime_tmp: tempfile::TempDir,
    socket_path: PathBuf,
    comm_root: PathBuf,
    holds: sot_platform::test_hold::Holds,
    daemon: Child,
}

impl Env {
    /// `stub_path`: a directory with a stub `ssh`, put first on the daemon's `PATH`.
    fn start(tag: &str, self_host: &str, stub_path: Option<&Path>) -> Self {
        Self::start_with(tag, self_host, stub_path, None)
    }

    /// `deadline_ms`: the daemon's read bound for a link, `SOT_TEST_PING_READ_DEADLINE_MS`.
    fn start_with(tag: &str, self_host: &str, stub_path: Option<&Path>, deadline_ms: Option<u64>) -> Self {
        let tmp = tempfile::Builder::new().prefix("sot-hublink-").tempdir_in(sot_platform::test_scratch::durable_temp_dir()).expect("tempdir");
        let project_root = tmp.path().join("project");
        let state_root = tmp.path().join("state");
        let config_root = tmp.path().join("config");
        for d in [&project_root, &state_root, &config_root] {
            std::fs::create_dir_all(d).expect("mkdir");
        }
        let hosts_toml = tmp.path().join("hosts.toml");
        std::fs::write(&hosts_toml, TOML).expect("write hosts.toml");
        let (home_root, comm_root) = support::comm_isolation_dirs(tmp.path());
        let runtime_tmp = tempfile::Builder::new().prefix("sothlrt-").tempdir_in("/tmp").expect("runtime tempdir");
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(runtime_tmp.path(), std::fs::Permissions::from_mode(0o700)).expect("chmod");
        }
        let socket_path = runtime_tmp.path().join(format!("wire-{tag}.sock"));
        let holds = sot_platform::test_hold::Holds::folder(&tmp.path().join("holds"));
        let mut cmd = support::sotd_command();
        cmd.arg("--socket")
            .arg(&socket_path)
            .arg("--project-root")
            .arg(&project_root)
            .env("LOCALAPPDATA", &state_root)
            .env("XDG_STATE_HOME", &state_root)
            .env("XDG_CONFIG_HOME", &config_root)
            .env("SOT_SELF_HOST", self_host)
            .env("SOT_RUNTIME_DIR", runtime_tmp.path())
            .env("HOME", &home_root)
            .env("USERPROFILE", &home_root)
            .env("SOT_COMM_HOME", &comm_root)
            .env("SOT_HOSTS", &hosts_toml)
            .env(holds.env().0, holds.env().1)
            // Each inbox lock is tried once, so how long a daemon stands still decides no filing.
            .env("SOT_INBOX_LOCK_WAIT_SECS", "0")
            .stdin(Stdio::null());
        if let Some(ms) = deadline_ms {
            cmd.env("SOT_TEST_PING_READ_DEADLINE_MS", ms.to_string());
        }
        if let Some(dir) = stub_path {
            let real = std::env::var_os("PATH").unwrap_or_default();
            cmd.env("PATH", std::env::join_paths(std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&real))).unwrap());
        }
        let daemon = cmd.spawn().expect("spawn sotd");
        Self { _tmp: tmp, _runtime_tmp: runtime_tmp, socket_path, comm_root, holds, daemon }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

type Conn = tokio::io::BufReader<LocalStream>;

async fn connect_and_hello(socket_path: &Path, name: &str) -> Conn {
    let deadline = std::time::Instant::now() + BOUND;
    let mut conn = loop {
        let fs_name = socket_path.to_str().unwrap().to_fs_name::<GenericFilePath>().unwrap();
        if let Ok(Ok(s)) = tokio::time::timeout(Duration::from_secs(2), LocalStream::connect(fs_name)).await {
            break tokio::io::BufReader::new(s);
        }
        assert!(std::time::Instant::now() < deadline, "sotd's socket never accepted a connection");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let hello = HelloReq {
        name: Some(name.to_string()),
        ..HelloReq::this_process(name, "cli", Some("hub-a".to_string())).expect("this process's account")
    };
    codec::write_frame(&mut conn, &Frame::req(1, op::HELLO, serde_json::to_value(&hello).unwrap()), None).await.expect("write hello");
    tokio::time::timeout(BOUND, async {
        loop {
            let (frame, _) = codec::read_frame(&mut conn).await.expect("read hello reply");
            if frame.kind == Kind::Res && frame.id == 1 {
                assert!(frame.payload.get("error").is_none(), "hello refused: {:?}", frame.payload);
                return;
            }
        }
    })
    .await
    .expect("the hello reply within BOUND");
    conn
}

/// A `link`-role connection declaring `host` that reads no offer and answers none.
async fn silent_link(socket_path: &Path, host: &str) -> Conn {
    let fs_name = socket_path.to_str().unwrap().to_fs_name::<GenericFilePath>().unwrap();
    let stream = LocalStream::connect(fs_name).await.expect("connect the link");
    let mut conn = tokio::io::BufReader::new(stream);
    let name = format!("link@{host}");
    let hello = HelloReq {
        name: Some(name.clone()),
        host: Some(host.to_string()),
        ..HelloReq::this_process(&name, "link", Some("hub-a".to_string())).expect("this process's account")
    };
    codec::write_frame(&mut conn, &Frame::req(1, op::HELLO, serde_json::to_value(&hello).unwrap()), None).await.expect("write hello");
    let (reply, _) = tokio::time::timeout(BOUND, codec::read_frame(&mut conn)).await.expect("the hello reply").expect("read hello reply");
    assert!(reply.payload.get("error").is_none(), "hello refused: {:?}", reply.payload);
    conn
}

/// Sends one `comm.file` for `to` to the hub and returns the payload of its answer, which comes within `BOUND`.
async fn comm_file(conn: &mut Conn, id: u64, to: &str) -> serde_json::Value {
    let req = serde_json::json!({"from": "sender-a", "to": to, "text": format!("hi {id}")});
    codec::write_frame(conn, &Frame::req(id, op::COMM_FILE, req), None).await.expect("write comm.file");
    tokio::time::timeout(BOUND, async {
        loop {
            let (frame, _) = codec::read_frame(conn).await.expect("read");
            if frame.kind == Kind::Res && frame.id == id && frame.op == op::COMM_FILE {
                return frame.payload;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no answer to comm.file for @{to} within {BOUND:?}"))
}

/// Asks the hub's roster (`version.query`) until it lists a connection named `name`, and fails when `BOUND` passes
/// first.
async fn wait_for_client(conn: &mut Conn, n: &mut u64, name: &str) {
    let deadline = std::time::Instant::now() + BOUND;
    loop {
        *n += 1;
        codec::write_frame(conn, &Frame::req(*n, op::VERSION_QUERY, serde_json::json!({})), None).await.expect("write version.query");
        let id = *n;
        let listed = tokio::time::timeout(BOUND, async {
            loop {
                let (frame, _) = codec::read_frame(conn).await.expect("read");
                if frame.kind == Kind::Res && frame.id == id {
                    break frame.payload["clients"].as_array().is_some_and(|cs| cs.iter().any(|c| c["name"] == name));
                }
            }
        })
        .await
        .unwrap_or_else(|_| panic!("no answer to version.query within {BOUND:?}"));
        if listed {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "no connection named {name} on the hub's roster within {BOUND:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn now_iso(offset_secs: i64) -> String {
    let ran = sot_platform::test_wait::run_within(
        Command::new("date").args(["-u", "-d", &format!("{offset_secs} seconds"), "+%Y-%m-%dT%H:%M:%SZ"]),
        BOUND,
    )
    .ok();
    ran.stdout.trim().to_string()
}

/// A stub `ssh` that relays until it is killed; each invocation adds its pid to `count`, a line each.
fn write_stub_ssh(dir: &Path, hub_socket: &Path, count: &Path) {
    let script = format!(
        "#!/bin/sh\necho $$ >> '{c}'\nexec nc -U '{s}'\n",
        c = count.display(),
        s = hub_socket.display()
    );
    let path = dir.join("ssh");
    sot_platform::test_exec::write_executable(&path, script);
}

fn inbox_lines(env: &Env, h: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(env.comm_root.join(format!("inbox/{h}.jsonl")))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

// A handle only the linked box lists is filed there and the hub answers `ok`; that box's refusal comes back as its
// own words, and a handle no box lists is `not_here`; after the ssh child is ended, a new link is up and filing again.
// The hub's clock stands still, so its bound for the guest's answer never passes, however slow the guest.
#[tokio::test]
async fn the_hub_files_into_a_linked_box_and_answers_with_its_verdict() {
    let stubs = tempfile::tempdir().unwrap();
    let count = stubs.path().join("count");
    let hub = Env::start("hub", "hub-a", None);
    hub.holds.clock();
    write_stub_ssh(stubs.path(), &hub.socket_path, &count);
    let mut sender = connect_and_hello(&hub.socket_path, "alpha-sender").await;

    let guest = Env::start("guest", "win-b", Some(stubs.path()));
    let registry = serde_json::json!({"agents": {
        "live": {"host": "win-b", "last_seen": now_iso(0)},
        "stale": {"host": "win-b", "last_seen": now_iso(-100_000)},
    }});
    support::write_registry(&guest.comm_root, |doc| *doc = registry);

    // 1. Once the guest's link is on the hub's roster, one comm.file for a handle only the guest lists is filed there.
    let mut n = 0;
    wait_for_client(&mut sender, &mut n, "sotd-win-b").await;
    n += 1;
    assert_eq!(comm_file(&mut sender, n, "live").await, serde_json::json!({"ok": true}), "the hub's answer for @live");
    let line = inbox_lines(&guest, "live").last().cloned().expect("a line in the guest's inbox");
    assert_eq!((line["from"].as_str(), line["msg"].as_str()), (Some("sender-a"), Some(format!("hi {n}").as_str())));
    assert!(inbox_lines(&hub, "live").is_empty(), "the hub filed into its own folder");

    // 2. The guest's refusal is the answer; a handle no box lists is not_here. Neither files anything.
    n += 1;
    assert_eq!(
        comm_file(&mut sender, n, "stale").await,
        serde_json::json!({"error": "no live session holds @stale", "code": "no_live_session"})
    );
    n += 1;
    assert_eq!(
        comm_file(&mut sender, n, "nobody").await,
        serde_json::json!({"error": "no box knows that handle: nobody", "code": "not_here"})
    );
    assert!(inbox_lines(&guest, "stale").is_empty() && inbox_lines(&guest, "nobody").is_empty(), "a refusal filed");

    // 3. The first ssh child is ended; once a second one is up, the next comm.file is filed again.
    let first: libc::pid_t = std::fs::read_to_string(&count).unwrap().lines().next().unwrap().parse().unwrap();
    assert_eq!(unsafe { libc::kill(first, libc::SIGKILL) }, 0, "end the first ssh child");
    let deadline = std::time::Instant::now() + BOUND;
    while std::fs::read_to_string(&count).unwrap_or_default().lines().count() < 2 {
        assert!(std::time::Instant::now() < deadline, "no second ssh child");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    // The roster can still list the first link for a moment, so this step asks until the answer is `ok`.
    let before = inbox_lines(&guest, "live").len();
    let deadline = std::time::Instant::now() + BOUND;
    loop {
        n += 1;
        let answer = comm_file(&mut sender, n, "live").await;
        if answer == serde_json::json!({"ok": true}) {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the restarted link never filed @live; the last answer: {answer}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert_eq!(inbox_lines(&guest, "live").len(), before + 1, "one ok, one line");
}

// A box the topology says holds a link, with none attached, may hold the handle: the hub's `not_here` names it, and
// once every such box is linked the refusal is the plain one (the step after the link is up, in the test above).
// A silent link on an unrelated box must not hide the box the handle is likelier on (seen: a send named the silent box
// alone, with the handle's own box unlinked).
#[tokio::test]
async fn a_silent_links_verdict_also_names_the_boxes_that_hold_no_link() {
    let hub = Env::start("silenthub", "hub-a", None);
    let mut sender = connect_and_hello(&hub.socket_path, "sender-a").await;
    let _silent = silent_link(&hub.socket_path, "quiet-c").await;
    let answer = comm_file(&mut sender, 2, "nobody").await;
    assert_eq!(answer["code"], "no_answer", "{answer}");
    let error = answer["error"].as_str().unwrap();
    assert!(error.contains("the daemon on quiet-c did not answer"), "{error}");
    assert!(error.contains("@nobody may still be filed; not linked: win-b (no link since the hub's daemon started, 20"), "{error}");
}

// A handle a live computer holds is filed at once whatever another link does: the first `ok` is the verdict. The hub's
// clock stands still, so an answer that waited on the silent link would never come. This pins
// the rule; it was not red before the change that gave every link a read bound.
#[tokio::test]
async fn a_handle_a_live_computer_holds_is_filed_at_once_beside_a_silent_link() {
    let stubs = tempfile::tempdir().unwrap();
    let hub = Env::start("beside", "hub-a", None);
    hub.holds.clock();
    write_stub_ssh(stubs.path(), &hub.socket_path, &stubs.path().join("count"));
    let mut sender = connect_and_hello(&hub.socket_path, "sender-a").await;
    let guest = Env::start("besideguest", "win-b", Some(stubs.path()));
    support::write_registry(&guest.comm_root, |doc| *doc = serde_json::json!({"agents": {"live": {"host": "win-b", "last_seen": now_iso(0)}}}));
    let mut n = 0;
    wait_for_client(&mut sender, &mut n, "sotd-win-b").await;
    let _silent = silent_link(&hub.socket_path, "quiet-c").await;
    n += 1;
    assert_eq!(comm_file(&mut sender, n, "live").await, serde_json::json!({"ok": true}));
    assert_eq!(inbox_lines(&guest, "live").len(), 1, "one ok, one line");
}

// A link that sends nothing after its hello is dropped at the hub's read bound, so a send to a handle no answering
// computer holds reads that the handle is not here, with the computers that hold no link, where it had named the silent
// computer for as long as the connection stood.
#[tokio::test]
async fn a_link_that_never_pings_is_dropped_and_the_send_then_reads_not_here() {
    let hub = Env::start_with("neverping", "hub-a", None, Some(500));
    let mut sender = connect_and_hello(&hub.socket_path, "sender-a").await;
    let mut silent = silent_link(&hub.socket_path, "quiet-c").await;
    tokio::time::timeout(BOUND, async {
        while codec::read_frame(&mut silent).await.is_ok() {}
    })
    .await
    .expect("the hub never dropped the link that sent nothing");
    let answer = comm_file(&mut sender, 2, "nobody").await;
    assert_eq!(answer["code"], "not_here", "{answer}");
    let error = answer["error"].as_str().unwrap();
    assert!(error.starts_with("no linked box knows that handle: nobody; not linked: "), "{error}");
    assert!(error.contains("win-b (no link since the hub's daemon started, 20"), "{error}");
    assert!(!error.contains("did not answer"), "{error}");
}

#[tokio::test]
async fn not_here_names_the_boxes_that_hold_no_link() {
    let hub = Env::start("lonehub", "hub-a", None);
    let mut sender = connect_and_hello(&hub.socket_path, "sender-a").await;
    let answer = comm_file(&mut sender, 2, "nobody").await;
    assert_eq!(answer["code"], "not_here", "{answer}");
    let error = answer["error"].as_str().unwrap();
    assert!(error.starts_with("no linked box knows that handle: nobody; not linked: win-b (no link since the hub's daemon started, 20"), "{error}");
    assert!(!error.contains('\n'), "one line: {error}");
}

/// `daemon.hub_link` of a daemon's `version.query` answer, `null` when it tells none.
async fn hub_link_of(conn: &mut Conn, n: &mut u64) -> serde_json::Value {
    *n += 1;
    let id = *n;
    codec::write_frame(conn, &Frame::req(id, op::VERSION_QUERY, serde_json::json!({})), None).await.expect("write version.query");
    tokio::time::timeout(BOUND, async {
        loop {
            let (frame, _) = codec::read_frame(conn).await.expect("read");
            if frame.kind == Kind::Res && frame.id == id {
                break frame.payload["daemon"]["hub_link"].clone();
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no answer to version.query within {BOUND:?}"))
}

// A computer declared a window's computer alone (`frontend = true`) holds a link, and its own daemon tells on
// `version.query` that the link is down once the ssh child fails, with the count of failed tries; a link that is up
// tells nothing.
#[tokio::test]
async fn a_daemon_whose_link_fails_tells_so_on_its_version_answer_and_one_that_is_up_tells_nothing() {
    let stubs = tempfile::tempdir().unwrap();
    sot_platform::test_exec::write_executable(&stubs.path().join("ssh"), "#!/bin/sh\necho 'no route' >&2\nexit 255\n".to_string());
    let guest = Env::start("failing", "win-b", Some(stubs.path()));
    let mut conn = connect_and_hello(&guest.socket_path, "asker").await;
    let (mut n, began) = (1, std::time::Instant::now());
    let down = loop {
        let link = hub_link_of(&mut conn, &mut n).await;
        if link["down"]["tries"].as_u64().is_some_and(|t| t >= 1) {
            break link["down"].clone();
        }
        assert!(began.elapsed() < BOUND, "the failing link was never told: {link}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(down["since"].as_u64().unwrap() > 1_700_000_000, "{down}");
    assert_eq!(hub_link_of(&mut conn, &mut n).await["unlinked"], serde_json::Value::Null, "only the hub lists computers");

    // A link that is up: the hub answers the hello, and the guest then tells nothing.
    let working = tempfile::tempdir().unwrap();
    let hub = Env::start("uphub", "hub-a", None);
    write_stub_ssh(working.path(), &hub.socket_path, &working.path().join("count"));
    let guest = Env::start("upguest", "win-b", Some(working.path()));
    let mut sender = connect_and_hello(&hub.socket_path, "alpha-sender").await;
    let mut m = 0;
    wait_for_client(&mut sender, &mut m, "sotd-win-b").await;
    let mut conn = connect_and_hello(&guest.socket_path, "asker").await;
    assert_eq!(hub_link_of(&mut conn, &mut n).await, serde_json::Value::Null);
    assert_eq!(hub_link_of(&mut sender, &mut m).await, serde_json::Value::Null, "a linked computer is not listed as unlinked");
}

// The hub lists a computer that should hold a link and holds none: since its daemon started while none has been held,
// and since the link's end once one was.
#[tokio::test]
async fn the_hub_tells_since_when_a_computer_has_held_no_link() {
    let hub = Env::start("ledgerhub", "hub-a", None);
    let mut conn = connect_and_hello(&hub.socket_path, "asker").await;
    let mut n = 1;
    let began = std::time::Instant::now();
    let never = loop {
        let link = hub_link_of(&mut conn, &mut n).await;
        if !link.is_null() {
            break link;
        }
        assert!(began.elapsed() < BOUND, "the hub told nothing of win-b");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(never["unlinked"][0]["host"], "win-b", "{never}");
    assert_eq!(never["unlinked"][0]["daemon_start"], true, "{never}");
    assert_eq!(never["down"], serde_json::Value::Null, "the hub holds no link of its own");
    // The computer links, then its link ends.
    let link = silent_link(&hub.socket_path, "win-b").await;
    assert_eq!(hub_link_of(&mut conn, &mut n).await, serde_json::Value::Null, "linked: nothing told");
    drop(link);
    let ended = loop {
        let l = hub_link_of(&mut conn, &mut n).await;
        if !l.is_null() {
            break l;
        }
        assert!(began.elapsed() < BOUND, "the end of the link was never told");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(ended["unlinked"][0]["host"], "win-b", "{ended}");
    assert!(ended["unlinked"][0]["daemon_start"].is_null() || ended["unlinked"][0]["daemon_start"] == false, "{ended}");
}
