//! The home base's glue to the window: the ask for its grant at the hub's hello, the grant's reply, the view the owner's
//! effects drive, the press, the cut in and the bounds. The owner is `home.rs`; the view is `sot-webview`'s.

use crate::ui::home::{page_to_ask, Effect, Event, HomeBase};
use crate::ui::render::cells::SURFACE_RGB;
use crate::ui::*;
use sot_webview::{Bounds, ByTitle, Chord, Events, Spec, Unavailable, View};

/// Makes the view for a spec: the window's own, or a test's.
type Opener = std::rc::Rc<dyn Fn(Spec) -> Result<Box<dyn View>, Unavailable>>;

/// One web view of the window and the queue it fills; nothing else touches either. The home page has one, and each page the preview
/// keeps another, each its own.
pub(in crate::ui) struct ViewHolder {
    open: Opener,
    wake: sot_webview::Wake,
    /// The queue of the view that stands, or of the last one built: each view has its own, so a view that ended and
    /// still pushes reaches no later view.
    events: Events,
    view: Option<Box<dyn View>>,
    bounds: Bounds,
    /// The rectangle the view was last given by `give`, none while it holds another.
    given: Option<Bounds>,
    scale: f64,
    /// What the page may keep of the chords by its title (`Spec::by_title`): the overview's alone.
    pub(in crate::ui) by_title: ByTitle,
    /// The window has those chords told as named, and leaves the page none (`Spec::named_are_told`): the Widgets page's.
    pub(in crate::ui) named_are_told: bool,
    /// The page is kept as it is left while its view is hidden, quiet (`Spec::quiet`) and at its size (`PaneView::settle`): the preview's.
    pub(in crate::ui) quiet: bool,
    /// The chords the view took from its page, in the order its events index them: the window's own keys.
    chords: Vec<Chord>,
    /// Why no view can be made on this window at all (the platform's answer, asked once): the window then asks for no grant.
    unavailable: Option<String>,
}

/// What one event did beyond the view: words for the status line, and whether a view could not be made.
#[derive(Default)]
pub(in crate::ui) struct Ran {
    says: Vec<String>,
    /// The press showed the page (the owner's `Show`).
    pressed: bool,
    /// Why the build made no view.
    unavailable: Option<String>,
}

impl ViewHolder {
    fn new(open: Opener, wake: sot_webview::Wake, bounds: Bounds, scale: f64, unavailable: Option<String>) -> Self {
        Self { open, events: Events::new(wake.clone()), wake, view: None, bounds, given: None, scale, by_title: Vec::new(), named_are_told: false, quiet: false, chords: Vec::new(), unavailable }
    }

    /// One for a page kept beside others in the same window, with no view yet: its page is quiet while it is hidden.
    pub(in crate::ui) fn another(&self) -> Self {
        Self { quiet: true, ..Self::new(self.open.clone(), self.wake.clone(), self.bounds, self.scale, self.unavailable.clone()) }
    }

    /// The chord the view tells of by `index`.
    pub(in crate::ui) fn chord(&self, index: usize) -> Option<Chord> {
        self.chords.get(index).copied()
    }

    /// Why no view can be made here, when none can.
    pub(in crate::ui) fn unavailable(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }

    /// The window's own: the view is made on `window`, and its events wake the loop.
    pub(in crate::ui) fn of_window(window: &MainWindow, wake: &MainWake) -> Self {
        let (made_on, wake) = (window.clone(), wake.clone());
        let size = window.inner_size();
        Self::new(
            std::rc::Rc::new(move |spec| sot_webview::open(&*made_on, spec)),
            std::sync::Arc::new(move || wake.wake()),
            fill(size),
            window.scale_factor(),
            sot_webview::available(&**window).err().map(|Unavailable(words)| words),
        )
    }

    /// Gives `event` to the owner and applies its effects in order; the words and the failed build are the caller's.
    pub(in crate::ui) fn run(&mut self, owner: &mut HomeBase, event: Event, chords: &[Chord]) -> Ran {
        let mut ran = Ran::default();
        let ended = matches!(event, Event::Gone(_));
        for effect in owner.on(event) {
            match effect {
                Effect::Say(words) => ran.says.push(words),
                Effect::Build(url) => {
                    if let Err(words) = self.build(url, chords) {
                        // The next press builds again; nothing is shown, so the owner's cut in has nothing to do.
                        let _ = owner.on(Event::Gone(words.clone()));
                        ran.unavailable = Some(words);
                    }
                }
                Effect::Navigate(url) => self.navigate(&url),
                Effect::Show => {
                    ran.pressed = true;
                    self.with_view(|v| {
                        v.show();
                        v.focus_view();
                    });
                }
                Effect::CutIn => self.with_view(|v| {
                    v.focus_parent();
                    v.hide();
                }),
                Effect::FocusView => self.with_view(|v| v.focus_view()),
            }
        }
        if ended {
            // Dropped after the cut, which gives the window the keys through the view.
            self.view = None;
        }
        ran
    }

