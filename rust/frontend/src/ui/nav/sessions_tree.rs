//! The Sessions tree: host nodes, session rows and their agent tone.

use super::*;

/// One host's `session_host` node in the Sessions tree (ADR 0042 L2a) —
/// pure, no `State` dependency, so `build_sessions_tree`'s "every configured
/// host shows up, connected or not" behavior is directly unit-testable.
/// `has_list` (not `connected`) drives `has_children`: a host can be
/// connected but simply not have answered `workspace.list` yet, and either
/// way there's nothing to expand into until it has. `host` stays the
/// routing key (id, payload) — `display` (S9: resolved by
/// the caller via `host_label`, the ONE display projection) is what
/// actually appears in the label text.
///
/// First live shakedown fix: `badges` alone never reached the screen —
/// nothing renders the tree's generic `badges` vec (see `capsule_phase_tag`'s
/// own doc on the ONE place a status phase is surfaced). Every OTHER
/// visible status in this tree is baked straight into `label` text
/// (`build_session_row`'s `capsule_phase_tag` prefix); this bakes host
/// status in the same way, as a bracketed tag, so it draws the way every
/// other badge here actually does. Connected, non-current hosts stay
/// quiet — nothing to shout about — so a healthy multi-host list doesn't
/// drown in tags; `unreachable` and `current` always show. `badges` itself
/// is deleted (Codex round, PR #172): nothing ever read it, and computing
/// it alongside the SAME status this label already carries was pure
/// duplication — the label is the one source of truth now.
fn host_tree_node(host: &HostKey, display: &str, link: Option<&str>, no_hub_link: Option<&str>, has_list: bool, is_active: bool) -> TreeNode {
    let mut tags = Vec::new();
    if let Some(link) = link {
        tags.push(format!("[{link}]"));
    }
    // The computer's own daemon says its link to the hub is down (`hub_link_marks`): the tag is the whole bracketed mark.
    if let Some(mark) = no_hub_link {
        tags.push(mark.to_string());
    }
    if is_active {
        tags.push("[current]".to_string());
    }
    let label = if tags.is_empty() {
        format!("{HOST_DIVIDER_GLYPH} {display}")
    } else {
        format!("{HOST_DIVIDER_GLYPH} {display} {}", tags.join(" "))
    };
    let mut payload = serde_json::Map::new();
    payload.insert("host".to_string(), serde_json::Value::String(host.clone()));
    TreeNode {
        id: format!("sessions:host:{host}"),
        label,
        kind: "session_host".to_string(),
        has_children: has_list,
        badges: Vec::new(),
        payload,
    }
}

/// A `session_host` row's children — `[+ create new]` then that host's
/// workspace rows — built from one host's slice of `workspace_lists`. Pure
/// / no `State` dependency beyond `State::build_session_row` itself
/// (already pure). Shared by `try_expand_session_host_local` (first
/// expand) and `resplice_expanded_session_hosts` (re-expand after a
/// refresh) so both splice identical rows from identical data.
///
/// 2026-09-04 amendment: a host's DEFAULT CAPSULE row
/// with `agent == "none"` is the daemon's inert anchor workspace, not a
/// session — it never appears here at all, in either kind or shape.
/// `workspace.list` still returns it (`is_default: true`, needed so the
/// daemon still has a fallback workspace and the FE's own
/// `default_workspace_slug` bookkeeping still resolves), but this is the
/// ONE place that turns that list into visible TREE rows, so filtering
/// here is enough to keep it off the Sessions tree (the `[+ create new]`
/// row and the user's own sessions are all that remain). The bottom
/// session STRIP is a separate list (`fresh_workspace_caches`, below) —
/// same amendment applies there via the same
/// `WorkspaceInfo::is_inert_anchor` predicate so the two never drift.
///
/// No runtime leg (decided 2026-09-06, symmetry): a tmux backend's
/// default row with no agent is the anchor too and is hidden the same way;
/// Ship of Tools development runs in a `ship-of-tools` row like any other
/// project, and the SoT LLM lives in the drawer. A
/// default row that still carries a real agent (an existing capsule box
/// before its own converge to this amendment — `local.toml` is never
/// rewritten) is untouched: still a normal, visible session row.
fn session_host_children(
    host: &HostKey,
    list: &[crate::net::transport::WorkspaceInfo],
) -> Vec<TreeNode> {
    let mut payload = serde_json::Map::new();
    payload.insert("host".to_string(), serde_json::Value::String(host.clone()));
    let create_row = TreeNode {
        id: format!("sessions:{host}:+create"),
        label: "[+ create new]".to_string(),
        kind: "session_create".to_string(),
        has_children: false,
        badges: Vec::new(),
        payload,
    };
    let mut kids = vec![create_row];
    kids.extend(session_rows(host, list));
    kids
}

