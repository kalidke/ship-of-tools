//! The work-state poll: what every row shows and the time it was last typed into or sent mail, compared every
//! [`EVERY`], and a `workspace.changed` (action `agent_state`) when any row's changed, so the window re-lists. A poll,
//! not a watch: the registry can live on a network filesystem where file notifications are unreliable, and the period
//! also coalesces a busy turn's restamps. A row's widget is compared on every [`WIDGET_EVERY_TICKS`]th tick alone, so a
//! session that sets one faster tells its windows at most once in 3 s.

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use sot_protocol::Widget;
use tokio::sync::broadcast;

use super::{shown_of, Shown};
use crate::rows::{Workspace, WorkspaceChanged, Workspaces};

const EVERY: Duration = Duration::from_millis(1500);

/// A widget is compared every second tick (3 s): a job calls `sot-fe widget` in its loop, and each change told makes every
/// window list the computer again.
const WIDGET_EVERY_TICKS: u64 = 2;

/// Whether the poll's `tick`th tick (counted from 1) compares widgets: every [`WIDGET_EVERY_TICKS`]th.
pub(crate) fn compares_widgets(tick: u64) -> bool {
    tick % WIDGET_EVERY_TICKS == 0
}

/// What each of `rows` shows, by id: the one read ([`shown_of`]) the list makes too, so the poll publishes exactly when
/// what the window would show changed, and never for another host's entry or a field the window does not show.
pub(crate) fn project(rows: &[Arc<Workspace>], agents: Option<&Value>, host: &str) -> Vec<(String, Shown)> {
    rows.iter().map(|ws| (ws.workspace_id.clone(), shown_of(ws, rows, agents, host))).collect()
}

/// The second each of `rows` was last typed into or sent mail, by id, from the daemon's memory (what the observer and
/// the wake's look told the row).
pub(crate) fn given_of(rows: &[Arc<Workspace>]) -> Vec<(String, u64)> {
    rows.iter().map(|ws| (ws.workspace_id.clone(), ws.given_at())).collect()
}

/// The widget each of `rows` answers, by id, from the daemon's memory: the one read the list and `states` make too.
pub(crate) fn widgets_of(rows: &[Arc<Workspace>]) -> Vec<(String, Option<Widget>)> {
    rows.iter().map(|ws| (ws.workspace_id.clone(), ws.widget())).collect()
}

/// What the poll compared last: what each row shows, from the last tick whose registry read, each row's time of input
/// or mail and each row's widget, from the last tick that compared them.
#[derive(Default)]
pub(crate) struct Seen {
    shown: Option<Vec<(String, Shown)>>,
    given: Option<Vec<(String, u64)>>,
    widgets: Option<Vec<(String, Option<Widget>)>>,
}

/// One tick's comparison: whether what a window shows or sorts by changed since the last. `shown` is `None` on a tick
/// whose registry could not be read: that half is skipped, not taken for a registry with no entries, and those
/// times are compared all the same, so a computer with no registry still tells its windows of typing. `widgets` is
/// `None` on a tick that does not compare them ([`WIDGET_EVERY_TICKS`]); the next that does compares with the last that did.
pub(crate) fn changed(
    seen: &mut Seen, shown: Option<Vec<(String, Shown)>>, given: Vec<(String, u64)>, widgets: Option<Vec<(String, Option<Widget>)>>,
) -> bool {
    let mut changed = seen.given.as_ref().is_some_and(|p| *p != given);
    seen.given = Some(given);
    if let Some(widgets) = widgets {
        changed |= seen.widgets.as_ref().is_some_and(|p| *p != widgets);
        seen.widgets = Some(widgets);
    }
    if let Some(shown) = shown {
        changed |= seen.shown.as_ref().is_some_and(|p| *p != shown);
        seen.shown = Some(shown);
    }
    changed
}

/// The poll; runs forever. A registry that cannot be read this tick is skipped, not taken for one with no entries; the
/// times of input and mail are compared all the same ([`changed`]).
pub(crate) async fn run(workspaces: Workspaces, tx: broadcast::Sender<WorkspaceChanged>) {
    let mut seen = Seen::default();
    let mut tick = tokio::time::interval(EVERY);
    let mut ticks = 0u64;
    loop {
        tick.tick().await;
        ticks += 1;
        let rows = workspaces.list();
        let shown = match tokio::task::spawn_blocking(crate::comm::registry::registry::read_comm_agents).await {
            Ok(Some(agents)) => Some(project(&rows, Some(&agents), &crate::rows::store::declared_host())),
            _ => None,
        };
        let widgets = compares_widgets(ticks).then(|| widgets_of(&rows));
        if changed(&mut seen, shown, given_of(&rows), widgets) {
            let _ = tx.send(WorkspaceChanged { action: "agent_state".into(), slug: String::new(), workspace_id: String::new() });
        }
    }
}

#[cfg(test)]
#[path = "poll_tests.rs"]
mod tests;