    /// Makes the view, hidden, on `url` with `chords`, in the place of any that stands, with an `Events` of its own; or says
    /// why it could not.
    pub(in crate::ui) fn build(&mut self, url: String, chords: &[Chord]) -> Result<(), String> {
        self.build_at(url, chords, None)
    }

    /// `build` with the view's first rectangle `at`, where it is not the whole client area: a page that measures its view
    /// once, as it loads, measures this one.
    pub(in crate::ui) fn build_at(&mut self, url: String, chords: &[Chord], at: Option<Bounds>) -> Result<(), String> {
        self.events = Events::new(self.wake.clone());
        let spec = Spec { url, bounds: at.unwrap_or(self.bounds), chords: chords.to_vec(), by_title: self.by_title.clone(), named_are_told: self.named_are_told, quiet: self.quiet, background: SURFACE_RGB.into(), events: self.events.clone() };
        self.chords = chords.to_vec();
        let mut view = (self.open)(spec).map_err(|Unavailable(words)| words)?;
        view.set_zoom(self.scale);
        (self.view, self.given) = (Some(view), at);
        Ok(())
    }

    /// The view's rectangle, told at a change.
    pub(in crate::ui) fn give(&mut self, rect: Bounds) {
        if self.view.is_some() && self.given != Some(rect) {
            self.given = Some(rect);
            self.with_view(|v| v.set_bounds(rect));
        }
    }

    /// A view stands (it may be hidden, or empty).
    pub(in crate::ui) fn has_view(&self) -> bool {
        self.view.is_some()
    }

    pub(in crate::ui) fn navigate(&mut self, url: &str) {
        self.with_view(|v| v.navigate(url));
    }

    pub(in crate::ui) fn with_view(&mut self, call: impl FnOnce(&mut dyn View)) {
        if let Some(view) = self.view.as_mut() {
            call(&mut **view);
        }
    }

    /// The window's client area changed: the view fills it, shown or hidden.
    pub(in crate::ui) fn resized(&mut self, size: winit::dpi::PhysicalSize<u32>, scale: f64) {
        self.bounds = fill(size);
        let bounds = self.bounds;
        self.with_view(|v| v.set_bounds(bounds));
        self.rescaled(scale);
    }

    /// The view has ended: it is dropped (its events are heard no more), and the next build makes another.
    pub(in crate::ui) fn end(&mut self) {
        self.view = None;
    }

    /// The window's scale changed: the view lays its page out at it.
    pub(in crate::ui) fn rescaled(&mut self, scale: f64) {
        self.scale = scale;
        self.with_view(|v| v.set_zoom(scale));
    }

    /// Everything the view said since the last frame; its end is logged here, for every view. A page that does not show is not heard when it asks for an address
    /// outside its own: only the person looking at it can have followed a link.
    pub(in crate::ui) fn take_events(&mut self, shown: bool) -> Vec<sot_webview::Event> {
        let mut events = self.events.take();
        for event in &events {
            if let sot_webview::Event::Gone(words) = event {
                tracing::warn!(why = %without_addresses(words), "a web view of the window ended");
            }
        }
        events.retain(|e| shown || !matches!(e, sot_webview::Event::Outside(_)));
        events
    }
}

