#![cfg(any(windows, target_os = "linux"))]
//! `topology.set`/`topology.changed` (plan §B "Editing the master list"):
//! a real `sotd` over the REAL wire protocol, same posture as
//! `ping_reaper.rs` (no protocol doubles, no mocked `handle_connection`) —
//! `Env`/`connect_and_hello`/`call` copied and trimmed from that
//! file (its own header explains why: each `tests/*.rs` binary is a
//! separate compilation unit).
//!
//! Everything ELSE about `topology.set`'s refusal matrix (not_hub,
//! remove_hub, remove_self, has_running_rows, invalid) is exercised at the
//! handler level in `src/topology/set.rs`'s own unit tests — cheaper, and
//! this file's job is narrower: prove the real daemon binary actually
//! dispatches `topology.set`, writes tmp+rename to the real file on disk,
//! and broadcasts `topology.changed` to a SEPARATE connection, over the
//! real socket, not just in-process.
//!
//! `mod support;` serves `comm_isolation_dirs` and `sotd_command` —
//! this file's own `Env` stays local, same reasoning as `ping_reaper.rs`.

mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use interprocess::local_socket::tokio::{prelude::*, Stream as LocalStream};
use interprocess::local_socket::GenericFilePath;
use sot_protocol::{codec, op, Frame, HelloReq, Kind};

const BOUND: Duration = Duration::from_secs(20);

/// One isolated `sotd` declared as the hub of a one-host topology, with
/// every path it could touch redirected into a fresh tempdir.
struct Env {
    _tmp: tempfile::TempDir,
    _runtime_tmp: tempfile::TempDir,
    hosts_toml: PathBuf,
    socket_path: PathBuf,
    comm_root: PathBuf,
    daemon: Child,
}

impl Env {
    /// `hub` is this daemon's own declared host AND the topology's `hub`
    /// (a hub daemon); `non_hub` instead declares itself something else
    /// while the file still names `hub-a` as hub (proving `not_hub`
    /// against the REAL daemon, not just the handler unit test).
    fn spawn(tag: &str, self_host: &str, hosts_toml_text: &str) -> Self {
        Self::start(tag, self_host, hosts_toml_text, None)
    }

    /// A guest daemon of `hub`: its places on tmpfs, off this box's own disk,
    /// so it is its comm folder's guest and forwards every filing; and its
    /// runtime base holding `sot-relay.sock` linked to the hub's socket,
    /// where the relay tunnel lands it.
    #[cfg(target_os = "linux")]
    fn spawn_guest(tag: &str, self_host: &str, hosts_toml_text: &str, hub: &Env) -> Self {
        Self::start(tag, self_host, hosts_toml_text, Some(&hub.socket_path))
    }

    /// `hub` is a guest's: the socket of the hub it forwards to.
    fn start(tag: &str, self_host: &str, hosts_toml_text: &str, hub: Option<&Path>) -> Self {
        let tmp = match hub {
            Some(_) => tempfile::Builder::new().prefix("sot-toposet-").tempdir_in("/dev/shm").expect("tmpfs tempdir"),
            None => tempfile::Builder::new().prefix("sot-toposet-").tempdir_in(sot_platform::test_scratch::durable_temp_dir()).expect("tempdir"),
        };
        let project_root = tmp.path().join("project");
        std::fs::create_dir_all(&project_root).expect("mkdir project_root");
        let state_root = tmp.path().join("state");
        std::fs::create_dir_all(&state_root).expect("mkdir state_root");
        let config_root = tmp.path().join("config");
        std::fs::create_dir_all(&config_root).expect("mkdir config_root");
        let hosts_toml = tmp.path().join("hosts.toml");
        std::fs::write(&hosts_toml, hosts_toml_text).expect("write hosts.toml");
        let (home_root, comm_root) = support::comm_isolation_dirs(tmp.path());

        #[cfg(unix)]
        let runtime_base = PathBuf::from("/tmp");
        #[cfg(windows)]
        let runtime_base = std::env::temp_dir();
        let runtime_tmp = tempfile::Builder::new().prefix("sottsrt-").tempdir_in(runtime_base).expect("runtime tempdir");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(runtime_tmp.path(), std::fs::Permissions::from_mode(0o700)).expect("chmod runtime tempdir");
            if let Some(hub) = hub {
                std::os::unix::fs::symlink(hub, runtime_tmp.path().join("sot-relay.sock")).expect("link the hub's socket");
            }
        }

