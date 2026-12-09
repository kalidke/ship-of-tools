//! Platform behaviour: Env drop, state-root qualification, job breakaway, user service, process group, scope guard, degrade.

use super::*;

/// LU4 review round 2, F4's own cleanup contract, proved directly here
/// rather than re-asserted in every test above (F4's own "whichever is
/// smaller" — one dedicated test beats touching all six bodies). Spawns
/// one real capsule row and waits for it to reach a leg worth cleaning up
/// (so the "empty after" assertions below are not vacuously true), then
/// drops `env` explicitly and proves `Env`'s own `Drop`:
///  - swept every capsule process listed for this env's own state root
///    ([`own_capsule_pids`], by argv, never a substring match a `tail -f`
///    could false-match),
///  - killed this env's own ISOLATED tmux server (F3) rather than ever
///    touching the developer's real one (a different socket entirely —
///    this env's daemon never saw that path at all, `SOT_TMUX_SOCK`),
///  - and removed its own temp project/state/config dir AND its own
///    `SOT_RUNTIME_DIR` tempdir (no `/tmp/sotcw-*`/`/tmp/sotrt-*` left).
/// Linux only: `tmux` is shelled out to directly.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn capsule_backend_test_env_drop_cleans_up_legs_and_daemon() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );

    let env = Env::new("cln");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let create_req = serde_json::json!({
        "label": "cln-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();

    let list_deadline = Instant::now() + BOUND.max(Duration::from_secs(90));
    loop {
        let id = next_id;
        next_id += 1;
        let payload = call(&mut conn, id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
        if let Some(row) = find_row(&payload, &workspace_id) {
            assert_eq!(row["runtime"], "capsule", "row: {row:?}");
            if row["phase"].as_str() == Some("ready") {
                break;
            }
        }
        assert!(
            Instant::now() < list_deadline,
            "timed out waiting for workspace.list to report phase \"ready\" for the new capsule workspace"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    // Not vacuous: a real `sot-capsule` process over this env's own state
    // root is alive right now.
    let state_root = env.state_root.clone();
    assert!(
        !own_capsule_pids(&state_root).is_empty(),
        "expected a live sot-capsule process over {state_root:?} before the cleanup guard runs"
    );

    // The bounded, deliberate daemon teardown every other test in this
    // file ends its own run with — empties `Env`'s own daemon slot, so
    // `Drop`'s own step 1 below is a no-op, exactly like every other test.
    drop(conn);
    env.kill_daemon_bounded().await;

    // F4's actual claim: dropping `env` now sweeps this env's own legs
    // (anchored, so it can never touch anything else on the box) and
    // kills its OWN isolated tmux server (harmless whether or not a
    // session ever landed there), in that order, before its own temp
    // dirs vanish — capture what we need to verify BEFORE `env` (and the
    // fields these borrow from) are gone. Deletion (round 2 reviewer
    // note): no dedicated accessor for this same-module read — `_tmp`/
    // `_runtime_tmp` are plain private fields, directly readable here.
    let tmp_root = env._tmp.path().to_path_buf();
    let runtime_root = env._runtime_tmp.path().to_path_buf();
    drop(env);

    // G3: the same bounded, sweep-until-empty shape `Drop`'s own loop
    // uses, read-only here (see `poll_until_no_capsule_pids`'s doc).
    let left = poll_until_no_capsule_pids(&state_root, Duration::from_secs(2));
    assert!(left.is_empty(), "the cleanup guard must leave no capsule process over {state_root:?}: {left:?}");
    assert!(
        !tmp_root.exists(),
        "the cleanup guard must remove the env's own temp project/state/config dir: {tmp_root:?}"
    );
    assert!(
        !runtime_root.exists(),
        "the cleanup guard must remove the env's own SOT_RUNTIME_DIR temp dir: {runtime_root:?}"
    );
}

/// What `Env`'s `Drop` does is done when the test's process ends without it. The child is this test rerun
/// (`test_isolated`): it starts a ready capsule row through the support, publishes its state root, folders and
/// daemon, and kills itself with SIGKILL, so no `Drop` runs. Within 45 s no capsule over its state root is left, then
/// its daemon has ended and its folders are gone. Red without the support's reaper: the row's supervisor and the
/// daemon outlive the child (where a user manager answers, the supervisor in a scope of its own, as in the leak seen
/// on 2026-11-15). What is left is ended before any assert: the daemon through the pidfd opened while the child
/// lived, the capsules through `kill_verified`, the folders by their absolute paths.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn a_test_killed_outright_leaves_no_capsule_daemon_or_folder() {
    use sot_platform::identity::challenge_unix::{pidfd_open, poll_pidfd_readable};
    use std::os::fd::AsRawFd;
    use std::os::unix::process::ExitStatusExt;
    const NAME: &str = "platform::a_test_killed_outright_leaves_no_capsule_daemon_or_folder";
    const CHILD: &str = "SOT_TEST_KILLED_OUTRIGHT_CHILD";
    if let Some(dir) = std::env::var_os(CHILD) {
        return killed_outright_child(NAME, PathBuf::from(dir)).await;
    }
    let _serial = SERIAL.lock().await;
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd — build it first");
    let dir = tempfile::Builder::new().prefix("sotko-").tempdir_in("/tmp").expect("a scratch folder");
    let (mut command, entry) = sot_platform::test_isolated::test_command(NAME);
    let out = std::fs::File::create(dir.path().join("out")).expect("the child's output file");
    command
        .env(CHILD, dir.path())
        .stdin(std::process::Stdio::null())
        .stdout(out.try_clone().expect("clone the output file"))
        .stderr(out);
    let mut child = command.spawn().expect("spawn the child test");
    let child_pid = child.id();
    let deadline = Instant::now() + Duration::from_secs(120);
    let record = loop {
        if let Ok(text) = std::fs::read_to_string(dir.path().join("ready")) {
            break Some(text);
        }
        if child.try_wait().ok().flatten().is_some() || Instant::now() >= deadline {
            break None;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let field = |key: &str| {
        record.as_deref().and_then(|text| text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('=')))
    };
    let (root, tmp, runtime) = (
        field("root").map(PathBuf::from),
        field("tmp").map(PathBuf::from),
        field("runtime").map(PathBuf::from),
    );
    // While the child lives it is the daemon's parent and has not reaped it, so the number names the daemon.
    let daemon = field("daemon").and_then(|pid| pidfd_open(pid.parse().ok()?).ok());
    let before = root.as_deref().map(own_capsule_pids).unwrap_or_default();
    std::fs::write(dir.path().join("go"), "").expect("release the child");
    let status = sot_platform::test_isolated::wait_within(&mut child, Duration::from_secs(60));

    let left = root
        .as_deref()
        .map(|root| poll_until_no_capsule_pids(root, Duration::from_secs(45)))
        .unwrap_or_default();
    let ended = |fd: &std::os::fd::OwnedFd, bound| matches!(poll_pidfd_readable(fd.as_raw_fd(), bound), Ok(true));
    let daemon_ended = daemon.as_ref().is_some_and(|fd| ended(fd, Duration::from_secs(5)));
    let folders = [&tmp, &runtime].map(|folder| folder.clone().filter(|f| f.is_absolute()));
    let deadline = Instant::now() + Duration::from_secs(10);
    while folders.iter().flatten().any(|f| f.exists()) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let folders_left: Vec<PathBuf> = folders.iter().flatten().filter(|f| f.exists()).cloned().collect();

    // Cleanup before any assert, never panicking: the daemon, then the capsules, then the folders.
    if let Some(fd) = daemon.as_ref().filter(|_| !daemon_ended) {
        for (signal, bound) in [(libc::SIGTERM, Duration::from_secs(20)), (libc::SIGKILL, BOUND)] {
            let no_info = std::ptr::null::<libc::c_void>();
            // SAFETY: pidfd_send_signal takes a pidfd, a signal number, a null siginfo and flags 0.
            unsafe { libc::syscall(libc::SYS_pidfd_send_signal, fd.as_raw_fd(), signal, no_info, 0) };
            if ended(fd, bound) {
                break;
            }
        }
    }
    if let Some(root) = root.as_deref() {
        let end = Instant::now() + Duration::from_secs(10);
        while let Ok(pids) = try_own_capsule_pids(root) {
            if pids.is_empty() || Instant::now() >= end {
                break;
            }
            let _ = kill_verified(&RealProcFs, &pids, &sot_capsule_exe(), root);
        }
    }
    for folder in &folders_left {
        let _ = std::fs::remove_dir_all(folder);
    }

    let out = std::fs::read_to_string(dir.path().join("out")).unwrap_or_default();
    assert!(record.is_some(), "the child never wrote its ready record; its output:\n{out}");
    assert_eq!(status.signal(), Some(libc::SIGKILL), "the child ended by SIGKILL ({status}); its output:\n{out}");
    entry.assert_once(child_pid);
    assert!(
        !before.is_empty() && daemon.is_some(),
        "precondition: a live capsule ({before:?}) and daemon while the child ran"
    );
    assert!(
        left.is_empty() && daemon_ended && folders_left.is_empty(),
        "a test killed outright: capsules left {left:?}, its daemon ended {daemon_ended}, folders left {folders_left:?}"
    );
}

/// The child of [`a_test_killed_outright_leaves_no_capsule_daemon_or_folder`]: a ready row through the support, its
/// record in `dir`, then, at the parent's word, its own SIGKILL.
#[cfg(target_os = "linux")]
async fn killed_outright_child(name: &str, dir: PathBuf) {
    sot_platform::test_isolated::enter(name);
    let env = Env::new("ko");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let create = serde_json::json!({
        "label": "ko-row",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
        "agent": "none",
    });
    let res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create).await;
    next_id += 1;
    assert!(res.payload.get("error").is_none(), "workspace.create failed: {:?}", res.payload);
    let ws = res.payload["workspace_id"].as_str().expect("workspace_id").to_string();
    poll_for_phase(&mut conn, &mut next_id, &ws, "ready", BOUND).await;
    let daemon = env.daemon().as_ref().map(std::process::Child::id).expect("the daemon this env spawned");
    let record = format!(
        "root={}\ntmp={}\nruntime={}\ndaemon={daemon}\n",
        env.state_root.display(),
        env._tmp.path().display(),
        env._runtime_tmp.path().display(),
    );
    std::fs::write(dir.join("ready.part"), record).expect("write the ready record");
    std::fs::rename(dir.join("ready.part"), dir.join("ready")).expect("publish the ready record");
    let go = dir.join("go");
    let end = Instant::now() + Duration::from_secs(60);
    while !go.exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    // The test's process ends as a killed one: no Drop runs.
    // SAFETY: raise sends this process a signal.
    unsafe { libc::raise(libc::SIGKILL) };
}

/// ADR 0043 decision 23 (LU5a): `workspace.create` with `"runtime":
/// "capsule"` is refused OUTRIGHT — before any row persists — when the
/// state root resolves onto a VOLATILE filesystem (tmpfs here; ramfs is
/// the same code path, untested for lack of an easy-to-mount ramfs in
/// CI). Linux only: tmpfs-as-state-root is a Linux-specific concern here,
/// and Windows keeps its existing, unrelated NTFS-only preflight.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn capsule_create_is_refused_on_an_unqualified_state_root() {
    if !Path::new("/dev/shm").is_dir() {
        eprintln!(
            "skipping capsule_create_is_refused_on_an_unqualified_state_root: /dev/shm is not mounted here"
        );
        return;
    }
    let _serial = SERIAL.lock().await;

    let env = Env::new_with_state_root_on_tmpfs("cur");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let label = "cur-workspace";
    let create_req = serde_json::json!({
        "label": label,
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert_eq!(
        create_res.payload["code"], "state_root_unqualified",
        "payload: {:?}", create_res.payload
    );
    let error_text = create_res.payload["error"].as_str().expect("error text");
    assert!(error_text.contains("XDG_STATE_HOME"), "{error_text}");
    assert!(error_text.contains("tmpfs"), "{error_text}");
    assert!(
        create_res.payload.get("workspace_id").is_none(),
        "a refused create must mint no workspace_id: {:?}", create_res.payload
    );

    // workspace.list: no row for this (never-created) workspace. Getting a
    // real answer back at all (rather than a dead connection) is itself the
    // proof the refusal above was per-request, never a daemon-wide wedge —
    // no separate create-on-the-same-daemon round trip is needed for that
    // (a "tmux" one no longer would even succeed here: ADR 0046 decision 5
    // refuses a NEW tmux row wherever the capsule runtime compiles, this
    // Linux leg included).
    let ws_slug = slug(label);
    let list_payload = call(&mut conn, next_id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
    let has_row = list_payload["workspaces"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|w| w["slug"] == ws_slug);
    assert!(!has_row, "a refused create must not appear in workspace.list: {list_payload:?}");

    // No toml persisted for it either.
    let toml_path = env
        .app_config_dir()
        .join(format!("workspaces-{TEST_STATE_HOST}"))
        .join(format!("{ws_slug}.toml"));
    assert!(!toml_path.exists(), "a refused create must not persist a toml: {toml_path:?}");

    env.kill_daemon_bounded().await;
}

/// ADR 0043 decision 32 (revised): a daemon that finds itself inside a job
/// forbidding breakaway is never refused the launch over its own
/// containment — it retries the spawn without `CREATE_BREAKAWAY_FROM_JOB`,
/// logs once, and the row still reaches "ready", contained.
/// Honest for a hosted CI runner too, which keeps its own processes inside
/// a job lacking `JOB_OBJECT_LIMIT_BREAKAWAY_OK` regardless of this test's
/// own explicit assignment below — the row reaching ready is asserted
/// unconditionally, and containment is then proven directly
/// (`IsProcessInJob` against the ONE job this test built, standing in for
/// a capsule's own leg job) rather than assumed from the create call
/// alone.
#[tokio::test]
#[cfg(windows)]
async fn create_from_inside_a_job_that_forbids_breakaway_still_reaches_ready() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    let _serial = SERIAL.lock().await;
    let env = Env::new("breakaway-contained");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    // A job with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` only -- no
    // `JOB_OBJECT_LIMIT_BREAKAWAY_OK` -- standing in for a capsule's own
    // leg job that this `sotd` finds itself launched inside.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    assert!(!job.is_null(), "CreateJobObjectW: {}", std::io::Error::last_os_error());
    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let ok = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    };
    assert!(ok != 0, "SetInformationJobObject: {}", std::io::Error::last_os_error());
    let daemon_handle = {
        let daemon = env.daemon();
        daemon.as_ref().expect("daemon spawned").as_raw_handle() as HANDLE
    };
    let ok = unsafe { AssignProcessToJobObject(job, daemon_handle) };
    assert!(ok != 0, "AssignProcessToJobObject(sotd): {}", std::io::Error::last_os_error());

    let create_req = serde_json::json!({
        "label": "breakaway-contained-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(
        create_res.payload.get("error").is_none(),
        "a job that forbids breakaway must never refuse the launch: {:?}", create_res.payload
    );
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();

    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND).await;

    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &workspace_id).await;
    let (_status, process) =
        tokio::task::spawn_blocking(move || sot_capsule::attach_client::supervisor_client::query_status(&state_dir))
            .await
            .unwrap()
            .expect("query_status after ready");
    let supervisor = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process.pid()) };
    assert!(!supervisor.is_null(), "OpenProcess({}): {}", process.pid(), std::io::Error::last_os_error());
    let mut in_job: i32 = 0;
    let ok = unsafe { IsProcessInJob(supervisor, job, &mut in_job) };
    assert!(ok != 0, "IsProcessInJob: {}", std::io::Error::last_os_error());
    assert_eq!(in_job, 1, "the contained supervisor must stay in the job it could not break away from");

    unsafe {
        CloseHandle(supervisor);
        CloseHandle(job);
    }
    env.kill_daemon_bounded().await;
}