/// The session rows of one host's listing: every row but the inert anchor, each built by `build_session_row`. The
/// Sessions tree and the Projects mode's Sandbox both take their session rows from here, so a mark a session carries
/// (`[mail waits]`, `[not woken by mail]`, a count of new posts) is one implementation.
pub(super) fn session_rows(host: &HostKey, list: &[crate::net::transport::WorkspaceInfo]) -> Vec<TreeNode> {
    list.iter().filter(|w| !w.is_inert_anchor()).map(|w| State::build_session_row(host, w)).collect()
}

/// Re-splice the children of every currently-expanded `session_host` row in
/// `view` from `workspace_lists` (`session_host_children`, above) — the
/// SAME local, no-round-trip construction `try_expand_session_host_local`
/// runs on first expand, just re-run for whichever hosts are already open.
///
/// Needed because `TreeView::set_root`'s same-root merge (its own doc)
/// preserves an already-expanded child's OLD descendants verbatim:
/// `build_sessions_tree` only returns level-1 host nodes, so the session
/// rows underneath an open host are never carried by a `workspace.list`
/// reply — they're spliced in locally, once, at expand time. Left
/// unpatched, a destroy/create/status-flip landing while the host is
/// expanded (the common case: selecting a row to destroy REQUIRES its
/// host open) never reaches the rows actually on screen — a destroyed
/// workspace's row stayed visible until the host node was manually
/// collapsed and re-expanded (fe-destroyed-row-refresh, 2026-09-03). A
/// host missing from `workspace_lists` is left alone — nothing fresh to
/// splice.
pub(super) fn resplice_expanded_session_hosts(
    view: &mut TreeView,
    directory: &RowDirectory,
) {
    let open: Vec<(String, HostKey)> = view
        .rows()
        .iter()
        .filter(|r| r.node.kind == "session_host" && r.expanded)
        .filter_map(|r| {
            let host = r.node.payload.get("host")?.as_str()?.to_string();
            Some((r.node.id.clone(), host))
        })
        .collect();
    for (parent_id, host) in open {
        if let Some(list) = directory.rows(&host) {
            view.apply_children(&parent_id, session_host_children(&host, list));
        }
    }
}

/// ADR 0042 slice L1b: the capsule row's supervisor phase (ADR 0041
/// Lifecycle, snake_case, plus `"unreachable"`, `"queued"` and, since ADR 0030 §8
/// decision 31c, `"foreign"`), folded into the Sessions-row glance line —
/// nothing renders the tree's `badges` vec today (deletion pressure: a
/// second, invisible `badges` entry would name no observable invariant).
/// `capsule_row_is_foreign` below is the SECOND surface this same phase
/// value drives — the row's colour, not only this text tag.
fn capsule_phase_tag(phase: &str) -> String {
    format!("[{phase}]")
}

/// True when a Sessions row's capsule supervisor lane refused this
/// daemon's build (`WorkspaceListEntry.phase == "foreign"`, ADR 0030 §8
/// decision 31c) — pulled out so the nav-row colour branch is
/// unit-tested without a live `State`. Only `kind == "session"` rows
/// carry a `phase` payload key at all (`build_session_row`); every other
/// kind is never foreign, regardless of what `phase` happens to hold.
pub(in crate::ui) fn capsule_row_is_foreign(kind: &str, phase: Option<&str>) -> bool {
    kind == "session" && phase == Some("foreign")
}

/// The name a session's row begins with: the label the person gave it, or its slug when it has none.
pub(super) fn session_name(node: &TreeNode) -> Option<&str> {
    let payload = |key| node.payload.get(key).and_then(|v| v.as_str());
    payload("label").filter(|l| !l.is_empty()).or(payload("slug"))
}

/// Where the session's name ends in `text`, the Sessions row `format_tree_row` made of `node` (pinned or not): the label the
/// person gave it, or its slug when it has none. The row's label is that name, then the glance and the account after it
/// (`build_session_row`), and the text ends with the label and the pin's mark, so the count goes at this byte offset, before
/// the glance. `None` when the text does not hold the name where the label starts, so no count is drawn in a wrong place.
pub(in crate::ui) fn session_name_end(node: &TreeNode, text: &str, pinned: bool) -> Option<usize> {
    let name = session_name(node)?;
    let start = text.len().checked_sub(node.label.len() + if pinned { " *".len() } else { 0 })?;
    let end = start + name.len();
    (text.get(start..end) == Some(name)).then_some(end)
}

