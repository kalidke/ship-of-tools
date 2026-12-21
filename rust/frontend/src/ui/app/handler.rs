//! The event loop's callbacks: `impl ApplicationHandler for App` (resumed, window_event, about_to_wait, new_events).

use super::*;
use crate::ui::input::mouse::{cursor_moved, mouse_input, mouse_wheel};
use crate::ui::input::keypress::keyboard_input;

impl ApplicationHandler for App {
    #[cfg(target_os = "macos")]
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // A native Quit bypasses request_quit. Preserve a leave already chosen through that dispatcher.
        if self.state.as_ref().is_some_and(|state| !state.should_exit) {
            native_close(&self.leases);
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let evt_rx = match self.evt_rx.take() {
            Some(rx) => rx,
            None => {
                tracing::error!("evt_rx already consumed");
                event_loop.exit();
                return;
            }
        };
        match State::new(event_loop, evt_rx, &self.cli, self.conns.clone(), self.leases.clone(), self.wake.clone()) {
            Ok(mut state) => {
                state.exit_deadline = self.deadline.clone();
                // Spawn one transport task per host once the window exists,
                // each waking it through `wake` on incoming frames (ADR 0042 L2a). Every
                // host's sender clones the same `evt_tx` — fan-in, tagged at
                // each transport's own send, not through a forwarding task.
                if let (Some(rt), Some(evt_tx), Some(transports)) = (
                    self.rt.as_ref(),
                    self.evt_tx.take(),
                    self.pending_transports.take(),
                ) {
                    crate::net::hosts::spawn_transports(rt, transports, &evt_tx, &state.wake, &state.leases, &mut state.hosts);
                    // ADR 0035: spawn the proxy manager whenever there's a
                    // runtime at all (i.e. at least one host connection is
                    // configured) — the manager just waits for listeners and
                    // costs nothing idle. It arms per port only when THAT
                    // port's owning host actually connects remotely and
                    // advertises the proxy, gated at ensure-time by
                    // the proxied hosts (per host, set from each host's
                    // own Connected evt), NOT the CLI shape. Each listener now
                    // carries its own target daemon address + token
                    // (`ensure_proxy_for_url` resolves both from
                    // `host_resolved_dial`/`host_transports` for the row's
                    // OWNING host), so the manager itself no longer bakes in
                    // one daemon address — the ADR 0042 L2a "tied to the CLI
                    // `--tcp` flag alone, default_host only" scope note is
                    // superseded: per-host proxying for every other host is
                    // now in scope (this is the cross-host figure fix). The
                    // manager owns the async accept loop; the GPU thread hands
                    // it synchronously-bound listeners so a port is listening
                    // before the browser launches.
                    let (ltx, lrx) = tokio::sync::mpsc::unbounded_channel();
                    crate::pages::spawn_proxy_manager(rt, lrx);
                    state.proxies.start_manager(ltx);
                }
                // If `--start-mode modules` was set, queue a project.scan
                // request now so the chrome's initial render is the
                // unified Modules/Types tree. Mostly for `--capture`,
                // where we can't inject `m` mid-run.
                if state.nav.mode() == Mode::Modules {
                    let generation = state
                        .next_project_scan_gen(state.selected.host().clone(), state.selected.workspace_id().clone());
                    if let Err(e) = state.send(OutgoingReq::ProjectScan {
                        workspace_id: state.selected.workspace_id().clone(),
                        generation,
                    }) {
                        tracing::warn!(error = %e, "drop initial project.scan request");
                    }
                }
                state.window.request_redraw();
                // Self-relaunch watcher (ADR 0017): poll for the sentinel
                // file that the build-and-relaunch helper drops. On first
                // sight, flag it and wake the window; `window_event` then
                // exits with code 75 so the supervisor respawns us. A
                // background thread (not the control-flow timer) keeps the
                // interactive `Wait` power profile intact.
                if let Some(sentinel) = relaunch_sentinel_path().filter(|_| !state.ephemeral) {
                    crate::relaunch::spawn_watcher(sentinel, state.relaunch_flag.clone(), state.wake.clone());
                }
                // FE control-command watcher (ADR 0019): poll the fe-commands
                // dir for JSON command files dropped by an in-terminal agent
                // or the user. Parse + enqueue each, delete the file, and wake
                // the window so `window_event` drains the queue on the main
                // thread. Persistent (no break) — unlike the one-shot relaunch
                // watcher above.
                // Both watchers DELETE what they read, so a harness FE would
                // eat the primary FE's relaunch sentinel / control commands —
                // ephemeral instances don't arm them (B8).
                if let Some(cmd_dir) = fe_commands_dir().filter(|_| !state.ephemeral) {
                    let _ = std::fs::create_dir_all(&cmd_dir);
                    spawn_command_watcher(cmd_dir, state.control.producer(), state.wake.clone());
                }
                self.state = Some(state);
            }
            Err(e) => {
                #[cfg(all(test, feature = "test-window-progress"))]
                eprintln!("window-progress not runnable here: native State startup failed: {e}");
                tracing::error!(error = %e, "failed to bring up wgpu surface");
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        relaunch_if_requested(state, event_loop);
        // FE control commands (ADR 0019): drain whatever the watcher enqueued
        // and dispatch on the main thread — same code paths as the keybinds.
        // Cheap no-op when the queue is empty.
        state.drain_fe_commands();
        match event {
            WindowEvent::CloseRequested => {
                // A close draws natively (the leave's notice, a question), so the window is given back before it begins.
                state.home_event(crate::ui::home::Event::CloseRequest);
                state.request_quit(event_loop, ExitReason::WindowClose)
            }
            WindowEvent::Resized(size) => {
                state.resize(size);
                state.persist_resume_state();
                state.window.request_redraw();
            }
            WindowEvent::Moved(_) => {
                state.persist_resume_state();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                state.resize(state.window.inner_size());
                state.window.request_redraw();
            }
            WindowEvent::ModifiersChanged(mods) => {
                // Cache the active modifier state. winit 0.30 doesn't ride
                // modifiers on KeyEvent, so the KeyboardInput arm consults
                // this for Ctrl+Arrow pane navigation.
                self.modifiers = mods.state();
            }
            WindowEvent::Focused(focused) => {
                // winit can drop a Ctrl/Shift/Alt release event when the
                // window loses focus mid-keystroke (alt-tab, lock
                // screen, etc.), which leaves `self.modifiers` stuck.
                // The next arrow key then triggers Ctrl+Arrow pane move
                // instead of tree nav, and the user reasonably reports
                // "nav broken". Clear the modifier cache on every
                // focus transition so we re-learn from the next
                // ModifiersChanged event.
                if focused {
                    window_focused(state);
                } else {
                    self.modifiers = winit::keyboard::ModifiersState::empty();
                    state.ink_focus_lost();
                    state.words_released();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                cursor_moved(state, position);
            }
            WindowEvent::MouseInput {
                state: btn_state,
                button,
                ..
            } => {
                mouse_input(state, event_loop, btn_state, button);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                mouse_wheel(state, self.modifiers, delta);
            }
            WindowEvent::RedrawRequested => {
                redraw_requested(state, event_loop);
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                keyboard_input(state, event_loop, self.modifiers, event, is_synthetic);
            }
            _ => {}
        }
    }

    /// Called by winit after a batch of events is processed, before the loop
    /// goes to sleep. If a frame was deferred by the FRAME_BUDGET cap in
    /// `RedrawRequested`, schedule a wake-up at the next frame boundary so
    /// the deferred draw still lands — just on cadence instead of per-event.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        if state.capture.harness() {
            return;
        }
        // A leaving window exits only here, once its acks are in, with its
        // own exit code: the redraw exit skips it (`redraw_exits`).
        if state.should_exit {
            let now = std::time::Instant::now();
            match state.leaving.as_mut().map(|l| l.poll(now)) {
                Some(crate::lease::LeaveStep::Wait(t)) => {
                    event_loop.set_control_flow(ControlFlow::WaitUntil(t));
                    // A line owed to a frame whose redraw was throttled: go on
                    // to the frame-budget reschedule below, so that frame
                    // draws now and starts the hold (`Leaving::presented`).
                    if !(state.pacer.is_dirty() && state.leaving.as_ref().is_some_and(|l| l.owes_frame())) {
                        return;
                    }
                }
                Some(crate::lease::LeaveStep::Show) => {
                    state.window.request_redraw();
                    event_loop.set_control_flow(ControlFlow::WaitUntil(now + crate::lease::NOT_ENDED_PRESENT_WAIT));
                    return;
                }
                Some(crate::lease::LeaveStep::Stay) => {
                    // A grant that took the leave after the poll gets its ack wait: poll again.
                    if !state.stay_open(now) {
                        event_loop.set_control_flow(ControlFlow::WaitUntil(now + crate::lease::LEAVE_POLL));
                    }
                    return;
                }
                Some(crate::lease::LeaveStep::Exit) | None => {
                    let code = state.leaving.as_ref().map_or(0, |l| l.exit_code);
                    state.finish_exit(event_loop, code);
                    return;
                }
            }
        }
        if state.focus_prompts.expire_hint(std::time::Instant::now()) {
            state.window.request_redraw();
        }
        let floating = floating_idle(&mut state.layout_help, &mut state.preview_notice, std::time::Instant::now());
        if floating.redraw {
            state.window.request_redraw();
        }
        // The chat's next watch, the report of what the window shows (once the view has been still) and the end of a page's
        // wait, once their instant has passed before the loop went to sleep: an idle window draws no frame to send or show
        // them, so it is a redraw now (the redraw's tick sends the watch and the report, and draws the text for the wait).
        if has_passed(owed_frame_due(state), std::time::Instant::now()) {
            state.window.request_redraw();
        }
        // A held word's end: the connection line comes back without waiting for the next event. The idle tick below
        // brings us back here within about 1 s.
        if state.expire_status_hold(std::time::Instant::now()) {
            state.window.request_redraw();
        }
        // The not-ended line's own expiry, same pattern as the toast.
        if let Some((_, until)) = state.not_ended_shown {
            if std::time::Instant::now() >= until {
                state.not_ended_shown = None;
                state.window.request_redraw();
            }
        }
        // Nav-spill expiry: same pattern as the toast — once the spill
        // window elapses, repaint so the nav column springs back to its
        // preset width. The ~1s idle tick bounds how late that lands.
        if state.nav_spill.expire() {
            state.window.request_redraw();
        }
        if !state.pacer.is_dirty() {
            // Fullscreen VRR/OLED brightness-flicker fix (2026-07-12, a VRR/OLED
            // ultrawide OLED). In borderless fullscreen DWM composition
            // disengages, so the panel's adaptive-sync refresh follows OUR
            // present cadence directly. The on-demand idle path below presents
            // ~1 frame/sec, which drives a VRR OLED down to a 1-10 Hz refresh —
            // exactly the band where low-framerate compensation doubles frames
            // unevenly and the panel's brightness pumps visibly. Keep a steady
            // vsync-paced cadence while fullscreen so the panel stays pinned at
            // its native refresh: request the next frame now and let
            // PresentMode::Fifo block in present() until vsync, which self-paces
            // the loop (no busy-spin) and never outruns the display. Costs
            // continuous GPU while fullscreen — acceptable for a static TUI and
            // scoped to fullscreen only; windowed keeps the efficient on-demand
            // tick below (DWM already composites it at a steady rate).
            //
            // Opt-in: `[display] fullscreen_vsync_pin` — default false,
            // because most panels are fixed-refresh and the pin only burns
            // power for no visible benefit. There is no VRR/adaptive-sync
            // detection API worth trusting, so a VRR/OLED panel that pumps
            // brightness in borderless fullscreen opts in explicitly —
            // measured ~28% of a core + ~10% iGPU on a 1440x900 laptop
            // panel. Off (the default), fullscreen falls through to the
            // same on-demand idle path windowed uses below.
            if state.settings.fullscreen_vsync_pin && state.window.fullscreen().is_some() {
                state.window.request_redraw();
                event_loop.set_control_flow(ControlFlow::Wait);
                return;
            }
            // Idle: nothing animating, but the top-right clock still needs to
            // tick. Schedule a single wake at the next ~1s boundary so the
            // chrome repaints and re-reads `Local::now()`. One wake per second,
            // no busy-loop. `new_events` turns the resume into a redraw.
            //
            // Exception: while a status-change flash is fading, the 1s clock
            // tick is far too coarse for the FLASH_SECS (0.6s) fade — it would
            // jump in one or two steps. Drop to a ~80ms cadence (≈8 frames
            // over the fade, smooth enough to read as a blink) only while a
            // flash is live; `redraw` prunes finished flashes so we fall back
            // to the 1s idle tick automatically once none remain.
            let interval = idle_interval(floating.fading, state.row_presentation.has_flashes());
            let fade_at = earliest([
                floating.deadline,
                state.focus_prompts.hint_deadline(),
                state.reply_bar.arm_deadline(std::time::Instant::now()),
                owed_frame_due(state),
            ]);
            let deadline = arm_idle(&mut self.idle_due, std::time::Instant::now(), interval, fade_at);
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            return;
        }
        match state.pacer.due() {
            crate::ui::app::pacing::FrameDue::Now => state.window.request_redraw(),
            crate::ui::app::pacing::FrameDue::At(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
        }
    }

    /// A `MainWake` from another thread: its redraw, requested here on the window's thread, where winit never waits.
    /// A user event with no wake pending (a native test driver's own tick) requests nothing.
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, (): ()) {
        if self.wake.take() {
            if let Some(state) = self.state.as_ref() {
                state.window.request_redraw();
            }
        }
    }

    /// When the WaitUntil deadline set by `about_to_wait` fires, request the
    /// deferred draw and drop back to Wait so we don't busy-loop.
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if !matches!(cause, StartCause::ResumeTimeReached { .. }) {
            return;
        }
        let Some(state) = self.state.as_mut() else {
            return;
        };
        if state.capture.harness() {
            return;
        }
        // The deadline fired: either a deferred dirty frame is due, or it's the
        // idle clock tick (`!dirty`). Either way request a redraw so the chrome
        // repaints with a fresh `Local::now()`. `about_to_wait` will arm the
        // next 1s wake afterwards, so we don't busy-loop here.
        state.pacer.clear_dirty();
        state.window.request_redraw();
        event_loop.set_control_flow(ControlFlow::Wait);
    }
}

