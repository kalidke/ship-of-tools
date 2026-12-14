#![cfg(target_os = "linux")]
//! A Julia child's temporary folder outlives no process that holds it (Linux, a shell stand-in for Julia's REPL). A
//! process's child folders are in a folder of its own in its temporary folder (`TMPDIR`, here a folder of the test's
//! own), which the process holds by a lock while it has child folders, and with a display a REPL child's holds the
//! display's cookie and log. The REPL's child is its host's (`sotd repl-host`), which the durable parent births with the
//! daemon's environment and which outlives the daemon: a stop (TERM to the guard) leaves the REPL's folder with its live
//! host, and a close, which ends the REPL, removes it. A host killed with no code run leaves its folder, and the next
//! daemon's start in the same temporary folder removes it, while a live host's stays, whether or not the two share a pid
//! namespace. The `Env`'s end ends the hosts a test leaves.

#[allow(dead_code, reason = "the shared fixture serves more suites than this one uses")]
mod support;

use serde_json::json;
use sot_protocol::op;
use std::path::{Path, PathBuf};
use support::{call, connect_and_hello, poll_until, try_connect, Env, BOUND};

/// A `julia` stand-in that says it is ready and then reads its input to its end, with shell builtins alone, so it runs
/// with any `PATH`.
const STUB: &str = "#!/bin/sh\nprintf '{\"v\":1,\"id\":0,\"kind\":\"evt\",\"op\":\"repl.ready\",\"payload\":{}}\\n'\nwhile IFS= read -r line; do :; done\n";

