// rows and accounts: workspace.create, list, activate, destroy, reauth, accounts.list

use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceCreateReq {
    /// Human-friendly label (project_root basename is fine). Used to
    /// derive the workspace's slug and `sot-be-<slug>` tmux session.
    pub label: String,
    /// Absolute path. The daemon will use this as the workspace's
    /// `--project=` for kernels and as the file walker's root.
    pub project_root: String,
    /// True if the FE should launch claude on first attach to this
    /// workspace's session. `#[serde(default)]` so existing callers /
    /// JSON without the field still deserialize (defaults false).
    #[serde(default)]
    pub autostart_claude: bool,
    /// Which agent to auto-start in the workspace pane (ADR 0031):
    /// "claude" | "codex" | "none". Empty (absent on the wire) derives
    /// from `autostart_claude` for back-compat.
    #[serde(default)]
    pub agent: String,
    /// The sot-comm handle the spawned agent should join as. Optional
    /// on the wire (`#[serde(default)]` → empty string when absent), so
    /// existing callers / JSON without the field still deserialize.
    #[serde(default)]
    pub agent_name: String,
    /// The initial instruction the FE delivers to the spawned agent after
    /// auto-starting claude. Optional on the wire (`#[serde(default)]` →
    /// empty string when absent).
    #[serde(default)]
    pub task: String,
    /// ADR 0042's rule (ADR 0043 decision 22, flipped by L6 / this
    /// repo's B6 lane now that the bridge — ADR 0045 — gives a capsule
    /// row a remote attach path; ADR 0046 decision 5 closes the last
    /// gap): which runtime hosts this workspace's agent pane — `""`
    /// (absent on the wire; `#[serde(default)]`) means this host's own
    /// platform default, which is `"capsule"` on every host where the
    /// capsule runtime compiles (`cfg(any(windows, target_os =
    /// "linux"))`) and `"tmux"` only where it doesn't (macOS, for now);
    /// `"capsule"` still asks for a capsule row explicitly on either
    /// platform. `"tmux"` is refused wherever the capsule runtime
    /// compiles — Windows AND, as of decision 5, Linux too (the no-knob
    /// rule: nothing NEW runs on tmux on a capsule-capable host; existing
    /// tmux rows keep running and retire by attrition) — and accepted
    /// only on a host with no capsule runtime at all (macOS).
    #[serde(default)]
    pub runtime: String,
    /// Accounts brief (v0.6.0): which discovered account this row's
    /// agent should run under — the name of a subdirectory of
    /// `.claude-auth` in this daemon's own home, or `None`/empty for the
    /// agent's own default config folder. Claude only this release —
    /// Codex accounts are deferred, so a codex row with a non-default
    /// account is refused. Resolved once, here, at create, and recorded
    /// on the row; refused loudly (never a silent fallback to the
    /// default folder) if the named subdirectory does not exist, or if
    /// this is a bash (`agent == "none"`) row — a bash row has no account
    /// to spend. `#[serde(default)]` so existing callers / JSON without
    /// the field still deserialize.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// The shared-workspace project the new session works for, the person's word (wire guarantee 22), kept on the
    /// row. Defaulted and left out when none; a daemon that does not say `keeps_projects` in its hello drops it, so a
    /// window sends it only to one that does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectRef>,
    /// With a `project` and an empty `project_root`, the daemon makes the project's chat: the session's folder, in the
    /// person's home, owner-only, and one such session per project per computer (wire guarantee 22). `false` makes the
    /// create an ordinary one. Defaulted to true and left out when true; a folder given makes it an ordinary create
    /// whatever this says.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub project_chat: bool,
    /// The project's name, for the chat's folder name only; the daemon reads it from nowhere else. Defaulted and left out
    /// when empty (the folder is then named for `project`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project_name: String,
    /// With a project's chat asked for: make one more chat of the project, whatever runs already. Defaulted and left out
    /// when false, when the project's first running chat answers; a daemon that predates it answers so too.
    #[serde(default, skip_serializing_if = "crate::chat::is_false")]
    pub another: bool,
    /// Start this ended chat again (`EndedChat::chat`), in its folder and with its project, agent and account; `label` and
    /// `project_root` are empty and no other field is read. Defaulted and left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reopen: Option<String>,
    // NOTE (ADR 0023 §3): the daemon-boot trigger travels as an extra wire field
    // `boot: bool` on this op's payload, but is intentionally NOT a struct field
    // here — `handle_workspace_create` reads it straight off the raw JSON. Adding
    // it to the struct would force the FE's `WorkspaceCreateReq { … }` literal
    // (net/transport/ops/workspace.rs) to set it, and the FE is frozen during the sot-names rename.
    // serde ignores the unknown field on this typed deserialize, so the contract
    // stays additive. Fold `boot` into the struct once the FE is unfrozen.
}

