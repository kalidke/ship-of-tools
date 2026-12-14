//! The REPL through its host. A test's host runs in the test's process (`in_process`), as rows' runs `sotd repl-host`.

use std::path::PathBuf;

use sot_containment::Signal;
use tokio::sync::broadcast;

use super::*;
use crate::sidecars::repl::{Repl, ReplFrameMsg};
#[cfg(unix)]
use crate::sidecars::{contract_tests::within, repl::{lifecycle::ReplLifecycle, ReplBusy, ReplEnded}};
#[cfg(unix)]
use serde_json::{json, Value};
#[cfg(unix)]
use std::{path::Path, sync::atomic::{AtomicUsize, Ordering}};

/// A birth that serves a host on a task of this process until `stop` fires (a test's end of its host; the product's
/// host outlives the daemon), its child under `host`, never the REPL's Signal. It holds the folder's fence as
/// `sotd repl-host` does, and frees it once the host has ended; `keep` is held as long as the birth is and each host it
/// started has not ended, so a folder `keep` removes goes only once no host holds a file in it (Windows refuses that
/// removal, and the folder would stay). A handle's look at the fence (`client::fence_free`) holds the fence file too,
/// for up to a retry step after the host frees it, so a test that needs the folder gone ends the REPL first
/// (`Repl::end_for_row`), as a row's end does. Each host it starts is listed with `stop` until it has ended
/// (`hosts_ended`, `end_hosts`).
pub(crate) fn in_process(stop: &'static Signal, host: &'static Signal, keep: Option<tempfile::TempDir>) -> HostBirth {
    let keep = Arc::new(keep);
    Arc::new(move |launch: &Launch| {
        let keep = Arc::clone(&keep);
        let fence = match sot_capsule::supervisor::fence::lock_supervisor(&launch.dir) {
            Ok(fence) => fence,
            Err(sot_capsule::Error::State(_)) => return Ok(Born::Contended),
            Err(e) => return Err(std::io::Error::other(e)),
        };
        let (exited, born) = oneshot::channel();
        let launch = launch.clone();
        let ended = Arc::new(std::sync::atomic::AtomicBool::new(false));
        listed().push(Listed { stop, child: host, ended: Arc::clone(&ended) });
        tokio::spawn(async move {
            sot_repl_host::host::serve(launch, host, stop.fired()).await;
            drop(fence);
            drop(keep);
            ended.store(true, std::sync::atomic::Ordering::SeqCst);
            let _ = exited.send(Some(0));
        });
        Ok(Born::Started(born))
    })
}

/// A host `in_process` started: the Signal that stops it, its child's Signal, and whether it has returned.
struct Listed {
    stop: &'static Signal,
    child: &'static Signal,
    ended: Arc<std::sync::atomic::AtomicBool>,
}

/// The hosts `in_process` started in this process.
static LISTED: std::sync::Mutex<Vec<Listed>> = std::sync::Mutex::new(Vec::new());

fn listed() -> std::sync::MutexGuard<'static, Vec<Listed>> {
    LISTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether every host `stop` stops has returned and its child's Signal holds no child: a fixture that fired `stop`
/// waits for this before it removes a folder the child may hold (on Windows a live process's folder cannot be removed).
pub(crate) fn hosts_ended(stop: &'static Signal) -> bool {
    let stopped_by = |h: &&Listed| std::ptr::eq(h.stop, stop);
    listed().iter().filter(stopped_by).all(|h| h.ended.load(std::sync::atomic::Ordering::SeqCst) && h.child.live() == 0)
}

/// Fires the child's Signal of every host `stop` stops, for an end that cannot await the hosts (a fixture's drop,
/// while the failure unwinds the runtime that runs them): their children end all the same.
pub(crate) fn end_hosts(stop: &'static Signal) {
    for host in listed().iter().filter(|h| std::ptr::eq(h.stop, stop)) {
        if let Err(e) = host.child.fire() {
            eprintln!("a test's REPL host's child is not confirmed ended: {e}");
        }
    }
}

/// A Signal of its own, for a host's child.
pub(crate) fn host_signal() -> &'static Signal {
    Box::leak(Box::new(Signal::new()))
}

impl Repl {
    /// A REPL whose host runs in this process (`in_process`), its folder a temporary one, its child under a Signal of
    /// its own; the test's end of the daemon (`sig`) ends the host too.
    pub(crate) fn in_process(
        frame_tx: broadcast::Sender<ReplFrameMsg>,
        workspace_id: Option<String>,
        project: PathBuf,
        sig: &'static Signal,
    ) -> Repl {
        let host = host_signal();
        Repl::in_process_ended_by(frame_tx, workspace_id, project, sig, sig, host)
    }

