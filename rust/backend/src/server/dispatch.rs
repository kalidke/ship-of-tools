//! The control session's op table: `place` says where each request op runs, `dispatch` runs one request frame
//! there, and `serve` hands it to its owner.

use super::conn::{ping_read_deadline, test_slow_concept_read_delay};
use crate::rows::ops::pty::handle_pty_open;
use crate::rows::reauth::answer_workspace_reauth;
use crate::sidecars::ops::{handle_monitor_history, handle_monitor_subscribe, handle_monitor_unsubscribe};
use super::context::Services;
use super::reply::{canonicalize_workspace_id, finish_dispatch, spawn_job, write_reply, Jobs, OutTx};
use sot_protocol::reply::HandlerOutput;
use super::*;

/// Where a request op runs. Off the loop is the default: while an inline op runs, the loop reads nothing else,
/// answers no ping and writes no event, so no op runs inline that can wait on a peer or an unbounded lock, or on a
/// child past the bounds [`INLINE`]'s doc names (the kernel's 10 s among them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// In the connection's loop ([`INLINE`]).
    Inline,
    /// A job holding one of the connection's `OFFLOOP_CONCURRENCY` permits, its reply written by the loop
    /// ([`POOLED`]).
    Pooled,
    /// A job without a permit that starts once the connection's previous job of its own queue has ended ([`ORDERED`]).
    Ordered,
    /// A job without a permit, its reply written by the loop: every op the three lists do not name.
    Job,
}

/// The ops a control session runs in its loop, each with its reason. An op is here only if it uses the loop's own
/// state or writer, or must keep its order on the connection, and it waits only on memory, the local disk, a capsule
/// op (5 s), the registry lock (1 s), a REPL slot settle (5 s), a kernel call made by `preview.set_scale` (10 s) or,
/// for `workspace.reauth` (sent only by a row's own client), a row's start lock: nothing that outlasts the window's
/// 90 s silence rule.
pub(super) const INLINE: &[(&str, &str)] = &[
    (op::PING, "the liveness answer never waits behind a job, and the first ping arms this connection's reaper"),
    (op::WORKSPACE_ACTIVATE, "it sets the loop's active workspace, which filters every later preview event, and holds its folder's \
     watcher, started before a read sent after it runs"),
    (op::MONITOR_SUBSCRIBE, "it sets the loop's monitor flag"),
    (op::MONITOR_UNSUBSCRIBE, "it clears the loop's monitor flag"),
    (op::MONITOR_HISTORY, "it answers from memory after the subscribe sent before it, so the first ticks are not cleared by a later \
     history"),
    (op::FE_PRESENCE, "it stamps this connection's person-input time as it arrives"),
    (op::FE_SESSIONS, "a later declaration replaces an earlier one"),
    (op::FE_SHOWN, "memory only; a later report replaces an earlier one"),
    (op::FE_WIDGETS, "memory only; a later report replaces an earlier one"),
    (op::PTY_OPEN, "it writes its reply on the loop's writer"),
    (op::WORKSPACE_REAUTH, "its reply goes out on the loop's writer before its effect runs (ADR 0046 decision 6)"),
    (op::FILE_DOWNLOAD, "it streams its chunks on the loop's writer, in order"),
    (op::PTY_INPUT, "keystrokes reach a row in the order they were sent"),
    (op::PTY_SCREEN, "a screen read follows the input sent before it"),
    (op::REPL_EVAL, "submissions reach a REPL in the order they were sent"),
    (op::REPL_RUN_FILE, "submissions reach a REPL in the order they were sent"),
    (op::AGENT_SEND, "UI notifications are published in the order they were sent"),
    (op::FILE_UPLOAD, "an upload's chunks are written in the order they were sent"),
    (op::FILE_WRITE, "a later request on this connection sees the write"),
    (op::FILE_DELETE, "a later request on this connection sees the delete"),
    (op::DIR_CREATE, "a later request on this connection sees the folder"),
    (op::CONCEPT_WRITE, "a later request on this connection sees the annotation"),
    (op::PREVIEW_SET_SCALE, "a preview.get sent after it sees the new scale"),
    (op::NAV_TOGGLE_HIDDEN, "a tree read sent after it sees the flag"),
    (op::DIRECTORY_LIST, "the picker applies the listing that echoes its path, and a `.` toggle sends two for one path"),
    (op::WORKSPACE_LIST, "the Sessions strip keeps the last list (`ui/control/replies.rs`)"),
    (op::CHAT_WATCH, "its reply is written before the loop reads another chat event, so no `chat.changed` for the channel precedes it; \
     it waits only on admission and memory, the snapshot being the owner's"),
    (op::CHAT_UNWATCH, "a `chat.changed` sent after its reply would be one the window already unwatched"),
];

