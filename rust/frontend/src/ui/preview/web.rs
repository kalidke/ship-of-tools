//! The preview's web pages: for a file the tree types `text/html`, the page the daemon grants in the window's `preview`
//! slot. The owner holds what the window knows of them (the file wanted, the pages kept, the grant in flight on each
//! computer, the page refused) and returns what to do for each event; it draws nothing and touches no view. No `impl State`
//! lives here (`web_drive.rs`). The pane shows the page while `shows` holds and today's text otherwise, so a refused,
//! lost or unavailable page leaves the text.

use crate::net::dial::HostKey;
use crate::ui::WsKey;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// How long the pane draws neither the page nor the file's text while the page is on its way: the daemon's answer has no
/// bound of its own on the window's side (a daemon that answers pings can wait on a file call for as long as a stalled
/// mount stays stalled), so without one a page file would stay blank with no words. Past it the pane draws the text, as
/// it did before the wait existed, and the page still takes the pane when its answer comes. The same 2 s the helper's view
/// gives a page's first draw.
pub(in crate::ui) const PAGE_WAIT_BOUND: Duration = Duration::from_secs(2);

/// How many pages the window keeps, the shown one among them, each in a view of its own.
pub(in crate::ui) const KEPT: usize = 4;

/// A view of the preview pane, by the number the owner gave it. None is 0.
pub(in crate::ui) type ViewId = u64;

/// A file on a computer: what a grant is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct Page {
    pub(in crate::ui) host: HostKey,
    pub(in crate::ui) path: String,
}

/// What the installed preview asks for: the file, the generation of its install (never 0), and the session that shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct Want {
    pub(in crate::ui) page: Page,
    pub(in crate::ui) generation: u64,
    pub(in crate::ui) row: WsKey,
}

