//! The update outcomes on real daemons: `update.apply` against a pointer armed with the real updater, the automatic update
//! through the real stage, prepare and arm (an upstream repository, a release folder and an install-shaped prefix built
//! from real programs), the order of a close and an update, the cases an update must leave the daemon serving, and the
//! children an update starts ending with the daemon. Each status is read at the launched process (the guard exits as the
//! daemon did). Orderings the product leaves to chance are held by the daemon's held points (`SOT_TEST_GATES`, feature
//! `daemon-lifetime-faults`), which a case opens once it has seen what it wants to see. The capsule a case starts is
//! outside the daemon's lifetime and stays alive through an update restart.

use crate::ephemerals::{start_spinning_at, start_spinning_with};
use crate::fixture_owner::Fixture;
use crate::guard::{close_by_lease, lease, leave_with_close, Run};
use crate::observations::{engage, held_points, open};
use crate::routes::{all_ended, call_long, julia_bin, ready_row, supervisor_in};
use crate::support::{call, connect_and_hello, Env};
use crate::update_fixture;
use crate::SERIAL;
use sot_protocol::op;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The variables of an update case's daemon: a build the updater takes for a release, the update root and the folder of
/// held points under `case`.
fn vars(case: &Path, mode: &str, release_build: bool) -> Vec<(String, String)> {
    let (gates, folder) = held_points(case);
    let mut vars = vec![
        ("SOT_UPDATE_MODE".to_string(), mode.to_string()),
        (
            "SOT_UPDATE_ROOT".to_string(),
            case.join("updates").display().to_string(),
        ),
        (gates.to_string(), folder),
    ];
    if release_build {
        vars.push(("SOT_TEST_RELEASE_BUILD".to_string(), "1".to_string()));
    }
    vars
}

