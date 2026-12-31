//! Where the view stands between pages, and what moves it: pure, so the rule is tested without GTK. The view itself
//! (mapping, moving, the timers) is `Live`'s, which does what each call here answers.

use std::time::Duration;

use webkit2gtk::LoadEvent;

use crate::rules::BLANK;

/// Where the view stands for the person. WebKitGTK draws nothing while its widget is unmapped and paints the last frame it
/// received when it is mapped again, so a view that is hidden and given the next page would show the page it left for as
/// long as the next page takes to draw. Between pages the view is therefore kept mapped, where no part of it is on the
/// window, so the engine goes on drawing, and moved in only when the page it was given has drawn. A view never shown has no such
/// frame, but WebKit's white where it is mapped before its page has drawn, so it waits too.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stand {
    /// Hidden by `Hide`, under a dialog or a drawer, say, on a page it keeps: the window is unmapped and WebKit draws
    /// nothing, so the page is slowed.
    Unmapped,
    /// Its page on the way, from the address given to a hidden view until that page has drawn: mapped, at a place where no part of
    /// it is on the window, so the engine goes on drawing; or, until the document of a first page has come, unmapped.
    Parked,
    /// Mapped in the window's rectangle.
    Shown,
}

/// How far the page the view was last given has come, from the engine's own events: the `Committed` and the `Finished` of a load
/// whose main resource is the address given, and then the first draw of its widget, which carries the page's frame. The engine
/// marks no load as the one asked for: the empty page's `Finished` can arrive after the next page was asked for, and report
/// that page's address as the view's. Only the main resource the engine holds says whose it is, and the empty page has
/// none.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
enum Step {
    Given,
    /// Its document is coming in.
    Come,
    Finished,
    Drawn,
    /// It is mapped again at another size: the first draw is of the frame WebKit holds, at the size before.
    Old,
}

/// The longest a view stays parked once a document has come: a page that never finishes loading (an image that is
/// never answered) is then moved in as far as it has come if a show asks, and is unmapped, as a settled view is, if none does. A
/// document that has not come has no bound: there is nothing of the page to show.
pub(super) const PARK_BOUND: Duration = Duration::from_secs(2);

/// The longest a view's first page waits for its draw once it has loaded: on some computers none follows. Of a later page's, which waits
/// for its draw to `PARK_BOUND`, the view could show the page it left. And the longest a page shown at another size waits for its draw at that.
pub(super) const FIRST_DRAW: Duration = Duration::from_millis(300);

/// Where a parked view is: the rectangle given, moved to this row, which no window of 30000 pixels or fewer reaches.
pub(super) const PARKED_Y: i32 = 30000;

/// Whether loading `target` where the view holds `current` is a move inside the page held, which WebKit does with no load
/// and so with no event to await: the same address but for a fragment, and a fragment that is new (the same address with
/// the same fragment is a load, and the page loads again).
pub(super) fn same_document(current: &str, target: &str) -> bool {
    let (Ok(mut current), Ok(mut target)) = (url::Url::parse(current), url::Url::parse(target)) else { return false };
    let moves = target.fragment().is_some() && target.fragment() != current.fragment();
    current.set_fragment(None);
    target.set_fragment(None);
    moves && current == target
}

/// `url` as a page's own load may carry it: without its fragment, since an address given a new one while its document is on the way is
/// the same page.
fn address(url: &str) -> Option<url::Url> {
    let mut url = url::Url::parse(url).ok()?;
    url.set_fragment(None);
    Some(url)
}

/// What a `Show` does to the view.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Show {
    /// Map it in its rectangle.
    Map,
    /// Nothing yet: it moves in when its page has drawn.
    Wait,
    /// Map it out of the window: it moves in when its page has drawn at its new size, or with this ticket after `FIRST_DRAW`.
    Draw(u64),
}

/// What a load event does to a parked view.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Came {
    /// Map it out of the window: the document of its first page has come. Mapped as its address was given, its first draw would wait
    /// 0.5 s, with the whole helper, for WebKit's web process to start.
    pub map: bool,
    /// Settle it with this ticket after this long.
    pub settle: Option<(u64, Duration)>,
}

/// What a settle does to the view.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Settle {
    Nothing,
    MoveIn,
    Unmap,
}

pub(super) struct Parking {
    stand: Stand,
    /// Which of the addresses given the view held when it was first mapped, `None` before: from then on WebKit has a frame that it would
    /// paint again when the view is mapped.
    first: Option<u64>,
    /// What the page last given is called, and how far its load has come: the address given, the engine's own spelling of it (which writes
    /// some characters another way than the `url` crate), and the addresses its load was redirected to.
    names: Vec<url::Url>,
    step: Step,
    /// A `Show` waits for the page given: the view is moved in when it has drawn, or at `PARK_BOUND`.
    asked: bool,
    /// Counts the addresses given: a bound or a settle queued for an earlier one does nothing.
    gives: u64,
}

impl Parking {
    pub(super) fn new() -> Self {
        Parking { stand: Stand::Unmapped, first: None, names: Vec::new(), step: Step::Given, asked: false, gives: 0 }
    }

