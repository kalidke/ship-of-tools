//! The isolated test environment: `Env`, its spawn helpers and its teardown.

use super::*;
#[cfg(target_os = "linux")]
use std::process::Command;

/// One isolated test environment. ADR 0042 L1a, Codex review finding 2:
/// the DAEMON's own `--project-root` (`daemon_project_root`) and the
/// workspace this test creates (`workspace_project_root`) are TWO
/// SEPARATE sibling directories — the daemon already registers its own
/// root as the default workspace at startup, so creating a second
/// workspace pointed at that SAME root trips the duplicate-root gate
/// (`code: "duplicate_root"`) before this test's own capsule logic is
/// ever exercised.
pub struct Env {
    pub _tmp: tempfile::TempDir,
    /// L1-unix LU4 (ADR 0043 decision 1): `SOT_RUNTIME_DIR` — the private
    /// dir every real supervisor/voyage socket on Linux lives under,
    /// named by hash rather than nested under `state_root`. A SEPARATE,
    /// SHORT-prefixed `tempdir_in("/tmp")` (never under `_tmp`, whose own
    /// prefix is not size-bounded): `sun_path` is 108 bytes including the
    /// NUL on Linux, so keeping this dir's own path short leaves headroom
    /// for the `supervisor-<h>.sock`/`voyage-<uuid>.sock` suffix. Unused
    /// on Windows (named pipes have no such path-length concern) but kept
    /// unconditional — one `Env` shape on both platforms.
    pub _runtime_tmp: tempfile::TempDir,
    /// LU5a: `Some` only for [`Env::new_with_state_root_on_tmpfs`] — a
    /// SEPARATE tempdir (under `/dev/shm`, never under `_tmp`) that
    /// `state_root` itself lives in for that constructor, kept alive here
    /// for this `Env`'s whole lifetime. `None` for the ordinary
    /// [`Env::new`], where `state_root` is just a subdirectory of `_tmp`.
    pub _state_root_tmp: Option<tempfile::TempDir>,
    pub daemon_project_root: PathBuf,
    pub workspace_project_root: PathBuf,
    pub state_root: PathBuf,
    pub config_root: PathBuf,
    /// [`comm_isolation_dirs`]'s own pair — every spawned daemon's `HOME`/
    /// `USERPROFILE`/`SOT_COMM_HOME` point here, never at the developer's
    /// real comm registry.
    pub home_root: PathBuf,
    pub comm_root: PathBuf,
    pub socket_path: PathBuf,
    /// This test's hold folder (platform's `test_hold`, guarantee 16): every daemon this `Env` starts gets it as
    /// `SOT_TEST_HOLDS`, and passes it to the supervisors it starts, so a test can hold either at a marked line.
    pub holds: sot_platform::test_hold::Holds,
    /// LU4 review round 2, F4: the currently-live `sotd` child, owned by
    /// `Env` itself (not a separate `KillGuard` local) so `Env`'s own
    /// `Drop` can kill it FIRST, before it ever sweeps this env's own
    /// legs or tears down its isolated tmux server — the exact ordering
    /// bug this replaces (`kill_any_lingering_leg` used to run BEFORE the
    /// daemon died, so its 1s crash-restart could spawn a fresh
    /// supervisor into an already-swept state dir). `RefCell`, not
    /// `Mutex`: every `#[tokio::test]` in this file runs on the default
    /// current-thread flavor, so `Env` is only ever touched by one task
    /// at a time — no real concurrent access to guard against, only the
    /// interior mutability `&self`-taking methods (`spawn_sotd`,
    /// `kill_daemon_bounded`) need. Re-armed on every `spawn_sotd`/
    /// `spawn_sotd_with_prepended_path` call (the daemon-restart tests
    /// spawn a second one after killing the first).
    daemon: RefCell<Option<Child>>,
    /// ADR 0043 decision 32 (lane L2), Codex BLOCKER 2: the scratch
    /// `systemd --user` unit [`Env::spawn_sotd_as_user_service`] started,
    /// if any — owned here (never merely returned to the caller) so
    /// `Drop` can stop it on EVERY exit path, a panic mid-test included,
    /// before it ever sweeps this env's own legs or lets
    /// `_tmp`/`_runtime_tmp` delete the directories that unit's daemon
    /// may still be reading from. `SOT_TEST_REQUIRE_USER_MANAGER=1`-only
    /// naming (`sot-test-<uuid>`) prevents a COLLISION between runs, not
    /// a LEAK from one — this field is what closes that second gap.
    /// Cleared by [`Env::forget_user_service`] once the test body itself
    /// has already stopped it (so `Drop` does not redundantly re-stop an
    /// already-gone unit — harmless either way, but quieter).
    pub user_service_unit: RefCell<Option<String>>,
    /// This env's reaper (`reaper.rs`): a process of its own that does what `Drop` does when this test's process ends
    /// without running it (killed by a timeout or a signal, or aborted). Declared last, so on an ordinary end its pipe
    /// closes after `Drop` and the folders above are done, and it finds nothing left.
    #[cfg(target_os = "linux")]
    reaper: Reaper,
}

