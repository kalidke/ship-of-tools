//! The per-bus evt writers (`write_*`), each turning one broadcast item into its evt frame, and `recv_or_pending` for
//! the two buses a connection holds as `Option` (`Some` in `run`'s connections; `None` only in tests).

use super::*;

/// The next item of a bus a connection holds as an `Option` (the watcher and
/// monitor receivers; `None` only in tests); pending forever when `rx` is
/// `None`, so its arm never fires.
pub(super) async fn recv_or_pending<T: Clone>(
    rx: &mut Option<broadcast::Receiver<T>>,
) -> Result<T, broadcast::error::RecvError> {
    match rx {
        Some(r) => r.recv().await,
        None => std::future::pending().await,
    }
}

/// Tells the client its connection lost `skipped` events on the bus whose events travel as `bus` (an op name): one
/// `bus.lost` evt through the connection's own writer, so a failed write ends the connection as any other does.
/// Always `Ok(true)`: a frame was written.
async fn write_bus_lost<W>(tx: &mut W, bus: &str, skipped: u64) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    let payload = serde_json::to_value(sot_protocol::ops::BusLostEvt { bus: bus.to_string(), skipped })?;
    write_frame_to(tx, &Frame::evt(op::BUS_LOST, payload), None).await?;
    Ok(true)
}

/// Whether a `preview.changed` event should reach a connection whose active
/// workspace is `active_workspace_id` — the CANONICAL id from this
/// connection's last `workspace.activate` (see `active_workspace`'s
/// declaration in `handle_connection`). Resolves it FRESH against
/// `workspaces` on every call rather than trusting a cached slug/root: a
/// same-slug reinsertion, an uncanonical stored root, or a stale slug match
/// after a destroy-then-recreate can otherwise leak a wrong answer.
///
/// - `None` = never activated (a fresh connection, before its first
///   `workspace.activate`) — keeps seeing every event, exactly as before
///   this filter existed.
/// - `Some(id)` that no longer resolves (the workspace was destroyed since
///   activation) drops EVERY event — deliberately not "send everything":
///   the connection told us it was viewing a specific workspace, and that
///   workspace is gone, so there is no view left to serve traffic to.
/// - `Some(id)` that resolves: the SAME two-path predicate
///   `resolve_preview_changed` applies frontend-side
///   (`rust/frontend/src/ui/preview/pane.rs`), just evaluated once at fan-out instead of
///   once per received-and-discarded frame — (a) the event is tagged with
///   the active workspace's slug, or (b) workspaces overlap (umbrella roots
///   registered over the same tree, watch budgets capping a watcher's
///   coverage) so the event's absolute path lies under the active
///   workspace's CANONICAL root (`FilesMode::root_path`, not the raw stored
///   `project_root`) even when tagged with a different slug. A tag-only
///   filter would break case (b) — that's why the frontend never used one,
///   and why this mirrors its rule instead of inventing a simpler one.
///
/// Containment reuses `crate::files::confine::path_within_root` (component-aware; correctly
/// rejects the lookalike sibling `/a/wsx` against root `/a/ws`, and — unlike
/// a bare `/`-only prefix check — handles a native Windows event path from
/// `notify`, which is `\`-separated). `path_within_root` treats the root
/// itself as contained; a `preview.changed` for the root path itself (rare —
/// a rename/touch of the project directory node) is intentionally excluded
/// here, matching this filter's original behaviour.
fn preview_changed_visible(
    change: &PreviewChanged,
    active_workspace_id: Option<&str>,
    workspaces: &Workspaces,
) -> bool {
    let Some(id) = active_workspace_id else {
        return true;
    };
    let Some(ws) = workspaces.resolve(Some(id)) else {
        return false;
    };
    if change.workspace_id.as_deref() == Some(ws.slug.as_str()) {
        return true;
    }
    // `files_mode()` errors only if the root has vanished from disk since
    // construction (or on the very first call, if it never canonicalized at
    // all) — fall back to the tag-only check above rather than guessing at
    // containment with an un-canonicalized path.
    match ws.files_mode() {
        Ok(fm) => {
            let root = fm.root_path();
            change.path != root && crate::files::confine::path_within_root(&change.path, root)
        }
        Err(_) => false,
    }
}

