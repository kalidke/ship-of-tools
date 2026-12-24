//! Headless input resumes a row; resume never resets; re-exec; a stale attach during backoff.

use super::*;

/// Decision 33: a headless op (`pty.input`) resumes a row whose
/// supervisor died between two ops, in place, under the row's own guard —
/// `resume_if_absent` in place of a bare `phase_of` read. The row returns
/// to `ready` (the agent died with its supervisor, so the resume is a
/// new run) and the input lands.
///
/// Codex review (2026-09-11): the authority is first ADOPTED across a
/// daemon restart (`restart_daemon_and_prove_adoption`,
/// `AuthorityAtRestart::Alive`) BEFORE it is ended, and it is ended by a
/// stop (exit 0, which nothing restarts), so the ONLY thing that can bring
/// the row back is whatever `pty.input` itself does. Without this, the
/// row's ORIGINAL watchdog (installed by `workspace.create`) would race to
/// restart it on its own, and this test could pass even with
/// `resume_if_absent` deleted.
#[tokio::test]
#[cfg(target_os = "linux")]
#[allow(clippy::too_many_lines, reason = "one test scenario: headless input resumes a row whose supervisor died")]
async fn capsule_headless_input_resumes_a_row_whose_supervisor_died() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );

    let env = Env::new("hir");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let create_req = serde_json::json!({
        "label": "hir-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();

    let list_deadline = Instant::now() + BOUND.max(Duration::from_secs(90));
    let state_dir = loop {
        let id = next_id;
        next_id += 1;
        let payload = call(&mut conn, id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
        if let Some(row) = find_row(&payload, &workspace_id) {
            assert_eq!(row["runtime"], "capsule", "row: {row:?}");
            if let (Some(sd), Some("ready")) = (row["state_dir"].as_str(), row["phase"].as_str()) {
                break sd.to_string();
            }
        }
        assert!(Instant::now() < list_deadline, "timed out waiting for the new capsule workspace to reach \"ready\"");
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    let state_dir_path = PathBuf::from(&state_dir);

    let run_before = tokio::task::spawn_blocking({
        let dir = state_dir_path.clone();
        move || {
            let report = sot_capsule::attach_client::supervisor_client::query_status(&dir)
                .expect("query_status before killing the supervisor")
                .0;
            report.run.expect("a ready capsule has a run")
        }
    })
    .await
    .unwrap();

    // Adopt across a daemon restart FIRST -- the authority survives, this
    // daemon lifetime never spawned it, so no watchdog exists for it.
    let (mut conn, mut next_id) = restart_daemon_and_prove_adoption(
        &env,
        conn,
        &workspace_id,
        &state_dir,
        &state_dir_path,
        run_before.clone(),
        AuthorityAtRestart::Alive,
    )
    .await;

    stop_supervisor(&state_dir_path).await;

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    let text = "echo sot-l1a-resume-marker";
    let input_deadline = Instant::now() + BOUND.max(Duration::from_secs(60));
    loop {
        let input_req = serde_json::json!({
            "workspace_id": workspace_id,
            "data_b64": STANDARD.encode(text.as_bytes()),
            "enter": true,
            "origin": "l1a-resume-test",
        });
        let input_res = call(&mut conn, next_id, op::PTY_INPUT, input_req).await;
        next_id += 1;
        if input_res.payload.get("error").is_none() && input_res.payload["ok"] == true {
            break;
        }
        assert!(
            Instant::now() < input_deadline,
            "pty.input never succeeded after the supervisor died: last reply {:?}",
            input_res.payload
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND.max(Duration::from_secs(30))).await;

    let run_after = tokio::task::spawn_blocking({
        let dir = state_dir_path.clone();
        move || {
            let report = sot_capsule::attach_client::supervisor_client::query_status(&dir)
                .expect("query_status after the resume")
                .0;
            report.run
        }
    })
    .await
    .unwrap();
    // The agent died with its supervisor, so the resume is a new run.
    assert!(
        run_after.as_deref().is_some_and(|run| run > run_before.as_str()),
        "the resume must start a new run: {run_after:?} after, {run_before} before"
    );

    let _ = tokio::task::spawn_blocking({
        let dir = state_dir_path.clone();
        move || sot_capsule::attach_client::supervisor_client::stop(&dir)
    })
    .await;

    env.kill_daemon_bounded().await;
}

/// Decision 33: resume-only intent — `resume_if_absent` never sends
/// `reset`. A row already `EndedNoRespawn` whose authority then dies
/// (SIGKILL, no graceful `stop`) must, on the next headless op, come back
/// reporting its OWN ended phase — never resurrected to "ready," and its
/// end record (`<state_dir>/ended`) must be byte-identical (only `reset` —
/// attach's own retirement path, unchanged by this lane — ever removes it).
///
/// Codex review (2026-09-11): the authority is first ADOPTED across a
/// daemon restart (own inline restart, not
/// `restart_daemon_and_prove_adoption` — that helper polls for "ready",
/// which an `EndedNoRespawn` row never reaches) BEFORE it is killed, so
/// no watchdog exists for it and the ONLY thing that can answer the
/// headless op afterward is `resume_if_absent` itself.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn capsule_resume_never_resets_an_ended_row() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );

    let env = Env::new("nre");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let create_req = serde_json::json!({
        "label": "nre-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();

    let list_deadline = Instant::now() + BOUND.max(Duration::from_secs(90));
    let state_dir = loop {
        let id = next_id;
        next_id += 1;
        let payload = call(&mut conn, id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
        if let Some(row) = find_row(&payload, &workspace_id) {
            assert_eq!(row["runtime"], "capsule", "row: {row:?}");
            if let (Some(sd), Some("ready")) = (row["state_dir"].as_str(), row["phase"].as_str()) {
                break sd.to_string();
            }
        }
        assert!(Instant::now() < list_deadline, "timed out waiting for the new capsule workspace to reach \"ready\"");
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    let state_dir_path = PathBuf::from(&state_dir);

    let (original_status, _process) = sot_capsule::attach_client::supervisor_client::query_status(&state_dir_path)
        .expect("query_status before ending the run");
    sot_capsule::attach_client::supervisor_client::end_run(&state_dir_path, original_status.run.as_deref().expect("a ready capsule has a run"), "test end").expect("end_run over the lane");

    poll_until(
        || {
            let dir = state_dir_path.clone();
            async move {
                let report = try_query_status(dir).await?;
                (report.phase == sot_capsule::SupervisorPhase::EndedNoRespawn).then_some(())
            }
        },
        BOUND,
        "the ended row's authority to settle into EndedNoRespawn",
    )
    .await;

    let ended_path = state_dir_path.join("ended");
    let ended_before = std::fs::read(&ended_path).expect("read the end record before killing the authority");

    // Adopt across a daemon restart FIRST -- the resting authority
    // survives (ADR 0041 Lifecycle: `EndedNoRespawn` persists until an
    // explicit `stop`), this daemon lifetime never spawned it, so no
    // watchdog exists for it.
    env.kill_daemon_bounded().await;
    drop(conn);
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    kill_supervisor(&env.state_root);

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    let settle_deadline = Instant::now() + BOUND;
    loop {
        let input_req = serde_json::json!({
            "workspace_id": workspace_id,
            "data_b64": STANDARD.encode(b"echo should-never-run"),
            "enter": true,
            "origin": "l1a-ended-test",
        });
        let input_res = call(&mut conn, next_id, op::PTY_INPUT, input_req).await;
        next_id += 1;
        assert_ne!(
            input_res.payload["phase"].as_str(),
            Some("ready"),
            "resume must never bring an ended row to ready: {:?}",
            input_res.payload
        );
        if input_res.payload["phase"].as_str() == Some("ended_no_respawn") {
            assert_eq!(input_res.payload["code"], "capsule_not_ready", "{:?}", input_res.payload);
            break;
        }
        assert!(
            Instant::now() < settle_deadline,
            "pty.input never settled to ended_no_respawn: last reply {:?}",
            input_res.payload
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    let ended_after = std::fs::read(&ended_path).expect("read the end record after the resume attempt");
    assert_eq!(
        ended_before, ended_after,
        "resume must never touch the end record — only reset does, and resume never resets"
    );

    let _ = tokio::task::spawn_blocking({
        let dir = state_dir_path.clone();
        move || sot_capsule::attach_client::supervisor_client::stop(&dir)
    })
    .await;

    env.kill_daemon_bounded().await;
}

/// Decision 33, the stated policy: a leg that ended WITHOUT a marker
/// (both the authority AND its leg SIGKILLed — no graceful end, nothing
/// to adopt) is RE-EXECUTED by `--resume` — the supervisor's own recovery
/// rule, never a `reset`. Proven by a strictly later run (a genuinely new
/// agent process).
///
/// Codex review (2026-09-11): the authority is first ADOPTED across a
/// daemon restart (`restart_daemon_and_prove_adoption`,
/// `AuthorityAtRestart::Alive`) BEFORE it (and its leg) are killed, so no
/// watchdog exists for this row and the ONLY thing that can re-execute
/// the leg afterward is `pty.input`'s own `resume_if_absent` call.
#[tokio::test]
#[cfg(target_os = "linux")]
#[allow(clippy::too_many_lines, reason = "one test scenario: resume re-executes a leg that ended without a marker")]
async fn capsule_resume_reexecutes_a_leg_that_ended_without_a_marker() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );

    let env = Env::new("rrl");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let create_req = serde_json::json!({
        "label": "rrl-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();

    let list_deadline = Instant::now() + BOUND.max(Duration::from_secs(90));
    let state_dir = loop {
        let id = next_id;
        next_id += 1;
        let payload = call(&mut conn, id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
        if let Some(row) = find_row(&payload, &workspace_id) {
            assert_eq!(row["runtime"], "capsule", "row: {row:?}");
            if let (Some(sd), Some("ready")) = (row["state_dir"].as_str(), row["phase"].as_str()) {
                break sd.to_string();
            }
        }
        assert!(Instant::now() < list_deadline, "timed out waiting for the new capsule workspace to reach \"ready\"");
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    let state_dir_path = PathBuf::from(&state_dir);

    let run_before = tokio::task::spawn_blocking({
        let dir = state_dir_path.clone();
        move || {
            let (report, _process) = sot_capsule::attach_client::supervisor_client::query_status(&dir)
                .expect("query_status before killing supervisor and leg");
            report.run.expect("a ready capsule has a run")
        }
    })
    .await
    .unwrap();

    // Adopt across a daemon restart FIRST -- the authority survives,
    // this daemon lifetime never spawned it, so no watchdog exists for
    // it.
    let (mut conn, mut next_id) = restart_daemon_and_prove_adoption(
        &env,
        conn,
        &workspace_id,
        &state_dir,
        &state_dir_path,
        run_before.clone(),
        AuthorityAtRestart::Alive,
    )
    .await;

    stop_supervisor(&state_dir_path).await;

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    let text = "echo sot-l1a-reexec-marker";
    let input_deadline = Instant::now() + BOUND.max(Duration::from_secs(60));
    loop {
        let input_req = serde_json::json!({
            "workspace_id": workspace_id,
            "data_b64": STANDARD.encode(text.as_bytes()),
            "enter": true,
            "origin": "l1a-reexec-test",
        });
        let input_res = call(&mut conn, next_id, op::PTY_INPUT, input_req).await;
        next_id += 1;
        if input_res.payload.get("error").is_none() && input_res.payload["ok"] == true {
            break;
        }
        assert!(
            Instant::now() < input_deadline,
            "pty.input never succeeded after the supervisor AND leg both died: last reply {:?}",
            input_res.payload
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND.max(Duration::from_secs(30))).await;

    let run_after = tokio::task::spawn_blocking({
        let dir = state_dir_path.clone();
        move || {
            let (report, _process) = sot_capsule::attach_client::supervisor_client::query_status(&dir)
                .expect("query_status after the re-execution");
            report.run
        }
    })
    .await
    .unwrap();
    assert!(
        run_after.as_deref().is_some_and(|run| run > run_before.as_str()),
        "the run must be STRICTLY later — a fresh agent must have been re-executed, not merely adopted"
    );

    let _ = tokio::task::spawn_blocking({
        let dir = state_dir_path.clone();
        move || sot_capsule::attach_client::supervisor_client::stop(&dir)
    })
    .await;

    env.kill_daemon_bounded().await;
}

/// Decision 33: the watchdog's own Crash arm holds this row's guard from
/// BEFORE the restart-budget check THROUGH the backoff sleep and the
/// restart spawn itself — closing the exact window the OLD `starting`
/// claim left open (released the instant a leg exited, before any
/// backoff, so a stale attach landing mid-backoff was free to spawn a
/// second authority). A `pty.open` fired during backoff must simply WAIT
/// for the SAME guard rather than race a second spawn: across three
/// SIGKILL/backoff/respawn cycles, sampled continuously (not at a
/// handful of point-in-time checks that could straddle the one instant a
/// bug would show up), at most one `supervise` process may ever match —
/// and, since no second spawn ever races the first into the fence,
/// `EXIT_CONTENDED` (the "contended (70)" log line) must never appear.
#[tokio::test]
#[cfg(target_os = "linux")]
#[allow(clippy::too_many_lines, reason = "one test scenario: a stale attach during backoff spawns no second authority")]
async fn capsule_stale_attach_during_backoff_spawns_no_second_authority() {
    let _serial = SERIAL.lock().await;
    assert!(
        sot_capsule_exe().is_file(),
        "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first \
         (cargo build -p sot-capsule --bin sot-capsule) into the SAME target dir \
         this test's own sotd[.exe] was built into",
        sot_capsule_exe()
    );

    let env = Env::new("sab");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;

    let create_req = serde_json::json!({
        "label": "sab-workspace",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();
    let target = create_res.payload["session_name"].as_str().expect("session_name").to_string();

    let list_deadline = Instant::now() + BOUND.max(Duration::from_secs(90));
    loop {
        let id = next_id;
        next_id += 1;
        let payload = call(&mut conn, id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
        if let Some(row) = find_row(&payload, &workspace_id) {
            if row["phase"].as_str() == Some("ready") {
                break;
            }
        }
        assert!(Instant::now() < list_deadline, "timed out waiting for the new capsule workspace to reach \"ready\"");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    let state_root = env.state_root.clone();
    let log_path = env.state_root.join("sot").join("sotd.log");
    let backoff_needle = "capsule supervisor watchdog: the supervisor ended; restarting it";

    // Continuous background sampler — the claim under test is about
    // EVERY instant across the whole run below, not a handful of
    // point-in-time checks. A query failure FAILS the test (Codex
    // review, 2026-09-11) rather than silently counting as "zero
    // processes" — a false "at most one" proves nothing.
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let max_seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let sampler_error = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
    let sampler = {
        let stop = stop.clone();
        let max_seen = max_seen.clone();
        let sampler_error = sampler_error.clone();
        let state_root = state_root.clone();
        tokio::spawn(async move {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let state_root = state_root.clone();
                let outcome = tokio::task::spawn_blocking(move || try_own_supervisor_count(&state_root)).await;
                match outcome {
                    Ok(Ok(n)) => max_seen.fetch_max(n, std::sync::atomic::Ordering::Relaxed),
                    Ok(Err(e)) => {
                        *sampler_error.lock().unwrap() = Some(format!("the capsule process listing failed: {e}"));
                        return;
                    }
                    Err(join_err) => {
                        *sampler_error.lock().unwrap() = Some(format!("sampler task panicked: {join_err}"));
                        return;
                    }
                };
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
    };

    for _cycle in 0..3 {
        let backoff_seen_before = count_log_occurrences(&log_path, backoff_needle);
        kill_supervisor(&env.state_root);

        // Synchronize on the watchdog's OWN backoff log line (Codex
        // review, 2026-09-11) — a NEW occurrence of the line the Crash
        // arm logs immediately before its backoff sleep — rather than a
        // fixed sleep, which proves nothing about whether the watchdog
        // has actually reached that point by the time this test fires
        // its own stale attach.
        let backoff_deadline = Instant::now() + BOUND;
        loop {
            if count_log_occurrences(&log_path, backoff_needle) > backoff_seen_before {
                break;
            }
            assert!(
                Instant::now() < backoff_deadline,
                "timed out waiting for the watchdog's own backoff log line to appear"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let pty_req = serde_json::json!({
            "cols": 80, "rows": 24, "user_switch": true, "target": target,
        });
        let pty_res = call(&mut conn, next_id, op::PTY_OPEN, pty_req).await;
        next_id += 1;
        assert_eq!(
            pty_res.payload["code"], "attach_direct",
            "a stale pty.open during backoff must still answer attach_direct once the guard frees up: {:?}",
            pty_res.payload
        );

        poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND.max(Duration::from_secs(45))).await;

        // A stale "ready" could let poll_for_phase above pass without proving
        // anything; wait for a real OS-level process count instead.
        let process_deadline = Instant::now() + BOUND;
        loop {
            if try_own_supervisor_count(&state_root).expect("the capsule process listing") == 1 {
                break;
            }
            assert!(
                Instant::now() < process_deadline,
                "timed out waiting for a real supervise process to exist after cycle {_cycle}'s recovery"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = sampler.await;

    if let Some(e) = sampler_error.lock().unwrap().take() {
        panic!("process sampler failed: {e}");
    }
    assert!(
        max_seen.load(std::sync::atomic::Ordering::Relaxed) <= 1,
        "more than one supervise process matched at some sampled instant across the SIGKILL/backoff cycles"
    );

    let log_contents = std::fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("could not read the daemon's own log {log_path:?}: {e}"));
    assert!(
        !log_contents.contains("contended (70)"),
        "sotd.log has a contended (70) line — a second authority raced the first's own restart"
    );

    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &workspace_id).await;
    let _ = tokio::task::spawn_blocking(move || sot_capsule::attach_client::supervisor_client::stop(&state_dir)).await;

    env.kill_daemon_bounded().await;
}

/// A row's state folder is known to have held a supervisor by its fence file: the folder holds `supervisor.lock` and
/// nothing else, as one whose supervisor died before its first run does. A daemon that boots finds it unreachable,
/// resumes it, and the row reaches `ready` with no selection.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn a_row_with_only_a_fence_file_resumes_at_boot() {
    let _serial = SERIAL.lock().await;
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?} — build it first", sot_capsule_exe());

    let env = Env::new("fnp");
    let workspace_id = "ws-fence-only";
    env.seed_capsule_toml(workspace_id, "fence_only", &env.workspace_project_root, "none");
    let state_dir = env.state_root.join("sot").join("workspaces").join(workspace_id);
    std::fs::create_dir_all(&state_dir).expect("mkdir the row's state folder");
    std::fs::write(state_dir.join("supervisor.lock"), b"").expect("the fence file a supervisor left");

    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    poll_for_phase(&mut conn, &mut next_id, workspace_id, "ready", BOUND.max(Duration::from_secs(90))).await;

    let _ = tokio::task::spawn_blocking({
        let dir = state_dir.clone();
        move || sot_capsule::attach_client::supervisor_client::stop(&dir)
    })
    .await;
    env.kill_daemon_bounded().await;
}

/// A row readied under a daemon started with `before`, whose supervisor lives on when that daemon is killed, and adopted
/// by a daemon started with `after`. Returns the new daemon's connection, the row's id and its state folder.
#[cfg(target_os = "linux")]
pub(super) async fn ready_row_adopted_by_a_new_daemon(
    env: &Env,
    before: &[(&str, &str)],
    after: &[(&str, &str)],
    label: &str,
) -> (Conn, u64, String, PathBuf) {
    env.spawn_sotd_with_env(before);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let create_req = serde_json::json!({
        "label": label,
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
    });
    let create_res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create_req).await;
    next_id += 1;
    assert!(create_res.payload.get("error").is_none(), "workspace.create failed: {:?}", create_res.payload);
    let workspace_id = create_res.payload["workspace_id"].as_str().expect("workspace_id").to_string();
    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND.max(Duration::from_secs(90))).await;
    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &workspace_id).await;

    env.kill_daemon_bounded().await;
    drop(conn);
    env.spawn_sotd_with_env(after);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    poll_for_phase(&mut conn, &mut next_id, &workspace_id, "ready", BOUND.max(Duration::from_secs(90))).await;
    (conn, next_id, workspace_id, state_dir)
}

/// The supervisor answering on `state_dir`, if one does.
#[cfg(target_os = "linux")]
pub(super) async fn supervisor_pid(state_dir: &Path) -> Option<u32> {
    try_query_status(state_dir.to_path_buf()).await.map(|report| report.pid)
}

/// An adopted supervisor (found alive at the daemon's boot) is watched like a launched one: its agent exits by itself,
/// the supervisor exits 76, and the row is restarted within rows' budget under a new supervisor with no `pty.open`,
/// attach or selection. Daemon A's supervisor holds its exit 1.5 s with its socket still bound (a test seam it inherits),
/// so a decision taken before the process is gone finds the row answering: the restart waits for the process itself.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn an_adopted_supervisor_whose_agent_exits_is_restarted_within_the_budget_with_no_selection() {
    let _serial = SERIAL.lock().await;
    let env = Env::new("adx");
    let (mut conn, mut next_id, workspace_id, state_dir) = ready_row_adopted_by_a_new_daemon(
        &env,
        &[("SOT_TEST_EXIT_HOLD_MS", "1500")],
        &[SHORT_BACKOFF],
        "adx-workspace",
    )
    .await;
    let before = supervisor_pid(&state_dir).await.expect("the adopted supervisor answers");

    // The agent is the platform shell: `exit` typed into it ends it by itself, and the supervisor with it (76).
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    let input_req = serde_json::json!({
        "workspace_id": workspace_id,
        "data_b64": STANDARD.encode(b"exit"),
        "enter": true,
        "origin": "adopted-exit-test",
    });
    let input_res = call(&mut conn, next_id, op::PTY_INPUT, input_req).await;
    next_id += 1;
    assert_eq!(input_res.payload["ok"], true, "pty.input: {:?}", input_res.payload);

    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        let payload = call(&mut conn, next_id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
        next_id += 1;
        let ready = find_row(&payload, &workspace_id).is_some_and(|row| row["phase"] == "ready");
        if ready && supervisor_pid(&state_dir).await.is_some_and(|pid| pid != before) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the adopted row was not restarted after its agent exited: {:?}, supervisor {:?}",
            find_row(&payload, &workspace_id),
            supervisor_pid(&state_dir).await
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let _ = tokio::task::spawn_blocking({
        let dir = state_dir.clone();
        move || sot_capsule::attach_client::supervisor_client::stop(&dir)
    })
    .await;
    env.kill_daemon_bounded().await;
}

/// The restarted supervisor of an adopted row exits 69 before it answers (`SOT_TEST_SUPERVISOR_BOOT_FAILS`, named on
/// daemon B only, so the adopted supervisor was unaffected): no watch ever named it, and the row is latched `terminal`
/// all the same, rather than reading `unreachable` until someone selects it.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn a_replacement_that_exits_69_before_it_answers_latches_the_row_terminal() {
    let _serial = SERIAL.lock().await;
    let env = Env::new("t69");
    let (mut conn, mut next_id, workspace_id, _state_dir) = ready_row_adopted_by_a_new_daemon(
        &env,
        &[],
        &[SHORT_BACKOFF, ("SOT_TEST_SUPERVISOR_BOOT_FAILS", "1")],
        "t69-workspace",
    )
    .await;
    kill_supervisor(&env.state_root);

    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        let payload = call(&mut conn, next_id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
        next_id += 1;
        let phase = find_row(&payload, &workspace_id).map(|row| row["phase"].clone());
        if phase.as_ref().is_some_and(|p| p == "terminal") {
            break;
        }
        assert!(Instant::now() < deadline, "the row never latched terminal after its replacement exited 69: {phase:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    env.kill_daemon_bounded().await;
}

/// The conversation the stand-in agent of the two tests below names.
#[cfg(target_os = "linux")]
const CONVERSATION: &str = "0f0e0d0c-aaaa-4bbb-8ccc-000000000002";

/// A stand-in `claude` that appends each start's arguments to `.starts` in the row's folder. Its first start names a
/// conversation in the row's binding file, as the row's hook does, waits for `.go` and then runs `end`. A later start with
/// `--resume` ends at once with code 1, as Claude Code does for a conversation whose record is missing; any other waits.
#[cfg(target_os = "linux")]
fn write_ending_claude(dir: &Path, end: &str) -> PathBuf {
    std::fs::create_dir_all(dir).expect("mkdir stub bin");
    let script = format!(
        "#!/bin/sh\n\
         echo \"$*\" >> .starts\n\
         if [ \"$(wc -l < .starts)\" -eq 1 ]; then\n\
           echo {CONVERSATION} > \"${{SOT_SELECTION_FILE%/*}}/claude-session\"\n\
           while [ ! -f .go ]; do sleep 0.1; done\n\
           {end}\n\
         fi\n\
         case \" $* \" in *' --resume '*) exit 1 ;; esac\n\
         while :; do sleep 1; done\n"
    );
    sot_platform::test_exec::write_executable(&dir.join("claude"), script);
    dir.to_path_buf()
}

/// A Claude row over [`write_ending_claude`] whose first agent ends by `end` once the row is `ready`: the arguments of
/// every start, read 3 s after the `want`-th (or after 60 s), and whether the row still names a conversation.
#[cfg(target_os = "linux")]
async fn starts_after(tag: &str, end: &str, want: usize) -> (Vec<String>, bool) {
    let env = Env::new(tag);
    let stub = write_ending_claude(&env._tmp.path().join("stubbin"), end);
    env.spawn_sotd_with_path_and_env(&stub, &[SHORT_BACKOFF]);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let root = env.workspace_project_root.clone();
    let create = serde_json::json!({
        "label": format!("{tag}-row"),
        "project_root": root.to_string_lossy(),
        "runtime": "capsule",
        "agent": "claude",
    });
    let res = call(&mut conn, next_id, op::WORKSPACE_CREATE, create).await;
    next_id += 1;
    assert!(res.payload.get("error").is_none(), "workspace.create failed: {:?}", res.payload);
    let ws = res.payload["workspace_id"].as_str().expect("workspace_id").to_string();
    poll_for_phase(&mut conn, &mut next_id, &ws, "ready", BOUND.max(Duration::from_secs(60))).await;
    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &ws).await;
    std::fs::write(root.join(".go"), b"").expect("let the first agent end");
    let starts = || -> Vec<String> {
        std::fs::read_to_string(root.join(".starts")).unwrap_or_default().lines().map(str::to_string).collect()
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    while starts().len() < want && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_secs(3)).await;
    let seen = (starts(), state_dir.join("claude-session").exists());
    env.kill_daemon_bounded().await;
    seen
}

/// An agent killed by a signal is restarted in the conversation its hook named, and a resume that ends at once is followed
/// by a new conversation, never by the same resume. Red without the rule: two starts, neither with `--resume`.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn a_killed_agent_comes_back_in_its_conversation_and_a_resume_that_fails_is_not_repeated() {
    let _serial = SERIAL.lock().await;
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd: build it first");
    let (starts, named) = starts_after("rkl", "kill -BUS $$", 3).await;
    assert_eq!(starts.len(), 3, "the first start, its resume, and a new conversation: {starts:?}");
    assert!(!starts[0].contains("--resume"), "{starts:?}");
    assert!(starts[1].contains(&format!("--resume {CONVERSATION}")), "the killed agent's conversation is resumed: {starts:?}");
    assert!(!starts[2].contains("--resume"), "a resume that failed is not repeated: {starts:?}");
    assert!(!named, "the new conversation does not carry the lost one's name");
}

/// An agent that ends with code 0, as its own exit command does, is restarted in a new conversation.
#[tokio::test]
#[cfg(target_os = "linux")]
async fn an_agent_that_exits_starts_a_new_conversation() {
    let _serial = SERIAL.lock().await;
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd: build it first");
    let (starts, named) = starts_after("rex", "exit 0", 2).await;
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert!(starts.iter().all(|s| !s.contains("--resume")), "{starts:?}");
    assert!(!named, "the ended conversation is forgotten");
}