    pub(super) fn stand(&self) -> Stand {
        self.stand
    }

    /// `resized` says that the view's page was last drawn at another size: WebKit draws none while it is unmapped, and at the map first the
    /// frame it holds, over a part of the rectangle, the rest black.
    pub(super) fn show(&mut self, resized: bool) -> Show {
        match self.stand {
            Stand::Unmapped if resized => {
                (self.stand, self.step, self.asked) = (Stand::Parked, Step::Old, true);
                self.gives += 1;
                Show::Draw(self.gives)
            }
            // a parked view waits for the page it was given
            Stand::Parked => {
                self.asked = true;
                Show::Wait
            }
            Stand::Unmapped | Stand::Shown => {
                self.stand = Stand::Shown;
                Show::Map
            }
        }
    }

    /// Whether to unmap the view now. A parked view stays where it is until its page has drawn, and is then unmapped,
    /// hidden as a covered page is.
    pub(super) fn hide(&mut self) -> bool {
        match self.stand {
            Stand::Parked => {
                self.asked = false;
                false
            }
            Stand::Unmapped | Stand::Shown => {
                self.stand = Stand::Unmapped;
                true
            }
        }
    }

    /// `url` is given to the view, which tells its address as `spelled` right after: its load is awaited, and a view that is out of the
    /// window is parked, since what WebKit holds of the page it had is drawn first when the view is mapped. Whether to map it, out of
    /// the window: not one never mapped, which waits for its first page's document as it is.
    pub(super) fn give(&mut self, url: &str, spelled: Option<&str>) -> bool {
        let given = address(url);
        // the same address again is the same page
        let again = given.as_ref().is_some_and(|g| self.names.contains(g));
        let before = if again { Vec::new() } else { std::mem::take(&mut self.names) };
        self.names.extend(given.filter(|_| !again));
        // at times the view still tells the address of the page before, or the empty page's
        let spelled = spelled.and_then(address).filter(|s| !before.contains(s) && Some(s) != address(BLANK).as_ref());
        self.names.extend(spelled.filter(|s| !self.names.contains(s)));
        self.step = Step::Given;
        self.gives += 1;
        if self.stand != Stand::Unmapped {
            return false;
        }
        self.stand = Stand::Parked;
        self.asked = false;
        self.first.is_some()
    }

    /// A load event of the engine; `now` is the address the view holds, and `resource` the address of the main resource it
    /// holds, which is the page's after it commits and none for the empty page. A redirect of the load in flight makes
    /// its new address one the page's own load may carry. A `Finished` with no `Committed` before it is the end of a load that another
    /// replaced, a new fragment of the page's own address among them. A document that is not known here as the page's sets the bound where
    /// the view tells its address, so the view comes late and not never: the page under another name, or one that the page left has gone on
    /// to by itself. One that comes after the next address was asked for tells that one.
    pub(super) fn load(&mut self, event: LoadEvent, now: Option<&str>, resource: Option<&str>) -> Came {
        let (now, resource) = (now.and_then(address), resource.and_then(address));
        if event == LoadEvent::Redirected {
            self.names.extend(now.clone());
        }
        let ours = match &resource {
            Some(r) => self.names.contains(r),
            None => self.names.first() == address(BLANK).as_ref(),
        };
        let after = match event {
            LoadEvent::Committed if ours && self.step == Step::Given => {
                self.step = Step::Come;
                PARK_BOUND
            }
            LoadEvent::Committed if !ours && resource.is_some() && now == resource => PARK_BOUND,
            LoadEvent::Finished if ours && self.step == Step::Come && resource.is_some() => {
                self.step = Step::Finished;
                if self.first != Some(self.gives) {
                    return Came::default();
                }
                FIRST_DRAW
            }
            _ => return Came::default(),
        };
        if self.stand != Stand::Parked {
            return Came::default();
        }
        let map = self.first.is_none();
        self.first.get_or_insert(self.gives);
        Came { map, settle: Some((self.gives, after)) }
    }

    /// WebKit's widget drew: the first draw after the page's load finished holds the page's frame. A parked view is then
    /// settled in the next turn of the loop, never from the draw itself; the ticket is the address it is settled for.
    pub(super) fn drew(&mut self) -> Option<u64> {
        if self.step != Step::Finished {
            if self.step == Step::Old {
                self.step = Step::Finished;
            }
            return None;
        }
        self.step = Step::Drawn;
        (self.stand == Stand::Parked).then_some(self.gives)
    }

    /// The page given with `ticket` has drawn, or its bound has come: into the window's rectangle if a show asked, and
    /// otherwise unmapped, where a page that is wanted later is kept. Nothing for an address given since.
    pub(super) fn settle(&mut self, ticket: u64) -> Settle {
        if self.stand != Stand::Parked || self.gives != ticket {
            return Settle::Nothing;
        }
        if std::mem::take(&mut self.asked) {
            self.stand = Stand::Shown;
            Settle::MoveIn
        } else {
            self.stand = Stand::Unmapped;
            Settle::Unmap
        }
    }
}

#[cfg(test)]
#[path = "parking_tests.rs"]
mod tests;
