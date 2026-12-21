#![cfg(target_os = "linux")]
//! The shared support's own answers: the capsule and REPL host listings include what is the test's own and exclude the
//! rest, a read that fails is never read as absence, a kill never signals a process whose identity changed after its
//! pidfd opened, and the command it gives a daemon names the Julia binary the runner found and the ports of its own for
//! the preview servers.

#[allow(dead_code, reason = "the shared fixture serves more suites than this one uses")]
mod support;

/// The command the support gives a daemon hands it the Julia binary `julia_binary` names, as `SOT_JULIA_BIN`, and no
/// `SOT_JULIA_BIN` when none is found.
#[test]
fn a_daemon_is_handed_the_julia_binary_the_runner_found() {
    let given = support::sotd_command()
        .get_envs()
        .find(|(name, _)| *name == "SOT_JULIA_BIN")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    assert_eq!(given, support::julia_binary());
}

/// The command the support gives a daemon removes the runner's `CLAUDE_CONFIG_DIR`, so a daemon a Claude session's test
/// starts never hands that account's folder to a row of the default account (a production daemon has none).
#[test]
fn a_daemon_is_handed_no_claude_config_dir_of_the_runner() {
    let removed = support::sotd_command()
        .get_envs()
        .any(|(name, value)| name == "CLAUDE_CONFIG_DIR" && value.is_none());
    assert!(removed, "the daemon's command keeps the runner's CLAUDE_CONFIG_DIR");
}

/// The command the support gives a daemon asks for ephemeral preview ports, so a test's daemon never retries the two
/// preferred ports for about 6 s where other daemons hold them (a test of those ports sets its own).
#[test]
fn a_daemon_is_handed_ports_of_its_own_for_the_preview_servers() {
    let cmd = support::sotd_command();
    for knob in ["SOT_DOCS_PORT", "SOT_VIDEO_PORT"] {
        let given = cmd.get_envs().find(|(name, _)| *name == knob).and_then(|(_, value)| value);
        assert_eq!(given, Some(std::ffi::OsStr::new("0")), "{knob} is not 0 in the daemon's command");
    }
}

/// A `/proc` the test writes: each pid's command line, or the error reading it gives.
struct FakeProc {
    entries: Vec<(u32, std::io::Result<Vec<u8>>)>,
    list_error: bool,
}

impl FakeProc {
    fn of(entries: Vec<(u32, std::io::Result<Vec<u8>>)>) -> Self {
        Self { entries, list_error: false }
    }
}

impl support::ProcFs for FakeProc {
    fn pids(&self) -> std::io::Result<Vec<u32>> {
        if self.list_error {
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        }
        Ok(self.entries.iter().map(|(pid, _)| *pid).collect())
    }

    fn cmdline(&self, pid: u32) -> std::io::Result<Vec<u8>> {
        match &self.entries.iter().find(|(p, _)| *p == pid).expect("a listed pid").1 {
            Ok(bytes) => Ok(bytes.clone()),
            Err(error) => Err(match error.raw_os_error() {
                Some(code) => std::io::Error::from_raw_os_error(code),
                None => std::io::Error::from(error.kind()),
            }),
        }
    }
}

fn argv(parts: &[&str]) -> std::io::Result<Vec<u8>> {
    Ok(parts.join("\0").into_bytes())
}

const EXE: &str = "/scratch/target/debug/sot-capsule";
const ROOT: &str = "/tmp/sotcw-abc/state";

fn select(fs: &FakeProc) -> Result<Vec<(bool, u32)>, String> {
    support::select_capsule_procs(fs, std::path::Path::new(EXE), std::path::Path::new(ROOT))
}

/// The listing includes a capsule of this build over the root (by the exe's path or its file name, supervisors first)
/// and excludes another program, another root, a root that only shares a prefix, and a process with no command line.
#[test]
fn the_capsule_listing_includes_its_own_and_excludes_the_rest() {
    let fs = FakeProc::of(vec![
        (10, argv(&[EXE, "run", "/tmp/sotcw-abc/state/sot/workspaces/a"])),
        (11, argv(&["sot-capsule", "supervise", "/tmp/sotcw-abc/state/sot/workspaces/a"])),
        (12, argv(&["/usr/bin/tail", "-f", ROOT])),
        (13, argv(&[EXE, "supervise", "/tmp/sotcw-other/state/sot/workspaces/a"])),
        (14, argv(&[EXE, "supervise", "/tmp/sotcw-abc/state-two/sot/workspaces/a"])),
        (15, Ok(Vec::new())),
        (16, argv(&["/elsewhere/sot-capsule", "supervise", "/tmp/sotcw-abc/state/x"])),
    ]);
    assert_eq!(select(&fs), Ok(vec![(false, 11), (true, 10)]));
}

