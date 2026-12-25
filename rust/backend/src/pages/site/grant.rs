//! A grant with a reply scope or the shared right gives both to its entry document alone: the path the open named (a
//! folder URL and its index are one entry). Every other document served under it is sandboxed, as an embed is, so it has
//! an opaque origin and none of the grant's authority. A grant with a right is served on the prefix server's rights
//! listener and every other on its plain one: two ports are two origins, so no plain page shares an entry's.

use super::*;
use sot_protocol::{PageSlot, ReplyScope};

pub(super) struct Grant {
    pub site: Arc<Site>,
    /// The entry document's path; `None` for a grant with neither right, which has no entry.
    entry: Option<String>,
    scope: ReplyScope,
    shared: bool,
    /// Served sandboxed (`SANDBOX_HEADERS`): the framed page has an opaque origin.
    embed: bool,
    place: Place,
}

/// The place in its window a grant is held for. A window holds one grant for each place but `Open`, outside the eviction
/// queue. The type is pages' own and not the wire's `PageSlot`, since no request names the last place.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::pages) enum Place {
    /// An ordinary open, one of the window's `SITES_PER_WINDOW`.
    Open,
    /// The wire's two slots.
    HomeBase,
    Preview,
    /// The release's own Projects page (`grant_projects_page`).
    Projects,
}

impl From<PageSlot> for Place {
    fn from(slot: PageSlot) -> Self {
        match slot {
            PageSlot::None => Self::Open,
            PageSlot::HomeBase => Self::HomeBase,
            PageSlot::Preview => Self::Preview,
        }
    }
}

impl Grant {
    pub fn ordinary(site: Arc<Site>) -> Self {
        Self { site, entry: None, scope: ReplyScope::None, shared: false, embed: false, place: Place::Open }
    }

    pub fn new(site: Site, entry: &str, scope: ReplyScope, shared: bool) -> Self {
        let entry = holds_right(&scope, shared).then(|| entry_path(entry));
        Self { entry, scope, shared, ..Self::ordinary(Arc::new(site)) }
    }

    pub fn at(self, place: Place) -> Self { Self { place, ..self } }

    pub fn place(&self) -> Place { self.place }

    /// Made for the same page, authority and files: what an open for a place compares to keep the URL it already answered.
    pub fn same_as(&self, other: &Self) -> bool {
        (self.place, &self.entry, &self.scope, self.shared) == (other.place, &other.entry, &other.scope, other.shared)
            && self.site.same_roots(&other.site)
    }

    /// The ordinary grant of a page another page shows in a frame.
    pub fn embedded(site: Site) -> Self { Self { embed: true, ..Self::ordinary(Arc::new(site)) } }

    /// Every document of it is a page another page shows in a frame.
    pub fn is_embed(&self) -> bool { self.embed }

    /// Whether the listener that asked for this grant may serve it: a grant with a right belongs to the rights listener,
    /// one with neither to the plain one, and an embed to either, since it is asked for at its caller's address.
    pub fn serves_on(&self, rights_listener: bool) -> bool {
        self.embed || self.entry.is_some() == rights_listener
    }

    /// How the document at `path` is served: `Some` with its reply scope and shared right when it is served plainly (the
    /// entry has the grant's own; any document of a grant with neither has none), and `None` when it is sandboxed with
    /// neither right: every document of an embed, and every document but the entry of a grant with a right.
    pub fn serve_at(&self, path: &str) -> Option<(ReplyScope, bool)> {
        if self.embed {
            return None;
        }
        match &self.entry {
            None => Some((ReplyScope::None, false)),
            Some(entry) if *entry == entry_path(path) => Some((self.scope.clone(), self.shared)),
            Some(_) => None,
        }
    }
}

/// Whether a grant with this reply scope and shared right holds a right at all, which decides its listener.
pub fn holds_right(scope: &ReplyScope, shared: bool) -> bool {
    *scope != ReplyScope::None || shared
}

fn entry_path(path: &str) -> String {
    let path = path.trim_start_matches('/');
    if path.is_empty() || path.ends_with('/') { format!("{path}index.html") } else { path.into() }
}
