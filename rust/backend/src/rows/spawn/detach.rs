//! Launching a row's `sot-capsule supervise` detached: start-mode flags, the sibling check and the spawn per OS.

use crate::agents::env::{capsule_supervisor_env, NESTING_ENV_VARS_TO_SCRUB};
use crate::rows::gate::StartPermit;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use sot_capsule::supervisor::StartMode;
#[cfg(target_os = "linux")]
use std::time::Duration;
#[cfg(windows)]
use tokio::process::{Child, Command};

/// A supervisor this daemon launched: the process it waits on for the watchdog. On Unix it is forked by the durable
/// parent (`durable`), which reports its exit; on Windows the daemon creates it and holds the handle.
pub(crate) enum SupervisorChild {
    #[cfg(windows)]
    Direct(Child),
    #[cfg(unix)]
    Durable(super::durable::DurableChild),
}

impl SupervisorChild {
    /// The supervisor's exit code once it ends (`None` when a signal ended it).
    pub(crate) async fn wait(self) -> std::io::Result<Option<i32>> {
        match self {
            #[cfg(windows)]
            SupervisorChild::Direct(mut child) => child.wait().await.map(|status| status.code()),
            #[cfg(unix)]
            SupervisorChild::Durable(child) => child.wait().await,
        }
    }
}

/// What a launch came to.
pub(crate) enum Spawn {
    /// The supervisor is running, and its claim on the row's fence is carried to its first act.
    Started(SupervisorChild),
    /// The row's authority fence is held, by a live authority or by another birth's claim: nothing was started.
    #[cfg_attr(
        windows,
        allow(
            dead_code,
            reason = "Windows creates the supervisor directly: a held fence is the supervisor's own exit 70"
        )
    )]
    Contended,
}

/// The argument that stands before a conversation's id: `--resume` for Claude Code and `ccx`, `resume` for the native
/// Codex a Windows row runs.
pub(crate) fn is_resume(arg: &str) -> bool {
    matches!(arg, "--resume" | "resume")
}

/// `sot-capsule supervise`'s `--first-run-only` pairs for `agent_argv`: the conversation a launch resumes by id (a
/// reauth's, or the one a killed agent was in, `agents::argv`) is first-run-only, so that leg alone resumes it and every
/// leg after it starts fresh. Any other argv gets none.
pub fn first_run_only(agent_argv: &[String]) -> Vec<String> {
    agent_argv
        .windows(2)
        .find(|pair| is_resume(&pair[0]))
        .map(|pair| vec!["--first-run-only".into(), pair[0].clone(), "--first-run-only".into(), pair[1].clone()])
        .unwrap_or_default()
}

/// `sot-capsule supervise`'s own start-mode flag.
pub fn mode_flag(mode: StartMode) -> &'static str {
    match mode {
        StartMode::Start => "--start",
        StartMode::Resume => "--resume",
    }
}

/// The `sot-capsule` file name next to the daemon's own executable, read
/// by the startup check right below and by every launch
/// ([`sot_capsule_exe`]). `not(windows)`, not `target_os = "linux"`: the
/// extensionless name is a Unix fact, not a Linux one, and the release
/// archive stages it next to `sotd` on the macOS leg exactly as it does
/// on the Linux one.
#[cfg(windows)]
const CAPSULE_SIBLING_NAME: &str = "sot-capsule.exe";
#[cfg(not(windows))]
const CAPSULE_SIBLING_NAME: &str = "sot-capsule";

/// Whether the `sot-capsule` sibling binary exists next to `daemon_exe`
/// and (on Unix) is executable — ADR 0043 decision 22's sibling-binary
/// contract, checked once at daemon startup (`main.rs`, right after arg
/// parsing, before the socket is bound). `false` here after an in-place
/// upgrade means a pre-0.6 `sot-apply` swapped only `sot`/`sotd` and left
/// the newer `sot-capsule` unstaged (finding 1, v0.6.5 macOS field
/// report): every capsule row then blinks "supervisor lane not
/// answering" forever while the journal claims a start that produced no
/// process. Pure path/metadata check, no `current_exe()` call, so it is
/// unit-testable against a plain temp directory.
pub fn capsule_sibling_present(daemon_exe: &Path) -> bool {
    runnable_file(&daemon_exe.with_file_name(CAPSULE_SIBLING_NAME))
}