/// A view's words for the log: a word with a slash in it could be a page's address, which holds its grant, or a path, and is left out (the
/// Linux helper's end is told in the last line it wrote, whatever that was).
fn without_addresses(words: &str) -> String {
    let word = |w| if str::contains(w, ['/', '\\']) { "(left out)" } else { w };
    words.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

/// The tests' recorder of the `View` trait: each call in order, in place of an engine.
#[cfg(test)]
pub(in crate::ui) mod recorder {
    use sot_webview::{Bounds, View};
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, PartialEq)]
    pub(in crate::ui) enum Call {
        Show,
        Hide,
        /// The view was dropped: it is gone, and so is its page.
        Ended,
        SetBounds(Bounds),
        SetZoom(f64),
        Navigate(String),
        FocusView,
        FocusParent,
        Ask,
    }

    /// The order calls were made in across every probe of the process.
    static ORDER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    #[derive(Clone, Default)]
    pub(in crate::ui) struct Probe(Arc<Mutex<Vec<(u64, Call)>>>);

    impl Probe {
        pub(in crate::ui) fn calls(&self) -> Vec<Call> {
            self.0.lock().unwrap().iter().map(|(_, call)| call.clone()).collect()
        }

        /// Where in the process's order the last `call` of this probe was made: two probes' stamps tell which view was
        /// driven first.
        pub(in crate::ui) fn stamp_of(&self, call: &Call) -> Option<u64> {
            self.0.lock().unwrap().iter().rev().find(|(_, c)| c == call).map(|(stamp, _)| *stamp)
        }
    }

    pub(in crate::ui) struct Recorder(pub(in crate::ui) Probe);

    impl Recorder {
        fn record(&self, call: Call) {
            let stamp = ORDER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            (self.0).0.lock().unwrap().push((stamp, call));
        }
    }

    impl Drop for Recorder {
        fn drop(&mut self) {
            self.record(Call::Ended);
        }
    }

    impl View for Recorder {
        fn show(&mut self) {
            self.record(Call::Show);
        }
        fn hide(&mut self) {
            self.record(Call::Hide);
        }
        fn set_bounds(&mut self, bounds: Bounds) {
            self.record(Call::SetBounds(bounds));
        }
        fn set_zoom(&mut self, scale: f64) {
            self.record(Call::SetZoom(scale));
        }
        fn navigate(&mut self, url: &str) {
            self.record(Call::Navigate(url.into()));
        }
        fn focus_view(&mut self) {
            self.record(Call::FocusView);
        }
        fn focus_parent(&mut self) {
            self.record(Call::FocusParent);
        }
        fn ask(&mut self) {
            self.record(Call::Ask);
        }
    }
}

/// What a recording opener was asked to make, and the test's hold on it.
#[cfg(test)]
pub(in crate::ui) struct Made {
    pub(in crate::ui) url: String,
    pub(in crate::ui) probe: recorder::Probe,
    pub(in crate::ui) bounds: Bounds,
    pub(in crate::ui) chords: Vec<Chord>,
    pub(in crate::ui) by_title: ByTitle,
    pub(in crate::ui) named_are_told: bool,
    pub(in crate::ui) quiet: bool,
    pub(in crate::ui) events: Events,
}

#[cfg(test)]
impl ViewHolder {
    /// A view of the recorder on a 1000 by 600 area at scale 1, or one that says `unavailable`; `made` lists what it
    /// was asked to make.
    pub(in crate::ui) fn recording(unavailable: Option<&'static str>) -> (Self, std::rc::Rc<std::cell::RefCell<Vec<Made>>>) {
        Self::recording_with(unavailable, None)
    }

    /// One on a window where no view can be made at all, as every platform is for now.
    pub(in crate::ui) fn recording_where_none_can_be_made(words: &'static str) -> (Self, std::rc::Rc<std::cell::RefCell<Vec<Made>>>) {
        Self::recording_with(Some(words), Some(words.to_string()))
    }

    fn recording_with(unavailable: Option<&'static str>, never: Option<String>) -> (Self, std::rc::Rc<std::cell::RefCell<Vec<Made>>>) {
        let made = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let record = std::rc::Rc::clone(&made);
        let open: Opener = std::rc::Rc::new(move |spec: Spec| {
            if let Some(words) = unavailable {
                return Err(Unavailable(words.into()));
            }
            let probe = recorder::Probe::default();
            record.borrow_mut().push(Made { url: spec.url, probe: probe.clone(), bounds: spec.bounds, chords: spec.chords, by_title: spec.by_title, named_are_told: spec.named_are_told, quiet: spec.quiet, events: spec.events });
            Ok(Box::new(recorder::Recorder(probe)))
        });
        let area = winit::dpi::PhysicalSize::new(1000, 600);
        (Self::new(open, std::sync::Arc::new(|| {}), fill(area), 1.0, never), made)
    }
}

/// The whole client area.
fn fill(size: winit::dpi::PhysicalSize<u32>) -> Bounds {
    Bounds { x: 0, y: 0, width: size.width, height: size.height }
}