    /// [`Repl::in_process`] with its child under `host`, whose fire alone ends the host, as only its own end ends a
    /// real host: the daemon's `sig` detaches it.
    pub(crate) fn in_process_under(
        frame_tx: broadcast::Sender<ReplFrameMsg>,
        workspace_id: Option<String>,
        project: PathBuf,
        sig: &'static Signal,
        host: &'static Signal,
    ) -> Repl {
        Repl::in_process_ended_by(frame_tx, workspace_id, project, sig, host, host)
    }

    fn in_process_ended_by(
        frame_tx: broadcast::Sender<ReplFrameMsg>,
        workspace_id: Option<String>,
        project: PathBuf,
        sig: &'static Signal,
        stop: &'static Signal,
        host: &'static Signal,
    ) -> Repl {
        let folder = tempfile::tempdir().expect("a REPL folder");
        let path = folder.path().to_path_buf();
        Repl::new(frame_tx, workspace_id, project, sig, Some(path), in_process(stop, host, Some(folder)))
    }
}

#[cfg(unix)]
/// A `julia` stand-in folder: `root/julia` runs `body`, `root/resources` holds the REPL project, and the environment
/// names both while the pin is held.
struct Stub {
    root: tempfile::TempDir,
    _pin: crate::sidecars::contract_tests::EnvPin,
}

#[cfg(unix)]
impl Stub {
    fn new(body: &str) -> Stub {
        let root = tempfile::tempdir().expect("a temporary folder");
        let resources = root.path().join("resources");
        std::fs::create_dir_all(resources.join("julia").join("repl")).expect("the REPL project");
        let julia = root.path().join("julia");
        sot_platform::test_exec::write_executable(&julia, format!("#!/bin/sh\n{body}\n"));
        let _pin = crate::sidecars::contract_tests::pin_env(&julia, &resources);
        Stub { root, _pin }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    /// A REPL on the folder `folder`, started by `birth`.
    fn repl(&self, folder: &Path, birth: &HostBirth) -> Repl {
        let (frame_tx, _) = broadcast::channel(256);
        Repl::new(frame_tx, Some("ws-host".into()), self.root.path().to_path_buf(), sot_containment::process(), Some(folder.into()), birth.clone())
    }
}

#[cfg(unix)]
/// Says it is ready, then answers each request with a `res` naming its `eval_id` and this process; the first one only
/// once `$0.go` exists, after writing `$0.first`. Each start appends its pid to `$0.pids`.
const ANSWERS: &str = r#"echo $$ >> "$0.pids"
printf '{"v":1,"id":0,"kind":"evt","op":"repl.ready","payload":{}}\n'
first=1
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -e 's/.*"id":\([0-9]*\).*/\1/')
  eid=$(printf '%s' "$line" | sed -n -e 's/.*"eval_id":\([0-9]*\).*/\1/p')
  if [ -n "$first" ]; then : > "$0.first"; while [ ! -e "$0.go" ]; do sleep 0.02; done; first=; fi
  printf '{"v":1,"id":%s,"kind":"res","op":"repl.eval","payload":{"eval_id":%s,"pid":%s}}\n' "$id" "${eid:-0}" "$$"
done"#;

#[cfg(unix)]
/// [`ANSWERS`] with a `done` frame (`elapsed_ms` 7) before each answer.
const FRAMES: &str = r#"echo $$ >> "$0.pids"
printf '{"v":1,"id":0,"kind":"evt","op":"repl.ready","payload":{}}\n'
first=1
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -e 's/.*"id":\([0-9]*\).*/\1/')
  eid=$(printf '%s' "$line" | sed -n -e 's/.*"eval_id":\([0-9]*\).*/\1/p')
  if [ -n "$first" ]; then : > "$0.first"; while [ ! -e "$0.go" ]; do sleep 0.02; done; first=; fi
  printf '{"v":1,"id":0,"kind":"evt","op":"repl.frame","payload":{"eval_id":%s,"frame":{"kind":"done","eval_id":%s,"elapsed_ms":7}}}\n' "${eid:-0}" "${eid:-0}"
  printf '{"v":1,"id":%s,"kind":"res","op":"repl.eval","payload":{"eval_id":%s,"pid":%s}}\n' "$id" "${eid:-0}" "$$"
done"#;