/// Whether `path` is a file this process could run: a file, and executable on Unix.
pub(crate) fn runnable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// `DETACHED_PROCESS` (Win32): the child gets no console of its own —
/// right for a background authority that is never an interactive
/// console session.
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;
/// `CREATE_NEW_PROCESS_GROUP`: the supervisor becomes its own process
/// group, so a Ctrl+C delivered to the daemon's own console (if any)
/// never propagates to a process the daemon just detached from itself.
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
/// `CREATE_BREAKAWAY_FROM_JOB`: per MSDN, ignored when the calling
/// process is not itself in a job — so there is nothing to probe
/// first for the common case. When the daemon IS in a job whose limit
/// flags lack `JOB_OBJECT_LIMIT_BREAKAWAY_OK`, `CreateProcess` fails
/// `ERROR_ACCESS_DENIED` rather than silently dropping the flag —
/// the signal [`spawn_detached`] retries on, without this flag,
/// rather than refusing the launch: a contained daemon (CI; a
/// terminal that is itself inside a job) is a context the daemon
/// cannot change, only report (ADR 0043 decision 32, revised —
/// survival is the launcher's to grant, never the daemon's to refuse
/// over). Linux's own escape is not a job flag but a transient user
/// scope (`systemd-run --user --scope`) — see the Linux twin of
/// [`spawn_detached`] below for that platform's attempt-then-contained
/// shape.
#[cfg(windows)]
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
/// Win32 `ERROR_ACCESS_DENIED` — what a denied breakaway attempt
/// reports on `CreateProcess`; [`spawn_detached`]'s own retry signal.
#[cfg(windows)]
const ERROR_ACCESS_DENIED: i32 = 5;

/// The `sot-capsule` binary path: [`CAPSULE_SIBLING_NAME`] next to the
/// daemon's own executable (`current_exe().parent()`), which is where the
/// install layout puts it (ADR 0042 L1a).
pub fn sot_capsule_exe() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or_else(|| {
        std::io::Error::new(ErrorKind::NotFound, "daemon executable has no parent directory")
    })?;
    Ok(dir.join(CAPSULE_SIBLING_NAME))
}

/// ADR 0043 decision 25: the supervisor's stderr is the daemon's OWN
/// log — a FRESH `O_APPEND` open onto it per spawn (the daemon need
/// not share its handle; `main.rs`'s `open_private_log_file` already
/// creates the file in append mode, untouched here), so an inherited
/// descriptor keeps its original inode across a daemon restart or an
/// `XDG_STATE_HOME` change — a long-lived supervisor keeps writing to
/// the log it was born with. When the daemon has no log file at all
/// (or this open fails for any other reason), the supervisor inherits
/// the daemon's OWN stderr instead — a daemon run by hand in a
/// terminal shows the supervisor's lines there. Called fresh from
/// INSIDE the launch below (never hoisted out), so the descriptor is
/// opened right alongside the rest of the command's own stdio wiring.
pub(crate) fn supervisor_stderr() -> Stdio {
    supervisor_stderr_file()
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::inherit())
}

/// The daemon's log, opened fresh for append (see [`supervisor_stderr`]).
pub(crate) fn supervisor_stderr_file() -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .append(true)
        .open(sot_platform::host::state_dir::daemon_state_dir().join("sotd.log"))
}

/// [`supervisor_stderr`] for a `std` command: the durable parent's own standard error.
#[cfg(unix)]
pub(crate) fn supervisor_stderr_std() -> Stdio {
    supervisor_stderr()
}

