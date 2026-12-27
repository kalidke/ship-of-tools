// watcher.rs — notify-backed file watcher → broadcast of preview.changed
// events.
//
// One Watcher for each workspace that a connection SHOWS (its active workspace,
// `workspace.activate`), however many connections show it, and none for any
// other: an event reaches only a connection whose active workspace can use it,
// and the system allows one account few watchers (Linux: 128 inotify instances
// by default, which every other program of the account draws on too). The
// connections hold it (`Workspace::watch`); the last one's drop ends it. All
// watchers publish into ONE shared broadcast channel created by `server::run`
// (the repl_frame_tx fan-in pattern); events carry the owning workspace's slug so
// the FE can ignore other workspaces' traffic (node ids like
// `files:README.md` collide across repos). notify reports raw OS events; a
// small async dispatcher gathers each path's burst (editors typically save 2–4
// events for one logical save; git replaces a file by unlink and create) and
// tells it once, after the burst (`BURST`, `ChangeKind::merge`), then fans out to
// per-connection subscribers via a broadcast channel — each connection filters
// to what ITS active workspace can use before writing a frame
// (`preview_changed_visible`, `server/events.rs`).
//
// NOT bumped onto the session ring (2026-09 rework): a reconnecting client
// already unconditionally re-fetches tree.root + preview.get for whatever
// workspace it resumes into, so a preview.changed's only job — "something
// changed, go re-fetch" — is redundant with that fetch on reconnect, and
// replaying old preview.changed entries verbatim (session.rs's `replay_after`
// doesn't know about the per-connection filter above) would leak a
// reconnecting client every FOREIGN-workspace event it missed while it was
// away, defeating the filter. So this event category is live-only,
// best-effort, and carries no revision (`PreviewChanged` has no `revision`
// field; the outgoing frame carries no `rev` either) — it never touches
// `Session::bump`, the ring, hello's replay, or a client's
// `last_seen_revision` watermark. Everything else that watermark still
// tracks: tree.invalidate, preview.served, preview.scale_set, image.cropped,
// concept.written, file.written, file.deleted, tmux.session_created/killed,
// workspace.create/destroy (see their own `Session::bump` call sites).
//
// REGISTRATION (the 2026-07-11 fix): we do NOT hand notify one recursive
// `watch(root, Recursive)`. On Linux that registers one inotify watch per
// directory at REGISTRATION time — and `should_skip` only filters EVENTS, so a
// `--project-root $HOME` walk marched straight into a mounted NFS data share
// (`~/shares`) and exhausted `fs.inotify.max_user_watches` (~65k watches pinned
// for the daemon's life; every other inotify user starved). Instead a dedicated
// management thread (`run_watch_manager`) walks the tree itself, adding a
// NON-recursive watch per KEPT directory, a batch at a time (`WALK_BATCH`):
//   - `should_skip` applied at registration (not just events);
//   - symlinked dirs never followed (loop / boundary-bypass hazard);
//   - never crossing a filesystem boundary (a dir whose st_dev differs from the
//     root's is skipped — this is what keeps the walk out of NFS `~/shares`);
//   - the daemon's OWN state/install trees (`self_owned_roots`) — never
//     watched: our updater stages a release into a temp dir there and renames
//     it into place, and on Windows an open watch handle makes that rename
//     fail outright ("Access is denied"), so we blocked our own installs;
//   - a watch-count budget (`watch_budget`) with graceful degrade past the cap;
//   - newly created directories get their (possibly already-populated) subtree
//     walked and watched, since NonRecursive doesn't auto-cover new subdirs.
// Registration never happens from notify's event callback (which would risk
// re-entrancy): that thread does it, told of new and removed directories over a
// control channel by the async dispatcher, and so does a read for a window,
// for the one directory it is about to read (`Watcher::watch_ahead`). The walk
// begins when a workspace is first shown, while the window is already asking
// for its tree and its file, and takes seconds on a network drive; with the
// directory watched before it is read, a change after the read is told
// wherever the walk is, but for the cases files' contract names. Beyond what
// a window reads, watcher events are
// invalidation HINTS for preview refresh, not a complete change journal, so
// the small walk-vs-watch gaps are acceptable by design (reactive-over-eager).
//
// What we don't watch: high-churn build / VCS directories (`.git`, `target`,
// `node_modules`, …) — skipped at registration now, so they never consume a
// watch descriptor OR fire preview events during a rust build / git op.