        let socket_path = {
            #[cfg(windows)]
            {
                PathBuf::from(format!(r"\\.\pipe\sot-toposet-{tag}-{}", std::process::id()))
            }
            #[cfg(unix)]
            {
                runtime_tmp.path().join(format!("wire-{tag}.sock"))
            }
        };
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
            .stdin(Stdio::null());
        if hub.is_some() {
            cmd.env("XDG_RUNTIME_DIR", runtime_tmp.path());
        }
        // Every daemon starts from a login shell's usual mask, so what it
        // creates owner-only is its own doing (ADR 0049, User isolation).
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            // SAFETY: `umask` is async-signal-safe and changes only the
            // child's own mask.
            unsafe {
                cmd.pre_exec(|| {
                    libc::umask(0o022);
                    Ok(())
                });
            }
        }
        let daemon = cmd.spawn().expect("spawn sotd");

        Self { _tmp: tmp, _runtime_tmp: runtime_tmp, hosts_toml, socket_path, comm_root, daemon }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

type Conn = tokio::io::BufReader<LocalStream>;

async fn try_connect(socket_path: &std::path::Path) -> Option<LocalStream> {
    let name = socket_path.to_str().expect("utf8 socket path").to_fs_name::<GenericFilePath>().expect("as local-socket name");
    tokio::time::timeout(Duration::from_secs(2), LocalStream::connect(name)).await.ok().and_then(Result::ok)
}