/// The REPL host listing includes a host over the root, by any program path, wherever its `--dir` stands, and excludes
/// another subcommand, another root, a root that only shares a prefix, and a process with no command line.
#[test]
fn the_repl_host_listing_includes_its_own_and_excludes_the_rest() {
    let dir = "/tmp/sotcw-abc/state/sot/workspaces/ws-a/repl";
    let fs = FakeProc::of(vec![
        (20, argv(&["/scratch/target/debug/sotd", "repl-host", "--dir", dir, "--survives", "0"])),
        (21, argv(&["sotd", "repl-host", "--claim-fd", "3", "--dir", dir])),
        (22, argv(&["/scratch/target/debug/sotd", "--project-root", dir])),
        (23, argv(&["sotd", "repl-host", "--dir", "/tmp/sotcw-other/state/sot/workspaces/ws-a/repl"])),
        (24, argv(&["sotd", "repl-host", "--dir", "/tmp/sotcw-abc/state-two/sot/workspaces/ws-a/repl"])),
        (25, Ok(Vec::new())),
        (26, argv(&["sotd", "repl-host", "--workspace", dir])),
    ]);
    assert_eq!(support::select_repl_hosts(&fs, std::path::Path::new(ROOT)), Ok(vec![20, 21]));
}

/// A process that ended between the listing and the read is absent; any other failed read, or a failed listing, is an
/// error that names the failure, never "no capsule".
#[test]
fn a_failed_observation_is_an_error_and_a_vanished_process_is_absence() {
    let gone = FakeProc::of(vec![
        (1, Err(std::io::Error::from(std::io::ErrorKind::NotFound))),
        (2, Err(std::io::Error::from_raw_os_error(libc::ESRCH))),
        (3, argv(&[EXE, "supervise", "/tmp/sotcw-abc/state/x"])),
    ]);
    assert_eq!(select(&gone), Ok(vec![(false, 3)]));

    let denied = FakeProc::of(vec![(4, Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)))]);
    let error = select(&denied).expect_err("a read that failed for permission read as absence");
    assert!(error.contains("/proc/4/cmdline"), "{error}");

    let mut unlisted = FakeProc::of(Vec::new());
    unlisted.list_error = true;
    assert!(select(&unlisted).expect_err("a failed listing read as no capsule").contains("list /proc"));
}

/// A kill signals a process only when its command line, read after its pidfd is open, still names a capsule over the
/// root: a pid whose identity changed is left alone; one that matches is ended.
#[test]
fn a_kill_signals_only_a_process_that_still_names_the_capsule() {
    let mut child = std::process::Command::new("sleep").arg("60").spawn().expect("spawn sleep");
    let pid = child.id();
    let (exe, root) = (std::path::Path::new(EXE), std::path::Path::new(ROOT));

    let reused = FakeProc::of(vec![(pid, argv(&["/usr/bin/sleep", "60"]))]);
    support::kill_verified(&reused, &[pid], exe, root).expect("a pid that is not ours is left alone");
    assert!(child.try_wait().expect("try_wait").is_none(), "a process that is not a capsule was killed");

    let ours = FakeProc::of(vec![(pid, argv(&[EXE, "supervise", "/tmp/sotcw-abc/state/x"]))]);
    support::kill_verified(&ours, &[pid], exe, root).expect("kill the matching process");
    assert!(child.wait().expect("wait").code().is_none(), "the matching process must end by signal");
}

