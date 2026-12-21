//! The default row: the inert anchor rule and its launch seed.

use super::*;

use crate::comm::registry::registry::remove_comm_agents_for_workspace;
use crate::paths;
use crate::rows::store;

impl Workspaces {
    /// ADR 0042 amendment (decided 2026-09-04 and 2026-09-06): is `ws`
    /// this daemon's default row in its INERT ANCHOR state -- the fallback
    /// row that browses the machine's files but is NOT a session, on every
    /// host and runtime alike. The ONE predicate for every daemon-side
    /// consequence of "not a session": nothing starts it on attach, and it
    /// does not claim its root against a real session (the duplicate-root
    /// gate). Ship of Tools development happens in a `ship-of-tools` row.
    pub fn is_inert_default_anchor(&self, ws: &Workspace) -> bool {
        ws.agent() == "none" && self.default_id().as_deref() == Some(ws.workspace_id.as_str())
    }

    /// Reset `workspace_id`'s `agent`/`agent_name`/`agent_handle` back to the inert-anchor
    /// shape ("none" / "" / "") — called once a default row's run is CONFIRMED
    /// ended (`handle_workspace_destroy`'s default-capsule-row branch), so
    /// `is_inert_default_anchor` reads true again and the row disappears
    /// from `workspace.list` instead of surviving forever with a stale
    /// `agent` from before the run ended (field defect, v0.6.0-rc.12: a
    /// row whose agent predated the "nothing runs in the anchor" rule
    /// never went inert again after its run was ended). Mutates `agent`/`agent_name`
    /// IN PLACE, never via `insert`'s replacement path, so the phase cell, activation
    /// error and observer task survive.
    pub fn reset_agent_to_none(&self, workspace_id: &str) -> Option<Arc<Workspace>> {
        let ws = {
            let g = self.inner.read().expect("workspaces lock");
            g.by_id.get(workspace_id)?.clone()
        };
        ws.reset_agent_in_place();
        Some(ws)
    }
}

