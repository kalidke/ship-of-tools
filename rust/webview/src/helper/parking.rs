//! Where the view stands between pages, and what moves it: pure, so the rule is tested without GTK. The view itself
//! (mapping, moving, the timers) is `Live`'s, which does what each call here answers.

use std::time::Duration;

use webkit2gtk::LoadEvent;

/// Where the view stands for the person. WebKitGTK draws nothing while its widget is unmapped and paints the last frame it
/// received when it is mapped again, so a view that is hidden and given the next page would show the page it left for as
/// long as the next page takes to draw. Between pages the view is therefore kept mapped, where no part of it is on the
/// window, so the engine goes on drawing, and moved in only when the page it was given has drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stand {
    /// Hidden by `Hide`, under a dialog or a drawer, say, on a page it keeps: the window is unmapped and WebKit draws
    /// nothing, so the page is slowed.
    Unmapped,
    /// Between pages, from the page given to a hidden view until that page has drawn: mapped, at a place where no part of
    /// it is on the window, so the engine goes on drawing.
    Parked,
    /// Mapped in the window's rectangle.
    Shown,
}

/// How far the page the view was last given has come, from the engine's own events: the `Finished` of a load whose main
/// resource is the address given, and then the first draw of its widget, which carries the page's frame. The engine marks
/// no load as the one asked for: the empty page's `Finished` can arrive after the next page was asked for, and report
/// that page's address as the view's. Only the main resource the engine holds says whose it is, and the empty page has
/// none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Given,
    Finished,
    Drawn,
}

/// The longest a view stays parked, from the address it was last given: a page that never finishes loading (an image that
/// is never answered) is then moved in as the engine has it if a show asks, the page as far as it has come, or what the
/// engine holds where it has none, and is unmapped, as a settled view is, if none does.
pub(super) const PARK_BOUND: Duration = Duration::from_secs(2);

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

/// What a `Show` does to the view.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Show {
    /// Map it in its rectangle.
    Map,
    /// Nothing yet: it moves in when its page has drawn.
    Wait,
}

/// What a settle does to the view.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Settle {
    Nothing,
    MoveIn,
    Unmap,
}

/// What giving an address does to the view.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Give {
    /// Park it: map it out of the window.
    pub park: bool,
    /// The view is parked: settle it with this ticket at `PARK_BOUND`.
    pub bound: Option<u64>,
}

pub(super) struct Parking {
    stand: Stand,
    /// The view has been shown once: it has a frame of a page that WebKit would paint again when it is mapped.
    framed: bool,
    /// The address last given and the addresses its load was redirected to, and how far the load has come.
    given: Option<url::Url>,
    redirects: Vec<url::Url>,
    step: Step,
    /// A `Show` waits for the page given: the view is moved in when it has drawn, or at `PARK_BOUND`.
    asked: bool,
    /// Counts the addresses given: a bound or a settle queued for an earlier one does nothing.
    gives: u64,
}

impl Parking {
    pub(super) fn new() -> Self {
        Parking { stand: Stand::Unmapped, framed: false, given: None, redirects: Vec::new(), step: Step::Given, asked: false, gives: 0 }
    }

    pub(super) fn stand(&self) -> Stand {
        self.stand
    }

    pub(super) fn show(&mut self) -> Show {
        match self.stand {
            // a parked view waits for the page it was given, at most until its bound
            Stand::Parked => {
                self.asked = true;
                Show::Wait
            }
            Stand::Unmapped | Stand::Shown => {
                self.stand = Stand::Shown;
                self.framed = true;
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

    /// `url` is given to the view: its load is awaited, and a view that is out of the window and has been shown before is
    /// parked, since what WebKit holds of the page it had is drawn first when the view is mapped.
    pub(super) fn give(&mut self, url: &str) -> Give {
        self.given = url::Url::parse(url).ok();
        self.redirects.clear();
        self.step = Step::Given;
        self.gives += 1;
        let park = self.stand == Stand::Unmapped && self.framed;
        if park {
            self.stand = Stand::Parked;
            self.asked = false;
        }
        Give { park, bound: (self.stand == Stand::Parked).then_some(self.gives) }
    }

    /// A load event of the engine; `now` is the address the view holds, and `resource` the address of the main resource it
    /// holds, which is the page's after it commits and none for the empty page. A redirect of the load in flight makes
    /// its new address one the page's own load may carry.
    pub(super) fn load(&mut self, event: LoadEvent, now: Option<&str>, resource: Option<&str>) {
        let parse = |a: Option<&str>| a.and_then(|a| url::Url::parse(a).ok());
        if let (LoadEvent::Redirected, Some(to)) = (event, parse(now)) {
            self.redirects.push(to);
        }
        let ours = parse(resource).is_some_and(|r| self.given.as_ref() == Some(&r) || self.redirects.contains(&r));
        if event == LoadEvent::Finished && self.step == Step::Given && ours {
            self.step = Step::Finished;
        }
    }

    /// WebKit's widget drew: the first draw after the page's load finished holds the page's frame. A parked view is then
    /// settled in the next turn of the loop, never from the draw itself; the ticket is the address it is settled for.
    pub(super) fn drew(&mut self) -> Option<u64> {
        if self.step != Step::Finished {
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