#[cfg(unix)]
/// Says it is ready, then reads each request, noting it in `$0.read`, and answers none.
const SILENT: &str = r#"printf '{"v":1,"id":0,"kind":"evt","op":"repl.ready","payload":{}}\n'
while IFS= read -r line; do echo x >> "$0.read"; done"#;

#[cfg(unix)]
/// A birth that counts its calls.
fn counted(birth: HostBirth, count: &'static AtomicUsize) -> HostBirth {
    Arc::new(move |launch: &Launch| {
        count.fetch_add(1, Ordering::SeqCst);
        birth(launch)
    })
}

#[cfg(unix)]
/// The payload of the eval `eval_id`'s answer.
async fn answer(repl: &Repl, eval_id: u64) -> Result<Value> {
    let (reply, _) = repl.execute("repl.eval", json!({ "eval_id": eval_id, "code": "x" })).await?;
    tokio::time::timeout(Duration::from_secs(30), reply).await.expect("an answer within the bound").expect("a reply")
}

#[cfg(unix)]
fn pids(stub: &Stub) -> Vec<i32> {
    std::fs::read_to_string(stub.path("julia.pids")).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).collect()
}

/// A second handle on a REPL folder whose host lives attaches to that host: its eval runs in the same child, and no
/// second host is started.
#[cfg(unix)]
#[tokio::test]
async fn a_second_handle_on_a_live_repl_folder_attaches_to_its_host() {
    let stub = Stub::new(ANSWERS);
    std::fs::write(stub.path("julia.go"), "").expect("go");
    static BIRTHS: AtomicUsize = AtomicUsize::new(0);
    let folder = tempfile::tempdir().expect("a REPL folder");
    let birth = counted(in_process(sot_containment::process(), host_signal(), None), &BIRTHS);
    let first = stub.repl(folder.path(), &birth);
    let pid = answer(&first, 1).await.expect("the first handle's eval")["pid"].clone();
    let second = stub.repl(folder.path(), &birth);
    assert_eq!(answer(&second, 2).await.expect("the second handle's eval")["pid"], pid, "the same child");
    assert_eq!(BIRTHS.load(Ordering::SeqCst), 1, "one host was started");
    assert_eq!(pids(&stub).len(), 1);
}

/// A REPL says it outlives its daemon exactly when its host's hello says so (`survives`), which `workspace.list`
/// reports as `repl_survives` and `sotd update repls` leaves unnamed; before a first spawn it says nothing survives.
#[cfg(unix)]
#[tokio::test]
async fn a_repl_survives_its_daemon_as_its_hosts_hello_says() {
    let stub = Stub::new(ANSWERS);
    std::fs::write(stub.path("julia.go"), "").expect("go");
    for survives in [false, true] {
        let folder = tempfile::tempdir().expect("a REPL folder");
        let inner = in_process(sot_containment::process(), host_signal(), None);
        let birth: HostBirth = Arc::new(move |launch: &Launch| inner(&Launch { survives, ..launch.clone() }));
        let repl = stub.repl(folder.path(), &birth);
        assert!(!repl.survives(), "nothing survives before a first spawn");
        answer(&repl, 1).await.expect("an eval");
        assert_eq!(repl.survives(), survives, "the host's hello said {survives}");
    }
}

/// A request a first handle wrote, answered after a second handle attached, reaches no caller of the second: its
/// requests are numbered after every one the host gave its child (the hello's `next_id`).
#[cfg(unix)]
#[tokio::test]
async fn a_reply_to_an_earlier_handles_request_reaches_no_caller() {
    let stub = Stub::new(ANSWERS);
    let folder = tempfile::tempdir().expect("a REPL folder");
    let birth = in_process(sot_containment::process(), host_signal(), None);
    let first = stub.repl(folder.path(), &birth);
    let (earlier, _) = first.execute("repl.eval", json!({ "eval_id": 1, "code": "x" })).await.expect("the first eval");
    within(Duration::from_secs(30), "the child holds the first request", || stub.path("julia.first").exists()).await;
    let second = stub.repl(folder.path(), &birth);
    let later = tokio::spawn(async move { answer(&second, 2).await });
    // The first handle's run ends once the second has taken the lane; only then does the child answer it.
    let earlier = tokio::time::timeout(Duration::from_secs(30), earlier).await.expect("an answer").expect("a reply");
    assert!(earlier.is_err_and(|e| e.downcast_ref() == Some(&ReplEnded::LaneTaken)), "the first handle's lane was taken");
    std::fs::write(stub.path("julia.go"), "").expect("go");
    let later = later.await.expect("the second eval's task").expect("the second handle's eval");
    assert_eq!(later["eval_id"], 2, "the second caller gets its own answer: {later}");
}

