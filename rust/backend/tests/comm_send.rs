#![cfg(target_os = "linux")]
//! One meaning of `filed` (ADR 0049, Sending): the staged `comm-send.sh`, which runs `sotd comm send`, against a
//! real `sotd`, prints `filed` only for a handle whose `last_seen` is under ten minutes old,
//! and the daemon that runs a row keeps that stamp fresh, so an idle row stays live.
//!
//! Run `cargo build -p sot-capsule --bin sot-capsule` into the same target dir first, as for
//! `capsule_workspaces`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use sot_protocol::op;

#[allow(dead_code, reason = "the shared fixture serves more suites than this one uses")]
mod support;
use support::*;

static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A running `sotd` with the staged scripts, and the environment a session of this box runs them in.
struct Staged {
    env: Env,
    bin: PathBuf,
}

/// The sender's handle: derived from its project folder, `m4`, and the box (decision 0031: no session chooses one).
const SENDER: &str = "m4-testhost";

impl Staged {
    /// Waits for the hub's lock record and socket, stages the scripts and joins as the folder `m4`'s handle, `SENDER`.
    fn ready(env: Env) -> Self {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !(env.comm_root.join("inbox-lock-manager").exists() && env.socket_path.exists()) {
            if let Some(status) = env.daemon_try_wait() {
                panic!("sotd exited before it was ready: {status}");
            }
            assert!(Instant::now() < deadline, "the hub never recorded its inbox lock and bound its socket");
            std::thread::sleep(Duration::from_millis(100));
        }
        let bin = env._tmp.path().join("bin");
        sot_platform::test_wait::run_within(
            Command::new("bash")
                .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../comm/tests/stage-bin.sh"))
                .arg(&bin),
            BOUND,
        )
        .ok();
        let this = Self { env, bin };
        this.script("comm-join.sh", &[]).ok();
        this
    }

    /// One staged script, run as a session of this box would run it.
    fn script(&self, name: &str, args: &[&str]) -> sot_platform::test_wait::Ran {
        let cwd = self.env._tmp.path().join("m4");
        std::fs::create_dir_all(&cwd).expect("mkdir cwd");
        sot_platform::test_wait::run_within(
            Command::new("bash")
                .arg(self.bin.join(name))
                .args(args)
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap_or_default())
                // The wrapper runs this build's sotd, never one an install put on PATH.
                .env("SOTD_BIN", env!("CARGO_BIN_EXE_sotd"))
                .env("HOME", &self.env.home_root)
                .env("SOT_COMM_HOME", &self.env.comm_root)
                .env("SOT_COMM_SELF_FILE", self.env._tmp.path().join("self.txt"))
                .env("SOT_COMM_TEST_HOST", TEST_STATE_HOST)
                .env("SOT_SOCKET", &self.env.socket_path)
                // The inbox lock is tried once: a send that finds it free is not decided by how long it stands still.
                .env("SOT_INBOX_LOCK_WAIT_SECS", "0")
                .env("XDG_RUNTIME_DIR", self.env._runtime_tmp.path())
                .env("TMPDIR", self.env._tmp.path())
                .current_dir(cwd),
            BOUND,
        )
    }

    fn registry(&self) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(self.env.comm_root.join("registry.json")).expect("registry")).expect("registry json")
    }

    /// Adds registry entries (host `testhost`, the given `last_seen`) under the registry lock, as the daemon's own
    /// registry writes take it.
    fn add_entries(&self, entries: &[(&str, String)]) {
        support::write_registry(&self.env.comm_root, |reg| {
            for (handle, last_seen) in entries {
                reg["agents"][*handle] = serde_json::json!({"host": TEST_STATE_HOST, "last_seen": last_seen});
            }
        });
    }
}

/// `YYYY-MM-DDTHH:MM:SSZ` for `now - ago` seconds, from the box's own `date`.
fn stamp(ago: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let ran = sot_platform::test_wait::run_within(
        Command::new("date").args(["-u", "-d", &format!("@{}", now - ago), "+%Y-%m-%dT%H:%M:%SZ"]),
        BOUND,
    )
    .ok();
    ran.stdout.trim().to_string()
}

#[test]
fn a_send_to_a_handle_no_live_session_holds_is_failed_and_appends_nothing() {
    let _serial = SERIAL.blocking_lock();
    let env = Env::new("cs1");
    env.spawn_sotd();
    let b = Staged::ready(env);
    b.add_entries(&[("m4-gone", stamp(3600)), ("m4-live", stamp(0))]);

    let gone = b.script("comm-send.sh", &["@m4-gone", "into the void"]);
    assert_eq!(gone.status.code(), Some(1), "{gone}");
    assert!(gone.stderr.contains("FAILED -> @m4-gone: no live session holds @m4-gone"), "{gone}");
    assert!(!gone.stdout.contains("filed"), "{gone}");
    assert!(!b.env.comm_root.join("inbox/m4-gone.jsonl").exists(), "a line was appended for a handle nobody holds");

    let live = b.script("comm-send.sh", &["@m4-live", "hello"]);
    assert_eq!(live.status.code(), Some(0), "{live}");
    assert!(live.stdout.contains("filed -> @m4-live"), "{live}");
    let inbox = std::fs::read_to_string(b.env.comm_root.join("inbox/m4-live.jsonl")).expect("inbox");
    assert_eq!(inbox.lines().count(), 1, "{inbox}");
    let line: serde_json::Value = serde_json::from_str(inbox.lines().next().unwrap()).unwrap();
    assert_eq!(line["from"], SENDER);
    assert_eq!(line["msg"], "hello");
}

