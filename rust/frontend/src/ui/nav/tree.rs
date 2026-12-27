//! The tree view: rows, expand and collapse, and how replies merge into it.

use super::*;

/// One visible row in the Files-mode tree. The flat-list layout is the chrome
/// abstraction: ratatui renders top-to-bottom, and indent + disclosure char
/// communicate depth and expansion state. Collapsing a row drops every
/// strictly-deeper row beneath it; re-expanding re-fetches via `tree.children`
/// rather than caching, since the spike has no staleness story yet.
#[derive(Clone)]
pub(in crate::ui) struct TreeRow {
    pub(in crate::ui) node: TreeNode,
    pub(in crate::ui) depth: usize,
    pub(in crate::ui) expanded: bool,
}

/// Group a drained subtree run (rows strictly deeper than the parent) into
/// per-direct-child buckets: id -> (kind, expanded, descendant rows). Shared
/// by every merge-preserving rebuild (apply_children, set_root) so they all
/// apply the same compatible-container rule.
fn harvest_child_state(
    old: Vec<TreeRow>,
    child_depth: usize,
) -> HashMap<String, (String, bool, Vec<TreeRow>)> {
    let mut saved: HashMap<String, (String, bool, Vec<TreeRow>)> = HashMap::new();
    let mut cur: Option<(String, String, bool, Vec<TreeRow>)> = None;
    for row in old {
        if row.depth == child_depth {
            if let Some((id, kind, ex, desc)) = cur.take() {
                saved.insert(id, (kind, ex, desc));
            }
            cur = Some((
                row.node.id.clone(),
                row.node.kind.clone(),
                row.expanded,
                Vec::new(),
            ));
        } else if let Some((_, _, _, desc)) = cur.as_mut() {
            desc.push(row);
        }
    }
    if let Some((id, kind, ex, desc)) = cur.take() {
        saved.insert(id, (kind, ex, desc));
    }
    saved
}

/// The direct children (at `child_depth`) of the run `rows[lo..hi]` in order, and the place among them of the one whose subtree
/// holds row `sel`; `None` when `sel` is outside the run. Taken before a refresh replaces the run, so that a selected row that
/// leaves the tree can be given to the row that stands in its place (`heir`).
fn children_around(rows: &[TreeRow], lo: usize, hi: usize, child_depth: usize, sel: usize) -> Option<(Vec<String>, usize)> {
    if sel < lo || sel >= hi {
        return None;
    }
    let order: Vec<String> = rows[lo..hi].iter().filter(|r| r.depth == child_depth).map(|r| r.node.id.clone()).collect();
    let at = rows[lo..=sel].iter().filter(|r| r.depth == child_depth).count().checked_sub(1)?;
    Some((order, at))
}

/// Where the cursor goes when its row left the tree: the child of the run that held it, when that child is still there (the
/// nearest surviving ancestor, whose own siblings are not the cursor's), else the next sibling that is still there (the row
/// that now stands in its place), else the previous sibling, else `None` and the caller falls back to the parent folder.
fn heir(around: &Option<(Vec<String>, usize)>, position: impl Fn(&str) -> Option<usize>) -> Option<usize> {
    let (order, at) = around.as_ref()?;
    position(&order[*at]).or_else(|| heir_sibling(order, *at, position))
}

fn heir_sibling(order: &[String], at: usize, position: impl Fn(&str) -> Option<usize>) -> Option<usize> {
    order[at + 1..].iter().chain(order[..at].iter().rev()).find_map(|id| position(id))
}

/// Rebuild a children run in the NEW reply's order, re-attaching each
/// surviving child's saved (expanded, descendants) — but only when the fresh
/// node is still a compatible container (same kind, has_children): an
/// expanded directory replaced by a same-named file arrives as a plain leaf,
/// never resurrecting ghost descendants.
fn rebuild_children_preserving(
    saved: &mut HashMap<String, (String, bool, Vec<TreeRow>)>,
    children: Vec<TreeNode>,
    child_depth: usize,
) -> Vec<TreeRow> {
    let mut rebuilt: Vec<TreeRow> = Vec::with_capacity(children.len());
    for c in children {
        let (expanded, desc) = match saved.remove(&c.id) {
            Some((kind, ex, desc)) if kind == c.kind && c.has_children => (ex, desc),
            _ => (false, Vec::new()),
        };
        rebuilt.push(TreeRow {
            node: c,
            depth: child_depth,
            expanded,
        });
        rebuilt.extend(desc);
    }
    rebuilt
}

