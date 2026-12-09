//! The REPL child's task: reaching its host, the lane to the child, routing its lines and closing out its work when it
//! ends.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use sot_repl_host::client::{Lane, LaneEnd};

use super::escalation::{Escalation, Next};
use super::*;
use super::lifecycle::{lifecycle_begin_starting, lifecycle_transition};
use crate::sidecars::child::Start;
use crate::sidecars::ports::PortSink;
use crate::sidecars::WireRequest;

/// At most this many requests are written to the lane unanswered, an earlier handle's included, so the submission
/// queue fills behind a child that reads nothing and refuses at once (`ReplBusy`).
const UNANSWERED: usize = 16;

/// The supervisor tasks that hold a lane, which the daemon's end lets detach before it exits (`wait_detached`).
static WITH_A_LANE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// One count in `WITH_A_LANE`, for as long as a task holds it.
struct Counted;

impl Counted {
    fn new() -> Counted {
        WITH_A_LANE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Counted
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        WITH_A_LANE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Waits, after the daemon's signal has fired, until no supervisor task holds a lane (each detaches within
/// `DETACH_WAIT`), for at most `bound`; returns what is left of it. Blocking: the daemon's terminal calls it.
pub(crate) fn wait_detached(bound: std::time::Duration) -> std::time::Duration {
    let deadline = std::time::Instant::now() + bound;
    while WITH_A_LANE.load(std::sync::atomic::Ordering::SeqCst) > 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    deadline.saturating_duration_since(std::time::Instant::now())
}

/// One line off the REPL child's stdout. Both the streamed `repl.frame` evts
/// and the terminal res ack share this envelope shape; `kind`/`op` disambiguate
/// them. `kind`/`op` default to `""` so a malformed line still deserializes far
/// enough to be logged-and-dropped rather than crashing the parse.
#[derive(Deserialize)]
struct WireEnvelope {
    id: u64,
    #[serde(default)]
    #[allow(dead_code)]
    kind: String,
    #[serde(default)]
    op: String,
    payload: Value,
}

/// Reaches the REPL's host (`host::reach`: a live one, else one born to start the child from the one spawn recipe,
/// `sot_repl_host::recipe`) and starts its supervisor task.
#[allow(clippy::too_many_arguments)]
pub(super) async fn spawn_supervisor(
    folder: &Path,
    birth: &host::HostBirth,
    user_project: &Path,
    frame_tx: broadcast::Sender<ReplFrameMsg>,
    workspace_id: Option<String>,
    lifecycle: SharedLifecycle,
    sig: &'static sot_containment::Signal,
    ports: Option<Arc<dyn crate::sidecars::ports::PortGrants>>,
) -> Result<Supervisor> {
    let repl_project = Repl::repl_project();
    let (julia_bin, _) = crate::sidecars::julia::resolve_bin().map_err(|e| anyhow!(e))?;
    if !repl_project.exists() {
        return Err(anyhow!(
            "repl project missing at {}",
            repl_project.display()
        ));
    }
    // Why the last child was ended when nobody asked for it, which the shim says at this child's first eval.
    let notice = lifecycle.lock().unwrap_or_else(|e| e.into_inner()).notice.clone();
    let (dir, workspace, project) = (folder.to_path_buf(), workspace_id.clone().unwrap_or_default(), user_project.to_path_buf());
    let launch = sot_repl_host::host::Launch { dir, workspace, julia: julia_bin.into(), shim: repl_project, project, survives: false, previous_end: notice };
    let lane = host::reach(folder, birth, &launch).await?;
    Ok(start_supervisor(lane, folder, frame_tx, workspace_id, lifecycle, sig, ports))
}

/// The supervisor task of `lane`, the host of `folder` reached (`None`: a new host ended before its attach), started.
pub(super) fn start_supervisor(
    lane: Option<Lane>,
    folder: &Path,
    frame_tx: broadcast::Sender<ReplFrameMsg>,
    workspace_id: Option<String>,
    lifecycle: SharedLifecycle,
    sig: &'static sot_containment::Signal,
    ports: Option<Arc<dyn crate::sidecars::ports::PortGrants>>,
) -> Supervisor {
    let (submit_tx, submit_rx) = mpsc::channel::<Submission>(16);
    let (stop_tx, stop_rx) = oneshot::channel::<()>();

    // What a caller waiting on this child is told until it says it is ready (`Repl::still_starting`), in place before
    // its generation opens: the child's stderr, as its host relays it.
    let start = Start::kept();
    {
        let mut cell = lifecycle.lock().unwrap_or_else(|e| e.into_inner());
        cell.start = Some(start.clone());
        cell.survives = lane.as_ref().is_some_and(|lane| lane.hello.survives);
    }

    // Child exists: open a new spawn generation (state -> Starting, announce).
    let ports = PortSink::new(ports.or_else(crate::sidecars::ports::installed), &workspace_id);
    let my_gen = lifecycle_begin_starting(&lifecycle, &frame_tx, &workspace_id, &ports);
    let ports = ports.at(my_gen);
    // A live host's child that said it is ready is ready at once.
    if lane.as_ref().is_some_and(|lane| lane.hello.ready.is_some()) {
        lifecycle_transition(&lifecycle, my_gen, ReplLifecycle::Ready, &frame_tx, &workspace_id);
    }
    let project = lane.as_ref().map(|lane| lane.hello.project.clone());

    let join = tokio::spawn(supervisor_task(
        lane, folder.to_path_buf(), submit_rx, stop_rx, frame_tx, workspace_id, start, lifecycle, my_gen, sig, ports,
    ));
    Supervisor {
        tx: submit_tx,
        stop: Some(stop_tx),
        join,
        project,
    }
}

/// One running REPL supervisor and its owner's three controls: the submission sender, the explicit stop and the
/// task's join handle, whose result is the checked retirement (the tree's termination was requested and the direct
/// child reaped).
pub(super) struct Supervisor {
    pub(super) tx: mpsc::Sender<Submission>,
    stop: Option<oneshot::Sender<()>>,
    join: tokio::task::JoinHandle<std::result::Result<(), String>>,
    /// The project of the live host it attached to.
    pub(super) project: Option<PathBuf>,
}

impl Supervisor {
    /// Ask the task to close out, then wait up to `wait` for its checked retirement. A timeout leaves the task
    /// owned, so a later call waits for it again; any other result leaves nothing to wait for (`is_done`).
    pub(super) async fn retire(&mut self, wait: std::time::Duration) -> Result<()> {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        match tokio::time::timeout(wait, &mut self.join).await {
            Err(_) => Err(anyhow!("repl retirement not finished within {wait:?}; it stays owned")),
            Ok(Err(e)) => Err(anyhow!("repl supervisor task failed: {e}")),
            Ok(Ok(Err(e))) => Err(anyhow!("repl retirement failed: {e}")),
            Ok(Ok(Ok(()))) => Ok(()),
        }
    }

    pub(super) fn is_done(&self) -> bool {
        self.join.is_finished()
    }

    /// Lets the task end as its owner's end (`ReplEnded::Stopped`), not a restart: the stop is dropped unsent.
    pub(super) fn owner_gone(&mut self) {
        self.stop.take();
    }
}

/// Private test leaves in the closeout: a gate the retirement waits on before the checked termination (a join delay),
/// and a one-shot flag that turns the retirement's result into an error.
#[cfg(test)]
#[path = "supervisor_seams_tests.rs"]
pub(super) mod seams;

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_lines, reason = "the REPL supervisor task: one loop over the child's output and the submissions; predates the 100-line limit")]
async fn supervisor_task(
    mut lane: Option<Lane>,
    folder: PathBuf,
    mut submit_rx: mpsc::Receiver<Submission>,
    mut stop_rx: oneshot::Receiver<()>,
    frame_tx: broadcast::Sender<ReplFrameMsg>,
    workspace_id: Option<String>,
    start: Start,
    lifecycle: SharedLifecycle,
    my_gen: u64,
    sig: &'static sot_containment::Signal,
    ports: PortSink,
) -> std::result::Result<(), String> {
    let mut pending: HashMap<u64, oneshot::Sender<Result<Value>>> = HashMap::new();
    // Streamed (fire-and-forget) evals in flight, each with its window's runs: an eval enters once written to the
    // child (it was marked running when the queue accepted it), and leaves when its `done` frame routes, marked ended before that frame is
    // published. On child death each survivor gets synthetic error+done frames so the FE'S in-flight entry CLOSES —
    // before this, a dying child left evals hanging forever with no visible cause.
    let mut streaming: HashMap<u64, numbers::CallerNumbers> = HashMap::new();
    // Active `repl.execute` collectors, keyed by eval_id (frames carry eval_id).
    let mut collectors: HashMap<u64, ExecCollector> = HashMap::new();
    // Outgoing wire id -> eval_id, so the terminal res can drop the collector
    // even when the shim emits no `done` frame (the missing-file res path).
    let mut collector_ids: HashMap<u64, u64> = HashMap::new();
    // One past every request id the host gave its child, so no caller gets an earlier handle's reply; and the requests
    // written and not answered, an earlier handle's included.
    let mut next_id: u64 = lane.as_ref().map_or(1, |lane| lane.hello.next_id.max(1));
    let mut unanswered: HashSet<u64> = lane.iter().flat_map(|lane| lane.hello.in_flight.iter().map(|r| r.id)).collect();
    // The evals in flight in the order they were written to the child: the first is the one it runs (the shim holds
    // one eval at a time), so it is the only eval an interrupt signal can reach.
    let mut in_order: std::collections::VecDeque<u64> = std::collections::VecDeque::new();
    // The runs an earlier daemon wrote that the host's child has not finished, each this daemon's to close: one a window
    // numbered goes back to that window's numbers, one no window numbered is announced (`numbers::adopt`); one whose
    // `done` that daemon read ends at its `res` (`carried`, request id to run).
    let mut carried: HashMap<u64, u64> = HashMap::new();
    for run in lane.iter().flat_map(|lane| &lane.hello.in_flight) {
        let Some(eid) = run.eval_id else { continue };
        let (theirs, announce) = numbers::adopt(eid, run.owner.as_ref());
        if announce {
            let frame = serde_json::json!({ "kind": "started", "run_id": format!("exec-{eid}"), "origin": "daemon",
                "display": "a run that began before the daemon restarted" });
            let _ = frame_tx.send(ReplFrameMsg { eval_id: eid, workspace_id: workspace_id.clone(), frame, opener: Default::default() });
        }
        streaming.insert(eid, theirs);
        carried.insert(run.id, eid);
        in_order.push_back(eid);
    }
    // What the first run written after the attach is told of the host (`attach_notice`).
    let mut notice = lane.as_ref().and_then(|lane| attach_notice(&lane.hello));
    // An unanswered interrupt the child says nothing through.
    let mut escalation: Option<Escalation> = None;
    // The daemon's end: its detach is sent, and the loop reads the host's lines until its marker or this deadline.
    let mut detach_by: Option<tokio::time::Instant> = None;
    let _counted = lane.as_ref().map(|_| Counted::new());

    // Why the loop ended, which the close-out below names to every unfinished eval; `None` when the lane ended, whose
    // folder says why.
    let end = loop {
        tokio::select! {
            biased;
            // The daemon is ending: on Unix its host is let go (`host.detach`), with its child, and what the host wrote
            // before its marker is read and routed as ever; nothing more is written to it. On Windows the host is in
            // the daemon's kill domain, which the signal ends.
            _ = sig.fired(), if detach_by.is_none() => {
                if cfg!(windows) {
                    break Some(ReplEnded::Stopped);
                }
                let detach = sot_repl_host::wire::line("req", sot_repl_host::wire::DETACH, serde_json::json!({}));
                if !lane.as_ref().is_some_and(|lane| lane.send(detach)) {
                    break Some(ReplEnded::Detached);
                }
                detach_by = Some(tokio::time::Instant::now() + DETACH_WAIT);
            }
            _ = tokio::time::sleep_until(detach_by.unwrap_or_else(tokio::time::Instant::now)), if detach_by.is_some() => {
                break Some(ReplEnded::Detached);
            }
            // The owner retires this supervisor (restart, or its handle is
            // gone): independent of the submit senders and of Julia reading
            // stdin.
            stop = &mut stop_rx, if detach_by.is_none() => {
                break Some(retired(stop));
            }
            sub = submit_rx.recv(), if detach_by.is_none() && unanswered.len() < UNANSWERED => {
                // Every sender is gone: the same closeout as a stop.
                let Some(sub) = sub else {
                    break Some(ReplEnded::Stopped);
                };
                let id = next_id;
                next_id += 1;
                let req = WireRequest {
                    v: 1,
                    id,
                    kind: "req",
                    op: &sub.op,
                    payload: &sub.payload,
                };
                // A run a window numbered names the window beside the envelope, which the host keeps for a later daemon.
                let eid = sub.payload.get("eval_id").and_then(Value::as_u64);
                let owner = sub.owner.as_ref().zip(eid).and_then(|(numbers, eid)| numbers.owner(eid));
                let line = match serde_json::to_string(&Owned { req, owner }) {
                    Ok(s) => s,
                    Err(e) => {
                        if let Some(reply) = sub.reply {
                            let _ = reply.send(Err(anyhow!("repl serialize: {e}")));
                        } else if let (Some(eid), Some(owner)) = (sub.payload.get("eval_id").and_then(Value::as_u64), sub.owner) {
                            // Accepted, never written: closed out with the child's end like a cancelled write.
                            streaming.insert(eid, owner);
                        }
                        continue;
                    }
                };
                // `repl.execute` submissions carry a collector: tee this
                // eval_id's frames into it loss-free (in addition to `pending`,
                // which captures the terminal res).
                if let Some(collector) = sub.collector {
                    if let Some(eid) = eid {
                        collectors.insert(eid, collector);
                        collector_ids.insert(id, eid);
                    }
                }
                // Only request/response ops are tracked in `pending`. A
                // fire-and-forget submission (`reply == None`) streams its
                // frames over the broadcast bus; record its eval_id so a
                // child death can close it out with synthetic frames.
                if let Some(reply) = sub.reply {
                    pending.insert(id, reply);
                    if sub.op == "repl.interrupt" {
                        let next = Escalation::for_request(id, &sub.payload, in_order.front().copied());
                        escalation = Escalation::prefer(escalation.take(), next);
                    }
                } else if let (Some(eid), Some(owner)) = (eid, sub.owner) {
                    streaming.insert(eid, owner);
                }
                if let Some(eid) = eid.filter(|e| streaming.contains_key(e) || collectors.contains_key(e)) {
                    in_order.push_back(eid);
                    if let Some(text) = notice.take() {
                        let frame = serde_json::json!({ "kind": "stderr", "text": text });
                        if let Some(Ok(mut acc)) = collectors.get(&eid).map(|c| c.lock()) {
                            acc.push(frame.clone());
                        }
                        let _ = frame_tx.send(ReplFrameMsg { eval_id: eid, workspace_id: workspace_id.clone(), frame, opener: Default::default() });
                    }
                }
                // The submission is ours from here, so an end closes it out whether or not it was written; the lane's
                // writer runs beside the loop, and the host reads the lane always, so a child that reads nothing hides
                // neither its end nor its output nor an escalation. A host that is gone ends the loop here.
                unanswered.insert(id);
                if !lane.as_ref().is_some_and(|lane| lane.send(line)) {
                    break None;
                }
            }
            line = next_line(&mut lane) => {
                match line {
                    Ok(Some(line)) if detach_by.is_some() && is_detached(&line) => {
                        break Some(ReplEnded::Detached);
                    }
                    Ok(Some(line)) => {
                        // The child's stderr, as its host relays it: its start's words, and the log at debug.
                        if let Some(said) = child_stderr(&line) {
                            tracing::debug!(target: "repl.stderr", "{said}");
                            start.keep(said);
                            continue;
                        }
                        // First stdout line = the shim's serve loop is up:
                        // Starting -> Ready. Since the ADR 0009 ready
                        // sentinel (2026-08-24) that first line IS a designed
                        // `repl.ready` evt emitted as serve's first act, so a
                        // booted-but-idle child flips Ready at boot; for an
                        // older shim (no sentinel) the first eval output
                        // still triggers this. Gen-guarded + change-gated, so
                        // this is a one-shot per spawn and free thereafter.
                        lifecycle_transition(
                            &lifecycle,
                            my_gen,
                            ReplLifecycle::Ready,
                            &frame_tx,
                            &workspace_id,
                        );
                        if let Some(id) = route_line(
                            &line,
                            &mut pending,
                            &mut streaming,
                            &mut collectors,
                            &mut collector_ids,
                            &frame_tx,
                            &workspace_id,
                            &ports,
                        ) {
                            unanswered.remove(&id);
                            if let Some((eid, theirs)) = carried.remove(&id).and_then(|eid| Some((eid, streaming.remove(&eid)?))) {
                                let done = serde_json::json!({ "kind": "done", "eval_id": eid, "elapsed_ms": 0 });
                                let done = ReplFrameMsg { eval_id: eid, workspace_id: workspace_id.clone(), frame: done, opener: Default::default() };
                                theirs.end_then(eid, || {
                                    let _ = frame_tx.send(done);
                                });
                            }
                        }
                        in_order.retain(|e| streaming.contains_key(e) || collectors.contains_key(e));
                        escalation = escalation.and_then(|e| e.heard(&pending)).filter(|e| e.targets(in_order.front()));
                    }
                    Ok(None) | Err(_) if detach_by.is_some() => break Some(ReplEnded::Detached),
                    Ok(None) => {
                        tracing::warn!("repl host lane closed");
                        break None;
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "repl host lane error");
                        break None;
                    }
                }
            }
            _ = tokio::time::sleep_until(escalation.as_ref().map_or_else(tokio::time::Instant::now, |e| e.at())),
                if escalation.is_some() && detach_by.is_none() => {
                let interrupt = sot_repl_host::wire::line("req", sot_repl_host::wire::INTERRUPT, serde_json::json!({}));
                let interrupt = || lane.as_ref().is_some_and(|lane| lane.send(interrupt));
                escalation = match escalation.take().filter(|e| e.targets(in_order.front())).map(|e| e.step(interrupt)) {
                    Some(Next::Again(e)) => Some(e),
                    Some(Next::GiveUp(id, error)) => {
                        if let Some(reply) = pending.remove(&id) {
                            let _ = reply.send(Err(error));
                        }
                        None
                    }
                    None => None,
                };
            }
        }
    };
    // A lane's end is read from the folder: the host's record (its child's death or its display's end), none (the
    // host was killed), or its fence still held (another connection took the lane, and the REPL lives).
    let mut record = None;
    let end = match end {
        Some(end) => end,
        None => match sot_repl_host::client::lane_end(&folder, REPL_RESTART_WAIT).await {
            LaneEnd::Taken => ReplEnded::LaneTaken,
            LaneEnd::NoRecord => ReplEnded::Killed,
            LaneEnd::Ended(ended) => {
                let end = if ended.cause == "display" { ReplEnded::DisplayEnded } else { ReplEnded::Died };
                record = Some(ended);
                end
            }
        },
    };
    let gone = if end == ReplEnded::LaneTaken { ReplLifecycle::Starting } else { ReplLifecycle::Dead };

    // The child is gone, for the reason `end` names: flip to Dead FIRST
    // (gen-guarded) so the announce precedes the synthetic per-eval close-out
    // frames below — a front-end reading in order sees the REPL gone before
    // each eval's close-out, which says why (a restart is no death). An
    // applied transition also revokes this child's browser-served proxy
    // grants (a freed port must not stay dialable — it could be re-bound by
    // any other process); a stale (gen-rejected) death leaves the fresh
    // child's grants alone.
    if lifecycle_transition(
        &lifecycle,
        my_gen,
        gone,
        &frame_tx,
        &workspace_id,
    ) {
        ports.end();
        lifecycle.lock().unwrap_or_else(|e| e.into_inner()).notice = end.successor_notice().map(str::to_owned);
    }
    for (_id, reply) in pending.drain() {
        let _ = reply.send(Err(anyhow::Error::new(end)));
    }
    // Accepted but unwritten submissions close out with the rest: no new one
    // is admitted, each reply fails, each streamed eval gets its close.
    // `recv` after `close` also yields a submission whose sender took its permit before the close and pushes after it;
    // `try_recv` would miss it, and the run, already named, would be dropped with the receiver.
    submit_rx.close();
    while let Some(sub) = submit_rx.recv().await {
        if let Some(reply) = sub.reply {
            let _ = reply.send(Err(anyhow::Error::new(end)));
        } else if let (Some(eid), Some(owner)) = (sub.payload.get("eval_id").and_then(Value::as_u64), sub.owner) {
            streaming.insert(eid, owner);
        }
    }
    // The child is gone: make the failure CLOSED-OUT (synthetic error+done
    // frames per in-flight streamed eval, so the FE's entries resolve instead
    // of hanging forever — the 2026-07-03 "REPL not working"), and, after the
    // retirement below, VISIBLE (its stderr tail at WARN).
    for (eid, owner) in streaming.drain() {
        owner.end_then(eid, || {
            let _ = frame_tx.send(ReplFrameMsg {
                eval_id: eid,
                workspace_id: workspace_id.clone(),
                frame: serde_json::json!({
                    "kind": "error",
                    "message": end.to_string(),
                    "stacktrace": [],
                }),
                opener: Default::default(),
            });
            let _ = frame_tx.send(ReplFrameMsg {
                eval_id: eid,
                workspace_id: workspace_id.clone(),
                frame: serde_json::json!({ "kind": "done", "eval_id": eid, "elapsed_ms": 0 }),
                opener: Default::default(),
            });
        });
    }
    // Retirement: the owner's own acts end the host (`Lane::end`); a lane that ended has none to end. The result is the
    // owner's join value.
    #[cfg(test)]
    {
        let gate = seams::CLOSEOUT_GATE.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(gate) = gate {
            let _ = gate.acquire().await;
        }
    }
    let reaped = match (&lane, end) {
        // No end after the daemon's signal, whoever asks: the daemon's end keeps its REPLs.
        (Some(lane), ReplEnded::Restarted | ReplEnded::Stopped) if !sig.is_fired() => {
            lane.end(&folder, REPL_RESTART_WAIT).await.map_err(|e| e.to_string())
        }
        _ => Ok(()),
    };
    // A restart and a stop are the owner's own acts; only a death leaves the child's last words at warn.
    if let Some(ended) = record.filter(|ended| end == ReplEnded::Died && !ended.stderr_tail.is_empty()) {
        let stderr = ended.stderr_tail;
        tracing::warn!(?stderr, "repl child ended: {end:?} (workspace {workspace_id:?}); the child's last stderr lines follow");
    }
    #[cfg(test)]
    if seams::FAIL_RETIREMENT.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return Err("injected termination error".to_string());
    }
    reaped
}