/// Requests written and unanswered, the earlier handle's ones the hello names included, are at most 16: behind them
/// the queue's 16 fill, and the next submission is refused at once.
#[cfg(unix)]
#[tokio::test]
async fn a_full_unanswered_count_refuses_the_next_submission() {
    let stub = Stub::new(SILENT);
    let folder = tempfile::tempdir().expect("a REPL folder");
    let birth = in_process(sot_containment::process(), host_signal(), None);
    let first = stub.repl(folder.path(), &birth);
    for eval_id in 1..=16 {
        first.submit("repl.eval", json!({ "eval_id": eval_id, "code": "x" }), &Default::default()).await.expect("written");
    }
    let read = || std::fs::read_to_string(stub.path("julia.read")).unwrap_or_default().lines().count();
    within(Duration::from_secs(30), "the child read the first 16", || read() == 16).await;
    let second = stub.repl(folder.path(), &birth);
    for eval_id in 17..=32 {
        second.submit("repl.eval", json!({ "eval_id": eval_id, "code": "x" }), &Default::default()).await.expect("queued");
    }
    // The second handle's supervisor is attached and has had time to write what it may.
    within(Duration::from_secs(30), "the second handle is attached", || second.state() == ReplLifecycle::Ready).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(read(), 16, "nothing past the 16 unanswered is written");
    let refused = second.submit("repl.eval", json!({ "eval_id": 33, "code": "x" }), &Default::default()).await;
    assert!(refused.is_err_and(|e| e.is::<ReplBusy>()), "the 17th behind 16 unanswered is refused");
}

/// A restart ends the host and its child before the next host starts: the old child is gone when the restart returns,
/// and the next child is a new one.
#[cfg(unix)]
#[tokio::test]
async fn a_restart_ends_the_host_before_the_next_starts() {
    let stub = Stub::new(&format!("prev=$(tail -n 1 \"$0.pids\" 2>/dev/null); [ -n \"$prev\" ] && kill -0 \"$prev\" 2>/dev/null && : > \"$0.overlap\"\n{ANSWERS}"));
    std::fs::write(stub.path("julia.go"), "").expect("go");
    let folder = tempfile::tempdir().expect("a REPL folder");
    let birth = in_process(sot_containment::process(), host_signal(), None);
    let repl = stub.repl(folder.path(), &birth);
    answer(&repl, 1).await.expect("the first child");
    repl.restart_with_project(stub.root.path()).await.expect("the restart");
    let old = pids(&stub)[0];
    // SAFETY: signal 0 checks for existence and sends nothing.
    assert!(unsafe { libc::kill(old, 0) } != 0, "the old child is gone when the restart returns");
    answer(&repl, 2).await.expect("the next child");
    assert_eq!(pids(&stub).len(), 2, "a new child");
    assert!(!stub.path("julia.overlap").exists(), "the next child started while the old one ran");
}

/// A host that ends with no record (killed) closes its runs with that reason, and the REPL reads dead.
#[cfg(unix)]
#[tokio::test]
async fn a_host_killed_without_a_record_closes_its_runs_with_the_reason() {
    let stub = Stub::new(SILENT);
    let folder = tempfile::tempdir().expect("a REPL folder");
    let kill: &'static tokio::sync::Notify = Box::leak(Box::default());
    let host = host_signal();
    // A host that ends at `kill` and leaves no record, as a killed one does.
    let birth: HostBirth = Arc::new(move |launch: &Launch| {
        let fence = sot_capsule::supervisor::fence::lock_supervisor(&launch.dir).map_err(std::io::Error::other)?;
        let (exited, born) = oneshot::channel();
        let launch = launch.clone();
        tokio::spawn(async move {
            let record = launch.dir.join("ended");
            sot_repl_host::host::serve(launch, host, kill.notified()).await;
            let _ = std::fs::remove_file(record);
            drop(fence);
            let _ = exited.send(None);
        });
        Ok(Born::Started(born))
    });
    let repl = stub.repl(folder.path(), &birth);
    let (reply, _) = repl.execute("repl.eval", json!({ "eval_id": 1, "code": "x" })).await.expect("submitted");
    within(Duration::from_secs(30), "the REPL is ready", || repl.state() == ReplLifecycle::Ready).await;
    kill.notify_one();
    let ended = tokio::time::timeout(Duration::from_secs(30), reply).await.expect("an answer").expect("a reply");
    let ended = ended.expect_err("the run is closed out");
    assert_eq!(ended.downcast_ref::<ReplEnded>(), Some(&ReplEnded::Killed), "{ended:#}");
    assert!(ended.to_string().contains("the REPL host ended with no record (killed)"), "{ended}");
    assert_eq!(repl.state(), ReplLifecycle::Dead);
}