fn refs(vars: &[(String, String)]) -> Vec<(&str, &str)> {
    vars.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

/// Whether the daemon's log says `needle` within `bound`.
async fn log_says(run: &Run, needle: &str, bound: Duration) -> bool {
    let deadline = Instant::now() + bound;
    loop {
        if run.said().contains(needle) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Arm a release in `updates` with the real updater, as the pipeline's last step does, and return its tag.
async fn arm(updates: &Path) -> String {
    let target =
        sot_updater::platform::this_platform().expect("the test host is in the release matrix");
    let version = update_fixture::VERSION;
    let id = sot_updater::ReleaseIdentity {
        repo: "example/project".into(),
        tag: format!("v{version}"),
        version: version.into(),
        target: target.into(),
        asset: sot_updater::platform::platform_asset(version).expect("an asset for this platform"),
        asset_sha256: "0".repeat(64),
    };
    std::fs::create_dir_all(updates).expect("the updates root");
    let armed = sot_updater::pending::arm(
        updates,
        &id,
        &updates.join("checkout"),
        &"0".repeat(40),
        sot_updater::pending::Writer::Automatic,
    )
    .await
    .expect("arm the release");
    assert_eq!(armed, sot_updater::pending::ArmOutcome::Armed, "nothing newer was armed");
    id.tag
}

/// A ready capsule row, its supervisor watched; the row's state folder.
async fn row_with_supervisor(run: &Run, fx: &mut Fixture, label: &str) -> (usize, PathBuf) {
    let (mut conn, mut next_id) = connect_and_hello(&run.env.socket_path).await;
    let (_, state_dir) = ready_row(&run.env, &mut conn, &mut next_id, label).await;
    drop(conn);
    let (pid, created) = supervisor_in(&run.env, &state_dir)
        .await
        .expect("the capsule's supervisor answers");
    let supervisor = fx
        .watch(pid, Some(created), "the capsule's supervisor")
        .expect("an identity for the reported supervisor");
    (supervisor, state_dir)
}

fn alive(fx: &Fixture, index: usize) -> bool {
    !fx.identity(index).exited(Duration::from_secs(1))
}

/// A status of the launched process as the code it exited with, or the signal that ended it.
fn describe(status: Option<std::process::ExitStatus>) -> String {
    match status {
        None => "still running".to_string(),
        Some(s) => match (s.code(), s.signal()) {
            (Some(code), _) => format!("exit {code}"),
            (_, Some(signal)) => format!("signal {signal}"),
            _ => format!("{s:?}"),
        },
    }
}

/// An update asked for by `update.apply` against an armed pointer exits 75: the ephemeral tree the daemon started ends with
/// the daemon and the capsule stays.
#[tokio::test]
async fn update_apply_exits_75_ends_the_trees_and_leaves_the_capsule() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_apply_open_restart_75");
    let case = tempfile::tempdir().unwrap();
    let v = vars(case.path(), "notify", true);
    let mut spinning = start_spinning_with("updapply", &mut fx, false, &refs(&v)).await;
    let (pid, created) = supervisor_in(&spinning.run.env, &spinning.state_dir)
        .await
        .expect("the capsule's supervisor answers");
    let supervisor = fx
        .watch(pid, Some(created), "the capsule's supervisor")
        .expect("an identity for the reported supervisor");
    let tag = arm(&case.path().join("updates")).await;
    let (mut conn, id) = connect_and_hello(&spinning.run.env.socket_path).await;
    let applied = call(&mut conn, id, op::UPDATE_APPLY, serde_json::json!({})).await;
    drop(conn);
    fx.save("applied", &applied.payload);
    let status = spinning.run.status_within(Duration::from_secs(60)).await;
    fx.save("status", describe(status));
    fx.save(
        "tree_ended",
        all_ended(&fx, &spinning.ids, Duration::from_secs(10)),
    );
    fx.save("capsule_alive", alive(&fx, supervisor));
    let said = spinning.run.said();
    // The capsule stays by design: the window's close, through a successor, ends it.
    spinning.run.end_capsules().await;
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    let applied = fx.saved("applied").unwrap().to_string();
    assert!(
        applied.contains("\"ok\":true") && applied.contains(&tag),
        "update.apply: {applied}"
    );
    assert_eq!(fx.saved("status"), Some("exit 75"), "{said}");
    assert_eq!(
        fx.saved("tree_ended"),
        Some("true"),
        "the daemon's tree outlived the update restart"
    );
    assert_eq!(
        fx.saved("capsule_alive"),
        Some("true"),
        "the update restart took the capsule with it"
    );
}

/// `code` run in `workspace_id`'s REPL (`repl.execute`): the text of its value, else the whole reply.
async fn value_of(run: &Run, workspace_id: &str, code: &str) -> String {
    let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
    let req = serde_json::json!({ "workspace_id": workspace_id, "input": { "kind": "eval", "code": code }, "timeout_ms": 120_000 });
    let ran = call_long(&mut conn, id, op::REPL_EXECUTE, req, Duration::from_secs(300)).await.payload;
    ran["values"][0]["text"].as_str().map_or_else(|| format!("no value: {ran}"), str::to_owned)
}

/// An update restart keeps the row's REPL: the Julia process that holds the row's variables outlives the daemon's exit
/// 75, and a successor on the same state reaches that process with its variables. The capsule stays, as before, and
/// the successor's close ends both.
#[tokio::test]
#[ignore = "needs a Julia 1.12 (SOT_JULIA_BIN, else julia); run by the harness job with --include-ignored"]
async fn update_apply_exits_75_keeps_the_repl_and_the_capsule() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_apply_keeps_the_repl");
    let case = tempfile::tempdir().unwrap();
    let julia = julia_bin();
    let mut v = vars(case.path(), "notify", true);
    v.push(("SOT_JULIA_BIN".to_string(), julia.clone()));
    let mut run = Run::start("updrepl", &refs(&v), false).await;
    let (mut conn, mut next_id) = connect_and_hello(&run.env.socket_path).await;
    let (row, state_dir) = ready_row(&run.env, &mut conn, &mut next_id, "updrepl").await;
    drop(conn);
    let (pid, created) = supervisor_in(&run.env, &state_dir).await.expect("the capsule's supervisor answers");
    let supervisor = fx.watch(pid, Some(created), "the capsule's supervisor").expect("an identity for the supervisor");
    let pid_text = value_of(&run, &row, "global x = 41; getpid()").await;
    let p: i32 = pid_text.parse().unwrap_or_else(|_| panic!("the REPL's pid: {pid_text}"));
    let repl = fx.watch(p, None, "the REPL's Julia").expect("an identity for the REPL's Julia");
    arm(&case.path().join("updates")).await;
    let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
    let applied = call(&mut conn, id, op::UPDATE_APPLY, serde_json::json!({})).await;
    drop(conn);
    fx.save("applied", &applied.payload);
    let status = run.status_within(Duration::from_secs(60)).await;
    fx.save("status", describe(status));
    tokio::time::sleep(Duration::from_secs(2)).await;
    fx.save("repl_alive", alive(&fx, repl));
    if status.is_some() {
        run.successor(&[("SOT_JULIA_BIN", julia.as_str())]).await;
        fx.save("reached", value_of(&run, &row, "(x + 1, getpid())").await);
    }
    fx.save("capsule_alive", alive(&fx, supervisor));
    let said = run.said();
    run.end_capsules().await;
    fx.save("repl_ended", fx.identity(repl).exited(Duration::from_secs(10)));
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(fx.saved("status"), Some("exit 75"), "{said}");
    assert_eq!(fx.saved("repl_alive"), Some("true"), "the REPL's Julia process ended with the daemon's update restart");
    assert_eq!(fx.saved("reached"), Some(format!("(42, {p})").as_str()), "the successor did not reach the same REPL");
    assert_eq!(fx.saved("capsule_alive"), Some("true"), "the update restart took the capsule with it");
    assert_eq!(fx.saved("repl_ended"), Some("true"), "the window's close left the REPL running");
}

/// A connection of the window `instance` (its hello names the declared host and the instance, as a window's), and its
/// hello's reply.
async fn window(socket: &Path, instance: &str) -> (crate::support::Conn, serde_json::Value) {
    let stream = crate::support::poll_until(|| crate::support::try_connect(socket), crate::support::BOUND, "the socket").await;
    let mut conn = tokio::io::BufReader::new(stream);
    let hello = sot_protocol::HelloReq {
        instance: Some(instance.to_string()),
        name: Some("fe@host-a".to_string()),
        ..sot_protocol::HelloReq::this_process(instance, "fe", Some("host-a".to_string())).expect("this process's account")
    };
    let reply = call(&mut conn, 1, op::HELLO, serde_json::to_value(&hello).expect("a hello")).await;
    (conn, reply.payload)
}

/// Sends the request `id` and reads `conn` within `bound` until its reply has come and a `repl.frame` of `kind` for the
/// run `eval_id`: the reply's payload (`Null` when it never came) and whether the frame came.
async fn request_and_frame(conn: &mut crate::support::Conn, id: u64, req: (&str, serde_json::Value), run: (u64, &str), bound: Duration) -> (serde_json::Value, bool) {
    use sot_protocol::{codec, Frame, Kind};
    codec::write_frame(conn, &Frame::req(id, req.0, req.1), None).await.expect("write_frame");
    let (mut reply, mut seen) = (serde_json::Value::Null, false);
    let read = async {
        while reply.is_null() || !seen {
            let (frame, _) = codec::read_frame(conn).await.expect("read_frame");
            if frame.id == id && frame.kind != Kind::Evt {
                reply = frame.payload;
            } else if frame.op == op::REPL_FRAME && frame.payload["eval_id"] == run.0 {
                seen |= frame.payload["frame"]["kind"] == run.1;
            }
        }
    };
    let _ = tokio::time::timeout(bound, read).await;
    (reply, seen)
}

/// A run a window began before an update restart is the window's after it (sidecars' REPL host section): the successor
/// attaches the REPL at its start, so the row's REPL reads `ready` before any request; the window's next hello names
/// the run by the window's own number; the window's interrupt reaches the run, and the window is written its `done`
/// under that number. The REPL keeps its process and its variables.
#[tokio::test]
#[ignore = "needs a Julia 1.12 (SOT_JULIA_BIN, else julia); run by the harness job with --include-ignored"]
async fn a_window_reconnected_after_an_update_restart_reopens_and_interrupts_its_run() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_reopens_a_windows_run");
    let case = tempfile::tempdir().unwrap();
    let julia = julia_bin();
    let mut v = vars(case.path(), "notify", true);
    v.push(("SOT_JULIA_BIN".to_string(), julia.clone()));
    let mut run = Run::start("updrun", &refs(&v), false).await;
    let (mut conn, mut next_id) = connect_and_hello(&run.env.socket_path).await;
    let (row, _) = ready_row(&run.env, &mut conn, &mut next_id, "updrun").await;
    drop(conn);
    let pid_text = value_of(&run, &row, "global x = 41; getpid()").await;
    let p: i32 = pid_text.parse().unwrap_or_else(|_| panic!("the REPL's pid: {pid_text}"));
    let repl = fx.watch(p, None, "the REPL's Julia").expect("an identity for the REPL's Julia");
    let (mut win, _) = window(&run.env.socket_path, "window-u8").await;
    let code = "println(\"looping\"); flush(stdout); try; while true; sleep(0.05); end; catch e; global caught = string(typeof(e)); end";
    let eval = (op::REPL_EVAL, serde_json::json!({ "workspace_id": row, "code": code, "eval_id": 7 }));
    let (_, looping) = request_and_frame(&mut win, 2, eval, (7, "stdout"), Duration::from_secs(120)).await;
    fx.save("looping", looping);
    drop(win);
    arm(&case.path().join("updates")).await;
    let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
    fx.save("applied", &call(&mut conn, id, op::UPDATE_APPLY, serde_json::json!({})).await.payload);
    drop(conn);
    let status = run.status_within(Duration::from_secs(60)).await;
    fx.save("status", describe(status));
    if status.is_some() {
        run.successor(&[("SOT_JULIA_BIN", julia.as_str())]).await;
        let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
        fx.save("state", crate::support::repl::repl_state(&mut conn, id, &row).await);
        drop(conn);
        let (mut win, hello) = window(&run.env.socket_path, "window-u8").await;
        fx.save("running", &hello["repl_running"]);
        let interrupt = (op::REPL_INTERRUPT, serde_json::json!({ "workspace_id": row, "eval_ids": [7] }));
        let (interrupted, done) = request_and_frame(&mut win, 2, interrupt, (7, "done"), Duration::from_secs(60)).await;
        fx.save("interrupted", &interrupted["interrupted"]);
        fx.save("done", done);
        fx.save("after", value_of(&run, &row, "(x, caught, getpid())").await);
    }
    let said = run.said();
    run.end_capsules().await;
    fx.save("repl_ended", fx.identity(repl).exited(Duration::from_secs(10)));
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(fx.saved("looping"), Some("true"), "the window's run never began");
    assert_eq!(fx.saved("status"), Some("exit 75"), "{said}");
    assert_eq!(fx.saved("state"), Some("ready"), "the successor had not attached the REPL at its start");
    assert_eq!(fx.saved("running"), Some("[7]"), "the window's hello did not name its run");
    assert_eq!(fx.saved("interrupted"), Some("true"), "the window's interrupt did not reach its run");
    assert_eq!(fx.saved("done"), Some("true"), "the window was not written its run's done under its own number");
    assert_eq!(fx.saved("after"), Some(format!("(41, \"InterruptException\", {p})").as_str()), "{said}");
    assert_eq!(fx.saved("repl_ended"), Some("true"), "the window's close left the REPL running");
}