/// The end a stop names: the owner's stop is a restart (`Supervisor::retire`); a stop sender dropped unsent is the
/// owner gone.
fn retired(stop: std::result::Result<(), oneshot::error::RecvError>) -> ReplEnded {
    if stop.is_ok() {
        ReplEnded::Restarted
    } else {
        ReplEnded::Stopped
    }
}

/// The next line on `lane`. With no lane (its host ended before the attach), never: the first write finds it gone, so a
/// submission queued meanwhile is closed out with the lane's end.
async fn next_line(lane: &mut Option<Lane>) -> std::io::Result<Option<String>> {
    match lane {
        Some(lane) => lane.lines.next_line().await,
        None => std::future::pending().await,
    }
}

/// Whether `line` is the host's marker after a detach (`host.detached`).
fn is_detached(line: &str) -> bool {
    let detached = sot_repl_host::wire::DETACHED;
    line.contains(detached) && serde_json::from_str::<WireEnvelope>(line).is_ok_and(|env| env.op == detached)
}

/// The text of a `host.stderr` line: a line of the child's stderr.
fn child_stderr(line: &str) -> Option<String> {
    let env: WireEnvelope = serde_json::from_str(line).ok().filter(|_| line.contains(sot_repl_host::wire::STDERR))?;
    (env.op == sot_repl_host::wire::STDERR).then(|| env.payload.get("line").and_then(Value::as_str).unwrap_or_default().to_owned())
}

