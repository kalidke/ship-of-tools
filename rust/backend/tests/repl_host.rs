#![cfg(unix)]
//! `sotd repl-host` (`rust/repl-host/CLAUDE.md`, guarantees 5 and 8): the real binary, a stand-in for julia, no daemon
//! but in the last case. One host per REPL folder; a host asked to end ends its child and frees the folder; on Linux
//! what its child detached ends with it, and a host that does not end when asked is terminated; a host born holding
//! its folder's claim tells its parent so. And with real daemons (sidecars' R3): a REPL outlives its daemon's end, and
//! the next daemon reaches it.

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use sot_platform::test_isolated::drain;

#[allow(dead_code, reason = "the shared fixture serves more suites than this one uses")]
mod support;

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
    host_command(dir, julia, &[]).spawn().expect("sotd repl-host starts")
}

/// The command of `sotd repl-host` for the folder `dir`, with `first` just after its mode, where the durable parent puts
/// a birth claim.
fn host_command(dir: &Path, julia: &Path, first: &[String]) -> std::process::Command {
    let root = dir.parent().expect("the folder's parent");
    let mut cmd = support::sotd_command();
    cmd.arg("repl-host").args(first).arg("--dir").arg(dir).args(["--workspace", "repl-host-tests", "--survives", "1"]);
    cmd.arg("--julia").arg(julia).arg("--shim").arg(root).arg("--project").arg(root);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd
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

/// A host that does not end when asked within the wait, stopped here, is terminated once the attach's proof of it is
/// checked again, past that wait and not before; its folder is free within a second wait, and its child ended.
#[cfg(target_os = "linux")]
#[test]
fn a_stopped_host_is_terminated_after_the_restart_wait() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let pid_file = root.path().join("pid");
    let (dir, julia) = folder(root.path(), &format!("echo $$ > '{}'; exec sleep 300", pid_file.display()));
    let host = host(&dir, &julia);
    let child = pid_in(&pid_file);
    let _child = Leftover(child);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    runtime.block_on(async {
        let deadline = Instant::now() + BOUND;
        let lane = loop {
            if let Some(lane) = sot_repl_host::client::attach(&dir, BOUND).await.expect("an attach") {
                break lane;
            }
            assert!(Instant::now() < deadline, "the host's lane never answered");
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        let serving = lane.host.pid() as i32;
        let _serving = Leftover(serving);
        // SAFETY: a stop of the host this test started, proven by the attach.
        assert_eq!(unsafe { libc::kill(serving, libc::SIGSTOP) }, 0, "the host is stopped");
        let (wait, asked) = (Duration::from_secs(1), Instant::now());
        lane.end(&dir, wait).await.expect("the host is ended and its folder freed");
        assert!(asked.elapsed() >= wait, "terminated only after the wait: {:?}", asked.elapsed());
        assert!(gone_within(serving), "the serving host is gone");
    });
    drain(host).wait_within(BOUND);
    assert!(gone_within(child), "the child ended with its host");
}

/// A host born holding its folder's claim, with the descriptors the durable parent passes (`--claim-fd`,
/// `--takeover-fd`), adopts it and tells its parent so with the pid the parent forked, which the parent checks before it
/// lets its own copy go; the host holds the folder until it ends.
#[test]
fn a_claimed_host_tells_its_parent_the_pid_it_forked() {
    use sot_capsule::supervisor::birth_claim::{read_takeover, BirthClaim};
    use std::os::fd::AsRawFd;
    use std::os::unix::process::CommandExt;
    let root = tempfile::tempdir().expect("a temporary folder");
    let (dir, julia) = folder(root.path(), "exec sleep 300");
    let claim = BirthClaim::take(&dir).expect("the folder's claim");
    let (mut parent_end, host_end) = UnixStream::pair().expect("the takeover channel");
    let (claim_fd, takeover_fd) = (claim.as_raw_fd(), host_end.as_raw_fd());
    let first = ["--claim-fd".to_string(), claim_fd.to_string(), "--takeover-fd".to_string(), takeover_fd.to_string()];
    let mut cmd = host_command(&dir, &julia, &first);
    // SAFETY: only fcntl between the fork and the exec, which is async-signal-safe.
    unsafe {
        cmd.pre_exec(move || {
            for fd in [claim_fd, takeover_fd] {
                if libc::fcntl(fd, libc::F_SETFD, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let host = cmd.spawn().expect("sotd repl-host starts");
    let forked = host.id();
    let _host = Leftover(forked as i32);
    drop((claim, host_end));
    parent_end.set_read_timeout(Some(BOUND)).expect("a bounded read");
    let told = read_takeover(&mut parent_end).expect("a takeover record").expect("the host tells its parent");
    assert_eq!(told.pid, forked, "the pid its parent forked");
    let (second, _, err) = drain(host_command(&dir, &julia, &[]).spawn().expect("a second host")).wait_within(BOUND);
    assert_eq!(second.code(), Some(70), "the claimed host holds its folder: {err}");
    end(&dir);
    let (status, _, ended) = drain(host).wait_within(BOUND);
    assert_eq!(status.code(), Some(0), "the host: {ended}");
    sot_capsule::supervisor::fence::lock_supervisor(&dir).expect("the folder's fence is free");
}

/// `sotd repl-host --protocol` prints the lane this program speaks and exits 0, so a program that is to replace it can be
/// asked whether it reaches the hosts this one started; a program older than the hosts fails the question.
#[test]
fn the_protocol_query_prints_the_lane_integer() {
    let mut cmd = support::sotd_command();
    cmd.args(["repl-host", "--protocol"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let (status, out, err) = drain(cmd.spawn().expect("sotd repl-host --protocol starts")).wait_within(BOUND);
    assert_eq!((status.code(), out.trim()), (Some(0), sot_repl_host::wire::HOST.to_string().as_str()), "{err}");
}

/// `sotd repl-host end-all` ends every host whose lane is in the runtime folder (two here, each with its child), says so
/// once for each and exits 0; run again, with no host left, it ends nothing and exits 0. The hosts and the command share a
/// runtime folder of their own, so no other case's host is in it.
#[test]
fn end_all_ends_every_live_host() {
    let (root, runtime) = (tempfile::tempdir().expect("a temporary folder"), tempfile::tempdir().expect("a runtime folder"));
    // The runtime folder a host takes from SOT_RUNTIME_DIR is owner-only, or the host refuses it.
    std::fs::set_permissions(runtime.path(), std::os::unix::fs::PermissionsExt::from_mode(0o700)).expect("an owner-only runtime folder");
    let mut hosts = Vec::new();
    let mut children = Vec::new();
    for name in ["a", "b"] {
        let at = root.path().join(name);
        std::fs::create_dir(&at).expect("the host's folder");
        let pid_file = at.join("pid");
        let (dir, julia) = folder(&at, &format!("echo $$ > '{}'; exec sleep 300", pid_file.display()));
        let host = host_command(&dir, &julia, &[]).env("SOT_RUNTIME_DIR", runtime.path()).spawn().expect("sotd repl-host starts");
        let lane = runtime.path().join(format!("repl-{}.sock", sot_platform::host::state_dir::state_dir_hash(&dir)));
        let deadline = Instant::now() + BOUND;
        while UnixStream::connect(&lane).is_err() {
            assert!(Instant::now() < deadline, "the host's lane never answered");
            std::thread::sleep(Duration::from_millis(20));
        }
        children.push((pid_in(&pid_file), Leftover(pid_in(&pid_file))));
        hosts.push((Leftover(host.id() as i32), host));
    }
    let end_all = || {
        let mut cmd = support::sotd_command();
        cmd.args(["repl-host", "end-all"]).env("SOT_RUNTIME_DIR", runtime.path());
        drain(cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("end-all starts")).wait_within(BOUND)
    };
    let (status, out, err) = end_all();
    assert_eq!(status.code(), Some(0), "{out}{err}");
    assert_eq!(out.lines().filter(|line| line.starts_with("ended the REPL host")).count(), 2, "{out}");
    for (_leftover, host) in hosts {
        let (status, _, err) = drain(host).wait_within(BOUND);
        assert_eq!(status.code(), Some(0), "a host asked to end: {err}");
    }
    for (child, _leftover) in children {
        assert!(gone_within(child), "a child ended with its host");
    }
    let (status, out, err) = end_all();
    assert_eq!((status.code(), out.lines().filter(|line| line.starts_with("ended")).count()), (Some(0), 0), "{out}{err}");
}

/// A REPL outlives its daemon's end, and the next daemon on the same state reaches it at its start, before any request
/// (its row's REPL reads `ready`): the same process, with the value it kept. A Close then ends it. A shell stand-in for Julia that keeps a value, and no display (`PATH` holds only an
/// empty folder). In a process of its own: an `Env` points this process's `SOT_RUNTIME_DIR` at a folder it removes,
/// where the cases above name their hosts' endpoints.
#[tokio::test]
async fn a_repl_outlives_its_daemon_and_the_next_daemon_reaches_it() {
    let name = "a_repl_outlives_its_daemon_and_the_next_daemon_reaches_it";
    let deadline = Instant::now() + Duration::from_secs(180);
    if !sot_platform::test_isolated::run_isolated_until(name, deadline).unwrap_or_else(|e| panic!("{e}")) {
        return;
    }
    let env = support::Env::new("replkeeps");
    let folder = env.daemon_project_root.parent().expect("the env's folder").to_path_buf();
    let bin = folder.join("bin");
    std::fs::create_dir_all(&bin).expect("an empty PATH entry");
    let (julia, bin_only) = (support::repl::keeping_julia(&folder), bin.to_string_lossy().into_owned());
    let julia = julia.to_string_lossy();
    let vars = [("SOT_JULIA_BIN", &*julia), ("PATH", bin_only.as_str())];
    env.spawn_sotd_with_env(&vars);
    let (mut conn, id) = support::connect_and_hello(&env.socket_path).await;
    let row = support::repl::default_row(&mut conn, id).await;
    let (x, pid) = support::repl::run_keeping(&mut conn, id + 1, &row, "x = 41").await;
    assert_eq!(x, "41", "the stand-in keeps the value");
    let _repl = Leftover(pid);
    drop(conn);
    env.kill_daemon_bounded().await; // TERM to the daemon: its terminal (`support::end_daemon`)
    // SAFETY: signal 0 checks for existence and sends nothing.
    assert_eq!(unsafe { libc::kill(pid, 0) }, 0, "the REPL ended with its daemon");
    env.spawn_sotd_with_env(&vars);
    let (mut conn, id) = support::connect_and_hello(&env.socket_path).await;
    assert_eq!(support::repl::repl_state(&mut conn, id, &row).await, "ready", "the start attached the live REPL");
    let reached = support::repl::run_keeping(&mut conn, id + 1, &row, "x").await;
    assert_eq!(reached, ("41".to_owned(), pid), "the next daemon did not reach the same REPL");
    drop(conn);
    support::repl::close(&env.socket_path).await;
    assert!(support::repl::gone_within(pid).await, "the window's close left the REPL running");
}