/// Translates one watcher event into a `preview.changed` evt frame on the
/// wire — but only when `active_workspace_id` says this connection can use
/// it (`preview_changed_visible`); otherwise the event is silently dropped
/// here, before a frame decode/JSON-parse/redraw is spent on the frontend
/// for traffic it would have discarded anyway (the measured flood this
/// filter exists for). Returns `Ok(true)` if a frame was written, `Ok(false)`
/// if the receiver was closed, or if the event was filtered for this
/// connection's active workspace (skip and keep the connection alive either
/// way). A lagged receiver writes a `bus.lost` frame and also returns `Ok(true)`.
///
/// No `.with_rev(...)` on the outgoing frame, deliberately: `preview.changed`
/// is NOT part of the session revision ring (`watcher.rs` never calls
/// `Session::bump` for it) — see that module's header comment for why a
/// reconnect doesn't need to replay these. Stamping a revision here would
/// silently re-couple this event to the ring's watermark bookkeeping the
/// other half of that fix removes.
pub(super) async fn write_preview_changed<W>(
    tx: &mut W,
    change: Result<PreviewChanged, broadcast::error::RecvError>,
    active_workspace_id: Option<&str>,
    workspaces: &Workspaces,
) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    match change {
        Ok(c) => {
            if !preview_changed_visible(&c, active_workspace_id, workspaces) {
                return Ok(false);
            }
            let payload = serde_json::json!({
                "path": c.path.to_string_lossy(),
                "node_id": c.node_id,
                "kind": c.kind.as_str(),
                "workspace_id": c.workspace_id,
            });
            let frame = Frame::evt(op::PREVIEW_CHANGED, payload);
            write_frame_to(tx, &frame, None).await?;
            Ok(true)
        }
        Err(broadcast::error::RecvError::Lagged(n)) => {
            tracing::warn!(
                skipped = n,
                "preview watcher lagged on this connection; client missed file events"
            );
            write_bus_lost(tx, op::PREVIEW_CHANGED, n).await
        }
        Err(broadcast::error::RecvError::Closed) => {
            tracing::debug!("preview watcher channel closed");
            Ok(false)
        }
    }
}

/// Translates one workspace lifecycle event into a `workspace.changed` evt
/// frame on the wire. Returns `Ok(true)` if a frame was written, `Ok(false)`
/// if the receiver was closed (keep the connection alive); a lagged one writes `bus.lost`.
pub(super) async fn write_workspace_changed<W>(
    tx: &mut W,
    change: Result<WorkspaceChanged, broadcast::error::RecvError>,
) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    match change {
        Ok(c) => {
            let payload = serde_json::json!({
                "action": c.action,
                "slug": c.slug,
                "workspace_id": c.workspace_id,
            });
            let frame = Frame::evt(op::WORKSPACE_CHANGED, payload);
            write_frame_to(tx, &frame, None).await?;
            Ok(true)
        }
        Err(broadcast::error::RecvError::Lagged(n)) => {
            tracing::warn!(
                skipped = n,
                "workspace event bus lagged on this connection; client missed workspace changes"
            );
            write_bus_lost(tx, op::WORKSPACE_CHANGED, n).await
        }
        Err(broadcast::error::RecvError::Closed) => {
            tracing::debug!("workspace event bus channel closed");
            Ok(false)
        }
    }
}