/// A request line and the window that numbered its run, beside the envelope (`sot_repl_host::wire::Owner`).
#[derive(serde::Serialize)]
struct Owned<'a> {
    #[serde(flatten)]
    req: WireRequest<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner: Option<sot_repl_host::wire::Owner>,
}

/// What the first run after an attach is told of the host `hello`: that it runs another version's REPL code, and how
/// many of its child's lines it dropped while no daemon read them; `None` when neither.
fn attach_notice(hello: &sot_repl_host::wire::Hello) -> Option<String> {
    let older = (hello.version != env!("CARGO_PKG_VERSION")).then(|| {
        format!("this REPL started under sotd {}; it keeps that version's REPL code until it restarts (--fresh)", hello.version)
    });
    let dropped = hello.dropped;
    let dropped = (dropped > 0).then(|| format!("{dropped} lines of output printed while the daemon was away were not kept"));
    let said: Vec<String> = older.into_iter().chain(dropped).collect();
    (!said.is_empty()).then(|| format!("sot: {}.\n", said.join("; ")))
}

/// Route one stdout line off the REPL child. A `repl.frame` evt is fanned out
/// over the broadcast bus (its payload is `{eval_id, frame}`); any other
/// envelope is a terminal res. A res completes a tracked request/response op
/// (`pending`); for a fire-and-forget eval there's no `pending` entry, so the
/// ack is logged and dropped — completion is keyed off the streamed `done`
/// frame on the bus instead. Returns the request id a res answered.
#[allow(clippy::too_many_arguments)]
fn route_line(
    line: &str,
    pending: &mut HashMap<u64, oneshot::Sender<Result<Value>>>,
    streaming: &mut HashMap<u64, numbers::CallerNumbers>,
    collectors: &mut HashMap<u64, ExecCollector>,
    collector_ids: &mut HashMap<u64, u64>,
    frame_tx: &broadcast::Sender<ReplFrameMsg>,
    workspace_id: &Option<String>,
    ports: &PortSink,
) -> Option<u64> {
    let env: WireEnvelope = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!(error = %sot_protocol::codec::unparsed(&e, line.len()), "repl line parse failed");
            return None;
        }
    };

    if env.op == "repl.ready" {
        // The boot sentinel (serve's first act). The Starting -> Ready flip
        // already fired on the first-line trigger in the caller; the envelope
        // itself carries no run data, so it is acknowledged and dropped here
        // rather than falling through to the res-ack path below.
        tracing::debug!(payload = %env.payload, "repl ready sentinel");
        return None;
    }

    if env.op == "repl.frame" {
        // Streamed frame evt. Payload shape is `{eval_id, frame}`; pull both
        // out and fan the frame onto the broadcast bus. A missing eval_id is
        // skipped (malformed) rather than defaulted, so the frontend never
        // mis-attributes a frame.
        let eval_id = match env.payload.get("eval_id").and_then(Value::as_u64) {
            Some(id) => id,
            None => {
                // Its length only: the frame may carry a page's secret (ADR 0049, User isolation).
                tracing::warn!(len = line.len(), "repl.frame evt missing eval_id; dropping");
                return None;
            }
        };
        let mut frame = env
            .payload
            .get("frame")
            .cloned()
            .unwrap_or(Value::Null);
        let is_done = frame.get("kind").and_then(Value::as_str) == Some("done");
        // A window's run ends with its `done`: it is marked ended, then the `done` goes on the bus (`end_then`).
        let owner = if is_done { streaming.remove(&eval_id) } else { None };
        // A `browser` frame (ADR 0032 BrowserView — wglshow / user-served
        // dashboard) announces a live loopback server in this child. Its port
        // is granted to the ADR-0035 proxy HERE, as the frame passes through
        // on its way to the FE, and the grant is answered before the frame is
        // forwarded — so the port is authorized strictly before any browser
        // can dial it, even when the child fell back to an ephemeral port (or
        // an old shim serves a fixed one). A refused grant withholds the frame
        // and says why in its place. Loopback-only by construction; ended when
        // this child dies or is respawned.
        if frame.get("kind").and_then(Value::as_str) == Some("browser") {
            if let Some(port) = frame
                .get("url")
                .and_then(Value::as_str)
                .and_then(sot_protocol::page_url::loopback_port_from_url)
            {
                if let Err(refused) = ports.allow(port) {
                    tracing::warn!(port, %refused, "browser port not granted; frame withheld");
                    frame = serde_json::json!({
                        "kind": "stderr",
                        "text": format!("the page this run served on port {port} was not made reachable: {refused}\n"),
                    });
                }
            }
        }
        // A run a host carried over a restart keeps what it prints for the windows that connect later.
        numbers::keep_text(eval_id, &frame);
        // Tee into a `repl.execute` collector, loss-free, before the frame goes
        // onto the best-effort broadcast bus. The `done` frame ends collection
        // for this eval_id (the res-side cleanup covers the no-`done` path).
        if let Some(collector) = collectors.get(&eval_id) {
            if let Ok(mut acc) = collector.lock() {
                acc.push(frame.clone());
            }
            if is_done {
                collectors.remove(&eval_id);
            }
        }
        let msg = ReplFrameMsg {
            eval_id,
            workspace_id: workspace_id.clone(),
            frame,
            opener: Default::default(),
        };
        // Ignore send errors: a closed channel just means no connection is
        // currently subscribed, which is fine.
        let publish = || {
            let _ = frame_tx.send(msg);
        };
        match owner {
            Some(owner) => owner.end_then(eval_id, publish),
            None => publish(),
        }
        return None;
    }

    // Terminal res ack. Drop any collector for this run first — this is the
    // authoritative completion signal and is the ONLY close-out for a run that
    // emits no `done` frame (e.g. run_file on a missing path).
    if let Some(eval_id) = collector_ids.remove(&env.id) {
        collectors.remove(&eval_id);
    }
    match pending.remove(&env.id) {
        Some(reply) => {
            let _ = reply.send(Ok(env.payload));
        }
        None => {
            // Fire-and-forget eval's terminal ack — expected, not an error.
            tracing::debug!(id = env.id, op = %env.op, "repl res for untracked id (fire-and-forget ack); dropping");
        }
    }
    Some(env.id)
}

#[cfg(test)]
#[path = "supervisor_interrupt_guard_tests.rs"]
mod interrupt_guard_tests;

#[cfg(test)]
#[path = "supervisor_wire_request_tests.rs"]
mod wire_request_tests;