use std::collections::{HashMap, VecDeque};
use std::{future::Future, io};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::Duration;

use anyhow::{Context, Result};
use notify::{RecursiveMode, Watcher as NotifyWatcher};
use tokio::sync::{broadcast, mpsc};
use tokio::{sync::mpsc::error::TryRecvError, time::Instant};

use crate::files::tree::FilesMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Modified,
    Created,
    Removed,
}

/// How long a path's burst gathers changes before it is told, from its first change.
const BURST: Duration = Duration::from_millis(200);
/// Closed bursts awaiting publication, including the lookup being polled.
const MAX_CLOSED: usize = 64;

impl ChangeKind {
    /// What a burst held before checking its path at close, in whichever order the system reported them (FSEvents
    /// gives one record's flags in a fixed order, create before removal, not the order they happened): a create,
    /// on which a client lists the folder again and fetches the file, stands over a removal, and either over a
    /// write. So a file replaced by unlink and create is told `created`.
    fn merge(self, next: ChangeKind) -> ChangeKind {
        use ChangeKind::{Created, Modified, Removed};
        match (self, next) {
            (Created, _) | (_, Created) => Created,
            (Removed, _) | (_, Removed) => Removed,
            (Modified, Modified) => Modified,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ChangeKind::Modified => "modified",
            ChangeKind::Created => "created",
            ChangeKind::Removed => "removed",
        }
    }
}

/// One deduplicated file change. Receivers turn this into a `preview.changed`
/// evt frame — carrying NO revision (see this module's header comment: this
/// event category is deliberately outside the session ring).
#[derive(Debug, Clone)]
pub struct PreviewChanged {
    pub path: PathBuf,
    pub node_id: Option<String>,
    pub kind: ChangeKind,
    /// Slug of the workspace whose watcher saw the change. `None` only from
    /// a pre-multiwatch peer (compat); the FE treats that as default-ws.
    pub workspace_id: Option<String>,
}

/// The live watcher of one workspace's folder. It lasts as long as it is held: by each connection that shows the
/// workspace (`Workspace::watch`), for one directory or one batch at a time by the walk, and by a read (`watch_ahead`). The
/// last holder's drop drops the notify::Watcher, which closes the inotify fd with every watch in it and, through the
/// raw-event channel's close, ends the dispatcher and then the management thread.
pub struct Watcher {
    root: PathBuf,
    /// The device the root lives on, read with the first directory and not where a connection starts the watcher.
    root_dev: OnceLock<u64>,
    self_roots: Vec<PathBuf>,
    cap: usize,
    watches: Mutex<Watches>,
}

struct Watches {
    notify: Box<dyn NotifyWatcher + Send>,
    /// Every watched directory, and whether the walk has gone into it: not yet, for one `watch_ahead` watched first.
    dirs: HashMap<PathBuf, bool>,
}

/// Directory lifecycle hint from the async dispatcher to the management thread.
enum WatchCtrl {
    /// A path was created — if it is a directory on our filesystem, walk and
    /// watch its (possibly already-populated) subtree.
    MaybeAdd(PathBuf),
    /// A path was removed — prune it and anything under it from the budget
    /// accounting (inotify already freed the descriptors).
    MaybeRemove(PathBuf),
}