/// A window started again after an update restart, another instance of the same declared host, is named a run its
/// earlier instance began (sidecars' REPL host section): its hello names the run by the daemon's number, with the run's
/// row, and its interrupt reaches the run, whose `done` it is written; once the earlier instance's hello has named the
/// run by its own number, a third instance's hello does not name it.
#[tokio::test]
#[ignore = "needs a Julia 1.12 (SOT_JULIA_BIN, else julia); run by the harness job with --include-ignored"]
async fn a_window_started_again_after_an_update_restart_is_named_the_run_and_interrupts_it() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_names_the_run_to_a_new_window");
    let case = tempfile::tempdir().unwrap();
    let julia = julia_bin();
    let mut v = vars(case.path(), "notify", true);
    v.push(("SOT_JULIA_BIN".to_string(), julia.clone()));
    let mut run = Run::start("updnew", &refs(&v), false).await;
    let (mut conn, mut next_id) = connect_and_hello(&run.env.socket_path).await;
    let (row, _) = ready_row(&run.env, &mut conn, &mut next_id, "updnew").await;
    drop(conn);
    let pid_text = value_of(&run, &row, "getpid()").await;
    let p: i32 = pid_text.parse().unwrap_or_else(|_| panic!("the REPL's pid: {pid_text}"));
    let repl = fx.watch(p, None, "the REPL's Julia").expect("an identity for the REPL's Julia");
    let (mut win, _) = window(&run.env.socket_path, "window-u10").await;
    let code = "println(\"looping\"); flush(stdout); try; while true; sleep(0.05); end; catch e; global caught = string(typeof(e)); end";
    let eval = (op::REPL_EVAL, serde_json::json!({ "workspace_id": row, "code": code, "eval_id": 7 }));
    let (_, looping) = request_and_frame(&mut win, 2, eval, (7, "stdout"), Duration::from_secs(120)).await;
    fx.save("looping", looping);
    drop(win);
    arm(&case.path().join("updates")).await;
    let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
    fx.save("applied", &call(&mut conn, id, op::UPDATE_APPLY, serde_json::json!({})).await.payload);
    drop(conn);
    let status = run.status_within(Duration::from_secs(60)).await;
    fx.save("status", describe(status));
    if status.is_some() {
        run.successor(&[("SOT_JULIA_BIN", julia.as_str())]).await;
        let (mut again, hello) = window(&run.env.socket_path, "window-u10-again").await;
        let number = hello["repl_running"][0].as_u64().unwrap_or_default();
        fx.save("named", format!("{:?}", (hello["repl_running"].as_array().map(Vec::len), number >= 1 << 40)));
        let record = &hello["repl_text"][0];
        fx.save("record", format!("{:?}", (record["eval_id"] == number, record["workspace_id"] == row.as_str())));
        let (_, earlier) = window(&run.env.socket_path, "window-u10").await;
        fx.save("earlier", &earlier["repl_running"]);
        let (_, third) = window(&run.env.socket_path, "window-u10-third").await;
        fx.save("third", &third["repl_running"]);
        let interrupt = (op::REPL_INTERRUPT, serde_json::json!({ "workspace_id": row, "eval_ids": [number] }));
        let (interrupted, done) = request_and_frame(&mut again, 2, interrupt, (number, "done"), Duration::from_secs(60)).await;
        fx.save("interrupted", &interrupted["interrupted"]);
        fx.save("done", done);
        fx.save("after", value_of(&run, &row, "caught").await);
    }
    let said = run.said();
    run.end_capsules().await;
    fx.save("repl_ended", fx.identity(repl).exited(Duration::from_secs(10)));
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(fx.saved("looping"), Some("true"), "the window's run never began");
    assert_eq!(fx.saved("status"), Some("exit 75"), "{said}");
    assert_eq!(fx.saved("named"), Some("(Some(1), true)"), "the new window's hello did not name the run by the daemon's number");
    assert_eq!(fx.saved("record"), Some("(true, true)"), "the new window was not given the run's row");
    assert_eq!(fx.saved("earlier"), Some("[7]"), "the earlier window's hello did not name its run");
    assert_eq!(fx.saved("third"), Some("null"), "a third window was named the run after its own window's hello");
    assert_eq!(fx.saved("interrupted"), Some("true"), "the new window's interrupt did not reach the run");
    assert_eq!(fx.saved("done"), Some("true"), "the new window was not written the run's done");
    assert_eq!(fx.saved("after"), Some("\"InterruptException\""), "{said}");
    assert_eq!(fx.saved("repl_ended"), Some("true"), "the window's close left the REPL running");
}

