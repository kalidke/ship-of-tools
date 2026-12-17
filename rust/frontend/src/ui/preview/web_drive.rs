//! The preview's web page's glue to the window: what the installed preview asks for, the ask for its `preview` grant on the
//! row's computer and the reply, the view the owner's effects drive and where the frame places it. The owner is `web.rs`;
//! the view is `sot-webview`'s, held as the home page's is (`home_drive::ViewHolder`).

use crate::ui::home_drive::ViewHolder;
use crate::ui::preview::web::{Effect, Event, Page};
use crate::ui::*;
use sot_webview::Bounds;

/// The preview's page's view, and where it was last placed.
pub(in crate::ui) struct PaneView {
    holder: ViewHolder,
    /// Where the view fills the window while it shows; `None` while it is hidden.
    placed: Option<Bounds>,
}

impl PaneView {
    pub(in crate::ui) fn of_window(window: &MainWindow, wake: &MainWake) -> Self {
        Self { holder: ViewHolder::of_window(window, wake), placed: None }
    }

    /// A view can be made on this window.
    pub(in crate::ui) fn available(&self) -> bool {
        self.holder.unavailable().is_none()
    }

    /// The view fills `at`, or is hidden (`None`); it is told only what changed. The window gives it no keys.
    pub(in crate::ui) fn place(&mut self, at: Option<Bounds>) {
        if self.placed == at {
            return;
        }
        let was_shown = std::mem::replace(&mut self.placed, at).is_some();
        self.holder.with_view(|v| match at {
            Some(bounds) => {
                v.set_bounds(bounds);
                if !was_shown {
                    v.show();
                }
            }
            None => v.hide(),
        });
    }

    pub(in crate::ui) fn rescaled(&mut self, scale: f64) {
        self.holder.rescaled(scale);
    }
}

/// Where the preview's page fills, or `None` where it is hidden: only while the pane decides on it, the pane has a
/// rectangle, no dialog covers the panes and the help's peek does not lie over the preview (while the home base shows no
/// frame is drawn, and the pane holds no page). The view is the system's, above everything the window draws, so what would
/// draw over it hides it instead.
pub(in crate::ui) fn pane_page_bounds(decided: bool, preview: ScreenRect, dialog: bool, help: Option<ScreenRect>) -> Option<Bounds> {
    let over = |a: ScreenRect, b: ScreenRect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
    let covered = dialog || help.is_some_and(|help| over(help, preview));
    // inside the pane's rectangle on every side
    let (left, top, right, bottom) = (preview.x.ceil(), preview.y.ceil(), (preview.x + preview.w).floor(), (preview.y + preview.h).floor());
    (decided && !covered && right > left && bottom > top).then(|| Bounds {
        x: left as i32,
        y: top as i32,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
    })
}

impl State {
    /// The page the installed preview asks for: a `text/html` file of a project, on a computer whose daemon keeps a
    /// window's page place (an older one would spend one of the window's eight grants at each ask), with the generation
    /// of the install that asks. None while the home base shows: the page stops, and the cut back asks again.
    fn pane_page_wanted(&self) -> Option<(Page, u64)> {
        let host = self.selected.host();
        (self.preview_source.mime() == Some("text/html") && self.home_slot_hosts.contains(host) && !self.home.shown())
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
        self.pane_web_event(Event::Granted(event_host, result));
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
                        self.pane_web_event(Event::Granted(host, Err("the page could not be asked for".into())));
                    }
                }
                Effect::Say(words) => self.preview_says(words),
                Effect::Build(url) => {
                    self.pane_page.placed = None;
                    let chords = self.bindings.view_chords(Action::HomeToggle);
                    if let Err(words) = self.pane_page.holder.build(url, &chords) {
                        self.pane_web_event(Event::Gone(words));
                    }
                }
                Effect::Navigate(url) => self.pane_page.holder.navigate(&url),
                Effect::Blank => {
                    // hidden first, so nothing of the empty page shows
                    self.pane_page.place(None);
                    self.pane_page.holder.navigate(sot_webview::BLANK);
                }
                Effect::End => {
                    self.pane_page.holder.end();
                    self.pane_page.placed = None;
                }
            }
        }
    }

    /// Run in the frame after the overlays are prepared, which are what can cover the preview: the page fills the
    /// preview's rectangle or is hidden. A notice or the nav spill that would draw over a page is not drawn
    /// (`prepare_overlays`).
    pub(in crate::ui) fn place_pane_page(&mut self, decided: bool, preview: ScreenRect, dialog: bool, help: Option<ScreenRect>) {
        let at = pane_page_bounds(decided, preview, dialog, help);
        self.pane_page.place(at);
    }

    /// The frame's drain of what the pane's view said: its chord is the home key pressed inside the page, and its end
    /// falls back to the text with its words. A page in the preview sends nothing to the browser: an address off its
    /// origin, a new window and a download are refused in the view, and what it says of them is not heard (`o` opens the
    /// file in the browser).
    pub(in crate::ui) fn drain_pane_view(&mut self) {
        for event in self.pane_page.holder.take_events(false) {
            match event {
                sot_webview::Event::Chord(_) => self.home_event(crate::ui::home::Event::Toggle),
                sot_webview::Event::Gone(words) => self.pane_web_event(Event::Gone(words)),
                sot_webview::Event::Outside(_) => {}
            }
        }
    }
}

#[cfg(test)]
impl PaneView {
    /// A view of the recorder (`ViewHolder::recording`); `made` lists what it was asked to make.
    pub(in crate::ui) fn recording() -> (Self, std::rc::Rc<std::cell::RefCell<Vec<crate::ui::home_drive::Made>>>) {
        let (holder, made) = ViewHolder::recording(None);
        (Self { holder, placed: None }, made)
    }
}

#[cfg(test)]
#[path = "web_drive_tests.rs"]
mod tests;

/// The glue's State fixtures: a `State` exists only inside a native window, so they run in the window_minimized target's
/// fixtures child (`ui/app/native_children.rs`).
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "web_native_fixture_tests.rs"]
pub(in crate::ui) mod native_fixture;
