//! The preview's web pages' glue to the window: what the installed preview asks for, the ask for its `preview` grant on the
//! row's computer and the reply, the views the owner's effects drive and where the frame places the one in front. The owner is `web.rs`;
//! a view is `sot-webview`'s, held as the home page's is (`home_drive::ViewHolder`).

use crate::ui::home_drive::ViewHolder;
use crate::ui::preview::web::{Effect, Event, Grant, Page, ViewId, Want};
use crate::ui::*;
use sot_webview::Bounds;

/// A pane's page view, and where it was last placed. The preview keeps more than one: the one in front is the pane's, and those
/// behind it are hidden with the pages they hold.
pub(in crate::ui) struct PaneView {
    holder: ViewHolder,
    /// The number of the view in front, 0 before the first and where the pane has one view for good.
    front: ViewId,
    behind: Vec<(ViewId, ViewHolder)>,
    /// The pane the view is in: the page has the keys while the window's focus is there.
    pane: PaneFocus,
    /// Where the view fills the window while it shows; `None` while it is hidden.
    placed: Option<Bounds>,
    /// The preview pane's rectangle as the last frame laid it out, shown or not: where a view is built and what it is given
    /// while hidden, so a page that loads into it measures the pane.
    rect: Option<Bounds>,
    /// The chords the next view built takes from its page: the window's own keys.
    chords: Vec<sot_webview::Chord>,
    /// The chords told since the last frame ran them, and whether each was told as one the page's title names.
    told: Vec<(usize, bool)>,
    /// The window's focus is on the page (the preview pane focused, the page shown), and the page has the keys.
    focused: bool,
    keys: bool,
    /// The pane a click into the page took the focus from, until the focus moves again: a press outside the page gives it back.
    clicked_from: Option<PaneFocus>,
}

/// What a view said since the last frame, but for its chords, which it keeps to run (`PaneView::take_told`).
#[derive(Default)]
pub(in crate::ui) struct Said {
    /// The words of its end.
    pub(in crate::ui) ended: Vec<String>,
    /// A click into the page gave it the keys.
    pub(in crate::ui) took_keys: bool,
    /// The addresses outside its own the page asked to leave for, where they are heard.
    pub(in crate::ui) outside: Vec<String>,
    /// The page's title, where the view tells it (`Spec::named_are_told`) and it is another now.
    pub(in crate::ui) titled: Option<String>,
    /// The page answered the window's ask (`PaneView::ask`): whether it holds a frame, as it last said.
    pub(in crate::ui) answered: Option<bool>,
}

impl PaneView {
    pub(in crate::ui) fn of_window(window: &MainWindow, wake: &MainWake, pane: PaneFocus) -> Self {
        Self { holder: ViewHolder::of_window(window, wake), front: 0, behind: Vec::new(), pane, placed: None, rect: None, chords: Vec::new(), told: Vec::new(), focused: false, keys: false, clicked_from: None }
    }

    #[cfg(test)]
    pub(in crate::ui) fn told_is_empty(&self) -> bool {
        self.told.is_empty()
    }

    /// The page is shown now.
    pub(in crate::ui) fn shown(&self) -> bool {
        self.placed.is_some()
    }

    /// The page has the keys now.
    pub(in crate::ui) fn keys(&self) -> bool {
        self.keys
    }

    /// The chords the view is built to take from its page, for the next `build`; and which of them the page may keep by its title, or
    /// where `named_are_told` only name by it.
    pub(in crate::ui) fn set_chords(&mut self, chords: Vec<sot_webview::Chord>, by_title: sot_webview::ByTitle, named_are_told: bool) {
        (self.holder.by_title, self.holder.named_are_told) = (by_title, named_are_told);
        self.chords = chords;
    }

    /// The view is sent to `url`, keeping the page's place where only the fragment differs.
    pub(in crate::ui) fn navigate(&mut self, url: &str) {
        self.holder.navigate(url);
    }