/// A window that reconnects after an update restart is given what its run printed while no daemon ran (sidecars' REPL
/// host section): the run prints `gap-mark` once the daemon has exited and before its successor starts, and the
/// window's hello names the run and carries that text under the window's number, and none of what the run printed
/// before the restart.
#[tokio::test]
#[ignore = "needs a Julia 1.12 (SOT_JULIA_BIN, else julia); run by the harness job with --include-ignored"]
async fn a_reconnected_window_is_given_what_its_run_printed_while_the_daemon_was_away() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_gives_the_gaps_text");
    let case = tempfile::tempdir().unwrap();
    let julia = julia_bin();
    let mut v = vars(case.path(), "notify", true);
    v.push(("SOT_JULIA_BIN".to_string(), julia.clone()));
    let mut run = Run::start("updgap", &refs(&v), false).await;
    let (mut conn, mut next_id) = connect_and_hello(&run.env.socket_path).await;
    let (row, _) = ready_row(&run.env, &mut conn, &mut next_id, "updgap").await;
    drop(conn);
    let pid_text = value_of(&run, &row, "getpid()").await;
    let p: i32 = pid_text.parse().unwrap_or_else(|_| panic!("the REPL's pid: {pid_text}"));
    let repl = fx.watch(p, None, "the REPL's Julia").expect("an identity for the REPL's Julia");
    let (go, said) = (case.path().join("gap-go"), case.path().join("gap-said"));
    let (go_jl, said_jl) = (format!("{:?}", go.display().to_string()), format!("{:?}", said.display().to_string()));
    let code = format!("println(\"before-mark\"); flush(stdout); while !isfile({go_jl}); sleep(0.05); end; println(\"gap-mark\"); flush(stdout); touch({said_jl}); try; while true; sleep(0.05); end; catch; end");
    let (mut win, _) = window(&run.env.socket_path, "window-u9").await;
    let eval = (op::REPL_EVAL, serde_json::json!({ "workspace_id": row, "code": code, "eval_id": 9 }));
    let (_, began) = request_and_frame(&mut win, 2, eval, (9, "stdout"), Duration::from_secs(120)).await;
    fx.save("began", began);
    drop(win);
    arm(&case.path().join("updates")).await;
    let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
    fx.save("applied", &call(&mut conn, id, op::UPDATE_APPLY, serde_json::json!({})).await.payload);
    drop(conn);
    let status = run.status_within(Duration::from_secs(60)).await;
    fx.save("status", describe(status));
    if status.is_some() {
        std::fs::write(&go, "").expect("the run's go");
        let deadline = Instant::now() + Duration::from_secs(60);
        while !said.exists() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        fx.save("printed_in_the_gap", said.exists());
        run.successor(&[("SOT_JULIA_BIN", julia.as_str())]).await;
        // The child refuses a second eval at once, after it printed the mark, so the successor has read the mark's
        // line off the host's lane before it reads this answer, and before the window's hello.
        fx.save("busy", value_of(&run, &row, "1").await);
        let (win, hello) = window(&run.env.socket_path, "window-u9").await;
        fx.save("running", &hello["repl_running"]);
        fx.save("text", &hello["repl_text"]);
        drop(win);
    }
    let said_by = run.said();
    run.end_capsules().await;
    fx.save("repl_ended", fx.identity(repl).exited(Duration::from_secs(10)));
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(fx.saved("began"), Some("true"), "the window's run never began");
    assert_eq!(fx.saved("status"), Some("exit 75"), "{said_by}");
    assert_eq!(fx.saved("printed_in_the_gap"), Some("true"), "the run did not print while no daemon ran");
    assert_eq!(fx.saved("running"), Some("[9]"), "the window's hello did not name its run");
    let text: serde_json::Value = serde_json::from_str(fx.saved("text").unwrap_or("null")).expect("the text as JSON");
    assert_eq!(text, serde_json::json!([{ "eval_id": 9, "text": "gap-mark\n", "workspace_id": row }]), "{said_by}");
    assert_eq!(fx.saved("repl_ended"), Some("true"), "the window's close left the REPL running");
}