/// Launch `sot-capsule supervise <state_dir> <--start|--resume>
/// [--first-run-only <tok>]... -- <agent argv>` DETACHED, so the supervisor authority survives the
/// daemon's own exit — the daemon must not be its kill domain (ADR
/// 0042 L1a). On Unix the durable parent forks it after claiming the
/// row's authority fence (`durable`, ADR 0043 decision 37): a claimed
/// fence is [`Spawn::Contended`] and nothing is started. On Linux
/// [`spawn_detached`]'s own escape attempt decides `scoped`, `line`'s
/// parameter — whether the command line starts with
/// `systemd-run --user --scope … --` (the escape) or with
/// `<sot-capsule>` directly (bare) — so the shared tail (`supervise`,
/// `state_dir`, mode, [`first_run_only`]'s pairs, argv)
/// is written ONCE regardless of which head it lands on. `scoped` is
/// always `false` on Windows (no scope concept there). A supervisor
/// launched outside a scope is known by its own cgroup, which is not a
/// `sot-row-*.scope`; no flag says so. The nesting env vars
/// are scrubbed, and a row created with a handle has it in its pinned
/// self file before the leg starts (`self_file::pin_row`).
///
/// ADR 0043 decision 23: [`super::qualified_state_root`] runs BEFORE
/// the build — this is the ONE mechanism every capsule launch shares
/// (create, attach start-on-attach, boot resume, the watchdog's own
/// restart), so each of those paths refuses an
/// unqualified root exactly here rather than needing its own copy of
/// the check. `state_dir` (a subdirectory of the qualified root) is
/// deliberately NOT what gets checked — the root itself is, via a
/// fresh resolution matching `rows/ops/create.rs`'s own earlier check for a
/// `workspace.create` (both resolve the SAME env-derived root, so they
/// agree by construction, not by sharing a value across the wire).
///
/// A second refusal right after it: [`super::state_root_inside_project`]
/// against `cwd` (every caller passes its `project_root` here) —
/// unlike the root check above this one DOES need `state_dir`, since
/// nesting is a property of THIS row, not of the machine.
///
/// A third step before anything starts: a row a 0.6 release left is retired
/// ([`super::retire_06`]), or the launch fails and nothing starts. The caller
/// holds the row's guard.
pub(crate) fn spawn_detached_supervisor(
    _permit: &StartPermit,
    sot_capsule_exe: &Path,
    state_dir: &Path,
    mode: StartMode,
    agent_argv: &[String],
    cwd: &Path,
    agent_name: &str,
    workspace_id: &str,
    slug: &str,
    agent_kind: &str,
    account: &str,
) -> std::io::Result<Spawn> {
    super::qualified_state_root(Some(state_dir)).map_err(|msg| std::io::Error::new(ErrorKind::Unsupported, msg))?;
    if super::state_root_inside_project(state_dir, cwd) {
        return Err(std::io::Error::new(
            ErrorKind::Unsupported,
            format!(
                "state directory {state_dir:?} lies inside the project root {cwd:?}: this \
                 workspace's own file watcher would hold directory handles under it, and on \
                 Windows an open handle blocks the renames capsule publication depends on \
                 (point this machine's state root, {}, outside the project tree)",
                super::STATE_ROOT_HINT
            ),
        ));
    }
    super::retire_06::retire_06(state_dir)
        .map_err(|e| std::io::Error::other(format!("retiring the 0.6 row: {e}")))?;
    let account_env_extra = crate::agents::env::account_spawn_env(agent_kind, account, cwd, workspace_id)?;
    let supervisor_env = capsule_supervisor_env(workspace_id, slug, cwd, agent_kind, state_dir);
    // A row created with a handle keeps it: its pinned self file names it before the session first joins. A file that
    // cannot be written fails the start, as the session would otherwise join under another handle.
    if let Some((_, self_file)) = crate::agents::env::row_self_file(workspace_id) {
        crate::comm::identity::self_file::pin_row(Path::new(&self_file), agent_name, cwd).map_err(std::io::Error::other)?;
    }
    // The command line: the scope head when a scope is granted, then `sot-capsule supervise <state_dir> <mode> ...`.
    let line = |scoped: bool| -> Line {
        let mut args: Vec<std::ffi::OsString> = Vec::new();
        let program = if scoped {
            args.extend(
                ["--user", "--scope", "--quiet", "--collect", "--description"].map(Into::into),
            );
            args.push(format!("sot-capsule {workspace_id}").into());
            // A4b: the unit name is the row's scope record.
            #[cfg(target_os = "linux")]
            args.extend([
                "--unit".into(),
                super::row_scope::unit_name(state_dir).into(),
            ]);
            args.extend(["--".into(), sot_capsule_exe.into()]);
            systemd_run_path().unwrap_or_else(|| PathBuf::from("systemd-run"))
        } else {
            sot_capsule_exe.to_path_buf()
        };
        args.extend(["supervise".into(), state_dir.into(), mode_flag(mode).into()]);
        let inject_at = args.len();
        args.extend(first_run_only(agent_argv).into_iter().map(std::ffi::OsString::from));
        args.push("--".into());
        #[cfg(unix)]
        args.extend(clear_and_exec(state_dir, agent_kind));
        args.extend(agent_argv.iter().map(std::ffi::OsString::from));
        Line {
            program,
            args,
            inject_at,
        }
    };
    // The environment: the daemon's own, minus the nesting variables, plus the row's.
    let env = || leg_env(std::env::vars_os().collect(), &supervisor_env, &account_env_extra);
    let spawn = spawn_detached(line, env, state_dir, cwd, workspace_id)?;
    // On Unix a contended launch started nothing and the live supervisor's leg keeps its marker; on Windows the launch always
    // reports a start (see `Spawn::Contended`).
    if matches!(spawn, Spawn::Started(_)) {
        if let Err(e) = crate::agents::selection::write_marker(state_dir, agent_kind, &supervisor_env, agent_argv) {
            tracing::warn!(workspace_id, error = %e, "the selection marker was not brought up to date");
        }
    }
    Ok(spawn)
}