/// The window regained the system's focus: while a page shows, the keys go back to it.
pub(in crate::ui) fn window_focused(state: &mut State) {
    state.home_event(crate::ui::home::Event::FocusRegained);
    state.pane_page.focus_regained();
    state.overview_page.focus_regained();
}

fn relaunch_if_requested(state: &mut State, event_loop: &ActiveEventLoop) {
    // Self-relaunch (ADR 0017): the watcher thread set this when the
    // sentinel appeared — 75 for a plain relaunch, 76 for a converge
    // (relaunch-sot.ps1 -Converge; the supervisor re-runs its
    // self-update prelude and freshness pass before respawning). Persist
    // geometry, then exit with that code. Abrupt exit is fine: state is
    // saved on events, and the OS reclaims the window/GPU surface.
    let relaunch_code = state
        .relaunch_flag
        .swap(0, std::sync::atomic::Ordering::Relaxed);
    if relaunch_code != 0 {
        tracing::info!(
            exit_code = relaunch_code,
            "relaunch requested; exiting for supervisor respawn"
        );
        state.persist_resume_state();
        // The exit hands the OS foreground to the about-to-spawn
        // replacement (`finish_exit`, ADR 0017). The daemon keeps the
        // sessions for a minute (Handover) while the new window opens.
        if matches!(
            exit_intent(ExitReason::Relaunch(relaunch_code as i32), state.leaving.as_ref().map(|l| l.intent)),
            ExitStep::Leave { .. }
        ) {
            state.leave(event_loop, LeaveIntent::Handover, relaunch_code as i32);
        }
    }
}