/// Drop the incoming subtree rows of every id the user is currently showing
/// COLLAPSED, keeping (and re-collapsing) the container row itself. Applied
/// by whole-tree rebuild paths (set_flat) so a reply that races a user
/// collapse — the modules root Right-then-Left case — cannot reopen it
/// (codex review, round 3).
fn suppress_collapsed_subtrees(
    rows: Vec<TreeRow>,
    collapsed: &std::collections::HashSet<String>,
) -> Vec<TreeRow> {
    if collapsed.is_empty() {
        return rows;
    }
    let mut out: Vec<TreeRow> = Vec::with_capacity(rows.len());
    let mut skip_deeper: Option<usize> = None;
    for mut row in rows {
        if let Some(d) = skip_deeper {
            if row.depth > d {
                continue;
            }
            skip_deeper = None;
        }
        if collapsed.contains(&row.node.id) {
            row.expanded = false;
            skip_deeper = Some(row.depth);
        }
        out.push(row);
    }
    out
}

#[derive(Clone, Default)]
pub(in crate::ui) struct TreeView {
    rows: Vec<TreeRow>,
    selected: usize,
    /// Bumped on every CONTENT mutation (set_root / set_flat /
    /// apply_children). The nav-spill trigger compares it across frames to
    /// tell a USER cursor move (selected changed, content same) from a
    /// content change that MOVED the cursor under the user (initial async
    /// tree load, cursor restore, a refresh splicing rows above the
    /// cursor) — only the former arms the spill (codex review: the old
    /// first-frame-only boot suppression made startup spill
    /// timing-dependent).
    generation: u64,
}

impl TreeView {
    pub(in crate::ui) fn new() -> Self {
        Self {
            rows: Vec::new(),
            selected: 0,
            generation: 0,
        }
    }

    pub(in crate::ui) fn rows(&self) -> &[TreeRow] { &self.rows }
    pub(in crate::ui) fn selected(&self) -> usize { self.selected }
    pub(in crate::ui) fn generation(&self) -> u64 { self.generation }

    /// Put the cursor on row `idx`, which the caller found in `rows()`.
    pub(in crate::ui) fn select(&mut self, idx: usize) {
        self.selected = idx;
    }

    /// Put the cursor on row `n`, or the last row when the tree is shorter.
    pub(in crate::ui) fn select_clamped(&mut self, n: usize) {
        self.selected = n.min(self.rows.len().saturating_sub(1));
    }

    /// Mark each row of these ids that has children and shows collapsed as expanded, and say whether any was.
    pub(in crate::ui) fn mark_all_expanded(&mut self, ids: &[String]) -> bool {
        let mut any = false;
        for row in self.rows.iter_mut().filter(|r| r.node.has_children && !r.expanded && ids.contains(&r.node.id)) {
            row.expanded = true;
            any = true;
        }
        any
    }

    /// Mark the cursored row expanded at request time, so its children reply is accepted (`apply_children`).
    pub(in crate::ui) fn mark_selected_expanded(&mut self) {
        if let Some(r) = self.rows.get_mut(self.selected) {
            r.expanded = true;
        }
    }

    /// Mark the row with node id `id` expanded at request time.
    pub(in crate::ui) fn mark_expanded(&mut self, id: &str) {
        if let Some(r) = self.rows.iter_mut().find(|r| r.node.id == id) {
            r.expanded = true;
        }
    }

    /// Patch the root row's label (a restored Files tree shows the active row's current label).
    pub(in crate::ui) fn relabel_root(&mut self, root_id: &str, label: String) {
        if let Some(root) = self.rows.first_mut() {
            if root.node.id == root_id {
                root.node.label = label;
            }
        }
    }

    /// Capture the node id of the currently-selected row, if any. Used by
    /// row-mutating ops to re-anchor the cursor by node id across a
    /// wipe-and-refill so a transport reconnect / project.scan / stale
    /// tree.children reply doesn't kick the user back to row 0.
    fn selected_node_id(&self) -> Option<String> {
        self.rows.get(self.selected).map(|r| r.node.id.clone())
    }

    /// Replace the entire flat row list at once. Used by ops that
    /// deliver a fully-nested tree in one shot (today: `project.scan`)
    /// so the chrome doesn't have to walk `set_root` + per-level
    /// `apply_children` calls. Preserves the cursor on its previous node
    /// when that node is still present in the new rows; falls back to 0
    /// when the previously-cursored node is gone.
    pub(in crate::ui) fn set_flat(&mut self, rows: Vec<TreeRow>) {
        self.generation = self.generation.wrapping_add(1);
        let prev_id = self.selected_node_id();
        let prev_selected = self.selected;
        let prev_len = self.rows.len();
        // Whole-tree rebuilds must not reopen what the user closed: every
        // container currently showing collapsed keeps its collapse, its
        // incoming subtree dropped (the next expand re-fetches). Covers the
        // Right-then-Left-before-reply race on rebuild-path roots (codex
        // review, round 3).
        let collapsed: std::collections::HashSet<String> = self
            .rows
            .iter()
            .filter(|r| r.node.has_children && !r.expanded)
            .map(|r| r.node.id.clone())
            .collect();
        self.rows = suppress_collapsed_subtrees(rows, &collapsed);
        self.selected = prev_id
            .as_deref()
            .and_then(|id| self.rows.iter().position(|r| r.node.id == id))
            .unwrap_or(0);
        // Below the log's level, as `set_root`'s.
        tracing::debug!(
            prev_id = ?prev_id,
            prev_selected,
            prev_len,
            new_selected = self.selected,
            new_len = self.rows.len(),
            "TreeView::set_flat"
        );
    }

