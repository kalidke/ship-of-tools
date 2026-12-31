//! The preview's web page: for a file the tree types `text/html`, the page the daemon grants in the window's `preview`
//! slot. The owner holds what the window knows of it (the file wanted, the grant in flight on each computer, the URL
//! held, the page refused) and returns what to do for each event; it draws nothing and touches no view. No `impl State`
//! lives here (`web_drive.rs`). The pane shows the page while `shows` holds and today's text otherwise, so a refused,
//! lost or unavailable page leaves the text.

use crate::net::dial::HostKey;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// How long the pane draws neither the page nor the file's text while the page is on its way: the daemon's answer has no
/// bound of its own on the window's side (a daemon that answers pings can wait on a file call for as long as a stalled
/// mount stays stalled), so without one a page file would stay blank with no words. Past it the pane draws the text, as
/// it did before the wait existed, and the page still takes the pane when its answer comes. The same 2 s the helper's view
/// gives a page's first draw.
pub(in crate::ui) const PAGE_WAIT_BOUND: Duration = Duration::from_secs(2);

/// A file on a computer: what a grant is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct Page {
    pub(in crate::ui) host: HostKey,
    pub(in crate::ui) path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Event {
    /// What the installed preview asks for, with the generation of the install that asks: told every frame, so the same
    /// page and generation again changes nothing.
    Wants(Option<(Page, u64)>),
    /// A computer's daemon answered the ask it was sent: the URL the window reaches the page by, or why it was refused.
    Granted(HostKey, Result<String, String>),
    /// The view ended, with the engine's words.
    Gone(String),
    /// The link to a computer ended: what it was asked and had not answered is lost, and nothing is asked of it until it
    /// is back.
    Lost(HostKey),
    /// The link to a computer came back.
    Reconnected(HostKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Effect {
    /// Ask this computer for the `preview` slot's grant of the file.
    Ask(Page),
    /// Make the view, hidden, on this URL.
    Build(String),
    /// Send the view that stands to this URL; its fragment is kept where the page is the same.
    Navigate(String),
    /// Empty the view and hide it: a page the pane left stops (no fetch, script or sound), and the view stays for the
    /// next page, which a navigation loads where a new view would cost a helper's start and its hello.
    Blank,
    /// The view ended by itself: drop it.
    End,
    /// Words for the preview's box.
    Say(String),
}

pub(in crate::ui) struct PaneWeb {
    /// A view can be made on this window at all; where none can, the pane stays today's text and nothing is asked.
    available: bool,
    /// The file the installed preview asks for, and its install's generation.
    want: Option<(Page, u64)>,
    /// The grants in flight, one at most for each computer: a slot's reply carries no file, so a second open of one
    /// computer could not be told from the first, and a reply is of the computer it comes from.
    asked: Vec<Page>,
    /// The computers whose link is down (`Lost`, until `Reconnected`): an ask would wait for a link that may be another
    /// connection's, so none is made.
    down: HashSet<HostKey>,
    /// The page granted, and its URL.
    held: Option<(Page, String)>,
    /// The page the daemon refused, or whose view ended, with the generation of the install it was refused for and the
    /// words of why: its text shows, also while the page is asked again after the file changed, until a grant replaces it.
    refused: Option<(Page, u64, String)>,
    /// A view stands (it may be hidden, or empty).
    built: bool,
    /// The page wanted and not shown, and when a frame first saw it so: what `PAGE_WAIT_BOUND` counts from.
    waiting: Option<(Page, Instant)>,
    /// The bound has passed for the page waited for: its text shows again.
    waited_out: bool,
    /// `PAGE_WAIT_BOUND`, shortened by the tests that wait it out.
    bound: Duration,
}

impl PaneWeb {
    pub(in crate::ui) fn new(available: bool) -> Self {
        Self { available, want: None, asked: Vec::new(), down: HashSet::new(), held: None, refused: None, built: false, waiting: None, waited_out: false, bound: PAGE_WAIT_BOUND }
    }

    /// The pane shows the web page: the page wanted is the one granted. Nothing is kept for a page the pane left, so a
    /// return asks again and reloads it.
    pub(in crate::ui) fn shows(&self) -> bool {
        matches!((&self.held, &self.want), (Some((held, _)), Some((want, _))) if held == want)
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
        let (page, _) = self.want.as_ref()?;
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
        let Some((page, _)) = &self.want else { return false };
        !self.shows() && !self.refused.as_ref().is_some_and(|(refused, _, _)| refused == page) && !self.down.contains(&page.host)
    }

    /// Run once in each frame's upkeep, after the events of the frame: starts the count of the bound for a page that is
    /// wanted and not shown, restarts it for another page, and ends the page's wait when the bound has passed. A page that
    /// is shown, or no page wanted, leaves no count, so a page asked again later (a return, a link that came back) has its
    /// whole bound.
    pub(in crate::ui) fn tick(&mut self, now: Instant) {
        let Some((page, _)) = self.want.as_ref().filter(|_| !self.shows()) else {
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

    /// The view is built at the first grant and stands until it ends: a grant after that navigates it, and a page the pane
    /// drops empties it.
    #[must_use]
    pub(in crate::ui) fn on(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Wants(want) => self.wants(want),
            Event::Granted(host, result) => {
                // A reply answers the ask of the computer it comes from, and no other: one from a computer asked nothing
                // is dropped.
                let Some(at) = self.asked.iter().position(|page| page.host == host) else { return Vec::new() };
                let page = self.asked.remove(at);
                let wanted = self.want.as_ref().is_some_and(|(want, _)| *want == page);
                match result {
                    Ok(url) if wanted => {
                        // the grant replaces the text of a refused page asked again
                        self.refused = None;
                        self.held = Some((page, url.clone()));
                        vec![if std::mem::replace(&mut self.built, true) { Effect::Navigate(url) } else { Effect::Build(url) }]
                    }
                    Err(words) if wanted => {
                        self.refused = Some((page, self.want.as_ref().map_or(0, |(_, g)| *g), words.clone()));
                        vec![Effect::Say(words)]
                    }
                    // The file moved on while the grant was in flight: it is of no use, and the file now wanted is asked.
                    _ => self.ask_wanted(),
                }
            }
            Event::Gone(words) => {
                let mut effects: Vec<Effect> = std::mem::take(&mut self.built).then_some(Effect::End).into_iter().collect();
                if let Some((page, _)) = self.held.take() {
                    self.refused = Some((page, self.want.as_ref().map_or(0, |(_, g)| *g), words.clone()));
                    effects.push(Effect::Say(words));
                }
                effects
            }
            Event::Lost(host) => {
                self.asked.retain(|page| page.host != host);
                self.down.insert(host);
                Vec::new()
            }
            Event::Reconnected(host) => {
                // A daemon that restarted keeps no URL it granted: the page is asked for again.
                self.down.remove(&host);
                let mut effects = Vec::new();
                if self.held.as_ref().is_some_and(|(page, _)| page.host == host) {
                    self.held = None;
                    effects.push(Effect::Blank);
                }
                effects.extend(self.ask_wanted());
                effects
            }
        }
    }

    fn wants(&mut self, want: Option<(Page, u64)>) -> Vec<Effect> {
        if !self.available {
            return Vec::new();
        }
        let before = std::mem::replace(&mut self.want, want);
        let Some((page, generation)) = self.want.clone() else {
            return self.drop_page();
        };
        match before {
            Some((was, g)) if was == page && g != generation => {
                // The file was installed again (it changed, or the link came back): the page loads again, and a refused
                // one is asked again, its text staying on show until a grant replaces it.
                if let Some((_, url)) = &self.held {
                    return vec![Effect::Navigate(url.clone())];
                }
            }
            Some((was, _)) if was == page => {}
            _ => {
                let mut effects = self.drop_page();
                effects.extend(self.ask_wanted());
                return effects;
            }
        }
        self.ask_wanted()
    }

    /// The pane has no page to show: the one held and the one refused are let go, and its view is emptied.
    fn drop_page(&mut self) -> Vec<Effect> {
        self.refused = None;
        self.held.take().map(|_| Effect::Blank).into_iter().collect()
    }

    fn ask_wanted(&mut self) -> Vec<Effect> {
        let Some((page, generation)) = &self.want else { return Vec::new() };
        let known = self.refused.as_ref().is_some_and(|(refused, g, _)| refused == page && g == generation) || self.held.as_ref().is_some_and(|(held, _)| held == page);
        if known || self.down.contains(&page.host) || self.asked.iter().any(|asked| asked.host == page.host) {
            return Vec::new();
        }
        self.asked.push(page.clone());
        vec![Effect::Ask(page.clone())]
    }
}

#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;