/// The ops a control session runs off its loop one at a time, each with its reason: each starts once the one read before
/// it in its queue ([`queue`]) on the connection has ended (`Jobs::spawn_ordered`), so they take effect in the order sent and
/// the loop waits on none.
pub(super) const ORDERED: &[(&str, &str)] = &[
    (op::SELECTION_SET, "a later selection replaces an earlier one, so they apply in the order sent; a page's drawing or \
     selected words wait on the row's kernel, up to its 10 s bound behind a busy or starting kernel"),
    (op::TREE_ROOT, "the window applies tree replies newest-wins and relies on request order (`ui/nav/tree_store.rs`); the folder \
     may be on a network drive that has stopped answering, up to the listing's 10 s bound"),
    (op::TREE_CHILDREN, "as `tree.root`"),
];

/// The queue of an ordered op: a row's tree reads wait for that row's alone, so a folder that does not answer holds no other
/// row's tree and no selection; every other op has one queue of its own on the connection.
pub(super) fn queue(op: &str, payload: &serde_json::Value, rows: &crate::rows::Workspaces) -> String {
    if !matches!(op, op::TREE_ROOT | op::TREE_CHILDREN) {
        return op.to_string();
    }
    // A row is named by its id or its slug, or left out for the default one: one queue whichever it is named by.
    let row = rows.resolve(payload.get("workspace_id").and_then(serde_json::Value::as_str));
    format!("tree {}", row.map(|row| row.workspace_id.clone()).unwrap_or_default())
}

const COSTLY: &str = "costly work, a kernel call or an image decode: one connection's burst must not starve the runtime";

/// The ops that take one of the connection's `OFFLOOP_CONCURRENCY` permits.
pub(super) const POOLED: &[(&str, &str)] = &[
    (op::IMAGE_CROP, COSTLY),
    (op::KERNEL_REQUEST, COSTLY),
];

/// Where `op` runs: [`INLINE`], [`POOLED`], [`ORDERED`], or else a job without a permit.
pub(super) fn place(op: &str) -> Place {
    if INLINE.iter().any(|(o, _)| *o == op) {
        Place::Inline
    } else if POOLED.iter().any(|(o, _)| *o == op) {
        Place::Pooled
    } else if ORDERED.iter().any(|(o, _)| *o == op) {
        Place::Ordered
    } else {
        Place::Job
    }
}

/// What a handler may use: the daemon's shared state and this connection's identity, owned so a job can take a copy
/// off the loop. The loop's own state (its writer, read deadline, active workspace and monitor flag) is not here.
#[derive(Clone)]
pub(super) struct Shared {
    pub(super) services: Services,
    /// This connection's roster serial and client id, from its hello.
    pub(super) serial: u64,
    pub(super) client_id: String,
    /// The hello's declared host.
    pub(super) hello_host: Option<String>,
    /// Whether this connection is a window's, by its hello (`clients::window_name`); only a window's `selection.set`
    /// shares.
    pub(super) window: bool,
    /// This connection as the setter of rows' selections (`ClientGuard::selection`), which its end ends.
    pub(super) selection: crate::agents::selection::Setter,
    /// The REPL runs this connection's window numbered itself, written to it under the window's numbers
    /// (`CallerNumbers`, kept by the roster across the window's connections).
    pub(super) repl_numbers: crate::sidecars::repl::numbers::CallerNumbers,
    /// The owner of the pages this connection opens (`ClientGuard::site_owner`): its window's, kept across its redials.
    pub(super) site_owner: u64,
    /// This connection's permits for costly work: a pooled job's, and a preview's for its kernel call and its decode.
    pub(super) costly: Arc<Semaphore>,
    /// This connection's side of the chat watches.
    pub(super) chat_conn: crate::chat::watch::Conn,
}

