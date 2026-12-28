//! workspace.activate, .create, .list, .destroy, .delete_chat, accounts.list, fe.presence, fe.sessions, fe.shown, pty.open, agent.send: the requests (send_<op>: write the frame, then record its PendingKind).
//! Their replies (on_<op>: the reply frame becomes an IncomingEvt).

use super::*;

/// One row of the `workspace.list` response. Mirrors
/// `sot_protocol::WorkspaceListEntry` so the chrome can store it
/// without a protocol dependency on every consumer.
#[derive(Debug, Clone)]
pub struct WorkspaceInfo {
    pub workspace_id: String,
    pub slug: String,
    pub label: String,
    pub project_root: String,
    /// The wire's `canonical_root`: `project_root` as the daemon's file tree resolved it, the spelling of every
    /// `preview.changed` path. `None` from a daemon that sends none.
    pub canonical_root: Option<String>,
    pub session_name: String,
    pub kernel_running: bool,
    pub is_default: bool,
    /// Which agent this workspace auto-starts: "claude" | "codex" | "none".
    /// A host's DEFAULT row with `agent == "none"` is the inert anchor (ADR
    /// 0042 amendments 2026-09-04 / 2026-09-06), on every runtime —
    /// `session_host_children` filters it out of the Sessions tree entirely
    /// rather than rendering it as a session.
    pub agent: String,
    pub codex_terminal_only: bool,
    /// Contract (b): the FE launches claude (ccb) on first attach to a
    /// workspace with `autostart_claude == true`. `agent_name` is the comm
    /// handle the bootstrap joins as (informational on the FE side).
    pub autostart_claude: bool,
    pub agent_name: String,
    /// The sot-comm handle the session inside this workspace actually
    /// declared via `agent.join` — the **joined** handle, mirroring the
    /// wire's `WorkspaceListEntry.agent_handle`. Distinct from
    /// `agent_name` above, which is only what the workspace was CREATED
    /// to expect: the two can differ, and only this one is what a sender
    /// actually addresses. `WorkspaceInfo` doesn't derive
    /// Serialize/Deserialize (it's constructed by hand from the wire
    /// type at the one parse site below), so there's no `#[serde(default)]`
    /// to mirror here — empty string = never joined, same as the wire
    /// field's own empty-string-means-absent convention.
    pub agent_handle: String,
    /// Persisted spawn brief from the wire (mirrors the daemon's
    /// `WorkspaceListEntry.task`). The FE no longer delivers briefs (decided
    /// 2026-06-16 — comm-spawn owns task delivery via a durable
    /// post-spawn comm message), so this is retained for protocol parity but
    /// intentionally unread on the FE side.
    #[allow(dead_code)]
    pub task: String,
    /// State-nav (ADR 0023 seam): the agent's work state read from the
    /// sot-comm registry by the daemon and copied onto the entry (the
    /// FE can't read the registry — separate machine/HOME). One of
    /// "working" | "idle" | "waiting" | "blocked" | "done"; "" when absent.
    pub agent_state: String,
    /// One-line glance of what the agent is doing / just did. "" when absent.
    pub agent_summary: String,
    /// ISO8601 (RFC3339) timestamp of the last state write — drives the
    /// staleness aging of a "working" that's gone quiet. "" when absent.
    pub agent_status_at: String,
    /// The wire's `active_at`: the row's last activity as its daemon computed it, the time the recent order sorts by.
    /// "" from a daemon that predates the field; the recent order then sorts that row by `agent_status_at`.
    pub active_at: String,
    /// Lifecycle of the workspace's persistent REPL child: "not_started" |
    /// "starting" (spawned, precompiling — NOT dead) | "ready" | "dead";
    /// "" from a daemon that predates the field. Mirrors the `lifecycle`
    /// repl.frame evt for FEs that (re)connect mid-boot.
    pub repl_state: String,
    /// ADR 0042 slice L1a/L1b: `"tmux"` | `"capsule"` — which runtime
    /// hosts this workspace's agent pane. `""` from a daemon that
    /// predates L1a. ADR 0042 shrink round (rule A): no longer consulted
    /// by the attach path at all — `attach_session_to_bl` always sends
    /// `pty.open` and lets the daemon's own `attach_direct` reply decide
    /// (the only kind this build's daemon sends), so an old daemon (or
    /// one reporting `""`) changes nothing there either.
    ///
    /// Deserialized on every platform (the wire contract doesn't fork by
    /// FE OS). Historically read by ui/ only from `#[cfg(windows)]`
    /// call sites (L1b fix 5: capsule has nothing to attach to off
    /// Windows) — 2026-09-04 amendment adds one platform-agnostic
    /// reader, `session_host_children`'s inert-anchor filter, which must
    /// tell a Windows capsule default row (`agent == "none"` there means
    /// "never seeded an agent") apart from a shared backend's own TMUX
    /// default row (`agent == "none"` there is normal — the SoT LLM
    /// lives in the drawer). `""` from a daemon that predates L1a reads
    /// as neither and is simply never filtered.
    pub runtime: String,
    /// The supervisor-lane phase (ADR 0041 Lifecycle, snake_case),
    /// `"stopped"` (its state directory was never created — no supervisor
    /// has ever run for it), or `"unreachable"` (the lane could not be
    /// queried at all), or `"queued"` (the boot resume holds its start until its
    /// turn) — `Some` only for `runtime == "capsule"` rows.
    /// Folded into the Sessions row's glance line (`capsule_phase_tag`).
    pub phase: Option<String>,
    /// Per-session accounts: the
    /// login directory this row's agent runs under. `""` = the agent's
    /// default directory — the common case, and the only value from a
    /// daemon that predates the field.
    pub account: String,
    /// The wire's `not_woken_by_mail`: a Ready Codex session whose agent started without Ship of Tools' Codex hooks and
    /// names no conversation, so mail to it starts no turn. False from a daemon that predates the field.
    pub not_woken_by_mail: bool,
    /// The session's mail waits for a person: an interrupted Codex conversation that needs a prompt, or a draft in a Claude
    /// session's input box that holds its wake back.
    pub mail_waits_for_prompt: bool,
    /// The wire's `project` and `widgets` (wire guarantee 20): the session's project and the widgets of its folder as its
    /// daemon listed them, none from a daemon that predates them. The window's declaration of its sessions carries both, and
    /// the Projects mode lists a session by its project.
    pub project: Option<sot_protocol::ProjectRef>,
    pub widgets: Vec<sot_protocol::Widget>,
    /// The wire's `project_chat` (wire guarantee 22): the session is its project's chat, which the daemon made. False
    /// from a daemon that predates the field.
    pub project_chat: bool,
}