impl Watcher {
    /// Spawn a watcher for one workspace's root, publishing tagged events
    /// onto the SHARED `broadcast_tx` bus (created once in `server::run`).
    pub fn spawn(
        root: &Path,
        files_mode: Arc<FilesMode>,
        broadcast_tx: broadcast::Sender<PreviewChanged>,
        workspace_slug: Option<String>,
    ) -> Result<Arc<Self>> {

        // The daemon's own state/install trees, the same for its whole life, so
        // resolved ONCE and handed to both skip sites (the notify callback below
        // and the registration walk) — never re-derived per watcher or per path.
        static OWN: OnceLock<Vec<PathBuf>> = OnceLock::new();
        let self_roots = OWN.get_or_init(self_owned_roots).clone();
        let cb_self_roots = self_roots.clone();

        // notify's callback is sync; bridge to async via an unbounded mpsc.
        // Unbounded is fine — bursts are short, and the dispatcher empties
        // it as fast as it can read; if it can't, the backend has bigger
        // problems than memory pressure.
        let (raw_tx, raw_rx) = mpsc::unbounded_channel::<(PathBuf, ChangeKind)>();

        // The notify callback is the ONLY thing on notify's internal event
        // thread. It just filters (`should_skip`) and forwards — it never calls
        // `watch()` (registration is the management thread's job, below), so
        // there is no re-entrancy against notify's own machinery. Creating the
        // watcher only opens the inotify fd + spawns notify's event thread (no
        // tree walk), so it is fast and safe inline.
        let notify_watcher = notify::recommended_watcher(
            move |res: notify::Result<notify::Event>| match res {
                Ok(event) => {
                    let Some(kind) = map_kind(&event.kind) else {
                        return;
                    };
                    for path in event.paths {
                        if should_skip(&path, &cb_self_roots) {
                            continue;
                        }
                        let _ = raw_tx.send((path, kind));
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "notify watcher reported error");
                }
            },
        )
        .context("create notify watcher")?;

        // Control channel: the async dispatcher forwards directory add/remove
        // hints to the management thread. std mpsc because that thread is sync.
        let (ctrl_tx, ctrl_rx) = std::sync::mpsc::channel::<WatchCtrl>();
        let watcher = Watcher::over(root, Box::new(notify_watcher), self_roots, watch_budget());

        // Management thread: does the initial FILTERED walk OFF the caller's path
        // (a slow / transiently-stalled NFS mount can wedge the walk for minutes —
        // seen in the wild — and it must NEVER hold up the caller, a connection's
        // loop), then serves control requests for the watcher's lifetime. It holds
        // the watcher weakly, so it keeps none alive. Previews begin
        // auto-refreshing as the background registration lands.
        {
            let root = root.to_path_buf();
            let watcher = Arc::downgrade(&watcher);
            std::thread::Builder::new()
                .name("watch-manage".into())
                .spawn(move || run_watch_manager(watcher, root, ctrl_rx))
                .context("spawn watch-manage thread")?;
        }

        // Dispatcher: forward dir lifecycle hints to the manager, then gather
        // each path's burst and broadcast it once it closes (NOT the session
        // ring — see this module's header comment). A burst opens at a path's
        // first processed change. Presence when the metadata lookup runs
        // and the kinds observed decide the notification.
        tokio::spawn(dispatch_changes(raw_rx, ctrl_tx, files_mode, broadcast_tx, workspace_slug, probe_path));
        Ok(watcher)
    }

    /// A watcher of `root` that watches nothing yet.
    fn over(root: &Path, notify: Box<dyn NotifyWatcher + Send>, self_roots: Vec<PathBuf>, cap: usize) -> Arc<Self> {
        let watches = Mutex::new(Watches { notify, dirs: HashMap::new() });
        Arc::new(Watcher { root: root.to_path_buf(), root_dev: OnceLock::new(), self_roots, cap, watches })
    }

    fn watches(&self) -> MutexGuard<'_, Watches> {
        self.watches.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Watches the directory `dir`, before the caller reads it for a window, so a change after that read is told however
    /// far the walk has come. The walk's own filters and budget hold, and a directory the walk never comes to is not
    /// watched: one outside the root, or behind a link. One made again at the path of a directory the watcher still
    /// counts is taken for that one and not watched. It touches the disk.
    pub fn watch_ahead(&self, dir: &Path) {
        if !dir.starts_with(&self.root) || self.watches().dirs.contains_key(dir) {
            return;
        }
        if std::fs::canonicalize(dir).is_ok_and(|real| sot_platform::host::paths::simplify_verbatim(real) == dir) && self.takes(dir) {
            let _ = self.watch_dirs(vec![dir.to_path_buf()], false);
        }
    }
}

