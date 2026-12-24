//! The comm wake (0031 B3): the daemon's one way of telling a row it has mail.
//!
//! Every [`TICK`] each capsule row with a declared handle is checked. If its
//! `inbox/<h>.jsonl` holds lines past `read/<h>.cursor` that are new since the
//! last wake, and the row sits at a free prompt, the row is typed
//! [`WAKE_LINE`] and Enter. A row the daemon cannot type into (not a capsule,
//! not Ready, attach fails, no wake predicate for its agent) counts as no row:
//! it is skipped and tried again next tick; its end-of-turn check still reads
//! the mail. This module only READS the inbox and cursor. A Codex row is never
//! typed into: its wake is a request through Codex's own queue ([`codex`]),
//! and everything below this paragraph is about a row that is typed into.
//!
//! A working row keeps its input box live with the cursor at the prompt, so
//! one frame cannot tell it from a row at rest. The screen is told apart by
//! holding: a row is typed into only if the rows through the input box's lower
//! rule stay identical for [`STILL_FOR`] (a working row's spinner, always above
//! the box, redraws several times a second). The rows below the box are not
//! watched: Claude Code draws a background-agent footer there that ticks every
//! second at rest.
//! A row whose registry entry carries a `stop_at` mark under [`STOP_HOOK_BOUND`]
//! old is running its Stop hook, which shows a free, still prompt; once the mark
//! has landed the row is skipped, asked before the hold and again after it. The
//! hook's 1 s lock wait bounds the lock, not the write; the mark lands about
//! 0.13 s after the hook starts on Linux, inside the 1.5 s hold, but that is not
//! guaranteed.
//! The prompt glyph is `❯`, or on Windows either `❯` or `>` (Claude Code's
//! fallback when its unicode check fails, which on Windows depends on the
//! environment). On both OSes the line sits directly between the input box's
//! two rules and the glyph is followed by U+00A0, the main prompt's own mark
//! (menus and dialog inputs draw an ASCII space); on Windows a bare glyph also
//! counts until the NBSP is shown to survive ConPTY (`NBSP_ON_WINDOWS`). A row at rest whose
//! rows through the box never hold still (a live clock, an animation) is never woken, and neither is a row
//! whose Stop ended without `stop` (Esc, an API error, a killed hook) for at most
//! the bound + 1 s + [`TICK`] + [`STILL_FOR`]; this fails closed and its end-of-turn check still reads the mail.
//! The converse fails open: a working row with no fresh mark (no hooks, the mark
//! not written or not yet landed, a hook run past the bound, a mark more than 1 s ahead (a backward
//! clock step)) whose rows through the box hold still
//! for [`STILL_FOR`] is typed into, and the line lands as a queued message.
//! A permission menu is not free by construction (its options use an ASCII
//! space and it is never boxed), though it holds still. The menu fixtures are
//! synthetic (built from the bundle's layout; no menu screen has been
//! captured), and this assumes the cursor follows focus into a dialog. The Windows-only gap:
//! while the NBSP is not required there, an agents-view task box with an empty
//! placeholder (a voice state) reads free. Known test gap: no test covers
//! `check_row`'s registry-then-clock order; reversing it passes every test, and a test that does not flake needs a
//! hold point between the registry read and the clock read.
//!
//! Nothing but spaces may follow the NBSP, and the free test reads the cursor's row with dim cells blank
//! (`screen::free_test_lines`): Claude Code draws its suggestion and placeholders dim, so they read empty,
//! while a typed draft is not dim and reads not free wherever its cursor sits. The input must reach the main
//! agent: no agents panel below the box, or a panel with no panel cursor and its one dot on main
//! ([`panel_refusal`]); Claude Code's footer is not read. A line wider than the pane wraps, and the gate before Enter
//! reads it across its rows ([`holds_wrapped`]). A row with unread mail that the wake refuses for [`REFUSED_FOR`] gets one log line per run of
//! refusals, naming its handle, the reason, the line above the prompt and the cursor's row as the gate read it ([`cursor_row_trace`]). Known limits: a suggestion drawn by color rather than dim reads as a draft, and so does every
//! suggestion on Windows until a screen read shows SGR 2 survives ConPTY; a statusline that draws `●` or `◯`
//! below the box refuses the row; with no panel nothing below the box is checked, so a view of another agent
//! or a focus off the input that drew no panel would read free (every captured view draws the panel); with agent view on, a
//! focus on the panel that draws nothing reads free ([`panel_refusal`]).
//! Enter goes only after a screen read shows the typed line alone in main's input box ([`typed_refusal`]), which the
//! wake waits up to [`OP_BUDGET`] for after typing; otherwise no Enter goes, the
//! attempt counts as the wake (within one daemon run the line is not typed again before [`REPEAT_AFTER`]) and owes its Enter, and a warning names
//! it. A later tick ([`Decision::Complete`]) sends Enter alone, never typing, once the first frame and the live screen after the hold both show just the wake line in main's box.
//! The attempt takes the pen before its hold, so a key typed after the take takes the pen back and the typing is
//! refused, and a key typed before it shows inside the hold. A key typed after the wake's text and before its Enter
//! lands after the wake line: the Enter is refused (the pen is no longer the wake's), or the gate withholds it because
//! the box is more than the line. Nothing guards the window between the gate's read and the Enter: a dialog
//! or permission prompt drawn in it receives the Enter. A later wake refuses for whatever the screen then
//! shows, and the refusal streak logs it.
//! The owed Enter outlives the mail: a line left in main's box is the wake's to finish however the mail is read (the
//! Stop hook, or `comm-poll.sh` by hand), and the agent then runs `comm-poll.sh` and finds nothing new. While mail is
//! unread the debt lasts until [`REPEAT_AFTER`]; once it is read, until that Enter goes or main's box reads empty
//! [`REPEAT_AFTER`] or more after the typing ([`line_gone`]; sooner, an empty box may be an echo still to come). A box
//! that holds anything but just the line gets nothing and is looked at again every tick, as a row with unread mail is.
//! Known gap (Windows): the typed line has failed to read alone in main's box within [`OP_BUDGET`] of the typing, though
//! a later read of the same row matched it; no Windows screen of a box holding typed text has been captured, so whether
//! the echo came late or something else shared the row is not known. The warning now carries the row the gate read
//! ([`cursor_row_trace`]), so a Windows log shows what the box held. A later tick sends the Enter once the row rests
//! with just the line in the box.
//!
//! A text write that fails after it may have landed (any phase but a stale `input` refusal) is treated as typed: the
//! line is owed its Enter and is not typed again, so a write that was lost for good costs the row its wake until
//! [`REPEAT_AFTER`], read inbox or not (the Complete bound, [`line_gone`]). An Enter refused as stale (another controller took the pen
//! after the typing) wrote nothing, so the line still owes it; so does an Enter whose delivery is unknown, since one
//! that landed leaves the box empty, which a Complete tick never sends Enter to.
//! Enter alone also goes to a box that holds exactly the wake line for another reason: a line recalled from history with Up or returned to the box by Esc, once it has held still for
//! [`STILL_FOR`]. The check cannot tell it from a line the wake left (it never reads the cursor column).
//!
//! "Last woken" lives in the tick task's memory, never on disk, so a daemon
//! restart wakes every row with unread mail once, at its first free prompt, and forgets an owed Enter. So a row with
//! its mail read gets one boot look on its row's first Ready tick of a run ([`check_row`]): a box that holds exactly the
//! wake line ([`Prompt::HoldsLine`]) is sent Enter alone, as a Complete tick does; any other box is left alone and the
//! row is not attached for this reason again. A row not yet Ready (the daemon re-adopts its rows at boot) or that cannot
//! be read keeps the look pending, and says so once in the log; a screen that is not a free prompt (a dialog, a draft)
//! or a `stop_at` mark under a minute old ends the look, and says so.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::rows::run::headless::HeadlessError;
use crate::rows::Workspaces;