/// A stub `claude` that stays up: the row it backs is Ready for as long as the daemon runs it.
fn write_sleeping_claude(dir: &Path) {
    std::fs::create_dir_all(dir).expect("mkdir stub bin");
    sot_platform::test_exec::write_executable(&dir.join("claude"), "#!/bin/sh\nexec sleep 600\n");
}

/// A Ready row of a sleeping `claude` that holds `m4-idle`, whose entry its daemon has stamped live: its daemon and the
/// scripts, a connection with its next request id, and the row's id.
async fn idle_row(tag: &str) -> (Staged, Conn, u64, String) {
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd — build it first (cargo build -p sot-capsule --bin sot-capsule)");
    let env = Env::new(tag);
    let stub_dir = env._tmp.path().join("stubbin");
    write_sleeping_claude(&stub_dir);
    env.spawn_sotd_with_path_and_env(&stub_dir, &[]);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let b = Staged::ready(env);
    // The entry exists before the row does: the daemon only ever stamps an entry that is there.
    b.add_entries(&[("m4-idle", stamp(3600))]);

    let create = serde_json::json!({
        "label": "m4-idle-row",
        "project_root": b.env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
        "agent": "claude",
    });
    let res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create).await;
    next_id += 1;
    assert!(res.payload.get("error").is_none(), "workspace.create failed: {:?}", res.payload);
    let ws = res.payload["workspace_id"].as_str().expect("workspace_id").to_string();
    let join = call(&mut conn, next_id, op::AGENT_JOIN, serde_json::json!({ "workspace_id": ws, "handle": "m4-idle" })).await;
    next_id += 1;
    assert_eq!(join.payload["ok"], true, "agent.join failed: {:?}", join.payload);
    poll_for_phase(&mut conn, &mut next_id, &ws, "ready", Duration::from_secs(60)).await;

    let cutoff = stamp(120);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let seen = b.registry()["agents"]["m4-idle"]["last_seen"].as_str().unwrap_or_default().to_string();
        if seen > cutoff {
            break;
        }
        assert!(Instant::now() < deadline, "the daemon never stamped the running row's handle (last_seen {seen})");
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    (b, conn, next_id, ws)
}

/// The row's last activity in the list, which the window's recent order sorts by.
async fn active_at(conn: &mut Conn, next_id: &mut u64, ws: &str) -> String {
    let list = call(conn, *next_id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
    *next_id += 1;
    let rows = list["workspaces"].as_array().expect("rows");
    rows.iter().find(|r| r["workspace_id"] == ws).expect("the row")["active_at"].as_str().expect("its last activity").to_string()
}

/// A send files its line in a process of its own, and the row it is filed to is placed at the line's time by its daemon,
/// though nothing is typed into it (this `claude` draws no prompt). A send that fails files nothing and moves nothing.
#[tokio::test]
async fn a_filed_send_moves_its_session_and_a_failed_one_does_not() {
    let _serial = SERIAL.lock().await;
    let (b, mut conn, mut next_id, ws) = idle_row("cs3").await;
    let looked = b.env.holds.arm("comm.wake.looked").key("m4-idle").hold(0);
    let before = active_at(&mut conn, &mut next_id, &ws).await;
    let inbox = b.env.comm_root.join("inbox");
    std::fs::create_dir_all(&inbox).expect("mkdir inbox");
    let lock = std::fs::OpenOptions::new().read(true).append(true).create(true).open(inbox.join("m4-idle.lock")).expect("open the lock");
    lock.lock().expect("hold the inbox lock");
    let failed = b.script("comm-send.sh", &["@m4-idle", "never filed"]);
    assert_eq!(failed.status.code(), Some(1), "{failed}");
    drop(lock);
    looked.reached_async(looked.arrivals() + 1).await;
    assert_eq!(active_at(&mut conn, &mut next_id, &ws).await, before, "a send that failed moved the row");

    // The line's second is later than the row's own time, so that time is the line's and no other's.
    while stamp(0) <= before {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let sent = b.script("comm-send.sh", &["@m4-idle", "filed"]);
    assert_eq!(sent.status.code(), Some(0), "{sent}");
    let text = std::fs::read_to_string(inbox.join("m4-idle.jsonl")).expect("inbox");
    let line: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while active_at(&mut conn, &mut next_id, &ws).await != line["ts"] {
        assert!(Instant::now() < deadline, "the row was not placed at its mail's time, {}", line["ts"]);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    b.env.kill_daemon_bounded().await;
}

/// An idle row's handle has a stale entry. Its daemon stamps `last_seen` while the row runs, so a send
/// is filed, even with that daemon down: liveness is the registry's one fact, not a question for a daemon.
#[tokio::test]
async fn an_idle_row_stays_live_while_its_daemon_is_down() {
    let _serial = SERIAL.lock().await;
    let (b, ..) = idle_row("cs2").await;
    b.env.kill_daemon_bounded().await;

    let sent = b.script("comm-send.sh", &["@m4-idle", "while its daemon is down"]);
    assert_eq!(sent.status.code(), Some(0), "{sent}");
    assert!(sent.stdout.contains("filed -> @m4-idle"), "{sent}");
    let inbox = std::fs::read_to_string(b.env.comm_root.join("inbox/m4-idle.jsonl")).expect("inbox");
    assert_eq!(inbox.lines().count(), 1, "{inbox}");
    let line: serde_json::Value = serde_json::from_str(inbox.lines().next().unwrap()).unwrap();
    assert_eq!(line["msg"], "while its daemon is down");
}