/// What stands before the agent's argv on Unix: a shell the winning supervisor runs before each leg, a reset's included,
/// that execs the agent. A leg that starts a new conversation first removes the file that names the last one, so an agent
/// killed before it names its own never comes back in a conversation that ended; a resumed one keeps it. A Codex leg also
/// loses its selection marker, which only the ccx it hands the path to writes again (an older one does not). A bare shell
/// has no conversation and gets nothing.
#[cfg(unix)]
fn clear_and_exec(state_dir: &Path, agent_kind: &str) -> Vec<std::ffi::OsString> {
    let Some(name) = crate::agents::conversation::file(agent_kind) else {
        return Vec::new();
    };
    let codex = agent_kind == "codex";
    // `$0` is the file; the supervisor strips a `--resume` from every leg after the one it was given for.
    let script = format!(
        r#"case " $* " in *" --resume "*) ;; *) rm -f -- "$0" || exit ;; esac; {}"#,
        if codex { r#"m="$1"; shift; rm -f -- "$m" && exec "$@" --selection-marker "$m""# } else { r#"exec "$@""# }
    );
    let mut head = vec!["/bin/sh".into(), "-c".into(), script.into(), state_dir.join(name).into()];
    if codex {
        head.push(state_dir.join(crate::agents::selection::MARKER_NAME).into());
    }
    head
}

/// A leg's environment: the daemon's own with the nesting variables removed first, then the row's pairs, then the
/// account's, so a row's own pair is never stripped by the scrub and an account's `CLAUDE_CONFIG_DIR` wins.
fn leg_env(
    inherited: std::collections::BTreeMap<std::ffi::OsString, std::ffi::OsString>,
    row: &[(String, String)],
    account: &[(String, String)],
) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let mut env = inherited;
    // Windows Command treats keys as case insensitive. A differently cased inherited binding could
    // otherwise sort after the row's own and replace it when the map is passed to Command.
    #[cfg(windows)]
    env.retain(|key, _| {
        let name = key.to_string_lossy();
        !NESTING_ENV_VARS_TO_SCRUB.iter().any(|var| name.eq_ignore_ascii_case(var))
            && !row.iter().chain(account).any(|(var, _)| name.eq_ignore_ascii_case(var))
    });
    #[cfg(unix)]
    for var in NESTING_ENV_VARS_TO_SCRUB {
        env.remove(std::ffi::OsStr::new(var));
    }
    for (k, v) in row.iter().chain(account.iter()) {
        env.insert(k.into(), v.into());
    }
    env.into_iter().collect()
}