impl WorkspaceInfo {
    /// The daemon's default row in its inert-anchor state: home-rooted, no
    /// agent, not a session -- on EVERY host (decided 2026-09-06: a row
    /// that looks like a session but cannot be closed, and invites an LLM
    /// pane it must not have, confuses; the SoT LLM lives in the drawer, and
    /// Ship of Tools development runs in its own workspace row like any
    /// other project). Shared by the Sessions tree (`session_host_children`)
    /// and the bottom strip's cache build (`fresh_workspace_caches`) so the
    /// two never drift on what "inert" means.
    pub(crate) fn is_inert_anchor(&self) -> bool {
        self.is_default && self.agent == "none"
    }
}

/// One row of the `accounts.list` response. Mirrors `sot_protocol::AccountEntry`.
/// `"default"` sorts first.
#[derive(Debug, Clone)]
pub struct AccountInfo {
    pub name: String,
    pub kinds: Vec<String>,
    pub logged_in: std::collections::HashMap<String, bool>,
}

impl AccountInfo {
    /// True if none of this account's declared kinds have a login here —
    /// the new-session prompt dims the row and appends "(not logged in)",
    /// still selectable: the daemon refuses with the exact fix command.
    pub fn any_logged_in(&self) -> bool {
        self.kinds.iter().any(|k| self.logged_in.get(k).copied().unwrap_or(false))
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceCreatedInfo {
    #[allow(dead_code)] // exposed by the protocol; frontend currently
    // keys off slug for active_workspace_id, but the
    // canonical id is what disk/IO consumers want
    pub workspace_id: String,
    pub slug: String,
    pub label: String,
    pub project_root: String,
    pub session_name: String,
    /// The create was a project's chat and this computer already had one: this is that session and nothing was made
    /// (wire guarantee 22).
    pub existed: bool,
    /// Only for an ended chat that was started again: whether its conversation came back, and why not.
    pub reopened: Option<sot_protocol::Reopened>,
}

/// `workspace.place` reply payload: the row and the project it now has.
#[derive(Debug, Clone)]
pub struct WorkspacePlacedInfo {
    pub workspace_id: String,
    pub slug: String,
    pub project: Option<sot_protocol::ProjectRef>,
}

/// `workspace.destroy` reply payload. `toml_removed`
/// reflects what the daemon actually did; the chrome surfaces it in
/// the status line so the user can spot a half-success. (The daemon
/// always answers the wire's `tmux_killed` with false, so it is not kept.)
#[derive(Debug, Clone)]
pub struct WorkspaceDestroyedInfo {
    #[allow(dead_code)] // mirrors WorkspaceCreatedInfo; future routing
    // may need the canonical id even though slug is
    // what handlers key off today.
    pub workspace_id: String,
    pub slug: String,
    pub label: String,
    pub toml_removed: bool,
    /// `Some(detail)` when the backend kept the row instead of removing
    /// it (the default workspace's capsule run was ended in place — see
    /// `sot_protocol::ops::WorkspaceDestroyRes::kept`); `None` for an
    /// ordinary destroy where the row is actually gone.
    pub kept: Option<String>,
    /// The session was a project's chat and the chat stays, ended, in the next list's `EndedChats`.
    pub chat_kept: bool,
}

pub(crate) async fn send_workspace_activate<W: AsyncWrite + Unpin>(
    mut tx: W,
    id: u64,
    workspace_id: Option<String>,
    read: bool,
) -> Result<()> {
    tracing::debug!(?workspace_id, read, id, "→ workspace.activate");
    codec::write_frame(
        &mut tx,
        &Frame::req(
            id,
            op::WORKSPACE_ACTIVATE,
            serde_json::to_value(WorkspaceActivateReq {
                workspace_id,
                read,
            })?,
        ),
        None,
    )
    .await?;
    // No PendingKind: the FE doesn't act on the echoed
    // canonical id today; an unmatched response id is
    // silently ignored (same idiom as ToggleHidden above).
    Ok(())
}

pub(crate) async fn send_fe_presence<W: AsyncWrite + Unpin>(
    mut tx: W,
    id: u64,
) -> Result<()> {
    tracing::debug!(id, "→ fe.presence");
    codec::write_frame(
        &mut tx,
        &Frame::req(id, op::FE_PRESENCE, serde_json::to_value(FePresenceReq {})?),
        None,
    )
    .await?;
    // No PendingKind: fire-and-forget, same idiom as
    // ToggleHidden/WorkspaceActivate above.
    Ok(())
}

pub(crate) async fn send_fe_shown<W: AsyncWrite + Unpin>(
    mut tx: W,
    id: u64,
    req: sot_protocol::ops::FeShownReq,
) -> Result<()> {
    tracing::debug!(id, row = req.row.is_some(), "→ fe.shown");
    codec::write_frame(&mut tx, &Frame::req(id, op::FE_SHOWN, serde_json::to_value(req)?), None).await?;
    // No PendingKind: fire-and-forget, same idiom as FePresence above.
    Ok(())
}

/// `fe.widgets`: the other computers' sessions with widgets, for the hub's Widgets page. No `PendingKind`: the ack is ignored.
pub(crate) async fn send_fe_widgets<W: AsyncWrite + Unpin>(mut tx: W, id: u64, sessions: Vec<sot_protocol::SessionWidgets>) -> Result<()> {
    tracing::debug!(id, count = sessions.len(), "→ fe.widgets");
    codec::write_frame(&mut tx, &Frame::req(id, op::FE_WIDGETS, serde_json::to_value(sot_protocol::FeWidgetsReq { sessions })?), None).await?;
    Ok(())
}

pub(crate) async fn send_fe_sessions<W: AsyncWrite + Unpin>(
    mut tx: W,
    id: u64,
    sessions: Vec<sot_protocol::DeclaredSession>,
) -> Result<()> {
    tracing::debug!(id, count = sessions.len(), "→ fe.sessions");
    codec::write_frame(
        &mut tx,
        &Frame::req(
            id,
            op::FE_SESSIONS,
            serde_json::to_value(sot_protocol::FeSessionsReq { sessions })?,
        ),
        None,
    )
    .await?;
    // No PendingKind: fire-and-forget, same idiom as
    // FePresence above.
    Ok(())
}

pub(crate) async fn send_pty_open<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
    cols: u16,
    rows: u16,
    target: Option<String>,
    user_switch: bool,
) -> Result<()> {
    tracing::debug!(cols, rows, ?target, user_switch, id, "→ pty.open");
    // L1b fix 1: cloned BEFORE the move into
    // `PtyOpenReq` below — the pending entry must
    // remember exactly what this request targeted so
    // the reply (in particular an `attach_direct`
    // refusal) is never applied to a different row.
    let pending_target = target.clone();
    codec::write_frame(
        &mut tx,
        &Frame::req(
            id,
            op::PTY_OPEN,
            serde_json::to_value(PtyOpenReq { cols, rows, target, user_switch })?,
        ),
        None,
    )
    .await?;
    pending.insert(id, PendingKind::PtyOpen { target: pending_target });
    Ok(())
}

pub(crate) async fn send_workspace_create<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
    label: String,
    project_root: String,
    autostart_claude: bool,
    agent: String,
    account: Option<String>,
    project: Option<sot_protocol::ProjectRef>,
    project_chat: bool,
    project_name: String,
    another: bool,
) -> Result<()> {
    tracing::info!(%label, %project_root, autostart_claude, %agent, account = account.as_deref().unwrap_or(""), placed = project.is_some(), project_chat, another, id, "→ workspace.create");
    codec::write_frame(
        &mut tx,
        &Frame::req(
            id,
            op::WORKSPACE_CREATE,
            serde_json::to_value(sot_protocol::WorkspaceCreateReq {
                label,
                project_root,
                // Enter → ccb (comm-aware launcher, its first
                // turn is its own /sot-session-start); Shift+
                // Enter → false = bare session, no LLM agent.
                // agent/task stay empty either way — those are
                // spawned-agent fields, not used by interactive
                // creates.
                autostart_claude,
                agent,
                agent_name: String::new(),
                task: String::new(),
                // ADR 0043 decision 22: "" asks for this
                // host's own platform default — the FE
                // sends nothing new here, unchanged
                // behavior on every host.
                runtime: String::new(),
                account,
                project,
                project_chat,
                project_name,
                another,
                reopen: None,
            })?,
        ),
        None,
    )
    .await?;
    pending.insert(id, PendingKind::WorkspaceCreate);
    Ok(())
}

