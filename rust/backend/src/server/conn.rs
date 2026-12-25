//! One connection: its read-deadline reaper, its admission at the first frame (`handle_connection`), the handoff of a
//! connection that becomes a pipe or a lease (`hand_off`) and its control loop (`serve_control`, with `select_once`
//! for one pass of its select).

use super::dispatch::{dispatch, Shared};
use super::events::{
    recv_or_pending, write_agent_message, write_chat_event, write_fe_command, write_monitor_tick,
    write_preview_changed, write_repl_frame, write_shared_changed, write_topology_changed, write_chat_counts, write_update_state, write_workspace_changed,
};
use super::hello::{admit_hello, handle_hello, parse_first_frame, register_hello, Admitted, HelloRefusal};
use super::reply::{finish_dispatch, write_reply, Jobs, OutTx, OFFLOOP_CONCURRENCY};
use sot_protocol::reply::HandlerOutput;
use super::*;
use sot_protocol::HANDOFF_ROLE;

/// The write half of a connection whose close owes its peer nothing (ADR 0027). On Windows the session pipe's drop
/// waits, in interprocess's one linger thread, until the peer has read what the daemon wrote; a peer that never reads
/// would hold every later close behind it. `abandon` drops that wait for this connection only.
pub(super) trait Abandon {
    fn abandon(&self);
}

impl Abandon for interprocess::local_socket::tokio::SendHalf {
    fn abandon(&self) {
        // On Unix a closed socket's peer still reads what was written, and nothing waits.
        #[cfg(windows)]
        {
            let Self::NamedPipe(half) = self;
            let pipe: &interprocess::os::windows::named_pipe::tokio::SendPipeStream<
                interprocess::os::windows::named_pipe::pipe_mode::Bytes,
            > = half.as_ref();
            pipe.assume_flushed();
        }
    }
}

/// How long a connection may take to send its first frame, and a `handoff` connection its next one after its hello: a
/// peer of this account that connects and says nothing must not hold a task (ADR 0049 `## User isolation`). Every client
/// writes its hello at once (the window's own hello bound is 30 s), so this never ends an honest connection. At the
/// bound the connection is closed with nothing written.
const ADMISSION_READ_BOUND: std::time::Duration = std::time::Duration::from_secs(10);

/// Read deadline for a connection that has pinged
/// (topology plan §F step 2, D10 — the half-open-roster fix). Since 0.4.0
/// the daemon has had no keepalive, and `WRITE_TIMEOUT` above never fires
/// for a tunnelled peer (its writes always drain into sshd's Unix-socket
/// side) — a closed laptop stayed in the roster for 15 min to 2 h. No
/// frame AT ALL from the peer within this long means treat the connection
/// as dead: drop it and reap it through the same `ClientGuard::drop` path
/// as a clean exit (`clients.rs:329`). Three times the client-side `ping`
/// interval (30s — the frontend transport): one missed tick is noise, three in a row is a dead peer.
/// A connection that never pings (a one-shot `cli` or `agent`, or a peer too
/// old to ping) never gates on this.
const PING_READ_DEADLINE: std::time::Duration = std::time::Duration::from_secs(90);

/// `SOT_TEST_PING_READ_DEADLINE_MS` overrides [`PING_READ_DEADLINE`] for
/// tests — same `OnceLock`-cached-once-per-process convention as
/// `test_slow_concept_read_delay` (read once, before any connection can
/// have started, never something a client controls per-request). Unset in
/// every real deployment.
pub(super) fn ping_read_deadline() -> std::time::Duration {
    static OVERRIDE_MS: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let override_ms = *OVERRIDE_MS.get_or_init(|| {
        std::env::var("SOT_TEST_PING_READ_DEADLINE_MS")
            .ok()
            .and_then(|s| s.parse().ok())
    });
    override_ms
        .map(std::time::Duration::from_millis)
        .unwrap_or(PING_READ_DEADLINE)
}

