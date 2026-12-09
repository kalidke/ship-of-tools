//! The daemon's start reaches its rows' live REPLs (sidecars' REPL host section): before the listener binds, each row
//! whose REPL folder holds a host is attached (`Repl::attach_live`), so the REPL reads as its child is and no window's
//! first hello comes before it.

use std::time::Duration;

use futures_util::StreamExt;

use crate::rows::Workspaces;

/// How long the start waits for the attaches before it serves; what is left goes on attaching behind it.
pub(crate) const BOOT_ATTACH_BOUND: Duration = Duration::from_secs(3);

/// How many REPLs are attached at once.
const AT_ONCE: usize = 4;

/// Attaches the live REPL of every row that has a REPL folder, `AT_ONCE` at a time, waiting at most `BOOT_ATTACH_BOUND`.
pub(crate) async fn attach_live_repls(workspaces: &Workspaces) {
    let frame_tx = workspaces.repl_frame_tx();
    let rows = workspaces.list().into_iter().filter(|ws| crate::rows::workspace::repl_folder(&ws.workspace_id).is_some_and(|dir| dir.is_dir()));
    let repls: Vec<_> = rows.map(|ws| (ws.workspace_id.clone(), ws.repl(frame_tx.clone()))).collect();
    let attach = futures_util::stream::iter(repls).for_each_concurrent(AT_ONCE, |(row, repl)| async move {
        if let Err(e) = repl.attach_live().await {
            tracing::warn!(row, error = %format!("{e:#}"), "the row's REPL was not attached at the start");
        }
    });
    if tokio::time::timeout(BOOT_ATTACH_BOUND, tokio::spawn(attach)).await.is_err() {
        tracing::info!("the REPLs not attached within {BOOT_ATTACH_BOUND:?} go on attaching while the daemon serves");
    }
}