mod attempt;
mod codex;
pub(crate) mod reasons;
pub(crate) use codex::{binding as codex_binding, not_woken_by_mail};
pub(crate) mod screen;
mod unread;

use attempt::{wake_if_free, Owed};
pub(crate) use attempt::{type_if_free, WakeOutcome};
use screen::{prompt_glyphs, prompt_of, Prompt};
use unread::scan;

pub const TICK: Duration = Duration::from_secs(2);

/// The tick the daemon runs at: [`TICK`], or `SOT_TEST_WAKE_TICK_MS` milliseconds for the test that reads the mark's bound,
/// read once per process; unset in every real deployment.
pub fn tick() -> Duration {
    static OVERRIDE_MS: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let ms = *OVERRIDE_MS.get_or_init(|| std::env::var("SOT_TEST_WAKE_TICK_MS").ok().and_then(|s| s.parse().ok()));
    ms.map_or(TICK, Duration::from_millis)
}
/// Mail still unread this long after a wake gets one more line.
const REPEAT_AFTER: Duration = Duration::from_secs(600);
/// A row with unread mail, or owed an Enter, that the wake has refused this long is logged, once per run of refusals,
/// so a prompt the free test does not recognise is not silent.
const REFUSED_FOR: Duration = Duration::from_secs(60);
/// A session at rest (no turn running) with unread mail that the daemon has typed no wake for this long without a break is
/// marked in `workspace.list` ([`Workspace::mail_withheld`]) and named by `sotd status`, whatever refused the wake: a
/// prompt being written is not a stray key, and one that stays two minutes is. `SOT_TEST_WITHHELD_AFTER_MS` shortens it
/// for tests, read once per process; unset in every real deployment.
const WITHHELD_AFTER: Duration = Duration::from_secs(120);