impl Env {
    pub fn new(tag: &str) -> Self {
        Self::new_with_state_root_base(tag, None)
    }

    /// LU5a (ADR 0043 decision 23): the SAME environment, but `state_root`
    /// is minted under `/dev/shm` (tmpfs) instead of under the ordinary
    /// `_tmp` tempdir — for the daemon's own VOLATILE-type refusal test.
    /// Smallest-change shape: every other path (project roots, config
    /// root, runtime dir, socket) stays exactly what [`Env::new`] already
    /// gives them; only the one directory `qualified_state_root` actually
    /// judges moves.
    #[cfg(target_os = "linux")]
    pub fn new_with_state_root_on_tmpfs(tag: &str) -> Self {
        Self::new_with_state_root_base(tag, Some(Path::new("/dev/shm")))
    }

    /// Shared by [`Env::new`] (`state_root_base: None`, a subdirectory of
    /// `_tmp`) and [`Env::new_with_state_root_on_tmpfs`] (`Some(dir)`, a
    /// fresh tempdir directly under `dir`).
    fn new_with_state_root_base(tag: &str, state_root_base: Option<&Path>) -> Self {
        // `_tmp` (project/state/config) has no socket path deriving from
        // it directly — a real supervisor/voyage socket's own name is a
        // FIXED-LENGTH hash of the state dir path (`state_dir_hash`),
        // never that path itself nested under a socket directory — so
        // the temp dir (which honours `$TMPDIR`) is fine here on every
        // platform. It holds the state root, so it must be on a disk:
        // `durable_temp_dir` is the temp dir unless that is tmpfs.
        let tmp = tempfile::Builder::new()
            .prefix("sotcw-")
            .tempdir_in(sot_platform::test_scratch::durable_temp_dir())
            .expect("tempdir");
        // `runtime_tmp` (`SOT_RUNTIME_DIR`) is different: every real
        // supervisor/voyage socket AND this test's own wire socket
        // (`test_socket_path`) live directly under it, so ITS OWN path
        // length is exactly the `sun_path` budget (108 bytes including
        // the NUL, ADR 0043 decision 1's own concern) every one of those
        // names eats into. `std::env::temp_dir()` would honour an
        // ambient `$TMPDIR`, which can be arbitrarily long (the LU1b
        // lesson — every other suite in this crate uses a literal `/tmp`
        // on Unix for exactly this reason) — a literal `/tmp` here,
        // short prefix, matches them. Windows has no such bound (named
        // pipes aren't real filesystem paths), so `temp_dir()` stays fine
        // there.
        #[cfg(unix)]
        let runtime_base = PathBuf::from("/tmp");
        #[cfg(windows)]
        let runtime_base = std::env::temp_dir();
        let runtime_tmp = tempfile::Builder::new()
            .prefix("sotrt-")
            .tempdir_in(runtime_base)
            .expect("runtime tempdir");
        // `tempfile` creates directories respecting the process umask
        // (typically 0755, not 0700) — both `SOT_RUNTIME_DIR`'s own
        // `is_private_dir` check and the daemon's `--socket` parent-dir
        // check (`secure socket dir ... is group/other-accessible`)
        // require owner-only. Unix only: harmless to skip on Windows,
        // where neither check applies.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(runtime_tmp.path(), std::fs::Permissions::from_mode(0o700))
                .expect("chmod runtime tempdir to 0700");
        }
        // ADR 0043 decision 1 (propagation, not discovery): every direct
        // `sot_capsule::attach_client::supervisor_client::*`/`sot_capsule::supervisor::fence::*` call THIS
        // TEST PROCESS ITSELF makes (never through the daemon's own wire
        // protocol) must resolve the SAME `SOT_RUNTIME_DIR` the spawned
        // `sotd` was launched with (`spawn_sotd`'s own `.env(...)`) — a
        // process-env var set only on the CHILD is invisible here, so
        // this process's own env is set too. Safe under `SERIAL`: every
        // test acquires that lock before ever calling `Env::new`, so only
        // one `Env`'s runtime dir is ever "active" at a time.
        std::env::set_var("SOT_RUNTIME_DIR", runtime_tmp.path());
        let daemon_project_root = tmp.path().join("daemon-project");
        std::fs::create_dir_all(&daemon_project_root).expect("mkdir daemon_project_root");
        let workspace_project_root = tmp.path().join("workspace-project");
        std::fs::create_dir_all(&workspace_project_root).expect("mkdir workspace_project_root");
        // LU5a: `state_root_base` overrides where `state_root` itself
        // lives — `None` is the ordinary case (a subdirectory of `_tmp`,
        // on whatever filesystem the system temp dir happens to sit on);
        // `Some(base)` mints a fresh tempdir directly under `base`
        // instead (the tmpfs refusal test's own `/dev/shm`).
        let (state_root, state_root_tmp) = match state_root_base {
            None => {
                let p = tmp.path().join("state");
                std::fs::create_dir_all(&p).expect("mkdir state_root");
                (p, None)
            }
            Some(base) => {
                let d = tempfile::Builder::new()
                    .prefix("sotcw-state-")
                    .tempdir_in(base)
                    .unwrap_or_else(|e| panic!("tempdir under {base:?} (is it mounted?): {e}"));
                let p = d.path().to_path_buf();
                (p, Some(d))
            }
        };
        let config_root = tmp.path().join("config");
        std::fs::create_dir_all(&config_root).expect("mkdir config_root");
        let (home_root, comm_root) = comm_isolation_dirs(tmp.path());
        let socket_path = test_socket_path(runtime_tmp.path(), tag);
        let holds = sot_platform::test_hold::Holds::folder(&tmp.path().join("holds"));
        #[cfg(target_os = "linux")]
        let reaper = {
            let mut folders = vec![tmp.path(), runtime_tmp.path()];
            folders.extend(state_root_tmp.as_ref().map(tempfile::TempDir::path));
            Reaper::start(&folders, &state_root, &daemon_project_root)
        };
        Self {
            _tmp: tmp,
            _runtime_tmp: runtime_tmp,
            _state_root_tmp: state_root_tmp,
            daemon_project_root,
            workspace_project_root,
            state_root,
            config_root,
            home_root,
            comm_root,
            socket_path,
            holds,
            daemon: RefCell::new(None),
            user_service_unit: RefCell::new(None),
            #[cfg(target_os = "linux")]
            reaper,
        }
    }

    /// Track `child`, the daemon a spawn just launched, so `Drop` ends it, and tell the reaper. The one way a daemon
    /// enters `daemon`, so none is tracked that the reaper was not told; a suite that launches one through a command
    /// of its own calls it right after the spawn.
    pub fn hold_daemon(&self, child: Child) {
        #[cfg(target_os = "linux")]
        let pid = child.id();
        let previous = self.daemon.borrow_mut().replace(child);
        debug_assert!(previous.is_none(), "a daemon was spawned while a prior daemon was still tracked");
        #[cfg(target_os = "linux")]
        self.reap_daemon(pid);
    }

    /// The daemon `pid` launched on this env (the process the spawn returned: on Linux the daemon's guard), which the
    /// reaper ends when the test's process ends without `Drop`. For a suite that keeps the child itself, not in `daemon`.
    #[cfg(target_os = "linux")]
    pub fn reap_daemon(&self, pid: u32) {
        self.reaper.daemon(pid);
    }

    /// The tracked daemon, read only.
    #[allow(dead_code, reason = "only some suites read the tracked daemon")]
    pub fn daemon(&self) -> std::cell::Ref<'_, Option<Child>> {
        self.daemon.borrow()
    }

    /// The tracked daemon's exit status if it has ended; `None` while it runs or when none is tracked.
    #[allow(dead_code, reason = "only some suites wait on the tracked daemon")]
    pub fn daemon_try_wait(&self) -> Option<std::process::ExitStatus> {
        self.daemon.borrow_mut().as_mut().and_then(|daemon| daemon.try_wait().expect("try_wait the daemon"))
    }

    /// The tracked daemon, handed to the caller, who ends it. The reaper still names it, and ends it if it lives.
    #[allow(dead_code, reason = "only some suites end the tracked daemon themselves")]
    pub fn take_daemon(&self) -> Option<Child> {
        self.daemon.borrow_mut().take()
    }

    /// The bounded, deliberate daemon teardown every test in this file
    /// ends its own run with (Codex review finding 13's own "never an
    /// unbounded kill/wait" rule) — takes `Env`'s own tracked child (if
    /// any is still live; a no-op after an already-completed restart-and-
    /// kill sequence) and ends and reaps it via `end_daemon_bounded`. Leaves
    /// `Env`'s own `Drop` (F4) with nothing to do for its own daemon-kill
    /// step in the common, non-panicking case — exactly the relationship
    /// the old separate `KillGuard` had with its own `Drop`.
    pub async fn kill_daemon_bounded(&self) {
        let child = self.take_daemon();
        if let Some(child) = child {
            end_daemon_bounded(child).await;
            // On Linux the launched process is the daemon's lifetime guard and the daemon is its child: a guard
            // killed past `end_daemon`'s bound ends its daemon a moment after it is reaped, and until then the
            // daemon's socket still answers, so a restart that connected at once would reach the dying daemon.
            #[cfg(target_os = "linux")]
            poll_until(
                || {
                    let socket = self.socket_path.clone();
                    async move {
                        std::os::unix::net::UnixStream::connect(socket)
                            .is_err()
                            .then_some(())
                    }
                },
                BOUND,
                "the killed daemon's socket to stop answering",
            )
            .await;
        }
    }

    /// Spawn a real `sotd` rooted at this env's project/state/config —
    /// `sot_platform::host::state_dir::sot_state_dir()` reads `%LOCALAPPDATA%` on
    /// Windows / `$XDG_STATE_HOME` on Linux directly (no daemon CLI flag
    /// exists for it), and `rows/store/`'s own registry root reads
    /// `%XDG_CONFIG_HOME%`/`$XDG_CONFIG_HOME` on the respective platform —
    /// all overridden here so this process's capsule state and workspace
    /// registry both live under the SAME temp root a second `sotd` launch
    /// (the adoption leg of this test) can point at again. Every env var
    /// is set UNCONDITIONALLY (one shape, not a per-platform cfg split):
    /// the platform this daemon actually runs on only ever reads its own
    /// pair, so setting the other platform's var too is harmless.
    /// `SOT_SELF_HOST` is pinned so the per-host registry dir
    /// (`rows::store::declared_host`, which otherwise falls back to the
    /// real hostname) is a fixed, known name —
    /// `seed_default_capsule_toml` below has to compute the SAME path
    /// from the test side to pre-write a toml this daemon will read.
    /// `SOT_RUNTIME_DIR` (Linux only, ADR 0043 decision 1) pins every
    /// real supervisor/voyage socket this daemon (and the `sot-capsule`
    /// it spawns, which inherits this env var) binds under `_runtime_tmp`
    /// instead of falling back to host discovery
    /// (`$XDG_RUNTIME_DIR`/`/run/user/<uid>`, not always present or
    /// writable on a CI runner with no login session). `SOT_TMUX_SOCK`
    /// (F3) pins the default row's own tmux-session-ensure at boot to
    /// this env's own isolated server instead of the developer's real
    /// one. The spawned child is stored into `self.daemon`, not returned
    /// — `Env` owns it now so its own `Drop` can order the daemon kill
    /// ahead of the leg sweep and tmux teardown (F4).
    pub fn spawn_sotd(&self) {
        self.spawn_sotd_to(Stdio::null(), Stdio::null());
    }

    /// [`Env::spawn_sotd`] with the daemon's stdout and stderr given: files, to test a launcher's per-start log.
    #[allow(dead_code)] // only the stdout suite chooses them
    pub fn spawn_sotd_to(&self, stdout: Stdio, stderr: Stdio) {
        let child = sotd_command()
            .arg("--socket")
            .arg(&self.socket_path)
            .arg("--project-root")
            .arg(&self.daemon_project_root)
            .env("LOCALAPPDATA", &self.state_root)
            .env("XDG_STATE_HOME", &self.state_root)
            .env("XDG_CONFIG_HOME", &self.config_root)
            .env("SOT_SELF_HOST", TEST_STATE_HOST)
            .env("SOT_RUNTIME_DIR", self._runtime_tmp.path())
            .env("HOME", &self.home_root)
            .env("USERPROFILE", &self.home_root)
            .env("SOT_COMM_HOME", &self.comm_root)
            .env(self.holds.env().0, self.holds.env().1)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
            .expect("spawn sotd");
        self.hold_daemon(child);
    }

    /// The daemon's log of record for THIS env, per platform (`sot_platform::host::state_dir::daemon_state_dir().join("sotd.log")`): Windows joins
    /// `sot\state` onto its state root, everywhere else `sot` is the whole state folder.
    #[allow(dead_code)] // not every suite reads the daemon's log
    pub fn daemon_log(&self) -> PathBuf {
        let sot = self.state_root.join("sot");
        if cfg!(windows) { sot.join("state").join("sotd.log") } else { sot.join("sotd.log") }
    }

    /// The daemon log's length now: where a daemon about to start will begin writing (successors share one log).
    #[allow(dead_code)] // not every suite reads the daemon's log
    pub fn daemon_log_len(&self) -> u64 {
        std::fs::metadata(self.daemon_log()).map_or(0, |m| m.len())
    }

    /// What the daemon log holds past byte `from`.
    #[allow(dead_code)] // not every suite reads the daemon's log
    pub fn daemon_log_since(&self, from: u64) -> String {
        let bytes = std::fs::read(self.daemon_log()).unwrap_or_default();
        String::from_utf8_lossy(bytes.get(from as usize..).unwrap_or_default()).into_owned()
    }

    /// The daemon's own app-config dir for THIS env, per platform:
    /// Windows joins "config" onto its state root
    /// (`app_config_dir`'s own Windows arm: `sot_config_dir()`,
    /// i.e. `%LOCALAPPDATA%\sot\config`); everywhere else it is
    /// `$XDG_CONFIG_HOME/sot` directly, no "config" segment (that arm
    /// never joins "sot" onto the state root at all — a DIFFERENT root
    /// than `state_root`, which is why `config_root` is its own separate
    /// temp dir, not a subdirectory of `state_root`). Getting this
    /// arithmetic wrong silently seeds the pre-written toml at a path
    /// `rows::store::load_toml` never scans.
    #[cfg(windows)]
    pub fn app_config_dir(&self) -> PathBuf {
        self.state_root.join("sot").join("config")
    }
    /// macOS lane: `not(windows)`, mirroring the SHIPPED
    /// `rows::store::app_config_dir`, whose non-Windows arm is
    /// `sot_platform::host::state_dir::sot_config_dir()` (`$XDG_CONFIG_HOME`, else
    /// `$HOME/.config`) on every Unix, macOS included — so the Linux gate
    /// here was narrower than the behaviour it mirrors.
    #[cfg(not(windows))]
    pub fn app_config_dir(&self) -> PathBuf {
        self.config_root.join("sot")
    }

    /// Pre-write an ARBITRARY capsule row's own toml BEFORE `spawn_sotd`
    /// boots the daemon, with `runtime = "capsule"` and the given
    /// `agent` — the same registry path `rows::store::save`/`load_toml`
    /// use (`<app config dir>/workspaces-<SOT_SELF_HOST>/<slug>.toml`,
    /// [`Env::app_config_dir`]). Only `workspace_id`/`slug`/`project_root`
    /// are required for `load_toml` to treat this as canonical
    /// (`rows/store/`'s own doc); every other field the daemon needs
    /// defaults sensibly.
    ///
    /// Every value is written as the row store's writer writes it
    /// (`toml_basic`), so the daemon reads back the path given here.
    ///
    /// 2026-09-04 amendment: `scan_disk` (`rows/store/`, which loads
    /// this toml) runs BEFORE the daemon's own default-row seed logic
    /// and has no spawn side effect of its own (`scan_dir` only ever
    /// calls `reg.insert`) — so a NON-default slug pre-written this way
    /// registers as a plain, ordinary capsule workspace whose supervisor
    /// has NEVER been started by anything, the one precondition
    /// `workspace.create`'s own handler can never produce (it spawns
    /// synchronously as part of creation itself). This is what lets a
    /// test exercise `pty.open`'s start-on-attach (`ensure_started`) on
    /// an ordinary row instead of the default one.
    pub fn seed_capsule_toml(&self, workspace_id: &str, slug: &str, project_root: &Path, agent: &str) {
        let dir = self.app_config_dir().join(format!("workspaces-{TEST_STATE_HOST}"));
        std::fs::create_dir_all(&dir).expect("mkdir pre-seeded workspaces dir");
        let body = format!(
            "workspace_id  = {}\n\
             slug          = {}\n\
             project_root  = {}\n\
             runtime       = \"capsule\"\n\
             agent         = {}\n",
            toml_basic(workspace_id),
            toml_basic(slug),
            toml_basic(&project_root.to_string_lossy()),
            toml_basic(agent),
        );
        std::fs::write(dir.join(format!("{slug}.toml")), body)
            .expect("write pre-seeded capsule row toml");
    }

    /// [`seed_capsule_toml`] specialized to the DEFAULT row: slug
    /// computed the same way the daemon computes it (`--project-root`'s
    /// own basename run through `sot_topology::endpoint::slug`; no `--label` is
    /// ever passed in this file) so `rows/anchor.rs`'s own boot seed resolves
    /// THIS pre-written row as "the existing default" rather than
    /// minting a fresh one. Before the 2026-09-04 amendment this is what
    /// made a capsule default row runnable on a CI runner at all (the
    /// fresh-boot seed used to unconditionally pick `agent = "claude"`
    /// on Windows, and no `claude` binary exists on a CI runner); the
    /// fresh-boot seed is now `agent = "none"` on every host regardless
    /// (the default row's own inert-anchor default), so this helper
    /// today exists only for
    /// `capsule_row_with_an_unlaunchable_agent_reaches_terminal_and_is_destroyable`,
    /// which deliberately seeds a REAL (if unlaunchable) agent to
    /// reproduce a row that is NOT the inert anchor.
    pub fn seed_default_capsule_toml(&self, agent: &str) {
        let slug = sot_topology::endpoint::slug(
            self.daemon_project_root
                .file_name()
                .and_then(|n| n.to_str())
                .expect("daemon_project_root has a file name"),
        );
        self.seed_capsule_toml(
            "ws-preseeded-default",
            &slug,
            &self.daemon_project_root,
            agent,
        );
    }

    /// Linux only, used ONLY by
    /// `capsule_row_with_an_unlaunchable_agent_reaches_terminal_and_is_destroyable`:
    /// a directory containing a deliberately-broken, but genuinely
    /// resolvable+executable, `claude` script. A genuinely ABSENT
    /// `claude` does not reproduce that test's scenario the same way on
    /// Linux as it does on Windows — `agent_argv`'s own Linux resolution
    /// step (`resolve_claude`) would refuse at the DAEMON level instead,
    /// before `sot-capsule` ever gets a chance to spawn anything and run
    /// its own anti-flap/Terminal logic (see that test's own doc for the
    /// full reasoning). This script `exec`s a path that cannot possibly
    /// exist, so the shell itself fails and exits nonzero almost
    /// instantly, every single time it is spawned — exactly the
    /// "unstable leg" `sot-capsule supervise`'s own `FLAP_THRESHOLD`
    /// counts against.
    #[cfg(target_os = "linux")]
    pub fn seed_fake_unlaunchable_claude(&self) -> PathBuf {
        let dir = self._tmp.path().join("fakebin");
        std::fs::create_dir_all(&dir).expect("mkdir fakebin");
        let claude = dir.join("claude");
        sot_platform::test_exec::write_executable(
            &claude,
            b"#!/bin/sh\nexec /no/such/binary/sot-test-unlaunchable-claude\n",
        );
        dir
    }

    /// A fake `claude` that writes a line and exits nonzero, every time it runs: an agent that prints its error and
    /// ends within two seconds, which a supervisor does not report as `ready` for having written it.
    #[cfg(target_os = "linux")]
    pub fn seed_fake_writing_claude(&self) -> PathBuf {
        let dir = self._tmp.path().join("fakebin");
        std::fs::create_dir_all(&dir).expect("mkdir fakebin");
        let claude = dir.join("claude");
        sot_platform::test_exec::write_executable(&claude, b"#!/bin/sh\necho 'sot-test: this agent cannot run'\nexit 1\n");
        dir
    }

    /// A4b: a fake `claude` that starts a child in a NEW session
    /// (`setsid`), which the leg's `killpg` cannot reach, then stays up
    /// itself. Returns the fakebin dir and the pidfile the escapee's
    /// session leader writes its pid to. The 120 s lifetimes cap any leak.
    #[cfg(target_os = "linux")]
    pub fn seed_fake_claude_with_escapee(&self) -> (PathBuf, PathBuf) {
        // Before any row starts: an escapee on a host whose scope end the test cannot see would outlive the test.
        require_cgroup_v2_root();
        let dir = self._tmp.path().join("fakebin");
        std::fs::create_dir_all(&dir).expect("mkdir fakebin");
        let pidfile = self._tmp.path().join("escapee.pid");
        let claude = dir.join("claude");
        sot_platform::test_exec::write_executable(
            &claude,
            format!(
                "#!/bin/sh\nsetsid sh -c 'echo $$ > \"{}\"; sleep 120; :' </dev/null >/dev/null 2>&1 &\nexec sleep 120\n",
                pidfile.display()
            ),
        );
        (dir, pidfile)
    }

    /// [`Env::spawn_sotd`], but with `prepend_dir` inserted at the FRONT
    /// of the daemon's own `PATH` — Linux only, used ONLY alongside
    /// [`Env::seed_fake_unlaunchable_claude`] to guarantee its stub
    /// resolves FIRST (`resolve_claude`'s own search order), regardless
    /// of whether a REAL `claude` also happens to be reachable on this
    /// test-runner's own `PATH`/`$HOME` — a real dev box, unlike a bare
    /// CI runner, routinely has one, and a REAL `claude` actually
    /// launching here would reach `Ready`, never the anti-flap/Terminal
    /// path the test exercises.
    #[cfg(target_os = "linux")]
    pub fn spawn_sotd_with_prepended_path(&self, prepend_dir: &Path) {
        self.spawn_sotd_with_path_and_env(prepend_dir, &[]);
    }

    /// [`Env::spawn_sotd_with_prepended_path`], plus `extra` env vars.
    #[cfg(target_os = "linux")]
    pub fn spawn_sotd_with_path_and_env(&self, prepend_dir: &Path, extra: &[(&str, &str)]) {
        let mut path = std::ffi::OsString::from(prepend_dir);
        path.push(":");
        path.push(std::env::var_os("PATH").unwrap_or_default());
        let child = sotd_command()
            .arg("--socket")
            .arg(&self.socket_path)
            .arg("--project-root")
            .arg(&self.daemon_project_root)
            .env("LOCALAPPDATA", &self.state_root)
            .env("XDG_STATE_HOME", &self.state_root)
            .env("XDG_CONFIG_HOME", &self.config_root)
            .env("SOT_SELF_HOST", TEST_STATE_HOST)
            .env("SOT_RUNTIME_DIR", self._runtime_tmp.path())
            .env("HOME", &self.home_root)
            .env("USERPROFILE", &self.home_root)
            .env("SOT_COMM_HOME", &self.comm_root)
            .env(self.holds.env().0, self.holds.env().1)
            .env("PATH", path)
            .envs(extra.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn sotd");
        self.hold_daemon(child);
    }

    /// [`Env::spawn_sotd`], plus `extra` env vars — for a test-only knob
    /// (e.g. `SOT_TEST_SLOW_CAPSULE_ACTIVATION_MS`) that only one test
    /// needs, without adding a parameter to the shared `spawn_sotd`.
    /// Portable like `spawn_sotd` itself — must still compile on Windows.
    pub fn spawn_sotd_with_env(&self, extra: &[(&str, &str)]) {
        self.spawn_sotd_at(&sotd_program(), extra);
    }

    /// [`Env::spawn_sotd_with_env`] for the binary at `program`: a copy of the built `sotd`, or a link to one.
    pub fn spawn_sotd_at(&self, program: &Path, extra: &[(&str, &str)]) {
        let mut cmd = sotd_command_at(program);
        cmd.arg("--socket")
            .arg(&self.socket_path)
            .arg("--project-root")
            .arg(&self.daemon_project_root)
            .env("LOCALAPPDATA", &self.state_root)
            .env("XDG_STATE_HOME", &self.state_root)
            .env("XDG_CONFIG_HOME", &self.config_root)
            .env("SOT_SELF_HOST", TEST_STATE_HOST)
            .env("SOT_RUNTIME_DIR", self._runtime_tmp.path())
            .env("HOME", &self.home_root)
            .env("USERPROFILE", &self.home_root)
            .env("SOT_COMM_HOME", &self.comm_root)
            .env(self.holds.env().0, self.holds.env().1)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for (k, v) in extra {
            cmd.env(k, v);
        }
        let child = cmd.spawn().expect("spawn sotd");
        self.hold_daemon(child);
    }

    /// ADR 0043 decision 32 (lane L2), test 1's own precondition: launches
    /// THIS env's daemon as a REAL `systemd --user` service — never the
    /// live `sotd`, a uniquely-named scratch unit
    /// (`sot-test-<uuid>.service`) this test alone starts and stops
    /// (`stop_user_service`) — the one way to prove a capsule supervisor's
    /// transient user scope actually survives its OWN unit being stopped;
    /// [`Env::spawn_sotd`]'s plain `Command::spawn()` has no unit at all
    /// for that. Every env var [`Env::spawn_sotd`] sets is threaded
    /// through as `--setenv` (a `systemd-run --user` child does NOT
    /// inherit this test process's own env the way a plain `Command`
    /// child does), plus `PATH` and `HOME` so the daemon can still resolve
    /// `sot-capsule`'s own PATH-searched `systemd-run` probe and locate
    /// its own home. Does NOT populate `self.daemon` — the unit itself is
    /// the daemon's lifecycle handle now; `Drop`'s best-effort daemon kill
    /// and [`Env::kill_daemon_bounded`] both no-op for it. Tracked instead
    /// in [`Env::user_service_unit`] (Codex BLOCKER 2) so `Drop` stops the
    /// unit itself on every exit path, and the MainPID is read back and
    /// returned alongside the unit name so [`stop_user_service`] can
    /// confirm the actual daemon process — not merely `is-active`'s own
    /// text — has exited before the caller's sustained-survival window
    /// starts (Codex BLOCKER 1).
    #[cfg(target_os = "linux")]
    pub fn spawn_sotd_as_user_service(&self) -> (String, u32) {
        self.spawn_sotd_as_user_service_with(&[])
    }

    /// [`Env::spawn_sotd_as_user_service`] with `extra` in the unit's environment as well; an `SOT_JULIA_BIN` there is
    /// the daemon's Julia.
    #[cfg(target_os = "linux")]
    pub fn spawn_sotd_as_user_service_with(&self, extra: &[(&str, &str)]) -> (String, u32) {
        let unit = format!("sot-test-{}.service", uuid::Uuid::now_v7());
        let setenv = |k: &str, v: &std::ffi::OsStr| format!("--setenv={k}={}", v.to_string_lossy());
        let path = std::env::var_os("PATH").unwrap_or_default();
        let home = std::env::var_os("HOME").unwrap_or_default();
        let mut command = Command::new("systemd-run");
        command
            .arg("--user")
            .arg("--unit")
            .arg(&unit)
            .arg("--service-type=exec")
            .arg("--collect")
            .arg(setenv("LOCALAPPDATA", self.state_root.as_os_str()))
            .arg(setenv("XDG_STATE_HOME", self.state_root.as_os_str()))
            .arg(setenv("XDG_CONFIG_HOME", self.config_root.as_os_str()))
            .arg(setenv("SOT_SELF_HOST", std::ffi::OsStr::new(TEST_STATE_HOST)))
            .arg(setenv("SOT_RUNTIME_DIR", self._runtime_tmp.path().as_os_str()))
            .arg(setenv(self.holds.env().0, self.holds.env().1.as_os_str()))
            .arg(setenv("PATH", &path))
            .arg(setenv("HOME", &home));
        // The Julia every other test daemon is given (`sotd_command`), so this one's kernel never runs a juliaup launcher.
        if let Some(julia) = julia_binary().filter(|_| !extra.iter().any(|(k, _)| *k == "SOT_JULIA_BIN")) {
            command.arg(setenv("SOT_JULIA_BIN", std::ffi::OsStr::new(&julia)));
        }
        for (k, v) in super::sotd::OWN_PREVIEW_PORTS.iter().filter(|(k, _)| !extra.iter().any(|(e, _)| e == k)) {
            command.arg(setenv(k, std::ffi::OsStr::new(v)));
        }
        for (k, v) in extra {
            command.arg(setenv(k, std::ffi::OsStr::new(v)));
        }
        command
            .arg("--")
            .arg(sotd_program())
            .arg("--socket")
            .arg(&self.socket_path)
            .arg("--project-root")
            .arg(&self.daemon_project_root);
        self.reaper.unit(&unit);
        sot_platform::test_wait::run_within(&mut command, BOUND).ok();
        // Tracked BEFORE returning, not after — a panic between here and
        // the caller ever reading the return value must still leave
        // `Drop` able to find and stop it.
        *self.user_service_unit.borrow_mut() = Some(unit.clone());
        // `--service-type=exec` (set above) makes `systemd-run` itself
        // return only once the unit's own `execve` has actually happened
        // — MainPID is therefore already populated the moment `run_within`
        // returns, no poll needed.
        let pid_ran = sot_platform::test_wait::run_within(
            Command::new("systemctl").args(["--user", "show"]).arg(&unit).args(["--property=MainPID", "--value"]),
            BOUND,
        )
        .ok();
        let pid: u32 = pid_ran
            .stdout
            .trim()
            .parse()
            .unwrap_or_else(|e| panic!("parse MainPID for {unit}: {e}: {pid_ran}"));
        (unit, pid)
    }

    /// Tell `Drop` the test body has already stopped
    /// [`Env::spawn_sotd_as_user_service`]'s own unit itself
    /// (`stop_user_service`) — so it is not redundantly re-stopped.
    #[cfg(target_os = "linux")]
    pub fn forget_user_service(&self) {
        self.user_service_unit.borrow_mut().take();
    }

    /// Linux only, used ONLY by
    /// `capsule_launch_degrades_when_no_user_scope_is_available`: a
    /// directory containing a `systemd-run` stub that always refuses —
    /// mirrors [`Env::seed_fake_unlaunchable_claude`]'s own shape, one
    /// script standing in for "no reachable `systemd --user` manager" so
    /// that test exercises the degraded fallback deterministically,
    /// regardless of whether THIS runner actually has one.
    #[cfg(target_os = "linux")]
    pub fn seed_stub_systemd_run(&self) -> PathBuf {
        let dir = self._tmp.path().join("fakebin-systemd-run");
        std::fs::create_dir_all(&dir).expect("mkdir fakebin-systemd-run");
        let stub = dir.join("systemd-run");
        sot_platform::test_exec::write_executable(&stub, b"#!/bin/sh\necho 'stub: no user manager' >&2; exit 1\n");
        dir
    }
}