/// ADR 0043 decision 32 (lane L2), test 1: the actual proof the Linux
/// escape works — a supervisor spawned under a REAL `systemd --user`
/// service (never the live `sotd`; a uniquely-named scratch unit this
/// test alone starts and stops) survives that unit being stopped, because
/// it left the unit's own cgroup for its own transient scope at spawn
/// time (`systemd-run --user --scope`). Skips loudly (never silently)
/// when this host has no reachable `systemd --user` manager at all (a
/// bare CI container, commonly) — the ONE test in this suite that needs a
/// real answer to that question; force it with
/// `SOT_TEST_REQUIRE_USER_MANAGER=1` wherever a real user manager is
/// expected to exist.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn capsule_supervisor_survives_a_real_user_service_stop() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );
    if let Err(e) = user_manager_available_for_test() {
        if std::env::var("SOT_TEST_REQUIRE_USER_MANAGER").as_deref() == Ok("1") {
            panic!("SOT_TEST_REQUIRE_USER_MANAGER=1 but no user manager is reachable: {e}");
        }
        eprintln!("SKIPPED: no user manager: {e}");
        return;
    }

    let env = Env::new("uss");
    let (unit, daemon_pid) = env.spawn_sotd_as_user_service();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let create_req = serde_json::json!({
        "label": "uss-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();

    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND).await;
    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &workspace_id).await;

    let (status, process) = tokio::task::spawn_blocking({
        let dir = state_dir.clone();
        move || sot_capsule::attach_client::supervisor_client::query_status(&dir)
    })
    .await
    .unwrap()
    .expect("query_status before stopping the daemon's own unit");
    let run_before = status.run.clone().expect("a run on a ready row");
    let pid = process.pid();
    drop(process);

    // The supervisor left the DAEMON's own unit's cgroup for its own
    // transient scope at spawn time (ADR 0043 decision 32) -- proven
    // BEFORE the stop, not merely inferred from surviving it.
    let cgroup = cgroup_rel(pid);
    let last_segment = cgroup.rsplit('/').next().unwrap_or("");
    assert!(
        last_segment.starts_with("sot-row-") && last_segment.ends_with(".scope"),
        "supervisor's own cgroup does not end in a sot-row-*.scope (still inside the daemon's own unit?): {cgroup:?}"
    );
    assert!(
        !cgroup.contains(&unit),
        "supervisor's own cgroup still names the daemon's own unit {unit:?}: {cgroup:?}"
    );

    stop_user_service(&unit, daemon_pid);
    env.forget_user_service();

    // 3 s SUSTAINED (never a single lucky sample): the supervisor's own
    // lane keeps answering, as the same process, for the WHOLE window,
    // proving survival actually crossed the unit stop rather than merely
    // outliving it by a race.
    let sustain_deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let alive = try_query_status(state_dir.clone()).await.is_some_and(|report| report.pid == pid);
        assert!(alive, "the supervisor's lane went away within 3s of the daemon's own unit stopping");
        if Instant::now() >= sustain_deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    drop(conn);
    env.spawn_sotd();
    let (mut conn2, mut next_id2) = connect_and_hello(&env.socket_path).await;
    poll_for_phase(&mut conn2, &mut next_id2, &workspace_id, "ready", BOUND.max(Duration::from_secs(90))).await;

    let run_after = tokio::task::spawn_blocking({
        let dir = state_dir.clone();
        move || sot_capsule::attach_client::supervisor_client::query_status(&dir).expect("query_status after restart").0.run
    })
    .await
    .unwrap();
    assert_eq!(
        run_after,
        Some(run_before),
        "the run changed across the daemon restart -- a fresh agent was started, not adopted"
    );

    env.kill_daemon_bounded().await;
}

