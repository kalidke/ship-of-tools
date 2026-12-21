use super::observe;
use crate::rows::workspace::{Observation, Phase, SupervisorIdentity};
use crate::rows::{Workspace, Workspaces};
use std::path::PathBuf;

/// A registered capsule row with its epoch begun at `supervisor` (RA).
fn seeded_capsule_row(supervisor: SupervisorIdentity) -> std::sync::Arc<Workspace> {
    let ws = unclaimed_capsule_row();
    ws.begin_supervisor_epoch(supervisor);
    ws
}

/// The same row with NO epoch yet -- the empty cell the supervisor-epoch
/// rule's addition (a) is about: a row the daemon has spawned for but whose
/// lane has not yet answered, or one only ever read as stopped.
fn unclaimed_capsule_row() -> std::sync::Arc<Workspace> {
    let reg = Workspaces::new();
    let mut ws = Workspace::from_label(
        "observer-test",
        PathBuf::from("/tmp/sot-observer-test"),
        false,
        "none".to_string(),
        String::new(),
        String::new(),
    );
    ws.runtime = "capsule".to_string();
    reg.insert(ws)
}

fn identity(pid: u32, created: u64) -> SupervisorIdentity {
    SupervisorIdentity { pid, created }
}

fn phase_obs(phase: Phase, supervisor: SupervisorIdentity) -> Observation {
    Observation::Phase { phase, supervisor, run: None }
}

#[test]
fn a_resting_rows_last_run_cannot_qualify_its_binding() {
    let supervisor = identity(1, 100);
    let ws = seeded_capsule_row(supervisor);
    let run = Some(uuid::Uuid::now_v7());
    let report = |phase| observe(&ws, Observation::Phase { phase, supervisor, run });
    observe(&ws, phase_obs(Phase::Ready, supervisor));
    assert_eq!(ws.observed_ready_run(), None);
    report(Phase::Ready);
    assert_eq!(ws.observed_ready_run(), run);
    report(Phase::EndedNoRespawn);
    assert_eq!(ws.observed_ready_run(), None);
}

#[test]
fn begin_supervisor_epoch_resets_phase_run_and_failures() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    assert_eq!(ws.phase(), Phase::Stopped, "a fresh epoch starts Stopped");
    observe(&ws, phase_obs(Phase::Ready, a));
    assert_eq!(ws.phase(), Phase::Ready);

    ws.begin_supervisor_epoch(identity(2, 200));
    assert_eq!(ws.phase(), Phase::Stopped, "a new epoch resets phase");
}

/// RA blocker 2: judged by identity EQUALITY, never by timestamp -- a same-tick stranger is never "newer."
#[test]
fn a_different_supervisor_is_rejected_even_with_an_equal_or_newer_timestamp() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    observe(&ws, phase_obs(Phase::Ready, a));
    assert_eq!(ws.phase(), Phase::Ready);

    observe(&ws, phase_obs(Phase::Ending, identity(2, 100)));
    assert_eq!(ws.phase(), Phase::Ready, "a same-tick stranger must never be accepted");

    observe(&ws, phase_obs(Phase::Ending, identity(3, 500)));
    assert_eq!(ws.phase(), Phase::Ready, "a newer-timestamped stranger must never be accepted");
}

#[test]
fn unreachable_needs_two_consecutive_failed_rounds() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    observe(&ws, phase_obs(Phase::Ready, a));
    assert_eq!(ws.phase(), Phase::Ready);

    observe(&ws, Observation::Failed);
    assert_eq!(ws.phase(), Phase::Ready, "a single failed round must not move the phase");

    observe(&ws, Observation::Failed);
    assert_eq!(ws.phase(), Phase::Unreachable);

    observe(&ws, phase_obs(Phase::Ready, a));
    observe(&ws, Observation::Failed);
    observe(&ws, phase_obs(Phase::Ready, a));
    observe(&ws, Observation::Failed);
    assert_eq!(ws.phase(), Phase::Ready, "a success between two failures resets the count");
}

/// RA blocker 1: `Terminal` is supervisor-scoped, not run-scoped -- applies regardless of phase/run.
#[test]
fn a_terminal_observation_with_no_run_applies_even_over_ended_no_respawn() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    let v1 = uuid::Uuid::from_u128(1);
    observe(&ws, Observation::Phase { phase: Phase::EndedNoRespawn, supervisor: a, run: Some(v1) });
    assert_eq!(ws.phase(), Phase::EndedNoRespawn);

    observe(&ws, phase_obs(Phase::Terminal, a));
    assert_eq!(ws.phase(), Phase::Terminal, "Terminal must not be hidden behind an EndedNoRespawn latch");
}