/// ADR 0043 decision 32 (lane L2), Codex BLOCKER 2: stop this env's own
/// scratch `systemd --user` service FIRST, if [`Env::spawn_sotd_as_user_
/// service`] ever started one and the test body never called
/// [`Env::forget_user_service`] — before ANY of the LU4 review round 2,
/// F4 ordering below, which otherwise assumes `self.daemon` is the only
/// live daemon process a panic could leave running. THEN: kill the
/// tracked daemon `Child` (so its own crash-restart policy can't spawn a
/// fresh contender into a state dir this impl is about to sweep), THEN
/// sweep this env's own capsule processes
/// ([`try_own_capsule_pids`], listed by argv naming this env's own state
/// root, each ended through a handle opened first — never a pattern kill
/// or a bare pid), THEN end its REPL hosts ([`end_repl_hosts`], on
/// Linux), THEN kill this env's own ISOLATED tmux
/// server (F3) — in that exact order, on EVERY exit path including a
/// panic, which a per-test teardown call can never guarantee.
/// `_tmp`/`_runtime_tmp`'s own `Drop` (temp dir removal, the final step)
/// runs automatically right after this method returns — Rust drops a
/// value's remaining fields, in declaration order, immediately after a
/// manual `Drop::drop` body finishes.
impl Drop for Env {
    fn drop(&mut self) {
        // (0) ADR 0043 decision 32 (lane L2), Codex BLOCKER 2: any
        // scratch `systemd --user` service this env started, stopped
        // FIRST — before the tracked daemon `Child` below and well
        // before `_tmp`/`_runtime_tmp` (declared later in this struct,
        // so dropped after this method returns) delete the directories
        // out from under a daemon that is still running because the
        // test body panicked before it ever reached `stop_user_service`
        // itself. Best-effort, like the daemon kill just below (a failed
        // stop here has no better recovery than leaving it for the next
        // sweep) — never the asserting version test bodies use.
        #[cfg(target_os = "linux")]
        if let Some(unit) = self.user_service_unit.get_mut().take() {
            let _ = sot_platform::test_wait::try_run_within(Command::new("systemctl").args(["--user", "stop"]).arg(&unit), BOUND);
        }

        // (1) the daemon, first. `&mut self` here (not `&self`), so
        // `RefCell::get_mut` — no runtime borrow check needed, and this
        // can never race the `&self`-taking async methods above (nothing
        // else can be calling into this `Env` while it is being dropped).
        // Best-effort (`end_daemon`; mirrors the old `KillGuard`'s own
        // `Drop`) — the common, non-panicking path already emptied
        // this slot via `kill_daemon_bounded`, so this is a no-op there.
        if let Some(mut child) = self.daemon.get_mut().take() {
            end_daemon(&mut child);
        }

        // (2) sweep this env's own capsule processes (`sweep_capsules`). A
        // capsule outlives a killed daemon BY DESIGN (it breaks away from
        // the daemon's job), so without this a test's processes stay alive
        // after the test ends. Best-effort: never panics, but every process
        // left behind is named on stderr before the folders go. When this
        // `Drop` never runs, the reaper does the same.
        #[cfg(any(windows, target_os = "linux"))]
        if let Err(error) = sweep_capsules(&self.state_root) {
            eprintln!("Env::drop: {error}");
        }

        // (3) end this env's REPL hosts (`end_repl_hosts`): a host whose daemon's guard was killed outlives its daemon.
        // Best-effort, as (2); when this `Drop` never runs, the reaper does the same.
        #[cfg(target_os = "linux")]
        if let Err(error) = end_repl_hosts(&self.state_root) {
            eprintln!("Env::drop: {error}");
        }

        // (4) `_tmp`/`_runtime_tmp` remove themselves right after this
        // method returns — see the doc comment above.
    }
}

/// A TOML basic string spelled as the row store's writer spells it (`toml_quote` in
/// `rust/backend/src/rows/store/codec.rs`), so the store's reader returns `s` unchanged.
fn toml_basic(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}