/// The home page's `docs.open`, with the rights the page has wherever it opens: every session's replies and the shared
/// right. Only the slot differs between the window's view and the browser.
fn home_request(path: String, slot: sot_protocol::PageSlot) -> OutgoingReq {
    OutgoingReq::DocsOpen { path, direct: sot_protocol::ReplyScope::All, shared: true, slot, keeps: Vec::new() }
}

impl State {
    /// A computer's hello: whether its daemon keeps a window's page place.
    pub(in crate::ui) fn note_page_slots(&mut self, host: &HostKey, keeps: bool) {
        if keeps {
            self.home_slot_hosts.insert(host.clone());
        } else {
            self.home_slot_hosts.remove(host);
        }
    }

    /// Why the home page cannot be a view, when it cannot: where no view can be made at all, or when the hub's daemon
    /// is older than the window's and keeps no page place, so a grant asked of it at each hello would spend one of the
    /// window's eight and its view would reload at each reconnect.
    pub(in crate::ui) fn home_view_unavailable(&self) -> Option<String> {
        if let Some(why) = self.home_view.unavailable() {
            return Some(why.to_string());
        }
        let hub = self.hub_host().ok()?;
        (!self.home_slot_hosts.contains(&hub)).then(|| "the hub's daemon is older than this window and keeps no place for the page".to_string())
    }

    /// The hub's hello: ask it for the home page's grant (the same URL again changes nothing), where a view can be made
    /// at all and its daemon keeps the page's place. The page is on the hub, and it is the one page that may have the
    /// shared right.
    pub(in crate::ui) fn ask_home_grant(&mut self, hello_host: &HostKey) {
        if self.home_view_unavailable().is_some() {
            return;
        }
        let Ok(hub) = self.hub_host() else { return };
        let Some(path) = page_to_ask(hello_host, &hub, self.settings.home_page.as_deref()).map(str::to_string) else {
            return;
        };
        if let Err(e) = self.send_to(hello_host, home_request(path, sot_protocol::PageSlot::HomeBase)) {
            tracing::warn!(error = %e, "failed to dispatch the home page's docs.open");
        }
    }

    /// The hub's answer for the home page's slot.
    pub(in crate::ui) fn on_home_opened(&mut self, event_host: HostKey, result: Result<String, String>) {
        let result = match result {
            Ok(url) => self
                .ensure_proxy_for_url(&event_host, &url, crate::ui::page_proxy::PageSource::Served)
                .ok_or_else(|| "home page \u{b7} the page proxy to the hub is not open".to_string()),
            Err(words) => {
                let hub = host_label(&self.hosts.declared_host, &event_host);
                Err(format!("home page \u{b7} {hub} did not grant it: {words}"))
            }
        };
        self.home_event(Event::Granted(result));
    }

    /// One event of the home base: the owner decides, the view and the status line carry it out. A press that finds no
    /// view to make opens the page in the browser instead, and says why.
    pub(in crate::ui) fn home_event(&mut self, event: Event) {
        if matches!(event, Event::Toggle) && !self.home.shown() {
            if self.settings.home_page.is_none() {
                self.status.set(crate::ui::home::NO_PAGE.to_string());
                return self.window.request_redraw();
            }
            // Where no view can be made the page was never asked for, so the press asks for it in the browser.
            if let Some(why) = self.home_view_unavailable() {
                self.home_in_browser(&why);
                return self.window.request_redraw();
            }
        }
        let not_come = format!("The home page has not come yet. {} goes back.", self.bindings.first_label(Action::HomeToggle));
        if matches!(event, Event::Toggle) && self.home.opens() {
            // Nothing is drawn while the page shows, and a view stands over the window only once its page has come: until then the
            // window's last frame is seen, so that frame says it.
            self.status.set(not_come.as_str());
            if let Err(e) = self.redraw() {
                tracing::error!(error = %e, "redraw failed");
            }
        }
        let chords = self.bindings.view_chords(Action::HomeToggle);
        // The page in the preview and the overview are above the full view where the system stacks child views by their
        // making (Windows): they hide first, at every press, so no frame has two. A press the owner refuses leaves them
        // hidden for one frame; the next places them again.
        if matches!(event, Event::Toggle) {
            self.pane_page.place(None);
            self.overview_page.place(None);
            self.widgets_page.place(None);
            self.end_unanswered_widgets_page();
            // no frame is drawn while the home base shows, so the overview is told here that it has lost the keys
            self.tell_overview();
        }
        let (pressed, was_shown) = (matches!(event, Event::Toggle), self.home.shown());
        let ran = self.home_view.run(&mut self.home, event, &chords);
        for words in ran.says {
            self.status.set(words);
        }
        if was_shown && !self.home.shown() {
            self.unsay(&not_come);
        }
        if pressed && was_shown != self.home.shown() {
            // The window is not seen while the page shows, so a mark armed before it is not earned by the time spent
            // there; the press that brings the window back starts a new wait, as a person's switch does.
            self.selected.arm_read_mark(was_shown, std::time::Instant::now());
        }
        if let (true, Some(why)) = (ran.pressed, ran.unavailable) {
            self.home_in_browser(&why);
        }
        self.window.request_redraw();
    }