fn withheld_after() -> Duration {
    static OVERRIDE_MS: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let ms = *OVERRIDE_MS.get_or_init(|| std::env::var("SOT_TEST_WITHHELD_AFTER_MS").ok().and_then(|s| s.parse().ok()));
    ms.map_or(WITHHELD_AFTER, Duration::from_millis)
}
/// A Complete tick's refusal when main's box is empty: the line has not drawn yet, or has gone.
const LINE_NOT_SHOWN: &str = "the typed wake line has not shown";
/// The Stop hook's longest run (its auditor call is capped at 45 s; Codex kills the hook at 10 s). A row whose
/// registry entry carries a `stop_at` mark at most this old is running its Stop hook and is not typed into; an
/// older mark is a Stop that never ended (Esc, an API error, a killed hook).
const STOP_HOOK_BOUND: Duration = Duration::from_secs(60);
const WAKE_LINE: &str = "[sot-comm] you have mail: run comm-poll.sh";
const CONTROLLER_ID: &str = "sot-comm-wake";
const OP_BUDGET: Duration = Duration::from_secs(3);
/// A turn whose only change is a once-a-second counter must change inside the hold even when the screen reaches the daemon ~100 ms late.
const STILL_FOR: Duration = Duration::from_millis(1500);

/// When a handle was last woken: the inbox's complete-line count then.
#[derive(Debug, Clone)]
struct Woken {
    line: u64,
    at: Instant,
    /// The line was typed and no Enter went: a later tick may send Enter alone ([`Decision::Complete`]), never type again.
    enter_owed: bool,
    /// The run the attempt attached to, which is the run whose box holds the line: an attach that names another run
    /// drops the debt.
    run: String,
}

/// One look at `inbox/<h>.jsonl` against `read/<h>.cursor`.
#[derive(Debug, Default, PartialEq, Eq)]
struct Scan {
    /// Complete lines in the inbox.
    total: u64,
    /// Counted lines past the cursor.
    unread: u64,
    /// Counted lines past the cursor AND past the last wake.
    fresh: u64,
    /// The filing time of the newest counted line, read or not, in seconds since the epoch.
    filed: Option<u64>,
}

/// Whether the registry says a turn runs for `handle`: its entry carries the `floor` fact, which a turn's start sets and its
/// end or an interrupt drops (rows' work-state). Any host's entry, as [`stop_hook_running`] reads it.
fn turn_running(registry: &[u8], handle: &str) -> bool {
    serde_json::from_slice::<serde_json::Value>(registry)
        .ok()
        .and_then(|v| v.get("agents")?.get(handle)?.get("floor").map(|f| !f.is_null()))
        .unwrap_or(false)
}