/// A supervisor's command line as plain data: the program, its arguments, and where in them the claim flags go.
struct Line {
    program: PathBuf,
    args: Vec<std::ffi::OsString>,
    #[cfg_attr(
        windows,
        allow(
            dead_code,
            reason = "only the Unix launch passes a claim to the supervisor"
        )
    )]
    inject_at: usize,
}

/// `systemd-run` found on the daemon's own `PATH`, as an absolute path (a launch execs by path, never by search).
#[cfg(unix)]
pub(crate) fn systemd_run_path() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join("systemd-run"))
        .find(|path| runnable_file(path))
}

#[cfg(not(unix))]
fn systemd_run_path() -> Option<PathBuf> {
    None
}

/// Decision 22's second fork: how a built `Command` is actually
/// detached from the daemon so the supervisor authority survives the
/// daemon's own exit.
///
/// Windows: attempts `CREATE_BREAKAWAY_FROM_JOB` alongside
/// `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP` —
/// `tokio::process::Command` re-exposes `.creation_flags()` natively
/// (no `std::os::windows::process::CommandExt` import needed, unlike
/// `std::process::Command`). A denied breakaway
/// (`ERROR_ACCESS_DENIED` — this daemon's own job forbids it: CI, or
/// a terminal that is itself inside a job) is not refused: the SAME
/// spawn is retried without the flag and logged once — the daemon
/// reports its containment, it never fabricates it as an error (ADR
/// 0043 decision 32, revised).
/// Any OTHER spawn error propagates unchanged. `scoped` has no
/// Windows meaning (no scope concept there) — `line` is always
/// called with `false`; `workspace_id` is the Linux twin's own
/// concern (its scoped `--description` string), unused here but
/// shared across the signature both platforms call through.
#[cfg(windows)]
fn spawn_detached(
    line: impl Fn(bool) -> Line,
    env: impl Fn() -> Vec<(std::ffi::OsString, std::ffi::OsString)>,
    state_dir: &Path,
    cwd: &Path,
    workspace_id: &str,
) -> std::io::Result<Spawn> {
    let _ = workspace_id;
    let build = || -> Command {
        let l = line(false);
        let mut cmd = Command::new(&l.program);
        cmd.args(&l.args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(supervisor_stderr())
            .env_clear();
        for (k, v) in env() {
            cmd.env(k, v);
        }
        cmd
    };
    let child = spawn_breaking_away(|_| build(), DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP, "capsule supervisor", state_dir)?;
    Ok(Spawn::Started(SupervisorChild::Direct(child)))
}

/// A process that outlives the daemon where its job allows it: `build(true)` started with `flags` and
/// `CREATE_BREAKAWAY_FROM_JOB`; when the job forbids breakaway (`ERROR_ACCESS_DENIED`), `build(false)` started with
/// `flags` alone, inside the job, logged once as `what`'s (ADR 0043 decision 32). Any other error is returned.
#[cfg(windows)]
fn spawn_breaking_away(build: impl Fn(bool) -> Command, flags: u32, what: &str, dir: &Path) -> std::io::Result<Child> {
    #[allow(clippy::disallowed_methods, reason = "a capsule supervisor and a REPL host outlive the daemon by design (ADR 0043, ADR 0046)")]
    let first = build(true).creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB).spawn();
    match first {
        Err(e) if e.raw_os_error() == Some(ERROR_ACCESS_DENIED) => {
            tracing::warn!(?dir, "{what}: this daemon's own job forbids breakaway; it is contained in it and will not outlive it (ADR 0043 decision 32)");
            #[allow(clippy::disallowed_methods, reason = "a capsule supervisor and a REPL host outlive the daemon by design (ADR 0043, ADR 0046)")]
            let degraded = build(false).creation_flags(flags).spawn();
            degraded
        }
        other => other,
    }
}

