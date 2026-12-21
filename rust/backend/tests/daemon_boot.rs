#![cfg(any(windows, target_os = "linux"))]
//! The daemon's start-up, end to end: a first boot seeds the default row as the inert anchor,
//! and rows' work-state poll started at boot relays a change of what a row shows as a
//! `workspace.changed` evt. Every folder is the harness's own; the live comm home is never read.

mod support;

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use sot_protocol::{codec, op, Kind};
use support::{call, connect_and_hello, Env, BOUND, TEST_STATE_HOST};

/// `Env::new` sets the process's `SOT_RUNTIME_DIR`, so the tests that make one run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Sets the one agent's `state` in the harness's registry, under the registry lock: the entry of the row created as
/// `boot-probe`, on this daemon's host, so what that row shows changes with it.
fn write_registry(env: &Env, state: &str) {
    support::write_registry(&env.comm_root, |doc| {
        *doc = serde_json::json!({ "agents": { "boot-probe": {
            "state": state, "summary": "", "status_at": "", "host": TEST_STATE_HOST,
        } } });
    });
}

#[tokio::test]
async fn boot_seeds_the_anchor_and_relays_registry_changes() {
    let _serial = serial();
    let env = Env::new("boot");
    write_registry(&env, "idle");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let list = call(&mut conn, next_id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
    next_id += 1;
    let defaults: Vec<&serde_json::Value> = list["workspaces"]
        .as_array()
        .expect("workspaces array")
        .iter()
        .filter(|w| w["is_default"].as_bool() == Some(true))
        .collect();
    assert_eq!(defaults.len(), 1, "exactly one default row: {list}");
    assert_eq!(defaults[0]["agent"], "none", "the default row is the inert anchor: {list}");
    assert_eq!(defaults[0]["runtime"], "capsule", "the default row runs as a capsule: {list}");

    // A row whose handle is the probe's: the poll publishes only when what a row shows changes.
    let create = serde_json::json!({
        "label": "boot-probe-row",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
        "agent_name": "boot-probe",
    });
    let res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create).await;
    assert!(res.payload.get("error").is_none(), "workspace.create failed: {:?}", res.payload);

    // A reader task owns the connection: `read_frame` is not cancel-safe, so the loop below
    // waits on a channel, never on the read itself.
    let (evt_tx, mut evt_rx) = tokio::sync::mpsc::unbounded_channel();
    let reader = tokio::spawn(async move {
        while let Ok((frame, _blob)) = codec::read_frame(&mut conn).await {
            if evt_tx.send(frame).is_err() {
                break;
            }
        }
    });

    let deadline = Instant::now() + BOUND;
    let mut state = "idle";
    loop {
        assert!(Instant::now() < deadline, "no agent_state workspace.changed evt within {BOUND:?}");
        state = if state == "idle" { "working" } else { "idle" };
        write_registry(&env, state);
        let until = Instant::now() + Duration::from_secs(2);
        let mut seen = false;
        while let Ok(Some(frame)) = tokio::time::timeout_at(until.into(), evt_rx.recv()).await {
            if frame.kind == Kind::Evt
                && frame.op == op::WORKSPACE_CHANGED
                && frame.payload["action"] == "agent_state"
            {
                seen = true;
                break;
            }
        }
        if seen {
            break;
        }
    }
    reader.abort();
    env.kill_daemon_bounded().await;
}

/// A daemon starts from the harness's own variables: whatever `SOT_` variable the runner holds never reaches it, and
/// the ones the harness adds are the hold folder (`SOT_TEST_HOLDS`), the Julia binary it found (`SOT_JULIA_BIN`, `support::julia_binary`)
/// and the two preview port knobs (`SOT_DOCS_PORT`, `SOT_VIDEO_PORT`, `support::OWN_PREVIEW_PORTS`).
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_spawned_daemon_inherits_no_sot_variable_the_test_did_not_set() {
    let _serial = serial();
    let env = Env::new("sot-env");
    env.spawn_sotd();
    // A daemon that answers is running, so its exec is over and its environ is published.
    let _conn = connect_and_hello(&env.socket_path).await;
    let pid = env.daemon().as_ref().expect("a tracked daemon").id();
    assert!(env.daemon_try_wait().is_none(), "the daemon exited");
    let environ = std::fs::read(format!("/proc/{pid}/environ")).expect("read the daemon's environ");
    let mut names: Vec<String> = environ
        .split(|b| *b == 0)
        .filter_map(|kv| String::from_utf8_lossy(kv).split('=').next().map(str::to_owned))
        .filter(|k| k.starts_with("SOT_"))
        .collect();
    names.sort();
    // The harness hands every test daemon its hold folder, the two preview port knobs, and the Julia binary it found, when it
    // found one (`support::julia_binary`).
    let mut expected = vec!["SOT_COMM_HOME", "SOT_DOCS_PORT", "SOT_RUNTIME_DIR", "SOT_SELF_HOST", "SOT_TEST_HOLDS", "SOT_VIDEO_PORT"];
    if support::julia_binary().is_some() {
        expected.push("SOT_JULIA_BIN");
    }
    expected.sort();
    assert_eq!(names, expected, "the daemon's SOT_ variables");
}

/// A registry write waits for the lock the daemon and the comm scripts take.
#[test]
fn write_registry_waits_for_a_held_registry_lock() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join(".registry.lock");
    std::fs::write(&lock, format!("holder:-:-:-:{}:-\n", std::process::id())).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let root = dir.path().to_path_buf();
    let writer = std::thread::spawn(move || {
        support::write_registry(&root, |doc| {
            *doc = serde_json::json!({ "agents": { "waited": {} } });
            tx.send(()).unwrap();
        })
    });
    assert!(
        matches!(rx.recv_timeout(Duration::from_millis(500)), Err(std::sync::mpsc::RecvTimeoutError::Timeout)),
        "the update ran while the lock was held"
    );
    std::fs::remove_file(&lock).unwrap();
    rx.recv_timeout(Duration::from_secs(10)).expect("the update after the lock was released");
    writer.join().unwrap();
    let written = std::fs::read_to_string(dir.path().join("registry.json")).unwrap();
    assert!(written.contains("waited"), "{written}");
}

/// A comm registry is written only through `support::write_registry`: no other file in the tests folder writes or
/// renames a registry file or names its temp. It sees a write whose `registry.json` and call share a line; a path built
/// on one line and written on another is not seen, and a reviewer checks for it.
#[test]
fn every_registry_write_takes_the_registry_lock() {
    // Built with `concat!`, so this file does not hold the texts it looks for.
    let file = concat!("registry", ".json");
    let calls = [concat!("wri", "te("), concat!("rena", "me("), concat!("registry", ".json", ".")];
    let mut found = Vec::new();
    for (rel, text) in sot_platform::test_scan::rust_sources() {
        if !rel.starts_with("rust/backend/tests/") || rel == "rust/backend/tests/support/registry.rs" {
            continue;
        }
        for (n, line) in text.lines().enumerate() {
            if line.contains(file) && calls.iter().any(|c| line.contains(c)) {
                found.push(format!("{rel}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "a registry is written outside support::write_registry:\n{}", found.join("\n"));
}