    /// The page is asked whether it holds a frame; `drain` says what it answered, and one that is stuck answers nothing.
    pub(in crate::ui) fn ask(&mut self) {
        self.holder.with_view(|v| v.ask());
    }

    /// The view `view` is the pane's: the one before it is hidden, without the keys and what it told, and stands behind. A number no
    /// view has yet is a new view's, which `build` then makes, quiet while it is hidden.
    pub(in crate::ui) fn bring(&mut self, view: ViewId) {
        if self.front == view {
            return;
        }
        self.place(None);
        self.told.clear();
        let at = self.behind.iter().position(|(kept, _)| *kept == view);
        let next = at.map_or_else(|| self.holder.another(), |at| self.behind.swap_remove(at).1);
        let (left, holder) = (std::mem::replace(&mut self.front, view), std::mem::replace(&mut self.holder, next));
        if holder.has_view() {
            self.behind.push((left, holder));
        }
    }

    fn holder_of(&mut self, view: ViewId) -> Option<&mut ViewHolder> {
        if self.front == view { Some(&mut self.holder) } else { self.behind.iter_mut().find(|(kept, _)| *kept == view).map(|(_, holder)| holder) }
    }

    /// The view `view` is sent to `url`, in front or behind.
    pub(in crate::ui) fn send(&mut self, view: ViewId, url: &str) {
        self.holder_of(view).into_iter().for_each(|holder| holder.navigate(url));
    }

    /// A view is hidden first, so nothing of the empty page shows, then emptied.
    pub(in crate::ui) fn blank(&mut self, view: ViewId) {
        if self.front == view {
            self.place(None);
        }
        self.send(view, sot_webview::BLANK);
    }

    /// The view `view` is gone.
    pub(in crate::ui) fn end(&mut self, view: ViewId) {
        if self.front == view {
            self.ended();
        }
        self.behind.retain(|(kept, _)| *kept != view);
    }

    /// The pages of the views behind are kept: each is hidden, and says nothing the window hears but its end.
    pub(in crate::ui) fn ended_behind(&mut self) -> Vec<(ViewId, String)> {
        let said = |(view, holder): &mut (ViewId, ViewHolder)| holder.take_events(false).into_iter().map(|event| (*view, event)).collect::<Vec<_>>();
        self.behind.iter_mut().flat_map(said).filter_map(|(view, event)| if let sot_webview::Event::Gone(words) = event { Some((view, words)) } else { None }).collect()
    }

    /// Why no view can be made on this window, when none can.
    pub(in crate::ui) fn unavailable(&self) -> Option<&str> {
        self.holder.unavailable()
    }

    /// What the view said since the last frame: its chords are kept to run (`take_told`), and the rest is returned. An address off
    /// its origin is refused in the view; what it says of one is heard only where `hears_outside`, and only while the page shows.
    pub(in crate::ui) fn drain(&mut self, hears_outside: bool) -> Said {
        let mut said = Said::default();
        for event in self.holder.take_events(hears_outside && self.shown()) {
            match event {
                sot_webview::Event::Chord(index) => self.told.push((index, false)),
                sot_webview::Event::Named(index) => self.told.push((index, true)),
                sot_webview::Event::Titled(title) => said.titled = Some(title),
                sot_webview::Event::Answered { framed } => said.answered = Some(framed),
                sot_webview::Event::Gone(words) => said.ended.push(words),
                sot_webview::Event::TookKeys => said.took_keys = true,
                sot_webview::Event::Outside(url) => said.outside.push(url),
            }
        }
        said
    }

    /// The next window key the page told, which runs as if typed in the preview pane, and whether it is one the page's title names.
    /// The page has the keys (a chord came from it), so the frame that follows the focus away takes them back.
    pub(in crate::ui) fn take_told(&mut self) -> Option<(sot_webview::Chord, bool)> {
        while !self.told.is_empty() {
            let (index, named) = self.told.remove(0);
            if let Some(chord) = self.holder.chord(index) {
                (self.focused, self.keys) = (true, true);
                return Some((chord, named));
            }
        }
        None
    }