/// A close that began first keeps its own exit: the update's decision finds the lease past `Open` and exits nothing.
#[tokio::test]
async fn a_close_that_began_first_keeps_its_exit_over_an_update() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("close_commits_before_update");
    let case = tempfile::tempdir().unwrap();
    let v = vars(case.path(), "notify", true);
    let mut run = Run::boot(Env::new("updclose"), &refs(&v), false, false).await;
    arm(&case.path().join("updates")).await;
    engage(case.path(), "update-go");
    engage(case.path(), "close-go");
    let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
    let applied = call(&mut conn, id, op::UPDATE_APPLY, serde_json::json!({})).await;
    drop(conn);
    assert_eq!(applied.payload["ok"], true, "{:?}", applied.payload);
    // The update waits at its held point; the close begins and is held in its own.
    close_by_lease(&run.env).await;
    fx.save(
        "close_began",
        log_says(
            &run,
            "shutting down: ending this computer's sessions",
            Duration::from_secs(30),
        )
        .await,
    );
    open(case.path(), "update-go");
    fx.save(
        "update_skipped",
        log_says(&run, "update exit skipped", Duration::from_secs(30)).await,
    );
    open(case.path(), "close-go");
    let status = run.status_within(Duration::from_secs(60)).await;
    fx.save("status", describe(status));
    let said = run.said();
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(fx.saved("close_began"), Some("true"), "{said}");
    assert_eq!(
        fx.saved("update_skipped"),
        Some("true"),
        "the update was not skipped:\n{said}"
    );
    assert_eq!(
        fx.saved("status"),
        Some("exit 0"),
        "the close's exit did not stand:\n{said}"
    );
    assert!(
        !said.contains("update committed"),
        "an update committed during the close:\n{said}"
    );
}

/// An update committed first stands: a close the window sends afterwards does not begin, and the daemon exits 75.
#[tokio::test]
async fn an_update_committed_first_is_not_undone_by_a_later_close() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_commits_before_close");
    let case = tempfile::tempdir().unwrap();
    let v = vars(case.path(), "notify", true);
    let mut run = Run::boot(Env::new("updcommit"), &refs(&v), false, false).await;
    // A window holds a lease from before the update.
    let mut held = lease(&run.env).await;
    arm(&case.path().join("updates")).await;
    engage(case.path(), "update-committed");
    let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
    let applied = call(&mut conn, id, op::UPDATE_APPLY, serde_json::json!({})).await;
    drop(conn);
    assert_eq!(applied.payload["ok"], true, "{:?}", applied.payload);
    fx.save(
        "committed",
        log_says(
            &run,
            "update committed: exiting 75",
            Duration::from_secs(30),
        )
        .await,
    );
    // The exit is held after the commit; the window now closes.
    leave_with_close(&mut held).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    fx.save(
        "close_began",
        run.said()
            .contains("shutting down: ending this computer's sessions"),
    );
    open(case.path(), "update-committed");
    let status = run.status_within(Duration::from_secs(60)).await;
    fx.save("status", describe(status));
    let said = run.said();
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(fx.saved("committed"), Some("true"), "{said}");
    assert_eq!(
        fx.saved("close_began"),
        Some("false"),
        "a close began after the update was committed:\n{said}"
    );
    assert_eq!(fx.saved("status"), Some("exit 75"), "{said}");
}