#[cfg(unix)]
/// Reads `lane` until it ends.
async fn lane_end(lane: &mut sot_repl_host::client::Lane) {
    while let Ok(Some(_)) = lane.lines.next_line().await {}
}

/// A lane another connection took is not dialed again until the REPL's next request: the REPL reads starting, its run
/// is closed with the reason, the other connection keeps the lane, and the next request takes it back.
#[cfg(unix)]
#[tokio::test]
async fn a_lane_taken_by_another_connection_is_not_taken_back_until_the_next_request() {
    let stub = Stub::new(SILENT);
    let folder = tempfile::tempdir().expect("a REPL folder");
    let birth = in_process(sot_containment::process(), host_signal(), None);
    let repl = stub.repl(folder.path(), &birth);
    let (reply, _) = repl.execute("repl.eval", json!({ "eval_id": 1, "code": "x" })).await.expect("submitted");
    within(Duration::from_secs(30), "the REPL is ready", || repl.state() == ReplLifecycle::Ready).await;
    let mut other = sot_repl_host::client::attach(folder.path(), Duration::from_secs(10)).await.expect("an attach").expect("a host");
    let taken = tokio::time::timeout(Duration::from_secs(30), reply).await.expect("an answer").expect("a reply");
    let taken = taken.expect_err("the run is closed out");
    assert_eq!(taken.downcast_ref::<ReplEnded>(), Some(&ReplEnded::LaneTaken), "{taken:#}");
    assert!(taken.to_string().contains("another connection took the REPL's lane"), "{taken}");
    assert_eq!(repl.state(), ReplLifecycle::Starting);
    let kept = tokio::time::timeout(Duration::from_secs(2), lane_end(&mut other)).await;
    assert!(kept.is_err(), "the other connection keeps the lane");
    repl.submit("repl.eval", json!({ "eval_id": 2, "code": "x" }), &Default::default()).await.expect("the next request");
    tokio::time::timeout(Duration::from_secs(30), lane_end(&mut other)).await.expect("the lane is taken back from the other connection");
}

/// A restart ends the folder's host even when another connection holds its lane, and the next eval runs in a new child.
#[cfg(unix)]
#[tokio::test]
async fn a_restart_ends_a_host_whose_lane_another_connection_took() {
    let stub = Stub::new(ANSWERS);
    std::fs::write(stub.path("julia.go"), "").expect("go");
    let folder = tempfile::tempdir().expect("a REPL folder");
    let birth = in_process(sot_containment::process(), host_signal(), None);
    let repl = stub.repl(folder.path(), &birth);
    let pid = answer(&repl, 1).await.expect("the first child")["pid"].clone();
    let mut other = sot_repl_host::client::attach(folder.path(), Duration::from_secs(10)).await.expect("an attach").expect("a host");
    within(Duration::from_secs(30), "the REPL's lane is taken", || repl.state() == ReplLifecycle::Starting).await;
    repl.restart_with_project(stub.root.path()).await.expect("the restart");
    tokio::time::timeout(Duration::from_secs(30), lane_end(&mut other)).await.expect("the other connection's host ended");
    assert_ne!(answer(&repl, 2).await.expect("the next child")["pid"], pid, "a new child");
}

/// A row's end ends its REPL while another handle holds it (a handler waiting on a run): the waiting run is answered
/// with the row's end, and the child is gone and the folder's fence free when `end_for_row` returns.
#[cfg(unix)]
#[tokio::test]
async fn a_rows_end_ends_its_repl_while_another_handle_holds_it() {
    let stub = Stub::new(ANSWERS);
    let folder = tempfile::tempdir().expect("a REPL folder");
    let birth = in_process(sot_containment::process(), host_signal(), None);
    let repl = stub.repl(folder.path(), &birth);
    let (waiting, _) = repl.execute("repl.eval", json!({ "eval_id": 1, "code": "x" })).await.expect("submitted");
    within(Duration::from_secs(30), "the child holds the request", || stub.path("julia.first").exists()).await;
    let handler = repl.clone();
    repl.end_for_row().await.expect("the REPL is ended");
    let ended = tokio::time::timeout(Duration::from_secs(30), waiting).await.expect("an answer").expect("a reply");
    let ended = ended.expect_err("the run is closed out");
    assert_eq!(ended.downcast_ref::<ReplEnded>(), Some(&ReplEnded::Stopped), "{ended:#}");
    // SAFETY: signal 0 checks for existence and sends nothing.
    assert!(unsafe { libc::kill(pids(&stub)[0], 0) } != 0, "the child is gone when the end returns");
    assert!(sot_repl_host::client::fence_free(folder.path(), Duration::ZERO).await, "the folder's fence is free");
    drop(handler);
}