    /// One frame's placing of the view: `rect` is the pane's rectangle (kept for the next build), `at` where it shows or
    /// `None`, and `focus_here` that the window's focus is on the pane it fills. The keys follow the focus only where the
    /// view shows.
    pub(in crate::ui) fn settle(&mut self, rect: Option<Bounds>, at: Option<Bounds>, focus_here: bool) {
        self.pane_is(rect);
        if !focus_here {
            self.clicked_from = None;
        }
        let focused = at.is_some() && focus_here;
        if !focused {
            self.follow_focus(false);
        }
        self.place(at);
        if focused {
            self.follow_focus(true);
        }
    }

    /// The keys follow the window's focus: the page has them while its pane is focused and shown, the window otherwise.
    /// Told only at a change, so a click on the window that took them back is not undone.
    fn follow_focus(&mut self, focused: bool) {
        if std::mem::replace(&mut self.focused, focused) != focused {
            self.keys = focused;
            self.holder.with_view(|v| if focused { v.focus_view() } else { v.focus_parent() });
        }
    }

    /// A person's click into the page gave it the keys, with the window's focus on `from`: true where the window did not know it. A
    /// view that is not shown has none to take, and one that holds them already (the next click, and on Windows the view's
    /// word of the keys the window gave it) changes nothing.
    pub(in crate::ui) fn clicked(&mut self, from: PaneFocus) -> bool {
        if !self.shown() || self.keys {
            return false;
        }
        (self.focused, self.keys) = (true, true);
        self.clicked_from = Some(from).filter(|from| *from != self.pane);
        true
    }

    /// A press on the window outside the page takes the keys back, from a page a click of the person's gave them to as well;
    /// they stay with the window until the focus moves.
    pub(in crate::ui) fn took_back(&mut self) {
        self.keys = false;
        if self.shown() {
            self.holder.with_view(|v| v.focus_parent());
        }
    }

    /// The window regained the OS focus: the page has the keys again where it had them.
    pub(in crate::ui) fn focus_regained(&mut self) {
        if self.keys {
            self.holder.with_view(|v| v.focus_view());
        }
    }

    /// The next frame that shows the page with the focus on it gives it the keys, also where a press on the window took them back.
    pub(in crate::ui) fn keys_again(&mut self) {
        self.focused = self.keys;
    }

    /// A view can be made on this window.
    pub(in crate::ui) fn available(&self) -> bool {
        self.holder.unavailable().is_none()
    }

    /// The view shows (`at` is the pane's rectangle, which `pane_is` has already given it) or is hidden (`None`); it is told only what
    /// changed. Its keys follow the window's focus (`follow_focus`).
    pub(in crate::ui) fn place(&mut self, at: Option<Bounds>) {
        if self.placed == at {
            return;
        }
        let was_shown = std::mem::replace(&mut self.placed, at).is_some();
        if at.is_none() {
            if self.keys {
                // said and not left to the hide, which gives them up in the Linux helper; the Windows view's says nothing of them
                self.holder.with_view(|v| v.focus_parent());
            }
            // a hidden view has lost the keys: the frame that shows it again gives them back where the focus is still here
            (self.focused, self.keys) = (false, false);
        }
        self.holder.with_view(|v| match at {
            Some(_) if was_shown => {}
            Some(_) => v.show(),
            None => v.hide(),
        });
    }

    pub(in crate::ui) fn rescaled(&mut self, scale: f64) {
        self.holder.rescaled(scale);
        self.behind.iter_mut().for_each(|(_, holder)| holder.rescaled(scale));
    }

    /// Makes the view, hidden, on `url` at the pane's rectangle where the frames have laid it out.
    pub(in crate::ui) fn build(&mut self, url: String) -> Result<(), String> {
        self.placed = None;
        self.holder.build_at(url, &self.chords, self.rect)
    }

