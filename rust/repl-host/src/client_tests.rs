use std::path::Path;
use std::time::Duration;

use super::*;
use crate::host::{serve, Launch};

/// The longest a host here may take to start or end; its child's display alone may take 10 s to start.
const BOUND: Duration = Duration::from_secs(30);

/// A launch in `root` whose julia is a shell script running `body`, its REPL folder `root/repl`.
fn launch(root: &Path, body: &str) -> Launch {
    let julia = root.join("julia");
    sot_platform::test_exec::write_executable(&julia, format!("#!/bin/sh\n{body}\n"));
    let dir = root.join("repl");
    std::fs::create_dir(&dir).expect("the REPL folder");
    let (shim, project) = (root.to_path_buf(), root.to_path_buf());
    Launch { dir, workspace: "client-tests".into(), julia, shim, project, survives: false, previous_end: None }
}

/// A signal of the test's own, so nothing here ends another test's children.
fn signal() -> &'static sot_containment::Signal {
    Box::leak(Box::new(sot_containment::Signal::new()))
}

/// The lane of the host serving `dir`, once it answers.
async fn attached(dir: &Path) -> Lane {
    let deadline = tokio::time::Instant::now() + BOUND;
    loop {
        if let Some(lane) = attach(dir, BOUND).await.expect("an attach") {
            return lane;
        }
        assert!(tokio::time::Instant::now() < deadline, "the host's lane never answered");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A folder no host serves has no lane; a host's lane is proven, says its hello, and after the attach relays what its
/// child writes.
#[tokio::test]
async fn an_attach_proves_the_host_and_relays_its_childs_lines() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let body = r#"echo '{"v":1,"id":7,"kind":"res","op":"x","payload":{}}'; exec sleep 300"#;
    let launch = launch(root.path(), body);
    let dir = launch.dir.clone();
    assert!(attach(&dir, BOUND).await.expect("an attach").is_none(), "no host serves the folder yet");
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let host = tokio::spawn(serve(launch, signal(), async move { let _ = stopped.await; }));
    let mut lane = attached(&dir).await;
    assert_eq!(lane.host.pid(), std::process::id(), "the proven host is this process, which serves the folder");
    assert_eq!((lane.hello.host, lane.hello.pid), (crate::wire::HOST, std::process::id()), "its hello");
    let line = tokio::time::timeout(BOUND, lane.lines.next_line()).await.expect("a line within the bound");
    assert!(line.expect("a line").expect("not the end").contains(r#""id":7"#), "the child's line is relayed");
    stop.send(()).expect("the host waits for its stop");
    tokio::time::timeout(BOUND, host).await.expect("the host ends").expect("the host's task");
}

/// What a child writes before it exits reaches the attached daemon before the lane closes: every one of 20000 answers.
#[tokio::test]
async fn a_childs_last_answers_reach_the_daemon_before_its_lane_closes() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let go = root.path().join("go");
    let body = format!(
        r#"while [ ! -e '{}' ]; do sleep 0.02; done; seq 1 20000 | sed 's/.*/{{"v":1,"id":&,"kind":"res","op":"x","payload":{{}}}}/'"#,
        go.display()
    );
    let launch = launch(root.path(), &body);
    let dir = launch.dir.clone();
    let host = tokio::spawn(serve(launch, signal(), std::future::pending()));
    let mut lane = attached(&dir).await;
    std::fs::write(&go, "").expect("the child's go");
    let mut answers = 0;
    while let Some(line) = tokio::time::timeout(BOUND, lane.lines.next_line()).await.expect("the lane ends").expect("a line") {
        answers += usize::from(line.contains(r#""kind":"res""#));
    }
    assert_eq!(answers, 20000, "every answer the child wrote");
    let ended = tokio::time::timeout(BOUND, host).await.expect("the host ends").expect("the host's task");
    assert_eq!(ended.cause, "died");
}

/// A lane's end is read from its folder: a held fence is a lane taken; a free one with the host's record is that end,
/// read once; with none, a host that ended with no record.
#[tokio::test]
async fn a_lanes_end_is_read_from_its_folder() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let dir = root.path();
    let fence = sot_capsule::supervisor::fence::lock_supervisor(dir).expect("the fence");
    assert!(matches!(lane_end(dir, Duration::from_millis(200)).await, LaneEnd::Taken));
    drop(fence);
    let ended = Ended { at_ms: 1, cause: "display".into(), status: String::new(), stderr_tail: Vec::new() };
    std::fs::write(dir.join("ended"), serde_json::to_vec(&ended).expect("JSON")).expect("ended");
    assert!(matches!(lane_end(dir, BOUND).await, LaneEnd::Ended(e) if e == ended));
    assert!(matches!(lane_end(dir, BOUND).await, LaneEnd::NoRecord), "the record is read once");
}