impl State {
    /// Build one `session`-kind `TreeNode` row for workspace `w` on `host` —
    /// the per-row payload/badges/glance-line logic, unchanged from
    /// pre-L2a except the row id and payload now carry `host` (ADR 0042
    /// L2a: two hosts can each report a `sot-be-sot` tmux session, so the
    /// row id must be host-qualified even though the `name` payload stays
    /// the bare session_name `attach_session_to_bl`/`selected_session_name`
    /// already key off).
    fn build_session_row(host: &HostKey, w: &crate::net::transport::WorkspaceInfo) -> TreeNode {
        let mut payload = serde_json::Map::new();
        // `name` stays the tmux session name so the existing
        // `selected_session_name` / `attach_session_to_bl` paths work
        // unchanged — routing to the right daemon is `host`'s job now.
        payload.insert(
            "name".to_string(),
            serde_json::Value::String(w.session_name.clone()),
        );
        payload.insert("host".to_string(), serde_json::Value::String(host.clone()));
        payload.insert(
            "workspace_id".to_string(),
            serde_json::Value::String(w.workspace_id.clone()),
        );
        payload.insert(
            "slug".to_string(),
            serde_json::Value::String(w.slug.clone()),
        );
        payload.insert(
            "label".to_string(),
            serde_json::Value::String(w.label.clone()),
        );
        payload.insert(
            "project_root".to_string(),
            serde_json::Value::String(w.project_root.clone()),
        );
        payload.insert(
            "kernel_running".to_string(),
            serde_json::Value::Bool(w.kernel_running),
        );
        payload.insert(
            "is_default".to_string(),
            serde_json::Value::Bool(w.is_default),
        );
        payload.insert(
            "agent_state".to_string(),
            serde_json::Value::String(w.agent_state.clone()),
        );
        payload.insert(
            "agent_status_at".to_string(),
            serde_json::Value::String(w.agent_status_at.clone()),
        );
        // ADR 0030 §8 decision 31c: the capsule's supervisor-lane phase —
        // `""` for a tmux row or a daemon that predates the field, so the
        // NavRow foreign check below reads it the same as an absent value.
        // `capsule_phase_tag` below already bakes this into the glance
        // TEXT (`w.phase.as_deref()`, unconditional since ADR 0045
        // decision 1); this payload copy is what lets the (already
        // host-agnostic) row-colour pass see it too.
        payload.insert(
            "phase".to_string(),
            serde_json::Value::String(w.phase.clone().unwrap_or_default()),
        );
        let mut badges = Vec::new();
        if w.is_default {
            badges.push("default".to_string());
        }
        if w.kernel_running {
            badges.push("kernel".to_string());
        }
        if w.repl_state == "starting" {
            badges.push("repl_starting".to_string());
        }
        // SHOULD-FIX (Codex review, lane B5 discharge): unconditional —
        // a capsule row attaches through its own daemon on every
        // platform now (ADR 0045 decision 1), so this glance is as
        // meaningful off Windows as on it.
        let capsule_phase = (w.runtime == "capsule")
            .then_some(w.phase.as_deref())
            .flatten();
        let glance_base = if w.codex_terminal_only && w.agent_handle.is_empty() {
            if w.agent_summary.is_empty() { "[No handle]".to_string() } else { format!("[No handle] {}", w.agent_summary) }
        } else if !w.agent_summary.is_empty() {
            w.agent_summary.clone()
        } else if !w.agent_state.is_empty() {
            w.agent_state.clone()
        } else {
            w.project_root.clone()
        };
        let glance = if w.repl_state == "starting" {
            format!("julia starting (precompiling)… · {glance_base}")
        } else {
            glance_base
        };
        // Keep the prompt warning short for the 36-column pane.
        let mail = if w.not_woken_by_mail { "[not woken by mail] " } else if w.mail_waits_for_prompt { "[mail waits] " } else { "" };
        let glance = match capsule_phase {
            Some(phase) => format!("{} {mail}{glance}", capsule_phase_tag(phase)),
            None => format!("{mail}{glance}"),
        };
        let label = if w.label.is_empty() && w.codex_terminal_only {
            format!("{} · {}", w.slug, glance)
        } else if w.label.is_empty() {
            w.slug.clone()
        } else {
            format!("{} · {}", w.label, glance)
        };
        // Per-session accounts: a
        // short suffix naming which subscription this row spends — shown
        // ONLY when it isn't the agent's default directory (`w.account`
        // empty), so the common case renders exactly as before.
        let label = if w.account.is_empty() {
            label
        } else {
            format!("{label} · {}", w.account)
        };
        TreeNode {
            id: format!("sessions:{host}:{}", w.session_name),
            label,
            kind: "session".to_string(),
            has_children: false,
            badges,
            payload,
        }
    }