/// `CREATE_NO_WINDOW`: a console of the child's own with no window, which the console programs it starts share.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A REPL host's birth on Windows (`rows::workspace::repl_host_birth`): `program repl-host` with `args(survives)`, in
/// the REPL's folder `dir`, its input and output closed and its standard error the daemon's log, broken away from the
/// daemon's job where the job allows it (`args(true)`, else `args(false)` inside it), with a process group of its own
/// and a console of its own with no window, which its Julia shares, so the host's Ctrl+Break reaches the Julia
/// (containment's guarantee 7).
#[cfg(windows)]
pub(crate) fn spawn_repl_host(program: &Path, args: impl Fn(bool) -> Vec<std::ffi::OsString>, dir: &Path) -> std::io::Result<Child> {
    let build = |survives| {
        let mut cmd = Command::new(program);
        cmd.arg("repl-host").args(args(survives)).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(supervisor_stderr());
        cmd
    };
    spawn_breaking_away(build, CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP, "REPL host", dir)
}

/// Bounds a wedged user bus so a launch never hangs.
///
/// This constant and the three items after it ([`STDERR_DRAIN_BOUND`],
/// [`drain_stderr_bounded`], [`user_scope_available`]) are correctly
/// Linux-only and stay that way: every one of them exists to bound a
/// `systemd-run --user --scope` probe, and the thing they are
/// escaping -- a `KillMode=control-group` user service whose cgroup
/// reaps everything the daemon leaves behind -- has no Darwin
/// counterpart. launchd's own reaping is by PROCESS GROUP, and
/// the launcher's `setsid` in the shared launch below already leaves it;
/// so on macOS the bare detached spawn IS the normal-survival case
/// and there is nothing to probe, no degraded fallback to fall to,
/// and no bus to wedge. A macOS `spawn_detached` is therefore the
/// Linux one with the whole probe deleted, not a port of it -- which
/// is why these four have no `cfg(unix)` future and are left alone.
#[cfg(target_os = "linux")]
const USER_SCOPE_PROBE_BOUND: Duration = Duration::from_secs(5);

/// Bounds draining a probe child's stderr AFTER it has already
/// exited (Codex review, reproduced: extracted code took 7 s when a
/// wrapper exited but left stderr inherited by a still-running
/// GRANDCHILD — `read_to_string` blocks until EVERY holder of the
/// pipe's write end closes it, not just the immediate child whose own
/// exit [`USER_SCOPE_PROBE_BOUND`]'s loop already observed). A
/// separate bound from that one: the process-exit wait and the
/// stderr drain can each hang for their own, independent reason.
#[cfg(target_os = "linux")]
const STDERR_DRAIN_BOUND: Duration = Duration::from_secs(1);

/// Drains `pipe` to EOF or [`STDERR_DRAIN_BOUND`], whichever comes
/// first, by reading it on a throwaway thread and joining that with a
/// bounded `recv_timeout` — the only way to cap a blocking
/// `read_to_string` without relying on the pipe's own non-blocking
/// mode. Past the bound the read is simply abandoned (its thread
/// leaks, but harmlessly: nothing else waits on it, and the pipe's
/// own fd closes when the thread eventually finishes or the process
/// exits) — the caller gets whatever text arrived in time, which for
/// a probe's own diagnostic stderr is "none" in the timeout case,
/// never a hang.
#[cfg(target_os = "linux")]
fn drain_stderr_bounded(mut pipe: impl std::io::Read + Send + 'static, bound: Duration) -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = pipe.read_to_string(&mut buf);
        let _ = tx.send(buf);
    });
    rx.recv_timeout(bound).unwrap_or_default()
}

