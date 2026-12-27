// the connection and the daemon's client roster: hello, ping, version.query, fe.command, fe.presence, fe.sessions, topology.set

use super::*;

/// Connect handshake. Per ADR 0010, every connect carries
/// `(session_id, client_id, last_seen_revision)`. First-time connect leaves
/// `session_id` as None and accepts whatever the backend assigns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloReq {
    pub client_id: String,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub last_seen_revision: u64,
    /// Ignored by the daemon: the app-level token was removed in 0.4.0, and
    /// the field stays on the wire so older clients and daemons still parse
    /// each other's hello. Local transports rely on SSH user identity and
    /// private filesystem permissions instead.
    #[serde(default)]
    pub token: Option<String>,
    /// Wire-contract protocol version the client speaks (ADR 0030 §2). The
    /// backend gates the handshake on integer equality against its own
    /// `PROTOCOL_VERSION`. `#[serde(default)]` → `0` for a pre-versioning peer
    /// that predates this field; `0` is treated as "pre-versioning" and gets a
    /// one-time transition grace while the backend's own version is still 1.
    #[serde(default)]
    pub protocol: u32,
    /// The client's product version string (`sot_protocol::app_version()`),
    /// e.g. `0.1.0-dev+abc`. `#[serde(default)]` → `""` for a pre-versioning
    /// peer. Reported back verbatim in a protocol-mismatch error so the user
    /// sees both sides' versions.
    #[serde(default)]
    pub app_version: String,
    /// This connection's declared host (ADR 0046 decision 1) —
    /// `sot_platform::host::state_dir::host_name()`'s own value, self-reported by
    /// every client kind, not only frontends. `#[serde(default)]` → `None`
    /// for a pre-this-field peer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// This connection's declared role: `"fe"` a frontend, `"bridge"` a
    /// session's listener loop, `"cli"` a one-shot call from a shell,
    /// `"agent"` a one-shot call from inside a session (ADR 0046 decision
    /// 1), [`LINK_ROLE`] (`"link"`), a daemon's link to the hub, or
    /// [`HANDOFF_ROLE`] (`"handoff"`), a connection whose next frame
    /// leaves the control loop. Required since protocol 2: an empty role is
    /// never `"fe"`.
    #[serde(default)]
    pub role: String,
    /// Opaque per-process instance discriminator (ADR 0046 decision 1) —
    /// the frontend's own `FrontendIdentity::instance`, minted once per
    /// process rather than resampled per connection. `None` for a role
    /// with no notion of instance, or a pre-this-field peer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// This connection's own declared name, the address a directed
    /// `fe.command.send` `target` matches: a frontend declares `fe@<host>`
    /// (`--fe <host>` on the shell side; `instance` alone splits two
    /// frontends on one box), a bridge/cli/agent its sot-comm handle.
    /// Protocol 2 folded the old frontend-only `fe_handle` into this one
    /// field for every role. `None` for a role that declares nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The OS account this client runs as (`sot_platform::identity::os_account::own_account_id()`: `uid:<n>` on Unix,
    /// the token user's SID on Windows). Required with `host`: a hello missing either is refused
    /// (`identity_missing`). A detector, never a credential (ADR 0049 `## User isolation`): a daemon remembers the
    /// first account each declared `host` says hello as and refuses that host's hellos as any other until it
    /// restarts, so two OS accounts sharing one hub account are refused instead of receiving each other's mail.
    /// Never an address, never part of a handle, never written anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os_user: Option<String>,
    /// This client reads terminal escape sequences in the text of a REPL run (colors), so the daemon sends it the
    /// frames as the program printed them. Absent (`false`) for every client that does not, which is sent the same
    /// text with its whole sequences taken out (`escapes::strip_escapes`) and any other ESC as a space, so it is sent no
    /// ESC byte.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reads_terminal_color: bool,
    /// This client reads the counts of new posts in the project chat (`chat.counts`) and sends `chat.seen`. Absent
    /// (`false`) for every client that does not, which is written no `chat.counts`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reads_chat_counts: bool,
}

/// The hello role of a connection that is about to become a byte pipe or a lease: its next frame is
/// `proxy.connect`, `lane.connect` or `fe.lease`, and the daemon takes it out of the control loop after answering
/// the hello. Any other frame next is `bad_request`. Every other role is a control session at once.
pub const HANDOFF_ROLE: &str = "handoff";

