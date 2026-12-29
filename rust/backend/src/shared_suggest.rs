//! The suggestion in `shared.projects`: for each of this daemon's rows that has no project, the project of the shared
//! workspace whose pointers hold the row's folder, as the crate's one `owner` rule decides. The folder's checkout is read
//! from `git` once for each row in the life of the daemon; a suggestion places nothing (shared's contract, the daemon's half).
//! The same facts, of every row, say which checkouts this computer has for `shared.open_place` (`shared_place.rs`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sot_shared::{is_folder_address, is_repo_path};
use tokio::sync::OnceCell;

use crate::rows::{Workspace, Workspaces};

/// How long all that is asked of one row's folder may take, its links and the two `git` calls, before the row is given no
/// suggestion for the daemon's life.
const FOLDER_BOUND: Duration = Duration::from_secs(5);
/// The most remotes of one checkout kept, and the longest url, as `shared.row_read`'s `here` takes them.
const MAX_REMOTES: usize = 32;
const MAX_REMOTE: usize = 2048;

/// Where a row's folder is in git: the folder with its links resolved, its path from the top of its checkout ("" at the top)
/// and the url of every remote of the checkout.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub(crate) folder: String,
    pub(crate) path: String,
    pub(crate) remotes: Vec<String>,
}

type Cell = Arc<OnceCell<Option<Found>>>;

/// What `git` said about each row, kept by row and folder for the life of the daemon, `None` when the folder is no
/// repository, `git` failed or the folder passed its bound: such a row is not asked again until the daemon starts again.
pub(crate) struct Suggest {
    git: PathBuf,
    bound: Duration,
    seen: Mutex<HashMap<(String, PathBuf), Cell>>,
}

impl Suggest {
    pub(crate) fn new() -> Self {
        Self::with(PathBuf::from("git"), FOLDER_BOUND)
    }

    /// The program and the bound of what is asked of one row's folder, for a test's stand-in.
    pub(crate) fn with(git: PathBuf, bound: Duration) -> Self {
        Suggest { git, bound, seen: Mutex::new(HashMap::new()) }
    }

    fn cell(&self, row: &Workspace) -> Cell {
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        seen.entry((row.workspace_id.clone(), row.project_root.clone())).or_default().clone()
    }

    /// The rows that may be suggested a project: this daemon's own, never the inert default anchor and never one that has a
    /// project already.
    pub(crate) fn candidates(rows: &Workspaces) -> Vec<Arc<Workspace>> {
        rows.list().into_iter().filter(|w| !rows.is_inert_default_anchor(w) && w.project().is_none()).collect()
    }

    /// Where each candidate's folder is in git.
    pub(crate) async fn found(&self, rows: &Workspaces) -> Vec<(String, Found)> {
        self.asked(Self::candidates(rows)).await
    }

    /// Where each candidate's folder is in git as far as that is known now, and whether `git` has still to say something of one: `found` asks it.
    pub(crate) fn known(&self, rows: &Workspaces) -> (Vec<(String, Found)>, bool) {
        let cells: Vec<_> = Self::candidates(rows).into_iter().map(|row| (row.workspace_id.clone(), self.cell(&row))).collect();
        let asks = cells.iter().any(|(_, cell)| !cell.initialized());
        (cells.into_iter().filter_map(|(row, cell)| Some((row, cell.get()?.clone()?))).collect(), asks)
    }

    /// Where the folder of every row is in git, whatever its project, the inert default anchor's left out: the checkouts of
    /// this computer a repository of the shared workspace is looked for among.
    pub(crate) async fn checkouts(&self, rows: &Workspaces) -> Vec<(String, Found)> {
        self.asked(rows.list().into_iter().filter(|w| !rows.is_inert_default_anchor(w)).collect()).await
    }

    /// Where the folder of each of `these` is in git, as far as it is known, each row asked of `git` once (a second reader
    /// waits for the first's answer) and all the rows at once. The rows that gave nothing are left out. Every question put to a
    /// row's folder goes through here and is waited for no longer than the bound, so a folder that does not answer costs its own
    /// row its answer and no other's. The wait is what is bounded, since a call into a file system that does not answer cannot be
    /// ended: its thread goes on until the system answers it.
    async fn asked(&self, these: Vec<Arc<Workspace>>) -> Vec<(String, Found)> {
        let asks = these.into_iter().map(|row| {
            let (cell, git, bound) = (self.cell(&row), self.git.clone(), self.bound);
            async move {
                let found = cell
                    .get_or_init(|| async {
                        let (id, root) = (row.workspace_id.clone(), row.project_root.clone());
                        let asked = tokio::task::spawn_blocking(move || discover(&git, &id, &root, bound));
                        tokio::time::timeout(bound, asked).await.ok().and_then(|found| found.ok().flatten())
                    })
                    .await
                    .clone();
                found.map(|f| (row.workspace_id.clone(), f))
            }
        });
        futures_util::future::join_all(asks).await.into_iter().flatten().collect()
    }
}

/// `git`'s answer for the checkout `root` is in, both calls ended within `bound`: the folder (links resolved, an absolute
/// address), its path from the checkout's top and the checkout's remotes. The same three the session's own command sends
/// (`sot-fe shared read .`), read the same way. `None` when the folder does not resolve, is no repository, or `git` fails,
/// cannot start or does not finish in time (its tree is ended at the bound).
fn discover(git: &Path, row: &str, root: &Path, bound: Duration) -> Option<Found> {
    sot_platform::hold_point!("shared.suggest.folder", row);
    let folder = std::fs::canonicalize(root).ok()?.to_str()?.trim_end_matches('/').to_string();
    if !is_folder_address(&folder) {
        return None;
    }
    let deadline = Instant::now() + bound;
    let run = |args: &[&str]| {
        let mut cmd = std::process::Command::new(git);
        cmd.args(args).current_dir(&folder).env("GIT_TERMINAL_PROMPT", "0").env_remove("GIT_DIR").env_remove("GIT_WORK_TREE");
        let left = deadline.saturating_duration_since(Instant::now());
        sot_containment::process().output(&mut cmd, left).ok()
    };
    let prefix = run(&["rev-parse", "--show-prefix"]).filter(|o| o.status.success())?;
    let prefix = String::from_utf8(prefix.stdout).ok()?;
    let path = prefix.trim_end_matches('\n').trim_end_matches('/').to_string();
    if !(path.is_empty() || is_repo_path(&path)) {
        return None;
    }
    // `--get-regexp` exits 1 when no key matches: a checkout with no remote, which a folder pointer may still hold.
    let config = run(&["config", "--get-regexp", r"^remote\..*\.url$"])?;
    if !config.status.success() && !(config.status.code() == Some(1) && config.stdout.is_empty()) {
        return None;
    }
    let config = String::from_utf8(config.stdout).ok()?;
    let remotes: Vec<String> = config
        .lines()
        .filter_map(|line| line.split_once(' ').map(|(_, url)| url.trim().to_string()))
        .filter(|url| !url.is_empty() && url.len() <= MAX_REMOTE)
        .take(MAX_REMOTES)
        .collect();
    Some(Found { folder, path, remotes })
}

#[cfg(test)]
#[path = "shared_suggest_tests.rs"]
mod tests;
