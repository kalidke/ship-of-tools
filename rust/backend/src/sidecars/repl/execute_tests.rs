//! repl.execute report and drawer completion: native regressions and the Unix shell reply/frame table.

use super::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::sidecars::contract_tests::{depot_path, executable, isolated, within};
use crate::sidecars::repl::{ExecAccum, EXEC_TEXT_CAP};

/// Whether the daemon's children are reaped and the REPL hosts its end stops (a test row's, `in_process`) have ended.
fn ended() -> bool {
    let daemon = sot_containment::process();
    daemon.live() == 0 && crate::sidecars::repl::host::tests::hosts_ended(daemon)
}

fn scratch_dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("sot-repl-execute-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

/// Register a row named `label` whose root is a fresh folder with no Project.toml; returns (id, root).
fn add_row(workspaces: &Workspaces, base: &Path, label: &str) -> (String, PathBuf) {
    let root = base.join(label);
    std::fs::create_dir_all(&root).unwrap();
    let ws = crate::rows::Workspace::from_label(label, root.clone(), false, "none".into(), String::new(), String::new());
    let id = ws.workspace_id.clone();
    workspaces.insert(ws);
    (id, root)
}

/// Run `repl.execute` and return the reply's payload.
async fn execute(workspaces: &Workspaces, session: &Session, payload: Value) -> Value {
    let out = handle_repl_execute(7, payload, session, workspaces).await.expect("handler");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0.op, op::REPL_EXECUTE);
    out[0].0.payload.clone()
}

/// The reply with its two run-dependent fields (`elapsed_ms`, `run_id`) taken out; returns them.
fn strip_run(reply: &mut Value) -> (u64, String) {
    let obj = reply.as_object_mut().unwrap();
    let elapsed = obj.remove("elapsed_ms").and_then(|v| v.as_u64()).unwrap();
    let run_id = obj.remove("run_id").and_then(|v| v.as_str().map(String::from)).unwrap();
    (elapsed, run_id)
}

fn eval_payload(id: &str, code: &str, timeout_ms: Option<u64>) -> Value {
    let mut p = json!({ "workspace_id": id, "input": { "kind": "eval", "code": code } });
    if let Some(t) = timeout_ms {
        p["timeout_ms"] = json!(t);
    }
    p
}

#[cfg_attr(windows, allow(dead_code, reason = "used by the Unix-only tests of this file"))]
fn run_file_payload(id: &str, path: &str) -> Value {
    json!({ "workspace_id": id, "input": { "kind": "run_file", "path": path } })
}

/// Every `repl.execute` frame on the bus since the last drain, in order (lifecycle frames carry a small eval id and are left out).
fn drain_exec(rx: &mut tokio::sync::broadcast::Receiver<ReplFrameMsg>) -> Vec<ReplFrameMsg> {
    let mut got = Vec::new();
    while let Ok(m) = rx.try_recv() {
        if m.eval_id >= 1 << 40 {
            got.push(m);
        }
    }
    got
}

/// A report with nothing in it, as `exec_err_frame` and an empty run write it (no `error`, no project fields), without `elapsed_ms` and `run_id`.
fn empty_report(id: &str, outcome: &str) -> Value {
    json!({
        "workspace_id": id, "outcome": outcome, "stdout": "", "stderr": "", "values": [],
        "figures": [], "truncated": false,
    })
}

/// The refusal reply `exec_err_frame` writes, as JSON without `elapsed_ms` and `run_id`.
fn refusal(id: &str, outcome: &str, message: &str) -> Value {
    let mut r = empty_report(id, outcome);
    r["error"] = json!({ "message": message, "stacktrace": [] });
    r
}

#[cfg_attr(windows, allow(dead_code, reason = "used by the Unix-only tests of this file"))]
fn started(run_id: &str, display: &str) -> Value {
    json!({ "kind": "started", "run_id": run_id, "origin": "session", "display": display })
}