/// An ended chat started again: a `workspace.create` whose one word is the chat's name.
pub(crate) async fn send_reopen_chat<W: AsyncWrite + Unpin>(mut tx: W, pending: &mut HashMap<u64, PendingKind>, id: u64, chat: String) -> Result<()> {
    tracing::info!(%chat, id, "→ workspace.create (reopen)");
    let payload = serde_json::json!({ "label": "", "project_root": "", "reopen": chat });
    codec::write_frame(&mut tx, &Frame::req(id, op::WORKSPACE_CREATE, payload), None).await?;
    pending.insert(id, PendingKind::WorkspaceCreate);
    Ok(())
}

pub(crate) async fn send_delete_chat<W: AsyncWrite + Unpin>(mut tx: W, pending: &mut HashMap<u64, PendingKind>, id: u64, chat: String) -> Result<()> {
    tracing::info!(%chat, id, "→ workspace.delete_chat");
    let payload = serde_json::to_value(sot_protocol::WorkspaceDeleteChatReq { chat: chat.clone() })?;
    codec::write_frame(&mut tx, &Frame::req(id, op::WORKSPACE_DELETE_CHAT, payload), None).await?;
    pending.insert(id, PendingKind::DeleteChat { chat });
    Ok(())
}

pub(crate) async fn send_workspace_place<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
    workspace_id: String,
    project: Option<sot_protocol::ProjectRef>,
) -> Result<()> {
    tracing::info!(%workspace_id, placed = project.is_some(), id, "→ workspace.place");
    codec::write_frame(
        &mut tx,
        &Frame::req(id, op::WORKSPACE_PLACE, serde_json::to_value(sot_protocol::WorkspacePlaceReq { workspace_id, project })?),
        None,
    )
    .await?;
    pending.insert(id, PendingKind::WorkspacePlace);
    Ok(())
}