    /// The view is gone.
    pub(in crate::ui) fn ended(&mut self) {
        self.holder.end();
        self.placed = None;
    }

    /// The pane's rectangle this frame (`None` where it has none, which leaves the last): the view in front is given it at once, shown or
    /// hidden, so the next page loaded into a hidden view is laid out at the pane's size. One behind keeps its own until it is in front:
    /// the pane is another size for a session with another drawer, and a page left at a size and shown at it again is not laid out anew.
    fn pane_is(&mut self, rect: Option<Bounds>) {
        let Some(rect) = rect else { return };
        self.rect = Some(rect);
        self.holder.give(rect);
    }
}

/// Where the preview's page fills, or `None` where it is hidden: only while the pane decides on it, the pane has a
/// rectangle, no dialog covers the panes and the help's peek does not lie over the preview (while the home base shows no
/// frame is drawn, and the pane holds no page). The view is the system's, above everything the window draws, so what would
/// draw over it hides it instead.
pub(in crate::ui) fn pane_page_bounds(decided: bool, preview: ScreenRect, dialog: bool, help: Option<ScreenRect>) -> Option<Bounds> {
    let over = |a: ScreenRect, b: ScreenRect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
    let covered = dialog || help.is_some_and(|help| over(help, preview));
    pane_rect(preview).filter(|_| decided && !covered)
}

/// The preview pane's rectangle in the whole pixels inside it on every side, or `None` where it has no pixel.
pub(in crate::ui) fn pane_rect(preview: ScreenRect) -> Option<Bounds> {
    let (left, top, right, bottom) = (preview.x.ceil(), preview.y.ceil(), (preview.x + preview.w).floor(), (preview.y + preview.h).floor());
    (right > left && bottom > top).then(|| Bounds { x: left as i32, y: top as i32, width: (right - left) as u32, height: (bottom - top) as u32 })
}

impl State {
    /// The page the installed preview asks for: a `text/html` file of a project, on a computer whose daemon keeps a
    /// window's page place (an older one would spend one of the window's eight grants at each ask), with the generation
    /// of the install that asks. None while the home base shows: the page is quiet, and the cut back asks for it again.
    fn pane_page_wanted(&self) -> Option<Want> {
        let host = self.selected.host();
        (self.preview_source.mime() == Some("text/html") && self.home_slot_hosts.contains(host) && !self.home.shown())
            .then(|| self.previewed_files_path())
            .flatten()
            .map(|path| Want { page: Page { host: host.clone(), path }, generation: self.preview_source.generation(), row: self.active_ws_key() })
    }

    /// Run in the frame's upkeep: tells the owner what the preview asks for now.
    pub(in crate::ui) fn sync_pane_web(&mut self) {
        let want = self.pane_page_wanted();
        let opened = want.is_some() && self.preview_source.take_opened();
        self.pane_web_event(Event::Wants(want));
        if opened {
            self.pane_web_event(Event::Opened);
        }
        self.pane_web.tick(std::time::Instant::now());
    }

    /// The daemon's answer for the preview's slot.
    pub(in crate::ui) fn on_pane_opened(&mut self, event_host: HostKey, result: Result<sot_protocol::DocsOpenRes, String>) {
        let result = match result {
            Ok(sot_protocol::DocsOpenRes { url, stands }) => self
                .ensure_proxy_for_url(&event_host, &url, crate::ui::page_proxy::PageSource::Served)
                .map(|url| Grant { url, stands })
                .ok_or_else(|| "the page proxy to the computer is not open".to_string()),
            Err(words) => Err(words),
        };
        self.pane_web_event(Event::Granted(event_host, result));
    }

