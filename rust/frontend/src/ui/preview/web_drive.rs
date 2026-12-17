//! The preview's web page's glue to the window: what the installed preview asks for, the ask for its `preview` grant on the
//! row's computer and the reply. The owner is `web.rs`.

use crate::ui::preview::web::{Effect, Event, Page};
use crate::ui::*;

impl State {
    /// The page the installed preview asks for: a `text/html` file of a project, on a computer whose daemon keeps a
    /// window's page place (an older one would spend one of the window's eight grants at each ask), with the generation
    /// of the install that asks.
    fn pane_page_wanted(&self) -> Option<(Page, u64)> {
        let host = self.selected.host();
        (self.preview_source.mime() == Some("text/html") && self.home_slot_hosts.contains(host))
            .then(|| self.previewed_files_path())
            .flatten()
            .map(|path| (Page { host: host.clone(), path }, self.preview_source.generation()))
    }

    /// Run in the frame's upkeep: tells the owner what the preview asks for now.
    pub(in crate::ui) fn sync_pane_web(&mut self) {
        let want = self.pane_page_wanted();
        self.pane_web_event(Event::Wants(want));
    }

    /// The daemon's answer for the preview's slot.
    pub(in crate::ui) fn on_pane_opened(&mut self, event_host: HostKey, result: Result<String, String>) {
        let result = match result {
            Ok(url) => self
                .ensure_proxy_for_url(&event_host, &url, crate::ui::page_proxy::PageSource::Served)
                .ok_or_else(|| "the page proxy to the computer is not open".to_string()),
            Err(words) => Err(words),
        };
        self.pane_web_event(Event::Granted(result));
    }

    /// One event of the owner, its effects carried out: an ask that cannot be sent is a refusal in words.
    pub(in crate::ui) fn pane_web_event(&mut self, event: Event) {
        for effect in self.pane_web.on(event) {
            match effect {
                Effect::Ask(Page { host, path }) => {
                    let ask = crate::net::transport::OutgoingReq::DocsOpen {
                        path,
                        direct: sot_protocol::ReplyScope::None,
                        shared: false,
                        slot: sot_protocol::PageSlot::Preview,
                    };
                    if let Err(e) = self.send_to(&host, ask) {
                        tracing::warn!(error = %e, "failed to dispatch the preview page's docs.open");
                        self.pane_web_event(Event::Granted(Err("the page could not be asked for".into())));
                    }
                }
                Effect::Say(words) => self.preview_says(words),
                // The view's driver applies these; the owner returns them only where a view can be made.
                Effect::Build(_) | Effect::Navigate(_) => {}
            }
        }
    }
}

/// The glue's State fixtures: a `State` exists only inside a native window, so they run in the window_minimized target's
/// fixtures child (`ui/app/native_children.rs`).
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "web_native_fixture_tests.rs"]
pub(in crate::ui) mod native_fixture;