/// The hello role of a daemon's link to the hub: a daemon whose comm folder is on its own disk, which the hub cannot
/// append to. The hub sends it `comm.file` requests for the handles its own folder does not list, and the link
/// answers each with the ordinary `comm.file` response.
pub const LINK_ROLE: &str = "link";

impl HelloReq {
    /// This process's hello: the wire protocol and product version it speaks, `role`, the declared `host` and
    /// the OS account it runs as. The caller sets `name`, `instance` and the session fields. A process that cannot
    /// read its own account is an error: it sends no hello.
    pub fn this_process(client_id: impl Into<String>, role: &str, host: Option<String>) -> anyhow::Result<Self> {
        let os_user = sot_platform::identity::os_account::own_account_id()
            .ok_or_else(|| anyhow::anyhow!("this process's OS account is unreadable"))?;
        Ok(Self {
            client_id: client_id.into(),
            session_id: None,
            last_seen_revision: 0,
            token: None,
            protocol: crate::PROTOCOL_VERSION,
            app_version: crate::app_version(),
            host,
            role: role.to_string(),
            instance: None,
            name: None,
            os_user: Some(os_user),
            reads_terminal_color: false,
            reads_chat_counts: false,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloRes {
    pub session_id: String,
    pub revision: u64,
    /// True if the backend will follow up with a snapshot because the client
    /// fell off the back of the event ring. False means the client is caught
    /// up enough to take it from here without help.
    pub snapshot_pending: bool,
    /// Backend-reported hostname (`gethostname`). Lets the chrome show
    /// "connected to myhost" instead of just a session id. Optional so an
    /// older backend that doesn't fill it still works — frontend falls
    /// back to the CLI transport target in that case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// The directory the backend is serving (`--project-root`), so the
    /// chrome can show "myhost:Ship of Tools" rather than just the host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// Optional human-friendly label passed to the backend via `--label`
    /// (the daemon reads no environment variable for it). Sessions mode uses this to match the running
    /// daemon to its `~/.config/sot/sessions/<id>.toml` entry per ADR
    /// 0013. Absent when the backend was launched the old way without a
    /// label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// How many frontend connections are live on this backend *including*
    /// the one this hello answers (ADR 0010/0013 multi-frontend). 1 in the
    /// normal single-FE case; >1 when the user has another device attached.
    /// `#[serde(default)]` so an older backend that omits it deserializes
    /// to 0 on a newer frontend.
    #[serde(default)]
    pub clients_connected: usize,
    /// The backend's wire-contract protocol version (ADR 0030 §2), mirror of
    /// `HelloReq::protocol`. `#[serde(default)]` → `0` for a pre-versioning
    /// backend that predates the field; the frontend `tracing::warn!`s when a
    /// successful hello comes back with `0` (legacy backend) but still runs.
    #[serde(default)]
    pub protocol: u32,
    /// The backend's product version string (`sot_protocol::app_version()`).
    /// `#[serde(default)]` → `""` for a pre-versioning backend.
    #[serde(default)]
    pub app_version: String,
    /// True when this backend accepts `proxy.connect` connections (ADR
    /// 0035). The frontend arms its lazy loopback proxy listeners only when
    /// set; `#[serde(default)]` → `false` from an older backend, in which
    /// case the FE relies on the legacy launcher `-L` forwards exactly as
    /// before.
    #[serde(default)]
    pub proxy: bool,
    /// The REPL runs of the window saying hello (its hello's host and `instance`) still running on this daemon, by the
    /// window's own numbers (ADR 0033, the one-numberer amendment), then the runs no window numbered that a REPL's host
    /// carried over a daemon restart, by the daemon's numbers: the REPL's supervisor has written each to the child, or
    /// taken it over from the host, and not yet published its `done`, which then reaches this connection, subscribed
    /// before this was read, then, to a window, the carried runs another window of its declared host numbered that no
    /// hello of that window has named since, by the daemon's numbers. The window reopens each entry its link's end
    /// closed, and opens one for a carried run it holds none for (`repl_text`'s row). A window's own run that a host
    /// carried over a restart is named as any of its runs. Never named: a run still queued or whose request never
    /// arrived, and another window's or a session's run but for those carried runs. Left out when empty,
    /// and absent from a daemon that predates it, read as naming none; a window that predates it ignores it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repl_running: Vec<u64>,
    /// What each run `repl_running` names that a REPL's host carried over a daemon restart has printed since this
    /// daemon attached it (its stdout and stderr text in order, the last 64 KiB), with its row, by the number
    /// `repl_running` names it by: the window adds it to the run's reopened entry, or opens one in that row. A window is
    /// offered a run's record once, at its first hello that names the run, with no text past 512 KiB of the reply's
    /// texts. Left out when empty, and absent from a daemon that predates it; a window that predates it ignores it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repl_text: Vec<ReplText>,
    /// True when this daemon reads `selection.set`'s `drawing` (wire guarantee 13). A daemon built before the field
    /// leaves it out, read as false, and answers a drawing as a clear: the window sends no drawing to it. Left out
    /// when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub takes_drawing: bool,
    /// True when this daemon draws a drawing over a page of a paged file (`InkBase::Figure`'s `page`, wire guarantee
    /// 13). A daemon built before the field ignores the page and refuses the file as no image: the window sends no
    /// page's drawing to it. Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub draws_pages: bool,
    /// True when this daemon's chat door escapes a post's text (`chat.post` carries plain text). A daemon built before
    /// the field sends the text as given, so a window posts to it only when this is true. Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub posts_plain_text: bool,
    /// True when this daemon posts a person's `chat.post` under the person's own Slack user token (chat guarantee 12). A
    /// daemon built before the field posts it as the app, so a window tells the person which it is. Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub posts_as_person: bool,
    /// True when this daemon answers a `preview.get` with `words` as the page's words (`PageWords`). A daemon built
    /// before the field answers such a request with the page's picture, so a window sends it only when this is true.
    /// Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub serves_page_words: bool,
    /// True when this daemon reads `selection.set`'s `words`, a PDF page's selected words (wire guarantee 13). A daemon
    /// built before the field reads such a request as a clear and answers `shared`, so a window sends one only when this
    /// is true. Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub takes_page_words: bool,
    /// True when this daemon reads `fe.shown`, a window's report of what its preview shows (wire guarantee 18). A
    /// daemon built before the field answers the op as unknown, so a window sends it only when this is true. Left out
    /// when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub takes_shown: bool,
    /// True when this daemon keeps a window's page place, `docs.open`'s `slot`. A daemon built before the places drops the
    /// slot and counts the open as an ordinary grant, so a window asks it for the home page's grant only when this is
    /// true. Left out when false. (`takes_shown` is not it: the candidate before the places answers that too.)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keeps_page_slots: bool,
    /// True when this daemon keeps a session's project (`workspace.create`'s `project`, `workspace.place`, wire guarantee
    /// 22). A daemon built before the field drops a create's `project` without a word, so a window sends a project only
    /// when this is true. Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keeps_projects: bool,
    /// The state of this daemon's update when it is the owner of one (wire guarantee 16), read from memory. Left out
    /// when none; absent from a daemon built before the field. A value that is not an update state reads as none and
    /// never refuses the reply.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::update::lenient_update")]
    pub update: Option<UpdateState>,
}

/// What a run a REPL's host carried over a daemon restart printed since the daemon attached it, and its row
/// (`HelloRes::repl_text`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplText {
    pub eval_id: u64,
    pub text: String,
    /// The run's row. Left out when none, and absent from a daemon that predates it, whose record a window opens no
    /// entry for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
}

/// `fe.command.send` request (ADR 0025) — ask the daemon to drive the
/// frontend(s) with an imperative UI command. The daemon re-emits
/// `{v:1, cmd, args, target}` as an `FE_COMMAND` evt (mirrors `AGENT_SEND` →
/// `AGENT_MESSAGE`). `cmd` ∈ {"preview", "reveal", "goto_workspace",
/// "goto_mode", "notify"} for v1; `args` is the per-cmd object (e.g.
/// `preview` = `{workspace, path, urgent?}`, `goto_workspace` = `{workspace}`).
/// `target` optionally scopes delivery to one FE by its sot-comm handle;
/// absent = the daemon chooses (`ClientsSnapshot::window_for`): a `preview`
/// or `reveal` goes to every FE (the badge floor); any other command, a
/// browser open (`open_url`, `docs`) included, goes to ONE connection
/// exclusively, the window in use (the one a person used last).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeCommandSendReq {
    pub cmd: String,
    #[serde(default)]
    pub args: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// `fe.command.send` response — a bare ack plus `resolved_target` (2026-09-08
/// review rework, design point E): the handle the daemon actually resolved
/// `target` to, or `None` if it published unresolved (a genuine broadcast) or
/// didn't publish at all. `ok` is true on a parsed request; the FE-command
/// publish is fire-and-forget, so a send with no FE connected still acks ok
/// (mirrors `AgentSendRes`). `#[serde(default)]` on `resolved_target` so an
/// old daemon that predates this field deserializes to `None` here too —
/// `sot-fe` treats "old daemon" and "no active frontend" identically for
/// `relaunch`: both mean "we don't know this reached anyone," so it exits
/// non-zero with a `--fe` hint either way rather than reporting success.
///
/// `delivered_to` (2026-09-09 field incident: a broadcast `open-url` acked
/// `ok:true` twice while landing on a machine other than the one the owner
/// was sitting at) is how many ATTACHED FRONTENDS this command was actually
/// published to. `Some(0)` means nothing can act on it — an explicit
/// `--fe <handle>` that matched no attached connection, no frontend attached
/// at all, or an undirected `relaunch` the daemon deliberately refused to
/// publish (design point E above). `None` means this daemon predates the
/// field and cannot say — NOT "zero"; `#[serde(default)]` gives that
/// deserialization for free.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeCommandSendRes {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_to: Option<usize>,
    /// With `delivered_to: Some(0)`, the computer whose window a person used last and which is away (asleep or
    /// closed): the daemon sent the command to no other window. Absent from an older daemon and when no window was
    /// used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away: Option<String>,
}

/// Payload of an `FE_COMMAND` evt (ADR 0025) — one imperative UI command pushed
/// to the frontend(s). `v` is the envelope version (1). The FE parses `{cmd, args}`
/// into an `FeCommand` and dispatches it through `dispatch_fe_command`; `target`
/// (a FE sot-comm handle) scopes which FE acts (`None` = all, the badge floor;
/// `Some` = only that FE, force-show routing). The FE self-filters on `target`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeCommandEvt {
    #[serde(default = "fe_command_version")]
    pub v: u32,
    pub cmd: String,
    #[serde(default)]
    pub args: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// DAEMON-INTERNAL ONLY — `#[serde(skip)]`, never reaches the wire in
    /// either direction. The connection SERIAL the daemon resolved via
    /// `Clients::snapshot_with_active` when it auto-targeted this event
    /// (2026-09-08 review rework, design point B: a handle string is not a
    /// reliable identity — two connections can share one, e.g. a stale
    /// reconnect). `server/events.rs`'s per-connection fan-out drops this event
    /// for every connection whose own serial doesn't match, so exactly one
    /// connection ever writes it to its wire — `target` above still rides
    /// along for that one connection's own (redundant, harmless)
    /// `route_fe_command` self-check. `None` here means every connection
    /// may act on `target` as today: a handle-matched broadcast for an
    /// explicit `--fe <handle>`, or an unresolved genuine broadcast.
    #[serde(skip)]
    pub target_serial: Option<u64>,
}

fn fe_command_version() -> u32 {
    1
}

/// `fe.presence` request (2026-09-08 review rework, design point A) — empty:
/// the frontend's own signal that a PERSON just provided real keyboard or
/// mouse input, sent from the winit input handlers themselves (throttled
/// there), never inferred by the daemon from other op traffic. See
/// `Clients::touch_person_input`, which this op alone drives.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FePresenceReq {}

/// `fe.presence` response — a bare ack; the frontend doesn't act on it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FePresenceRes {
    pub ok: bool,
}