    /// One event of the owner, its effects carried out: an ask that cannot be sent is a refusal in words.
    pub(in crate::ui) fn pane_web_event(&mut self, event: Event) {
        for effect in self.pane_web.on(event) {
            match effect {
                Effect::Ask(Page { host, path }, keeps) => {
                    let ask = crate::net::transport::OutgoingReq::DocsOpen {
                        path,
                        direct: sot_protocol::ReplyScope::None,
                        shared: false,
                        slot: sot_protocol::PageSlot::Preview,
                        keeps,
                    };
                    if let Err(e) = self.send_to(&host, ask) {
                        tracing::warn!(error = %e, "failed to dispatch the preview page's docs.open");
                        self.pane_web_event(Event::Granted(host, Err("the page could not be asked for".into())));
                    }
                }
                Effect::Say(words) => self.preview_says(words),
                Effect::Front(view) => self.pane_page.bring(view),
                Effect::Build(view, url) => {
                    self.pane_page.bring(view);
                    // the window's own keys, as the one decider lets them run in the page's pane
                    let context = crate::ui::input::help::Context::web_chords();
                    let chords = self.bindings.view_chords_where(|a| context.allows(a));
                    self.pane_page.set_chords(chords, Vec::new(), false);
                    if let Err(words) = self.pane_page.build(url) {
                        self.pane_web_event(Event::Gone(view, words));
                    }
                }
                Effect::Navigate(view, url) => self.pane_page.send(view, &url),
                Effect::Blank(view) => self.pane_page.blank(view),
                Effect::End(view) => self.pane_page.end(view),
            }
        }
    }

    /// Run in the frame after the overlays are prepared, which are what can cover the preview: the page fills the
    /// preview's rectangle or is hidden. A notice or the nav spill that would draw over a page is not drawn
    /// (`prepare_overlays`).
    pub(in crate::ui) fn place_pane_page(&mut self, decided: bool, preview: ScreenRect, dialog: bool, help: Option<ScreenRect>) {
        let at = pane_page_bounds(decided, preview, dialog, help);
        self.pane_page.settle(pane_rect(preview), at, self.focus_prompts.focus() == PaneFocus::Preview);
    }

    /// The frame's drain of what the pane's views said: a chord is one of the window's own keys pressed inside the page
    /// (`run_page_chords` runs it once the frame is done), and its end falls back to the text with its words. A page in the preview sends nothing to the browser: an address off its
    /// origin, a new window and a download are refused in the view, and what it says of them is not heard (`o` opens the
    /// file in the browser).
    pub(in crate::ui) fn drain_pane_view(&mut self) {
        let (said, front) = (self.pane_page.drain(false), self.pane_page.front);
        for (view, words) in said.ended.into_iter().map(|words| (front, words)).chain(self.pane_page.ended_behind()) {
            self.pane_web_event(Event::Gone(view, words));
        }
        if said.took_keys {
            self.pane_page_took_keys();
        }
    }

    /// A person's click into the shown page gave it the keys: the focus moves to the preview pane, as the window's own key moves
    /// it, and the page is not given the keys again.
    fn pane_page_took_keys(&mut self) {
        if self.pane_page.clicked(self.focus_prompts.focus()) {
            self.person_acted();
            self.set_focus(PaneFocus::Preview);
            self.window.request_redraw();
        }
    }

    /// A press on the window outside a page, the preview's or the overview: the keys are the window's again, and the focus a click
    /// into the page moved is back on the pane it was taken from, where that pane is still drawn; a pane the press is in then takes
    /// it as at any press. The open Queue keeps them: it covers every pane, so what a press on the strip or a border finds has no
    /// use for them.
    pub(in crate::ui) fn take_keys_from_page(&mut self) {
        if self.overview.queue_open() {
            return self.overview_page.focus_regained();
        }
        let from = self.page_clicked_from();
        for page in [&mut self.pane_page, &mut self.overview_page, &mut self.widgets_page] {
            page.took_back();
            page.clicked_from = None;
        }
        self.tell_overview();
        let Some(from) = from else { return };
        let rects = self.pane_rects;
        let rect = match from {
            PaneFocus::NavTree => rects.nav,
            PaneFocus::Preview => rects.preview,
            PaneFocus::Llm => rects.llm,
            PaneFocus::Repl => rects.repl,
        };
        if rect.width > 0 && rect.height > 0 {
            self.set_focus(from);
            self.window.request_redraw();
        }
    }