/// Test-only knob (switch-latency Phase 1): an integration test needs ONE
/// request it can make deterministically slow, through the real wire
/// protocol, to prove a later cheap request's reply doesn't wait behind it
/// on the same connection — no existing op is slow on demand without
/// something a CI sandbox can't assume (a real Julia kernel, a large file
/// already on disk). Reads `SOT_TEST_SLOW_CONCEPT_READ_MS` ONCE per process
/// via `OnceLock`, so it can only ever be a fixed value a test harness set
/// before spawning the daemon — never something a client controls
/// per-request. Unset (or unparseable) is `0`, a no-op sleep: production
/// never sets this, so every real deployment gets zero delay.
pub(super) fn test_slow_concept_read_delay() -> std::time::Duration {
    static DELAY_MS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let ms = *DELAY_MS.get_or_init(|| {
        std::env::var("SOT_TEST_SLOW_CONCEPT_READ_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    });
    std::time::Duration::from_millis(ms)
}

/// Read one frame while *owning* the buffered reader, handing it back with
/// the result. Lets the per-connection select! loop keep a single in-flight
/// read future across iterations so a cancelled select! *pauses* a mid-blob
/// read rather than dropping it — `codec::read_frame` is NOT cancellation-safe
/// (it reads the `\n` envelope then `read_exact`s the blob tail across two
/// awaits). Mirrors the frontend transport fix (commit 8746b74).
async fn read_owned<R: AsyncRead + Unpin>(
    mut rx: tokio::io::BufReader<R>,
) -> (tokio::io::BufReader<R>, Result<(Frame, Option<Vec<u8>>)>) {
    let res = codec::read_frame(&mut rx).await;
    (rx, res)
}

pub(super) async fn handle_connection<R, W>(
    rx: R,
    mut tx: W,
    services: Services,
    peer: Option<sot_platform::identity::challenge::PeerAuthenticated>,
) -> Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin + Abandon,
{
    // CANCEL-SAFETY: `read_frame` is NOT cancellation-safe (it reads the `\n`
    // envelope then `read_exact`s the blob tail across two awaits). Polling
    // `codec::read_frame(&mut rx)` directly as a select! arm meant that when
    // another arm (pty bytes / watcher change) completed mid-blob, select!
    // dropped the half-read future: the envelope was consumed but the blob
    // tail was not, so the next read parsed leftover binary as a JSON envelope
    // and failed, dropping the connection. Hold one read future across loop
    // iterations and poll it by `&mut`, so a cancelled select! pauses it (it
    // resumes mid-blob next iteration). The future owns the reader (via
    // `read_owned`) and hands it back on completion. Mirrors frontend 8746b74;
    // lower-risk here (frontend→backend reqs rarely carry blob tails) but the
    // same latent footgun. Flagged from the Windows side 2026-05-26.
    let mut buffered = codec::buffered(rx);

    // ADR 0035: a proxy connection becomes a raw byte pipe — it must never enter the multiplexed control loop below
    // (where it would share the loop with requests and could head-of-line-block pty/repl traffic).
    //
    // Admission two (ADR 0049 `## User isolation`; admission one is the peer read at accept): every connection
    // starts with a hello that parses and is accepted — protocol, declared host and OS account, the host's account
    // record — and until then nothing is served and nothing is sent but its refusal. The hello's role says what
    // the connection becomes: `handoff` leaves for a byte pipe or a lease after the hello's reply (`hand_off`);
    // every other role is a control session at once, so a client that only listens after its hello (the hub link)
    // is sent its events.
    let first = match tokio::time::timeout(ADMISSION_READ_BOUND, codec::read_envelope(&mut buffered)).await {
        Ok(Ok(read)) => read,
        Ok(Err(e)) => {
            tracing::debug!(error = %e, "first read failed before any frame; closing");
            return Ok(());
        }
        Err(_) => {
            tracing::debug!("no first frame within the admission bound; closing");
            return Ok(());
        }
    };
    let admitted = parse_first_frame(&first).and_then(|hello| admit_hello(hello, &services.clients));
    let hello = match admitted {
        Ok(hello) => hello,
        Err(HelloRefusal(payload)) => {
            let (_, revision) = services.session.snapshot().await;
            let refusal = Frame::res(first.id, &first.op, payload).with_rev(revision);
            return write_reply(&mut tx, refusal, None).await;
        }
    };
    if hello.hello().role == HANDOFF_ROLE {
        return hand_off(buffered, tx, first.id, hello, &services, peer).await;
    }

    let ended = serve_control(&mut tx, buffered, first.id, hello, services).await;
    // No end of a control session owes its peer bytes: a reap, a write the daemon could not finish, a frame it would
    // not read and a second hello forfeit the unread replies, and a peer that closed has read what it wanted. So its
    // close never waits for the peer to read.
    tx.abandon();
    ended
}

/// A connection whose hello said `handoff`: answers the hello, reads its one next frame and gives the connection to
/// that frame's owner — a proxied page port (`proxy.connect`), a capsule lane (`lane.connect`) or a window lease
/// (`fe.lease`). Any other frame is `bad_request` and the end. It is never listed in the roster and never serves the
/// control ops.
async fn hand_off<R, W>(
    mut rx: tokio::io::BufReader<R>, mut tx: W, hello_id: u64, hello: Admitted, services: &Services,
    peer: Option<sot_platform::identity::challenge::PeerAuthenticated>,
) -> Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin + Abandon,
{
    // A handoff connection is no window's: it names no REPL run.
    let hello = hello.into_hello();
    let reply = handle_hello(hello_id, hello, &services.session, &services.files_mode, services.label.as_deref(), &services.clients, Default::default(), None).await?;
    if let Some((frame, blob)) = reply.into_iter().next() {
        write_reply(&mut tx, frame, blob).await?;
    }
    let (next, _blob) = match tokio::time::timeout(ADMISSION_READ_BOUND, codec::read_frame(&mut rx)).await {
        Ok(Ok(read)) => read,
        Ok(Err(e)) => {
            tracing::debug!(error = %e, "handoff connection closed before its frame");
            tx.abandon();
            return Ok(());
        }
        Err(_) => {
            tracing::debug!("no frame after a handoff hello within the admission bound; closing");
            tx.abandon();
            return Ok(());
        }
    };
    match (next.kind, next.op.as_str()) {
        (Kind::Req, op::PROXY_CONNECT) => {
            tracing::info!("proxy.connect — a raw pipe");
            crate::pages::proxy::handle_proxy_connect(rx, tx, next).await
        }
        // ADR 0045 decision 2: on every host, exactly like `rows/ops/lane_bridge.rs` itself is compiled on every
        // host — one attach path, local or remote.
        (Kind::Req, op::LANE_CONNECT) => {
            tracing::info!("lane.connect — a raw pipe");
            crate::rows::ops::lane_bridge::handle_lane_connect(rx, tx, next, &services.workspaces).await
        }
        // A lease (1.2) is a connection of its own: it never enters the request loop, the reaper or any handler.
        (Kind::Req, op::FE_LEASE) => {
            tracing::info!(?peer, "fe.lease — a lease connection");
            let state_root = sot_platform::host::state_dir::sot_state_dir();
            let held = crate::lifecycle::lease::hold(rx, &mut tx, next, peer, &services.leases, state_root.as_deref()).await;
            // A lease whose reply or notice could not be written is a peer given up on: closed without the wait.
            if held.is_err() {
                tx.abandon();
            }
            held
        }
        _ => {
            let message = "a handoff connection's next frame is proxy.connect, lane.connect or fe.lease";
            sot_protocol::reply::reject(&mut tx, next.id, &next.op, "bad_request", message).await
        }
    }
}

/// Runs one control session: the per-connection state, then the frame loop and its op table.
async fn serve_control<R, W>(
    tx: &mut W, buffered: tokio::io::BufReader<R>, hello_id: u64, hello: Admitted, services: Services,
) -> Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut read_fut = Some(Box::pin(read_owned(buffered)));
    tracing::debug!("connection ready");


    // Half-open reaper (topology plan §F step 2). A tunnelled connection
    // (a window, a bridge, a guest daemon's hub link) reaches this daemon
    // as sshd's Unix-socket side, so `WRITE_TIMEOUT` above never fires for
    // it — a half-open peer's death is otherwise noticed only when the
    // OS-level TCP side gives up (15 min to 2 h).
    //
    // Opt-in by ping (compatibility fix, post-review): the gate is
    // `deadline_armed`, which flips true only on this connection's FIRST
    // `ping`, whatever its role — never at hello. A peer too old to send
    // ping (a frontend box or a comm bridge that hasn't converged from main
    // yet) never arms, so it keeps TODAY's behaviour exactly: never reaped
    // by this path. Arming at hello instead would have dropped every such
    // peer every 90s forever (endless reconnect churn, a message-loss
    // window each cycle) — the stale-roster defect this step fixes then
    // persists only for clients too old to ping, which is correct and
    // self-healing as they upgrade.
    //
    // Once armed, `read_deadline` is a fixed point in time — bumped
    // forward to `now + ping_read_deadline()` every time ANY frame is read
    // from this connection (not only `ping`; ordinary traffic is just as
    // much proof of life), never recomputed relative to "now" at each
    // select! poll, so re-entering select! every loop iteration doesn't
    // itself push it out. The initial `Instant::now()` here is never
    // acted on: the corresponding select! arm and the bump below are both
    // `deadline_armed`-gated, and that starts false.
    let mut deadline_armed = false;
    let mut read_deadline = tokio::time::Instant::now();

    // This connection's active workspace, made EXPLICIT via `workspace.activate`
    // (`op::WORKSPACE_ACTIVATE`) — the frontend's single "switch chrome" entry
    // point (`switch_to_workspace`, ui/session/switch.rs) fires it UNCONDITIONALLY as the
    // very first wire action of any switch, including a UI-cache hit that
    // fires no other request at all, and a switch back to the default
    // workspace. Also fired once on reconnect, right after `hello` succeeds.
    // A prior revision of this fix INFERRED the active workspace from
    // whichever op's `workspace_id` happened to arrive next — dropped
    // (Codex review): a cache hit fired no op, so the daemon could sit on a
    // stale workspace indefinitely, and a client reconnect's initial
    // default-workspace fetch could clobber a resumed non-default workspace
    // before the frontend got around to re-requesting it.
    //
    // Stores ONLY the canonical `workspace_id` (never a cached slug/root
    // tuple): resolving fresh at every use (`preview_changed_visible`) is
    // what makes a same-slug reinsertion, an uncanonical stored root, or a
    // stale slug match after a destroy-then-recreate impossible to leak —
    // there is no cache left to go stale.
    //
    // `None` = never activated (a fresh connection, before its first
    // `workspace.activate`) — keeps seeing every `preview.changed` event,
    // exactly as before this filter existed. `Some(id)` where `id` no longer
    // RESOLVES (the workspace was destroyed since activation, or the
    // activate itself named something that never resolved) is a DIFFERENT
    // state — `preview_changed_visible` drops every event in that case
    // rather than falling back to "send everything": the connection told us
    // it was viewing a specific workspace, so there is no view left to serve
    // traffic to until the next successful activate.
    let mut active_workspace: Option<String> = None;
    // The watcher of the active workspace's folder. Held here, so the folder
    // is watched while this connection (or another) shows the workspace and no
    // longer: the next activate replaces it and the connection's end drops it.
    let mut watching: Option<Arc<Watcher>> = None;

    // One file-watcher subscription per connection. Each connection writes
    // its own preview.changed evt frame; the broadcast channel's per-
    // receiver lag detection lets us notice and log if this connection is
    // falling behind editor saves.
    let mut watcher_rx = Some(services.preview_changed_tx.subscribe());

    // One workspace-lifecycle subscription per connection. Always present
    // (the channel is created unconditionally in `run`), like the watcher
    // receiver above, which is always `Some`. Each connection writes its own
    // `workspace.changed` evt frame; the broadcast's per-receiver lag
    // detection surfaces a connection that fell behind.
    let mut ws_events_rx = services.ws_events_tx.subscribe();

    // One topology subscription per connection, same shape as the
    // workspace-lifecycle bus above (plan §B): each connection writes its
    // own `topology.changed` evt frame so Hosts mode refreshes live.
    let mut topo_changed_rx = services.topo_changed_tx.subscribe();

    // One agent-relay subscription per connection. Like the workspace bus
    // it's always present (channel created unconditionally in `run`). Each
    // connection writes its own `agent.message` evt frame; the broadcast's
    // per-receiver lag detection surfaces a connection that fell behind.
    let mut agent_events_rx = services.agent_events_tx.subscribe();

    // One FE-command subscription per connection (ADR 0025). Like the agent
    // bus it's always present (channel created unconditionally in `run`). Each
    // connection writes its own `fe.command` evt frame; the broadcast's
    // per-receiver lag detection surfaces a connection that fell behind.
    let mut fe_command_rx = services.fe_command_tx.subscribe();

    // One REPL-frame subscription per connection. Streamed eval frames arrive
    // here (published by the per-workspace REPL supervisor); each connection
    // writes its own `repl.frame` evt frame. Like the agent bus, always
    // present; the broadcast's per-receiver lag detection surfaces a
    // connection that fell behind a fast-printing eval.
    let mut repl_frame_rx = services.repl_frame_tx.subscribe();

    // Monitor tick bus (ADR 0020). Sampling is always-on; this connection only
    // forwards ticks while its drawer is open — `monitor.subscribe` flips the
    // flag, `monitor.unsubscribe` clears it. The receiver is still polled while
    // unsubscribed so it never lags (the client gets fresh ticks on subscribe).
    // Held as an `Option` like `watcher_rx`: `run` installs the hub before any
    // connection is accepted, so it is `None` only where a test builds the
    // registry without one.
    let mut monitor_rx = services.workspaces.monitor_hub().map(|h| h.subscribe());
    let mut monitor_subscribed = false;

    // Off-loop jobs (switch-latency Phase 1; the default since
    // DAEMON-INLINE): every op the op table does not run inline
    // (`dispatch::place`) runs as its own task in `jobs`, a pooled one
    // bounded to `OFFLOOP_CONCURRENCY` concurrent (the semaphore is acquired INSIDE
    // each job, never here, so queuing one never blocks reading the next
    // frame), an ordered one after the one read before it. `tx` stays this loop's alone — a job has no way to reach the
    // socket, so it hands its finished reply to `out_tx` and the loop
    // (`out_rx`, drained in the select below) writes it exactly like an
    // inline reply. Dropping `jobs` (this function returning, any path)
    // detaches whatever is still running (`Jobs`): a job ends on its own
    // bounds, and its reply, with nobody left to write it, is dropped.
    let (out_tx, mut out_rx): (OutTx, _) = mpsc::channel(OFFLOOP_CONCURRENCY);
    let mut jobs = Jobs::default();
    let job_sem = Arc::new(Semaphore::new(OFFLOOP_CONCURRENCY));

    // This connection's chat watches: subscribed here, like the buses above, so no event between is lost, and dropped
    // with the connection (any end of this function), which releases every slot it holds.
    let mut chat_watch = services.chat.hub().connect();

    // A `link` connection is a daemon that files for its own comm folder: the hub offers it the `comm.file`
    // requests its own folder cannot file, and reads its answers (`comm::mail::links`). It is attached before it is on
    // the roster, so a connection the roster lists is already offered filings.
    let hello_host = hello.hello().host.clone();
    let reads_color = hello.hello().reads_terminal_color;
    let mut link = (hello.hello().role == sot_protocol::LINK_ROLE).then(|| services.links.attach(hello_host.clone().unwrap_or_default()));
    // A link's read bound starts here, not at its first `ping`: a computer that went to sleep before its link's first ping
    // (30 s after its hello) would otherwise stay attached, offered every handle and named in every silent verdict, for as
    // long as the connection stood. Every link since 0.6.6 pings, so the bound never ends an honest link; the opt-in by
    // ping above stays for the other roles, whose old peers do not ping.
    if link.is_some() {
        deadline_armed = true;
        read_deadline = tokio::time::Instant::now() + ping_read_deadline();
    }

    // Connected-client registry entry (ADR 0010/0013): registered here, after the bus subscriptions above so no
    // event between them is lost and before the hello's reply so `clients_connected` counts this connection, and
    // held for its lifetime; the guard deregisters on any exit path (clean EOF, error, task drop). The roster holds
    // control sessions only. The connection's declared host (`HelloReq.host`, ADR 0046 decision 1) is what
    // `topology.set`'s "can't remove yourself" refusal reads (`server/dispatch.rs`, `op::TOPOLOGY_SET`).
    let client_guard = Some(register_hello(&hello, &services.clients));
    let shared = Shared {
        services: services.clone(),
        serial: client_guard.as_ref().map_or(0, |g| g.serial()),
        client_id: client_guard.as_ref().map(|g| g.client_id().to_string()).unwrap_or_default(),
        hello_host,
        window: crate::clients::window_name(&hello.hello().role, hello.hello().name.as_deref()).is_some(),
        selection: client_guard.as_ref().map(crate::clients::ClientGuard::selection).expect("registered above"),
        repl_numbers: client_guard.as_ref().map(crate::clients::ClientGuard::numbers).unwrap_or_default(),
        site_owner: client_guard.as_ref().map_or(0, crate::clients::ClientGuard::site_owner),
        chat_conn: chat_watch.conn.clone(),
    };
    // The window's REPL runs still running, read now that this connection is subscribed to the frame bus above: the
    // `done` of each run named is published after this, so this connection is written it; and what each run a REPL's
    // host carried over a restart printed before (its frames after are written to this connection).
    let running = crate::sidecars::repl::numbers::hello_running(&shared.repl_numbers, &repl_frame_rx);
    let hello = hello.into_hello();
    // The state of the daemon's update for the hello's reply and this connection's reader of each change after it,
    // taken in one step (`Status::reader`): the reply followed by the `update.state` evt frames is the owner's own
    // sequence. Both read memory only: no hello and no event waits on the disk.
    let (update, mut update_rx) = services.update.reader();
    let update = Some(update);
    // A window is told when what `shared.projects` answers changes, from before it can have read it: no other connection
    // holds the tree.
    let mut shared_rx = shared.window.then(|| services.shared_ws.reader());
    // A connection that reads the counts of new posts is given the state with the reader of each change after it, in one step.
    let counts = hello.reads_chat_counts.then(|| chat_watch.read_counts());
    let hello_reply = handle_hello(hello_id, hello, &services.session, &services.files_mode, services.label.as_deref(), &services.clients, running, update).await;
    for (frame, blob) in finish_dispatch(op::HELLO, hello_id, std::time::Instant::now(), hello_reply) {
        write_reply(tx, frame, blob).await?;
    }
    if let Some(counts) = counts {
        write_chat_counts(tx, counts).await?;
    }
    // A window's hello begins a reading of the armed update and does not wait for it: an update another program
    // armed since the last reading reaches this window as an event. Readings run one at a time (the owner's rule).
    if shared.window {
        let update = services.update.clone();
        tokio::spawn(async move { update.reconcile().await });
    }

    loop {
        let frame = match select_once(
            tx, &mut read_fut, &mut out_rx, &mut watcher_rx, &mut ws_events_rx, &mut topo_changed_rx,
            &mut agent_events_rx, &mut link, &mut fe_command_rx, &mut repl_frame_rx, &mut monitor_rx,
            &mut chat_watch, &mut update_rx, &mut shared_rx, &mut jobs, read_deadline, deadline_armed, monitor_subscribed, &active_workspace, &services.workspaces,
            &client_guard, &services.clients, &shared.repl_numbers, reads_color,
        )
        .await?
        {
            Woke::Read(done) => {
                let (rx_back, wire) = done;
                read_fut = Some(Box::pin(read_owned(rx_back)));
                match wire {
                    Ok((f, _blob)) => f,
                    Err(e) => {
                        tracing::debug!(error = %e, "read_frame returned; closing");
                        return Ok(());
                    }
                }
            }
            Woke::Again => {
                // The active workspace may be gone since, or made again under its name with another folder (its
                // `workspace.changed` wakes this loop): the folder watched is the one it has now, or none.
                if watching.is_some() {
                    let shown = services.workspaces.resolve(active_workspace.as_deref());
                    watching = shown.and_then(|ws| ws.watch(&services.preview_changed_tx));
                }
                continue;
            }
            Woke::Reap => return Ok(()),
        };

        // Any frame from an ARMED connection is proof of life — push the
        // reaper deadline back out (topology plan §F step 2). Deliberately
        // unconditional on the op: ordinary traffic counts exactly as much
        // as a `ping`, so a busy connection never needs one. Before this
        // connection's first `ping` (`deadline_armed` still false) this is
        // a no-op.
        if deadline_armed {
            read_deadline = tokio::time::Instant::now() + ping_read_deadline();
        }

        // A link's response answers an offer the hub wrote to it.
        if let (Kind::Res, Some(end)) = (&frame.kind, link.as_mut()) {
            end.answer(frame);
            continue;
        }
        if frame.kind != Kind::Req {
            tracing::debug!(?frame.kind, op = %frame.op, "ignoring non-req frame");
            continue;
        }
        // One hello per connection, the one that admitted it: a second closes the connection with no reply.
        if frame.op == op::HELLO {
            tracing::info!("a second hello on one connection: closing it unanswered");
            return Ok(());
        }

        dispatch(
            tx, frame, &shared, &mut deadline_armed, &mut read_deadline, &mut active_workspace, &mut watching,
            &mut monitor_subscribed, &mut jobs, &job_sem, &out_tx,
        )
        .await?;
    }
}

/// What one pass of a control session's select produced.
enum Woke<R> {
    /// The read future finished: the reader back, and what it read.
    Read((tokio::io::BufReader<R>, Result<(Frame, Option<Vec<u8>>)>)),
    /// An event or a job reply was handled; wait again.
    Again,
    /// The read deadline passed: end the connection.
    Reap,
}

/// Waits for the next thing a control session must act on and handles every event but a read.
async fn select_once<R, W, F>(
    tx: &mut W, read_fut: &mut Option<std::pin::Pin<Box<F>>>,
    out_rx: &mut mpsc::Receiver<(Frame, Option<Vec<u8>>)>,
    watcher_rx: &mut Option<broadcast::Receiver<PreviewChanged>>,
    ws_events_rx: &mut broadcast::Receiver<WorkspaceChanged>,
    topo_changed_rx: &mut broadcast::Receiver<crate::topology::store::TopologyChanged>,
    agent_events_rx: &mut broadcast::Receiver<AgentMessage>, link: &mut Option<crate::comm::mail::links::LinkEnd>,
    fe_command_rx: &mut broadcast::Receiver<FeCommandEvt>, repl_frame_rx: &mut broadcast::Receiver<ReplFrameMsg>,
    monitor_rx: &mut Option<broadcast::Receiver<HostLatest>>, chat_watch: &mut crate::chat::watch::Watcher,
    update_rx: &mut crate::update::Reader, shared_rx: &mut Option<crate::shared_service::Reader>, jobs: &mut JoinSet<()>,
    read_deadline: tokio::time::Instant, deadline_armed: bool, monitor_subscribed: bool,
    active_workspace: &Option<String>, workspaces: &Workspaces, client_guard: &Option<crate::clients::ClientGuard>,
    clients: &Clients,
    repl_numbers: &crate::sidecars::repl::numbers::CallerNumbers, reads_color: bool,
) -> Result<Woke<R>>
where
    W: AsyncWrite + Unpin,
    F: std::future::Future<Output = (tokio::io::BufReader<R>, Result<(Frame, Option<Vec<u8>>)>)>,
{
    // The idle bound is checked on every turn, not only when the timer's arm wins the biased select below: a peer that
    // sends nothing while events stream to it keeps an earlier arm ready, and would never be reaped.
    if deadline_armed && tokio::time::Instant::now() >= read_deadline {
        tracing::info!("no frame within the read deadline; reaping half-open connection");
        return Ok(Woke::Reap);
    }
    tokio::select! {
        biased;
        Some((frame, blob)) = out_rx.recv() => {
            write_reply(tx, frame, blob).await?;
            Ok(Woke::Again)
        }
        done = read_fut.as_mut().expect("read_fut is always Some at loop top") => Ok(Woke::Read(done)),
        change = recv_or_pending(watcher_rx) => {
            write_preview_changed(
                tx,
                change,
                active_workspace.as_deref(),
                &workspaces,
            )
            .await?;
            Ok(Woke::Again)
        }
        wsc = ws_events_rx.recv() => {
            write_workspace_changed(tx, wsc).await?;
            Ok(Woke::Again)
        }
        tpc = topo_changed_rx.recv() => {
            write_topology_changed(tx, tpc).await?;
            Ok(Woke::Again)
        }
        msg = agent_events_rx.recv() => {
            write_agent_message(tx, msg).await?;
            Ok(Woke::Again)
        }
        offer = crate::comm::mail::links::next_offer(link) => {
            let frame = link.as_mut().expect("only a link is offered a filing").request(offer)?;
            write_reply(tx, frame, None).await?;
            Ok(Woke::Again)
        }
        fc = fe_command_rx.recv() => {
            write_fe_command(tx, fc, client_guard.as_ref().map(|g| g.serial())).await?;
            Ok(Woke::Again)
        }
        rf = repl_frame_rx.recv() => {
            write_repl_frame(tx, rf, client_guard.as_ref().map(|g| g.serial()), clients, repl_numbers, reads_color).await?;
            Ok(Woke::Again)
        }
        tick = recv_or_pending(monitor_rx) => {
            if monitor_subscribed {
                write_monitor_tick(tx, tick).await?;
            }
            Ok(Woke::Again)
        }
        evt = chat_watch.rx.recv() => {
            write_chat_event(tx, evt, &chat_watch.conn).await?;
            Ok(Woke::Again)
        }
        state = update_rx.changed() => {
            write_update_state(tx, state).await?;
            Ok(Woke::Again)
        }
        () = async { match shared_rx { Some(shared) => shared.changed().await, None => std::future::pending().await } } => {
            write_shared_changed(tx).await?;
            Ok(Woke::Again)
        }
        counts = crate::chat::watch::counts_changed(&mut chat_watch.counts) => {
            write_chat_counts(tx, counts).await?;
            Ok(Woke::Again)
        }
        Some(res) = jobs.join_next(), if !jobs.is_empty() => {
            if let Err(e) = res {
                tracing::error!(error = %e, "off-loop job panicked");
            }
            Ok(Woke::Again)
        }
        // Topology plan §F step 2: an ARMED connection (has sent at
        // least one `ping`, whatever its role) that has since sent no
        // frame at all within `ping_read_deadline()` is dead — reap
        // it exactly like a clean EOF. Guarded on `deadline_armed`, so
        // this arm stays inert — never even polled — before hello and
        // for a peer that has never sent a `ping` at all (opt-in by
        // ping: see the arming comment where `deadline_armed` is
        // declared).
        () = tokio::time::sleep_until(read_deadline), if deadline_armed => {
            tracing::info!("no frame within the read deadline; reaping half-open connection");
            Ok(Woke::Reap)
        }
    }
}

/// `ping` (topology plan §F step 2): a bare liveness ack, no side effect
/// beyond answering. The first `ping` arms the connection's read deadline,
/// whatever its role (`dispatch`), and `serve_control` resets it on EVERY
/// frame it reads after that (not only `ping` ones) — this handler stays a
/// pure echo so it needs no registry access, unlike `fe.presence`.
pub async fn handle_ping(req_id: u64) -> Result<HandlerOutput> {
    Ok(vec![(
        Frame::res(
            req_id,
            op::PING,
            serde_json::to_value(sot_protocol::PingRes { ok: true })?,
        ),
        None,
    )])
}

#[cfg(test)]
#[path = "conn_select_once_wire_tests.rs"]
mod select_once_wire_tests;

#[cfg(test)]
#[path = "conn_shared_tests.rs"]
mod shared_tests;

#[cfg(test)]
#[path = "conn_update_tests.rs"]
mod update_tests;

#[cfg(test)]
#[path = "conn_watch_tests.rs"]
mod watch_tests;
