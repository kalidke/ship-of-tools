use std::path::Path;
use std::time::Duration;

use super::*;

/// The longest a host here may take to end; its child's display alone may take 10 s to start.
const BOUND: Duration = Duration::from_secs(30);

/// A launch in `root` whose julia is a shell script running `body`, its REPL folder `root/repl`.
fn launch(root: &Path, body: &str) -> Launch {
    let julia = root.join("julia");
    sot_platform::test_exec::write_executable(&julia, format!("#!/bin/sh\n{body}\n"));
    let dir = root.join("repl");
    std::fs::create_dir(&dir).expect("the REPL folder");
    Launch {
        dir,
        workspace: "host-tests".into(),
        julia,
        shim: root.to_path_buf(),
        project: root.to_path_buf(),
        survives: false,
        previous_end: None,
    }
}

/// A signal of the test's own, so nothing here ends another test's children.
fn signal() -> &'static Signal {
    Box::leak(Box::new(Signal::new()))
}

/// The host records its child's end and returns: a child that writes 40 lines to its stderr and exits 3 is `died`, with
/// its status and its last 30 stderr lines, in the returned record and in `<dir>/ended`.
#[tokio::test]
async fn a_host_records_its_childs_end_and_exits() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let launch = launch(root.path(), "i=1; while [ $i -le 40 ]; do echo line $i >&2; i=$((i+1)); done; exit 3");
    let ended_at = launch.dir.join("ended");
    let ended = tokio::time::timeout(BOUND, serve(launch, signal(), std::future::pending()))
        .await
        .expect("the host ends with its child");
    assert_eq!(ended.cause, "died");
    assert!(ended.status.contains("exit status: 3"), "the child's status: {}", ended.status);
    assert_eq!(ended.stderr_tail.len(), 30, "the last 30 stderr lines: {:?}", ended.stderr_tail);
    assert_eq!(ended.stderr_tail.first().map(String::as_str), Some("line 11"));
    assert_eq!(ended.stderr_tail.last().map(String::as_str), Some("line 40"));
    let written: Ended = serde_json::from_slice(&std::fs::read(ended_at).expect("ended is written")).expect("ended");
    assert_eq!(written, ended, "the record on disk is the one returned");
}

/// Whether `pid` names no process (reaped and gone).
pub(super) fn gone(pid: i32) -> bool {
    // SAFETY: signal 0 checks for existence and sends nothing.
    unsafe { libc::kill(pid, 0) == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) }
}

/// The pid a stand-in wrote to `path`, once it has.
pub(super) async fn pid_in(path: &Path) -> i32 {
    let deadline = tokio::time::Instant::now() + BOUND;
    loop {
        if let Some(pid) = std::fs::read_to_string(path).ok().and_then(|text| text.trim().parse().ok()) {
            return pid;
        }
        assert!(tokio::time::Instant::now() < deadline, "no pid in {}", path.display());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A stop ends the host as an asked end does: its child, still running, is ended and reaped, and the cause is `signal`.
#[tokio::test]
async fn a_stop_ends_the_host_and_its_child() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let pid_file = root.path().join("pid");
    let launch = launch(root.path(), &format!("echo $$ > '{}'; exec sleep 300", pid_file.display()));
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let host = tokio::spawn(serve(launch, signal(), async move { let _ = stopped.await; }));
    let pid = pid_in(&pid_file).await;
    assert!(!gone(pid), "the child runs");
    stop.send(()).expect("the host waits for its stop");
    let ended = tokio::time::timeout(BOUND, host).await.expect("the host ends at its stop").expect("the host's task");
    assert_eq!(ended.cause, "signal");
    assert!(gone(pid), "the child is ended and reaped");
}
