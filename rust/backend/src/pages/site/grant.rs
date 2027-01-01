//! A grant with a reply scope or the shared right gives both to its entry document alone: the path the open named (a
//! folder URL and its index are one entry). Every other document served under it is sandboxed, as an embed is, so it has
//! an opaque origin and none of the grant's authority. A grant with a right is served on the prefix server's rights
//! listener and every other on its plain one: two ports are two origins, so no plain page shares an entry's.

use super::links::{Refusal, Stamp};
use super::*;
use sot_protocol::{PageSlot, ReplyScope};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) struct Grant {
    pub site: Arc<Site>,
    /// The entry document's path; `None` for a grant with neither right, which has no entry.
    entry: Option<String>,
    scope: ReplyScope,
    shared: bool,
    /// Shown in a frame of another page: each of its documents is served sandboxed, so it has an opaque origin.
    framed: Option<Framed>,
    place: Place,
    pub(super) served: Mutex<Served>,
    /// How often the files of a preview's grant were found to be others than it had served (`look`).
    changes: AtomicU64,
    /// Held by the one look under way at the files of a preview's page but its own.
    looking: tokio::sync::Mutex<()>,
}

/// What a question's page, or the preview's pages, were made of as their address served it: each path asked for, with how its file stood as it
/// was opened, or none where there was no file to serve. `None` where that cannot be told: a file stood otherwise at a later ask, or came past
/// `SERVED_FILES`, or was changed too lately for its next change to show; and for every other grant.
type Served = Option<BTreeMap<String, Option<Stamp>>>;

/// The most files of a page that are kept.
const SERVED_FILES: usize = 256;

/// How an opened file stands, `Some(None)` where there was none to open; `None` where it does not say.
fn stood(opened: &std::result::Result<(std::fs::File, PathBuf), Refusal>) -> Option<Option<Stamp>> {
    match opened {
        Ok((file, _)) => Some(Some(Stamp::of(&file.metadata().ok()?)?)),
        Err(_) => Some(None),
    }
}