fn default_true() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceCreateRes {
    pub workspace_id: String,
    pub slug: String,
    pub label: String,
    pub project_root: String,
    pub session_name: String,
    /// True when the create was a project's chat and this computer already had one: the answer names that session and
    /// nothing was made (wire guarantee 22). Defaulted and left out when false.
    #[serde(default, skip_serializing_if = "crate::chat::is_false")]
    pub existed: bool,
    /// Only for an ended chat that this create started again: whether its conversation came back. Defaulted and left out
    /// when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reopened: Option<Reopened>,
}

/// What became of a reopened chat's conversation: resumed, or a new one begun in the same folder and `why`, in words.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reopened {
    pub resumed: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

/// `workspace.place`: set or clear the project a session works for (wire guarantee 22). `project` absent or null clears.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspacePlaceReq {
    pub workspace_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectRef>,
}

/// The answer to `workspace.place`: the row and the project it now has, left out when none. A refusal is the ordinary
/// `{error, code}` payload (`unknown_workspace`, `bad_project`, `chat_stays`, `persist_failed`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspacePlaceRes {
    pub workspace_id: String,
    pub slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectRef>,
}

/// `workspace.reauth` (ADR 0046 decision 6): which row, which account it
/// should spend from now on, and which conversation the replacement leg
/// resumes. `resume` is REQUIRED with no default — a resume id is the only
/// honest selector across an account switch (`--continue` reads a
/// per-account, never-shared `.claude.json`), so an absent one is a
/// refusal, not a fallback. The caller reads the id out of its own
/// environment (`CLAUDE_CODE_SESSION_ID`); nothing persists it.
/// The daemon refuses an id whose transcript was not started in this row's
/// root (`resume_not_this_row`), so no client can make a daemon resume one
/// of its rows' conversations in another of its rows. That holds only for
/// rows the one-root gate of `workspace.create` kept apart: a transcript
/// started in this row's directory by anything else passes (a row of another
/// daemon sharing this home's `projects`, a terminal or headless claude run
/// there, a row from a toml older than the gate, or the same directory
/// through a bind mount).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceReauthReq {
    pub workspace_id: String,
    pub account: String,
    pub resume: String,
}

/// The accept. `code` is always `"reauth_accepted"`; `account` is the
/// account's NAME, for a human to read — `"default"` for the default
/// login, which the record itself stores as `""`. A REFUSAL is not this shape — it is the ordinary
/// `{error, code, accounts}` payload every other op refuses with, and
/// carries the discovered account names so the caller never re-implements
/// discovery.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceReauthRes {
    pub code: String,
    pub workspace_id: String,
    pub account: String,
}

/// `workspace.restart` request: the session as the caller typed it, its slug or its id.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceRestartReq {
    pub session: String,
    /// The id of the row the asker runs in, `""` for none: the daemon refuses to restart that row, whatever name the
    /// request gave it. The asker's own claim, as a `pty.input` origin is; absent from an older sender.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

/// `workspace.restart` answer once its checks passed. `outcome` is `restarted`, `stop_failed` or `not_started`; `detail`
/// is the failing step's error, empty for `restarted`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceRestartRes {
    pub outcome: String,
    pub workspace_id: String,
    pub slug: String,
    #[serde(default)]
    pub detail: String,
}

