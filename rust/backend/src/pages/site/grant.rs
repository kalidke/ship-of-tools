//! Reply authority belongs to one entry, independently of the site's file roots, unless the grant has the shared right:
//! that belongs to the whole grant, and carries the scope to every document of the site folder. Only a prefix grant has it. An embed grant is served sandboxed.

use super::*;
use sot_protocol::{PageSlot, ReplyScope};

pub(super) struct Grant {
    pub site: Arc<Site>,
    entry: String,
    scope: ReplyScope,
    shared: bool,
    /// Served with `Content-Security-Policy: sandbox allow-scripts`: the framed page has an opaque origin.
    embed: bool,
    navigation_secret: Option<String>,
    /// The place in its window this grant is held for; a window holds one grant for each slot, outside the eviction queue.
    slot: PageSlot,
}

impl Grant {
    pub fn ordinary(site: Arc<Site>) -> Self {
        Self { site, entry: String::new(), scope: ReplyScope::None, shared: false, embed: false, navigation_secret: None, slot: PageSlot::None }
    }

    pub fn new(site: Site, entry: &str, scope: ReplyScope, shared: bool) -> Option<Self> {
        if scope == ReplyScope::None {
            return Some(Self { shared, ..Self::ordinary(Arc::new(site)) });
        }
        Some(Self {
            site: Arc::new(site), entry: entry_path(entry), scope, shared, embed: false,
            navigation_secret: Some(random_token()?), slot: PageSlot::None,
        })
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

    pub fn is_embed(&self) -> bool { self.embed }

    pub fn is_shared(&self) -> bool { self.shared }

    /// The reply scope at `path`: the entry's own, and every document of the site folder when the grant has the shared
    /// right (`in_site`, which the caller decides from the resolved path), so a page of the home page's site keeps it
    /// where it moves among its documents.
    pub fn scope_at(&self, path: &str, in_site: bool) -> ReplyScope {
        if in_site || entry_path(path) == self.entry { self.scope.clone() } else { ReplyScope::None }
    }

    pub fn is_direct(&self) -> bool { self.scope != ReplyScope::None }

    pub fn navigation_secret(&self) -> Option<&str> { self.navigation_secret.as_deref() }

    pub fn is_navigation_secret(&self, secret: &str) -> bool {
        self.navigation_secret().is_some_and(|key| ct_eq(key.as_bytes(), secret.as_bytes()))
    }
}

fn entry_path(path: &str) -> String {
    let path = path.trim_start_matches('/');
    if path.is_empty() || path.ends_with('/') { format!("{path}index.html") } else { path.into() }
}

/// Preserve the page's other query parameters when replacing its pool capability.
pub(super) fn navigation_target(target: &str, secret: &str) -> String {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut parts: Vec<_> = query.split('&').filter(|part| {
        !part.is_empty() && !percent_decode(part.split('=').next().unwrap_or("")).eq_ignore_ascii_case("secret")
    }).collect();
    let key = format!("secret={secret}");
    parts.push(&key);
    format!("{path}?{}", parts.join("&"))
}