pub(crate) async fn send_workspace_list<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
) -> Result<()> {
    tracing::debug!(id, "→ workspace.list");
    codec::write_frame(
        &mut tx,
        &Frame::req(
            id,
            op::WORKSPACE_LIST,
            serde_json::to_value(WorkspaceListReq::default())?,
        ),
        None,
    )
    .await?;
    pending.insert(id, PendingKind::WorkspaceList);
    Ok(())
}

pub(crate) async fn send_version_query<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
) -> Result<()> {
    tracing::debug!(id, "→ version.query");
    codec::write_frame(&mut tx, &Frame::req(id, op::VERSION_QUERY, serde_json::to_value(sot_protocol::VersionQueryReq::default())?), None).await?;
    pending.insert(id, PendingKind::VersionQuery);
    Ok(())
}

/// The state of the daemon's own link to the hub, from its `version.query` answer. An answer that does not parse says
/// nothing, as an older daemon's does.
pub(crate) fn on_version_query(frame: Frame, emit: &impl Fn(IncomingEvt)) {
    let down = serde_json::from_value::<sot_protocol::VersionQueryRes>(frame.payload).ok().and_then(|res| res.daemon.hub_link).and_then(|l| l.down);
    emit(IncomingEvt::HubLink { down });
}

pub(crate) async fn send_accounts_list<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
) -> Result<()> {
    tracing::debug!(id, "→ accounts.list");
    codec::write_frame(
        &mut tx,
        &Frame::req(
            id,
            op::ACCOUNTS_LIST,
            serde_json::to_value(sot_protocol::AccountsListReq::default())?,
        ),
        None,
    )
    .await?;
    pending.insert(id, PendingKind::AccountsList);
    Ok(())
}

