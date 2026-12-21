//! Workspace confinement: whether a path lies under a workspace root (after the Windows
//! verbatim strip), the canonical form of a path that may not exist yet, and whether a write would reach a place of a
//! project through its link.

use std::path::{Component, Path, PathBuf};

use sot_platform::host::paths::simplify_verbatim;
use crate::rows::Workspaces;

/// Canonicalize the longest EXISTING ancestor of `p`, walking up past
/// components that don't exist yet (e.g. a `file.write`/`concept.write`
/// target that hasn't been created). Used by the workspace-confinement
/// symlink-escape guards in `files/tree.rs` and `files/concept.rs`: string-level
/// `..`/absolute-path checks on a node id can't catch a symlink INSIDE the
/// root pointing outside it (a real risk on NFS-shared homes, where a
/// symlink can legitimately cross machines/mounts). A target that doesn't
/// exist yet can't itself BE a symlink escaping the root, so checking its
/// nearest existing ancestor is exactly as strong a guarantee as checking
/// the full path once it's created — any escape has to go through a
/// component that already exists. Returns `None` only if not even the
/// filesystem root canonicalizes, which shouldn't happen.
pub fn canonicalize_existing_ancestor(p: &Path) -> Option<PathBuf> {
    let mut cur = p;
    loop {
        if let Ok(c) = cur.canonicalize() {
            return Some(simplify_verbatim(c));
        }
        cur = cur.parent()?;
    }
}

/// True when `candidate` is exactly `root` or a descendant of it, after
/// applying the same Windows verbatim-prefix normalization used for canonical
/// project roots. The comparison is component-wise, so `/a/bc` is not treated
/// as being under `/a/b`.
pub fn path_within_root(candidate: &Path, root: &Path) -> bool {
    let candidate = simplify_verbatim(candidate.to_path_buf());
    let root = simplify_verbatim(root.to_path_buf());
    let mut candidate_components = candidate.components();
    for root_component in root.components() {
        match candidate_components.next() {
            Some(candidate_component) if candidate_component == root_component => {}
            _ => return false,
        }
    }
    true
}

/// Canonicalizes `path` and returns it if it resolves under `root`'s
/// canonical form — `None` on any canonicalization failure (missing path,
/// dangling symlink, ...) or if it escapes `root`.
fn canonical_under_root(
    path: &std::path::Path,
    root: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let canon_path = path.canonicalize().ok()?;
    let canon_root = root.canonicalize().ok()?;
    canon_path.starts_with(&canon_root).then_some(canon_path)
}

/// Confines `path` to ANY currently-registered workspace, not just the
/// default one (a non-default-workspace open would otherwise be wrongly
/// rejected) — the guard shared by `pluto.open` and `docs.open` (security
/// review). Returns the canonical path; callers MUST use this value for
/// everything downstream rather than re-deriving from the raw input, so the
/// checked path and the acted-upon path can't diverge (TOCTOU).
pub(crate) fn canonicalize_within_any_workspace(
    path: &std::path::Path,
    workspaces: &Workspaces,
) -> Option<std::path::PathBuf> {
    workspaces
        .list()
        .iter()
        .find_map(|ws| canonical_under_root(path, &ws.project_root))
}

/// Same confinement as `canonicalize_within_any_workspace`, but also hands
/// back the matching workspace's own canonical root — `docs.open`'s
/// site-root walk (its only caller) needs that bound to climb toward without
/// running a second, possibly-disagreeing confinement check of its own.
pub(crate) fn canonicalize_and_workspace_root(
    path: &std::path::Path,
    workspaces: &Workspaces,
) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    workspaces.list().iter().find_map(|ws| {
        let canon_root = ws.project_root.canonicalize().ok()?;
        canonical_under_root(path, &ws.project_root).map(|canon_path| (canon_path, canon_root))
    })
}

/// The reply code of a write refused by [`place_read_only`].
pub(crate) const PLACE_READ_ONLY: &str = "place_read_only";

/// Why nothing is written at `path`, in words, when its folder is reached through a link in a project's chat's folder, where
/// a project's places are linked: such a place is read-only here, and the words say where the file really is. The one rule
/// for every op that writes at, or beside, a path a client names, whatever names it (a node id or a path) and in whatever
/// session: each asks it with the path it resolved. A link at the last name is the op's own matter, since the entry named
/// there stands in the folder. A save and a new folder follow no link anywhere, by the call that writes them
/// (`FilesMode::write`); the others cannot, since results kept on network storage are linked into a project's folder and
/// written through the link on purpose, so what a place adds is this question and no call's removal.
pub(crate) fn place_read_only(path: &Path, workspaces: &Workspaces) -> Option<String> {
    let folder = std::path::absolute(path.parent()?).ok()?;
    passes_a_link_of(&folder, &crate::rows::ops::project_chat::chat_folders(workspaces))
        .then(|| format!("a place is read-only here; this is really {}", really(path).display()))
}

/// Whether the way to `path` follows a link that stands in one of `folders`, each canonical. Every link on the way is taken
/// apart into its own steps, so a link of another place that leads through one of theirs is seen too.
fn passes_a_link_of(path: &Path, folders: &[PathBuf]) -> bool {
    // As many links as Linux follows before it calls a path a loop, which then opens nothing.
    let mut links_left = 40;
    let steps = |path: &Path| path.components().rev().map(|c| PathBuf::from(c.as_os_str())).collect::<Vec<_>>();
    let mut left = steps(path);
    let mut at = PathBuf::new();
    while let Some(step) = left.pop() {
        match step.components().next() {
            Some(Component::ParentDir) => drop(at.pop()),
            Some(Component::CurDir) | None => {}
            Some(Component::Prefix(_) | Component::RootDir) => at.push(step),
            Some(Component::Normal(_)) => {
                let next = at.join(step);
                let Ok(target) = std::fs::read_link(&next) else {
                    at = next;
                    continue;
                };
                if folders.iter().any(|folder| path_within_root(&at, folder)) {
                    return true;
                }
                if links_left == 0 {
                    return false;
                }
                links_left -= 1;
                left.extend(steps(&target));
            }
        }
    }
    false
}

/// `path` with the links of every part of it that exists resolved.
fn really(path: &Path) -> PathBuf {
    let whole = path.canonicalize().ok();
    let by_parent = || Some(really(path.parent()?).join(path.file_name()?));
    whole.map(simplify_verbatim).or_else(by_parent).unwrap_or_else(|| path.to_path_buf())
}

#[cfg(test)]
#[path = "confine_tests.rs"]
mod tests;