/// One run: the reply (without `elapsed_ms`, `run_id`), those two, the eval id and every frame the bus carried for it.
#[cfg_attr(windows, allow(dead_code, reason = "used by the Unix-only tests of this file"))]
struct Ran {
    reply: Value,
    elapsed: u64,
    run_id: String,
    eval_id: u64,
    frames: Vec<Value>,
}

async fn run_case(
    workspaces: &Workspaces,
    session: &Session,
    bus: &mut tokio::sync::broadcast::Receiver<ReplFrameMsg>,
    slug: &str,
    payload: Value,
) -> Ran {
    let mut reply = execute(workspaces, session, payload).await;
    let (elapsed, run_id) = strip_run(&mut reply);
    let eval_id: u64 = run_id.strip_prefix("exec-").unwrap().parse().unwrap();
    let msgs = drain_exec(bus);
    assert!(msgs.iter().all(|m| m.eval_id == eval_id), "frames of another eval on the bus");
    assert_eq!(msgs.first().expect("a started frame").workspace_id.as_deref(), Some(slug));
    Ran { reply, elapsed, run_id, eval_id, frames: msgs.into_iter().map(|m| m.frame).collect() }
}

/// A report whose run was announced and ended unfinished ends with the run closed, once: the handler's `error` frame
/// carries the report's error, so the drawer says why, and its `done` this run's id.
fn assert_closed_once(r: &Ran) {
    assert_eq!(r.frames.len(), 3, "started, the reason, then exactly one done: {:?}", r.frames);
    assert_eq!(r.frames[0]["kind"], "started");
    assert_eq!(r.frames[1], json!({ "kind": "error", "message": r.reply["error"]["message"], "stacktrace": [] }));
    assert_eq!(r.frames[2]["kind"], "done");
    assert_eq!(r.frames[2]["eval_id"], r.eval_id);
}

