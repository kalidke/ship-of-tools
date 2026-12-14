#![cfg(windows)]
//! On Windows a row's REPL host is born outside its daemon's job where that job allows breakaway (rows' Windows birth;
//! sidecars, "The REPL host"): it outlives its daemon's end with the REPL's variables, and its Ctrl+Break reaches its
//! Julia with no daemon left; a host still in a job above its daemon's, which allows no breakaway, says it does not
//! survive; a row's removal ends its REPL's host and Julia before its folder goes; and `sotd repl-host end-all` ends the
//! host of every row's REPL folder. Real daemons and a real Julia; with no Julia found a test says so and passes. Each
//! daemon runs in a kill-on-close job that allows breakaway, nested in one that does not, which the test holds, so its
//! host ends with the test however the test ends.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use sot_platform::host::winjob::AnonymousJob;
use sot_platform::test_isolated::drain;
use sot_protocol::{codec, op, Frame, Kind};
use sot_repl_host::client::Lane;
use windows_sys::Win32::System::JobObjects::{
    JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

#[allow(dead_code, reason = "the shared fixture serves more suites than this one uses")]
mod support;

/// The longest a REPL here may take to start (a first start compiles the REPL's package) or to answer.
const LONG: Duration = Duration::from_secs(180);
/// How long a daemon or a host may take to end, and an interrupt to stop a loop.
const END_WAIT: Duration = Duration::from_secs(30);

/// The Julia the tests run, or none.
fn julia() -> Option<String> {
    match sot_sidecar_child::julia::resolve_bin() {
        Ok((julia, _)) => Some(julia),
        Err(why) => {
            eprintln!("skipped: no Julia ({why})");
            None
        }
    }
}

/// A kill-on-close job; `breakaway` lets a process started inside leave it.
fn job(breakaway: bool) -> AnonymousJob {
    let job = AnonymousJob::create().expect("a job");
    if breakaway {
        // SAFETY: a zeroed limit record with one field set, passed with its size to a job handle this test owns.
        let set = unsafe {
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
            let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
            SetInformationJobObject(job.raw(), JobObjectExtendedLimitInformation, std::ptr::from_ref(&info).cast(), size)
        };
        assert_ne!(set, 0, "the job allows breakaway: {}", std::io::Error::last_os_error());
    }
    job
}

/// One request and its reply, within [`LONG`].
async fn call(conn: &mut support::Conn, id: u64, op: &str, payload: Value) -> Value {
    let body = async {
        codec::write_frame(conn, &Frame::req(id, op, payload), None).await.expect("write_frame");
        loop {
            let (frame, _blob) = codec::read_frame(conn).await.expect("read_frame");
            if frame.id == id && frame.kind != Kind::Evt {
                return frame.payload;
            }
        }
    };
    tokio::time::timeout(LONG, body).await.unwrap_or_else(|_| panic!("{op} (id {id}) did not reply within {LONG:?}"))
}

/// The default row's REPL, after `x = 41` ran in it, on a daemon in a job that allows breakaway (`daemon_job`) nested
/// in one that does not (`outer`, the first field, so it is dropped first and the host ends before the folders go).
struct Kept {
    #[allow(dead_code, reason = "held for its drop, which ends the host")]
    outer: AnonymousJob,
    daemon_job: Option<AnonymousJob>,
    env: support::Env,
    row: String,
    folder: PathBuf,
    pid: String,
}

impl Kept {
    async fn start(tag: &str, julia: &str) -> Kept {
        let env = support::Env::new(tag);
        env.spawn_sotd_with_env(&[("SOT_JULIA_BIN", julia)]);
        let (outer, daemon_job) = (job(false), job(true));
        {
            let daemon = env.daemon();
            let daemon = daemon.as_ref().expect("the daemon");
            outer.assign(daemon).expect("the daemon in the outer job");
            daemon_job.assign(daemon).expect("the daemon in a job of its own inside it");
        }
        let (mut conn, id) = support::connect_and_hello(&env.socket_path).await;
        let listed = call(&mut conn, id, op::WORKSPACE_LIST, json!({})).await;
        let rows = listed["workspaces"].as_array().cloned().unwrap_or_default();
        let row = rows.iter().find(|row| row["is_default"] == true).unwrap_or_else(|| panic!("no default row: {listed}"));
        let row = row["workspace_id"].as_str().expect("a row id").to_owned();
        let req = json!({ "workspace_id": row, "input": { "kind": "eval", "code": "x = 41; getpid()" }, "timeout_ms": 150_000 });
        let ran = call(&mut conn, id + 1, op::REPL_EXECUTE, req).await;
        let pid = ran["values"][0]["text"].as_str().unwrap_or_else(|| panic!("the REPL's pid: {ran}")).to_owned();
        let folder = env.state_root.join("sot").join("workspaces").join(&row).join("repl");
        Kept { outer, daemon_job: Some(daemon_job), env, row, folder, pid }
    }

    /// The daemon's end by its job's close, as a crash ends it: none of its own end runs.
    fn crash(&mut self) {
        drop(self.daemon_job.take());
        let mut daemon = self.env.take_daemon().expect("the daemon");
        sot_platform::test_isolated::wait_within(&mut daemon, END_WAIT);
    }

    /// The REPL's host, attached.
    async fn attach(&self) -> Lane {
        let lane = sot_repl_host::client::attach(&self.folder, END_WAIT).await.expect("an attach");
        lane.unwrap_or_else(|| panic!("no REPL host answers for {}: it ended with its daemon", self.folder.display()))
    }

    /// Ends the REPL's host and its Julia: its folder is free.
    async fn end(&self, lane: Lane) {
        lane.end(&self.folder, END_WAIT).await.expect("the REPL host ends");
    }
}

/// Writes `code` to the host as eval `eval_id`, then [`frames_until`].
async fn eval_until(lane: &mut Lane, eval_id: u64, code: &str, until: impl Fn(&Value) -> bool) -> Vec<Value> {
    let req = json!({ "v": 1, "id": lane.hello.next_id + eval_id, "kind": "req", "op": "repl.eval", "payload": { "code": code, "eval_id": eval_id } });
    assert!(lane.send(req.to_string()), "the lane is open");
    frames_until(lane, eval_id, LONG, until).await
}

/// The frames of eval `eval_id` the host writes, up to the first for which `until` holds, within `bound`.
async fn frames_until(lane: &mut Lane, eval_id: u64, bound: Duration, until: impl Fn(&Value) -> bool) -> Vec<Value> {
    let read = async {
        let mut frames = Vec::new();
        while let Some(line) = lane.lines.next_line().await.expect("the host's lines") {
            let Ok(line) = serde_json::from_str::<Value>(&line) else { continue };
            if line["op"] == "repl.frame" && line["payload"]["eval_id"] == eval_id {
                let frame = line["payload"]["frame"].clone();
                let done = until(&frame);
                frames.push(frame);
                if done {
                    return frames;
                }
            }
        }
        panic!("the host's lane ended: {frames:?}");
    };
    tokio::time::timeout(bound, read).await.unwrap_or_else(|_| panic!("eval {eval_id}'s frame not written within {bound:?}"))
}

/// A REPL whose daemon's job ended keeps its process and the variable an eval through the daemon set: its host, born
/// outside that job, answers on its lane.
#[tokio::test]
async fn a_windows_repl_host_outlives_its_starter() {
    let Some(julia) = julia() else { return };
    let mut kept = Kept::start("winkeeps", &julia).await;
    kept.crash();
    let mut lane = kept.attach().await;
    let frames = eval_until(&mut lane, 2, "(x, getpid())", |frame| frame["kind"] == "done").await;
    let value = frames.iter().find(|frame| frame["kind"] == "value").unwrap_or_else(|| panic!("no value: {frames:?}"));
    assert_eq!(value["text"], format!("(41, {})", kept.pid), "the same Julia, with the variable the daemon's eval set");
    kept.end(lane).await;
}

/// A host whose daemon is gone stops its Julia's loop, which has a safepoint and never yields, with one `host.interrupt`:
/// its Ctrl+Break reaches the Julia through the console they share.
#[tokio::test]
async fn a_windows_repl_host_interrupts_its_child() {
    let Some(julia) = julia() else { return };
    let mut kept = Kept::start("winbreak", &julia).await;
    kept.crash();
    let mut lane = kept.attach().await;
    let code = "println(\"summing\"); let s = 0.0; for i in 1:10^12; s += sin(i); end; s; end";
    let started = |frame: &Value| frame["kind"] == "stdout" && frame["text"].as_str().is_some_and(|text| text.contains("summing"));
    eval_until(&mut lane, 2, code, started).await;
    assert!(lane.send(sot_repl_host::wire::line("req", sot_repl_host::wire::INTERRUPT, json!({}))), "the lane is open");
    let frames = frames_until(&mut lane, 2, END_WAIT, |frame| frame["kind"] == "done").await;
    let interrupted = |frame: &Value| frame["kind"] == "error" && frame["message"].as_str().is_some_and(|m| m.contains("InterruptException"));
    assert!(frames.iter().any(interrupted), "one interrupt did not stop the loop: {frames:?}");
    kept.end(lane).await;
}

/// A host born broken away from its daemon's job but still in a job above it that allows no breakaway (here the test's
/// outer job) can end with that job, so it does not say it survives: `workspace.list` names its REPL as one a restart
/// ends.
#[tokio::test]
async fn a_windows_repl_host_left_in_a_job_does_not_say_it_survives() {
    let Some(julia) = julia() else { return };
    let mut kept = Kept::start("winjob", &julia).await;
    let (mut conn, id) = support::connect_and_hello(&kept.env.socket_path).await;
    let listed = call(&mut conn, id, op::WORKSPACE_LIST, json!({})).await;
    let row = support::find_row(&listed, &kept.row).unwrap_or_else(|| panic!("the row: {listed}"));
    assert_ne!(row["repl_survives"], true, "a host in a job that allows no breakaway says it survives: {row}");
    drop(conn);
    kept.crash();
    let lane = kept.attach().await;
    kept.end(lane).await;
}

/// A process held by a handle, so its pid names it until the handle closes.
struct Held(windows_sys::Win32::Foundation::HANDLE);

impl Held {
    fn open(pid: u32) -> Held {
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        // SAFETY: opens a handle this value owns and closes in its drop.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        assert!(!handle.is_null(), "open the process {pid}: {}", std::io::Error::last_os_error());
        Held(handle)
    }

    /// Whether the process has exited, read without waiting.
    fn exited(&self) -> bool {
        sot_platform::identity::challenge_win::wait_handle(self.0, Duration::ZERO).expect("the process's state")
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: the handle `open` opened, closed once.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// A row's removal while its REPL runs ends the REPL's host and its Julia before it retires the row's state folder
/// (rows' removal, sidecars' R3): at the removal's reply the Julia has exited and the row's folder, the REPL's folder
/// inside it, has been moved from its place, which Windows refuses while a live process holds a folder in it (the
/// host's working folder is the REPL's).
#[tokio::test]
async fn a_rows_removal_ends_its_repl_before_its_folder_goes() {
    let Some(julia) = julia() else { return };
    let env = support::Env::new("winremove");
    env.spawn_sotd_with_env(&[("SOT_JULIA_BIN", julia.as_str())]);
    let (outer, daemon_job) = (job(false), job(true));
    {
        let daemon = env.daemon();
        let daemon = daemon.as_ref().expect("the daemon");
        outer.assign(daemon).expect("the daemon in the outer job");
        daemon_job.assign(daemon).expect("the daemon in a job of its own inside it");
    }
    let (mut conn, mut id) = support::connect_and_hello(&env.socket_path).await;
    let root = env.workspace_project_root.to_string_lossy().into_owned();
    let create = json!({ "label": "winremove", "project_root": root, "runtime": "capsule", "agent": "none" });
    let created = call(&mut conn, id, op::WORKSPACE_CREATE, create).await;
    let row = created["workspace_id"].as_str().unwrap_or_else(|| panic!("a row: {created}")).to_owned();
    id += 1;
    support::poll_for_phase(&mut conn, &mut id, &row, "ready", LONG).await;
    let req = json!({ "workspace_id": row, "input": { "kind": "eval", "code": "getpid()" }, "timeout_ms": 150_000 });
    let ran = call(&mut conn, id, op::REPL_EXECUTE, req).await;
    let pid = ran["values"][0]["text"].as_str().and_then(|text| text.parse().ok()).unwrap_or_else(|| panic!("the pid: {ran}"));
    let repl = Held::open(pid);
    let folder = env.state_root.join("sot").join("workspaces").join(&row);
    assert!(folder.join("repl").is_dir(), "the REPL's folder is not in its row's: {}", folder.display());
    let removed = call(&mut conn, id + 1, op::WORKSPACE_DESTROY, json!({ "workspace_id": row })).await;
    assert!(removed.get("error").is_none(), "the removal: {removed}");
    assert!(repl.exited(), "the REPL's Julia outlived its row's removal");
    assert!(!folder.exists(), "the removed row's folder stayed in place: a process held it ({})", folder.display());
}

/// A host this test started, ended when the test fails, so a failure leaves nothing running.
struct Leftover(Option<std::process::Child>);
impl Drop for Leftover {
    fn drop(&mut self) {
        if let Some(mut host) = self.0.take() {
            let _ = host.kill();
            let _ = host.wait();
        }
    }
}

/// `sotd repl-host end-all` ends the host of every row's REPL folder in the state folder (two here, under a
/// `LOCALAPPDATA` of the test's own), says so once for each and exits 0; run again, with no host left, it ends nothing
/// and exits 0.
#[test]
fn end_all_ends_every_live_host() {
    let Some(julia) = julia() else { return };
    let state = tempfile::tempdir().expect("a state folder");
    let shim = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("julia").join("repl");
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    let mut hosts = Vec::new();
    for row in ["a", "b"] {
        let dir = state.path().join("sot").join("workspaces").join(row).join("repl");
        std::fs::create_dir_all(&dir).expect("the REPL folder");
        let mut cmd = support::sotd_command();
        cmd.arg("repl-host").arg("--dir").arg(&dir).args(["--workspace", row, "--survives", "0", "--julia", &julia]);
        cmd.arg("--shim").arg(&shim).arg("--project").arg(state.path());
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        hosts.push(Leftover(Some(cmd.spawn().expect("sotd repl-host starts"))));
        let deadline = Instant::now() + LONG;
        while runtime.block_on(sot_repl_host::client::attach(&dir, END_WAIT)).expect("an attach").is_none() {
            assert!(Instant::now() < deadline, "the host's lane never answered");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let end_all = || {
        let mut cmd = support::sotd_command();
        cmd.args(["repl-host", "end-all"]).env("LOCALAPPDATA", state.path());
        drain(cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("end-all starts")).wait_within(LONG)
    };
    let (status, out, err) = end_all();
    assert_eq!(status.code(), Some(0), "{out}{err}");
    assert_eq!(out.lines().filter(|line| line.starts_with("ended the REPL host")).count(), 2, "{out}");
    for mut host in hosts {
        let (status, _, err) = drain(host.0.take().expect("the host")).wait_within(END_WAIT);
        assert_eq!(status.code(), Some(0), "a host asked to end: {err}");
    }
    let (status, out, err) = end_all();
    assert_eq!((status.code(), out.lines().filter(|line| line.starts_with("ended")).count()), (Some(0), 0), "{out}{err}");
}