pub(crate) async fn send_workspace_destroy<W: AsyncWrite + Unpin>(
    mut tx: W,
    pending: &mut HashMap<u64, PendingKind>,
    id: u64,
    workspace_id: String,
) -> Result<()> {
    tracing::info!(%workspace_id, id, "→ workspace.destroy");
    codec::write_frame(
        &mut tx,
        &Frame::req(
            id,
            op::WORKSPACE_DESTROY,
            serde_json::to_value(sot_protocol::WorkspaceDestroyReq {
                workspace_id,
            })?,
        ),
        None,
    )
    .await?;
    pending.insert(id, PendingKind::WorkspaceDestroy);
    Ok(())
}

pub(crate) async fn send_agent_send<W: AsyncWrite + Unpin>(
    mut tx: W,
    id: u64,
    from: String,
    to: String,
    text: String,
) -> Result<()> {
    tracing::debug!(%from, %to, id, "→ agent.send");
    codec::write_frame(
        &mut tx,
        &Frame::req(id, op::AGENT_SEND, serde_json::to_value(AgentSendReq { from, to, text })?),
        None,
    )
    .await?;
    // Fire-and-forget: the ack carries `{ok}` and nothing tracks it, so no pending entry (an unmatched response id
    // is silently ignored).
    Ok(())
}