/// One sot-comm handle a frontend's own box files for, as `fe.sessions`
/// declares it (session-listing brief decision 2) — the same four fields
/// `workspace.list`'s `WorkspaceInfo` already carries per row
/// (`agent_handle`, `agent_state`, `agent_summary`, `agent_status_at`),
/// copied through verbatim. No second source of truth: the hub derives
/// nothing beyond what the declaring box's own daemon already computed,
/// so the hub can never be MORE wrong than the strip the person on that
/// box sees. Only rows with a non-empty `agent_handle` are ever declared
/// (a row that never joined names nobody — ADR 0046); `handle` here is
/// therefore never empty.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclaredSession {
    pub handle: String,
    pub state: String,
    pub summary: String,
    pub status_at: String,
    /// The shared-workspace project the session belongs to (wire guarantee 20). Defaulted and left out when none, so a
    /// peer that predates it reads as none and one that does not know it ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::project_widget::lenient_project")]
    pub project: Option<ProjectRef>,
    /// The one widget of the session's folder for a page that draws one (wire guarantee 20, [`one_widget`]), defaulted and left out
    /// when none; one this build cannot read is none.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::project_widget::lenient_widget")]
    pub widget: Option<Widget>,
    /// All of them, by name. Defaulted and left out when none; one this build cannot read is left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "super::project_widget::lenient_widgets")]
    pub widgets: Vec<Widget>,
}