/// Every entry in `tmp`, the daemons' temporary folder, by name.
fn child_folders(tmp: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(tmp)
        .expect("the daemons' temporary folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

/// Starts `env`'s daemon with `tmp` as its temporary folder and has it start its default row's REPL child; returns the
/// child folders the start made. With `display` the daemon's `PATH` keeps the system's folders, so the child gets its own
/// X display; without, `PATH` holds only an empty folder and the child gets none, so no X server outlives a SIGKILL of
/// the guard (an Xvfb never ends on its own).
async fn daemon_with_a_child(env: &Env, tmp: &Path, display: bool) -> Vec<String> {
    let folder = env.daemon_project_root.parent().expect("the env's folder").to_path_buf();
    let stub = folder.join("stub-julia");
    sot_platform::test_exec::write_executable(&stub, STUB);
    let bin = folder.join("bin");
    std::fs::create_dir_all(&bin).expect("an empty PATH entry");
    let (stub, tmp_var, bin_only) = (stub.to_string_lossy(), tmp.to_string_lossy(), bin.to_string_lossy());
    let mut vars = vec![("SOT_JULIA_BIN", &*stub), ("TMPDIR", &*tmp_var)];
    if !display {
        vars.push(("PATH", &*bin_only));
    }
    let before = child_folders(tmp);
    env.spawn_sotd_with_path_and_env(&bin, &vars);
    let (mut conn, id) = connect_and_hello(&env.socket_path).await;
    let ack = call(&mut conn, id, op::REPL_EVAL, json!({ "eval_id": 1, "code": "1" })).await;
    assert_eq!(ack.payload["accepted"], true, "the eval is accepted: {:?}", ack.payload);
    let made: Vec<String> = child_folders(tmp).into_iter().filter(|name| !before.contains(name)).collect();
    assert!(!made.is_empty(), "the REPL child's start makes its folder in {}", tmp.display());
    made
}

/// The names in `names` still present in `tmp`.
fn present(tmp: &Path, names: &[String]) -> Vec<String> {
    names.iter().filter(|name| tmp.join(name).exists()).cloned().collect()
}

/// SIGKILLs every process of `env`'s REPL host (its guard and the host it serves through), so the host runs no code and
/// leaves its folder; returns once they are gone, with the pid of the one that held the folder's lock, the guard's child.
fn kill_the_repl_host(env: &Env) -> u32 {
    let pids = support::select_repl_hosts(&support::RealProcFs, &env.state_root).expect("the REPL host listing");
    let parent = |pid: &u32| std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|stat| {
        stat.rsplit_once(") ")?.1.split_whitespace().nth(1)?.parse::<u32>().ok()
    });
    let holder = *pids.iter().find(|pid| parent(pid).is_some_and(|p| pids.contains(&p))).expect("the host its guard serves through");
    for pid in &pids {
        // SAFETY: a signal to a process this test's daemon started, listed by its command line a moment ago.
        unsafe { libc::kill(*pid as libc::pid_t, libc::SIGKILL) };
    }
    let gone = || pids.iter().all(|pid| !Path::new(&format!("/proc/{pid}")).exists());
    let deadline = std::time::Instant::now() + BOUND;
    while !gone() {
        assert!(std::time::Instant::now() < deadline, "the killed REPL host {pids:?} is still there");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    holder
}

/// SIGKILLs `env`'s guard, the process this test spawned, so its daemon dies at once (`PR_SET_PDEATHSIG`) and runs no
/// code; returns once the daemon is gone, with the daemon's pid. The daemon is the guard's one child.
async fn kill_the_guard(env: &Env) -> u32 {
    let mut guard = env.take_daemon().expect("the launched guard");
    let children = std::fs::read_to_string(format!("/proc/{0}/task/{0}/children", guard.id())).expect("the guard's children");
    let daemon: Vec<u32> = children.split_whitespace().map(|pid| pid.parse().expect("a pid")).collect();
    assert_eq!(daemon.len(), 1, "the guard's one child is its daemon: {children:?}");
    guard.kill().expect("SIGKILL to the guard");
    sot_platform::test_isolated::wait_within(&mut guard, BOUND);
    let proc_dir = format!("/proc/{}", daemon[0]);
    poll_until(|| async { (!Path::new(&proc_dir).exists()).then_some(()) }, BOUND, "the killed guard's daemon to be gone").await;
    assert!(try_connect(&env.socket_path).await.is_none(), "the killed guard's daemon answers no more");
    daemon[0]
}

/// A stop leaves the REPL's folder with its host, which outlives the daemon; the host's end removes it.
#[tokio::test]
async fn a_stop_leaves_the_repls_folder_with_its_host() {
    let tmp = tempfile::tempdir().expect("the daemons' temporary folder");
    let env = Env::new("childstop");
    let made = daemon_with_a_child(&env, tmp.path(), true).await;
    let held: Vec<_> = std::fs::read_dir(tmp.path().join(&made[0])).expect("the child's folder").flatten().map(|e| e.file_name()).collect();
    println!("child-folders: the REPL child's folder {made:?} holds {held:?}");
    env.kill_daemon_bounded().await; // TERM to the guard: the daemon's terminal (`support::end_daemon`)
    assert_eq!(present(tmp.path(), &made), made, "a stopped daemon's REPL keeps its folder");
    support::end_repl_hosts(&env.state_root).expect("the REPL host's end");
    assert_eq!(present(tmp.path(), &made), Vec::<String>::new(), "the ended host's folders are gone");
}

/// A close (a lease, then `fe.leaving` close), which ends the rows and their REPLs, removes the REPL child's folder.
#[tokio::test]
async fn a_close_removes_its_childrens_folders() {
    let tmp = tempfile::tempdir().expect("the daemons' temporary folder");
    let env = Env::new("childclose");
    let made = daemon_with_a_child(&env, tmp.path(), true).await;
    let me = sot_platform::identity::challenge::self_identity().expect("this process's identity");
    let req = sot_protocol::ops::FeLeaseReq { boot: me.boot, pid: me.pid, created: me.created, token: None };
    let lease = sot_protocol::Frame::req(1, op::FE_LEASE, serde_json::to_value(&req).expect("the lease request"));
    let mut conn = support::handoff(&env.socket_path, &lease).await;
    let _ = tokio::time::timeout(BOUND, sot_protocol::codec::read_frame(&mut conn)).await.expect("the lease reply in time").expect("the lease reply");
    let leaving = sot_protocol::Frame::req(2, op::FE_LEAVING, json!({ "intent": "close" }));
    let _ = sot_protocol::codec::write_frame(&mut conn, &leaving, None).await;
    let mut guard = env.take_daemon().expect("the launched guard");
    let status = sot_platform::test_isolated::wait_within(&mut guard, BOUND);
    println!("child-folders: the closed daemon's guard ended: {status:?}; folders left: {:?}", present(tmp.path(), &made));
    assert_eq!(present(tmp.path(), &made), Vec::<String>::new(), "a closed daemon's child folders are gone");
}

#[tokio::test]
async fn a_killed_hosts_folders_go_at_the_next_start_and_a_running_hosts_stay() {
    let tmp = tempfile::tempdir().expect("the daemons' temporary folder");
    let running = Env::new("childrun");
    let kept = daemon_with_a_child(&running, tmp.path(), false).await;
    let killed = Env::new("childkill");
    let left = daemon_with_a_child(&killed, tmp.path(), false).await;
    kill_the_guard(&killed).await;
    assert_eq!(present(tmp.path(), &left), left, "a killed daemon's REPL lives on with its folders");
    kill_the_repl_host(&killed);
    assert_eq!(present(tmp.path(), &left), left, "a SIGKILL of the host runs no code in it: its folders stay");

    let next = Env::new("childnext");
    let tmp_var = tmp.path().to_string_lossy();
    next.spawn_sotd_with_env(&[("TMPDIR", &*tmp_var)]);
    connect_and_hello(&next.socket_path).await;
    poll_until(
        || async { present(tmp.path(), &left).is_empty().then_some(()) },
        BOUND,
        "the next start to remove the ended daemon's child folders",
    )
    .await;
    assert_eq!(present(tmp.path(), &kept), kept, "a running host's child folders stay");
    next.kill_daemon_bounded().await;
    running.kill_daemon_bounded().await;
    support::end_repl_hosts(&running.state_root).expect("the running REPL host's end");
    assert_eq!(present(tmp.path(), &kept), Vec::<String>::new(), "and go at its end");
}

/// A SIGKILL of the guard does not reach the REPL host its daemon started, which outlives its daemon by design; the
/// `Env`'s end ends it and its child, and no process names the `Env`'s folder after.
#[tokio::test]
async fn a_killed_guards_repl_host_ends_at_its_envs_end() {
    let tmp = tempfile::tempdir().expect("the daemons' temporary folder");
    let env = Env::new("childhost");
    daemon_with_a_child(&env, tmp.path(), false).await;
    kill_the_guard(&env).await;
    let folder = env.daemon_project_root.parent().expect("the env's folder").to_path_buf();
    let hosts = support::select_repl_hosts(&support::RealProcFs, &env.state_root).expect("the REPL host listing");
    assert!(!hosts.is_empty(), "premise: the REPL host outlives its daemon whose guard was killed");
    drop(env);
    let left = support::naming(&[folder]);
    assert_eq!(left, Vec::<u32>::new(), "no process names the env's folder after its end (the hosts were {hosts:?})");
}

/// Whether this account can make a pid namespace here (`unshare` with a user namespace of its own); says why not.
fn pid_namespaces_here() -> bool {
    let probe = sot_platform::test_wait::try_run_within(
        std::process::Command::new("unshare").args(["-Upf", "--map-root-user", "--mount-proc", "true"]),
        BOUND,
    );
    let why = match probe {
        Ok(ran) if ran.status.success() => return true,
        Ok(ran) => ran.to_string(),
        Err(why) => why,
    };
    eprintln!("skipped: this account cannot make a pid namespace here (`unshare -Upf`): {why}");
    false
}

/// A `sotd` launcher that starts the daemon in a pid namespace of its own (made with a user namespace, so this account
/// may make it) in which a stand-in process holds pid `taken` before the daemon starts. A SIGKILL of the launched
/// `unshare` ends every process in the namespace (`--kill-child`).
fn in_own_pid_namespace(folder: &Path, taken: u32) -> PathBuf {
    let launcher = folder.join("sotd-in-own-pid-namespace");
    let body = format!(
        "#!/bin/sh\nexec unshare -Upf --map-root-user --mount-proc --kill-child -- /bin/sh -c \
         'echo {} > /proc/sys/kernel/ns_last_pid || exit 1; /bin/sleep 600 & exec \"$0\" \"$@\"' '{}' \"$@\"\n",
        taken - 1,
        support::sotd_program().display()
    );
    sot_platform::test_exec::write_executable(&launcher, body);
    launcher
}

/// The pids, in their own pid namespace, of the children of the first process of the namespace `launched` (its
/// `unshare`) made.
fn namespace_pids(launched: u32) -> Vec<u32> {
    let children = |pid: u32| -> Vec<u32> {
        let listed = std::fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")).unwrap_or_default();
        listed.split_whitespace().filter_map(|pid| pid.parse().ok()).collect()
    };
    children(launched)
        .into_iter()
        .flat_map(children)
        .filter_map(|pid| {
            let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
            status.lines().find_map(|line| line.strip_prefix("NSpid:"))?.split_whitespace().last()?.parse().ok()
        })
        .collect()
}

/// Two daemons that share a temporary folder but not a pid namespace, as daemons on two computers sharing one over NFS
/// do: a start in a pid namespace of its own removes a crashed REPL host's child folders though the crashed host's pid
/// is running there (held by another process, as a reused pid is), and never a running host's, though no pid of the
/// running host is running there. Skipped, saying why, where this account cannot make the namespaces.
#[tokio::test]
async fn a_start_in_another_pid_namespace_removes_a_crashed_hosts_folders_and_never_a_running_ones() {
    if !pid_namespaces_here() {
        return;
    }
    let tmp = tempfile::tempdir().expect("the daemons' temporary folder");
    let running = Env::new("childnsrun");
    let kept = daemon_with_a_child(&running, tmp.path(), false).await;
    let crashed = Env::new("childnscrash");
    let left = daemon_with_a_child(&crashed, tmp.path(), false).await;
    kill_the_guard(&crashed).await;
    let taken = kill_the_repl_host(&crashed);

    let sweeper = Env::new("childnssweep");
    let launcher = in_own_pid_namespace(sweeper.daemon_project_root.parent().expect("the env's folder"), taken);
    let tmp_var = tmp.path().to_string_lossy();
    sweeper.spawn_sotd_at(&launcher, &[("TMPDIR", &*tmp_var), ("RUST_LOG", "info")]);
    let log = sweeper.state_root.join("sot").join("sotd.log");
    poll_until(
        || async { std::fs::read_to_string(&log).ok()?.contains("temporary folders of ended daemons removed").then_some(()) },
        BOUND,
        "the sweeping daemon's start to remove what it removes",
    )
    .await;
    let mut launched = sweeper.take_daemon().expect("the launched unshare");
    let pids = namespace_pids(launched.id());
    let after = (present(tmp.path(), &kept), present(tmp.path(), &left));
    println!("child-folders: the running daemon's {kept:?} and the crashed daemon's {left:?} (pid {taken}); after a start in a pid namespace holding pids {pids:?}, present: {after:?}");
    launched.kill().expect("SIGKILL to the launched unshare");
    sot_platform::test_isolated::wait_within(&mut launched, BOUND);
    assert!(pids.contains(&taken), "premise: pid {taken} runs in the sweeping daemon's pid namespace: {pids:?}");
    assert_eq!(after, (kept.clone(), Vec::new()), "a running host's child folders stay and a crashed one's go");
    running.kill_daemon_bounded().await;
    support::end_repl_hosts(&running.state_root).expect("the running REPL host's end");
    assert_eq!(present(tmp.path(), &kept), Vec::<String>::new(), "and the running host's go at its end");
}