async fn connect_and_hello(socket_path: &std::path::Path, client_id: &str, host: &str) -> (Conn, u64) {
    let deadline = std::time::Instant::now() + BOUND;
    let mut conn = loop {
        if let Some(s) = try_connect(socket_path).await {
            break tokio::io::BufReader::new(s);
        }
        assert!(std::time::Instant::now() < deadline, "sotd's socket never accepted a connection");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let hello = HelloReq {
        name: Some(client_id.to_string()),
        ..HelloReq::this_process(client_id, "cli", Some(host.to_string())).expect("this process's account")
    };
    codec::write_frame(&mut conn, &Frame::req(1, op::HELLO, serde_json::to_value(&hello).unwrap()), None)
        .await
        .expect("write hello");
    // The single next frame is not necessarily the hello reply — a
    // broadcast evt can legitimately land first — so skip anything that
    // is not hello's own `res`, same as `call` below.
    let frame = tokio::time::timeout(BOUND, async {
        loop {
            let (frame, _blob) = codec::read_frame(&mut conn).await.expect("read hello reply");
            if frame.kind == Kind::Res && frame.id == 1 {
                break frame;
            }
        }
    })
    .await
    .expect("the hello reply within BOUND");
    assert!(frame.payload.get("error").is_none(), "hello refused: {:?}", frame.payload);
    (conn, 2)
}

async fn call(conn: &mut Conn, id: u64, opname: &str, payload: serde_json::Value) -> serde_json::Value {
    codec::write_frame(conn, &Frame::req(id, opname, payload), None).await.unwrap_or_else(|e| panic!("write {opname}: {e}"));
    let body = async {
        loop {
            let (frame, _blob) = codec::read_frame(conn).await.expect("read reply");
            if frame.kind == Kind::Res && frame.id == id {
                return frame.payload;
            }
        }
    };
    tokio::time::timeout(BOUND, body).await.unwrap_or_else(|_| panic!("no reply to {opname} within BOUND"))
}

const HUB_TOML: &str = "hub = \"hub-a\"\n\n[host.hub-a]\ndaemon = true\n";

/// The daemon's `inbox-lock-manager`, once it has written one.
async fn lock_record(env: &Env) -> String {
    let record = env.comm_root.join("inbox-lock-manager");
    let deadline = std::time::Instant::now() + BOUND;
    loop {
        if let Ok(t) = std::fs::read_to_string(&record) {
            return t;
        }
        assert!(std::time::Instant::now() < deadline, "sotd never wrote {}", record.display());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(target_os = "linux")]
const GUEST_TOML: &str = "hub = \"hub-a\"\n\n[host.hub-a]\ndaemon = true\n\n[host.guest-b]\ndaemon = true\n";

// 0031 B1: a guest daemon's `comm.file` forwards, over the real wire to a
// real hub whose record is its own — the line lands in the hub's inbox, not
// the guest's, and the guest answers `ok`.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_guests_forward_files_at_the_hub_over_the_real_wire() {
    let hub = Env::spawn("fwd", "hub-a", GUEST_TOML);
    drop(connect_and_hello(&hub.socket_path, "probe", "hub-a").await);
    lock_record(&hub).await;
    let now = sot_platform::test_wait::run_within(Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]), BOUND).ok().stdout;
    let now = now.trim().to_string();
    let registry = serde_json::json!({"agents": {"peer": {"host": "hub-a", "last_seen": now}}});
    support::write_registry(&hub.comm_root, |doc| *doc = registry);

    let guest = Env::spawn_guest("fwd-guest", "guest-b", GUEST_TOML, &hub);
    let (mut conn, id) = connect_and_hello(&guest.socket_path, "guest-sender", "guest-b").await;
    let req = sot_protocol::CommFileReq {
        from: "guest-sender".into(),
        to: "peer".into(),
        text: "forwarded hi".into(),
        broadcast: false,
        forwarded: false,
        expected_row: None,
    };
    let answer = call(&mut conn, id, op::COMM_FILE, serde_json::to_value(&req).unwrap()).await;
    assert_eq!(answer, serde_json::json!({"ok": true}));
    assert!(!guest.comm_root.join("inbox/peer.jsonl").exists(), "the guest filed it itself");
    let inbox = std::fs::read_to_string(hub.comm_root.join("inbox/peer.jsonl")).expect("the hub's inbox");
    let line: serde_json::Value = serde_json::from_str(inbox.trim_end()).expect("one line");
    assert_eq!((line["from"].as_str(), line["msg"].as_str()), (Some("guest-sender"), Some("forwarded hi")));
    // The hub was started from umask 022: what it made in its comm folder is its user's alone.
    use std::os::unix::fs::PermissionsExt;
    for rel in ["inbox", "inbox/peer.jsonl", "inbox/peer.lock", "inbox-lock-manager"] {
        let path = hub.comm_root.join(rel);
        let mode = std::fs::metadata(&path).expect("the hub's comm path").permissions().mode() & 0o7777;
        assert_eq!(mode & 0o077, 0, "{} is {mode:o}: group or other can reach it", path.display());
    }
}

// P14: a request naming its expected row is admitted by a daemon that appends to the folder itself. The hub checks it under its
// registry lock: a moved binding is `not_here` naming the move with nothing appended, and the bound row files. A guest
// refuses it rather than forward it, so no other daemon sees the expectation.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_request_naming_its_row_is_admitted_only_where_the_row_is() {
    let hub = Env::spawn("fwd-row", "hub-a", GUEST_TOML);
    drop(connect_and_hello(&hub.socket_path, "probe", "hub-a").await);
    lock_record(&hub).await;
    let now = sot_platform::test_wait::run_within(Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]), BOUND).ok().stdout;
    let registry = serde_json::json!({"agents": {"peer": {"host": "hub-a", "workspace_id": "ws-1", "last_seen": now.trim()}}});
    support::write_registry(&hub.comm_root, |doc| *doc = registry);

    let guest = Env::spawn_guest("fwd-row-guest", "guest-b", GUEST_TOML, &hub);
    let (mut conn, id) = connect_and_hello(&hub.socket_path, "hub-sender", "hub-a").await;
    let ask = |row: &str| sot_protocol::CommFileReq {
        from: "guest-sender".into(),
        to: "peer".into(),
        text: "guarded hi".into(),
        broadcast: false,
        forwarded: false,
        expected_row: Some(row.into()),
    };
    let moved = call(&mut conn, id, op::COMM_FILE, serde_json::to_value(ask("ws-2")).unwrap()).await;
    assert_eq!(moved["code"], "not_here", "{moved}");
    assert!(moved["error"].as_str().unwrap_or_default().contains("ws-1"), "{moved}");
    assert!(!hub.comm_root.join("inbox/peer.jsonl").exists(), "a moved binding appends nothing");
    let filed = call(&mut conn, id, op::COMM_FILE, serde_json::to_value(ask("ws-1")).unwrap()).await;
    assert_eq!(filed, serde_json::json!({"ok": true}));
    assert!(std::fs::read_to_string(hub.comm_root.join("inbox/peer.jsonl")).expect("the hub's inbox").contains("guarded hi"));
    let (mut gconn, gid) = connect_and_hello(&guest.socket_path, "guest-sender", "guest-b").await;
    let refused = call(&mut gconn, gid, op::COMM_FILE, serde_json::to_value(ask("ws-1")).unwrap()).await;
    assert_eq!(refused["code"], "not_here", "{refused}");
    assert_eq!(std::fs::read_to_string(hub.comm_root.join("inbox/peer.jsonl")).unwrap().lines().count(), 1, "a guest forwarded it");
}