pub(crate) fn on_pty_open(
    frame: Frame,
    emit: &impl Fn(IncomingEvt),
    target: Option<String>,
) {
    // ADR 0042 slice L1b: a capsule row's `pty.open` is
    // refused with `{error, code: "attach_direct",
    // state_dir}` — this build's daemon has no tmux runtime,
    // so that refusal is the ONLY reply `pty.open` ever
    // gets; there is no size-confirmation success case left
    // to parse. `target` is THIS request's own target (fix
    // 1) — the chrome corrects/attaches that row, not
    // whatever is currently selected.
    if is_attach_direct(&frame.payload) {
        emit(IncomingEvt::PtyAttachDirect { target });
    } else {
        let error = pty_open_failure_reason(&frame.payload);
        tracing::warn!(?target, %error, payload = ?frame.payload, "pty.open res was not attach_direct");
        emit(IncomingEvt::PtyOpenFailed { target, error });
    }
}

pub(crate) fn on_workspace_create(
    frame: Frame,
    emit: &impl Fn(IncomingEvt),
) {
    // Backend returns either WorkspaceCreateRes on success
    // or `{error, code}` on failure (no_such_path etc).
    // Distinguish by presence of `workspace_id`.
    let payload = frame.payload;
    let result = if payload.get("workspace_id").is_some() {
        match serde_json::from_value::<sot_protocol::WorkspaceCreateRes>(payload) {
            Ok(r) => Ok(WorkspaceCreatedInfo {
                workspace_id: r.workspace_id,
                slug: r.slug,
                label: r.label,
                project_root: r.project_root,
                session_name: r.session_name,
                existed: r.existed,
                reopened: r.reopened,
            }),
            Err(e) => Err(format!("workspace.create res parse: {e}")),
        }
    } else {
        let msg = payload
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown error")
            .to_string();
        Err(msg)
    };
    emit(IncomingEvt::WorkspaceCreated { result });
}

/// `workspace.place`'s reply: `WorkspacePlaceRes` when the daemon placed the row, else its `{error, code}` words (an
/// older daemon's unknown-op error included).
pub(crate) fn on_workspace_place(frame: Frame, emit: &impl Fn(IncomingEvt)) {
    let payload = frame.payload;
    let result = if payload.get("workspace_id").is_some() {
        serde_json::from_value::<sot_protocol::WorkspacePlaceRes>(payload)
            .map(|r| WorkspacePlacedInfo { workspace_id: r.workspace_id, slug: r.slug, project: r.project })
            .map_err(|e| format!("workspace.place res parse: {e}"))
    } else {
        Err(payload.get("error").and_then(|v| v.as_str()).unwrap_or("unknown error").to_string())
    };
    emit(IncomingEvt::WorkspacePlaced { result });
}

pub(crate) fn on_workspace_list(
    frame: Frame,
    emit: &impl Fn(IncomingEvt),
) {
    match serde_json::from_value::<WorkspaceListRes>(frame.payload) {
        Ok(res) => {
            let workspaces: Vec<WorkspaceInfo> = res
                .workspaces
                .into_iter()
                .map(|w| WorkspaceInfo {
                    workspace_id: w.workspace_id,
                    slug: w.slug,
                    label: w.label,
                    project_root: w.project_root,
                    canonical_root: w.canonical_root,
                    session_name: w.session_name,
                    kernel_running: w.kernel_running,
                    is_default: w.is_default,
                    agent: w.agent,
                    codex_terminal_only: w.codex_terminal_only,
                    autostart_claude: w.autostart_claude,
                    agent_name: w.agent_name,
                    agent_handle: w.agent_handle,
                    task: w.task,
                    agent_state: w.agent_state,
                    agent_summary: w.agent_summary,
                    agent_status_at: w.agent_status_at,
                    active_at: w.active_at,
                    repl_state: w.repl_state,
                    runtime: w.runtime,
                    phase: w.phase,
                    account: w.account,
                    not_woken_by_mail: w.not_woken_by_mail,
                    mail_waits_for_prompt: w.mail_waits_for_prompt,
                    project: w.project,
                    widgets: w.widgets,
                    project_chat: w.project_chat,
                })
                .collect();
            emit(IncomingEvt::EndedChats { chats: res.ended_chats });
            emit(IncomingEvt::Workspaces { workspaces });
        }
        Err(e) => {
            tracing::warn!(error = %e, "workspace.list res parse failed");
        }
    }
}