    /// Re-seed the view from a `tree.root` reply. Preserves the cursor on
    /// its previous node when that node is still present under the new
    /// root; falls back to 0 when the previously-cursored node is gone
    /// (different root, deleted, etc.).
    pub(in crate::ui) fn set_root(&mut self, root: TreeNode, children: Vec<TreeNode>) {
        self.generation = self.generation.wrapping_add(1);
        let prev_id = self.selected_node_id();
        let prev_selected = self.selected;
        let prev_len = self.rows.len();
        // Re-seeding the SAME root (Sessions-mode refresh, enter-mode
        // refreshes) is a merge, not a wipe (codex review, round 3):
        // surviving children keep their expansion + shown descendants — so
        // a workspace.list reply racing a session-row expand no longer
        // clears the request-time expanded mark (which made the following
        // panes reply drop) — and a user-collapsed root STAYS collapsed
        // (children dropped; the next expand re-fetches). A DIFFERENT root
        // id is a genuine re-seed (workspace switch): fresh rows.
        let same_root = self
            .rows
            .first()
            .map(|r| r.node.id == root.id)
            .unwrap_or(false);
        let root_collapsed = same_root && !self.rows[0].expanded;
        let around = if same_root { children_around(&self.rows, 1, self.rows.len(), 1, self.selected) } else { None };
        let mut saved = if same_root {
            let old: Vec<TreeRow> = self.rows.drain(1..).collect();
            harvest_child_state(old, 1)
        } else {
            HashMap::new()
        };
        // The root is open unless the USER closed it. An EMPTY listing is
        // still an open folder: seeding it collapsed made a fresh/empty
        // project deaf to every live refresh (`refresh_tree_dir_if_expanded`
        // and `apply_children` both require an expanded parent), and the
        // same-root re-seed above then inherited that collapse forever —
        // the first files created in a new project never appeared until a
        // manual expand (reported 2026-09-14).
        let mut rows = vec![TreeRow {
            expanded: !root_collapsed,
            node: root,
            depth: 0,
        }];
        if !root_collapsed {
            rows.extend(rebuild_children_preserving(&mut saved, children, 1));
        }
        self.rows = rows;
        self.selected = prev_id
            .as_deref()
            .and_then(|id| self.rows.iter().position(|r| r.node.id == id))
            .or_else(|| heir(&around, |id| self.rows.iter().position(|r| r.node.id == id)))
            .unwrap_or(0);
        // Below the log's level: a window lists its sessions again every 2 to 3 s while a job writes a widget.
        tracing::debug!(
            prev_id = ?prev_id,
            prev_selected,
            prev_len,
            new_selected = self.selected,
            new_len = self.rows.len(),
            "TreeView::set_root"
        );
    }