/// `fe.sessions` request (session-listing brief decision 2): the sending
/// box's complete row list, re-sent whenever it changes — a new/closed row
/// or any row's state change re-declares, edge-driven, no timer, no
/// heartbeat. Carries every declared row, not a diff, so the daemon never
/// reconstructs a set from a series of edits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeSessionsReq {
    pub sessions: Vec<DeclaredSession>,
}

/// `fe.sessions` response — a bare ack, mirroring `fe.presence`; the
/// frontend doesn't act on it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeSessionsRes {
    pub ok: bool,
}

/// `ping` request — empty, always (topology plan §F step 2). Distinct op
/// from `fe.presence`: presence means "a person is here", ping means
/// "this connection's read half is alive" — conflating them was the
/// rejected alternative (D10).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PingReq {}

/// `ping` response — a bare ack; the sender doesn't act on it beyond
/// having received a reply at all.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PingRes {
    pub ok: bool,
}

/// `version.query` request — empty, always (ADR 0030 §8 decision 31b).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionQueryReq {}

/// This daemon's own version, as `version.query` reports it. `lane_build` is always empty since protocol 4: the
/// supervisor-lane build stamp and the lane protocol integer it travelled with are gone, and the field stays only so an
/// older reader, which requires it, still parses the answer (kept until the release after 0.7.0). Neither was ever
/// compared with `app_version`, the product version (ADR 0030 §1), which never gates a capsule attach.
///
/// `host` (topology plan §F step 1) is this daemon's own declared host —
/// `rows::store::declared_host()` on the backend side, the same
/// `sot_platform::host::state_dir::host_name()` resolution ADR 0046 uses for
/// `HelloRes.host` and `ClientVersion.host`. `#[serde(default)]`: a
/// daemon predating this field answers without it and an old client
/// parsing a new daemon's extra field is unaffected either way — this is
/// what lets `sot-fe version` answer "which host is this daemon on"
/// without reading a log.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonVersion {
    pub app_version: String,
    pub protocol: u32,
    #[serde(default)]
    pub lane_build: String,
    #[serde(default)]
    pub host: String,
    /// `hash_text` of this daemon's currently-loaded `hosts.toml` (plan §B
    /// "the CLI... compare this box's file hash with the hub's"), as of
    /// the on-demand re-read this `version.query` call itself triggers —
    /// never stale by more than one hand edit. `""` when this daemon has
    /// no `hosts.toml` at all (a fresh box with no topology declared) OR
    /// predates this field (`#[serde(default)]`); a caller must not treat
    /// `""` as "matches mine" for the "cache diverged" comparison.
    #[serde(default)]
    pub hosts_toml_hash: String,
    /// How long this daemon PROCESS has been up (`Clients::uptime`,
    /// session-listing brief) — what a "not connected since" line's
    /// reader needs to see how far back this daemon's memory of
    /// disconnected boxes actually reaches: a restart forgets every one
    /// of them, and this is what makes that forgetting visible instead
    /// of silently read as "no sessions". `#[serde(default)]` → `0` for
    /// a daemon that predates this field — the header degrades to
    /// printing no uptime rather than failing to parse.
    #[serde(default)]
    pub uptime_s: u64,
    /// The state of this daemon's update (wire guarantee 16), as `HelloRes.update` is: left out when none, absent from
    /// a daemon built before the field, and a value that is not an update state reads as none.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::update::lenient_update")]
    pub update: Option<UpdateState>,
    /// `update` in the daemon's own words, `UpdateState::line`, for a reader that cannot word a state itself (the shell
    /// tools). Left out when empty and absent from a daemon built before it; no reader of this type reads it, so its
    /// value never refuses the answer.
    #[serde(default, skip_deserializing, skip_serializing_if = "String::is_empty")]
    pub update_line: String,
    /// The state of this daemon's link to the hub (`HubLink`): its own when it is down and, on the hub, each computer
    /// that holds none. Left out when nothing is down, absent from a daemon built before the field, and a value that
    /// is not a link state reads as none.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::hub_link::lenient_hub_link")]
    pub hub_link: Option<HubLink>,
}