#[tokio::test]
async fn topology_set_writes_the_real_file_and_broadcasts_over_the_real_wire() {
    let env = Env::spawn("add", "hub-a", HUB_TOML);
    let (mut editor, eid) = connect_and_hello(&env.socket_path, "editor", "hub-a").await;
    let (mut watcher, _wid) = connect_and_hello(&env.socket_path, "watcher", "hub-a").await;

    // 0031 B1: a booted hub names its inbox lock manager in its comm home,
    // and its machine's id as the record's writer.
    let text = lock_record(&env).await;
    let lines: Vec<&str> = text.lines().collect();
    let mid = lines.get(1).copied().unwrap_or("");
    assert!(
        lines.len() == 2
            && !mid.is_empty()
            && (lines[0].starts_with("nfs4 ") || lines[0] == format!("local {mid}") || lines[0] == format!("none@{mid}")),
        "inbox-lock-manager is not an `nfs4 …`, `local <machine-id>` or `none@<machine-id>` line then that machine id: {text:?}"
    );
    #[cfg(target_os = "linux")]
    assert_eq!(mid, std::fs::read_to_string("/etc/machine-id").unwrap().trim(), "line 2 is this machine's id");

    let edit = serde_json::json!({"edit": {"kind": "add_host", "name": "gamma", "daemon": true}});
    let res = call(&mut editor, eid, op::TOPOLOGY_SET, edit).await;
    assert_eq!(res.get("ok").and_then(|v| v.as_bool()), Some(true), "{res:?}");
    let hash = res.get("hash").and_then(|v| v.as_str()).expect("hash present").to_string();

    // The file on disk is the real, freshly written copy.
    let on_disk = std::fs::read_to_string(&env.hosts_toml).expect("read hosts.toml");
    assert!(on_disk.contains("[host.gamma]"), "{on_disk}");
    assert_eq!(sot_topology::hash_text(&on_disk), hash);

    // A SEPARATE connection (never sent the edit) sees the broadcast.
    let (frame, _blob) = tokio::time::timeout(BOUND, codec::read_frame(&mut watcher))
        .await
        .expect("topology.changed within BOUND")
        .expect("read topology.changed");
    assert_eq!(frame.op, op::TOPOLOGY_CHANGED);
    assert_eq!(frame.kind, Kind::Evt);
    assert_eq!(frame.payload.get("hash").and_then(|v| v.as_str()), Some(hash.as_str()));
}

#[tokio::test]
async fn a_non_hub_daemon_refuses_topology_set_over_the_real_wire() {
    // The file names `hub-a` as hub; this daemon declares itself `beta` —
    // a real, second, non-hub daemon.
    let env = Env::spawn("nonhub", "beta", HUB_TOML);
    let (mut conn, id) = connect_and_hello(&env.socket_path, "editor", "beta").await;
    let edit = serde_json::json!({"edit": {"kind": "add_host", "name": "gamma"}});
    let res = call(&mut conn, id, op::TOPOLOGY_SET, edit).await;
    assert_eq!(res.get("code").and_then(|v| v.as_str()), Some("not_hub"), "{res:?}");
    assert!(res.get("error").and_then(|v| v.as_str()).unwrap_or("").contains("hub-a"));
}