fn idle_interval(fading_help: bool, flashes: bool) -> std::time::Duration {
    if fading_help { std::time::Duration::from_millis(16) }
    else if flashes { std::time::Duration::from_millis(80) }
    else { std::time::Duration::from_secs(1) }
}

/// What the floating boxes (the help peek and the preview's notice) ask of the idle loop at `now`. Each box whose fade is
/// over is dropped here, and `redraw` says a frame must erase one; `fading` says a box is in its fade, so frames are
/// paced; `deadline` is the earliest end of a hold, which the loop sleeps to. A dropped box asks for nothing, so the loop
/// returns to its 1 s tick.
struct FloatingIdle { redraw: bool, fading: bool, deadline: Option<std::time::Instant> }

fn floating_idle(help: &mut LayoutHelp, notice: &mut crate::ui::preview::notice::PreviewNotice, now: std::time::Instant) -> FloatingIdle {
    let redraw = help.expire_peek(|| now) | notice.expire(now);
    FloatingIdle {
        redraw,
        fading: help.peek_fading(|| now) || notice.fading(now),
        deadline: earliest([help.peek_deadline(), notice.deadline()]),
    }
}

/// The instants of the parts that owe a frame at a moment of their own: the chat's next watch, the report of what the window
/// shows, and the end of a page's wait (`PaneWeb::due`), the earliest of them.
pub(in crate::ui) fn owed_frame_due(state: &State) -> Option<std::time::Instant> {
    earliest([state.chat.next_ask(), state.shown.next_due(), state.pane_web.due()])
}