/// Translates one topology write into a `topology.changed` evt frame.
/// Mirrors `write_workspace_changed`.
pub(super) async fn write_topology_changed<W>(
    tx: &mut W,
    change: Result<crate::topology::store::TopologyChanged, broadcast::error::RecvError>,
) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    match change {
        Ok(c) => {
            let payload = serde_json::json!({ "hash": c.hash });
            let frame = Frame::evt(op::TOPOLOGY_CHANGED, payload);
            write_frame_to(tx, &frame, None).await?;
            Ok(true)
        }
        Err(broadcast::error::RecvError::Lagged(n)) => {
            tracing::warn!(
                skipped = n,
                "topology event bus lagged on this connection; client missed a topology change"
            );
            write_bus_lost(tx, op::TOPOLOGY_CHANGED, n).await
        }
        Err(broadcast::error::RecvError::Closed) => {
            tracing::debug!("topology event bus channel closed");
            Ok(false)
        }
    }
}

/// One change of the state of this daemon's update as one `update.state` evt frame carrying the latest state. The
/// owner's channel holds one value and has no lag, so this event never needs `bus.lost`.
pub(super) async fn write_update_state<W>(tx: &mut W, state: sot_protocol::UpdateState) -> Result<()>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    write_frame_to(tx, &Frame::evt(op::UPDATE_STATE, serde_json::to_value(state)?), None).await
}

/// One state of the counts of new posts as one `chat.counts` evt frame carrying the latest state. The hub's channel holds
/// one value and has no lag, so this event never needs `bus.lost`.
pub(super) async fn write_chat_counts<W>(tx: &mut W, counts: sot_protocol::ops::ChatCounts) -> Result<()>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    write_frame_to(tx, &Frame::evt(op::CHAT_COUNTS, serde_json::to_value(counts)?), None).await
}

/// One telling that what `shared.projects` answers may have changed, as one `shared.changed` evt frame that carries nothing:
/// the window reads the tree itself. A telling not yet written holds every later change, so this event never needs
/// `bus.lost`.
pub(super) async fn write_shared_changed<W>(tx: &mut W) -> Result<()>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    write_frame_to(tx, &Frame::evt(op::SHARED_CHANGED, serde_json::json!({})), None).await
}

/// Translates one relayed agent message into an `agent.message` evt frame on
/// the wire. Returns `Ok(true)` if a frame was written, `Ok(false)` if the
/// receiver was closed (keep the connection alive); a lagged one writes `bus.lost`.
pub(super) async fn write_agent_message<W>(
    tx: &mut W,
    msg: Result<AgentMessage, broadcast::error::RecvError>,
) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    match msg {
        Ok(m) => {
            let payload = serde_json::json!({
                "from": m.from,
                "to": m.to,
                "text": m.text,
                "ts": m.ts,
            });
            let frame = Frame::evt(op::AGENT_MESSAGE, payload);
            write_frame_to(tx, &frame, None).await?;
            Ok(true)
        }
        Err(broadcast::error::RecvError::Lagged(n)) => {
            tracing::warn!(
                skipped = n,
                "agent relay bus lagged on this connection; client missed messages"
            );
            write_bus_lost(tx, op::AGENT_MESSAGE, n).await
        }
        Err(broadcast::error::RecvError::Closed) => {
            tracing::debug!("agent relay bus channel closed");
            Ok(false)
        }
    }
}

