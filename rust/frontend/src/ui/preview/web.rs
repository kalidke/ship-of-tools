//! The preview's web page: for a file the tree types `text/html`, the page the daemon grants in the window's `preview`
//! slot. The owner holds what the window knows of it (the file wanted, the one grant in flight, the URL held, the page
//! refused) and returns what to do for each event; it draws nothing and touches no view. No `impl State` lives here
//! (`web_drive.rs`). The pane shows the page while `shows` holds and today's text otherwise, so a refused, lost or
//! unavailable page leaves the text.

use crate::net::dial::HostKey;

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
    /// The daemon answered the ask: the URL the window reaches the page by, or why it was refused.
    Granted(Result<String, String>),
    /// The view ended, with the engine's words.
    Gone(String),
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
    /// Words for the preview's box.
    Say(String),
}

pub(in crate::ui) struct PaneWeb {
    /// A view can be made on this window at all; where none can, the pane stays today's text and nothing is asked.
    available: bool,
    /// The file the installed preview asks for, and its install's generation.
    want: Option<(Page, u64)>,
    /// The one grant in flight: a slot's reply carries no file, so a second open could not be told from the first.
    asked: Option<Page>,
    /// The page granted, and its URL.
    held: Option<(Page, String)>,
    /// The page the daemon refused, or whose view ended: its text shows until the file changes.
    refused: Option<Page>,
    /// A view stands (it may be hidden).
    built: bool,
}

impl PaneWeb {
    pub(in crate::ui) fn new(available: bool) -> Self {
        Self { available, want: None, asked: None, held: None, refused: None, built: false }
    }

    /// The pane shows the web page: the page wanted is the one granted. Nothing is kept for a page the pane left, so a
    /// return asks again and reloads it.
    pub(in crate::ui) fn shows(&self) -> bool {
        matches!((&self.held, &self.want), (Some((held, _)), Some((want, _))) if held == want)
    }

    #[must_use]
    pub(in crate::ui) fn on(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Wants(want) => self.wants(want),
            Event::Granted(result) => {
                let Some(page) = self.asked.take() else { return Vec::new() };
                let wanted = self.want.as_ref().is_some_and(|(want, _)| *want == page);
                match result {
                    Ok(url) if wanted => {
                        self.held = Some((page, url.clone()));
                        vec![if std::mem::replace(&mut self.built, true) { Effect::Navigate(url) } else { Effect::Build(url) }]
                    }
                    Err(words) if wanted => {
                        self.refused = Some(page);
                        vec![Effect::Say(words)]
                    }
                    // The file moved on while the grant was in flight: it is of no use, and the file now wanted is asked.
                    _ => self.ask_wanted(),
                }
            }
            Event::Gone(words) => {
                self.built = false;
                match self.held.take() {
                    Some((page, _)) => {
                        self.refused = Some(page);
                        vec![Effect::Say(words)]
                    }
                    None => Vec::new(),
                }
            }
            Event::Reconnected(host) => {
                // What the old link was asked is lost, and a daemon that restarted keeps no URL it granted: ask again.
                if self.asked.as_ref().is_some_and(|page| page.host == host) {
                    self.asked = None;
                }
                if self.held.as_ref().is_some_and(|(page, _)| page.host == host) {
                    self.held = None;
                }
                self.ask_wanted()
            }
        }
    }

    fn wants(&mut self, want: Option<(Page, u64)>) -> Vec<Effect> {
        if !self.available {
            return Vec::new();
        }
        let before = std::mem::replace(&mut self.want, want);
        let Some((page, generation)) = self.want.clone() else {
            (self.held, self.refused) = (None, None);
            return Vec::new();
        };
        match before {
            Some((was, g)) if was == page && g != generation => {
                // The file was installed again (it changed, or the link came back): the page loads again, and a refused
                // one is asked again.
                self.refused = None;
                if let Some((_, url)) = &self.held {
                    return vec![Effect::Navigate(url.clone())];
                }
            }
            Some((was, _)) if was == page => {}
            _ => (self.held, self.refused) = (None, None),
        }
        self.ask_wanted()
    }

    fn ask_wanted(&mut self) -> Vec<Effect> {
        let Some((page, _)) = &self.want else { return Vec::new() };
        let known = self.refused.as_ref() == Some(page) || self.held.as_ref().is_some_and(|(held, _)| held == page);
        if self.asked.is_some() || known {
            return Vec::new();
        }
        self.asked = Some(page.clone());
        vec![Effect::Ask(page.clone())]
    }
}

#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;