/// The earliest of the instants a part of the window wants a frame at while it is idle: a floating box's fade, the quit hint's
/// expiry, the reply bar's arm moment and the chat's next watch.
fn earliest(deadlines: impl IntoIterator<Item = Option<std::time::Instant>>) -> Option<std::time::Instant> {
    deadlines.into_iter().flatten().min()
}

/// Whether a deadline is set and has passed: the idle arm sleeps only to one ahead of now, so a part's expiry that fell in
/// between is a redraw now.
fn has_passed(deadline: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    deadline.is_some_and(|t| t <= now)
}

/// Arms the idle repaint in `slot` and returns its deadline: the one already armed while it is still ahead, brought
/// forward when `interval` asks for sooner, otherwise `interval` from `now`, and never past a help peek's coming fade.
/// Every wake runs `about_to_wait`, so a deadline taken from `now` alone moved with each wake and a steady stream of
/// them (a mouse over a still window, a harness's ticker) put off the clock repaint and the fades for as long as it
/// lasted. The returned deadline is always after `now`, so a frame that keeps failing is retried at the interval.
fn arm_idle(
    slot: &mut Option<std::time::Instant>,
    now: std::time::Instant,
    interval: std::time::Duration,
    fade_at: Option<std::time::Instant>,
) -> std::time::Instant {
    let fresh = now + interval;
    let mut deadline = slot.filter(|t| *t > now).map_or(fresh, |t| t.min(fresh));
    if let Some(fade_at) = fade_at.filter(|t| *t > now) {
        deadline = deadline.min(fade_at);
    }
    *slot = Some(deadline);
    deadline
}

