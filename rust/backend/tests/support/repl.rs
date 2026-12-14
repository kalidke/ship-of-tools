//! A REPL stand-in for Julia that keeps a value, and the calls that run code in it, for the suites that read one REPL
//! across daemons.

use super::{call, handoff, Conn, BOUND};
use serde_json::json;
use sot_protocol::{codec, op, Frame};
use std::path::{Path, PathBuf};

/// A `julia` stand-in that keeps a value: it says it is ready and answers each eval with a `stdout` frame of `x` (0,
/// and 41 once an eval's code was `x = 41`) and its pid, then the eval's `done` and its `res`; any other request gets
/// its `res` alone.
const KEEPING: &str = r#"#!/bin/sh
PATH=/usr/bin:/bin
x=0
printf '{"v":1,"id":0,"kind":"evt","op":"repl.ready","payload":{}}\n'
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -e 's/.*"id":\([0-9]*\).*/\1/')
  eid=$(printf '%s' "$line" | sed -n -e 's/.*"eval_id":\([0-9]*\).*/\1/p')
  case "$line" in *'"code":"x = 41"'*) x=41 ;; esac
  if [ -n "$eid" ]; then
    printf '{"v":1,"id":0,"kind":"evt","op":"repl.frame","payload":{"eval_id":%s,"frame":{"kind":"stdout","text":"%s %s"}}}\n' "$eid" "$x" "$$"
    printf '{"v":1,"id":0,"kind":"evt","op":"repl.frame","payload":{"eval_id":%s,"frame":{"kind":"done","eval_id":%s}}}\n' "$eid" "$eid"
  fi
  printf '{"v":1,"id":%s,"kind":"res","op":"repl.eval","payload":{}}\n' "$id"
done
"#;

/// [`KEEPING`] written into `folder`; its path, for `SOT_JULIA_BIN`.
pub fn keeping_julia(folder: &Path) -> PathBuf {
    let path = folder.join("keeping-julia");
    sot_platform::test_exec::write_executable(&path, KEEPING);
    path
}

/// The default row's id, from `workspace.list` with request id `id`.
pub async fn default_row(conn: &mut Conn, id: u64) -> String {
    let listed = call(conn, id, op::WORKSPACE_LIST, json!({})).await.payload;
    let rows = listed["workspaces"].as_array().cloned().unwrap_or_default();
    let row = rows.iter().find(|row| row["is_default"] == true).unwrap_or_else(|| panic!("no default row: {listed}"));
    row["workspace_id"].as_str().expect("a row id").to_owned()
}

/// The REPL state `workspace.list` (request id `id`) gives the row `workspace_id`.
pub async fn repl_state(conn: &mut Conn, id: u64, workspace_id: &str) -> String {
    let listed = call(conn, id, op::WORKSPACE_LIST, json!({})).await.payload;
    let rows = listed["workspaces"].as_array().cloned().unwrap_or_default();
    let row = rows.iter().find(|row| row["workspace_id"] == workspace_id).unwrap_or_else(|| panic!("no row {workspace_id}: {listed}"));
    row["repl_state"].as_str().unwrap_or_default().to_owned()
}

/// Runs `code` in `workspace_id`'s REPL with request id `id` (`repl.execute`): the stand-in's `x` and its pid.
pub async fn run_keeping(conn: &mut Conn, id: u64, workspace_id: &str, code: &str) -> (String, i32) {
    let req = json!({ "workspace_id": workspace_id, "input": { "kind": "eval", "code": code } });
    let ran = call(conn, id, op::REPL_EXECUTE, req).await.payload;
    let said = ran["stdout"].as_str().unwrap_or_default().trim().to_owned();
    let (x, pid) = said.split_once(' ').unwrap_or_else(|| panic!("the stand-in's x and pid, from {ran}"));
    (x.to_owned(), pid.parse().expect("a pid"))
}

/// The window's close on the daemon at `socket`, which ends every row and its REPL: a lease from this process, then
/// `fe.leaving` close; its answer.
pub async fn close(socket: &Path) -> serde_json::Value {
    let me = sot_platform::identity::challenge::self_identity().expect("this process's identity");
    let lease = sot_protocol::ops::FeLeaseReq { boot: me.boot, pid: me.pid, created: me.created, token: None };
    let mut conn = handoff(socket, &Frame::req(1, op::FE_LEASE, serde_json::to_value(&lease).expect("the lease"))).await;
    let granted = tokio::time::timeout(BOUND, codec::read_frame(&mut conn)).await.expect("the lease reply in time");
    let granted = granted.expect("the lease reply").0.payload;
    assert_eq!(granted["outcome"], "granted", "{granted}");
    let leaving = Frame::req(2, op::FE_LEAVING, json!({ "intent": "close" }));
    codec::write_frame(&mut conn, &leaving, None).await.expect("the close");
    let answer = tokio::time::timeout(BOUND, codec::read_frame(&mut conn)).await.expect("the close's answer in time");
    answer.expect("the close's answer").0.payload
}

/// Whether the process `pid` is gone within [`BOUND`].
pub async fn gone_within(pid: i32) -> bool {
    let deadline = tokio::time::Instant::now() + BOUND;
    // SAFETY: signal 0 checks for existence and sends nothing.
    while unsafe { libc::kill(pid, 0) } == 0 {
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    true
}