/// `workspace.list` has no fields — the daemon always returns its full
/// in-memory registry. Kept as a struct so future filters (kernel-only,
/// running-only) can land additively.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceListReq {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceListEntry {
    pub workspace_id: String,
    pub slug: String,
    pub label: String,
    pub project_root: String,
    /// `project_root` as the daemon's file tree resolved it (`FilesMode::root_path`: every link resolved and, on
    /// Windows, each name in its stored case and long form), the spelling of every `preview.changed` path. The row
    /// keeps the spelling it was created with in `project_root`, which can differ (a link above the folder, as macOS's
    /// /tmp and /var have; another case or an 8.3 name on Windows). `None` when the root never resolved, and from a
    /// daemon that predates the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_root: Option<String>,
    /// The row's stored session name, the target used to attach its pane; it need not be derived from the slug.
    pub session_name: String,
    /// True if the workspace's `Kernel` handle has been constructed —
    /// i.e. some op has caused the daemon to lazily instantiate it.
    /// Reflects in-memory state only; if the underlying Julia child has
    /// died silently the daemon won't notice until the next op.
    pub kernel_running: bool,
    /// True iff this workspace is the daemon's default (the one ops
    /// resolve to when no `workspace_id` is supplied). The frontend can
    /// use this to mark the row and to avoid switching away from the
    /// implicit anchor.
    pub is_default: bool,
    /// True if the FE should launch claude on first attach to this
    /// workspace's session. `#[serde(default)]` so a daemon that predates
    /// the field (e.g. mid-rollout, not yet restarted) still deserializes.
    #[serde(default)]
    pub autostart_claude: bool,
    /// Which agent this workspace auto-starts (ADR 0031): "claude" |
    /// "codex" | "none". The FE renders a per-agent sigil from this.
    #[serde(default)]
    pub agent: String,
    /// A Windows Codex pane with a separate mail mark. Independent of the window's OS.
    #[serde(default, skip_serializing_if = "crate::chat::is_false")]
    pub codex_terminal_only: bool,
    /// The sot-comm handle the spawned agent should join as. These
    /// (with `task`) let the FE deliver the bootstrap straight off
    /// workspace.list — no fe-inbox correlation. Empty string = unset.
    #[serde(default)]
    pub agent_name: String,
    /// The sot-comm handle the session inside this workspace actually
    /// declared to this daemon via `agent.join` (ADR 0046 decision 1) —
    /// distinct from `agent_name` above, which is only the handle the
    /// workspace was CREATED to expect. Empty string = never joined.
    /// `#[serde(default)]` so a daemon that predates the field still
    /// deserializes.
    #[serde(default)]
    pub agent_handle: String,
    /// The initial instruction the FE delivers to the spawned agent after
    /// auto-starting claude. Empty string = unset.
    #[serde(default)]
    pub task: String,
    /// Owning-agent work-state surfaced from the sot-comm registry
    /// (`comm-status.sh` writes `.agents[<agent_name>]`). The daemon reads the
    /// registry fresh on each `workspace.list` and copies these through because
    /// the FE runs on a separate machine/HOME and can't read it directly. One
    /// of "working" | "idle" | "blocked" | "done"; empty string when the
    /// registry / agent / field is absent (no agent_name, no registry yet, …).
    #[serde(default)]
    pub agent_state: String,
    /// One-liner the owning agent set alongside `agent_state` (the `summary`
    /// field in the registry). Empty string when absent.
    #[serde(default)]
    pub agent_summary: String,
    /// ISO8601 timestamp the registry recorded for the state (`status_at`).
    /// Empty string when absent.
    #[serde(default)]
    pub agent_status_at: String,
    /// The row's last activity, `YYYY-MM-DDTHH:MM:SSZ` UTC: the newest of its creation, the time its terminal last took
    /// typed input, the time mail was last filed to it and its work-state stamp (rows' contract, Activity), the time the window's recent order sorts by. A
    /// row always has one, so a daemon that has the field never sends it empty; the empty string is a daemon that
    /// predates it (`#[serde(default)]`), and the window then sorts that daemon's rows by `agent_status_at`.
    #[serde(default)]
    pub active_at: String,
    /// Lifecycle of the workspace's persistent REPL child (mirrors the
    /// `lifecycle` repl.frame evt, for FEs that (re)connect mid-boot): one of
    /// "not_started" (no child yet — the pre-first-eval norm), "starting"
    /// (spawned, precompiling/booting — NOT dead), "ready" (serve loop up),
    /// "dead" (child exited; respawns on next eval). Empty string from a
    /// daemon that predates the field (`#[serde(default)]`, mid-rollout).
    /// Unlike `kernel_running` (the *Kernel* handle), this reflects the
    /// user-code REPL — the process whose first boot looks dead without it.
    #[serde(default)]
    pub repl_state: String,
    /// Whether the row's REPL outlives a restart of its daemon: the hello of the REPL's host said it survives (sidecars,
    /// "The REPL host"). Absent when false, so a daemon that predates the field reads as one whose REPLs a restart ends,
    /// which is true of it.
    #[serde(default, skip_serializing_if = "crate::chat::is_false")]
    pub repl_survives: bool,
    /// ADR 0042 slice L1a: `"tmux"` | `"capsule"` — which runtime hosts
    /// this workspace's agent pane. `#[serde(default)]` so a daemon that
    /// predates the field still deserializes; the empty string never
    /// occurs on the wire from an L1a-or-later daemon (every entry has a
    /// real value), so an old FE reading a blank default here is exactly
    /// as informative as reading nothing.
    #[serde(default)]
    pub runtime: String,
    /// The capsule's own state directory (host-local absolute path),
    /// present only for `runtime == "capsule"` rows — the frontend
    /// attaches to it directly (ADR 0041 U3's client; L1b). Absent for
    /// `"tmux"` rows: `skip_serializing_if` keeps their wire shape
    /// byte-for-byte unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_dir: Option<String>,
    /// The capsule's supervisor phase (STARTING |
    /// READY | ENDING | ENDED-NO-RESPAWN | TERMINAL, snake_case), `"stopped"`
    /// when its state directory was never created (no supervisor has ever
    /// run for it), `"unreachable"` when the row socket could not be queried at
    /// all, or `"foreign"` (ADR 0030 §8 decision 31c) when it WAS queried
    /// and answered — but with a row number this daemon does not speak
    /// (`sot_capsule::row::ROW_PROTOCOL` mismatch in the hello): a row this daemon can never attach, adopt, end, or
    /// destroy. Distinct from `"unreachable"` (no answer at all) even
    /// though both start from the same failed query — or `"queued"` while
    /// the daemon's boot resume holds the start of a row nothing answers
    /// for, until its turn (a boot's rows start a few seconds apart) —
    /// present only for `runtime == "capsule"` rows, same reasoning as
    /// `state_dir`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// Detail of the most recent FAILED start-on-attach activation, kept
    /// until the next attempt. Never implies `phase == "terminal"`.
    /// Present only for `runtime == "capsule"` rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_error: Option<String>,
    /// Accounts brief (v0.6.0): the discovered account this row's agent
    /// runs under, `""` for the agent's own default config folder (the
    /// common case — kept a plain `String`, never `Option`, so an older
    /// daemon's `#[serde(default)]` empty string and "explicitly
    /// default" are the same value, never two). The sessions list
    /// appends `·<name>` only when this is non-empty.
    #[serde(default)]
    pub account: String,
    /// True for a Ready Codex session with no binding and, on Unix, no launch marker. On Windows the binding
    /// must be newer than the run (messaging's contract, Waking). Absent when false, so every other
    /// entry's wire shape is unchanged and a daemon or window that predates the field reads false.
    #[serde(default, skip_serializing_if = "crate::chat::is_false")]
    pub not_woken_by_mail: bool,
    /// This session's mail waits for a person: the bound Codex conversation was interrupted and its queued mail waits for a
    /// prompt, or a Claude session at rest has had unread mail for two minutes with no wake typed (the reason is
    /// `mail_withheld_reason`).
    #[serde(default, skip_serializing_if = "crate::chat::is_false")]
    pub mail_waits_for_prompt: bool,
    /// For the second of those, the reason the daemon's wake gave for its latest refusal (messaging's contract, Waking, lists
    /// them); empty otherwise. Defaulted and absent when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mail_withheld_reason: String,
    /// The session's project and the widgets of its folder (wire guarantee 20), each defaulted and left out when none, so an
    /// older daemon's entry reads as none; the widgets are read as a declared session's are, `widget` being the one for a
    /// page that draws one. The window copies them into its declaration of its daemon's sessions.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::project_widget::lenient_project")]
    pub project: Option<ProjectRef>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "super::project_widget::lenient_widget")]
    pub widget: Option<Widget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "super::project_widget::lenient_widgets")]
    pub widgets: Vec<Widget>,
    /// True for the session the daemon made as its project's chat (wire guarantee 22). Defaulted and left out when false.
    #[serde(default, skip_serializing_if = "crate::chat::is_false")]
    pub project_chat: bool,
}

