//! A grant with a reply scope or the shared right gives both to its entry document alone: the path the open named (a
//! folder URL and its index are one entry). Every other document served under it is sandboxed, as an embed is, so it has
//! an opaque origin and none of the grant's authority.

use super::*;
use sot_protocol::{PageSlot, ReplyScope};

pub(super) struct Grant {
    pub site: Arc<Site>,
    /// The entry document's path; empty for a grant with neither right, which has no entry.
    entry: String,
    scope: ReplyScope,
    shared: bool,
    /// Served with `Content-Security-Policy: sandbox allow-scripts`: the framed page has an opaque origin.
    embed: bool,
    /// The place in its window this grant is held for; a window holds one grant for each slot, outside the eviction queue.
    slot: PageSlot,
}

impl Grant {
    pub fn ordinary(site: Arc<Site>) -> Self {
        Self { site, entry: String::new(), scope: ReplyScope::None, shared: false, embed: false, slot: PageSlot::None }
    }

    pub fn new(site: Site, entry: &str, scope: ReplyScope, shared: bool) -> Self {
        let entry = if scope != ReplyScope::None || shared { entry_path(entry) } else { String::new() };
        Self { entry, scope, shared, ..Self::ordinary(Arc::new(site)) }
    }

    pub fn in_slot(self, slot: PageSlot) -> Self { Self { slot, ..self } }

    pub fn slot(&self) -> PageSlot { self.slot }

    /// Made for the same page, authority and files: what a slot open compares to keep the URL it already answered.
    pub fn same_as(&self, other: &Self) -> bool {
        (self.slot, &self.entry, &self.scope, self.shared) == (other.slot, &other.entry, &other.scope, other.shared)
            && self.site.same_roots(&other.site)
    }

    /// The ordinary grant of a page another page shows in a frame.
    pub fn embedded(site: Site) -> Self { Self { embed: true, ..Self::ordinary(Arc::new(site)) } }

    fn has_rights(&self) -> bool { self.scope != ReplyScope::None || self.shared }

    /// The reply scope and the shared right of the document at `path`: the grant's own at the entry, none anywhere else.
    pub fn rights_at(&self, path: &str) -> (ReplyScope, bool) {
        if self.has_rights() && entry_path(path) == self.entry { (self.scope.clone(), self.shared) } else { (ReplyScope::None, false) }
    }

    /// Whether the document at `path` is served sandboxed: every document of an embed, and every document but the entry
    /// of a grant with a right.
    pub fn sandboxed_at(&self, path: &str) -> bool {
        self.embed || (self.has_rights() && entry_path(path) != self.entry)
    }
}

fn entry_path(path: &str) -> String {
    let path = path.trim_start_matches('/');
    if path.is_empty() || path.ends_with('/') { format!("{path}index.html") } else { path.into() }
}