/// The daemon's end detaches its REPL and ends nothing: the host and its child live on, a restart after it is refused,
/// the handle dropped at the end sends no end, the `done` the child writes as the daemon detaches reaches the ending
/// daemon or the next attach and never neither, and a second handle attaches to the same child.
#[cfg(unix)]
#[tokio::test]
async fn the_daemons_end_detaches_its_repl_and_ends_nothing() {
    let stub = Stub::new(FRAMES);
    let folder = tempfile::tempdir().expect("a REPL folder");
    let (daemon, host) = (host_signal(), host_signal());
    let birth = in_process(host, host, None);
    let (frame_tx, mut frames) = broadcast::channel(256);
    let project = stub.root.path().to_path_buf();
    let first = Repl::new(frame_tx.clone(), Some("ws-host".into()), project.clone(), daemon, Some(folder.path().into()), birth.clone());
    first.submit("repl.eval", json!({ "eval_id": 1, "code": "x" }), &Default::default()).await.expect("submitted");
    within(Duration::from_secs(30), "the child holds the eval", || stub.path("julia.first").exists()).await;
    daemon.fire().expect("the daemon's end");
    assert!(first.restart_with_project(&project).await.is_err(), "a restart after the daemon's end is refused");
    std::fs::write(stub.path("julia.go"), "").expect("go");
    drop(first);
    // The child's done for the eval, counted wherever it arrives; the first daemon has let the host go once it reads
    // its REPL dead.
    let ours = |msg: &ReplFrameMsg| usize::from(msg.eval_id == 1 && msg.frame["elapsed_ms"] == 7);
    let mut done = 0;
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(30), frames.recv()).await.expect("the first daemon's end").expect("a frame");
        done += ours(&msg);
        if msg.frame["kind"] == "lifecycle" && msg.frame["state"] == "dead" {
            break;
        }
    }
    // SAFETY: signal 0 checks for existence and sends nothing.
    assert!(unsafe { libc::kill(pids(&stub)[0], 0) } == 0, "the child lives after the daemon's end");
    assert!(!sot_repl_host::client::fence_free(folder.path(), Duration::ZERO).await, "the host lives after the daemon's end");
    // The next daemon: its handle attaches to the host the first let go.
    let second = Repl::new(frame_tx, Some("ws-host".into()), project, host_signal(), Some(folder.path().into()), birth);
    let pid = answer(&second, 2).await.expect("the second handle's eval")["pid"].as_i64().expect("a pid");
    assert_eq!(pids(&stub), vec![pid as i32], "the same child, never a second");
    while let Ok(msg) = frames.try_recv() {
        done += ours(&msg);
    }
    assert_eq!(done, 1, "the child's done for the eval at the detach reached one daemon");
    host.fire().expect("the host's end");
}

#[cfg(unix)]
/// With no state folder (no REPL folder) no REPL starts, and the caller is told why.
#[tokio::test]
async fn a_repl_with_no_state_folder_does_not_start() {
    let stub = Stub::new(ANSWERS);
    let (frame_tx, _) = broadcast::channel(16);
    let birth = in_process(sot_containment::process(), host_signal(), None);
    let repl = Repl::new(frame_tx, Some("ws-host".into()), stub.root.path().to_path_buf(), sot_containment::process(), None, birth);
    let refused = repl.execute("repl.eval", json!({ "eval_id": 1, "code": "x" })).await.err().expect("refused");
    assert!(refused.to_string().contains("the REPL needs this computer's state folder"), "{refused:#}");
    assert!(pids(&stub).is_empty(), "no child started");
}