/// A project's chat that no session runs in: its folder, which stays, and what it was. `chat`, the folder's name, names it
/// in a reopening (`WorkspaceCreateReq::reopen`) and in a delete (`WorkspaceDeleteChatReq`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndedChat {
    pub chat: String,
    /// The folder, spelled as the running session's list entry spells it, so a reader can tell that the two are one chat.
    pub project_root: String,
    #[serde(default)]
    pub agent: String,
    pub project: ProjectRef,
    /// When the chat was last used, `YYYY-MM-DDTHH:MM:SSZ` UTC.
    #[serde(default)]
    pub used_at: String,
}

/// `deserialize_with` for a list's ended chats: one this build cannot read is left out, and never fails the list or the
/// chats beside it.
fn lenient_ended_chats<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<EndedChat>, D::Error> {
    let raw = serde_json::Value::deserialize(d)?;
    let chats = raw.as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(chats.iter().filter_map(|chat| EndedChat::deserialize(chat).ok()).collect())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceListRes {
    pub workspaces: Vec<WorkspaceListEntry>,
    /// The projects' chats of this computer that no session runs in, the last used first (wire guarantee 22). Defaulted
    /// and left out when there is none; a daemon that predates it lists none.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "lenient_ended_chats")]
    pub ended_chats: Vec<EndedChat>,
    /// Whether the daemon's one Pluto server is running (started and not ended): a restart of the daemon ends it and
    /// every notebook open in it, however each was opened. Absent from a daemon that predates the field, which `sotd
    /// update repls` reads as "cannot say".
    #[serde(default)]
    pub pluto_server_up: bool,
}

/// `accounts.list` has no fields — the daemon always discovers and
/// returns every account in its own home fresh, at request time (no
/// declaration to filter by). Kept as a struct, same convention as
/// `WorkspaceListReq`, so an additive filter can land later without a
/// wire-shape break.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountsListReq {}

/// One discovered account (accounts brief, v0.6.0): a name plus which
/// agent kinds had a folder found for it, and — for those same kinds
/// only — whether that folder's own credentials file exists.
/// `logged_in` is DISPLAY-ONLY information (the picker, `sotd status`):
/// it never gates `workspace.create`, which refuses solely on the named
/// folder being absent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountEntry {
    pub name: String,
    pub kinds: Vec<String>,
    pub logged_in: std::collections::BTreeMap<String, bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountsListRes {
    /// Sorted with "default" first, then the rest alphabetically.
    pub accounts: Vec<AccountEntry>,
}

/// `workspace.activate` request. See `op::WORKSPACE_ACTIVATE` for who sends
/// this and why. `None` = the default workspace, same convention as
/// `TreeRootReq::workspace_id`; accepted as either a workspace_id or a slug
/// (the backend's `resolve` takes either).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceActivateReq {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    /// A person switched the view to this workspace (Sessions-Enter,
    /// Shift+Left/Right cycling) rather than the frontend or an agent
    /// moving the view programmatically. An old frontend omits this field
    /// (defaults to `false`); an old daemon ignores it. See ADR 0044.
    #[serde(default)]
    pub read: bool,
}