/// An update the daemon may not take leaves it serving: a build that is not a release refuses, and a release build with
/// nothing armed refuses; both answer, neither exits, and the capsule stays.
#[tokio::test]
async fn an_update_the_daemon_may_not_take_leaves_it_serving() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_ineligible");
    for (release_build, said_so) in [(false, "disabled: dev build"), (true, "nothing armed")] {
        let case = tempfile::tempdir().unwrap();
        let v = vars(case.path(), "notify", release_build);
        let mut run = Run::boot(Env::new("updno"), &refs(&v), false, false).await;
        let (supervisor, _) = row_with_supervisor(&run, &mut fx, "kept").await;
        let (mut conn, id) = connect_and_hello(&run.env.socket_path).await;
        let applied = call(&mut conn, id, op::UPDATE_APPLY, serde_json::json!({})).await;
        fx.save("ok", applied.payload["ok"].to_string());
        fx.save(
            "status",
            applied.payload["status"].as_str().unwrap_or_default(),
        );
        // Well past the apply's own delay: nothing exits.
        tokio::time::sleep(Duration::from_secs(3)).await;
        let serving = tokio::time::timeout(
            Duration::from_secs(5),
            connect_and_hello(&run.env.socket_path),
        )
        .await
        .is_ok();
        fx.save("serving", serving);
        fx.save(
            "still_running",
            run.status_within(Duration::ZERO).await.is_none(),
        );
        fx.save("capsule_alive", alive(&fx, supervisor));
        drop(conn);
        // The close ends the row; a daemon that exited is replaced by a successor that closes: the assertions say why.
        let closed = run.end_capsules().await;
        let said = run.said();
        let cleanup = fx.cleanup();
        assert!(cleanup.complete(), "{cleanup:?}");
        assert_eq!(
            fx.saved("ok"),
            Some("false"),
            "release build {release_build}"
        );
        assert_eq!(
            fx.saved("status"),
            Some(said_so),
            "release build {release_build}"
        );
        assert_eq!(
            fx.saved("serving"),
            Some("true"),
            "release build {release_build}: the daemon stopped serving:\n{said}"
        );
        assert_eq!(
            fx.saved("still_running"),
            Some("true"),
            "release build {release_build}: the daemon exited:\n{said}"
        );
        assert_eq!(
            fx.saved("capsule_alive"),
            Some("true"),
            "release build {release_build}"
        );
        assert_eq!(
            describe(closed),
            "exit 0",
            "release build {release_build}:\n{said}"
        );
    }
}

/// A stub program for the daemon's PATH that starts a tree and waits: its own pid and its sleeper's go to files in `case`.
fn hanging_stub(case: &Path, program: &str) -> PathBuf {
    let stubs = case.join(format!("{program}-stub"));
    std::fs::create_dir_all(&stubs).unwrap();
    sot_platform::test_exec::write_executable(
        &stubs.join(program),
        format!(
            "#!/bin/sh\necho $$ > '{0}/{program}.pid'\n(trap '' HUP TERM; exec sleep 100) &\necho $! > '{0}/{program}.sleeper'\nwait\n",
            case.display()
        ),
    );
    stubs
}