/// Runs one request frame where [`place`] puts it: an inline op here, before the loop reads again, and any other as a
/// job whose reply returns over `out_tx`.
pub(super) async fn dispatch<W>(
    tx: &mut W, frame: Frame, shared: &Shared, deadline_armed: &mut bool,
    read_deadline: &mut tokio::time::Instant, active_workspace: &mut Option<String>, watching: &mut Option<Arc<Watcher>>,
    monitor_subscribed: &mut bool, jobs: &mut Jobs, out_tx: &OutTx,
) -> Result<()>
where
    W: AsyncWrite + Unpin,
{
    // Per-request service time (switch-latency Phase 1, 2026-09-08): logged at info above SLOW_REQUEST_MS so the
    // culprit op is identified, never inferred from a neighbouring log line.
    let started = std::time::Instant::now();
    let (req_id, op_name) = (frame.id, frame.op.clone());
    // The ops that use the loop's own state or writer; every other op goes to `serve`, here or as a job.
    let served = match frame.op.as_str() {
        op::PING => {
            // Opt-in arming (compatibility fix, post-review):
            // this connection's FIRST `ping`, whatever its role, arms the
            // read-deadline reaper -- never hello itself. A peer that never
            // pings (an old frontend or comm bridge not yet converged from
            // main) stays permanently unarmed and keeps today's behaviour:
            // never reaped by this path.
            if !*deadline_armed {
                *deadline_armed = true;
                *read_deadline = tokio::time::Instant::now() + ping_read_deadline();
            }
            crate::server::conn::handle_ping(req_id).await
        }
        op::WORKSPACE_ACTIVATE => {
            // Update `active_workspace` HERE, inline —
            // peek the raw
            // JSON for `workspace_id` before the typed parse the handler
            // does again, so a malformed payload still reaches the
            // handler's ordinary error path instead of silently
            // skipping the state update.
            //
            // Store the RESOLVED canonical id when it resolves. When it
            // doesn't (a stale id, or a race with a concurrent destroy),
            // record the raw hint verbatim rather than leaving the
            // PREVIOUS activation in place — the frontend just told us
            // its view moved off that workspace, so continuing to
            // filter by the stale one would leak the old view's events
            // into the new one. `preview_changed_visible` re-resolves at
            // write time and drops everything for an id that still
            // doesn't resolve then.
            let hinted = frame.payload.get("workspace_id").and_then(|v| v.as_str());
            let shown = shared.services.workspaces.resolve(hinted);
            *active_workspace = Some(
                shown
                    .as_ref()
                    .map(|ws| ws.workspace_id.clone())
                    .unwrap_or_else(|| hinted.unwrap_or_default().to_string()),
            );
            // Taken before the one held is let go, so activating the same workspace again keeps its watcher.
            *watching = shown.and_then(|ws| ws.watch(&shared.services.preview_changed_tx));
            crate::rows::ops::list::handle_workspace_activate(req_id, frame.payload, &shared.services.workspaces).await
        }
        op::MONITOR_SUBSCRIBE => {
            // Open this connection's live tick delivery (sampling is
            // already running). Reply with the host roster + base cadence
            // so the frontend can lay out panels before the first tick.
            *monitor_subscribed = true;
            handle_monitor_subscribe(req_id, &shared.services.workspaces)
        }
        op::MONITOR_UNSUBSCRIBE => {
            *monitor_subscribed = false;
            handle_monitor_unsubscribe(req_id)
        }
        op::PTY_OPEN => return handle_pty_open(tx, frame, &shared.services.workspaces).await,
        // ADR 0046 decision 6: the ONE op whose reply must be written
        // before its effect runs, because the caller IS the session
        // being replaced.
        op::WORKSPACE_REAUTH => return answer_workspace_reauth(tx, frame, &shared.services.workspaces).await,
        // Streams chunk frames straight to the socket (bounded memory),
        // so it writes its own frames and skips the response-write below.
        op::FILE_DOWNLOAD => return crate::files::transfer::stream_file_download(tx, req_id, frame.payload).await,
        _ => match place(&frame.op) {
            Place::Inline => serve(frame, shared).await,
            Place::Ordered => {
                let shared = shared.clone();
                let queue = queue(&op_name, &frame.payload, &shared.services.workspaces);
                jobs.spawn_ordered(queue, out_tx.clone(), req_id, op_name, async move { serve(frame, &shared).await });
                return Ok(());
            }
            off_loop => {
                let mut frame = frame;
                let permit = (off_loop == Place::Pooled).then(|| shared.costly.clone());
                if permit.is_some()
                    && !canonicalize_workspace_id(tx, &shared.services.workspaces, req_id, &op_name, &mut frame.payload).await?
                {
                    return Ok(());
                }
                let shared = shared.clone();
                spawn_job(jobs, permit, out_tx.clone(), req_id, op_name, async move { serve(frame, &shared).await });
                return Ok(());
            }
        },
    };
    // Service-time logging + per-request error containment (turns a
    // handler `Err` into one `handler_error` frame instead of ending the
    // connection) — shared with every off-loop job via `finish_dispatch`.
    for (out_frame, out_blob) in finish_dispatch(&op_name, req_id, started, served) {
        write_reply(tx, out_frame, out_blob).await?;
    }
    Ok(())
}