/// Translates one FE command into an `fe.command` evt frame on the wire
/// (ADR 0025). Returns `Ok(true)` if a frame was written OR correctly
/// filtered out for this connection, `Ok(false)` if the receiver was closed
/// (keep the connection alive); a lagged one writes `bus.lost`. The evt is broadcast to
/// every connection; ordinarily the FE self-filters on `target`, but when
/// `e.target_serial` names a specific connection (2026-09-08 review rework,
/// design point B — exclusive delivery by connection identity, not merely a
/// handle string that two connections could share) this connection drops
/// the event outright, without writing anything, unless its own `my_serial`
/// matches. An explicit `--fe <handle>` send carries `target_serial: None`
/// and keeps today's behaviour: every connection gets it and self-filters
/// on `target`.
pub(super) async fn write_fe_command<W>(
    tx: &mut W,
    evt: Result<FeCommandEvt, broadcast::error::RecvError>,
    my_serial: Option<u64>,
) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    match evt {
        Ok(e) => {
            if let Some(want) = e.target_serial {
                if my_serial != Some(want) {
                    return Ok(true);
                }
            }
            let frame = Frame::evt(op::FE_COMMAND, serde_json::to_value(e)?);
            write_frame_to(tx, &frame, None).await?;
            Ok(true)
        }
        Err(broadcast::error::RecvError::Lagged(n)) => {
            tracing::warn!(
                skipped = n,
                "fe command bus lagged on this connection; client missed commands"
            );
            write_bus_lost(tx, op::FE_COMMAND, n).await
        }
        Err(broadcast::error::RecvError::Closed) => {
            tracing::debug!("fe command bus channel closed");
            Ok(false)
        }
    }
}

/// Translates one streamed REPL frame into a `repl.frame` evt frame on the
/// wire, as this connection is written it (`CallerNumbers::outgoing`: its
/// window's own runs under the window's numbers). Returns `Ok(true)` if a frame was written,
/// `Ok(false)` if the frame is not for this connection or the receiver was
/// closed (keep the connection alive); a lagged one writes `bus.lost`. The `frame` value is
/// otherwise passed through verbatim — its `{kind, ...}` shape is
/// kernel-defined, so the backend stays oblivious to new frame kinds — except
/// the two rewrites `repl_frame_for` makes: a page every frontend would open, and the escapes of a connection that
/// does not read them.
pub(super) async fn write_repl_frame<W>(
    tx: &mut W,
    msg: Result<ReplFrameMsg, broadcast::error::RecvError>,
    my_serial: Option<u64>,
    clients: &Clients,
    numbers: &crate::sidecars::repl::numbers::CallerNumbers,
    reads_color: bool,
) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    match msg {
        Ok(m) => {
            let Some(m) = numbers.outgoing(m) else {
                return Ok(false);
            };
            let payload = serde_json::json!({
                "eval_id": m.eval_id,
                "workspace_id": m.workspace_id,
                "frame": repl_frame_for(&m, my_serial, clients, reads_color),
            });
            let frame = Frame::evt(op::REPL_FRAME, payload);
            write_frame_to(tx, &frame, None).await?;
            Ok(true)
        }
        Err(broadcast::error::RecvError::Lagged(n)) => {
            tracing::warn!(
                skipped = n,
                "repl frame bus lagged on this connection; client missed frames"
            );
            write_bus_lost(tx, op::REPL_FRAME, n).await
        }
        Err(broadcast::error::RecvError::Closed) => {
            tracing::debug!("repl frame bus channel closed");
            Ok(false)
        }
    }
}