    /// The pane a wheel step over the window scrolls: the focused one, and after a click into the shown page the pane the click
    /// took the focus from, since a step over the page is the page's and never reaches the window.
    pub(in crate::ui) fn wheel_pane(&self) -> PaneFocus {
        self.page_clicked_from().filter(|_| self.pane_page.shown() || self.overview_page.shown() || self.widgets_page.shown()).unwrap_or(self.focus_prompts.focus())
    }

    /// The pane a click into the page took the focus from, while the focus is still where the click put it; none under the Queue,
    /// which its key opened over that pane.
    fn page_clicked_from(&self) -> Option<PaneFocus> {
        let focus = self.focus_prompts.focus();
        let of = |page: &PaneView| page.clicked_from.filter(|_| focus == page.pane);
        of(&self.pane_page).or(of(&self.overview_page)).or(of(&self.widgets_page)).filter(|_| !self.overview.queue_open())
    }

    /// The next window key a page told, whether the page's title names it, and the pane that page is in.
    fn next_page_chord(&mut self) -> Option<(PaneFocus, (sot_webview::Chord, bool))> {
        [&mut self.pane_page, &mut self.overview_page, &mut self.widgets_page].into_iter().find_map(|page| Some((page.pane, page.take_told()?)))
    }

    /// Runs each window key the page told, as if typed in the page's pane (the window's focus moves there). One told as named is the
    /// Widgets page's, for it to go one level out with.
    pub(in crate::ui) fn run_page_chords(&mut self, event_loop: &ActiveEventLoop) {
        // one at a time: the page has the keys as each of its chords runs, whatever the one before it did with the focus
        while let Some((pane, (chord, named))) = self.next_page_chord() {
            self.focus_prompts.set_focus(pane);
            if named {
                self.widgets_page_goes_back();
            } else {
                crate::ui::input::keypress::page_chord(self, event_loop, chord);
            }
        }
    }
}

#[cfg(test)]
impl PaneView {
    /// A view of the recorder (`ViewHolder::recording`); `made` lists what it was asked to make.
    pub(in crate::ui) fn recording() -> (Self, std::rc::Rc<std::cell::RefCell<Vec<crate::ui::home_drive::Made>>>) {
        Self::recording_with(None)
    }

    /// One in the pane `pane`.
    pub(in crate::ui) fn recording_in(pane: PaneFocus) -> (Self, std::rc::Rc<std::cell::RefCell<Vec<crate::ui::home_drive::Made>>>) {
        let (view, made) = Self::recording();
        (Self { pane, ..view }, made)
    }

    /// One whose engine cannot make a view, with these words.
    pub(in crate::ui) fn recording_unable(words: &'static str) -> Self {
        Self::recording_with(Some(words)).0
    }

    /// One on a window where no view can be made at all, with the platform's words.
    pub(in crate::ui) fn recording_where_none_can_be_made(words: &'static str) -> Self {
        Self::holding(ViewHolder::recording_where_none_can_be_made(words)).0
    }

    fn recording_with(unable: Option<&'static str>) -> (Self, std::rc::Rc<std::cell::RefCell<Vec<crate::ui::home_drive::Made>>>) {
        Self::holding(ViewHolder::recording(unable))
    }

    fn holding((holder, made): (ViewHolder, std::rc::Rc<std::cell::RefCell<Vec<crate::ui::home_drive::Made>>>)) -> (Self, std::rc::Rc<std::cell::RefCell<Vec<crate::ui::home_drive::Made>>>) {
        (Self { holder, front: 0, behind: Vec::new(), pane: PaneFocus::Preview, placed: None, rect: None, chords: Vec::new(), told: Vec::new(), focused: false, keys: false, clicked_from: None }, made)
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