/// The daemon's grant of a page: the URL the window reaches it by, and how its file stands, a word that is another once the file has
/// changed. A daemon that says no such word keeps one page for the window and ends its URL at the grant of the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct Grant {
    pub(in crate::ui) url: String,
    pub(in crate::ui) stands: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Event {
    /// What the installed preview asks for: told every frame, so the same again changes nothing.
    Wants(Option<Want>),
    /// The file wanted was opened by hand in the tree: its page loads again, whatever the window keeps of it.
    Opened,
    /// A computer's daemon answered the ask it was sent, or why it refused the page.
    Granted(HostKey, Result<Grant, String>),
    /// A view ended, with the engine's words.
    Gone(ViewId, String),
    /// A session was closed.
    Closed(WsKey),
    /// The link to a computer ended: what it was asked and had not answered is lost, and nothing is asked of it until it
    /// is back.
    Lost(HostKey),
    /// The link to a computer came back.
    Reconnected(HostKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Effect {
    /// Ask this computer for the `preview` slot's grant of the file, naming the grants of that computer's other pages the window keeps.
    Ask(Page, Vec<String>),
    /// This view is the pane's now, and the one before it is hidden with its page.
    Front(ViewId),
    /// Make a view, hidden, on this URL, and have it be the pane's.
    Build(ViewId, String),
    /// Send a view to this URL; its fragment is kept where the page is the same.
    Navigate(ViewId, String),
    /// Empty a view and hide it: its page stops, and nothing of it is drawn again.
    Blank(ViewId),
    /// End a view.
    End(ViewId),
    /// Words for the preview's box.
    Say(String),
}

/// A page the window keeps in a view of its own.
struct Kept {
    view: ViewId,
    page: Page,
    /// The session that showed it last, which it goes with.
    row: WsKey,
    /// What the view holds: none once the window knows it to be no more the file's page, and the view is empty then.
    held: Option<Grant>,
    /// The generation of the install the daemon has answered for; 0 from the frame the pane comes to the page, or its computer's link
    /// comes back, until the daemon has said whether it still is the file's page.
    answered: u64,
}

pub(in crate::ui) struct PaneWeb {
    /// A view can be made on this window at all; where none can, the pane stays today's text and nothing is asked.
    available: bool,
    want: Option<Want>,
    /// The pages kept, the one shown longest ago first.
    kept: Vec<Kept>,
    /// The last number given to a view.
    last_view: ViewId,
    /// The grants in flight with the generation each was asked for, one at most for each computer: a slot's reply carries no file, so
    /// a second open of one computer could not be told from the first, and a reply is of the computer it comes from.
    asked: Vec<(Page, u64)>,
    /// The computers whose link is down (`Lost`, until `Reconnected`): an ask would wait for a link that may be another
    /// connection's, so none is made.
    down: HashSet<HostKey>,
    /// The page the daemon refused, or whose view ended, with the generation of the install it was refused for and the
    /// words of why: its text shows, also while the page is asked again after the file changed, until a grant replaces it.
    refused: Option<(Page, u64, String)>,
    /// The page wanted and not shown, and when a frame first saw it so: what `PAGE_WAIT_BOUND` counts from.
    waiting: Option<(Page, Instant)>,
    /// The bound has passed for the page waited for: its text shows again.
    waited_out: bool,
    /// `PAGE_WAIT_BOUND`, shortened by the tests that wait it out.
    bound: Duration,
}

/// A grant's name in its URL, the first segment of the path.
fn name_of(url: &str) -> Option<&str> {
    url.split('/').nth(3)
}

impl PaneWeb {
    pub(in crate::ui) fn new(available: bool) -> Self {
        Self { available, want: None, kept: Vec::new(), last_view: 0, asked: Vec::new(), down: HashSet::new(), refused: None, waiting: None, waited_out: false, bound: PAGE_WAIT_BOUND }
    }

    /// The pane shows the web page: the file wanted is one the window keeps the page of. A page kept shows from the frame that wants
    /// it, before the daemon has said that its file stands as it did, as a session's text does before its check.
    pub(in crate::ui) fn shows(&self) -> bool {
        self.want.as_ref().and_then(|want| self.kept_of(&want.page)).is_some_and(|at| self.kept[at].held.is_some())
    }

    fn kept_of(&self, page: &Page) -> Option<usize> {
        self.kept.iter().position(|kept| kept.page == *page)
    }

    /// The page wanted is on its way: asked or about to be, not yet granted, not refused, its computer's link is up to
    /// carry the ask, and `PAGE_WAIT_BOUND` has not passed. The pane holds neither the page nor, from the frame that wants
    /// it, the file's text, which the page is about to replace: the window's own frame for such a file has none of it.
    /// Where no page can come (refused, its view ended, no view available, its computer's link down) or none has come in
    /// the bound, the text shows.
    pub(in crate::ui) fn coming(&self) -> bool {
        self.on_its_way() && !self.waited_out
    }

    /// Why the file's text shows in place of the page wanted; none while the page shows or is on its way, or none is wanted.
    pub(in crate::ui) fn why_text(&self) -> Option<&str> {
        let Want { page, .. } = self.want.as_ref()?;
        if self.shows() || self.coming() {
            return None;
        }
        Some(match &self.refused {
            Some((refused, _, words)) if refused == page => words,
            _ if self.down.contains(&page.host) => "the link to its computer is down",
            _ => "its computer has not answered for the page yet",
        })
    }

    fn on_its_way(&self) -> bool {
        let Some(Want { page, .. }) = &self.want else { return false };
        !self.shows() && !self.refused.as_ref().is_some_and(|(refused, _, _)| refused == page) && !self.down.contains(&page.host)
    }

    /// Run once in each frame's upkeep, after the events of the frame: starts the count of the bound for a page that is
    /// wanted and not shown, restarts it for another page, and ends the page's wait when the bound has passed. A page that
    /// is shown, or no page wanted, leaves no count, so a page asked again later (a return, a link that came back) has its
    /// whole bound.
    pub(in crate::ui) fn tick(&mut self, now: Instant) {
        let Some(Want { page, .. }) = self.want.as_ref().filter(|_| !self.shows()) else {
            (self.waiting, self.waited_out) = (None, false);
            return;
        };
        if self.waiting.as_ref().map(|(waited, _)| waited) != Some(page) {
            self.waiting = Some((page.clone(), now));
            self.waited_out = false;
        }
        if self.waiting.as_ref().is_some_and(|(_, since)| now >= *since + self.bound) {
            self.waited_out = true;
        }
    }

    /// When the page being waited for gives up its wait, so the idle loop wakes a frame for it: none once it has, and none
    /// where no page is on its way.
    pub(in crate::ui) fn due(&self) -> Option<Instant> {
        if self.waited_out || !self.on_its_way() {
            return None;
        }
        self.waiting.as_ref().map(|(_, since)| *since + self.bound)
    }

    #[cfg(test)]
    pub(in crate::ui) fn set_bound(&mut self, bound: Duration) {
        self.bound = bound;
    }

    #[must_use]
    pub(in crate::ui) fn on(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Wants(want) => self.wants(want),
            Event::Opened => {
                let Some(at) = self.want.as_ref().and_then(|want| self.kept_of(&want.page)) else { return Vec::new() };
                let mut effects = self.empty(at);
                self.kept[at].answered = 0;
                effects.extend(self.ask_wanted());
                effects
            }
            Event::Granted(host, result) => {
                // A reply answers the ask of the computer it comes from, and no other: one from a computer asked nothing
                // is dropped.
                let Some(at) = self.asked.iter().position(|(page, _)| page.host == host) else { return Vec::new() };
                let (page, generation) = self.asked.remove(at);
                let mut effects = self.answered(page, generation, result);
                // The pane has gone on to another file, or the file was installed again, while the grant was in flight.
                effects.extend(self.ask_wanted());
                effects
            }
            Event::Gone(view, words) => {
                let Some(at) = self.kept.iter().position(|kept| kept.view == view) else { return Vec::new() };
                let gone = self.kept.remove(at);
                let mut effects = vec![Effect::End(view)];
                if let Some(want) = self.want.as_ref().filter(|want| want.page == gone.page && gone.held.is_some()) {
                    self.refused = Some((gone.page, want.generation, words.clone()));
                    effects.push(Effect::Say(words));
                }
                effects
            }
            Event::Closed(row) => {
                let ended = self.kept.iter().filter(|kept| kept.row == row).map(|kept| Effect::End(kept.view)).collect();
                self.kept.retain(|kept| kept.row != row);
                ended
            }
            Event::Lost(host) => {
                self.asked.retain(|(page, _)| page.host != host);
                self.down.insert(host);
                Vec::new()
            }
            Event::Reconnected(host) => {
                // The daemon may be another, which knows no URL the last one granted: its answer says so.
                self.down.remove(&host);
                self.kept.iter_mut().filter(|kept| kept.page.host == host).for_each(|kept| kept.answered = 0);
                self.ask_wanted()
            }
        }
    }

    fn wants(&mut self, want: Option<Want>) -> Vec<Effect> {
        if !self.available || self.want == want {
            return self.ask_wanted();
        }
        let before = std::mem::replace(&mut self.want, want);
        let came = before.map(|before| before.page) != self.want.as_ref().map(|want| want.page.clone());
        let mut effects = Vec::new();
        if came {
            self.refused = None;
            // a daemon that does not say how a file stands keeps no page for a return
            for at in 0..self.kept.len() {
                if self.kept[at].held.as_ref().is_some_and(|held| held.stands.is_none()) {
                    effects.extend(self.empty(at));
                }
            }
        }
        let Some(want) = &self.want else { return effects };
        if let Some(at) = self.kept_of(&want.page) {
            let mut kept = Kept { row: want.row.clone(), ..self.kept.remove(at) };
            if came {
                kept.answered = 0;
                effects.push(Effect::Front(kept.view));
            }
            self.kept.push(kept);
        }
        effects.extend(self.ask_wanted());
        effects
    }

    /// The daemon's answer for `page`, asked for the install `generation`.
    fn answered(&mut self, page: Page, generation: u64, result: Result<Grant, String>) -> Vec<Effect> {
        let wanted = self.want.as_ref().is_some_and(|want| want.page == page);
        let at = self.kept_of(&page);
        let grant = match result {
            Ok(grant) => grant,
            Err(words) => {
                let mut effects = at.map(|at| self.empty(at)).unwrap_or_default();
                if wanted {
                    self.refused = Some((page, generation, words.clone()));
                    effects.push(Effect::Say(words));
                }
                return effects;
            }
        };
        if !wanted {
            // the page left meanwhile loads again when it is wanted, where what the window holds of it is another
            return at.filter(|at| self.kept[*at].held.as_ref() != Some(&grant)).map(|at| self.empty(at)).unwrap_or_default();
        }
        // the grant replaces the text of a refused page asked again
        self.refused = None;
        let Some(at) = at else { return self.keep(page, generation, grant) };
        let came = std::mem::replace(&mut self.kept[at].answered, generation) == 0;
        if grant.stands.is_some() && self.kept[at].held.as_ref() == Some(&grant) {
            return Vec::new();
        }
        // of a page the pane came back to that is an old one nothing is drawn from here on; one that changes while it shows stands until
        // the new one has come
        let mut effects = if came { self.empty(at) } else { Vec::new() };
        effects.push(Effect::Navigate(self.kept[at].view, grant.url.clone()));
        self.kept[at].held = Some(grant);
        effects
    }

    /// A page the window does not keep yet is loaded: into a view that is empty, into a new one while fewer than `KEPT` stand, else into
    /// the one of the page shown longest ago, which ends.
    fn keep(&mut self, page: Page, generation: u64, grant: Grant) -> Vec<Effect> {
        let row = self.want.as_ref().map(|want| want.row.clone()).unwrap_or_default();
        let url = grant.url.clone();
        let taken = self.kept.iter().position(|kept| kept.held.is_none()).or((self.kept.len() >= KEPT).then_some(0));
        let (view, effects) = match taken {
            Some(at) => {
                let emptied = self.empty(at);
                let view = self.kept.remove(at).view;
                (view, [Effect::Front(view)].into_iter().chain(emptied).chain([Effect::Navigate(view, url)]).collect())
            }
            None => {
                self.last_view += 1;
                (self.last_view, vec![Effect::Build(self.last_view, url)])
            }
        };
        self.kept.push(Kept { view, page, row, held: Some(grant), answered: generation });
        effects
    }

    /// The page of a view is not the file's any more: the view is emptied, once.
    fn empty(&mut self, at: usize) -> Vec<Effect> {
        let kept = &mut self.kept[at];
        kept.held.take().map(|_| Effect::Blank(kept.view)).into_iter().collect()
    }

    fn ask_wanted(&mut self) -> Vec<Effect> {
        let Some(Want { page, generation, .. }) = &self.want else { return Vec::new() };
        let known = self.refused.as_ref().is_some_and(|(refused, g, _)| refused == page && g == generation)
            || self.kept.iter().any(|kept| kept.page == *page && kept.held.is_some() && kept.answered == *generation);
        if known || self.down.contains(&page.host) || self.asked.iter().any(|(asked, _)| asked.host == page.host) {
            return Vec::new();
        }
        let others = self.kept.iter().filter(|kept| kept.page.host == page.host && kept.page != *page);
        let keeps = others.filter_map(|kept| Some(name_of(&kept.held.as_ref()?.url)?.to_string())).collect();
        self.asked.push((page.clone(), *generation));
        vec![Effect::Ask(page.clone(), keeps)]
    }
}

#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;