/// The front's lookup is polled alongside intake. Its budget includes time spent behind earlier publications.
type Publication<F> = (PreviewChanged, Option<std::pin::Pin<Box<F>>>, Instant);

async fn resolve<F: Future<Output = io::Result<()>>>((change, lookup, by): &mut Publication<F>) {
    let Some(probe) = lookup else { return };
    if Instant::now() >= *by {
        tracing::warn!(path = ?change.path, "watcher lookup budget elapsed; telling a possible change");
        return;
    }
    match tokio::time::timeout_at(*by, probe.as_mut()).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => change.kind = ChangeKind::Removed,
        other => tracing::warn!(path = ?change.path, ?other, "watcher metadata unavailable; telling a possible change"),
    }
}

async fn dispatch_changes<F: Future<Output = io::Result<()>>>(
    mut raw_rx: mpsc::UnboundedReceiver<(PathBuf, ChangeKind)>, ctrl_tx: std::sync::mpsc::Sender<WatchCtrl>,
    fm: Arc<FilesMode>, bus: broadcast::Sender<PreviewChanged>, slug: Option<String>,
    probe: impl Fn(PathBuf) -> F,
) {
    let mut closed = VecDeque::<Publication<F>>::new();
    let mut eof = None;
    // Absolute FIFO positions let a path start a successor while its expired burst is still behind other paths.
    let mut front = 0usize;
    let mut newest = HashMap::<PathBuf, usize>::new();
    let mut deadlines = VecDeque::<(Instant, PathBuf, ChangeKind)>::new();
    while eof.is_none() || !deadlines.is_empty() || !closed.is_empty() {
        #[cfg(test)]
        tests::DEADLINES_READ.set(tests::DEADLINES_READ.get() + 1);
        let raw = tokio::select! {
            biased;
            () = async { resolve(closed.front_mut().expect("nonempty publication queue")).await }, if !closed.is_empty() => {
                let (change, _, _) = closed.pop_front().expect("completed front");
                let _ = bus.send(change);
                tokio::task::yield_now().await;
                raw_rx.try_recv() // Give intake a turn between ready publications.
            }
            raw = raw_rx.recv(), if eof.is_none() => raw.ok_or(TryRecvError::Disconnected),
            () = async {
                match deadlines.front() {
                    Some(_) if eof.is_some() => (),
                    Some((at, ..)) => tokio::time::sleep_until(*at).await,
                    None => std::future::pending().await,
                }
            } => Err(TryRecvError::Empty),
        };
        let now = Instant::now();
        if matches!(raw, Err(TryRecvError::Disconnected)) { eof.get_or_insert(now); }
        if let Ok((path, kind)) = raw {
            // Watch-management hints go out on dequeue, never held with
            // the burst, so a freshly created directory reaches the
            // manager without waiting. The manager re-validates the
            // path (is it a dir on our filesystem, not a symlink?) itself.
            match kind {
                ChangeKind::Created => { let _ = ctrl_tx.send(WatchCtrl::MaybeAdd(path.clone())); }
                ChangeKind::Removed => { let _ = ctrl_tx.send(WatchCtrl::MaybeRemove(path.clone())); }
                ChangeKind::Modified => {}
            }
            let tail = front.wrapping_add(deadlines.len());
            let slot = newest.entry(path.clone()).or_insert(tail);
            if let Some((_, _, held)) = deadlines.get_mut(slot.wrapping_sub(front)).filter(|(at, ..)| *at > now) {
                *held = held.merge(kind);
            } else {
                *slot = tail;
                deadlines.push_back((now + BURST, path, kind));
            }
        }
        if deadlines.front().is_some_and(|(at, ..)| {
            #[cfg(test)]
            tests::DEADLINES_READ.set(tests::DEADLINES_READ.get() + 1);
            eof.is_some() || *at <= now
        }) {
            let (at, path, held) = deadlines.pop_front().expect("front checked");
            if newest.get(&path) == Some(&front) { newest.remove(&path); }
            front = front.wrapping_add(1);
            let lookup = if closed.len() == MAX_CLOSED {
                // Keep publication in order under pressure. Both the displaced head and this arrival use their
                // possible change. Dropping a pending lookup never frees the OS worker's permit early.
                if closed.back().is_some_and(|(_, lookup, _)| lookup.is_some()) {
                    tracing::warn!("watcher publication queue full; telling possible changes");
                }
                let (oldest, _, _) = closed.pop_front().expect("full publication queue");
                let _ = bus.send(oldest);
                tokio::task::yield_now().await;
                None
            } else {
                Some(Box::pin(probe(path.clone())))
            };
            let node_id = fm.path_to_node_id(&path);
            // `send` only errors when there are zero subscribers —
            // fine, there's simply nobody live to tell right now
            // (and, per this module's header comment,
            // deliberately nobody to catch up later either).
            let kind = if held == ChangeKind::Modified { held } else { ChangeKind::Created };
            let change = PreviewChanged { path, node_id, kind, workspace_id: slug.clone() };
            closed.push_back((change, lookup, eof.map_or(at, |end| at.min(end)) + BURST));
        }
    }
}