/// Hands one request to its owner's handler: every op but the few `dispatch` keeps for the loop's own state.
#[allow(clippy::too_many_lines, reason = "the op table: one arm per request op, each calling its owner; predates the 100-line limit")]
async fn serve(frame: Frame, shared: &Shared) -> Result<HandlerOutput> {
    let Services {
        session, mathjax, pluto, workspaces, ws_events_tx, clients, topology_store, topo_changed_tx, agent_events_tx,
        links, fe_command_tx, leases, chat, shared_ws, update, state_root, ..
    } = &shared.services;
    let (req_id, payload) = (frame.id, frame.payload);
    // Each arm evaluates to `Result<HandlerOutput>`; `finish_dispatch`
    // turns a handler `Err` into an error *frame* for this request
    // instead of letting it bubble out of `handle_connection` and tear
    // down the whole connection (pre-fix, one malformed payload for any
    // op dropped the socket and forced a full FE reconnect).
    match frame.op.as_str() {
        op::TREE_ROOT => crate::files::tree_ops::handle_tree_root(req_id, payload, session, workspaces).await,
        op::TREE_CHILDREN => crate::files::tree_ops::handle_tree_children(req_id, payload, session, workspaces).await,
        op::NAV_TOGGLE_HIDDEN => {
            crate::files::tree_ops::handle_nav_toggle_hidden(req_id, payload, session, workspaces).await
        }
        op::PREVIEW_GET => crate::files::preview::handle_preview_get(req_id, payload, session, workspaces, &shared.costly).await,
        op::PREVIEW_SET_SCALE => {
            crate::files::preview::scale::handle_preview_set_scale(req_id, payload, session, workspaces).await
        }
        // Decodes the source image and writes a NEW, uniquely-named capture
        // file — it never mutates any EXISTING shared state.
        op::IMAGE_CROP => crate::files::preview::crop::handle_image_crop(req_id, payload, session, workspaces).await,
        op::MATH_RENDER => crate::sidecars::ops::handle_math_render(req_id, payload, session, mathjax).await,
        op::PLUTO_OPEN => crate::sidecars::ops::handle_pluto_open(req_id, payload, session, pluto, workspaces).await,
        op::VIDEO_OPEN => crate::pages::ops::handle_video_open(req_id, payload, session).await,
        op::DOCS_OPEN => {
            // A window's pages (ADR 0029): owned by the window, so its redials keep them, and a full pool may take a
            // port only from a window the roster lists as away.
            let roster = clients.clone();
            crate::pages::ops::handle_docs_open(
                req_id, payload, session, shared.site_owner, shared.window, workspaces, move || roster.away_sites(),
            )
            .await
        }
        // The payload stays here: nothing in a request names the page or its rights.
        op::PROJECTS_PAGE => crate::pages::ops::handle_release_page(req_id, op::PROJECTS_PAGE, session, shared.site_owner, shared.window).await,
        op::WIDGETS_PAGE => crate::pages::ops::handle_release_page(req_id, op::WIDGETS_PAGE, session, shared.site_owner, shared.window).await,
        op::QUARTO_OPEN => crate::pages::ops::handle_quarto_open(req_id, payload, session, workspaces).await,
        op::FILE_UPLOAD => crate::files::transfer::handle_file_upload(req_id, payload, workspaces).await,
        op::KERNEL_REQUEST => crate::sidecars::ops::handle_kernel_request(req_id, payload, session, workspaces).await,
        op::CONCEPT_READ => {
            // Test-only (see `test_slow_concept_read_delay`): a no-op
            // sleep unless a test set the env var.
            let delay = test_slow_concept_read_delay();
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            crate::files::concept_ops::handle_concept_read(req_id, payload, session, workspaces).await
        }
        op::CONCEPT_WRITE => crate::files::concept_ops::handle_concept_write(req_id, payload, session, workspaces).await,
        op::CONCEPT_LIST => crate::files::concept_ops::handle_concept_list(req_id, payload, session, workspaces).await,
        op::FILE_READ => crate::files::io_ops::handle_file_read(req_id, payload, session, workspaces).await,
        op::FILE_WRITE => crate::files::io_ops::handle_file_write(req_id, payload, session, workspaces).await,
        op::FILE_DELETE => crate::files::io_ops::handle_file_delete(req_id, payload, session, workspaces).await,
        op::DIR_CREATE => crate::files::io_ops::handle_dir_create(req_id, payload, session, workspaces).await,
        op::REPL_EVAL => {
            crate::sidecars::repl::ops::handle_repl_eval(req_id, payload, session, workspaces, &shared.repl_numbers).await
        }
        op::REPL_RUN_FILE => {
            crate::sidecars::repl::ops::handle_repl_run_file(req_id, payload, session, workspaces, &shared.repl_numbers)
                .await
        }
        op::REPL_INTERRUPT => {
            crate::sidecars::repl::ops::handle_repl_interrupt(req_id, payload, session, workspaces, &shared.repl_numbers)
                .await
        }
        op::REPL_EXECUTE => {
            crate::sidecars::repl::execute::handle_repl_execute(req_id, payload, session, workspaces).await
        }
        op::SELECTION_SET => crate::agents::selection::handle_selection_set(req_id, payload, state_root.as_deref(), workspaces, shared.window, &shared.selection).await,
        op::DIRECTORY_LIST => crate::files::tree_ops::handle_directory_list(req_id, payload, session).await,
        op::WORKSPACE_CREATE => {
            crate::rows::ops::create::handle_workspace_create(req_id, payload, session, workspaces, ws_events_tx).await
        }
        op::WORKSPACE_LIST => crate::rows::ops::list::handle_workspace_list(req_id, payload, workspaces, pluto).await,
        op::ACCOUNTS_LIST => crate::agents::ops::handle_accounts_list(req_id, payload).await,
        op::AGENT_SEND => crate::comm::mail::relay::handle_agent_send(req_id, payload, agent_events_tx).await,
        op::COMM_FILE => crate::comm::mail::filer::handle_comm_file(req_id, payload, links).await,
        op::AGENT_JOIN => {
            crate::rows::ops::join::handle_agent_join(req_id, payload, workspaces, ws_events_tx).await
        }
        op::FE_COMMAND_SEND => {
            crate::clients::handle_fe_command_send(req_id, payload, fe_command_tx, clients).await
        }
        op::FE_PRESENCE => {
            // The ONLY place `last_person_input_at` is stamped from (2026-09-08 review rework, design point A): this op
            // alone is trustworthy evidence of a person, because the frontend sends it from its own real keyboard and
            // mouse input handlers, throttled there, never from a command file or another automated path. An earlier
            // design stamped it from ordinary navigation ops (`tree.root`, `preview.get`, `pty.write`, a
            // `workspace.activate` with `read: true`); every one of them had an automated producer too (reconnect
            // re-announces tree and preview requests, a badge-consuming `goto` fires them, an autostarted agent
            // writes into its own pane, a command-file `cycle_ws` could forge `read: true`), so they were deleted,
            // not patched.
            clients.touch_person_input(shared.serial);
            crate::clients::handle_fe_presence(req_id).await
        }
        op::FE_SESSIONS => crate::clients::handle_fe_sessions(req_id, payload, clients, Some(shared.serial)).await,
        op::FE_SHOWN => crate::clients::shown::handle_fe_shown(req_id, clients, shared.serial, shared.window, payload),
        op::FE_WIDGETS => crate::clients::shown::handle_fe_widgets(req_id, clients, shared.serial, shared.window, payload),
        op::FE_SHOWN_READ => crate::clients::shown::handle_fe_shown_read(req_id, clients, workspaces),
        op::UPDATE_CHECK => crate::update::handle_update_check(req_id, update).await,
        op::UPDATE_APPLY => crate::update::handle_update_apply(req_id, fe_command_tx, leases).await,
        op::VERSION_QUERY => {
            crate::clients::handle_version_query(req_id, clients, topology_store, topo_changed_tx, update, links).await
        }
        op::TOPOLOGY_SET => {
            crate::topology::set::handle_topology_set(
                req_id,
                payload,
                topology_store,
                workspaces,
                &crate::rows::store::declared_host(),
                shared.hello_host.as_deref(),
                topo_changed_tx,
            )
            .await
        }
        op::WORKSPACE_DESTROY => {
            crate::rows::ops::destroy::handle_workspace_destroy(req_id, payload, session, workspaces, ws_events_tx)
                .await
        }
        op::WORKSPACE_DELETE_CHAT => crate::rows::ops::kept_chats::handle_workspace_delete_chat(req_id, payload, workspaces, ws_events_tx).await,
        op::WORKSPACE_PLACE => crate::rows::ops::place::handle_workspace_place(req_id, payload, workspaces, ws_events_tx).await,
        op::WORKSPACE_RESTART => crate::rows::ops::restart::handle_workspace_restart(req_id, payload, workspaces, &shared.client_id).await,
        op::PTY_INPUT => {
            // ADR 0042 amendment (2026-09-07): answered.
            // `origin`, when present, is the handler's own
            // job to validate/prefer; this connection's `hello`
            // `client_id` is only the FALLBACK controller id.
            crate::rows::ops::pty::handle_pty_input(req_id, payload, workspaces, &shared.client_id).await
        }
        op::PTY_SCREEN => {
            // ADR 0042 amendment (2026-09-07): a watcher-only read —
            // no controller id needed, it never takes the pen.
            crate::rows::ops::pty::handle_pty_screen(req_id, payload, workspaces).await
        }
        // The 1.5 s prompt hold runs off the loop, without a preview-pool permit.
        op::PAGE_REPLY => crate::rows::ops::page_reply::handle_page_reply(req_id, payload, workspaces).await,
        op::MONITOR_HISTORY => handle_monitor_history(req_id, payload, workspaces),
        // The requests that reach Slack, and a seen, which is admitted as they are, are jobs: admission, a file's read and the Slack call never hold the connection.
        op::CHAT_RESOLVE => crate::chat::ops::resolve(req_id, payload, chat, workspaces).await,
        op::CHAT_HISTORY => crate::chat::ops::history(req_id, payload, chat, workspaces).await,
        op::CHAT_POST => crate::chat::ops::post(req_id, payload, chat, workspaces, shared.window).await,
        op::CHAT_POST_FILE => crate::chat::ops::post_file(req_id, payload, chat, workspaces, shared.window).await,
        op::CHAT_DELETE_POST => crate::chat::ops::delete_post(req_id, payload, chat, workspaces, shared.window).await,
        op::CHAT_READ => crate::chat::ops::read(req_id, payload, chat, workspaces).await,
        op::CHAT_SEEN => crate::chat::ops::seen(req_id, payload, chat, workspaces).await,
        op::CHAT_FILE => crate::chat::ops::file(req_id, payload, chat, workspaces).await,
        op::CHAT_WATCH => crate::chat::ops::watch(req_id, payload, chat, workspaces, &shared.chat_conn).await,
        op::CHAT_UNWATCH => crate::chat::ops::unwatch(req_id, payload, chat, &shared.chat_conn).await,
        // The setup ops: a window's, and jobs (Slack's calls, the files' writes and the reload's wait).
        op::CHAT_CONNECT => crate::chat::setup::connect(req_id, payload, chat, workspaces, shared.window).await,
        op::CHAT_CHANNELS => crate::chat::setup::channels(req_id, payload, chat, workspaces, shared.window).await,
        op::CHAT_PAIR => crate::chat::setup::pair(req_id, payload, chat, workspaces, shared.window).await,
        op::CHAT_ROW_PAIR => crate::chat::setup::row_pair(req_id, payload, chat, workspaces).await,
        // A read of memory, any connection's, a job as the others are.
        op::CHAT_WORKSPACES => crate::chat::setup::workspaces(req_id, payload, chat).await,
        // The shared workspace: a join waits on a server and the disk, so it is a job; the status reads memory.
        op::SHARED_JOIN => crate::shared_service::join_op(req_id, payload, shared_ws).await,
        op::SHARED_STATUS => crate::shared_service::status_op(req_id, shared_ws),
        // A node or an invitation waits on the server's answer and a read, so each is a job too.
        op::SHARED_NODE => crate::shared_service::node_op(req_id, payload, shared_ws).await,
        op::SHARED_INVITE => crate::shared_service::invite_op(req_id, payload, shared_ws).await,
        // A session's read and change of the shared workspace: jobs as well, one waiting on the store and the other on the server.
        op::SHARED_ROW_READ => crate::shared_service::row_read_op(req_id, payload, shared_ws, workspaces).await,
        op::SHARED_ROW_CHANGE => crate::shared_service::row_change_op(req_id, payload, shared_ws, workspaces).await,
        // A window's read of the hub's project tree: a job as well, waiting on the store.
        op::SHARED_PROJECTS => crate::shared_service::projects_op(req_id, payload, shared_ws, workspaces).await,
        // A place opened as files of its project's chat: a job, waiting on the store, on `git` and on a folder that may be a mount.
        op::SHARED_OPEN_PLACE => crate::shared_service::open_place_op(req_id, payload, shared_ws, workspaces).await,
        other => {
            tracing::warn!(op = %other, "unknown op");
            let payload = serde_json::json!({ "error": format!("unknown op: {other}") });
            Ok(vec![(Frame::res(req_id, other, payload), None)])
        }
    }
}

#[cfg(test)]
#[path = "dispatch_place_tests.rs"]
mod place_tests;

#[cfg(test)]
#[path = "chat_ops_tests.rs"]
mod chat_ops_tests;

#[cfg(test)]
#[path = "chat_watch_tests.rs"]
mod chat_watch_tests;

#[cfg(test)]
#[path = "chat_mail_tests.rs"]
mod chat_mail_tests;

#[cfg(test)]
#[path = "chat_setup_tests.rs"]
mod chat_setup_tests;

#[cfg(test)]
#[path = "chat_counts_tests.rs"]
mod chat_counts_tests;

#[cfg(test)]
#[path = "selection_order_tests.rs"]
mod selection_order_tests;