/// `workspace.activate` response. `workspace_id` is the CANONICAL id the
/// daemon resolved `req.workspace_id` to (present even when the request
/// named a slug, or named nothing and resolved to the default workspace).
/// `None` when it didn't resolve to anything live — the frontend does not
/// act on this today, but a future version could surface it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceActivateRes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
}

/// `workspace.destroy` request — identify the target workspace by id or
/// slug (the backend's `resolve` accepts either). The default workspace's
/// ROW is never destroyable — it's the daemon's anchor, seeded on boot,
/// with no fallback target to swap ops to. A default TMUX row's request
/// is flatly refused (`code = "default_workspace_not_destroyable"`). A
/// default CAPSULE row instead ends its capsule run and keeps the row —
/// its `workspace.list` phase settles to `unreachable` once the ended
/// supervisor authority actually exits, which is what makes the next
/// attach spawn a fresh `--resume` rather than reusing the dead lane —
/// see `WorkspaceDestroyRes::kept`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDestroyReq {
    pub workspace_id: String,
}

/// `workspace.destroy` response. Echoes back the slug + label so the
/// frontend status line can identify what got destroyed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDestroyRes {
    pub workspace_id: String,
    pub slug: String,
    pub label: String,
    pub tmux_killed: bool,
    pub toml_removed: bool,
    /// `None` for an ordinary destroy — the row above was actually
    /// removed (the pre-existing wire shape). `Some(detail)` names the
    /// invariant a default capsule row's request instead serves: the row
    /// is NEVER removed, so `tmux_killed`/`toml_removed` above are
    /// meaningless placeholders (`false`, nothing attempted) and this is
    /// the only field carrying what actually happened — a human-readable
    /// outcome of ending its capsule run (e.g. "ended run of 'local'",
    /// "run of 'local' was not running").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
    /// The session was a project's chat and the chat stays, ended: its folder and its record are there, and the next list
    /// has it among `ended_chats`. Defaulted and left out when false.
    #[serde(default, skip_serializing_if = "crate::chat::is_false")]
    pub chat_kept: bool,
}

/// `workspace.delete_chat`: the ended chat to delete, by its folder's name as `EndedChat::chat` gives it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDeleteChatReq {
    pub chat: String,
}

/// The answer to `workspace.delete_chat`: the folder went whole to the system's trash, or to `trash_path` when the system
/// has none. A refusal is the ordinary `{error, code}` payload (`no_such_chat`, `chat_running`, `chat_delete_failed`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceDeleteChatRes {
    pub chat: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trash_path: Option<String>,
}

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;