#[test]
fn a_terminal_observation_latches_and_only_a_fresh_epoch_clears_it() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    observe(&ws, phase_obs(Phase::Ready, a));
    observe(&ws, phase_obs(Phase::Terminal, a));
    assert_eq!(ws.phase(), Phase::Terminal);

    observe(&ws, phase_obs(Phase::Ready, a));
    assert_eq!(ws.phase(), Phase::Terminal, "terminal latches within its own epoch");
    observe(&ws, Observation::Failed);
    assert_eq!(ws.phase(), Phase::Terminal, "terminal latches across a failed round too");

    // Only a fresh epoch (a new spawn or adoption) clears it.
    let b = identity(2, 200);
    ws.begin_supervisor_epoch(b);
    observe(&ws, phase_obs(Phase::Ready, b));
    assert_eq!(ws.phase(), Phase::Ready);
}

/// `EndedNoRespawn` latches for its RUN within the epoch; a strictly newer run clears it.
#[test]
fn ended_no_respawn_latches_for_its_run() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    let v1 = uuid::Uuid::from_u128(1);
    let v2 = uuid::Uuid::from_u128(2);

    observe(&ws, Observation::Phase { phase: Phase::EndedNoRespawn, supervisor: a, run: Some(v1) });
    assert_eq!(ws.phase(), Phase::EndedNoRespawn);

    observe(&ws, Observation::Phase { phase: Phase::Ready, supervisor: a, run: Some(v1) });
    assert_eq!(ws.phase(), Phase::EndedNoRespawn, "the same run reported again must never clear the latch");

    observe(&ws, Observation::Phase { phase: Phase::Ready, supervisor: a, run: Some(v2) });
    assert_eq!(ws.phase(), Phase::Ready, "a strictly newer run supersedes the latch");
}

/// Addition (a): an empty cell takes the FIRST prover -- and only
/// the first. The rejection half is the same rule RA blocker 2
/// asserts, re-run against the adopting branch to prove the adoption
/// is scoped to `None` and never widens who may claim a claimed row.
#[test]
fn an_empty_cell_adopts_its_first_prover_and_then_judges_strangers() {
    let a = identity(1, 100);
    let ws = unclaimed_capsule_row();
    assert_eq!(ws.current_supervisor(), None, "an unclaimed row has no epoch");

    // Two failed rounds first: an empty cell that is already
    // `Unreachable` must still adopt, and adoption must reset the
    // failure count, exactly as `begin_supervisor_epoch` does.
    observe(&ws, Observation::Failed);
    observe(&ws, Observation::Failed);
    assert_eq!(ws.phase(), Phase::Unreachable);

    observe(&ws, phase_obs(Phase::Ready, a));
    assert_eq!(ws.current_supervisor(), Some(a), "the first prover becomes the epoch");
    assert_eq!(ws.phase(), Phase::Ready);

    observe(&ws, phase_obs(Phase::Ending, identity(2, 100)));
    assert_eq!(ws.phase(), Phase::Ready, "a claimed cell still rejects a stranger");
    assert_eq!(ws.current_supervisor(), Some(a));
}

/// The watchdog's give-up, with its restart budget spent, latches a cell claimed by an earlier supervisor (the last
/// one died before it answered, so no observation can name it); the next start's epoch clears the latch.
#[test]
fn the_watchdogs_give_up_latches_a_claimed_cell_and_a_later_start_clears_it() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    observe(&ws, phase_obs(Phase::Ready, a));
    ws.latch_terminal();
    assert_eq!(ws.phase(), Phase::Terminal);
    assert_eq!(ws.current_supervisor(), Some(a));

    let b = identity(2, 200);
    ws.begin_supervisor_epoch(b);
    observe(&ws, phase_obs(Phase::Ready, b));
    assert_eq!(ws.phase(), Phase::Ready);
}