/// A host that ended while no daemon listened (its fence free, its record left) leaves the REPL `dead` at the daemon's
/// start, the record read once; the next child is told why and how long before the record was found, at its first
/// eval.
#[cfg(unix)]
#[tokio::test]
async fn a_repl_that_died_while_no_daemon_listened_is_told_at_the_next_eval() {
    let stub = Stub::new(&format!("printf '%s' \"$SOT_PREVIOUS_END\" > \"$0.previous\"\n{ANSWERS}"));
    std::fs::write(stub.path("julia.go"), "").expect("go");
    let folder = tempfile::tempdir().expect("a REPL folder");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("the clock").as_millis() as u64;
    let ended = Ended { at_ms: now - 3 * 60_000, cause: "died".into(), status: "signal 9".into(), stderr_tail: Vec::new() };
    std::fs::write(folder.path().join("ended"), serde_json::to_vec(&ended).expect("a record")).expect("the record");
    let host = host_signal();
    let repl = stub.repl(folder.path(), &in_process(host, host, None));
    repl.attach_live().await.expect("the start's attach");
    assert_eq!(repl.state(), ReplLifecycle::Dead, "the REPL reads dead");
    assert!(!folder.path().join("ended").exists(), "the record is read once");
    answer(&repl, 1).await.expect("the next eval");
    let told = std::fs::read_to_string(stub.path("julia.previous")).unwrap_or_default();
    let words = "the REPL before this one ended while the daemon was away (died, signal 9), 3 min before this daemon";
    assert!(told.starts_with(words), "{told}");
    host.fire().expect("the host's end");
}

/// A host ended by a signal while no daemon listened (a reboot or a logout stops it after its daemon's end detached it)
/// is told at the next eval as ended with the computer or its session, not while the daemon was away.
#[cfg(unix)]
#[tokio::test]
async fn a_repl_ended_by_a_signal_while_no_daemon_listened_is_told_it_ended_with_the_computer() {
    let stub = Stub::new(&format!("printf '%s' \"$SOT_PREVIOUS_END\" > \"$0.previous\"\n{ANSWERS}"));
    std::fs::write(stub.path("julia.go"), "").expect("go");
    let folder = tempfile::tempdir().expect("a REPL folder");
    let (daemon, stop) = (host_signal(), host_signal());
    let project = stub.root.path().to_path_buf();
    let repl = |daemon, birth| Repl::new(broadcast::channel(256).0, Some("ws-host".into()), project.clone(), daemon, Some(folder.path().into()), birth);
    let first = repl(daemon, in_process(stop, host_signal(), None));
    answer(&first, 1).await.expect("the first child's eval");
    daemon.fire().expect("the daemon's end");
    within(Duration::from_secs(30), "the daemon lets the host go", || first.state() == ReplLifecycle::Dead).await;
    stop.fire().expect("the signal that ends the host");
    within(Duration::from_secs(30), "the host ends by the signal", || hosts_ended(stop)).await;
    let next = host_signal();
    let second = repl(host_signal(), in_process(next, host_signal(), None));
    second.attach_live().await.expect("the next daemon's start");
    answer(&second, 2).await.expect("the next eval");
    let told = std::fs::read_to_string(stub.path("julia.previous")).unwrap_or_default();
    let words = "the REPL before this one ended when the computer or its session ended (signal, ";
    next.fire().expect("the next host's end");
    assert!(told.starts_with(words), "{told}");
}

/// A run no window numbered, which a host carried over its daemon's end, is the next daemon's: its attach announces it
/// once (origin `daemon`), every hello names it by the daemon's number until its `done`, and its `done` closes it.
#[cfg(unix)]
#[tokio::test]
async fn a_run_no_window_numbered_is_named_in_every_hello_until_its_done() {
    use crate::sidecars::repl::numbers::{hello_running, CallerNumbers};
    const RUN: u64 = 7_000_001;
    let stub = Stub::new(FRAMES);
    let folder = tempfile::tempdir().expect("a REPL folder");
    let (daemon, host) = (host_signal(), host_signal());
    let birth = in_process(host, host, None);
    let project = stub.root.path().to_path_buf();
    let first = Repl::new(broadcast::channel(256).0, Some("ws-host".into()), project.clone(), daemon, Some(folder.path().into()), birth.clone());
    first.submit("repl.eval", json!({ "eval_id": RUN, "code": "x" }), &Default::default()).await.expect("submitted");
    within(Duration::from_secs(30), "the child holds the eval", || stub.path("julia.first").exists()).await;
    daemon.fire().expect("the daemon's end");
    within(Duration::from_secs(30), "the first daemon lets the host go", || first.state() == ReplLifecycle::Dead).await;
    let (frame_tx, mut frames) = broadcast::channel(256);
    let second = Repl::new(frame_tx, Some("ws-host".into()), project, host_signal(), Some(folder.path().into()), birth);
    second.attach_live().await.expect("the next daemon's start");
    let announced = loop {
        let msg = tokio::time::timeout(Duration::from_secs(30), frames.recv()).await.expect("the announce").expect("a frame");
        if msg.eval_id == RUN {
            break msg.frame;
        }
    };
    assert_eq!((&announced["kind"], &announced["origin"]), (&json!("started"), &json!("daemon")), "{announced}");
    assert_eq!(announced["display"], "a run that began before the daemon restarted");
    for _hello in 0..2 {
        assert!(hello_running(&CallerNumbers::default(), &frames).0.contains(&RUN), "a hello names the run");
    }
    std::fs::write(stub.path("julia.go"), "").expect("go");
    let named = || hello_running(&CallerNumbers::default(), &frames).0.contains(&RUN);
    within(Duration::from_secs(30), "the run's done ends its naming", || !named()).await;
    assert_eq!(pids(&stub).len(), 1, "the same child");
    host.fire().expect("the host's end");
}