/// Whether this host reaches a user manager, as the user-service tests need: a missing one fails the test under
/// `SOT_TEST_REQUIRE_USER_MANAGER=1` and skips it loudly otherwise.
#[cfg(target_os = "linux")]
fn user_manager_here() -> bool {
    match user_manager_available_for_test() {
        Ok(()) => true,
        Err(e) if std::env::var("SOT_TEST_REQUIRE_USER_MANAGER").as_deref() == Ok("1") => {
            panic!("SOT_TEST_REQUIRE_USER_MANAGER=1 but no user manager is reachable: {e}")
        }
        Err(e) => {
            eprintln!("SKIPPED: no user manager: {e}");
            false
        }
    }
}

/// A REPL host the durable parent births in its own scope outlives a stop of the daemon's own unit (a real
/// `systemd --user` service, as in the test above), for 3 s sustained, says so in its hello (`survives`), and the next
/// daemon reaches it: the same process, with the value it kept. A close then ends it. A shell stand-in for Julia
/// (`support::repl`).
#[tokio::test]
#[cfg(target_os = "linux")]
async fn a_repl_host_survives_a_real_user_service_stop() {
    let _serial = SERIAL.lock().await;
    if !user_manager_here() {
        return;
    }
    let env = Env::new("ussrepl");
    let julia = support::repl::keeping_julia(env._tmp.path()).to_string_lossy().into_owned();
    let vars = [("SOT_JULIA_BIN", julia.as_str())];
    let (unit, daemon_pid) = env.spawn_sotd_as_user_service_with(&vars);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let row = support::repl::default_row(&mut conn, next_id).await;
    next_id += 1;
    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &row).await;
    let (_, pid) = support::repl::run_keeping(&mut conn, next_id, &row, "x = 41").await;
    let cgroup = cgroup_rel(pid as u32);
    assert!(!cgroup.contains(&unit), "the REPL is in the daemon's own unit {unit:?}: {cgroup:?}");
    drop(conn);
    stop_user_service(&unit, daemon_pid);
    env.forget_user_service();
    let sustain_deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < sustain_deadline {
        // SAFETY: signal 0 checks for existence and sends nothing.
        assert_eq!(unsafe { libc::kill(pid, 0) }, 0, "the REPL ended within 3 s of the daemon's own unit stopping");
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let lane = sot_repl_host::client::attach(&state_dir.join("repl"), BOUND).await.expect("an attach");
    assert!(lane.expect("the host answers").hello.survives, "the host says it does not outlive its daemon's unit");
    env.spawn_sotd_with_env(&vars);
    let (mut conn, id) = connect_and_hello(&env.socket_path).await;
    let reached = support::repl::run_keeping(&mut conn, id, &row, "x").await;
    assert_eq!(reached, ("41".to_owned(), pid), "the next daemon did not reach the same REPL");
    drop(conn);
    support::repl::close(&env.socket_path).await;
    assert!(support::repl::gone_within(pid).await, "the window's close left the REPL running");
}