/// `activation_error` is retained until the next attempt; orthogonal to phase.
#[test]
fn activation_error_is_independent_of_phase_and_clears_on_the_next_attempt() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    assert_eq!(ws.activation_error(), None);

    ws.set_activation_error(Some("capsule spawn failed: boom".to_string()));
    assert_eq!(ws.phase(), Phase::Stopped, "an activation error must never move phase on its own");

    observe(&ws, phase_obs(Phase::Terminal, a));
    assert_eq!(ws.phase(), Phase::Terminal);
    assert_eq!(
        ws.activation_error(),
        Some("capsule spawn failed: boom".to_string()),
        "a phase observation must never clear a pending activation_error -- only the next attempt does"
    );

    ws.set_activation_error(None);
    assert_eq!(ws.activation_error(), None);
}

/// The watch record: a supervisor was told ready iff its watch said so, in the first reply or in a `row.phase` of the
/// same supervisor, never another's; a spawn clears it, and an event with no record names nobody.
#[test]
fn a_supervisor_was_told_ready_only_if_its_watch_said_so() {
    let a = identity(1, 100);
    let b = identity(2, 200);
    let ws = unclaimed_capsule_row();
    let g = ws.spawn_generation();
    assert!(!ws.watch_said_ready(g), "no watch, no record");
    assert!(ws.record_watch(g, a, false));
    assert!(!ws.watch_said_ready(g), "a first reply that said starting");
    ws.note_watch_ready(b);
    assert!(!ws.watch_said_ready(g), "another supervisor's event is not this record's");
    ws.note_watch_ready(a);
    assert!(ws.watch_said_ready(g), "the same supervisor told ready");
    let g = ws.begin_spawn();
    assert!(!ws.watch_said_ready(g), "a spawn clears the record");
    ws.note_watch_ready(a);
    assert!(!ws.watch_said_ready(g), "an event with no record names nobody");
    assert!(ws.record_watch(g, b, true));
    assert!(ws.watch_said_ready(g), "a first reply that said ready");
}

/// A first reply from a round that began before a spawn is refused (it may be the supervisor the spawn replaces), and a
/// reconnect to the same supervisor keeps what its earlier watch told.
#[test]
fn a_first_reply_from_before_a_spawn_is_refused_and_a_reconnect_keeps_ready() {
    let a = identity(1, 100);
    let b = identity(2, 200);
    let ws = unclaimed_capsule_row();
    let before = ws.spawn_generation();
    assert!(ws.record_watch(before, a, true));
    assert!(ws.record_watch(before, a, false), "the same supervisor again");
    assert!(ws.watch_said_ready(before), "a reconnect's first reply said starting and erased ready");
    assert!(ws.record_watch(before, b, false), "another supervisor's reply starts its own record");
    assert!(!ws.watch_said_ready(before));

    let after = ws.begin_spawn();
    assert_ne!(before, after);
    assert!(!ws.record_watch(before, a, true), "a reply that round began before the spawn repopulated the cleared record");
    assert_eq!(ws.watched(), None);
    assert!(ws.record_watch(after, a, false));
}

/// An exit is adopted only by the generation it was watched under, and only while nothing owns the row: after a spawn
/// the exit was already handled (by the watchdog of the spawn that replaced it).
#[test]
fn an_exit_is_adopted_only_at_the_generation_it_was_watched_under() {
    let ws = unclaimed_capsule_row();
    let watched_under = ws.spawn_generation();
    assert!(super::exit_is_unhandled(&ws, watched_under));
    ws.set_watchdog_owner(7);
    assert!(!super::exit_is_unhandled(&ws, watched_under), "a watchdog owns the row");
    ws.clear_watchdog_owner_if(7);
    assert!(super::exit_is_unhandled(&ws, watched_under));
    ws.begin_spawn();
    assert!(!super::exit_is_unhandled(&ws, watched_under), "a spawn has replaced the supervisor whose exit this was");
}