    /// The home page as an ordinary grant with the same rights, which the reply opens in the OS browser.
    fn home_in_browser(&mut self, why: &str) {
        let Some(path) = self.settings.home_page.clone() else {
            return self.status.set(crate::ui::home::NO_PAGE.to_string());
        };
        let hub = match self.hub_host() {
            Ok(hub) => hub,
            Err(words) => return self.status.set(format!("home page \u{b7} {words}")),
        };
        // A press while the hub is down queues nothing: a browser opening at the next reconnect would be a surprise.
        if self.hosts.host_connected.get(&hub) != Some(&true) {
            let label = host_label(&self.hosts.declared_host, &hub);
            return self.status.set(format!("home page \u{b7} {label} is not connected; press again when it is"));
        }
        let words = match self.send_to(&hub, home_request(path, sot_protocol::PageSlot::None)) {
            Ok(()) => format!("home page \u{b7} opening it in the browser: {why}"),
            Err(e) => {
                tracing::warn!(error = %e, "failed to dispatch the home page's docs.open");
                "home page \u{b7} could not ask the hub for it".to_string()
            }
        };
        self.status.set(words);
    }

    /// Whether a key is the home key (`home.toggle`, whatever the person bound it to).
    pub(in crate::ui) fn is_home_key(&self, key: &winit::keyboard::Key, base: Option<&winit::keyboard::Key>, m: crate::ui::input::keybindings::Modifiers) -> bool {
        self.bindings.resolve(key, base, m, false, |a| a == Action::HomeToggle) == Some(Action::HomeToggle)
    }

    /// A key reached the window natively while the page shows: it goes to no pane, and the keys go back to the page.
    /// True when the page took it. The home key is not the page's: it goes on to its binding, which brings the window back.
    pub(in crate::ui) fn home_native_key(&mut self, is_home_key: bool) -> bool {
        let taken = self.home.shown() && !is_home_key;
        if taken {
            self.home_event(Event::FocusRegained);
        }
        taken
    }

    /// The frame's drain of what the view said: its chord is the home key pressed inside the page. The addresses the
    /// page asked to leave for come back for the caller to open (`open_outside`), none from a page that does not show.
    #[must_use]
    pub(in crate::ui) fn drain_home_view(&mut self) -> Vec<String> {
        let mut outside = Vec::new();
        for event in self.home_view.take_events(self.home.shown()) {
            match event {
                sot_webview::Event::Chord(_) => {
                    self.person_acted();
                    self.home_event(Event::Toggle);
                }
                sot_webview::Event::TookKeys => self.person_acted(),
                // asked for of the Widgets page alone
                sot_webview::Event::Named(_) | sot_webview::Event::Titled(_) | sot_webview::Event::Answered { .. } => {}
                sot_webview::Event::Gone(words) => self.home_event(Event::Gone(words)),
                sot_webview::Event::Outside(url) => outside.push(url),
            }
        }
        outside
    }
}

/// An address the home page or the overview asked to leave for, in the person's browser (`open_page` takes http and https only).
pub(in crate::ui) fn open_outside(url: &str) {
    if let Err(e) = crate::browser_open::open_page(url) {
        tracing::warn!(origin = %crate::browser_open::origin_of(url), error = %e, "a page's link was not opened");
    }
}

#[cfg(test)]
#[path = "home_drive_tests.rs"]
mod tests;

/// The glue's State fixtures: a `State` exists only inside a native window, so they run in the window_minimized target's
/// fixtures child (`ui/app/native_children.rs`).
#[cfg(all(test, feature = "test-window-progress"))]
#[path = "home_native_fixture_tests.rs"]
pub(in crate::ui) mod native_fixture;