/// `sh` looping until its first TERM, which ends it in at most a second (its sleep is a child that ends alone), with
/// `args` after its script, returned once it has written its first line. `spawn` returns while the child's exec is
/// still under way, and until the exec is over `/proc` shows the child's command line empty or as this process's own;
/// the shell writes only once its exec is over, so its command line is then the one given here.
fn looping_sh(args: &[&std::ffi::OsStr]) -> std::process::Child {
    use std::io::Read;
    let mut child = std::process::Command::new("sh")
        .args(["-c", "echo ready; while :; do sleep 1; done"])
        .args(args)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn sh");
    let mut line = [0u8; 6];
    // Bounded by the shell: its first command writes the line, and its end closes the pipe.
    let read = child.stdout.take().expect("the shell's stdout").read_exact(&mut line);
    if read.is_err() || line != *b"ready\n" {
        let _ = child.kill();
        let _ = child.wait();
        panic!("the shell did not write its first line: {read:?}, {:?}", String::from_utf8_lossy(&line));
    }
    child
}

/// A process that holds a command line as a daemon's, as a test's stand-in: it names `--project-root <root>`.
fn stand_in_daemon(root: &std::ffi::OsStr) -> std::process::Child {
    looping_sh(&[std::ffi::OsStr::new("sotd"), std::ffi::OsStr::new("--project-root"), root])
}

/// The reaper ends a daemon only while its command line, read after its pidfd opened, names exactly this `Env`'s
/// project root after `--project-root`: an unrelated process, one that names another root and one that names this root
/// plus a suffix survive; one that names this root is ended.
#[test]
fn the_reaper_ends_only_a_process_that_names_this_envs_project_root() {
    let root = std::path::Path::new("/tmp/sotcw-reaper-check/daemon-project");
    let mut unrelated = std::process::Command::new("sleep").arg("60").spawn().expect("spawn sleep");
    let mut other = stand_in_daemon(std::ffi::OsStr::new("/tmp/sotcw-reaper-other/daemon-project"));
    let mut longer = stand_in_daemon(std::ffi::OsStr::new("/tmp/sotcw-reaper-check/daemon-projectx"));
    let mut ours = stand_in_daemon(root.as_os_str());

    let ended = [unrelated.id(), other.id(), longer.id(), ours.id()].map(|pid| support::end_daemon_of(pid, root));
    // Bounded: a matching process the reaper leaves alive fails the test with the reaper's answers, never hangs it.
    let ours_status = sot_platform::test_isolated::wait_until(&mut ours, std::time::Instant::now() + support::BOUND);
    let survived = [&mut unrelated, &mut other, &mut longer].map(|child| child.try_wait().expect("try_wait").is_none());
    for child in [&mut unrelated, &mut other, &mut longer] {
        let _ = child.kill();
        let _ = child.wait();
    }
    assert_eq!(ended, [Ok(()), Ok(()), Ok(()), Ok(())]);
    assert_eq!(survived, [true; 3], "a process that is not this env's daemon was signaled");
    let ours_status = ours_status
        .unwrap_or_else(|error| panic!("the reaper answered {ended:?} and left the matching process alive: {error}"));
    assert!(ours_status.code().is_none(), "the matching process must end by signal: {ours_status}");
}

/// While a process still names the folders the reaper keeps them, with an account of what is left in the first; with
/// none it removes them.
#[test]
fn the_reaper_keeps_the_folders_while_a_process_names_one() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let (kept, gone) = (dir.path().join("kept"), dir.path().join("gone"));
    std::fs::create_dir_all(&kept).expect("mkdir");
    std::fs::create_dir_all(&gone).expect("mkdir");
    let mut holder = looping_sh(&[std::ffi::OsStr::new("holder"), kept.as_os_str()]);

    support::finish(&support::Told::of_folders(vec![kept.clone(), gone.clone()]));
    let account = std::fs::read_to_string(kept.join("sot-test-reaper.txt")).unwrap_or_default();
    let (kept_exists, gone_exists) = (kept.exists(), gone.exists());
    let _ = holder.kill();
    let _ = holder.wait();

    assert!(kept_exists && account.contains(&holder.id().to_string()), "folders kept with an account: {account:?}");
    assert!(gone_exists, "the reaper removes nothing while a process names a folder");

    support::finish(&support::Told::of_folders(vec![kept.clone(), gone.clone()]));
    assert!(!kept.exists() && !gone.exists(), "folders no process names are removed");
}