/// What a grant that another page shows in its frames holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Framed {
    /// A question's page (`SANDBOX_HEADERS`).
    Page,
    /// The pages and pictures of a folder's widgets, which reach nothing but that folder's files (`room_headers`).
    Widgets,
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
    /// The release's own Projects page and its Widgets page (`grant_release_page`).
    Projects,
    Widgets,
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
        Self { site, entry: None, scope: ReplyScope::None, shared: false, framed: None, place: Place::Open, served: Mutex::new(None), changes: AtomicU64::new(0), looking: tokio::sync::Mutex::new(()) }
    }

    pub fn new(site: Site, entry: &str, scope: ReplyScope, shared: bool) -> Self {
        let entry = holds_right(&scope, shared).then(|| entry_path(entry));
        Self { entry, scope, shared, ..Self::ordinary(Arc::new(site)) }
    }

    pub fn at(self, place: Place) -> Self {
        Self { place, served: Mutex::new((place == Place::Preview).then(BTreeMap::new)), ..self }
    }

    pub fn place(&self) -> Place { self.place }

    /// Made for the same page, authority and files: what an open for a place compares to keep the URL it already answered.
    pub fn same_as(&self, other: &Self) -> bool {
        (self.place, &self.entry, &self.scope, self.shared) == (other.place, &other.entry, &other.scope, other.shared)
            && self.site.same_roots(&other.site)
    }

    /// The ordinary grant of what another page shows in a frame.
    pub fn framed(site: Site, framed: Framed) -> Self {
        let served = Mutex::new((framed == Framed::Page).then(BTreeMap::new));
        Self { framed: Some(framed), served, ..Self::ordinary(Arc::new(site)) }
    }

    /// Open the file `path` names, and of a question's page and the preview's keep how it stood. That is before a byte of it is sent, so one
    /// written or replaced meanwhile stands otherwise later. Of the preview's, what a script reads `by_script` is not kept: a page that
    /// reads live data shows what it read itself. And a file just written is kept there: a page is mostly looked at as it was made, and only a
    /// second write of the same length in one step of the file system's clock goes unseen. May block.
    pub fn open(&self, path: &str, by_script: bool) -> std::result::Result<(std::fs::File, PathBuf), Refusal> {
        let before = SystemTime::now();
        let opened = resolve_and_open(&self.site, path);
        let preview = self.place == Place::Preview;
        if self.framed == Some(Framed::Page) || preview && !by_script {
            let now = stood(&opened).filter(|file| preview || file.is_none_or(|stamp| stamp.settled(before)));
            let mut served = self.served.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(files) = served.as_mut() {
                let kept = match (files.get(path), now) {
                    (Some(was), Some(now)) => *was == now,
                    (None, Some(now)) if files.len() < SERVED_FILES => files.insert(path.into(), now).is_none(),
                    _ => false,
                };
                if !kept {
                    *served = None;
                }
            }
        }
        opened
    }

    /// Whether `page` was served here, and it and every other file asked for stand as they did then: a file that was not there still is
    /// not. No file is read. Files that cannot all be looked at in the time `within` are taken for changed. May block, for that time and one
    /// file's opening at the most.
    pub fn as_served(&self, page: &str, within: Duration) -> bool {
        let Some(files) = self.served.lock().unwrap_or_else(|p| p.into_inner()).clone() else { return false };
        let until = std::time::Instant::now() + within;
        files.get(page).is_some_and(Option::is_some)
            && files.iter().all(|(path, was)| std::time::Instant::now() < until && self.stands_as(path, *was))
    }

    fn stands_as(&self, path: &str, was: Option<Stamp>) -> bool {
        sot_platform::hold_point!("pages.look", format!("{}/{path}", self.site.url_root.display()));
        stood(&resolve_and_open(&self.site, path)) == Some(was)
    }

    /// How the preview's pages of this grant stand: a number that is another once a look found a file served here to be another.
    pub fn stands(&self) -> u64 { self.changes.load(Ordering::Relaxed) }

    /// Look whether what the preview's page `page`, asked for now, was loaded with is as it was served, its own file first. Where a file is
    /// another, or that cannot be told (`Served`), the number is raised and what was served forgotten: the window loads the page anew, and each
    /// `other` page it keeps of this grant at its return. So it is for a page not served yet where the window keeps no other: what the one
    /// before it was made of is of no more use. May block for as long as the file system takes; one look at the other files runs at a time, so
    /// a file system that does not answer holds one thread, however often the page is asked for meanwhile.
    pub fn look(&self, page: &str, others: bool) {
        let told = self.stands();
        let files = self.served.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let stand = match files {
            None => false,
            Some(files) if !files.contains_key(page) => others,
            Some(files) => self.stands_as(page, files[page]) && {
                let Ok(_one) = self.looking.try_lock() else { return };
                files.iter().all(|(path, was)| path == page || self.stands_as(path, *was))
            },
        };
        let mut served = self.served.lock().unwrap_or_else(|p| p.into_inner());
        // a page loaded anew while this look ran is of files it did not look at
        if !stand && self.changes.compare_exchange(told, told + 1, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
            *served = Some(BTreeMap::new());
        }
    }

    /// What its documents are to the page that frames them; `None` for a grant that is opened by itself.
    pub fn is_framed(&self) -> Option<Framed> { self.framed }

    /// Whether the listener that asked for this grant may serve it: a grant with a right belongs to the rights listener,
    /// one with neither to the plain one, and a framed one to either, since it is asked for at its caller's address.
    pub fn serves_on(&self, rights_listener: bool) -> bool {
        self.framed.is_some() || self.entry.is_some() == rights_listener
    }

    /// How the document at `path` is served: `Some` with its reply scope and shared right when it is served plainly (the
    /// entry has the grant's own; any document of a grant with neither has none), and `None` when it is sandboxed with
    /// neither right: every document of a framed grant, and every document but the entry of a grant with a right.
    pub fn serve_at(&self, path: &str) -> Option<(ReplyScope, bool)> {
        if self.framed.is_some() {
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