/// Ending a row's run as a reauth does (`run::end_run`, here through `workspace.destroy` of the default row, which ends
/// its run, and with it the row's scope, and keeps the row) leaves its REPL host running, the host being in the durable
/// parent's scope and never in the row's: the next eval runs in the same process, with the value it kept. The row runs
/// a stand-in `claude` that sleeps.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn ending_a_rows_run_keeps_its_repl_host() {
    let _serial = SERIAL.lock().await;
    if !user_manager_here() {
        return;
    }
    let env = Env::new("runrepl");
    env.seed_default_capsule_toml("claude");
    let bin = env._tmp.path().join("fakebin");
    std::fs::create_dir_all(&bin).expect("the stand-in's folder");
    sot_platform::test_exec::write_executable(&bin.join("claude"), "#!/bin/sh\nexec sleep 120\n");
    let julia = support::repl::keeping_julia(env._tmp.path()).to_string_lossy().into_owned();
    env.spawn_sotd_with_path_and_env(&bin, &[("SOT_JULIA_BIN", julia.as_str())]);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let row = "ws-preseeded-default";
    // A default row starts on a window's attach, as `pty.open` asks.
    let listed = call(&mut conn, next_id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
    let target = find_row(&listed, row).expect("the default row")["session_name"].clone();
    let opened = serde_json::json!({ "cols": 80, "rows": 24, "user_switch": true, "target": target });
    let opened = call(&mut conn, next_id + 1, op::PTY_OPEN, opened).await.payload;
    next_id += 2;
    assert_eq!(opened["code"], "attach_direct", "pty.open: {opened}");
    let deadline = Instant::now() + BOUND;
    loop {
        let listed = call(&mut conn, next_id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
        next_id += 1;
        if find_row(&listed, row).is_some_and(|r| r["phase"] == "ready") {
            break;
        }
        assert!(Instant::now() < deadline, "the default row's run never read ready: {listed}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let state_dir = state_dir_from_list(&mut conn, &mut next_id, row).await;
    let (_, pid) = support::repl::run_keeping(&mut conn, next_id, row, "x = 41").await;
    let (_, process) = tokio::task::spawn_blocking(move || {
        sot_capsule::attach_client::supervisor_client::query_status(&state_dir)
    })
    .await
    .unwrap()
    .expect("the row's run");
    let scope = cgroup_rel(process.pid());
    drop(process);
    assert!(scope.ends_with(".scope") && scope != cgroup_rel(pid as u32), "the REPL is in the row's scope {scope}");
    let ended = call(&mut conn, next_id + 1, op::WORKSPACE_DESTROY, serde_json::json!({ "workspace_id": row })).await;
    let reached = support::repl::run_keeping(&mut conn, next_id + 2, row, "x").await;
    assert_eq!(reached, ("41".to_owned(), pid), "ending the row's run ended its REPL: {}", ended.payload);
    drop(conn);
    support::repl::close(&env.socket_path).await;
    assert!(support::repl::gone_within(pid).await, "the window's close left the REPL running");
}

/// A4b: a destroy ends EVERY process the row started, including a
/// descendant that left the agent's process group with `setsid`, which
/// the leg's `killpg` cannot reach: the row's own systemd scope is its
/// kill domain. The fake `claude` starts such an escapee; after the
/// destroy the row's scope must read `populated 0` or be gone. Skips
/// loudly, like the user-service test above, where no user manager is
/// reachable (force with `SOT_TEST_REQUIRE_USER_MANAGER=1`).
#[tokio::test]
#[cfg(target_os = "linux")]
async fn destroy_ends_a_child_that_left_the_agents_process_group() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );
    if let Err(e) = user_manager_available_for_test() {
        if std::env::var("SOT_TEST_REQUIRE_USER_MANAGER").as_deref() == Ok("1") {
            panic!("SOT_TEST_REQUIRE_USER_MANAGER=1 but no user manager is reachable: {e}");
        }
        eprintln!("SKIPPED: no user manager: {e}");
        return;
    }

    let env = Env::new("esc");
    let (dir, pidfile) = env.seed_fake_claude_with_escapee();
    env.spawn_sotd_with_prepended_path(&dir);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let create_req = serde_json::json!({
        "label": "esc-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
        "agent": "claude",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();

    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND).await;
    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &workspace_id).await;
    let (_status, process) = tokio::task::spawn_blocking({
        let dir = state_dir.clone();
        move || sot_capsule::attach_client::supervisor_client::query_status(&dir)
    })
    .await
    .unwrap()
    .expect("query_status on a ready row");
    let pid = process.pid();
    drop(process);

    // The guard is also the isolation assertion: production's aim rule
    // accepts the scope only as this row's, never this test's own cgroup
    // or an ancestor of it.
    let scope = cgroup_rel(pid);
    let guard = arm_scope_guard(&scope, &state_dir);

    let deadline = Instant::now() + Duration::from_secs(10);
    let escapee: u32 = loop {
        if let Some(e) = std::fs::read_to_string(&pidfile).ok().and_then(|t| t.trim().parse().ok()) {
            break e;
        }
        assert!(Instant::now() < deadline, "the escapee never wrote {pidfile:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(cgroup_rel(escapee), scope, "the escapee is not in the row's scope");
    assert_eq!(
        unsafe { libc::getsid(escapee as i32) },
        escapee as i32,
        "the escapee did not leave the agent's session"
    );

    let destroy = call(&mut conn, next_id, op::WORKSPACE_DESTROY, serde_json::json!({ "workspace_id": workspace_id })).await;
    next_id += 1;
    assert!(destroy.payload.get("error").is_none(), "workspace.destroy failed: {:?}", destroy.payload);

    guard.assert_empties(Duration::from_secs(5)).await;

    // The daemon survived the kill of the row's scope.
    let list = call(&mut conn, next_id, op::WORKSPACE_LIST, serde_json::json!({})).await;
    assert!(list.payload.get("error").is_none(), "workspace.list after the destroy: {:?}", list.payload);
    env.kill_daemon_bounded().await;
}

/// A4b: the test scope guard refuses every target production's aim rule
/// refuses — one table over one `#[path]` source — so a test's `Drop` can
/// never write `cgroup.kill` outside the scope of a row the test created.
#[test]
#[cfg(target_os = "linux")]
fn scope_guard_refuses_everything_the_aim_rule_refuses() {
    let state = tempfile::tempdir().expect("tempdir");
    let h = sot_platform::host::state_dir::state_dir_hash(state.path());
    for (target, own, accepted) in row_scope_aim::aim_table(&h) {
        assert_eq!(row_scope_aim::aim(&target, &own, &h).is_ok(), accepted, "aim on {target:?} with own {own:?}");
        let armed = std::panic::catch_unwind(|| aim_scope_guard(&target, &own, state.path()));
        assert_eq!(armed.is_ok(), accepted, "arm_scope_guard's aim on {target:?} with own {own:?}");
    }
}

/// ADR 0043 decision 32 (lane L2), test 2: on a host that denies the
/// escape (a stubbed `systemd-run` standing in for "no reachable
/// `systemd --user` manager", so this runs deterministically regardless
/// of whether a REAL one exists here too), the row still reaches "ready"
/// — contained, degraded, but never refused — and the daemon reports
/// exactly why: the supervisor it started carries neither
/// retired flag in its argv (read from `/proc/<pid>/cmdline` for the pid its own
/// status reports) and its own cgroup is not a `sot-row-*.scope` (the
/// degrade, rows' decision made in `rows/spawn/detach.rs`), and the
/// daemon's own log names the probe's stderr.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn capsule_launch_degrades_when_no_user_scope_is_available() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );

    let env = Env::new("deg");
    let stub_dir = env.seed_stub_systemd_run();
    env.spawn_sotd_with_prepended_path(&stub_dir);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let create_req = serde_json::json!({
        "label": "deg-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(
        create_res.payload.get("error").is_none(),
        "a denied user scope must never refuse the launch: {:?}",
        create_res.payload
    );
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();

    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND).await;
    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &workspace_id).await;

    let (status, process) = tokio::task::spawn_blocking({
        let dir = state_dir.clone();
        move || sot_capsule::attach_client::supervisor_client::query_status(&dir)
    })
    .await
    .unwrap()
    .expect("query_status on the degraded row");
    drop(process);

    let cmdline = std::fs::read(format!("/proc/{}/cmdline", status.pid))
        .unwrap_or_else(|e| panic!("read /proc/{}/cmdline of the degraded row's supervisor: {e}", status.pid));
    let argv: Vec<String> = cmdline.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    // `sot-capsule supervise <state_dir> <mode> [claim flags] -- <agent argv>`: the claim descriptors the durable parent
    // injects are the only flags between the mode and the agent's argv.
    assert_eq!(argv.get(1).map(String::as_str), Some("supervise"), "{argv:?}");
    let flags: Vec<&str> = argv.iter().skip(4).map(String::as_str).take_while(|a| *a != "--").collect();
    assert!(
        flags.iter().all(|a| matches!(*a, "--claim-fd" | "--takeover-fd") || a.bytes().all(|b| b.is_ascii_digit())),
        "the supervisor's argv carries a flag the launch no longer passes: {argv:?}"
    );
    // The witness of the degrade is the supervisor's own cgroup: it is not in a row scope.
    let cgroup = cgroup_rel(status.pid);
    let last_segment = cgroup.rsplit('/').next().unwrap_or("");
    assert!(
        !(last_segment.starts_with("sot-row-") && last_segment.ends_with(".scope")),
        "a denied user scope must leave the supervisor out of a sot-row-*.scope: {cgroup:?}"
    );

    let log_path = env.state_root.join("sot").join("sotd.log");
    let log_contents = std::fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("could not read the daemon's own log {log_path:?}: {e}"));
    assert!(
        log_contents.contains("stub: no user manager"),
        "expected {log_path:?} to contain the stub systemd-run's own stderr; got:\n{log_contents}"
    );

    env.kill_daemon_bounded().await;
}
/// A Windows test's capsules end with its `Env`: capsules outlive a killed
/// daemon by design, so `Env`'s `Drop` sweeps its own, as the Linux leg
/// sweep does.
#[cfg(windows)]
#[tokio::test]
async fn env_drop_leaves_no_capsule_of_its_own() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );

    let env = Env::new("edl");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    // No agent requested: the row's producer is the platform shell, which
    // launches on every Windows host.
    let create_req = serde_json::json!({
        "label": "edl-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();
    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND).await;

    let state_root = env.state_root.clone();
    assert!(
        !own_capsule_pids(&state_root).is_empty(),
        "a ready capsule row must have capsule processes over {state_root:?}"
    );

    drop(env);

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let left = own_capsule_pids(&state_root);
        if left.is_empty() {
            break;
        }
        assert!(Instant::now() < deadline, "Env's Drop left capsule processes alive: {left:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}