    /// Build the host-grouped Sessions tree (ADR 0042 L2a): root → one
    /// `session_host` node per connected/unreachable host (in
    /// `ordered_hosts` order — local first, then --dial argument order), each
    /// carrying a status badge and the `HOST_DIVIDER_GLYPH` prefix. A host
    /// node's own children — its `[+ create new]` row and that host's
    /// session rows — are spliced in locally by `try_expand_selected`'s
    /// `session_host` arm (the data is already here from `workspace_lists`;
    /// no wire round-trip needed to expand one). An unreachable host still
    /// gets a node with its last-known rows — it doesn't vanish.
    fn build_sessions_tree(&self) -> (TreeNode, Vec<TreeNode>) {
        let root = TreeNode {
            id: "sessions:".to_string(),
            label: "workspaces".to_string(),
            kind: "sessions".to_string(),
            has_children: true,
            badges: Vec::new(),
            payload: Default::default(),
        };
        let children = self.ordered_hosts().into_iter().map(|host| self.session_host_node(&host)).collect();
        (root, children)
    }

    /// One computer's row of the Sessions tree: its name, its link status, the hub-link mark and `[current]`. The Projects
    /// mode's Sandbox draws the same row over a computer's sessions when it lists those of more than one.
    pub(in crate::ui) fn session_host_node(&self, host: &HostKey) -> TreeNode {
        let connected = self.hosts.host_connected.get(host).copied().unwrap_or(false);
        let link = host_link_status(connected, self.hello_refused.get(host));
        let has_list = self.row_directory.rows(host).is_some();
        let is_active = host == self.selected.host();
        let display = host_label(&self.hosts.declared_host, host);
        host_tree_node(host, display, link, self.hub_link_marks.mark(host).as_deref(), has_list, is_active)
    }

    /// Local (no wire round-trip) expansion of a `session_host` row: its
    /// `[+ create new]` row plus that host's session rows, built from
    /// `workspace_lists` — the same data `build_sessions_tree` already
    /// pulled from. Returns `false` (declines) for any other row kind so
    /// `try_expand_selected` falls through to its normal wire-request path.
    pub(in crate::ui) fn try_expand_session_host_local(&mut self) -> bool {
        let Some(row) = self.nav.tree().rows().get(self.nav.tree().selected()) else {
            return false;
        };
        if row.node.kind != "session_host" || row.expanded {
            return false;
        }
        let Some(host) = row
            .node
            .payload
            .get("host")
            .and_then(|v| v.as_str())
            .map(str::to_string)
        else {
            return false;
        };
        // A host with no list yet has no children (matches the tree's own
        // `has_children: false` for that state, ADR 0042 L2's acceptance:
        // still a visible node, just nothing to expand into).
        let Some(list) = self.row_directory.rows(&host) else {
            return false;
        };
        let parent_id = row.node.id.clone();
        let kids = session_host_children(&host, list);
        // `apply_children` requires the parent already marked expanded
        // (it drops a splice for a collapsed parent — the collapse-race
        // fix); mark it BEFORE splicing, same order every wire-based
        // expand uses at request time.
        self.nav.mark_selected_expanded();
        self.nav.apply_children(&parent_id, kids);
        self.window.request_redraw();
        true
    }

    /// Sessions-mode (ADR 0013): if the selected row is a session or a
    /// pane, return the session name (panes have a `session` payload).
    /// `None` for any other row kind.
    pub(in crate::ui) fn selected_session_name(&self) -> Option<String> {
        let row = self.nav.tree().rows().get(self.nav.tree().selected())?;
        if row.node.kind == "session" {
            return row
                .node
                .payload
                .get("name")
                .and_then(|v| v.as_str())
                .map(String::from);
        }
        if row.node.kind == "pane" {
            return row
                .node
                .payload
                .get("session")
                .and_then(|v| v.as_str())
                .map(String::from);
        }
        None
    }

