//! The home base: the one web page that fills the window, from the grant the hub gave for it to the cut in and back.
//! The owner holds what the window knows of the page (its URL, a refusal, whether a view stands and shows) and returns
//! what to do for each event; it draws nothing and touches no view. No `impl State` lives here (`home_drive.rs`).

use crate::net::dial::HostKey;

/// The words of a press with no page set.
pub(in crate::ui) const NO_PAGE: &str =
    "home page \u{b7} none yet: set [home] page in settings.toml to an absolute path on the computer that runs your sessions";

/// The words of a press with a page set and no grant yet: the hub has not answered for it.
const NOT_GRANTED_YET: &str = "home page \u{b7} the hub has not granted it yet";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Event {
    /// The hub answered the ask for the page's grant: the URL the window reaches it by, or why it was refused.
    Granted(Result<String, String>),
    /// The home key, from the native window or from inside the page.
    Toggle,
    /// A go-to command was handled, acted on or refused.
    GoTo,
    CloseRequest,
    /// The window has the keys again (a focus change) or a key reached it natively while the page shows.
    FocusRegained,
    /// The view ended, with the engine's words.
    Gone(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Effect {
    /// Make the view, hidden, on this URL.
    Build(String),
    /// Send the built view to this URL, keeping the page's place.
    Navigate(String),
    /// Show the view, then give it the keys.
    Show,
    /// Give the window the keys, then hide the view: the native window is in front again.
    CutIn,
    FocusView,
    Say(String),
}

pub(in crate::ui) struct HomeBase {
    /// The URL last granted, as the window reaches it.
    url: Option<String>,
    /// Why the last grant was refused; kept for the next press, cleared by a grant.
    refusal: Option<String>,
    /// A view stands (it may be hidden).
    built: bool,
    shown: bool,
}

/// The page to ask the hub to grant at `hello_host`'s hello: the setting's, only at the hub's hello.
pub(in crate::ui) fn page_to_ask<'a>(hello_host: &HostKey, hub: &HostKey, page: Option<&'a str>) -> Option<&'a str> {
    page.filter(|_| hello_host == hub)
}

impl HomeBase {
    pub(in crate::ui) fn new() -> Self {
        Self { url: None, refusal: None, built: false, shown: false }
    }

    /// The page fills the window.
    pub(in crate::ui) fn shown(&self) -> bool {
        self.shown
    }

    /// The URL last granted, as the window reaches it: the Projects mode's overview loads it with its own fragment.
    pub(in crate::ui) fn address(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Why the last grant was refused, while no later one was given.
    pub(in crate::ui) fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    #[must_use]
    pub(in crate::ui) fn on(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Granted(Ok(url)) => {
                self.refusal = None;
                if self.url.as_deref() == Some(url.as_str()) {
                    return Vec::new();
                }
                self.url = Some(url.clone());
                if self.built {
                    vec![Effect::Navigate(url)]
                } else {
                    self.built = true;
                    vec![Effect::Build(url)]
                }
            }
            Event::Granted(Err(words)) => {
                self.refusal = Some(words);
                Vec::new()
            }
            Event::Toggle if self.shown => self.cut_in(),
            Event::Toggle => match (&self.refusal, &self.url) {
                (Some(words), _) => vec![Effect::Say(words.clone())],
                (None, None) => vec![Effect::Say(NOT_GRANTED_YET.into())],
                (None, Some(url)) => {
                    self.shown = true;
                    if self.built {
                        vec![Effect::Show]
                    } else {
                        self.built = true;
                        vec![Effect::Build(url.clone()), Effect::Show]
                    }
                }
            },
            Event::GoTo | Event::CloseRequest if self.shown => self.cut_in(),
            Event::FocusRegained if self.shown => vec![Effect::FocusView],
            Event::Gone(words) => {
                self.built = false;
                if self.shown {
                    let mut effects = self.cut_in();
                    effects.push(Effect::Say(words));
                    effects
                } else {
                    Vec::new()
                }
            }
            Event::GoTo | Event::CloseRequest | Event::FocusRegained => Vec::new(),
        }
    }

    fn cut_in(&mut self) -> Vec<Effect> {
        self.shown = false;
        vec![Effect::CutIn]
    }
}

#[cfg(test)]
#[path = "home_tests.rs"]
mod tests;