/// Whether the registry says `handle`'s Stop hook is running: its `stop_at` mark is at most [`STOP_HOOK_BOUND`]
/// old and at most 1 s ahead of `now_secs`. The caller takes `now_secs` after reading the registry, so on a steady clock
/// a mark the read saw is never ahead and the 1 s is slack; a mark further ahead (a backward clock step) holds nothing.
/// On a steady clock no mark holds a row past the bound + 1 s (the stamp is cut to the second); a backward step after
/// the stamp extends the hold by the step. Both ends are `%Y-%m-%dT%H:%M:%SZ`, so string order is time order.
fn stop_hook_running(registry: &[u8], handle: &str, now_secs: u64) -> bool {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(registry) else {
        return false;
    };
    let Some(at) = v.get("agents").and_then(|a| a.get(handle)).and_then(|e| e.get("stop_at")).and_then(|s| s.as_str()) else {
        return false;
    };
    let iso = crate::comm::registry::registry::iso8601_utc_from_secs;
    let bound = STOP_HOOK_BOUND.as_secs();
    at >= iso(now_secs.saturating_sub(bound)).as_str() && at <= iso(now_secs + 1).as_str()
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    /// Nothing unread: forget the handle.
    Clear,
    /// Unread, but already woken for it.
    Hold,
    Wake,
    /// The line typed and Enter owed, and the mail read or [`REPEAT_AFTER`] not yet passed: only Enter alone may be sent.
    Complete,
}

fn decide(s: &Scan, woken: Option<&Woken>, now: Instant) -> Decision {
    // An owed Enter outlives the mail: a line left in main's box stays there however the mail is read.
    if woken.is_some_and(|w| w.enter_owed && (s.unread == 0 || now.duration_since(w.at) < REPEAT_AFTER)) {
        Decision::Complete
    } else if s.unread == 0 {
        Decision::Clear
    } else if s.fresh > 0 || woken.map_or(true, |w| now.duration_since(w.at) >= REPEAT_AFTER) {
        Decision::Wake
    } else {
        Decision::Hold
    }
}

/// Codex has its own queue on both platforms. Only other agents need a prompt glyph.
fn can_wake(agent: &str, windows: bool) -> bool {
    agent == "codex" || !prompt_glyphs(agent, windows).is_empty()
}

/// The tick. Runs forever; started once from `server::run`.
pub async fn run(comm_home: PathBuf, state_root: PathBuf, workspaces: Workspaces, period: Duration) {
    let mut woken: HashMap<String, Woken> = HashMap::new();
    let mut streaks: HashMap<String, Streak> = HashMap::new();
    // Handles already given their one boot look ([`check_row`]), and those whose look is waiting on the row (logged once).
    let mut looked: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut waiting: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut codex = codex::Rows::default();
    let mut tick = tokio::time::interval(period);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tick.tick().await;
        // A test's hold point: no row is looked at, and every look of the tick before has ended.
        sot_platform::hold_point_async!("comm.wake.tick");
        let rows = workspaces.list();
        let mut checks = Vec::new();
        for ws in rows {
            let handle = crate::rows::handle::declared_handle(&ws);
            if handle.is_empty() || ws.runtime != "capsule" {
                continue;
            }
            let agent = ws.agent();
            let state_dir = crate::rows::spawn::state_root::state_dir_for(&state_root, &ws.workspace_id);
            if agent == "codex" {
                // Never typed into: its wake is a request through Codex's own queue, off the tick ([`codex`]).
                codex.tick(&comm_home, &handle, state_dir, ws).await;
                continue;
            }
            if ws.shown_phase() != crate::rows::workspace::Phase::Ready.as_wire_str() {
                row_ended(&ws, &mut streaks, &handle);
            }
            let home = comm_home.clone();
            let prior = woken.get(&handle).cloned();
            let (h, row) = (handle.clone(), ws.clone());
            let first = !looked.contains(&handle);
            // Concurrent: each wake holds the screen for STILL_FOR, so N rows
            // with mail cost one hold per tick, not N.
            checks.push((handle, ws, tokio::task::spawn_blocking(move || check_row(&home, &h, &row, &state_dir, &agent, prior, first))));
        }
        for (handle, ws, check) in checks {
            if let Ok(step) = check.await {
                match &step {
                    Step::Looked | Step::Woke(_) => {
                        looked.insert(handle.clone());
                    }
                    Step::LookPending(why) if waiting.insert(handle.clone()) => {
                        tracing::info!(handle = %handle, "comm wake: boot look waits: {why}");
                    }
                    _ => {}
                }
                settle_row(&ws, &mut woken, &mut streaks, &handle, step, Instant::now());
                // A test's hold point: the tick's decision for this row is done (counted, to prove an absence).
                sot_platform::hold_point_async!("comm.wake.looked", handle);
            }
        }
        // A direct page reply a busy row holds gets the same tick, through the same gate and its per-row exclusion.
        crate::rows::ops::page_reply::release(&workspaces).await;
    }
}