/// The escape [`spawn_detached`]'s Linux twin attempts before falling
/// back to a contained, degraded spawn (ADR 0043 decision 32): does a
/// reachable `systemd --user` manager grant a transient scope at all?
/// `systemd-run` fails before it ever execs the payload when it
/// cannot, indistinguishable from the payload's own instant death, so
/// this is a probe of the CAPABILITY (`/bin/true`), never a cache of
/// a past answer — a user manager can appear or vanish between
/// launches, and a launch is rare next to a whole supervisor's
/// lifetime. `Err`'s message is the probe's own stderr, verbatim
/// where there is any, drained under its own separate bound
/// ([`drain_stderr_bounded`]).
#[cfg(target_os = "linux")]
pub(crate) fn user_scope_available() -> std::io::Result<()> {
    let mut command = std::process::Command::new("systemd-run");
    command
        .args(["--user", "--scope", "--quiet", "--", "/bin/true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    // Contained like every process the daemon starts: the tree dies with the probe, and the leader is reaped only after that.
    let mut c = sot_containment::process().spawn_std(&mut command)?;
    let Some(status) = c.wait_within(USER_SCOPE_PROBE_BOUND)? else {
        return Err(std::io::Error::new(
            ErrorKind::TimedOut,
            format!("systemd-run --user --scope did not answer within {USER_SCOPE_PROBE_BOUND:?}"),
        ));
    };
    if status.success() {
        return Ok(());
    }
    let stderr = c
        .stderr
        .take()
        .map(|pipe| drain_stderr_bounded(pipe, STDERR_DRAIN_BOUND))
        .unwrap_or_default();
    let stderr = stderr.trim();
    Err(std::io::Error::other(if stderr.is_empty() {
        format!("systemd-run --user --scope exited {status} with no stderr")
    } else {
        stderr.to_string()
    }))
}

/// Linux: attempts the platform's escape from the daemon's own kill
/// domain — a transient user scope, probed once per launch by
/// [`user_scope_available`]. A granted probe launches `line(true)` — the `systemd-run … --scope` head in front of the same
/// supervisor command line; a denied probe launches `line(false)`, one warn line naming `workspace_id`, `state_dir` and the
/// denial (ADR 0043 decision 32). `systemd-run --scope` execs the
/// supervisor in place (verified on systemd 249), so the session set by
/// the launcher's `setsid` and the claim descriptors the durable parent
/// leaves open survive its exec into the supervisor unchanged, same as
/// the bare launch. A launch error after a GRANTED probe propagates here
/// unchanged — never a retry into the bare branch. A `setsid` that the
/// kernel refuses (a seccomp filter, most plausibly) is a failed launch
/// stage, reported, never a supervisor left in the daemon's session.
///
/// The macOS twin below is this body minus the probe; see its own
/// doc for why that platform needs no escape.
#[cfg(target_os = "linux")]
fn spawn_detached(
    line: impl Fn(bool) -> Line,
    env: impl Fn() -> Vec<(std::ffi::OsString, std::ffi::OsString)>,
    state_dir: &Path,
    cwd: &Path,
    workspace_id: &str,
) -> std::io::Result<Spawn> {
    let scoped = match user_scope_available() {
        Ok(()) if systemd_run_path().is_some() => {
            tracing::info!(
                workspace_id,
                "capsule supervisor: launching in a transient user scope (ADR 0043 decision 32)"
            );
            true
        }
        Ok(()) => false,
        Err(e) => {
            tracing::warn!(
                workspace_id,
                state_dir = ?state_dir,
                error = %e,
                "capsule supervisor: no transient user scope available; this supervisor \
                 shares the daemon's kill domain (ADR 0043 decision 32)"
            );
            false
        }
    };
    launch_through_durable_parent(
        line(scoped),
        env(),
        state_dir,
        cwd,
    )
}

/// Every platform `sotd` ships for. The gate this module carried until
/// the supervisor-epoch rule was never about what macOS can do:
/// `sot-capsule supervise` is built and shipped in the macOS release
/// archive, `sot_capsule::attach_client::supervisor_client` compiles there, the death watch
/// is a kqueue `NOTE_EXIT` knote and the parent-death lease works. The
/// single blocker was a daemon-side read of a FRESHLY SPAWNED
/// supervisor's identity, in the unit that supervisor would later report
/// over the wire — on macOS the kernel's `pidversion`, which this code
/// then read only out of an audit token (`mach_task_self()` for oneself,
/// a socket peer's `LOCAL_PEERTOKEN`), neither of which exists for a child
/// this daemon has only just forked.
///
/// The rule deleted the read rather than porting it: a supervisor's
/// identity is authored by the supervisor and learned over the lane, on
/// all three platforms. What this code did not read on macOS, no platform
/// now reads here — so there is nothing left here to gate. Linux lost only earliness,
/// provably: `challenge_unix::self_start_ticks` (what a supervisor
/// reports) is literally `process_start_ticks(std::process::id())`, the
/// same read the daemon used to perform on the same pid, asserted by
/// `rust/capsule/tests/supervisor/`'s own equality test.
///
/// What this module's macOS arm does NOT claim: that a capsule row
/// actually works on a Mac. Nothing here has ever run on one. It
/// compiles honestly and spawns honestly. What a
/// real Mac must settle: that a supervisor's reported `pidversion`
/// matches what this daemon's own `query_status` sees for it, that a
/// `setsid` capsule survives its spawning `sotd` under launchd, that a
/// row reaches `ready` with a real agent attached, and that a
/// bootstrap-failing capsule latches the row `terminal`.
/// macOS: the Linux twin's body minus the probe. There is no
/// transient-scope equivalent to attempt — `systemd-run --user
/// --scope` is a systemd mechanism, not a Unix one — and none is
/// needed: launchd reaps a stopped job by killing its
/// process group unless `AbandonProcessGroup` is set, and `setsid`
/// puts the supervisor in a brand-new session and process group
/// before the exec, already outside that domain. `line`'s `scoped`
/// argument is therefore always `false`, as it is on Windows.
/// `setsid`'s failure is a failed launch stage for exactly the reason
/// the Linux twin's is — see its own doc.
///
/// Unrun on a real Mac: that a `setsid` capsule survives its
/// spawning `sotd`'s exit under launchd is a claim only a Mac
/// settles. The Linux cgroup hazard has no macOS analogue, which is
/// why this arm is plausible, not why it is proven.
#[cfg(target_os = "macos")]
fn spawn_detached(
    line: impl Fn(bool) -> Line,
    env: impl Fn() -> Vec<(std::ffi::OsString, std::ffi::OsString)>,
    state_dir: &Path,
    cwd: &Path,
    _workspace_id: &str,
) -> std::io::Result<Spawn> {
    launch_through_durable_parent(line(false), env(), state_dir, cwd)
}

/// The Unix launch: the durable parent claims the row's fence, forks the supervisor into a session of its own (the
/// native launcher's `setsid`, which replaces the old pre-exec hook) and hands back the supervisor's exit. A held
/// fence is [`Spawn::Contended`], not an error.
#[cfg(unix)]
fn launch_through_durable_parent(
    line: Line,
    env: Vec<(std::ffi::OsString, std::ffi::OsString)>,
    state_dir: &Path,
    cwd: &Path,
) -> std::io::Result<Spawn> {
    let stderr = supervisor_stderr_file().or_else(|_| std::fs::File::open("/dev/null"))?;
    let spec = super::durable::Spec {
        state_dir: state_dir.to_path_buf(),
        program: line.program,
        args: line.args,
        inject_at: line.inject_at,
        env,
        cwd: cwd.to_path_buf(),
    };
    Ok(match super::durable::launch(spec, &stderr)? {
        super::durable::Launched::Child(child) => Spawn::Started(SupervisorChild::Durable(child)),
        super::durable::Launched::Contended => Spawn::Contended,
    })
}

#[cfg(test)]
#[path = "detach_capsule_sibling_present_tests.rs"]
mod capsule_sibling_present_tests;

#[cfg(test)]
#[path = "detach_start_mode_tests.rs"]
mod start_mode_tests;