/// A stand-in for a host at `folder`'s endpoint, in this process: it answers one attach with a hello of this process's
/// identity naming `version` and `dropped`, its child ready, then answers each request with its run's `done` and `res`.
#[cfg(unix)]
async fn host_stand_in(folder: &Path, version: &str, dropped: u64) {
    use sot_repl_host::wire;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let endpoint = wire::endpoint(folder).expect("the endpoint");
    sot_platform::host::paths::secure_socket_dir(endpoint.parent().expect("the runtime folder")).expect("the runtime folder");
    let listener = sot_platform::transport::listen_own::bind_tokio(&endpoint).expect("the lane");
    let me = sot_platform::identity::challenge::self_identity().expect("this process's identity");
    let (pid, created, version, ready) = (me.pid, me.created, version.to_owned(), Some(json!({})));
    let hello = wire::Hello { host: wire::HOST, pid, created, version, ready, next_id: 100, dropped, ..wire::Hello::default() };
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("an attach");
        let (read, mut write) = stream.into_split();
        let mut lines = tokio::io::BufReader::new(read).lines();
        let _attach = lines.next_line().await;
        let hello = wire::line("evt", wire::HELLO, serde_json::to_value(&hello).expect("a hello"));
        write.write_all(format!("{hello}\n").as_bytes()).await.expect("the hello");
        let _go = lines.next_line().await;
        while let Ok(Some(line)) = lines.next_line().await {
            let req: Value = serde_json::from_str(&line).expect("a request");
            let (id, eid) = (&req["id"], &req["payload"]["eval_id"]);
            let frame = json!({ "kind": "done", "eval_id": eid, "elapsed_ms": 1 });
            let done = json!({ "v": 1, "id": 0, "kind": "evt", "op": "repl.frame", "payload": { "eval_id": eid, "frame": frame } });
            let res = json!({ "v": 1, "id": id, "kind": "res", "op": req["op"], "payload": {} });
            write.write_all(format!("{done}\n{res}\n").as_bytes()).await.expect("an answer");
        }
    });
}

/// A REPL whose host runs another version's code, and dropped lines while no daemon read them, says so once, as a
/// `stderr` frame of the first run after the attach, before anything of that run's own; the next run is not told.
#[cfg(unix)]
#[tokio::test]
async fn a_repl_older_than_its_daemon_says_so_at_the_next_run() {
    let stub = Stub::new(ANSWERS);
    let folder = tempfile::tempdir().expect("a REPL folder");
    host_stand_in(folder.path(), "0.6.1", 3).await;
    let repl = stub.repl(folder.path(), &in_process(sot_containment::process(), host_signal(), None));
    repl.attach_live().await.expect("the attach");
    let run = |eval_id: u64| {
        let repl = repl.clone();
        async move {
            let (reply, collector) = repl.execute("repl.eval", json!({ "eval_id": eval_id, "code": "x" })).await.expect("a run");
            tokio::time::timeout(Duration::from_secs(30), reply).await.expect("an answer").expect("a reply").expect("answered");
            let frames = collector.lock().expect("the frames").frames.clone();
            let shown = |f: &Value| format!("{} {}", f["kind"].as_str().unwrap_or(""), f["text"].as_str().unwrap_or(""));
            frames.iter().map(shown).collect::<Vec<_>>()
        }
    };
    let told = "stderr sot: this REPL started under sotd 0.6.1; it keeps that version's REPL code until it restarts \
                (--fresh); 3 lines of output printed while the daemon was away were not kept.\n";
    assert_eq!(run(1).await, [told, "done "], "the first run after the attach is told, first");
    assert_eq!(run(2).await, ["done "], "the next run is not");
    assert!(pids(&stub).is_empty(), "no host was born");
    let _ = std::fs::remove_file(sot_repl_host::wire::endpoint(folder.path()).expect("the endpoint"));
}