/// The frame `m` is written as to the connection `my_serial`. A `browser` frame every frontend would open (`open`
/// true or absent: `wglshow(fig)`) opens in one window, the window in use (`ClientsSnapshot::in_use`), and in none when
/// the window a person used last is away: a browser open goes to the window a person is at, and two browsers on one
/// `wglshow` figure resize its one scene against each other.
/// The window is chosen once per frame, by the first connection that writes it (`ReplFrameMsg::opener`), and every
/// other connection is sent the frame with `open: false` and no `fe`.
/// A connection whose hello did not say it reads terminal escapes (`HelloReq::reads_terminal_color`) is sent the text of a
/// `stdout`, `stderr`, `value` or `error` frame with its whole escape sequences taken out, the color of an eval a person
/// typed among them, and any ESC left (one that starts no whole sequence) a space, so it is sent no ESC byte at all.
/// Every other frame is written as it came.
fn repl_frame_for(m: &ReplFrameMsg, my_serial: Option<u64>, clients: &Clients, reads_color: bool) -> serde_json::Value {
    let mut frame = m.frame.clone();
    if !reads_color && matches!(frame["kind"].as_str(), Some("stdout" | "stderr" | "value" | "error")) {
        for field in ["text", "message"] {
            if let Some(serde_json::Value::String(text)) = frame.get_mut(field) {
                if text.contains('\u{1b}') {
                    // A whole sequence goes; an ESC that starts none (a program's own byte, or the half of a sequence
                    // two writes split) is drawn by v0.7.2's cell rule as a space, so it is sent as one.
                    *text = sot_protocol::escapes::strip_escapes(text).replace('\u{1b}', " ");
                }
            }
        }
    }
    if frame["kind"] != "browser" || frame.get("open").is_some_and(|open| open != true) {
        return frame;
    }
    let opener = *m.opener.get_or_init(|| {
        let (to, why) = clients.snapshot_with_active().in_use().ok()?;
        tracing::info!(workspace_id = ?m.workspace_id, to = %to.handle, why, "repl browser frame opens on one window");
        Some(to.serial)
    });
    if opener != my_serial {
        if let Some(fields) = frame.as_object_mut() {
            fields.insert("open".into(), false.into());
            fields.remove("fe");
        }
    }
    frame
}

/// Translates one monitor tick into a `monitor.tick` evt (one host per evt; the
/// frontend merges by host). A lag writes `bus.lost`; a close writes nothing and keeps the connection alive.
pub(super) async fn write_monitor_tick<W>(
    tx: &mut W,
    msg: Result<HostLatest, broadcast::error::RecvError>,
) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    match msg {
        Ok(m) => {
            let evt = MonitorTickEvt { hosts: vec![m] };
            let frame = Frame::evt(op::MONITOR_TICK, serde_json::to_value(evt)?);
            write_frame_to(tx, &frame, None).await?;
            Ok(true)
        }
        Err(broadcast::error::RecvError::Lagged(n)) => {
            tracing::warn!(
                skipped = n,
                "monitor bus lagged on this connection"
            );
            write_bus_lost(tx, op::MONITOR_TICK, n).await
        }
        Err(broadcast::error::RecvError::Closed) => {
            tracing::debug!("monitor bus channel closed");
            Ok(false)
        }
    }
}

/// Translates one chat event into its evt frame for the connection `conn`. A `chat.changed` is written only when the
/// connection still watches its channel when it reaches the loop (a connection that never watched, or that unwatched or
/// was refused since, is written none), and a `chat.status` only to the connections its entries name, each its own.
/// A lagged one writes `bus.lost` for `chat.changed`; what a window does with it is the window's.
pub(super) async fn write_chat_event<W>(
    tx: &mut W,
    evt: Result<crate::chat::watch::Evt, broadcast::error::RecvError>,
    conn: &crate::chat::watch::Conn,
) -> Result<bool>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    use crate::chat::watch::Evt;
    match evt {
        Ok(Evt::Changed(e)) if conn.watches(&e.workspace, e.channel.as_str()) => {
            write_frame_to(tx, &Frame::evt(op::CHAT_CHANGED, serde_json::to_value(e)?), None).await?;
            Ok(true)
        }
        Ok(Evt::Status(entries)) => match entries.iter().find(|(c, _)| conn.is(*c)) {
            Some((_, s)) => {
                write_frame_to(tx, &Frame::evt(op::CHAT_STATUS, serde_json::to_value(s)?), None).await?;
                Ok(true)
            }
            None => Ok(false),
        },
        Ok(Evt::Changed(_)) => Ok(false),
        Err(broadcast::error::RecvError::Lagged(n)) => {
            tracing::warn!(skipped = n, "chat events lagged on this connection; client missed chat changes");
            write_bus_lost(tx, op::CHAT_CHANGED, n).await
        }
        Err(broadcast::error::RecvError::Closed) => Ok(false),
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