enum Step {
    Clear,
    Skip,
    /// The boot look is done, however it ended: forget the row as [`Step::Clear`] does, and look no more.
    Looked,
    /// The boot look could not be made (the row is not Ready, or could not be read): try again next tick.
    LookPending(&'static str),
    Woke(Woken),
    /// The screen was not a free prompt, or did not hold still.
    Refused(Refusal),
}

/// Why the wake did not type into a row with mail: a [`prompt_of`] reason, `stop hook running`, `moved during the
/// hold` or `text not confirmed`, the line above the cursor's row (the box's top border, when there is a box), and the
/// cursor's row as the gate read it ([`cursor_row_trace`]).
#[derive(Debug)]
struct Refusal {
    reason: &'static str,
    border: String,
    /// An unconfirmed text write's phase and error text. Warned at once, once per streak: a write that keeps failing
    /// is tried again every tick.
    detail: Option<String>,
    row: String,
    /// Whether this refusal counts toward the mark ([`Streak::unwoken_since`]): mail is unread and no turn runs. A Complete
    /// tick for a line owed its Enter can be refused with the mail already read, and a working session reads its mail at
    /// the turn's end.
    counts: bool,
}

/// A row with mail that the wake keeps refusing: when the run of refusals began, and whether its one line is out.
struct Streak {
    since: Instant,
    logged: bool,
    /// Whether this streak's unconfirmed-write warning is out.
    warned: bool,
    /// When the first refusal of the current run of them that counted came in ([`Refusal::counts`]); cleared by a refusal that
    /// does not count (the mail read, a turn running), and with the streak by a typed wake or a read inbox.
    unwoken_since: Option<Instant>,
    /// The latest refusal's reason, the one the mark and `sotd status` give.
    reason: &'static str,
}

/// The reason the wake has been refused for, once it has been for [`withheld_after`] without a break.
fn withheld(streaks: &HashMap<String, Streak>, handle: &str, now: Instant) -> Option<&'static str> {
    let s = streaks.get(handle)?;
    s.unwoken_since.filter(|at| now.duration_since(*at) >= withheld_after()).map(|_| s.reason)
}

/// A row that is not Ready (its session ended or its agent restarts) keeps no count and no mark.
fn row_ended(ws: &crate::rows::Workspace, streaks: &mut HashMap<String, Streak>, handle: &str) {
    if let Some(s) = streaks.get_mut(handle) {
        s.unwoken_since = None;
    }
    ws.set_mail_withheld(None);
}

/// One row's tick result into the task's memory and the row's mark.
fn settle_row(ws: &crate::rows::Workspace, woken: &mut HashMap<String, Woken>, streaks: &mut HashMap<String, Streak>, handle: &str, step: Step, now: Instant) {
    settle(woken, streaks, handle, step, now);
    ws.set_mail_withheld(withheld(streaks, handle, now));
}

/// One row's tick result into the task's memory. A wake or a read inbox ends the row's refusal streak.
fn settle(woken: &mut HashMap<String, Woken>, streaks: &mut HashMap<String, Streak>, handle: &str, step: Step, now: Instant) {
    match step {
        Step::Clear | Step::Looked => {
            woken.remove(handle);
            streaks.remove(handle);
        }
        Step::Woke(w) => {
            streaks.remove(handle);
            woken.insert(handle.to_string(), w);
        }
        Step::Refused(r) => {
            let s = streaks.entry(handle.to_string()).or_insert(Streak { since: now, logged: false, warned: false, unwoken_since: None, reason: "" });
            if r.counts {
                s.unwoken_since.get_or_insert(now);
                s.reason = r.reason;
            } else {
                s.unwoken_since = None;
            }
            if let (Some(detail), false) = (&r.detail, s.warned) {
                s.warned = true;
                tracing::warn!(handle = %handle, border = ?r.border, "comm wake: {} ({detail})", r.reason);
            }
            if !s.logged && now.duration_since(s.since) >= REFUSED_FOR {
                s.logged = true;
                tracing::info!(handle = %handle, reason = ?r.reason, border = ?r.border, row = ?r.row, "comm wake: a row with unread mail or an unsent wake line keeps refusing the wake");
            }
        }
        Step::Skip | Step::LookPending(_) => {}
    }
}