    /// The cursored `session`/`pane` row's OWN host (ADR 0042 L2a). Both
    /// row kinds carry `payload.host` — `session` rows from
    /// `build_session_row`, `pane` rows from the `TmuxPanes` reply handler
    /// (stamped from that reply's own `event_host`, since two hosts can
    /// both report a `sot-be-sot` session and matching by NAME alone would
    /// pick whichever host happens to have one, silently wrong). `None`
    /// for any other row kind or a row from a daemon old enough not to
    /// send the field.
    pub(in crate::ui) fn selected_session_host(&self) -> Option<HostKey> {
        let row = self.nav.tree().rows().get(self.nav.tree().selected())?;
        if row.node.kind != "session" && row.node.kind != "pane" {
            return None;
        }
        row.node
            .payload
            .get("host")
            .and_then(|v| v.as_str())
            .map(String::from)
    }

    /// Rebuild the host-grouped Sessions tree from current state
    /// (`workspace_lists` + `host_connected`) and either install it into
    /// the active view or park it — the ONE seam every trigger for a
    /// Sessions-tree refresh shares (a `workspace.list` reply landing, or
    /// ADR 0042 L2a codex review item L: a `Connected`/`Disconnected` on
    /// ANY host, so a node doesn't stay `unreachable` after connecting or
    /// `connected` after dropping until the next unrelated reply happens
    /// to land). `set_root` with the SAME root id ("sessions:") preserves
    /// expansion/cursor for rows that still exist — but it also preserves
    /// an already-expanded `session_host` row's OLD descendants verbatim
    /// (`build_sessions_tree` only returns level-1 host nodes), so
    /// `resplice_expanded_session_hosts` re-derives any open host's rows
    /// from the fresh `workspace_lists` right after — see its own doc
    /// (fe-destroyed-row-refresh, 2026-09-03).
    pub(in crate::ui) fn rebuild_and_install_sessions_tree(&mut self) {
        let (root, children) = self.build_sessions_tree();
        let reply_key: TreeKey = (Mode::Sessions, TreeScope::Global);
        if reply_key != self.active_tree_key() {
            // Reply-over-reply allowed (see the TreeRoot park
            // rationale); user-stashed state blocks.
            if !self.nav.park_sessions(reply_key, root, children, &self.row_directory) {
                tracing::debug!(
                    "sessions-tree refresh dropped — parked Sessions slot holds user state"
                );
            }
            return;
        }
        self.nav.install_sessions(root, children, &self.row_directory);
        if let Some(n) = self.nav_cursor.take_initial_selection() {
            self.nav.select_clamped(n);
        }
    }
}

/// Resolve a Sessions row's agent state from its node payload into the render
/// tone plus a wilt flag (true = active state gone stale). `None` when there
/// is no agent state to show, so the row renders exactly as it did before
/// state-nav. `now` is injected so the staleness check stays unit-testable.
pub(in crate::ui) fn agent_tone_for(
    payload: &serde_json::Map<String, serde_json::Value>,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<(AgentTone, bool)> {
    let state = payload
        .get("agent_state")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let status_at = payload
        .get("agent_status_at")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    agent_tone_from(state, status_at, now)
}

/// Core state→tone + staleness logic on the raw registry fields, shared by the
/// Sessions-mode rows (`agent_tone_for`, payload-keyed) and the bottom session
/// strip (slug-keyed `workspace_states`). `None` for an empty/unknown state so
/// the caller renders exactly as it did before state-nav. `now` is injected so
/// the wilt check stays unit-testable.
pub(in crate::ui) fn agent_tone_from(
    state: &str,
    status_at: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<(AgentTone, bool)> {
    let tone = match state {
        "working" => AgentTone::Working,
        "idle" => AgentTone::Idle,
        "waiting" => AgentTone::Waiting,
        "blocked" => AgentTone::Blocked,
        "done" => AgentTone::Done,
        _ => return None,
    };
    let aged = tone == AgentTone::Working
        && (!status_at.is_empty())
            .then(|| chrono::DateTime::parse_from_rfc3339(status_at).ok())
            .flatten()
            .map(|t| {
                now.signed_duration_since(t.with_timezone(&chrono::Utc))
                    > chrono::Duration::minutes(AGENT_STALE_MINUTES)
            })
            .unwrap_or(false);
    Some((tone, aged))
}

#[cfg(test)]
#[path = "sessions_tree_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "hub_link_mark_native_fixture_tests.rs"]
mod hub_link_mark_native_fixture_tests;