/// At most eight metadata lookups across all watchers, including any kernel call still stuck after its caller timed out.
static PROBES: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(8);

async fn probe_path(path: PathBuf) -> io::Result<()> {
    let slot = PROBES.try_acquire().map_err(io::Error::other)?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        std::fs::symlink_metadata(path).map(drop)
    }).await?
}

/// Management thread body: registers the initial filtered/non-recursive/fs-bounded watch set, then serves directory
/// add/remove hints until the watcher's end ends the dispatcher and with it the last control sender.
fn run_watch_manager(watcher: Weak<Watcher>, root: PathBuf, ctrl_rx: std::sync::mpsc::Receiver<WatchCtrl>) {
    register_subtree(&watcher, &root);
    if let Some(w) = watcher.upgrade() {
        tracing::info!(
            root = ?root, watched = w.watches().dirs.len(), cap = w.cap, root_dev = w.root_dev(), excluded = ?w.self_roots,
            "file watcher registered (filtered, non-recursive, filesystem-bounded)"
        );
    }

    for hint in ctrl_rx {
        match hint {
            WatchCtrl::MaybeAdd(p) => {
                // Walk the new path's subtree — a plain mkdir adds one dir, but a
                // `git clone` / `tar x` / atomic rename-into-place lands a whole
                // populated tree, and NonRecursive won't cover it otherwise.
                register_subtree(&watcher, &p);
            }
            WatchCtrl::MaybeRemove(p) => {
                // inotify auto-frees a watch when its dir is deleted; we only keep
                // the budget accounting honest. Prune the path AND anything under
                // it (an `rm -rf` frees the whole subtree's descriptors at once).
                let Some(w) = watcher.upgrade() else { continue };
                let mut watches = w.watches();
                let before = watches.dirs.len();
                watches.dirs.retain(|d, _| !d.starts_with(&p));
                let pruned = before - watches.dirs.len();
                if pruned > 0 {
                    tracing::debug!(removed = ?p, pruned, "watcher: pruned watches under removed path");
                }
            }
        }
    }
    tracing::debug!(root = ?root, "file watcher manager exiting; its watcher is gone");
}

/// One-time warning that we stopped short of full coverage at the budget cap.
static BUDGET_WARNED: std::sync::Once = std::sync::Once::new();

/// How many directories the walk adds to the system's watcher at a time. On macOS each addition stops the one event stream
/// and starts another from that moment, in which a change anywhere under the root is lost, so the walk does it once a batch
/// and not once a directory. On Linux and Windows a batch is one watch after another, as without it.
const WALK_BATCH: usize = 512;