/// `first` is the handle's first tick in this daemon run. A row with its mail read gets one boot look then, a Complete
/// tick that forgets the row afterwards however it ends: the daemon's memory of an owed Enter did not survive the
/// restart, so a wake line left typed in main's box is sent its Enter alone ([`Prompt::HoldsLine`]) and any other box
/// is left alone and not looked at again for this reason. While the row is not Ready or cannot be read the look stays
/// pending ([`Step::LookPending`]) and the next tick is `first` again; once it is made, [`Step::Looked`].
/// The row is told of its newest mail whatever comes of the look, and a row that cannot be woken is told that alone.
fn check_row(home: &Path, handle: &str, row: &crate::rows::Workspace, state_dir: &Path, agent: &str, prior: Option<Woken>, first: bool) -> Step {
    let s = scan(home, handle, prior.as_ref().map_or(0, |w| w.line));
    row.note_mail(s.filed);
    if !can_wake(agent, cfg!(windows)) {
        return Step::Skip;
    }
    let look = first && prior.is_none() && s.unread == 0;
    let decision = if look { Decision::Complete } else { decide(&s, prior.as_ref(), Instant::now()) };
    let complete = match decision {
        Decision::Clear => return Step::Clear,
        Decision::Hold => return Step::Skip,
        Decision::Wake => false,
        Decision::Complete => true,
    };
    // Only a Ready row is typed into: a row whose agent has ended can still
    // show a prompt-shaped last screen. (Nothing on the wake path restarts a
    // row; `wake_if_free` only attaches.)
    let ready = crate::rows::workspace::Phase::Ready.as_wire_str();
    if crate::rows::run::probe::phase_of(state_dir) != ready {
        if look {
            return Step::LookPending("the row is not Ready");
        }
        return Step::Skip;
    }
    let seen: std::cell::RefCell<(Option<&'static str>, String)> = Default::default();
    let free = |l: &[String], c: Option<(u16, u16)>, a: &str, completes: bool| -> Option<Prompt> {
        // The registry, then the clock: a mark the read sees was stamped no later than `now`.
        let registry = crate::comm::registry::registry::read_registry_fresh(&home.join("registry.json")).unwrap_or_default();
        let now = crate::comm::registry::registry::unix_now_secs();
        let prompt = prompt_of(l, c, a, cfg!(windows), WAKE_LINE);
        let reason = match prompt {
            Err(reason) => Some(reason),
            // A Complete tick sends Enter to a line already in the box; an empty box is not its business.
            Ok(Prompt::Empty) if completes => Some(LINE_NOT_SHOWN),
            Ok(_) => stop_hook_running(&registry, handle, now).then_some("stop hook running"),
        };
        let border = c.and_then(|(row, _)| l.get((row as usize).checked_sub(1)?)).cloned().unwrap_or_default();
        *seen.borrow_mut() = (reason, border);
        prompt.ok().filter(|_| reason.is_none())
    };
    // A boot look owes the run it finds; a tick owes the run its line was typed into.
    let owed = complete.then(|| Owed { run: prior.as_ref().filter(|w| w.enter_owed).map(|w| w.run.as_str()), mail_unread: s.unread > 0 });
    let out = wake_if_free(state_dir, CONTROLLER_ID, handle, WAKE_LINE, owed, &free, agent, STILL_FOR, OP_BUDGET);
    let seen = seen.take();
    let (out, run) = match out {
        Ok(attempted) => (Ok(attempted.outcome), attempted.run),
        Err(e) => (Err(e), String::new()),
    };
    if look {
        if let Some(why) = boot_look_pending(&out) { return Step::LookPending(why); }
        match (&out, seen.0) {
            (Ok(_), Some(reason)) if reason != LINE_NOT_SHOWN => tracing::info!(handle, reason, "comm wake: boot look left main's box alone"),
            _ => {}
        }
        return Step::Looked;
    }
    if line_gone(&s, prior.as_ref(), seen.0, Instant::now()) {
        tracing::info!(handle, "comm wake: main's input box is empty and the mail is read; the unsent wake line is no longer owed its Enter");
        return Step::Clear;
    }
    let mut step = step_of(handle, out, &run, seen, s.total, Instant::now());
    if let Step::Refused(r) = &mut step {
        let registry = crate::comm::registry::registry::read_registry_fresh(&home.join("registry.json")).unwrap_or_default();
        r.counts = s.unread > 0 && !turn_running(&registry, handle);
    }
    step
}

// Contention is not a look at the box: keep the boot completion pending until an attempt can read it.
fn boot_look_pending(out: &Result<WakeOutcome, HeadlessError>) -> Option<&'static str> {
    match out {
        Err(_) => Some("the row could not be read"),
        Ok(WakeOutcome::NotFree { reason: "another typing on this row", .. }) => Some("another typing on this row"),
        _ => None,
    }
}