/// Seeds the default row from the persisted one, or as the inert anchor on a first launch, saves it and returns it.
pub(crate) fn seed_default_row(opts: &crate::Opts, files_mode: &FilesMode, workspaces: &Workspaces) -> Arc<Workspace> {
    let default_label = opts
        .label
        .clone()
        .or_else(|| {
            files_mode
                .root_path()
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "home".to_string());
    // Rule G (shrink round): `insert`'s own doc ("the rest of the metadata is taken
    // from the new ws") means whatever is built here REPLACES the persisted row on
    // EVERY restart, not just at create time. So an existing default row is seeded from itself
    // (`Workspace::facts`), and only what this start says is changed.
    let existing_default = workspaces.resolve(Some(&paths::slug(&default_label)));
    // ADR 0042 amendment (2026-09-04) governs a FIRST-EVER row only: the
    // preserve arm below keeps an existing default row's launch fields
    // verbatim, so a box whose row a pre-amendment daemon had already
    // stamped with an agent keeps behaving as before — a visible, startable
    // session at the home root — with no signal that a one-time cleanup is
    // owed (field day 2026-09-05: found by forensics on a Windows box). Say
    // so at boot, once, naming the remedy; never rewrite the row (it may be
    // a session the user is relying on).
    if let Some(existing) = &existing_default {
        if existing.runtime == "capsule" && existing.agent() != "none" {
            tracing::warn!(
                workspace_id = %existing.workspace_id,
                agent = %existing.agent(),
                toml = %store::toml_path_for(&existing.slug).display(),
                "default workspace carries an agent, so it lists and starts as an ordinary session \
                 (a pre-2026-09-04 seed, or a deliberate choice); to make it the inert anchor: stop \
                 the daemon, set agent = \"none\" and autostart_claude = false in that toml, start again"
            );
        }
    }
    // 2026-09-04 amendment: the daemon's own home/default
    // row is an INERT ANCHOR — the workspace it falls back to and the
    // way to browse this machine's files, not a session — so a
    // genuinely first-ever launch seeds no agent and no autostart on
    // every host alike (before this amendment, Windows seeded
    // `agent = "claude"`, `autostart_claude = true` here, so pressing
    // Enter on it silently started a claude capsule and the row looked
    // like every other session — the exact confusion this amendment
    // removes).
    let mut default_ws_seed = match &existing_default {
        Some(existing) => existing.facts(),
        None => Workspace::from_label(&default_label, PathBuf::new(), false, "none".to_string(), String::new(), String::new()),
    };
    default_ws_seed.label = default_label.clone();
    default_ws_seed.project_root = files_mode.root_path().to_path_buf();
    default_ws_seed.runtime = "capsule".to_string();
    if let Some(existing) = &existing_default {
        if cfg!(windows) && existing.runtime != "capsule" {
            tracing::info!(
                workspace_id = %existing.workspace_id,
                on_disk_runtime = %existing.runtime,
                "default workspace runtime on Windows must be capsule (ADR 0042 L1a); \
                 correcting a stale on-disk value"
            );
        }
    }
    workspaces.insert(default_ws_seed);
    let default_ws = workspaces
        .resolve(Some(&paths::slug(&default_label)))
        .expect("default workspace just inserted");
    workspaces.set_default(&default_ws.workspace_id);
    if let Err(e) = store::save(&default_ws) {
        tracing::warn!(error = %e, "could not persist default workspace toml");
    } else {
        tracing::info!(
            workspace_id = %default_ws.workspace_id,
            slug = %default_ws.slug,
            "default workspace ready"
        );
    }
    default_ws
}

/// After a default row's run is CONFIRMED ended (`confirmed_ended` from
/// `default_row_end_response`), reset the row's `agent`/`agent_name` back
/// to the inert-anchor shape and persist + broadcast the change — the
/// ADR 0042 amendment invariant ("an anchor with no run is inert, and
/// inert anchors are hidden") applied to the one path that used to leave
/// a carried-over `agent` stuck forever (field defect, v0.6.0-rc.12: the
/// owner once started an agent in this row before that rule existed, and
/// nothing ever reset `agent` back to "none" once its run ended, so
/// `Workspaces::is_inert_default_anchor` never went true again). A
/// `false` confirmed_ended is a no-op: `default_row_end_response` already
/// built the typed-error response for a `Kept` outcome, and neither the
/// row nor its toml may change under a refusal.
///
/// ADR 0043 decision 35: also prunes the row's sot-comm registry entries,
/// the same way `workspace.destroy`'s non-default path does below — a
/// killed default-row agent can't run its own `comm-leave`, so without
/// this its row lingered as a ghost `workspace.list` merges back in.
///
/// `held_guard` is `destroy_capsule_workspace`'s own row guard, carried
/// through unexamined so it stays locked across the reset below too
/// (ADR 0043 decision 33, Codex review round 2) — dropped only once this
/// function returns, whichever arm it takes.
pub(crate) async fn end_default_row_run(
    workspaces: &Workspaces,
    ws_events: &broadcast::Sender<WorkspaceChanged>,
    workspace_id: &str,
    slug: &str,
    agent_name: &str,
    confirmed_ended: bool,
    _held_guard: Option<tokio::sync::OwnedMutexGuard<()>>,
) {
    if !confirmed_ended {
        return;
    }
    let reg_agent = agent_name.to_string();
    let reg_ws = workspace_id.to_string();
    let reg_host = crate::rows::store::declared_host();
    let comm_removed = tokio::task::spawn_blocking(move || {
        remove_comm_agents_for_workspace(&reg_agent, &reg_ws, &reg_host)
    })
    .await
    .unwrap_or_default();
    if !comm_removed.is_empty() {
        tracing::info!(
            removed = ?comm_removed,
            slug = %slug,
            "pruned sot-comm registry rows for the default row's ended run"
        );
    }
    if let Some(reset) = workspaces.reset_agent_to_none(workspace_id) {
        if let Err(e) = crate::rows::store::save(&reset) {
            tracing::warn!(error = %e, workspace_id = %workspace_id,
                "default row agent-reset toml persist failed; workspace is in-memory only");
        }
    }
    // Live-push so the Sessions strip re-lists — the row's phase is
    // derived fresh from the supervisor lane on every `workspace.list`
    // call. `action` is informational only: every `workspace.changed`
    // push just triggers an FE re-list.
    let _ = ws_events.send(WorkspaceChanged {
        action: "run_ended".into(),
        slug: slug.to_string(),
        workspace_id: workspace_id.to_string(),
    });
}

#[cfg(test)]
#[path = "anchor_tests.rs"]
mod tests;
