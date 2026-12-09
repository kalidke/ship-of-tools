#![cfg(unix)]
//! `sotd repl-host` (`rust/repl-host/CLAUDE.md`, guarantee 5): the real binary, a stand-in for julia, no daemon. One
//! host per REPL folder; a host asked to end ends its child and frees the folder; on Linux what its child detached
//! ends with it.

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use sot_platform::test_isolated::drain;

#[path = "support/sotd.rs"]
mod sotd;

/// The longest a host here may take to start or end; its child's display alone may take 10 s to start.
const BOUND: Duration = Duration::from_secs(30);

/// A REPL folder in `root` and a julia that runs `body` in the shell.
fn folder(root: &Path, body: &str) -> (PathBuf, PathBuf) {
    let julia = root.join("julia");
    sot_platform::test_exec::write_executable(&julia, format!("#!/bin/sh\n{body}\n"));
    let dir = root.join("repl");
    std::fs::create_dir(&dir).expect("the REPL folder");
    (dir, julia)
}

/// `sotd repl-host` for the folder `dir`, started.
fn host(dir: &Path, julia: &Path) -> Child {
    let root = dir.parent().expect("the folder's parent");
    let mut cmd = sotd::sotd_command();
    cmd.arg("repl-host").arg("--dir").arg(dir).args(["--workspace", "repl-host-tests", "--survives", "1"]);
    cmd.arg("--julia").arg(julia).arg("--shim").arg(root).arg("--project").arg(root);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.spawn().expect("sotd repl-host starts")
}

/// A connection to the host serving `dir`, once its lane is bound.
fn lane(dir: &Path) -> UnixStream {
    let path = sot_repl_host::wire::endpoint(dir).expect("the endpoint's name");
    let deadline = Instant::now() + BOUND;
    loop {
        if let Ok(stream) = UnixStream::connect(&path) {
            return stream;
        }
        assert!(Instant::now() < deadline, "the host's lane never answered");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Asks the host serving `dir` to end.
fn end(dir: &Path) {
    let line = format!("{}\n", sot_repl_host::wire::line("req", sot_repl_host::wire::END, serde_json::json!({})));
    lane(dir).write_all(line.as_bytes()).expect("host.end");
}

/// The pid a stand-in wrote to `path`, once it has.
fn pid_in(path: &Path) -> i32 {
    let deadline = Instant::now() + BOUND;
    loop {
        if let Some(pid) = std::fs::read_to_string(path).ok().and_then(|text| text.trim().parse().ok()) {
            return pid;
        }
        assert!(Instant::now() < deadline, "no pid in {}", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether `pid` names no process within the bound.
fn gone_within(pid: i32) -> bool {
    let deadline = Instant::now() + BOUND;
    // SAFETY: signal 0 checks for existence and sends nothing.
    while unsafe { libc::kill(pid, 0) } == 0 {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// A pid the test's stand-in started, killed when the test fails, so a failure leaves nothing running.
struct Leftover(i32);
impl Drop for Leftover {
    fn drop(&mut self) {
        if std::thread::panicking() {
            // SAFETY: a plain kill of a process this test's stand-in started and the failed test did not see end.
            unsafe { libc::kill(self.0, libc::SIGKILL) };
        }
    }
}

/// A second host for a folder a live host holds exits 70 and leaves the first serving; the first, asked to end, ends
/// its child, writes `ended` and exits 0, and the folder's fence is free.
#[test]
fn a_second_host_for_a_live_repl_folder_exits_70_and_an_end_frees_the_folder() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let pid_file = root.path().join("pid");
    let (dir, julia) = folder(root.path(), &format!("echo $$ > '{}'; exec sleep 300", pid_file.display()));
    let first = host(&dir, &julia);
    let child = pid_in(&pid_file);
    let _child = Leftover(child);
    drop(lane(&dir));
    let (second, _, err) = drain(host(&dir, &julia)).wait_within(BOUND);
    assert_eq!(second.code(), Some(70), "the second host: {err}");
    end(&dir);
    let (status, _, err) = drain(first).wait_within(BOUND);
    assert_eq!(status.code(), Some(0), "the first host: {err}");
    assert!(gone_within(child), "the child ended with its host");
    let ended: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("ended")).expect("ended")).expect("JSON");
    assert_eq!(ended["cause"], "asked");
    sot_capsule::supervisor::fence::lock_supervisor(&dir).expect("the folder's fence is free");
}

/// On Linux a process the child detached into a session of its own ends when the host ends: its guard's work, since this
/// process does not hold the child's display (whose end ends every process that does) and is in no group its kill reaches.
#[cfg(target_os = "linux")]
#[test]
fn a_repl_hosts_end_ends_what_its_child_detached() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let pid_file = root.path().join("pid");
    let body = format!(
        "env -u XAUTHORITY setsid sleep 300 < /dev/null > /dev/null 2>&1 & echo $! > '{}'; exec sleep 300",
        pid_file.display()
    );
    let (dir, julia) = folder(root.path(), &body);
    let host = host(&dir, &julia);
    let detached = pid_in(&pid_file);
    let _detached = Leftover(detached);
    end(&dir);
    let (status, _, err) = drain(host).wait_within(BOUND);
    assert_eq!(status.code(), Some(0), "the host: {err}");
    assert!(gone_within(detached), "what the child detached ended with the host");
}