fn path_with(first: &Path) -> String {
    format!(
        "{}:{}",
        first.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

/// The pids a stub wrote: the stub itself and its sleeper, watched once both are there.
async fn watch_stub(fx: &mut Fixture, case: &Path, program: &str) -> Vec<usize> {
    let read = |name: &str| {
        std::fs::read_to_string(case.join(format!("{program}.{name}")))
            .ok()
            .and_then(|t| t.trim().parse::<i32>().ok())
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let (Some(stub), Some(sleeper)) = (read("pid"), read("sleeper")) {
            return vec![
                fx.watch(stub, None, &format!("the {program} stub"))
                    .expect("an identity for the stub"),
                fx.watch(sleeper, None, &format!("the {program} stub's sleeper"))
                    .expect("an identity for the sleeper"),
            ];
        }
        assert!(
            Instant::now() < deadline,
            "the {program} stub never started"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The daemon is ended (SIGKILL, which it sends itself) while an updater command runs: the command and what it started end
/// with it, and the capsule stays.
async fn update_command_ends_with_the_daemon(program: &str, automatic: bool, tag: &str) {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new(&format!("update_{program}_raw_death"));
    let case = tempfile::tempdir().unwrap();
    let stubs = hanging_stub(case.path(), program);
    let mut v = vars(case.path(), if automatic { "auto" } else { "notify" }, true);
    v.push(("PATH".to_string(), path_with(&stubs)));
    let release = automatic.then(|| update_fixture::build(&case.path().join("release-fixture")));
    if let Some(release) = &release {
        v.push(("SOT_UPDATE_FETCHER".to_string(), release.fetcher.clone()));
    }
    let run = match &release {
        Some(release) => Run::boot_at(Env::new(tag), &release.daemon, &refs(&v)).await,
        None => Run::boot(Env::new(tag), &refs(&v), false, false).await,
    };
    let (supervisor, _) = row_with_supervisor(&run, &mut fx, "kept").await;
    // The check runs on a connection of its own and does not answer while the stub hangs.
    let check = if automatic {
        open(case.path(), "update-check-go");
        None
    } else {
        let socket = run.env.socket_path.clone();
        Some(tokio::spawn(async move {
            let (mut conn, id) = connect_and_hello(&socket).await;
            let _ = call(&mut conn, id, op::UPDATE_CHECK, serde_json::json!({})).await;
        }))
    };
    let ids = watch_stub(&mut fx, case.path(), program).await;
    fx.save("before", ids.iter().all(|i| alive(&fx, *i)));
    run.daemon_does("raise:9");
    if let Some(check) = check {
        check.abort();
    }
    let mut run = run;
    let status = run.status_within(Duration::from_secs(60)).await;
    fx.save("status", describe(status));
    fx.save("ended", all_ended(&fx, &ids, Duration::from_secs(10)));
    fx.save("capsule_alive", alive(&fx, supervisor));
    let said = run.said();
    // The capsule stays by design: the window's close, through a successor, ends it.
    run.end_capsules().await;
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(
        fx.saved("before"),
        Some("true"),
        "the {program} stub was not running when the daemon ended:\n{said}"
    );
    assert_eq!(fx.saved("status"), Some("signal 9"), "{said}");
    assert_eq!(
        fx.saved("ended"),
        Some("true"),
        "the updater's {program} tree outlived the daemon"
    );
    assert_eq!(
        fx.saved("capsule_alive"),
        Some("true"),
        "the daemon's end took the capsule with it"
    );
}

#[tokio::test]
async fn the_discovery_command_ends_with_the_daemon() {
    update_command_ends_with_the_daemon("curl", false, "updcurl").await;
}

#[tokio::test]
async fn the_prepare_command_ends_with_the_daemon() {
    update_command_ends_with_the_daemon("git", true, "updgit").await;
}

/// The automatic update, end to end on real programs: the check finds the release in the folder, the stage extracts the
/// archive with `tar`, the prepare adds the tag's worktree with `git`, the arm writes the pointer, and with no window
/// attached the daemon exits 75. The daemon's tree ends and the capsule stays.
#[tokio::test]
async fn the_automatic_update_exits_75_when_no_window_is_attached() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_auto_open_restart_75");
    let case = tempfile::tempdir().unwrap();
    let release = update_fixture::build(&case.path().join("release-fixture"));
    let mut v = vars(case.path(), "auto", true);
    v.push(("SOT_UPDATE_FETCHER".to_string(), release.fetcher.clone()));
    // The daemon starts the tree itself: no request is open on the daemon when the automatic decision comes.
    let mut spinning =
        start_spinning_at("updauto", &mut fx, false, &refs(&v), Some(&release.daemon)).await;
    let (pid, created) = supervisor_in(&spinning.run.env, &spinning.state_dir)
        .await
        .expect("the capsule's supervisor answers");
    let supervisor = fx
        .watch(pid, Some(created), "the capsule's supervisor")
        .expect("an identity for the reported supervisor");
    open(case.path(), "update-check-go");
    let status = spinning.run.status_within(Duration::from_secs(180)).await;
    fx.save("status", describe(status));
    fx.save(
        "tree_ended",
        all_ended(&fx, &spinning.ids, Duration::from_secs(10)),
    );
    fx.save("capsule_alive", alive(&fx, supervisor));
    let said = spinning.run.said();
    // The capsule stays by design: the window's close, through a successor, ends it.
    spinning.run.end_capsules().await;
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert!(
        said.contains("auto mode: armed and no clients attached"),
        "the update was not armed through the pipeline:\n{said}"
    );
    assert_eq!(fx.saved("status"), Some("exit 75"), "{said}");
    assert_eq!(
        fx.saved("tree_ended"),
        Some("true"),
        "the daemon's tree outlived the update restart"
    );
    assert_eq!(
        fx.saved("capsule_alive"),
        Some("true"),
        "the update restart took the capsule with it"
    );
}

/// The same pipeline with a window attached at the automatic decision: the release is armed and the daemon stays up.
#[tokio::test]
async fn the_automatic_update_waits_while_a_window_is_attached() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_auto_client_attached");
    let case = tempfile::tempdir().unwrap();
    let release = update_fixture::build(&case.path().join("release-fixture"));
    let mut v = vars(case.path(), "auto", true);
    v.push(("SOT_UPDATE_FETCHER".to_string(), release.fetcher.clone()));
    let mut run = Run::boot_at(Env::new("updattach"), &release.daemon, &refs(&v)).await;
    let (supervisor, _) = row_with_supervisor(&run, &mut fx, "kept").await;
    let (_attached, _) = connect_and_hello(&run.env.socket_path).await;
    open(case.path(), "update-check-go");
    fx.save(
        "deferred",
        log_says(&run, "armed but clients attached", Duration::from_secs(90)).await,
    );
    tokio::time::sleep(Duration::from_secs(2)).await;
    fx.save(
        "still_running",
        run.status_within(Duration::ZERO).await.is_none(),
    );
    fx.save("capsule_alive", alive(&fx, supervisor));
    let armed = sot_updater::pending::read(
        &release.updates,
        sot_updater::platform::this_platform().expect("the test host is in the release matrix"),
    )
    .await;
    fx.save("armed", matches!(armed, Ok(Some(_))));
    drop(_attached);
    // The close ends the row; a daemon that exited is replaced by a successor that closes: the assertions say why.
    let closed = run.end_capsules().await;
    let said = run.said();
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(fx.saved("deferred"), Some("true"), "{said}");
    assert_eq!(
        fx.saved("armed"),
        Some("true"),
        "the release was not armed:\n{said}"
    );
    assert_eq!(
        fx.saved("still_running"),
        Some("true"),
        "the daemon exited with a window attached:\n{said}"
    );
    assert_eq!(fx.saved("capsule_alive"), Some("true"));
    assert_eq!(describe(closed), "exit 0", "{said}");
}

/// A connection to the daemon at `socket` and its hello reply's payload.
async fn hello_payload(socket: &Path, client: &str) -> (crate::support::Conn, serde_json::Value) {
    let stream = crate::support::poll_until(
        || async { crate::support::try_connect(socket).await },
        crate::support::BOUND,
        "the daemon's socket to accept a connection",
    )
    .await;
    let mut conn = tokio::io::BufReader::new(stream);
    let hello = sot_protocol::HelloReq::this_process(client, "", Some("host-a".to_string())).expect("this process's account");
    let reply = call(&mut conn, 1, op::HELLO, serde_json::to_value(&hello).unwrap()).await;
    assert!(reply.payload.get("error").is_none(), "hello refused: {:?}", reply.payload);
    (conn, reply.payload)
}

/// The `update.state` events `conn` is sent, in order, through the one that says ready.
async fn told_through_ready(conn: &mut crate::support::Conn, bound: Duration) -> Vec<serde_json::Value> {
    let read = async {
        let mut told = Vec::new();
        loop {
            let (frame, _) = sot_protocol::codec::read_frame(conn).await.expect("a frame from the daemon");
            if frame.kind == sot_protocol::Kind::Evt && frame.op == op::UPDATE_STATE {
                let ready = frame.payload["phase"] == "ready";
                told.push(frame.payload);
                if ready {
                    return told;
                }
            }
        }
    };
    tokio::time::timeout(bound, read).await.expect("the daemon told no ready update within the bound")
}

/// The state of the daemon's update reaches a window: two connections attached before the check read `unchecked` in
/// their hellos and are each told the states of the real stage, prepare and arm as events, in order, none twice, ending
/// on the same ready state; a connection made after the arm reads that state in its hello and is told nothing more.
#[tokio::test]
async fn a_window_attached_before_the_check_is_told_each_state_and_a_later_one_reads_ready_in_its_hello() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("update_state_told");
    let case = tempfile::tempdir().unwrap();
    let release = update_fixture::build(&case.path().join("release-fixture"));
    let mut v = vars(case.path(), "notify", true);
    v.push(("SOT_UPDATE_FETCHER".to_string(), release.fetcher.clone()));
    let mut run = Run::boot_at(Env::new("updtold"), &release.daemon, &refs(&v)).await;
    let (mut first, before) = hello_payload(&run.env.socket_path, "update-state-first").await;
    let (mut second, _) = hello_payload(&run.env.socket_path, "update-state-second").await;
    open(case.path(), "update-check-go");
    let told = told_through_ready(&mut first, Duration::from_secs(120)).await;
    let told_second = told_through_ready(&mut second, Duration::from_secs(30)).await;
    let (mut late, after) = hello_payload(&run.env.socket_path, "update-state-late").await;
    // Nothing follows the hello of a connection that read the latest state in it.
    let quiet = tokio::time::timeout(Duration::from_secs(1), told_through_ready(&mut late, Duration::from_secs(5))).await.is_err();
    fx.save("told", serde_json::Value::Array(told.clone()));
    drop((first, second, late));
    let closed = run.end_capsules().await;
    let said = run.said();
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");

    assert_eq!(before["update"]["phase"], "unchecked", "the hello before the check: {before}\n{said}");
    let rank = |state: &serde_json::Value| ["found", "preparing", "ready"].iter().position(|p| state["phase"] == *p);
    for states in [&told, &told_second] {
        let steps: Vec<_> = states.iter().filter(|s| s["phase"] != "unchecked").collect();
        assert!(steps.iter().all(|s| rank(s).is_some() && s["version"] == update_fixture::VERSION), "{states:?}\n{said}");
        assert!(steps.windows(2).all(|pair| rank(pair[0]) < rank(pair[1])), "a state told out of order or twice: {states:?}");
    }
    let about = |state: &serde_json::Value| (state["phase"].clone(), state["version"].clone(), state["detail"].clone());
    let ready = told.last().expect("a last state");
    assert_eq!(ready["phase"], "ready", "{told:?}");
    assert_eq!(told_second.last().map(about), Some(about(ready)), "two windows told two different latest states");
    assert_eq!(about(&after["update"]), about(ready), "the later hello: {after}");
    assert!(quiet, "a connection that read the state in its hello was told it again");
    assert_eq!(describe(closed), "exit 0", "{said}");
}

/// A daemon whose program at its path no longer speaks the REPL hosts' lane ends its REPLs at its end, where it otherwise
/// leaves them running: an older release put in its place (here a script that exits 2, as a program older than the
/// hosts does to `repl-host --protocol`) could not reach them, and a row would get a second Julia. The daemon runs from a
/// copy beside its capsule, and its end is its TERM.
#[tokio::test]
async fn a_daemon_whose_program_no_longer_speaks_the_lane_ends_its_repls() {
    let _serial = SERIAL.lock().await;
    let mut fx = Fixture::new("older_program_ends_the_repls");
    let env = Env::new("updolder");
    let bin = env._tmp.path().join("install").join("bin");
    std::fs::create_dir_all(&bin).expect("the install's bin folder");
    let daemon = bin.join("sotd");
    sot_platform::test_exec::write_executable(&daemon, std::fs::read(crate::support::sotd_program()).expect("the built daemon"));
    let capsule = std::fs::read(crate::support::sot_capsule_exe()).expect("the built capsule");
    sot_platform::test_exec::write_executable(&bin.join("sot-capsule"), capsule);
    let julia = crate::support::repl::keeping_julia(env._tmp.path()).to_string_lossy().into_owned();
    let mut run = Run::boot_at(env, &daemon, &[("SOT_JULIA_BIN", julia.as_str())]).await;
    let (mut conn, mut next_id) = connect_and_hello(&run.env.socket_path).await;
    let (row, _) = ready_row(&run.env, &mut conn, &mut next_id, "updolder").await;
    let (_, pid) = crate::support::repl::run_keeping(&mut conn, next_id, &row, "x = 41").await;
    let repl = fx.watch(pid, None, "the REPL's stand-in").expect("an identity for the REPL");
    drop(conn);
    std::fs::remove_file(&daemon).expect("the daemon's program removed");
    sot_platform::test_exec::write_executable(&daemon, "#!/bin/sh\nexit 2\n");
    run.daemon_does("raise:15");
    fx.save("status", describe(run.status_within(Duration::from_secs(60)).await));
    fx.save("repl_ended", fx.identity(repl).exited(Duration::from_secs(30)));
    let said = run.said();
    run.end_capsules().await;
    let cleanup = fx.cleanup();
    assert!(cleanup.complete(), "{cleanup:?}");
    assert_eq!(fx.saved("repl_ended"), Some("true"), "the REPL outlived a daemon whose program cannot reach it: {said}");
}