/// Whether a Complete tick that found main's box empty ([`LINE_NOT_SHOWN`]) ends the debt: the mail is read and
/// [`REPEAT_AFTER`] has passed since the typing, so the line has gone (sent or cleared by hand, or never drawn). Sooner,
/// an empty box may be an echo still to come; while mail is unread, [`decide`] bounds the debt.
fn line_gone(s: &Scan, prior: Option<&Woken>, reason: Option<&str>, now: Instant) -> bool {
    s.unread == 0 && reason == Some(LINE_NOT_SHOWN) && prior.is_some_and(|w| w.enter_owed && now.duration_since(w.at) >= REPEAT_AFTER)
}

/// What one wake attempt means for the row. A line that was typed counts as the wake whether or not Enter followed or
/// was confirmed (ADR 0049: one line per batch): typing it again would repeat it wherever focus went, or send it twice.
/// One typed without Enter is owed it (`enter_owed`): a later tick sends Enter alone once the line shows alone ([`Decision::Complete`]).
/// A text write refused as stale (phase `input`, nothing written) is a refusal, decided by the next tick's screen read
/// and warned once per streak ([`settle`]); any other text-write failure may have landed, so it counts as typed and
/// owes its Enter ([`WakeOutcome::TextUnknown`]). An Enter refused as stale wrote nothing, so it is owed
/// ([`WakeOutcome::EnterRefused`]), and so is one whose delivery is unknown: if it was lost the line is still in the box.
/// An Enter owed for another run's box, with no mail unread, is over ([`WakeOutcome::RunChanged`]).
/// An attach or checkpoint failure is no row this tick.
fn step_of(handle: &str, out: Result<WakeOutcome, HeadlessError>, run: &str, seen: (Option<&'static str>, String), total: u64, now: Instant) -> Step {
    let (reason, border) = seen;
    match out {
        Ok(WakeOutcome::Woke) => Step::Woke(Woken { line: total, at: now, enter_owed: false, run: run.to_string() }),
        Ok(WakeOutcome::NotFree { row, reason: attempt_reason, .. }) => Step::Refused(Refusal { reason: reason.unwrap_or(attempt_reason), border, detail: None, row, counts: false }),
        Ok(WakeOutcome::TypedNoEnter { reason, border, row }) => {
            tracing::warn!(handle, border = ?border, row = ?row, "comm wake: typed the line but it did not show in main's input box ({reason}); no Enter sent");
            Step::Woke(Woken { line: total, at: now, enter_owed: true, run: run.to_string() })
        }
        Ok(WakeOutcome::TextUnknown { detail }) => {
            tracing::warn!(handle, border = ?border, "comm wake: text not confirmed ({detail}); the line may have landed, so it is not typed again and its Enter is owed");
            Step::Woke(Woken { line: total, at: now, enter_owed: true, run: run.to_string() })
        }
        Ok(WakeOutcome::EnterRefused { detail }) => {
            tracing::warn!(handle, border = ?border, "comm wake: Enter refused ({detail}); the line was typed, so it is not typed again and its Enter is owed");
            Step::Woke(Woken { line: total, at: now, enter_owed: true, run: run.to_string() })
        }
        Ok(WakeOutcome::Unconfirmed { step: "enter", detail }) => {
            tracing::warn!(handle, border = ?border, "comm wake: enter not confirmed ({detail}); the line was typed, so it is not typed again and its Enter is owed");
            Step::Woke(Woken { line: total, at: now, enter_owed: true, run: run.to_string() })
        }
        // Another run's box owes nothing, and no mail is unread: the debt is over.
        Ok(WakeOutcome::RunChanged) => Step::Clear,
        Ok(WakeOutcome::Unconfirmed { detail, .. }) => Step::Refused(Refusal { reason: "text not confirmed", border, detail: Some(detail), row: String::new(), counts: false }),
        Err(e) => {
            tracing::debug!(handle, phase = e.phase, detail = %e.detail, "comm wake: row not typeable this tick");
            Step::Skip
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