    /// Merge the fresh children of `parent_id` into the flat list: the
    /// parent's listing is replaced (new names appear, vanished names drop,
    /// order follows the reply), but every surviving child that was
    /// expanded — and is still a compatible container — keeps its expansion
    /// AND its previously-shown descendant rows. Preserves the cursor on
    /// its previous node by node-id lookup — with the merge, a cursor on a
    /// NESTED node under a surviving child now survives refreshes too; only
    /// a cursor whose node truly vanished falls back to the parent row.
    ///
    /// Contract change (codex review): this NEVER expands the parent. A
    /// reply for a collapsed parent is dropped, so intentional expands mark
    /// their row `expanded` at REQUEST time; background refreshes can then
    /// never reopen something the user closed.
    pub(in crate::ui) fn apply_children(&mut self, parent_id: &str, children: Vec<TreeNode>) {
        let Some((pidx, pdepth)) = self.rows.iter().enumerate().find_map(|(i, r)| {
            if r.node.id == parent_id {
                Some((i, r.depth))
            } else {
                None
            }
        }) else {
            tracing::debug!(%parent_id, "tree.children reply for unknown parent — ignoring");
            return;
        };
        // A reply for a parent the user has since COLLAPSED is dropped
        // (codex review, collapse-race): apply_children no longer force-
        // opens anything. Every INTENTIONAL expand marks its row expanded
        // at request time (try_expand_selected / the reveal ancestor walk),
        // so a collapsed parent here means a background refresh raced a
        // user collapse — honoring the collapse wins; the listing is
        // re-fetched fresh on the next expand anyway. Gate BEFORE the
        // spill generation bump: a dropped reply changes no content.
        if !self.rows[pidx].expanded {
            tracing::debug!(%parent_id, "tree.children reply for collapsed parent — dropping");
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        let prev_id = self.selected_node_id();
        let mut end = pidx + 1;
        while end < self.rows.len() && self.rows[end].depth > pdepth {
            end += 1;
        }
        let around = children_around(&self.rows, pidx + 1, end, pdepth + 1, self.selected);
        // MERGE, don't wipe (2026-08-18 regression fix): the old drain-and-
        // reinsert collapsed every expanded subtree under the parent and
        // kicked a nested cursor to the parent row. Harmless while the
        // watcher path was mostly dead (the wrong-root bug dropped its
        // events), it became a live grenade once PR #101 made events flow:
        // any root-level file event — editor temp-file churn included —
        // reset the whole nav (a reported problem,
        // caught in the receipt log). Now: save each departing direct
        // child's (kind, expanded, descendant rows), rebuild in the NEW
        // children's order, and re-attach the saved subtree under every
        // surviving id. Vanished children's subtrees drop; new children
        // arrive collapsed; a cursor on a surviving nested node keeps its
        // node (re-anchored by id below).
        let old: Vec<TreeRow> = self.rows.drain((pidx + 1)..end).collect();
        let child_depth = pdepth + 1;
        let mut saved = harvest_child_state(old, child_depth);
        let rebuilt = rebuild_children_preserving(&mut saved, children, child_depth);
        let tail = self.rows.split_off(pidx + 1);
        self.rows.extend(rebuilt);
        self.rows.extend(tail);
        let prev_selected = self.selected;
        // A cursor whose row left the listing (deleted here or by another program, or inside a folder that was) goes to the
        // row that now stands in its place, else the one before it, else the parent folder.
        self.selected = prev_id
            .as_deref()
            .and_then(|id| self.rows.iter().position(|r| r.node.id == id))
            .or_else(|| heir(&around, |id| self.rows.iter().position(|r| r.node.id == id)))
            .unwrap_or(pidx);
        tracing::info!(
            parent_id,
            prev_id = ?prev_id,
            prev_selected,
            pidx,
            new_selected = self.selected,
            new_len = self.rows.len(),
            "TreeView::apply_children"
        );
    }

    pub(in crate::ui) fn move_down(&mut self) {
        if self.selected + 1 < self.rows.len() {
            self.selected += 1;
        }
    }

    pub(in crate::ui) fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    /// Try to collapse the currently-selected row in place. Returns true if
    /// anything happened, so callers can decide whether `Left` should fall
    /// through to "move to parent" instead.
    pub(in crate::ui) fn collapse_selected(&mut self) -> bool {
        let idx = self.selected;
        if idx >= self.rows.len() || !self.rows[idx].expanded {
            return false;
        }
        let depth = self.rows[idx].depth;
        let mut end = idx + 1;
        while end < self.rows.len() && self.rows[end].depth > depth {
            end += 1;
        }
        self.rows.drain((idx + 1)..end);
        self.rows[idx].expanded = false;
        true
    }

    /// Index of the row whose subtree contains the current selection, if any.
    /// O(n) walk back to the first row at a strictly-lesser depth.
    pub(in crate::ui) fn parent_of_selected(&self) -> Option<usize> {
        let idx = self.selected;
        if idx == 0 {
            return None;
        }
        let depth = self.rows[idx].depth;
        if depth == 0 {
            return None;
        }
        (0..idx).rev().find(|&i| self.rows[i].depth < depth)
    }
}

/// Render one TreeRow as a single chrome line: cursor caret, depth indent,
/// disclosure char, label, optional pin sigil. Width is fixed-cell ASCII so
/// the per-row run-length stays predictable for the chrome backend's text
/// projection. `pinned` adds a ` ★` suffix so the user can spot the pinned
/// node even when the cursor is elsewhere; the cell-count stays ASCII so
/// no chrome layout math breaks.
pub(in crate::ui) fn format_tree_row(row: &TreeRow, selected: bool, pinned: bool) -> String {
    let caret = if selected { '>' } else { ' ' };
    let disclosure = if row.node.has_children {
        if row.expanded {
            'v'
        } else {
            '>'
        }
    } else {
        '.'
    };
    let indent = "  ".repeat(row.depth);
    let suffix = if pinned { " *" } else { "" };
    format!("{caret} {indent}{disclosure} {}{suffix}", row.node.label)
}

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;