/// Iterative walk from `start`, watching every directory it comes to that `Watcher::takes`, up to `WALK_BATCH` of those it
/// knows at a time. Each is watched before it is read, so a subdirectory made meanwhile is either read or told. The walk
/// holds the watcher for one directory, or for one batch's watches, so once nobody else holds it the walk stops there.
fn register_subtree(watcher: &Weak<Watcher>, start: &Path) {
    let mut stack = vec![start.to_path_buf()];
    while !stack.is_empty() {
        let mut batch = Vec::new();
        for dir in stack.split_off(stack.len().saturating_sub(WALK_BATCH)) {
            sot_platform::hold_point!("files.watch.walk", start.display());
            let Some(w) = watcher.upgrade() else { return };
            if w.takes(&dir) {
                batch.push(dir);
            }
        }
        let Some(ControlFlow::Continue(into)) = watcher.upgrade().map(|w| w.watch_dirs(batch, true)) else { return };
        for dir in into {
            if watcher.strong_count() == 0 {
                return;
            }
            // Enqueue child directories. `read_dir` + `entry.file_type()` uses d_type
            // on Linux (no extra stat), and a symlink-to-dir reports is_symlink (not
            // is_dir), so it is naturally not descended here.
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for entry in rd.flatten() {
                    if let Ok(ft) = entry.file_type() {
                        if ft.is_dir() {
                            stack.push(entry.path());
                        }
                    }
                }
            }
        }
    }
}

impl Watcher {
    /// The device the root lives on. Directories on a DIFFERENT device (a mount
    /// point — NFS `~/shares`, a bind mount, an external disk) are not descended,
    /// which is the primary guard against the watch-table exhaustion. `0` (the
    /// failure fallback, and the non-unix value) matches nothing to a real dev, so
    /// the boundary check simply never fires — safe, just unbounded by device.
    fn root_dev(&self) -> u64 {
        *self.root_dev.get_or_init(|| std::fs::symlink_metadata(&self.root).map(|m| device_of(&m)).unwrap_or(0))
    }

    /// Whether `dir` is a directory this watcher watches, the budget aside (`watch_dirs`). It touches the disk.
    ///
    /// Filters (all at REGISTRATION, which is the fix — the event-time `should_skip`
    /// alone never refunds a watch descriptor):
    ///   - `should_skip` — build/VCS dirs we never preview;
    ///   - symlinked dirs — never followed (loop + filesystem-boundary-bypass hazard);
    ///   - a different filesystem than `root_dev` — skipped, so a `$HOME` walk never
    ///     marches into a mounted NFS data share (the exact 2026-07-11 trigger).
    fn takes(&self, dir: &Path) -> bool {
        if should_skip(dir, &self.self_roots) {
            return false;
        }
        // symlink_metadata does NOT follow the final component, so a symlinked
        // directory is caught here (is_symlink) and skipped instead of followed.
        let md = match std::fs::symlink_metadata(dir) {
            Ok(m) => m,
            Err(_) => return false, // vanished between enqueue and now — skip
        };
        if md.file_type().is_symlink() || !md.is_dir() {
            return false;
        }
        let (dir_dev, root_dev) = (device_of(&md), self.root_dev());
        if root_dev != 0 && dir_dev != root_dev {
            tracing::debug!(dir = ?dir, dev = dir_dev, root_dev, "watcher: skipping cross-filesystem subtree (e.g. NFS mount)");
            return false;
        }
        true
    }