/// With no wake sent, a fence file that appears under a running observer is still found: the observer's own wait rule,
/// not a settle's wake, ends its wait on an absent fence.
#[tokio::test]
async fn a_fence_that_appears_without_a_wake_is_observed() {
    use crate::rows::run::observer::ensure_running;
    let _serial = crate::paths::ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _env = ["XDG_STATE_HOME", "LOCALAPPDATA"].map(crate::paths::EnvGuard::capture);
    let state = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_STATE_HOME", state.path());
    std::env::set_var("LOCALAPPDATA", state.path());
    let registry = Workspaces::new();
    let ws = registry.insert(Workspace::from_label(
        "fence-appears",
        PathBuf::from("/tmp/sot-fence-appears"),
        false,
        "none".to_string(),
        String::new(),
        String::new(),
    ));
    ensure_running(&registry, &ws);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(ws.phase(), Phase::Stopped, "no fence file: never started");

    let root = sot_platform::host::state_dir::sot_state_dir().expect("a state root");
    let dir = crate::rows::spawn::state_root::state_dir_for(&root, &ws.workspace_id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(sot_capsule::supervisor::fence::supervisor_lock_path(&dir), b"").unwrap();
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    while ws.phase() != Phase::Unreachable && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(ws.phase(), Phase::Unreachable, "a fence file with nothing answering reads unreachable within 10 s");
}

/// A supervisor whose process ended is not answering, whatever its last report said: a rest does not outlive it. A
/// `terminal` mark does (the watchdog or the next start owns it), and a new supervisor's first report begins its epoch.
#[test]
fn a_supervisor_that_is_gone_reads_unreachable_over_a_rest_but_not_over_terminal() {
    let a = identity(1, 100);
    let ws = seeded_capsule_row(a);
    let r1 = uuid::Uuid::from_u128(1);
    observe(&ws, Observation::Phase { phase: Phase::EndedNoRespawn, supervisor: a, run: Some(r1) });
    assert_eq!(ws.phase(), Phase::EndedNoRespawn);
    observe(&ws, Observation::Gone);
    assert_eq!(ws.phase(), Phase::Unreachable, "the rest ended with its supervisor");

    let b = identity(2, 200);
    ws.begin_supervisor_epoch(b);
    observe(&ws, phase_obs(Phase::Terminal, b));
    observe(&ws, Observation::Gone);
    assert_eq!(ws.phase(), Phase::Terminal, "a terminal mark outlives its supervisor");
}

/// Each report's input time reaches its row, through a watch's first reply (which is how a restarted daemon learns it)
/// and through an event, and the row holds what its supervisor last reported: a later report with an earlier second
/// replaces a later one (a wall clock that was ahead for one input), and a report with none, from a supervisor older
/// than the field or one that has taken no input yet, changes nothing. The list's `active_at` counts it. A report that
/// repeats the phase and the run, which is all a daemon older than the field reads of an input report, leaves the phase
/// cell as it was.
#[test]
fn a_row_holds_the_input_time_its_supervisor_last_reported() {
    use sot_capsule::attach_client::supervisor_client::StatusReport;
    let stamp = crate::comm::registry::registry::iso8601_utc_from_secs;
    let a = identity(1, 100);
    let ws = unclaimed_capsule_row();
    let created = u64::try_from(ws.created).unwrap();
    let report = |input_at| StatusReport { pid: a.pid, created: a.created, phase: sot_capsule::SupervisorPhase::Ready, run: None, input_at };
    let generation = ws.spawn_generation();

    assert!(super::feed_first(&ws, generation, a, &report(None)), "an older supervisor's first reply");
    assert_eq!((ws.input_at(), ws.active_at("")), (0, stamp(created)), "no input time: the row's creation, as before");
    assert_eq!(ws.phase(), Phase::Ready);

    assert!(super::feed_first(&ws, generation, a, &report(Some(created + 100))), "a first reply that carries one");
    assert_eq!((ws.input_at(), ws.active_at("")), (created + 100, stamp(created + 100)));
    super::feed_event(&ws, a, &report(Some(created + 200)));
    assert_eq!((ws.input_at(), ws.active_at("")), (created + 200, stamp(created + 200)));
    assert_eq!(ws.phase(), Phase::Ready, "the same phase and run, told again");

    super::feed_event(&ws, a, &report(None));
    assert!(super::feed_first(&ws, generation, a, &report(None)), "a reconnect to a supervisor with none");
    assert_eq!(ws.input_at(), created + 200, "a report with no input time changes nothing");
    assert_eq!(ws.active_at(&stamp(created + 300)), stamp(created + 300), "a newer work-state stamp is still the newest");
    assert_eq!(ws.active_at(&stamp(created + 150)), stamp(created + 200));

    // The supervisor's clock was three hours ahead for one input; its next report, with the clock right, is the row's.
    super::feed_event(&ws, a, &report(Some(created + 3 * 3600)));
    super::feed_event(&ws, a, &report(Some(created + 230)));
    assert_eq!((ws.input_at(), ws.active_at("")), (created + 230, stamp(created + 230)), "the last report is the row's time");

    // A first reply from a round that began before a spawn is refused, and feeds nothing.
    ws.begin_spawn();
    assert!(!super::feed_first(&ws, generation, a, &report(Some(created + 900))));
    assert_eq!(ws.input_at(), created + 230);
}