/// A submit that fails (no julia to start): `repl_died` with the error, and the announced drawer entry closed.
#[tokio::test]
async fn submit_failure_closes_started_run() {
    if !isolated("sidecars::repl::execute::tests::submit_failure_closes_started_run", Duration::from_secs(120)) {
        return;
    }
    let dir = scratch_dir();
    let resources = dir.join("resources");
    std::fs::create_dir_all(resources.join("julia").join("repl")).unwrap();
    std::env::set_var("SOT_RESOURCE_ROOT", &resources);
    std::env::set_var("SOT_JULIA_BIN", dir.join("no-such-julia"));
    let (frame_tx, mut bus) = tokio::sync::broadcast::channel(256);
    let workspaces = Workspaces::new();
    workspaces.set_repl_frame_tx(frame_tx);
    let session = Session::new();

    let (id, _) = add_row(&workspaces, &dir, "nojulia");
    let mut r = run_case(&workspaces, &session, &mut bus, "nojulia", eval_payload(&id, "1", None)).await;
    assert_closed_once(&r);
    let message = r.reply["error"]["message"].as_str().unwrap().to_string();
    assert!(message.starts_with("repl submit failed: "), "{message}");
    r.reply["error"]["message"] = json!("repl submit failed: ...");
    assert_eq!(r.reply, refusal(&id, "repl_died", "repl submit failed: ..."));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A shim that answers with a terminal error res and streams no frame: the run is still closed, once.
const RES_ONLY_SHIM: &str = r#"module ShipToolsRepl
function run_shim(i, o)
    println(o, "{\"v\":1,\"id\":0,\"kind\":\"evt\",\"op\":\"repl.ready\",\"payload\":{}}")
    flush(o)
    while !eof(i)
        line = readline(i)
        id = match(r"\"id\":(\d+)", line).captures[1]
        println(o, "{\"v\":1,\"id\":$id,\"kind\":\"res\",\"op\":\"repl.eval\",\"payload\":{\"code\":\"io_error\",\"error\":\"nope\"}}")
        flush(o)
    end
end
end
"#;

#[tokio::test]
async fn res_without_done_closes_started_run() {
    if !isolated("sidecars::repl::execute::tests::res_without_done_closes_started_run", Duration::from_secs(240)) {
        return;
    }
    let dir = scratch_dir();
    let shim = dir.join("resources").join("julia").join("repl");
    std::fs::create_dir_all(shim.join("src")).unwrap();
    std::fs::write(shim.join("Project.toml"), "name = \"ShipToolsRepl\"\nuuid = \"5c3a7a6e-5b0a-4b44-9d0e-2f2a6b0f7c11\"\nversion = \"0.1.0\"\n").unwrap();
    std::fs::write(shim.join("src").join("ShipToolsRepl.jl"), RES_ONLY_SHIM).unwrap();
    std::env::set_var("SOT_RESOURCE_ROOT", dir.join("resources"));
    std::env::set_var("SOT_JULIA_BIN", executable("julia"));
    std::env::set_var("JULIA_DEPOT_PATH", depot_path(&dir.join("depot"), None));
    let (frame_tx, mut bus) = tokio::sync::broadcast::channel(256);
    let workspaces = Workspaces::new();
    workspaces.set_repl_frame_tx(frame_tx);
    let session = Session::new();

    let (id, _) = add_row(&workspaces, &dir, "resonly");
    let r = run_case(&workspaces, &session, &mut bus, "resonly", eval_payload(&id, "1", None)).await;
    assert_eq!(r.reply, refusal(&id, "error", "nope"));
    assert_closed_once(&r);
    sot_containment::process().fire().expect("fire");
    within(Duration::from_secs(60), "owned children reaped and the REPL host ended", ended).await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `julia` stand-in that writes what a juliaup launcher writes while it installs a Julia, and never says it is
/// ready.
#[cfg(unix)]
const INSTALLING: &str = "#!/bin/sh
echo '    Checking for new Julia versions' >&2
echo '  Installing Julia 1.13.2+0.x64.linux.gnu' >&2
exec sleep 600
";

/// A run that times out behind a REPL whose child never said it is ready says so: the report's error names the start,
/// its age and the child's last stderr lines, the log has them at warn, and the drawer entry closes as on any timeout.
#[cfg(unix)]
#[tokio::test]
async fn a_run_behind_a_repl_still_starting_says_so() {
    if !isolated("sidecars::repl::execute::tests::a_run_behind_a_repl_still_starting_says_so", Duration::from_secs(60)) {
        return;
    }
    let log = sot_platform::test_log::capture();
    let dir = scratch_dir();
    let resources = dir.join("resources");
    std::fs::create_dir_all(resources.join("julia").join("repl")).unwrap();
    let julia = dir.join("julia");
    sot_platform::test_exec::write_executable(&julia, INSTALLING);
    std::env::set_var("SOT_RESOURCE_ROOT", &resources);
    std::env::set_var("SOT_JULIA_BIN", &julia);
    let (frame_tx, mut bus) = tokio::sync::broadcast::channel(256);
    let workspaces = Workspaces::new();
    workspaces.set_repl_frame_tx(frame_tx);
    let session = Session::new();

    let (id, _) = add_row(&workspaces, &dir, "installing");
    let r = run_case(&workspaces, &session, &mut bus, "installing", eval_payload(&id, "1", Some(1000))).await;
    let said = r.reply["error"]["message"].as_str().unwrap_or("").to_string();
    let warned = crate::sidecars::warned(&log.text(), "Installing Julia 1.13.2+0.x64.linux.gnu");
    println!("repl-starting: {} after {} ms, error {said:?}, in the log at warn: {warned}", r.reply["outcome"], r.elapsed);
    assert_eq!(r.reply["outcome"], "timeout", "{}", r.reply);
    let lines = " s; its last stderr lines: Checking for new Julia versions / Installing Julia 1.13.2+0.x64.linux.gnu";
    let age = said.strip_prefix("the REPL is still starting after ").and_then(|rest| rest.strip_suffix(lines));
    assert!(age.and_then(|n| n.parse::<u64>().ok()).is_some_and(|n| n >= 1), "the report names the start: {said:?}");
    assert!(warned, "the start is not in the log at warn:\n{}", log.text());
    assert_eq!(r.frames.iter().map(|f| f["kind"].clone()).collect::<Vec<_>>(), ["started", "done"]);
    sot_containment::process().fire().expect("fire");
    within(Duration::from_secs(30), "owned children reaped and the REPL host ended", ended).await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shell stand-in table: every reply and frame sequence of `repl.execute`, pinned.
#[cfg(unix)]
mod shell_table {
    use super::*;
    use crate::sidecars::contract_tests::pin_env;

    /// A `julia` stand-in speaking the shim's line protocol: it says it is ready, as the shim does first, logs each
    /// request line, then acts on the code or path text.
    const STUB: &str = r#"#!/bin/sh
    printf '%s\n' '{"v":1,"id":0,"kind":"evt","op":"repl.ready","payload":{}}'
    while read -r line; do
      printf '%s\n' "$line" >> "$0.log"
      id=$(printf '%s' "$line" | sed -e 's/.*"id":\([0-9]*\).*/\1/')
      e=$(printf '%s' "$line" | sed -e 's/.*"eval_id":\([0-9]*\).*/\1/')
      frame() { printf '{"v":1,"id":0,"kind":"evt","op":"repl.frame","payload":{"eval_id":%s,"frame":%s}}\n' "$e" "$1"; }
      res() { printf '{"v":1,"id":%s,"kind":"res","op":"repl.eval","payload":%s}\n' "$id" "$1"; }
      case "$line" in
        *case-hang*) ;;
        *case-die*) exit 0 ;;
        *case-error*) frame '{"kind":"error","message":"boom"}'; frame '{"kind":"done"}'; res '{}' ;;
        *case-busy*) frame '{"kind":"error","message":"REPL busy"}'; frame '{"kind":"done"}'; res '{}' ;;
        *case-rescode*) res '{"code":"io_error","error":"nope"}' ;;
        *case-twofig*)
          frame '{"kind":"image","mime":"image/png","data_base64":"iVBORw0KGgo="}'
          frame '{"kind":"image","mime":"image/png","data_base64":"!"}'
          frame '{"kind":"done"}'
          res '{}' ;;
        *case-ok*)
          frame '{"kind":"stdout","text":"hi"}'
          frame '{"kind":"stderr","text":"warn"}'
          frame '{"kind":"value","mime":"text/plain","text":"42"}'
          frame '{"kind":"image","mime":"image/png","data_base64":"iVBORw0KGgo="}'
          frame '{"kind":"done"}'
          res '{"project_dir":"/p","project_source":"s"}' ;;
        *) frame '{"kind":"done"}'; res '{}' ;;
      esac
    done
    "#;

    fn logged_request(log: &Path, eval_id: u64) -> Value {
        std::fs::read_to_string(log)
            .unwrap()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|v| v["payload"]["eval_id"].as_u64() == Some(eval_id))
            .unwrap_or_else(|| panic!("no request logged for eval {eval_id}"))
    }

    /// Who gets color is the request's own flag, whichever op carries it: a `repl.eval` or `repl.run_file` the window sent
    /// with `color: true` reaches the child with it, one without (an agent's `sot-fe repl run --fresh` sends none) reaches it
    /// with no such field, and `repl.execute` (pinned above: its logged payload is exactly code, eval id and workspace)
    /// never has it, so what an agent reads is what it always was.
    async fn a_run_carries_color_only_when_its_request_does(workspaces: &Workspaces, session: &Session, dir: &Path, log: &Path) {
        let (id, root) = add_row(workspaces, dir, "colorrow");
        let numbers = crate::sidecars::repl::numbers::CallerNumbers::default();
        let file = root.join("run.jl");
        std::fs::write(&file, "1\n").unwrap();
        let before = std::fs::read_to_string(log).unwrap_or_default().lines().count();
        let path = file.to_string_lossy().to_string();
        let sent = [
            ("repl.eval", json!({ "workspace_id": id, "code": "case-ok", "eval_id": 5, "color": true }), true),
            ("repl.eval", json!({ "workspace_id": id, "code": "case-ok", "eval_id": 6 }), false),
            ("repl.run_file", json!({ "workspace_id": id, "path": path, "eval_id": 7, "color": true }), true),
            ("repl.run_file", json!({ "workspace_id": id, "path": path, "fresh": false }), false),
        ];
        for (n, (op, payload, _)) in sent.iter().enumerate() {
            let out = if *op == "repl.eval" {
                crate::sidecars::repl::ops::handle_repl_eval(n as u64, payload.clone(), session, workspaces, &numbers).await
            } else {
                crate::sidecars::repl::ops::handle_repl_run_file(n as u64, payload.clone(), session, workspaces, &numbers).await
            }
            .unwrap();
            assert_eq!(out[0].0.payload["accepted"], true, "{:?}", out[0].0.payload);
            // One at a time: the child takes a request when the one before has answered.
            let waited = std::time::Instant::now();
            while std::fs::read_to_string(log).unwrap_or_default().lines().count() < before + n + 1
                && waited.elapsed() < Duration::from_secs(30)
            {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        let requests: Vec<Value> =
            std::fs::read_to_string(log).unwrap_or_default().lines().skip(before).filter_map(|l| serde_json::from_str(l).ok()).collect();
        assert_eq!(requests.len(), 4, "{requests:?}");
        for (request, (op, _, color)) in requests.iter().zip(sent.iter()) {
            assert_eq!(request["op"], *op);
            let got = &request["payload"]["color"];
            assert!(if *color { got == &json!(true) } else { got.is_null() }, "{op}: color {got} for a request that {}", if *color { "said so" } else { "did not" });
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines, reason = "one test scenario: every repl.execute report checked against its pinned shape")]
    async fn repl_execute_reports_are_unchanged() {
        let dir = scratch_dir();
        let resources = dir.join("resources");
        std::fs::create_dir_all(resources.join("julia").join("repl")).unwrap();
        let julia = dir.join("julia");
        sot_platform::test_exec::write_executable(&julia, STUB);
        let log = dir.join("julia.log");
        let _pin = pin_env(&julia, &resources);

        let (frame_tx, mut bus) = tokio::sync::broadcast::channel(256);
        let workspaces = Workspaces::new();
        workspaces.set_repl_frame_tx(frame_tx);
        let session = Session::new();
        let done = json!({ "kind": "done" });

        // ok: every frame kind, a figure, the project the shim reported.
        let (id, root) = add_row(&workspaces, &dir, "okrow");
        let r = run_case(&workspaces, &session, &mut bus, "okrow", eval_payload(&id, "case-ok", None)).await;
        let fig = root.join(".sot").join("runs").join(&r.run_id).join("fig-0.png");
        assert_eq!(
            r.reply,
            json!({
                "workspace_id": id, "outcome": "ok", "stdout": "hi", "stderr": "warn",
                "values": [{ "mime": "text/plain", "text": "42" }], "figures": [fig.to_string_lossy()],
                "truncated": false, "project_dir": "/p", "project_source": "s",
            })
        );
        assert_eq!(std::fs::read(&fig).unwrap(), [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(
            r.frames,
            [
                started(&r.run_id, "case-ok"),
                json!({ "kind": "stdout", "text": "hi" }),
                json!({ "kind": "stderr", "text": "warn" }),
                json!({ "kind": "value", "mime": "text/plain", "text": "42" }),
                json!({ "kind": "image", "mime": "image/png", "data_base64": "iVBORw0KGgo=" }),
                done.clone(),
            ]
        );
        let logged = logged_request(&log, r.eval_id);
        assert_eq!(logged["op"], "repl.eval");
        assert_eq!(logged["payload"], json!({ "code": "case-ok", "eval_id": r.eval_id, "workspace_id": id }));

        // error: the first error frame becomes the report's error; the shim's own done is the only one.
        let (id, _) = add_row(&workspaces, &dir, "errrow");
        let r = run_case(&workspaces, &session, &mut bus, "errrow", eval_payload(&id, "case-error", None)).await;
        assert_eq!(r.reply, refusal(&id, "error", "boom"));
        assert_eq!(r.frames, [started(&r.run_id, "case-error"), json!({ "kind": "error", "message": "boom" }), done.clone()]);

        // busy.
        let (id, _) = add_row(&workspaces, &dir, "busyrow");
        let r = run_case(&workspaces, &session, &mut bus, "busyrow", eval_payload(&id, "case-busy", None)).await;
        assert_eq!(r.reply, refusal(&id, "busy", "REPL busy"));
        assert_eq!(r.frames, [started(&r.run_id, "case-busy"), json!({ "kind": "error", "message": "REPL busy" }), done.clone()]);

        // a res carrying a code is an error whatever the frames said; the shim sent no frame, so the handler closes the run.
        let (id, _) = add_row(&workspaces, &dir, "coderow");
        let r = run_case(&workspaces, &session, &mut bus, "coderow", eval_payload(&id, "case-rescode", None)).await;
        assert_eq!(r.reply, refusal(&id, "error", "nope"));
        assert_eq!(
            r.frames,
            [
                started(&r.run_id, "case-rescode"),
                json!({ "kind": "error", "message": "nope", "stacktrace": [] }),
                json!({ "kind": "done", "eval_id": r.eval_id, "elapsed_ms": r.elapsed }),
            ]
        );

        // timeout: the run is left going, the drawer entry is closed by a done frame.
        let (id, _) = add_row(&workspaces, &dir, "hangrow");
        let r = run_case(&workspaces, &session, &mut bus, "hangrow", eval_payload(&id, "case-hang", Some(1000))).await;
        assert!(r.elapsed >= 1000);
        assert_eq!(r.reply, empty_report(&id, "timeout"));
        let closed = json!({ "kind": "done", "eval_id": r.eval_id, "elapsed_ms": r.elapsed });
        assert_eq!(r.frames, [started(&r.run_id, "case-hang"), closed]);

        // repl_died: the child exits without answering, and the report and the drawer say it died.
        let (id, _) = add_row(&workspaces, &dir, "diedrow");
        let r = run_case(&workspaces, &session, &mut bus, "diedrow", eval_payload(&id, "case-die", None)).await;
        let died = "REPL process died mid-eval — it respawns on your next eval; the backend log has its stderr tail";
        assert_eq!(r.reply, refusal(&id, "repl_died", died));
        let closed = json!({ "kind": "done", "eval_id": r.eval_id, "elapsed_ms": r.elapsed });
        let reason = json!({ "kind": "error", "message": died, "stacktrace": [] });
        assert_eq!(r.frames, [started(&r.run_id, "case-die"), reason, closed]);

        // run_file: the canonical path is what the REPL is asked to run.
        let (id, root) = add_row(&workspaces, &dir, "filerow");
        std::fs::write(root.join("x.jl"), "1\n").unwrap();
        std::fs::write(root.join("notes.txt"), "n\n").unwrap();
        let r = run_case(&workspaces, &session, &mut bus, "filerow", run_file_payload(&id, "x.jl")).await;
        assert_eq!(r.reply, empty_report(&id, "ok"));
        assert_eq!(r.frames, [started(&r.run_id, "run x.jl"), done.clone()]);
        let logged = logged_request(&log, r.eval_id);
        assert_eq!(logged["op"], "repl.run_file");
        assert_eq!(
            logged["payload"],
            json!({ "eval_id": r.eval_id, "fresh": false, "path": root.join("x.jl").to_string_lossy(), "workspace_id": id })
        );

        // Refusals before the REPL is asked anything: no frame at all goes on the bus.
        let reply = execute(&workspaces, &session, json!({ "workspace_id": id })).await;
        assert_eq!(reply["code"], "bad_request");
        assert!(reply["error"].as_str().unwrap().starts_with("bad repl.execute payload: "));
        assert!(drain_exec(&mut bus).is_empty());
        let reply = execute(&workspaces, &session, eval_payload("nope", "1", None)).await;
        assert_eq!(reply, json!({ "error": "unknown workspace: nope", "code": "unknown_workspace" }));
        assert!(drain_exec(&mut bus).is_empty());

        // A file outside the root is refused as outside even when it is not a .jl file: the confinement check comes first.
        let outside = dir.join("outside.jl");
        let outside_txt = dir.join("outside.txt");
        std::fs::write(&outside, "1\n").unwrap();
        std::fs::write(&outside_txt, "1\n").unwrap();
        for abs in [outside.to_string_lossy().to_string(), outside_txt.to_string_lossy().to_string()] {
            let mut reply = execute(&workspaces, &session, run_file_payload(&id, &abs)).await;
            strip_run(&mut reply);
            let message = format!(
                "repl run is confined to the workspace root ({}); {abs} is outside it — use `repl eval --code 'include(\"{abs}\")'` for files elsewhere",
                root.display()
            );
            assert_eq!(reply, refusal(&id, "error", &message));
            assert!(drain_exec(&mut bus).is_empty());
        }

        let mut reply = execute(&workspaces, &session, run_file_payload(&id, "notes.txt")).await;
        strip_run(&mut reply);
        let message = format!("not an existing .jl file: {}", root.join("notes.txt").display());
        assert_eq!(reply, refusal(&id, "error", &message));
        assert!(drain_exec(&mut bus).is_empty());

        let mut reply = execute(&workspaces, &session, run_file_payload(&id, "gone.jl")).await;
        strip_run(&mut reply);
        let message = "cannot resolve path \"gone.jl\": No such file or directory (os error 2)";
        assert_eq!(reply, refusal(&id, "error", message));
        assert!(drain_exec(&mut bus).is_empty());

        // A submit that fails (no julia to start): repl_died with the error, the drawer entry announced and closed.
        let (id, _) = add_row(&workspaces, &dir, "nojulia");
        std::env::set_var("SOT_JULIA_BIN", dir.join("no-such-julia"));
        let mut r = run_case(&workspaces, &session, &mut bus, "nojulia", eval_payload(&id, "case-ok", None)).await;
        std::env::set_var("SOT_JULIA_BIN", &julia);
        assert_closed_once(&r);
        let message = r.reply["error"]["message"].as_str().unwrap().to_string();
        assert!(message.starts_with("repl submit failed: "), "{message}");
        r.reply["error"]["message"] = json!("repl submit failed: ...");
        assert_eq!(r.reply, refusal(&id, "repl_died", "repl submit failed: ..."));

        a_run_carries_color_only_when_its_request_does(&workspaces, &session, &dir, &log).await;

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A figure is written beneath the project root, following no link: with `.sot`, or `.sot/runs`, a link to a
    /// folder outside, nothing lands there, the failure is logged and the run still answers, with no figure.
    #[tokio::test]
    async fn a_figure_is_written_beneath_the_root_following_no_link() {
        let name = "sidecars::repl::execute::tests::shell_table::a_figure_is_written_beneath_the_root_following_no_link";
        if !isolated(name, Duration::from_secs(60)) {
            return;
        }
        let log = sot_platform::test_log::capture();
        let dir = scratch_dir();
        let resources = dir.join("resources");
        std::fs::create_dir_all(resources.join("julia").join("repl")).unwrap();
        let julia = dir.join("julia");
        sot_platform::test_exec::write_executable(&julia, STUB);
        let _pin = pin_env(&julia, &resources);
        let (frame_tx, mut bus) = tokio::sync::broadcast::channel(256);
        let workspaces = Workspaces::new();
        workspaces.set_repl_frame_tx(frame_tx);
        let session = Session::new();

        for (label, linked) in [("dotsot", ".sot"), ("runs", ".sot/runs")] {
            let (id, root) = add_row(&workspaces, &dir, label);
            let outside = dir.join(format!("outside-{label}"));
            std::fs::create_dir_all(&outside).unwrap();
            if linked == ".sot/runs" {
                std::fs::create_dir_all(root.join(".sot")).unwrap();
            }
            std::os::unix::fs::symlink(&outside, root.join(linked)).unwrap();
            let r = run_case(&workspaces, &session, &mut bus, label, eval_payload(&id, "case-ok", None)).await;
            assert_eq!(r.reply["outcome"], "ok", "{label}: {}", r.reply);
            assert_eq!(r.reply["figures"], json!([]), "{label}");
            let found: Vec<_> = walk(&outside);
            assert!(found.is_empty(), "{label}: wrote outside: {found:?}");
            let logged = log.text().lines().any(|l| l.contains("figure spill failed") && l.contains(&r.run_id));
            assert!(logged, "{label}: not logged:\n{}", log.text());
        }

        // A later figure that cannot be written leaves the figures written before it in the reply.
        let (id, root) = add_row(&workspaces, &dir, "twofig");
        let r = run_case(&workspaces, &session, &mut bus, "twofig", eval_payload(&id, "case-twofig", None)).await;
        let fig = root.join(".sot").join("runs").join(&r.run_id).join("fig-0.png");
        assert_eq!(r.reply["figures"], json!([fig.to_string_lossy()]), "{}", r.reply);
        assert!(fig.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn walk(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            out.push(e.path());
            if e.path().is_dir() {
                out.extend(walk(&e.path()));
            }
        }
        out
    }
}

/// A run whose child never answers ends at its `timeout_ms` (here the minimum, 1 s) with the outcome `timeout`, and a
/// request below the minimum waits the minimum, not less.
#[tokio::test]
async fn a_run_the_child_never_answers_ends_at_its_timeout() {
    let req: ReplExecuteReq = serde_json::from_value(json!({
        "workspace_id": "ws", "input": { "kind": "eval", "code": "1" }, "timeout_ms": 10,
    }))
    .expect("request");
    let (_silent, reply_rx) = tokio::sync::oneshot::channel();
    let (elapsed_ms, outcome, res, ended) = await_exec_reply(&req, reply_rx).await;
    assert_eq!((outcome, res, ended), ("timeout", None, None));
    assert!((1_000..3_000).contains(&elapsed_ms), "waited {elapsed_ms} ms");
}

/// Text frames are kept until the stdout and stderr bytes reach `EXEC_TEXT_CAP`; the frame that crosses it is kept
/// whole, later text frames are dropped and `truncated` says so, and value and done frames are always kept.
#[test]
fn a_collected_run_keeps_whole_the_frame_that_crosses_the_text_cap() {
    let mut acc = ExecAccum::default();
    let chunk = "x".repeat(EXEC_TEXT_CAP / 2 + 1);
    acc.push(json!({ "kind": "stdout", "text": chunk }));
    assert!(!acc.truncated);
    acc.push(json!({ "kind": "stderr", "text": chunk }));
    assert!(acc.truncated, "the second chunk crosses the cap");
    acc.push(json!({ "kind": "stdout", "text": "dropped" }));
    acc.push(json!({ "kind": "value", "text": "kept" }));
    acc.push(json!({ "kind": "done" }));
    let kinds: Vec<_> = acc.frames.iter().map(|f| f["kind"].as_str().unwrap().to_string()).collect();
    assert_eq!(kinds, ["stdout", "stderr", "value", "done"]);
    assert_eq!(acc.frames[1]["text"].as_str().unwrap().len(), chunk.len(), "the crossing frame is whole");
}

/// A `value` text or error message past `EXEC_FIELD_CAP` is cut on a character boundary and marked; one at the cap is
/// left alone.
#[test]
fn a_field_past_its_cap_is_cut_and_marked() {
    let mut at_cap = "a".repeat(EXEC_FIELD_CAP);
    exec_truncate_field(&mut at_cap);
    assert_eq!(at_cap.len(), EXEC_FIELD_CAP);
    // A multibyte character straddling the cap is dropped whole.
    let mut over = format!("{}é{}", "a".repeat(EXEC_FIELD_CAP - 1), "b".repeat(10));
    exec_truncate_field(&mut over);
    assert_eq!(over, format!("{}\n…[truncated]", "a".repeat(EXEC_FIELD_CAP - 1)));
}