    /// Adds a NON-recursive watch on each of `dirs`, all in one step of the system's watcher (`WALK_BATCH`), up to the
    /// watch budget — past it we stop and log once, degrading to "deeper subtrees don't auto-refresh" rather than
    /// exhausting the inotify table. `Continue`: the directories the walk goes on into; `Break`: no watch can be added any
    /// more. `by_walk` is false for a directory watched ahead of the walk, which the walk still goes into when it comes to it.
    fn watch_dirs(&self, dirs: Vec<PathBuf>, by_walk: bool) -> ControlFlow<(), Vec<PathBuf>> {
        let mut watches = self.watches();
        let Watches { notify, dirs: watched } = &mut *watches;
        let (mut into, mut new) = (Vec::new(), Vec::new());
        for dir in dirs {
            let Some(walked) = watched.get_mut(&dir) else {
                new.push(dir);
                continue;
            };
            // Already watching: a duplicate create or a racing walk, or a read came first and left its subdirectories.
            if by_walk && !*walked {
                *walked = true;
                into.push(dir);
            }
        }
        let cap = self.cap;
        let room = cap.saturating_sub(watched.len());
        let mut full = new.len() > room;
        if full {
            new.truncate(room);
            BUDGET_WARNED.call_once(|| {
                tracing::warn!(
                    cap,
                    "watcher: reached the watch budget — deeper subtrees won't auto-refresh previews (nav still refreshes reactively on navigate). Tune SOT_WATCH_BUDGET or fs.inotify.max_user_watches to cover more."
                );
            });
        }
        // Nothing to add leaves the system's watcher alone: on macOS an empty batch would restart its stream too.
        if !new.is_empty() {
            let mut paths = notify.paths_mut();
            for dir in new {
                if let Err(e) = paths.add(&dir, RecursiveMode::NonRecursive) {
                    if is_watch_limit(&e) {
                        tracing::warn!(
                            watched = watched.len(),
                            error = %e,
                            "watcher: hit the OS inotify watch/instance limit — stopping registration here. Deeper/other subtrees won't auto-refresh previews until the workspace is shown again (reactive nav refresh still works); raise fs.inotify.max_user_watches to cover more."
                        );
                        full = true;
                        break;
                    }
                    // A transient per-dir failure (racing removal, permissions) — skip it,
                    // keep adding the rest.
                    tracing::debug!(dir = ?dir, error = %e, "watcher: watch() failed for dir; skipping");
                    continue;
                }
                watched.insert(dir.clone(), by_walk);
                if by_walk {
                    into.push(dir);
                }
            }
            // On every way out of the loop: on macOS nothing is told until it.
            if let Err(e) = paths.commit() {
                tracing::warn!(error = %e, "watcher: the system took none of a batch's watches");
            }
        }
        if full { ControlFlow::Break(()) } else { ControlFlow::Continue(into) }
    }
}

/// Does this notify error mean "the OS inotify budget is full"? notify maps the
/// inotify `ENOSPC` (watch/instance limit) to `MaxFilesWatch`, but be defensive
/// and also treat a raw `ENOSPC`/`EMFILE`/`ENFILE` `Io` error the same way.
fn is_watch_limit(e: &notify::Error) -> bool {
    if matches!(e.kind, notify::ErrorKind::MaxFilesWatch) {
        return true;
    }
    if let notify::ErrorKind::Io(io) = &e.kind {
        // ENOSPC=28 (inotify watch/instance limit), EMFILE=24, ENFILE=23.
        return matches!(io.raw_os_error(), Some(28) | Some(24) | Some(23));
    }
    false
}

/// Cap on directories a single workspace watcher will register. A conservative
/// absolute default, optionally lowered to a quarter of the OS-wide inotify limit
/// so we leave headroom for other inotify users (editors, other daemons) rather
/// than claiming the whole table. Override with `SOT_WATCH_BUDGET` for unusual
/// deployments (huge local monorepos on a box with a raised sysctl).
fn watch_budget() -> usize {
    const DEFAULT_CAP: usize = 8192;
    if let Ok(v) = std::env::var("SOT_WATCH_BUDGET") {
        if let Ok(n) = v.parse::<usize>() {
            if n > 0 {
                return n;
            }
        }
    }
    match read_max_user_watches() {
        // Quarter of the table, but never below a usable floor and never above
        // the conservative default.
        Some(m) => DEFAULT_CAP.min((m / 4).max(256)),
        None => DEFAULT_CAP,
    }
}