// Per-session accounts: a
// daemon that has no `accounts.list` handler (old build) or
// whose reply otherwise fails to parse as `AccountsListRes` is
// treated as an empty list — default-only, no error surfaced.
// The chrome hides the account choice entirely on an empty list.
pub(crate) fn on_accounts_list(
    frame: Frame,
    emit: &impl Fn(IncomingEvt),
) {
    let accounts = serde_json::from_value::<sot_protocol::AccountsListRes>(frame.payload)
        .map(|r| r.accounts)
        .unwrap_or_default()
        .into_iter()
        .map(|a| AccountInfo {
            name: a.name,
            kinds: a.kinds,
            logged_in: a.logged_in.into_iter().collect(),
        })
        .collect();
    emit(IncomingEvt::AccountsList { accounts });
}

pub(crate) fn on_workspace_destroy(
    frame: Frame,
    emit: &impl Fn(IncomingEvt),
) {
    // Same shape as WorkspaceCreate: success carries the
    // canonical fields (workspace_id etc.), failure carries
    // `{error, code}`. Distinguish by presence of
    // `workspace_id` since the protocol re-uses the op
    // response frame for both.
    let payload = frame.payload;
    let result = if payload.get("workspace_id").is_some() {
        match serde_json::from_value::<sot_protocol::WorkspaceDestroyRes>(payload) {
            Ok(r) => Ok(WorkspaceDestroyedInfo {
                workspace_id: r.workspace_id,
                slug: r.slug,
                label: r.label,
                toml_removed: r.toml_removed,
                kept: r.kept,
                chat_kept: r.chat_kept,
            }),
            Err(e) => Err(format!("workspace.destroy res parse: {e}")),
        }
    } else {
        let msg = payload
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown error")
            .to_string();
        Err(msg)
    };
    emit(IncomingEvt::WorkspaceDestroyed { result });
}

/// `workspace.delete_chat`'s reply: where the folder is in its own trash, none for the system's, or the daemon's words.
pub(crate) fn on_delete_chat(frame: Frame, emit: &impl Fn(IncomingEvt), chat: String) {
    let payload = frame.payload;
    let result = match payload.get("error").and_then(|v| v.as_str()) {
        Some(words) => Err(words.to_string()),
        None => serde_json::from_value::<sot_protocol::WorkspaceDeleteChatRes>(payload)
            .map(|r| r.trash_path)
            .map_err(|e| format!("workspace.delete_chat res parse: {e}")),
    };
    emit(IncomingEvt::ChatDeleted { chat, result });
}

/// ADR 0042 slice L1b, revised by ADR 0045 decision 1: is `payload` a
/// `pty.open` refusal carrying `code: "attach_direct"` (the daemon's
/// answer for a capsule-runtime workspace, `rust/backend/src/server/dispatch.rs`'s
/// `PTY_OPEN` arm)? The daemon still emits a `state_dir` alongside it
/// (until the next `PROTOCOL_VERSION` bump) but the frontend no longer
/// reads it — every capsule row is attached through its own daemon's
/// `lane.connect` bridge, keyed by `target` alone.
fn is_attach_direct(payload: &Value) -> bool {
    payload.get("code").and_then(|v| v.as_str()) == Some("attach_direct")
}

/// The reason text `PtyOpenFailed` carries for a `pty.open` reply that
/// isn't `attach_direct` — the reply's own `code` field, or a generic
/// fallback when the payload carries none (a malformed frame, or a
/// success shape this build no longer expects).
fn pty_open_failure_reason(payload: &Value) -> String {
    payload
        .get("code")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "unsupported daemon reply".to_string())
}

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;