pub(in crate::ui) fn redraw_requested(state: &mut State, event_loop: &ActiveEventLoop) {
    // Frame-rate cap: if the previous frame finished less than
    // FRAME_BUDGET ago, defer. `about_to_wait` reschedules at
    // the next frame boundary, so this draw isn't dropped —
    // just collapsed with whatever else arrives in the
    // intervening few ms. Capture mode bypasses the cap so
    // the frame count ticks up to CAPTURE_FRAME without delay.
    let throttled = state.pacer.defer(state.capture.harness());
    if !throttled {
        if let Err(e) = state.redraw() {
            tracing::error!(error = %e, "redraw failed");
        }
        state.run_page_chords(event_loop);
        // ADR 0019: refresh fe-state.json if the observable state
        // changed this frame (cheap signature no-op otherwise).
        state.maybe_write_fe_state();
        // Portable focus-on-launch: now that the window is shown
        // and has painted once, attempt to take focus + raise.
        // Window managers that refuse focus-stealing (Windows
        // foreground-lock, macOS) get the OS-sanctioned fallback
        // of a user-attention request. One-shot. ADR 0017.
        if state.pacer.take_first_frame_focus() {
            state.window.focus_window();
            // Windows blocks SetForegroundWindow for a freshly
            // spawned process (foreground lock), so a relaunched
            // FE lands behind. force_os_foreground escalates
            // (attach-thread → topmost-toggle → minimize/restore)
            // and reports whether we actually took the foreground.
            // Only fall back to a taskbar flash if it didn't.
            // ADR 0017.
            #[cfg(windows)]
            let got_foreground = force_os_foreground(&state.window);
            #[cfg(not(windows))]
            let got_foreground = false;
            if !got_foreground {
                state.window.request_user_attention(Some(
                    winit::window::UserAttentionType::Critical,
                ));
            }
        }
        if redraw_exits(state.should_exit, state.leaving.is_some(), state.capture.harness()) {
            let code = state.leaving.as_ref().map_or(0, |l| l.exit_code);
            state.finish_exit(event_loop, code);
        }
    }
}

#[cfg(test)]
#[cfg_attr(feature = "test-window-progress", allow(unused_imports, reason = "the harness=false native targets run none of these tests"))]
#[path = "handler_idle_tests.rs"]
mod idle_tests;