/// The OS-wide inotify watch limit (`fs.inotify.max_user_watches`), if readable.
fn read_max_user_watches() -> Option<usize> {
    std::fs::read_to_string("/proc/sys/fs/inotify/max_user_watches")
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The filesystem device a metadata refers to (`st_dev`). Used to detect mount
/// boundaries so the walk never descends into a mounted share. Unix-only; on
/// other platforms it returns `0`, which disables the boundary check (matches
/// nothing to a real device).
#[cfg(unix)]
fn device_of(md: &std::fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    md.dev()
}

#[cfg(not(unix))]
fn device_of(_md: &std::fs::Metadata) -> u64 {
    0
}

fn map_kind(k: &notify::EventKind) -> Option<ChangeKind> {
    use notify::EventKind::*;
    match k {
        Modify(_) => Some(ChangeKind::Modified),
        Create(_) => Some(ChangeKind::Created),
        Remove(_) => Some(ChangeKind::Removed),
        // Access (open / read / close-nowrite) is irrelevant for preview
        // re-fetch and is the highest-cardinality kind on Linux inotify.
        _ => None,
    }
}

/// The trees the daemon OWNS and must never watch: its per-machine state
/// directory and, on a release install, the install prefix. Resolved once
/// (never per path) from the same helpers the rest of the backend
/// uses, so there is no platform branch and no hardcoded location here —
/// `sot_state_dir` already answers per platform.
///
/// Why this is not a nicety: the daemon's default row is a home-rooted anchor,
/// so on a normal install our own directories sit UNDER a watched root. The
/// updater stages a release into a temp directory there and renames it into
/// place; Windows refuses to rename a directory while a handle is open on it,
/// and the handle was OURS — the watcher opened it the moment the stager
/// created the directory, so every staging attempt failed with "Access is
/// denied". Watching our own writes also spends watch descriptors and fires
/// preview events for files no preview pane will ever show.
fn self_owned_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(state) = sot_platform::host::state_dir::sot_state_dir() {
        roots.push(state);
    }
    // A release install's prefix (`<prefix>/updates` is the staging area, and
    // `<prefix>/bin` the binaries an apply swaps). `None` for a dev build run
    // out of `target/`, which `should_skip` already excludes by name.
    if let Some(prefix) = sot_updater::InstallManifest::of_current_exe().prefix() {
        roots.push(prefix);
    }
    // The staging area itself, asked of the SAME function the stager calls
    // (`sot_updater::stage` resolves its target this way). The prefix above
    // already covers it on a release install, but a manifest-less layout
    // resolves it from `SOT_UPDATE_ROOT` or the legacy data dir instead, and
    // neither of those is under the prefix or the state dir. Deriving the
    // exclusion from the function that DECIDES where we write, rather than
    // from two proxies for it, is what keeps this one invariant instead of
    // three places that have to agree.
    if let Ok(updates) = sot_updater::resolve_updates_root() {
        roots.push(updates);
    }
    roots
}

/// Directories whose contents change constantly under normal use but never
/// belong in a preview pane. Skipping inside the notify callback is cheaper
/// than the unbounded-channel + dedup round-trip.
///
/// `self_roots` are the daemon's OWN trees (`self_owned_roots`), excluded
/// wholesale. Pure — the roots are resolved once at spawn and passed in, so
/// this stays a testable predicate over paths.
fn should_skip(path: &Path, self_roots: &[PathBuf]) -> bool {
    // Component-wise (`Path::starts_with`), never a string prefix: a sibling
    // whose NAME merely begins with ours (`sot-notes` next to `sot`) is a real
    // user directory and must keep its watch.
    if self_roots.iter().any(|r| path.starts_with(r)) {
        return true;
    }
    let mut prev: Option<&str> = None;
    for c in path.components() {
        if let std::path::Component::Normal(s) = c {
            if let Some(name) = s.to_str() {
                if matches!(
                    name,
                    ".git" | "target" | "node_modules" | ".julia" | "dist" | "build" | ".sot-widgets"
                ) {
                    return true;
                }
                // ADR 0022: `image.crop` writes land in `<root>/.sot/captures/`.
                // Skip them so a capture doesn't fire a spurious `preview.changed`
                // on top of its own `image.cropped` ring bump (matched as the
                // two-component path `.sot/captures`, so `.sot/settings.toml` and
                // an unrelated `captures/` elsewhere still come through).
                if name == "captures" && prev == Some(".sot") {
                    return true;
                }
                prev = Some(name);
            } else {
                prev = None;
            }
        } else {
            prev = None;
        }
    }
    false
}

#[cfg(test)]
#[path = "watcher_tests.rs"]
mod tests;