/// One box this daemon has heard `fe.sessions` from whose connection has
/// since closed or been reaped (session-listing brief decision 2,
/// amendment 2's final no-heartbeat form) — the ONLY thing retained past
/// a disconnect; the sessions themselves left with the connection. A
/// SEPARATE list from `ClientVersion`, not optional fields on that type:
/// a disconnected box has no sessions by definition, and a shape that
/// could express one would invite printing it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisconnectedBox {
    /// The declared hello `name` this box's frontend connection last
    /// carried (e.g. `fe@<host>`) — the same identity a `ClientVersion`
    /// row would have shown while it was still attached.
    pub identity: String,
    /// Seconds since that connection closed or was reaped, computed by
    /// the daemon from its own monotonic clock at THIS `version.query`
    /// call — never a wall-clock timestamp (a box in another timezone
    /// would mislead) and never re-derived by the caller from a stored
    /// instant it has no way to read.
    pub since_s: u64,
}

/// One attached frontend, as `version.query` reports it — sourced from the
/// hello that connection already sent (`HelloReq::app_version`/`protocol`),
/// never a new probe.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientVersion {
    pub client_id: String,
    pub app_version: String,
    pub protocol: u32,
    /// This client's self-reported `HelloReq::host` (ADR 0046 decision 1)
    /// — `None` for a peer that predates the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// This client's self-reported `HelloReq::role`.
    #[serde(default)]
    pub role: String,
    /// This client's self-reported `HelloReq::instance` — `None` for a
    /// role with no notion of instance, or a peer that predates the
    /// field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// This client's self-reported `HelloReq::name` — `fe@<host>` for a
    /// frontend, a sot-comm handle for a bridge/cli/agent, `None` for a
    /// role that declared nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// True for the one connection (at most, identified by SERIAL, never
    /// merely by a matching handle — see `Clients::snapshot_with_active`)
    /// that an untargeted `fe.command.send` would be delivered to right
    /// now. No idle age is reported here (deleted 2026-09-08 review,
    /// finding 6): deriving "how idle" in shell would duplicate the
    /// daemon's own expiry/tie policy, and a caller only ever needs to
    /// know WHICH one is active, never by how much. `#[serde(default)]` →
    /// `false` for a daemon that predates this field.
    #[serde(default)]
    pub active: bool,
    /// This connection's most recent `fe.sessions` declaration
    /// (session-listing brief decision 2) — `None` for a peer that has
    /// never sent one (an old frontend, or a frontend box running no
    /// daemon at all): "declares no sessions"; and for the window of this
    /// daemon's own computer (`host` equals the daemon's), which declares
    /// only to other daemons, its sessions being this one's rows. Distinct from
    /// `Some(vec![])`, a box that HAS declared and currently has no
    /// sessions to report: "no sessions". `#[serde(default,
    /// skip_serializing_if = "Option::is_none")]` matches `host`/`name`
    /// above — omitted on the wire, not `null`, for a peer with nothing
    /// to say, so the two absences (predates the field vs. never
    /// declared) read the same on a caller that doesn't care to tell
    /// them apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sessions: Option<Vec<DeclaredSession>>,
}

/// `version.query` response (ADR 0030 §8 decision 31b, ADR 0043 decision
/// 31). Deliberately carries no per-capsule-row build info: `workspace.list`
/// already fans out to every supervisor per call, and its `phase` field
/// (`"foreign"`, decision 31c) already says everything an operator acts on
/// differently.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionQueryRes {
    pub daemon: DaemonVersion,
    /// `#[serde(default)]`: additive, mirrors every other collection field
    /// in this protocol (`HelloRes` legacy tolerance below) — a peer that
    /// answers this op but omits the roster still deserializes to no
    /// clients rather than failing the whole response.
    #[serde(default)]
    pub clients: Vec<ClientVersion>,
    /// Every box this daemon has heard `fe.sessions` from that isn't
    /// attached right now (session-listing brief) — `#[serde(default)]`,
    /// same additive-tolerance idiom as `clients` above.
    #[serde(default)]
    pub disconnected: Vec<DisconnectedBox>,
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
