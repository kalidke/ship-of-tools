//! The Linux helper: wry's view on WebKitGTK 4.1 as a child X window of the window of another process, on this process's
//! own GTK main loop, so the window itself links no GTK or WebKit. It reads [`Command`] lines from standard input, writes a
//! [`Hello`] and then one [`Event`] line each to standard output, and ends when standard input does.

mod parking;
mod x11;

use std::cell::{Cell, RefCell};
use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::rc::Rc;

use gtk::glib;
use gtk::glib::prelude::ToValue;
use gtk::glib::translate::{from_glib_borrow, from_glib_full, ToGlibPtr};
use gtk::prelude::{Cast, ContainerExt, GtkMenuExt, GtkWindowExt, MenuShellExt, ObjectExt, PopoverExt, WidgetExt};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle};
use webkit2gtk::{
    ContextMenu, ContextMenuAction, ContextMenuExt, ContextMenuItemExt, NavigationPolicyDecision, NavigationPolicyDecisionExt, NetworkError,
    NetworkProxyMode, NetworkProxySettings, OptionMenu, OptionMenuExt, PolicyDecisionExt, PolicyDecisionType, PolicyError, SettingsExt,
    URIRequestExt, WebContextExt, WebResourceExt, WebViewExt, WebsiteDataManagerExt,
};
use wry::WebViewExtUnix;

use crate::chord::from_gdk_key;
use crate::wire::{Command, Hello, PROTOCOL};
use crate::rules::{keep_fragment, Left, Repeats, ASKED, BLANK, DEAD_PROXY};
use crate::{Bounds, ByTitle, Chord, ChordKey, Event, Origin};

use parking::{same_document, Came, Parking, Settle, Show, Stand, FIRST_DRAW, PARKED_Y};
use x11::X;

fn say<T: serde::Serialize>(line: &T) {
    if let Ok(mut text) = serde_json::to_string(line) {
        text.push('\n');
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    }
}

/// A window of another process, given by its X id.
struct Foreign(u64);

impl HasWindowHandle for Foreign {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Xlib(XlibWindowHandle::new(self.0 as _));
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn rect(b: Bounds) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::PhysicalPosition::new(b.x, b.y).into(),
        size: wry::dpi::PhysicalSize::new(b.width, b.height).into(),
    }
}

/// What the view's handlers share, all on the GTK thread.
#[derive(Default)]
struct Page {
    /// The window's chords, which it is told by their index here.
    chords: Vec<Chord>,
    /// `Gone` has been told and the helper is ending.
    ended: Cell<bool>,
    /// The hardware key of the chord last told, or of the Escape the page got last, while it is held: its repeats are taken and not told.
    held: Cell<u16>,
    /// The keys whose press was not the page's, until each is released (a bit for each hardware key): those that were down when the
    /// keyboard came to the view, and those a list of the page's took. A press of one is the person's earlier press going on, and is
    /// taken and not told as a chord.
    begun_elsewhere: Cell<[u8; 32]>,
    /// The chords the page's title names now: they are the page's while it stands, or the window's to tell of as named.
    left: RefCell<Left>,
    named_are_told: bool,
    /// The hardware key of the one the page got last, while it is held: its repeats are the page's.
    page_held: Cell<u16>,
    /// The hardware key and the X time of the last chord the page got.
    page_got: Cell<Option<(u16, u32)>>,
    /// The X time of the newest press WebKit was given, and whether the press now with it is that one, given for the first time.
    newest_press: Cell<Option<u32>>,
    first_time: Cell<bool>,
}

impl Page {
    /// The view is over: told once, and the helper ends, since the window builds a new one.
    fn gone(&self, words: &str) {
        if !self.ended.replace(true) {
            say(&Event::Gone(words.into()));
            gtk::main_quit();
        }
    }

    /// Which of the window's chords `key` is by its value and the modifiers held, whoever has it.
    fn named(&self, key: &gtk::gdk::EventKey) -> Option<usize> {
        use gtk::gdk::ModifierType as Held;
        let state = key.state();
        let chord = from_gdk_key(
            *key.keyval(),
            state.contains(Held::CONTROL_MASK),
            state.contains(Held::MOD1_MASK),
            state.contains(Held::SHIFT_MASK),
            state.contains(Held::SUPER_MASK),
        )?;
        self.chords.iter().position(|taken| *taken == chord)
    }

    /// Which of the window's chords `key` is: none for one the page's title leaves to it (`Left::gives`). A press goes on as it began,
    /// whatever the title says since: the repeats of one the page got are the page's or no one's, those of one the window took, or begun
    /// elsewhere, are not the page's, and a press the page got is its own when WebKit has the view given it again.
    fn chord(&self, key: &gtk::gdk::EventKey) -> Option<usize> {
        let (index, code) = (self.named(key)?, key.hardware_keycode());
        let press = Some((code, key.time()));
        if self.page_got.get() == press {
            return None;
        }
        let begins = !self.named_are_told && self.held.get() != code && !self.is_begun_elsewhere(code);
        if let Some(repeats) = begins.then(|| self.left.borrow_mut().gives(&self.chords[index])).flatten() {
            self.page_got.set(press);
            match repeats {
                Repeats::ThePages => self.page_held.set(code),
                Repeats::NoOnes => self.held.set(code),
            }
            return None;
        }
        (self.page_held.get() != code).then_some(index)
    }

    fn is_begun_elsewhere(&self, code: u16) -> bool {
        self.begun_elsewhere.get()[code as usize / 8] >> (code % 8) & 1 == 1
    }

    /// The window is told of its chord at the press that begins it: not at a repeat of a held key, nor at a press of one begun elsewhere.
    fn tell_chord(&self, index: usize, key: &gtk::gdk::EventKey, first: impl FnOnce()) {
        let code = key.hardware_keycode();
        if !self.is_begun_elsewhere(code) && self.held.replace(code) != code {
            first();
            let named = self.named_are_told && self.left.borrow().names(&self.chords[index]);
            say(&if named { Event::Named(index) } else { Event::Chord(index) });
        }
    }

    /// The press of a key went to a list of the page's.
    fn pressed_in_list(&self, code: u16) {
        let mut keys = self.begun_elsewhere.get();
        keys[code as usize / 8] |= 1 << (code % 8);
        self.begun_elsewhere.set(keys);
    }

    /// The release ends the hold of a key.
    fn released(&self, code: u16) {
        let mut keys = self.begun_elsewhere.get();
        keys[code as usize / 8] &= !(1 << (code % 8));
        self.begun_elsewhere.set(keys);
        for held in [&self.held, &self.page_held] {
            if held.get() == code {
                held.set(0);
            }
        }
    }

    /// Forgets the keys not in `down`: their release went elsewhere.
    fn only_down(&self, down: [u8; 32]) {
        let was = self.begun_elsewhere.get();
        self.begun_elsewhere.set(std::array::from_fn(|i| was[i] & down[i]));
        for held in [&self.held, &self.page_held] {
            let code = held.get() as usize;
            if down[code / 8] >> (code % 8) & 1 == 0 {
                held.set(0);
            }
        }
    }

    /// WebKit is about to be given the press made at `time`. It is given a press a second time when its page has not taken it, and
    /// newer ones may have been typed meanwhile: such a press is never newer than the newest.
    fn given(&self, time: u32) {
        let newer = self.newest_press.get().is_none_or(|newest| time.wrapping_sub(newest) as i32 > 0);
        self.first_time.set(newer);
        if newer {
            self.newest_press.set(Some(time));
        }
    }
}

/// A page's own frames with no address of their own reach no network, so they load whatever origin is granted.
fn is_inline(url: &str) -> bool {
    url == "about:blank" || url == "about:srcdoc"
}

/// Tells the window of an address its browser is for: only `http` and `https` addresses are told outside, so the window
/// is handed no `data` page, no `file` and no other scheme to weigh.
fn say_outside(url: String) {
    let web = |scheme: &str| url.len() > scheme.len() && url.as_bytes()[..scheme.len()].eq_ignore_ascii_case(scheme.as_bytes());
    if web("http://") || web("https://") {
        say(&Event::Outside(url));
    }
}

/// The built view and the X windows the helper moves the keyboard between.
struct Live {
    view: wry::WebView,
    x: X,
    parent: u64,
    /// wry's container window, which the view's rectangle is.
    container: u64,
    /// WebKit's own window, a child of wry's container.
    inner: u64,
    /// The two GDK windows of the view (wry's container and WebKit's own) with the events each selected: the keys are
    /// taken out of both while the view does not hold them.
    keyed: [(gtk::gdk::Window, gtk::gdk::EventMask); 2],
    /// The origin the view admits; `Navigate` moves it before it loads, since the handler sees that load too.
    origin: Rc<RefCell<Origin>>,
    page: Rc<Page>,
    /// The rectangle last given, by `Open` or `Bounds`, and the size of the one WebKit last drew at: that of the last given while the
    /// view was mapped.
    bounds: Bounds,
    drawn: (u32, u32),
    /// Where the view stands between pages, and what moves it.
    parking: Parking,
    /// The page makes no sound while the window has the view hidden (`Spec::quiet`). WebKit itself stops an unmapped page's drawing and
    /// slows its timers.
    quiet: bool,
    /// The window gave the view the keys before it was mapped: X gives none to a window that is not, so they follow at the map.
    keys_due: bool,
    /// The view has the keys, and whether the page was last told so (`tell_page`).
    holds: bool,
    told: bool,
}

/// The X id of a GTK window.
fn xid(window: Option<gtk::gdk::Window>) -> Option<u64> {
    window.and_then(|w| w.downcast::<gdkx11::X11Window>().ok()).map(|w| w.xid())
}

impl Live {
    /// Built hidden, in `parent`, with no page and no host channel (no IPC handler, so no `window.ipc`), that loads
    /// `origin` only, takes `chords` from the page (but for those its title leaves it, `by_title`), and reaches this computer only.
    fn build(parent: u64, bounds: Bounds, origin: Origin, chords: Vec<Chord>, (by_title, named_are_told): (ByTitle, bool), quiet: bool) -> Result<Live, String> {
        let x = X::open()?;
        let origin = Rc::new(RefCell::new(origin));
        let page = Rc::new(Page { chords, named_are_told, ..Page::default() });
        let view = wry::WebViewBuilder::new()
            .with_bounds(rect(bounds))
            // Nothing is mapped in the window before a page has drawn: wry maps its container window, painted black, at the
            // build unless it is told not to, and the build takes a while.
            .with_visible(false)
            .with_incognito(true)
            // A download is refused and told to the window.
            .with_download_started_handler(|url, _| {
                say_outside(url);
                false
            })
            .build_as_child(&Foreign(parent))
            .map_err(|e| e.to_string())?;
        // wry maps its container at the build whatever it was asked and can hide it only after the build returns: hidden
        // before anything else is set up, so no black rectangle shows while the rest is.
        let _ = view.set_visible(false);
        // shown again for the reason `set_visible` gives, so a rectangle given while the view is hidden reaches the page
        view.webview().show();
        // The proxy is set before the first address, so nothing is asked of the network before it is in force. wry's own
        // setting gives WebKit no exempt names, so loopback would go to the dead proxy too.
        let wk = view.webview();
        let manager = wk.context().and_then(|c| c.website_data_manager()).ok_or("the view has no data manager")?;
        let exempt = ["127.0.0.1"];
        manager.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut NetworkProxySettings::new(Some(DEAD_PROXY), &exempt)));
        // The proxy carries http and https only; a page's WebRTC would send UDP to any address, so it is off.
        WebViewExt::settings(&wk).ok_or("the view has no settings")?.set_enable_webrtc(false);
        wk.set_is_muted(quiet);
        // A navigation off the granted origin and a new window are refused; the window is told only of one a person
        // started with a click, so a frame, a script or a redirect that goes elsewhere is refused and says nothing.
        let admit = origin.clone();
        wk.connect_decide_policy(move |_, decision, kind| {
            let new_window = match kind {
                PolicyDecisionType::NavigationAction => false,
                PolicyDecisionType::NewWindowAction => true,
                _ => return false,
            };
            let Some(action) = decision.dynamic_cast_ref::<NavigationPolicyDecision>().and_then(|d| d.navigation_action()) else {
                decision.ignore();
                return true;
            };
            let url = action.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();
            if !new_window && (is_inline(&url) || admit.borrow().admits(&url)) {
                decision.use_();
            } else {
                decision.ignore();
                if action.is_user_gesture() {
                    say_outside(url);
                }
            }
            true
        });
        // A load that is cancelled (a refused redirect, one that another replaced) tells nothing; any other is the end.
        let load = page.clone();
        wk.connect_load_failed(move |_, _, _, why| {
            if !(why.matches(NetworkError::Cancelled) || why.matches(PolicyError::FrameLoadInterruptedByPolicyChange)) {
                load.gone("the page did not load");
            }
            false
        });
        let ended = page.clone();
        wk.connect_web_process_terminated(move |_, _| ended.gone("the web process ended"));
        // wry destroys the view when the page closes its window, and its handlers go with it: the destroy is what is seen.
        let ended = page.clone();
        wk.connect_destroy(move |_| ended.gone("the page closed its window"));
        // A chord of the window's is taken before the page: GTK runs this handler before the widget's own, and stopping
        // it keeps the key from the page. A held chord is told once.
        let held = page.clone();
        wk.connect_key_press_event(move |_, key| match held.chord(key) {
            Some(index) => {
                held.tell_chord(index, key, || ());
                glib::Propagation::Stop
            }
            None => {
                held.given(key.time());
                glib::Propagation::Proceed
            }
        });
        // WebKit tells of a title that ends with its page too, when the next page or the empty one is committed.
        let named = page.clone();
        wk.connect_title_notify(move |w| {
            let title = w.title().unwrap_or_default();
            named.left.borrow_mut().titled(&by_title, &title);
            if named.named_are_told {
                say(&Event::Titled(title.into()));
            }
        });
        // WebKit lets a press pass by, and this handler runs, as the second pass of a key (or under a script's dialog, where a press
        // given again passes by again): the page has answered that it did not take it, and WebKit marks its next press as that one
        // and has GTK deliver the key again. GTK delivers no press to a window that is not viewable, so an answer that comes after
        // a hide leaves the mark, and the first key typed once the view is shown again would be let pass in its place. That one is
        // given again: the mark is spent, and the page gets it. WebKit has no call that clears the mark, and says nothing of an
        // answer still to come.
        let passed = page.clone();
        wk.connect_local("key-press-event", true, move |args| {
            let (Ok(view), Ok(event)) = (args[0].get::<gtk::Widget>(), args[1].get::<gtk::gdk::Event>()) else { return Some(false.to_value()) };
            Some((passed.first_time.get() && view.event(&event)).to_value())
        });
        // A busy page opens what a person pressed for when it can, and the window may have taken the keys meanwhile. A list or a menu takes
        // the keyboard as it opens, so it is refused before: closed after, it had lost the window a key typed at that moment. A calendar has
        // no signal of its own and takes GTK's grab alone, so it is closed by the rule of `with_live` as soon as it has that.
        // The signals are connected by name: the crate's own calls end the helper where WebKit gives no event, as for a list opened by a key.
        let holds = || LIVE.with(|live| live.borrow().as_ref().is_some_and(|l| l.holds));
        wk.connect_local("show-option-menu", false, move |args| {
            let refused = !holds();
            if let (true, Ok(menu)) = (refused, args[1].get::<OptionMenu>()) {
                // WebKit takes a close only once this signal is over, and opens no list of the box again while it has none
                glib::idle_add_local_once(move || menu.close());
            }
            Some(refused.to_value())
        });
        wk.connect_local("context-menu", false, move |args| {
            if let Ok(menu) = args[1].get::<ContextMenu>() {
                menu.items().iter().filter(|item| item.stock_action() == ContextMenuAction::InsertEmoji).for_each(|item| menu.remove(item));
            }
            Some((!holds()).to_value())
        });
        wk.connect_grab_notify(|_, back| {
            if !back {
                glib::idle_add_local_once(|| with_live(|_| ()));
            }
        });
        // A press in the page is a person going to type there: the keyboard goes to the page, as the window's own call gives it.
        // The window is told of each press, once: GTK follows a second press of a double click with a pseudo event of its own.
        wk.connect_button_press_event(|_, press| {
            with_live(|l| l.focus_from_press());
            if press.event_type() == gtk::gdk::EventType::ButtonPress {
                say(&Event::TookKeys);
            }
            glib::Propagation::Proceed
        });
        // GTK lays a toplevel out at a tick of its window's frame clock, and wry's container, a foreign window to GDK, has none: a date's
        // calendar and the words over a box to be filled in, popovers that GTK draws inside the toplevel, stayed one pixel large off its
        // corner, the calendar with every key. While it is mapped the layout is asked at once instead, and given here, at the size the view
        // last had, where there is a popover: one after a show, before WebKit has a frame to draw, shows a black one. GTK's own answer
        // would size the window itself and hold back its drawing until the X server told of that.
        let toplevel = wk.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()).ok_or("the view has no toplevel")?;
        toplevel.connect_map(|top| top.set_resize_mode(gtk::ResizeMode::Immediate));
        toplevel.connect_unmap(|top| top.set_resize_mode(gtk::ResizeMode::Queue));
        toplevel.connect_check_resize(|top| {
            if !top.is_mapped() {
                return;
            }
            top.stop_signal_emission_by_name("check-resize");
            let mut popover = false;
            top.forall(|w| popover |= w.is::<gtk::Popover>());
            if popover {
                let top = top.clone();
                glib::idle_add_local_once(move || top.size_allocate(&top.allocation()));
            }
        });
        // wry's container and WebKit's window both paint black when mapped; with no background the server keeps what is
        // on the screen, so a cut back to the page shows no black frame.
        let container_window = wk.toplevel().and_then(|t| t.window()).ok_or("the view has no window")?;
        let inner_window = wk.window().ok_or("the view has no inner window")?;
        let container = xid(Some(container_window.clone())).ok_or("the view has no window")?;
        let inner = xid(Some(inner_window.clone())).ok_or("the view has no inner window")?;
        x.background_none(container);
        x.background_none(inner);
        let keyed = [(container_window.events(), container_window), (inner_window.events(), inner_window)].map(|(mask, w)| (w, mask));
        // The engine's events of the page's load and its first draw: the view's stand moves on them.
        wk.connect_load_changed(|w, event| {
            let resource = w.main_resource().and_then(|r| r.uri()).map(|u| u.to_string());
            let now = w.uri().map(|u| u.to_string());
            with_live(|l| {
                let Came { map, settle } = l.parking.load(event, now.as_deref(), resource.as_deref());
                if map {
                    l.park();
                }
                if let Some((ticket, after)) = settle {
                    glib::timeout_add_local_once(after, move || with_live(|l| l.settle(ticket)));
                }
            });
        });
        wk.connect_draw(|_, _| {
            with_live(|l| l.drew());
            glib::Propagation::Proceed
        });
        let live = Live { view, x, parent, container, inner, keyed, origin, page, bounds, drawn: (bounds.width, bounds.height), parking: Parking::new(), quiet, keys_due: false, holds: false, told: false };
        live.keys(false);
        live.x.hear_focus(inner);
        live.x.hear_focus(parent);
        watch(live.x.socket());
        Ok(live)
    }

    fn set_visible(&mut self, on: bool) {
        let _ = self.view.set_visible(on);
        // wry hides WebKit's widget with the window, and GTK allocates a hidden widget no size, so a rectangle given while the
        // view is hidden never reached the page (it kept the size it had when it was hidden, and a page that loaded then
        // measured that). The widget alone is shown again: it stays unmapped under the hidden window, so nothing is drawn and
        // the page is still hidden to WebKit, and the window's allocation reaches it.
        if !on {
            self.view.webview().show();
        }
    }

    /// The view's rectangle where it is kept while it is parked.
    fn parked_at(b: Bounds) -> Bounds {
        Bounds { y: PARKED_Y, ..b }
    }

    fn show(&mut self) {
        self.view.webview().set_is_muted(false);
        match self.parking.show(self.drawn != (self.bounds.width, self.bounds.height)) {
            Show::Map => self.map(),
            Show::Wait => {}
            Show::Draw(ticket) => {
                self.park();
                glib::timeout_add_local_once(FIRST_DRAW, move || with_live(|l| l.settle(ticket)));
            }
        }
    }

    /// The view's rectangle is another. A hidden view takes it as it is, and is drawn at it when it is shown.
    fn set_bounds(&mut self, b: Bounds) {
        self.bounds = b;
        if self.parking.stand() != Stand::Unmapped {
            self.drawn = (b.width, b.height);
        }
        let _ = self.view.set_bounds(rect(if self.parking.stand() == Stand::Parked { Self::parked_at(b) } else { b }));
    }

    /// The view stands in its rectangle.
    fn map(&mut self) {
        self.drawn = (self.bounds.width, self.bounds.height);
        self.set_visible(true);
        // A view built at another rectangle than the one it is shown at has its page laid out at the build's size after the
        // show, whatever `Bounds` said meanwhile (measured: built at the window's area, given the pane's, shown); the
        // same rectangle given again after the show lays it out at the rectangle.
        let _ = self.view.set_bounds(rect(self.bounds));
        if self.keys_due {
            self.keyed[0].0.display().sync();
            self.focus_from_window(self.inner);
        }
    }

    fn is_mapped(&self) -> bool {
        self.view.webview().is_mapped()
    }

    fn hide(&mut self) {
        self.view.webview().set_is_muted(self.quiet);
        // whatever becomes of the view: a parked one stays mapped, and X would leave it the keys until its unmap
        self.give_up_keys();
        if self.parking.hide() {
            self.set_visible(false);
        }
    }

    /// The view stands mapped where no part of the window is, drawing.
    fn park(&mut self) {
        self.drawn = (self.bounds.width, self.bounds.height);
        let away = Self::parked_at(self.bounds);
        // moved before it is mapped, or it is mapped for a moment where the page it left was
        self.x.move_to(self.container, away.x, away.y);
        let _ = self.view.set_bounds(rect(away));
        let _ = self.view.set_visible(true);
    }

    /// `url` is loaded, and given to the view (`parking.rs` says what that does to where it stands): a view parked is settled when
    /// its page has drawn, or `PARK_BOUND` after the page's document came, whichever comes first.
    fn load(&mut self, url: &str) {
        let _ = self.view.load_url(url);
        let spelled = self.view.webview().uri();
        if self.parking.give(url, spelled.as_deref()) {
            self.park();
        }
    }

    /// The page given with `ticket` has drawn (or its bound has come).
    fn settle(&mut self, ticket: u64) {
        match self.parking.settle(ticket) {
            Settle::MoveIn => self.map(),
            Settle::Unmap => {
                // a parked view can be given the keys with no show asked
                self.give_up_keys();
                self.set_visible(false);
            }
            Settle::Nothing => {}
        }
    }

    /// WebKit's widget drew.
    fn drew(&mut self) {
        if let Some(ticket) = self.parking.drew() {
            // never from the draw itself: the view moves in the next turn of the loop
            glib::idle_add_local_once(move || with_live(|l| l.settle(ticket)));
        }
    }

    fn navigate(&mut self, url: &str) {
        if url == BLANK {
            // The empty page parks the view too: a rectangle the pane gives while it waits reaches a view that is mapped at once,
            // and an unmapped one at its map, after the next page's first script has measured the old one.
            self.load(url);
            return;
        }
        let Some(origin) = Origin::of(url) else { return };
        *self.origin.borrow_mut() = origin;
        let current = self.view.webview().uri().map(|u| u.to_string()).unwrap_or_default();
        let target = keep_fragment(&current, url);
        // A fragment on the page the view holds moves inside it, with no load: nothing is awaited, and nothing is parked.
        if same_document(&current, &target) {
            let _ = self.view.load_url(&target);
        } else {
            self.load(&target);
        }
    }

    /// The window moves the keyboard to the view or takes it back (`FocusView`, `FocusParent`), which it may do only with the
    /// keyboard its own program has: a person typing in another program keeps it there, whatever the window does with the view
    /// meanwhile. A view refused the keyboard is as it was, and the window gives it again when a person comes back to it; a view
    /// it is taken from gives up what it has.
    fn focus_from_window(&mut self, window: u64) {
        self.keys_due = window == self.inner && !self.is_mapped();
        if self.keys_due {
            return;
        }
        self.x.focus_from_inside(self.parent, window);
        if window != self.inner {
            self.give_up_keys();
        }
    }

    /// A person pressed in the page: the keyboard goes there, from another program too.
    fn focus_from_press(&mut self) {
        self.x.focus(self.inner);
    }

    /// A view that leaves the window's sight holds no keys. The X focus goes to the window where the view has it, and stays where it
    /// is where another program does; a parked view, which stays mapped, would keep the focus without it. The view's windows then
    /// select no key event, as after `FocusParent`: a view shown again takes no key under the pointer until it is given the keys
    /// or clicked.
    fn give_up_keys(&mut self) {
        if self.x.focused() == self.inner {
            self.x.focus(self.parent);
        }
        (self.keys_due, self.holds) = (false, false);
    }

    /// The page is told where the keys are, and the view selects keys, by where X says the focus is, whoever moved it: this helper,
    /// a click, an unmap, or another program. The view has the keys once the focus is on WebKit's window, and has them no more
    /// once it is anywhere but there or on the window itself. On the window it is on its way: a window manager puts it there at a
    /// click into the page, and the press, or the window's `FocusView`, gives it back; the page is told nothing of that, and the
    /// window that keeps it says so (`FocusParent`, or a hide).
    fn tell_page(&mut self) {
        loop {
            let moved = self.x.focus_moved();
            if moved {
                let at = self.x.focused();
                self.holds = at == self.inner || (self.holds && at == self.parent);
            }
            if self.holds != self.told {
                self.told = self.holds;
                self.page.only_down([0; 32]);
                self.page.begun_elsewhere.set(if self.holds { self.take_keys() } else { [0; 32] });
                if !self.holds {
                    self.keys(false);
                }
                self.tell_gtk(self.holds);
            } else if !moved {
                return;
            } else if self.holds {
                // a key may have been released while the focus was on the window, where its release went
                self.page.only_down(self.x.keys_down());
            }
            // each question to the server may have taken the event of a later move off the socket, which no one would then be woken for
        }
    }

    /// The view selects key events, and the keys that were down before it did and still are: each was begun elsewhere, and a press
    /// of it is not told as a chord here until it has been released, so a chord the window took is not taken again by the page it
    /// opens. X gives a key to the deepest window under the pointer that selects it, at or below the focus window, so a view the
    /// keys are not given to selects none: a pointer resting over the page does not take the window's keys.
    ///
    /// Read once, a key let go between the reading and the selection would count as down for good: its release reaches no one, and
    /// its next press, a new one, would be taken and not told. So the server has the selection before the second reading.
    fn take_keys(&self) -> [u8; 32] {
        let before = self.x.keys_down();
        self.keys(true);
        self.keyed[0].0.display().sync();
        let now = self.x.keys_down();
        std::array::from_fn(|i| before[i] & now[i])
    }

    /// GTK is told whether the view holds the keys, by the one focus change GDK gives a window of its own. wry's container is
    /// a window GDK did not make (a foreign one), and GDK follows the X focus of its own toplevels only, so a move of the X
    /// focus reaches no part of GTK: the GTK window is never active, WebKit's view never has the focus, and the page hears no
    /// `focus` or `blur` and its `document.hasFocus()` stays false, though its keys arrive. Given the change, the GTK window
    /// turns active or not, and its focus widget, WebKit's view, gets or loses the focus, as for a window GDK made.
    fn tell_gtk(&self, held: bool) {
        let Some(top) = self.view.webview().toplevel() else { return };
        let Some(window) = top.window() else { return };
        // SAFETY: `gdk_event_new` returns an event this code owns, given to `from_glib_full`, whose drop frees it with the
        // reference to `window` that `to_glib_full` added; the fields set are those of a focus change.
        let event: gtk::gdk::Event = unsafe {
            let event = gtk::gdk::ffi::gdk_event_new(gtk::gdk::ffi::GDK_FOCUS_CHANGE);
            (*event).focus_change.window = window.to_glib_full();
            (*event).focus_change.send_event = 1;
            (*event).focus_change.in_ = i16::from(held);
            from_glib_full(event)
        };
        top.event(&event);
    }

    /// The view's windows select key events, or none.
    fn keys(&self, held: bool) {
        use gtk::gdk::EventMask as Mask;
        for (window, selected) in &self.keyed {
            window.set_events(if held { *selected } else { *selected & !(Mask::KEY_PRESS_MASK | Mask::KEY_RELEASE_MASK) });
        }
    }

    /// WebKit lays a page out at the scale of the resource database's Xft.dpi by itself, so the zoom is what the window's
    /// scale has over that.
    fn zoom(&mut self, scale: f64) {
        let dpi = gtk::Settings::default().map(|s| s.property::<i32>("gtk-xft-dpi")).filter(|d| *d > 0);
        let _ = self.view.zoom(scale / (f64::from(dpi.unwrap_or(96 * 1024)) / 1024.0 / 96.0));
    }
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

/// A view without the keys has nothing open over it: a list left open, or one a busy page opens after the window hid it, would keep the
/// keyboard from the window or from another program.
fn with_live(f: impl FnOnce(&mut Live)) {
    let holds = LIVE.with(|live| {
        live.borrow_mut().as_mut().is_none_or(|live| {
            f(live);
            // a move of the keys `f` made is told before anything else happens to the view: a show after a hide finds GTK knowing
            live.tell_page();
            live.holds
        })
    });
    if !holds {
        Opened::now().inspect(Opened::close);
    }
}

/// What a page or a person opened over the page that has every key until it closes: it holds GTK's grab, and WebKit has attached
/// it to the page's widget.
enum Opened {
    /// A select box's list, a window of WebKit's.
    List(gtk::Window),
    /// A right click's menu, the first where a menu of an item of it is open.
    Menu(gtk::Menu),
    /// A date's calendar.
    Calendar(gtk::Popover),
}

impl Opened {
    fn now() -> Option<Opened> {
        let view = LIVE.with(|live| live.borrow().as_ref().map(|l| l.view.webview().upcast::<gtk::Widget>()));
        let grab = gtk::grab_get_current()?;
        let (over, opened) = if let Some(menu) = grab.downcast_ref::<gtk::Menu>() {
            let mut first = menu.clone();
            while let Some(menu) = first.parent_shell().and_then(|m| m.downcast::<gtk::Menu>().ok()) {
                first = menu;
            }
            (first.attach_widget(), Opened::Menu(first))
        } else if let Some(calendar) = grab.downcast_ref::<gtk::Popover>() {
            (calendar.relative_to(), Opened::Calendar(calendar.clone()))
        } else {
            let list = grab.downcast::<gtk::Window>().ok()?;
            (list.attached_to(), Opened::List(list))
        };
        (view.is_some() && over == view).then_some(opened)
    }

    /// Whether it has a use for `chord`: for every key with no Ctrl, Alt or Super held but the function keys, so for Escape too, which
    /// is a chord of the preview pane's page.
    fn uses(chord: &Chord) -> bool {
        !(chord.ctrl || chord.alt || chord.super_ || matches!(chord.key, ChordKey::Function(_)))
    }

    /// Closes it as Escape does, which gives up its grabs.
    fn close(&self) {
        match self {
            Opened::Menu(menu) => menu.cancel(),
            Opened::Calendar(calendar) => calendar.popdown(),
            Opened::List(list) => {
                let Some(window) = list.window() else { return };
                // SAFETY: `gdk_event_new` returns an event this code owns, given to `from_glib_full`, whose drop frees it with the
                // reference to `window` that `to_glib_full` added. WebKit's handler reads the key's value and its time alone.
                let escape: gtk::gdk::Event = unsafe {
                    let event = gtk::gdk::ffi::gdk_event_new(gtk::gdk::ffi::GDK_KEY_PRESS);
                    (*event).key.window = window.to_glib_full();
                    (*event).key.send_event = 1;
                    (*event).key.keyval = *gtk::gdk::keys::constants::Escape;
                    from_glib_full(event)
                };
                list.event(&escape);
            }
        }
    }
}

/// A key before GTK gives it to a widget; whether it ends here. While the page has something open that has every key, a chord of the
/// window's that it has no use for closes it and is told, as from the page; any other press is its own, and so are the repeats of it that
/// come once it has closed. A release ends the hold of its key wherever it goes, to the page or to what is open over it.
fn before_gtk(key: &gtk::gdk::EventKey) -> bool {
    let Some(page) = LIVE.with(|live| live.borrow().as_ref().map(|l| l.page.clone())) else { return false };
    if key.event_type() == gtk::gdk::EventType::KeyRelease {
        page.released(key.hardware_keycode());
        return false;
    }
    let Some(opened) = Opened::now() else { return false };
    // what the list uses is not asked for as the page's: the one Escape a title leaves to the page stays there for it
    let Some(index) = page.named(key).filter(|i| !Opened::uses(&page.chords[*i])).and_then(|_| page.chord(key)) else {
        page.pressed_in_list(key.hardware_keycode());
        return false;
    };
    page.tell_chord(index, key, || opened.close());
    true
}

/// Every event of this process passes here before GTK, whose grabs decide only after it: the keys are looked at, and all but a chord
/// taken from a list go on to GTK as they came.
fn watch_keys() {
    use gtk::gdk::ffi::{gdk_event_handler_set, GdkEvent, GdkEventKey, GDK_KEY_PRESS, GDK_KEY_RELEASE};
    unsafe extern "C" fn came(event: *mut GdkEvent, _: glib::ffi::gpointer) {
        // SAFETY: GDK gives a valid event, which stays its own; one of the two key types is a `GdkEventKey`.
        unsafe {
            if matches!((*event).type_, GDK_KEY_PRESS | GDK_KEY_RELEASE) && before_gtk(&from_glib_borrow(event.cast::<GdkEventKey>())) {
                return;
            }
            gtk::ffi::gtk_main_do_event(event);
        }
    }
    // SAFETY: called on GTK's thread after GTK has started, which set its own handler, the one `came` goes on to.
    unsafe { gdk_event_handler_set(Some(came), std::ptr::null_mut(), None) };
}

/// No key opens the emoji chooser over a page's text box: WebKit reads a text box's keys from GTK's own for a text view, and the two that
/// open it are taken out of them, as its item is out of a right click's menu. The toplevel has no frame clock, and the chooser needs one:
/// it stayed on the screen after it closed, and where the window took the keys while it was open, the page got none when they came back.
fn no_emoji_keys() {
    use gtk::gdk::keys::constants::{period, semicolon};
    // SAFETY: called on GTK's thread after GTK has started; the reference to the class is never given back, so the class and its set stay.
    unsafe {
        let class = glib::gobject_ffi::g_type_class_ref(gtk::ffi::gtk_text_view_get_type());
        let keys = gtk::ffi::gtk_binding_set_by_class(class);
        for key in [period, semicolon] {
            gtk::ffi::gtk_binding_entry_remove(keys, *key, gtk::gdk::ffi::GDK_CONTROL_MASK);
        }
    }
}

/// Has the main loop tell the page of a move of the keys that comes while nothing uses the view: `with_live` does, whatever it
/// is given. The helper ends with the view, so the watch is never taken back.
fn watch(socket: std::os::fd::RawFd) {
    use gtk::glib::ffi;
    unsafe extern "C" fn came(_: *mut ffi::GIOChannel, _: ffi::GIOCondition, _: ffi::gpointer) -> ffi::gboolean {
        with_live(|_| ());
        ffi::GTRUE
    }
    // SAFETY: the watch holds its own reference to the channel, so the one made here is given back; the callback takes no data.
    unsafe {
        let channel = ffi::g_io_channel_unix_new(socket);
        ffi::g_io_add_watch(channel, ffi::G_IO_IN, Some(came), std::ptr::null_mut());
        ffi::g_io_channel_unref(channel);
    }
}

fn handle(command: Command) {
    match command {
        Command::Open { parent, url, bounds, chords, by_title, named_are_told, quiet } => {
            if LIVE.with(|live| live.borrow().is_some()) {
                return;
            }
            let built = Origin::of(&url).ok_or("the page's address names no origin".to_string()).and_then(|o| Live::build(parent, bounds, o, chords, (by_title, named_are_told), quiet));
            match built {
                Ok(mut live) => {
                    live.load(&url);
                    LIVE.with(|slot| *slot.borrow_mut() = Some(live));
                }
                Err(why) => {
                    say(&Event::Gone(format!("the system web view could not start: {why}")));
                    gtk::main_quit();
                }
            }
        }
        Command::Show => with_live(|l| l.show()),
        Command::Hide => with_live(|l| l.hide()),
        Command::Bounds(b) => with_live(|l| l.set_bounds(b)),
        Command::Navigate(url) => with_live(|l| l.navigate(&url)),
        Command::FocusView => with_live(|l| l.focus_from_window(l.inner)),
        Command::FocusParent => with_live(|l| l.focus_from_window(l.parent)),
        Command::Zoom(scale) => with_live(|l| l.zoom(scale)),
        // WebKit's own call and not wry's, which keeps a script back, and its answer for good, until a first page has loaded
        Command::Ask => with_live(|l| l.view.webview().run_javascript(ASKED, None::<&gtk::gio::Cancellable>, |ran| say(&Event::Answered { framed: ran.is_err() }))),
    }
}

/// The end of standard input ends the helper: the window is gone, or has let go of it. A line that is not UTF-8 ends it too:
/// the window writes JSON.
fn read_commands() {
    #[allow(clippy::disallowed_methods, reason = "the helper's own standard input from the window, not a child's output")]
    let lines = std::io::stdin().lock().lines();
    for line in lines.map_while(Result::ok) {
        match serde_json::from_str::<Command>(&line) {
            Ok(command) => glib::MainContext::default().invoke(move || handle(command)),
            // A line carries a grant's address, as serde's own words would: say only where it went wrong.
            Err(why) => eprintln!("sot-webview: a line it cannot read ({:?}, column {}, {} bytes)", why.classify(), why.column(), line.len()),
        }
    }
    glib::MainContext::default().invoke(gtk::main_quit);
}

/// `sot-webview --probe` prints its hello and ends, with no display opened; with no argument it serves one window.
pub fn main() -> ExitCode {
    let hello = Hello { protocol: PROTOCOL, webkit: wry::webview_version().unwrap_or_default() };
    if std::env::args().any(|a| a == "--probe") {
        say(&hello);
        return ExitCode::SUCCESS;
    }
    // The hello comes before GTK starts: it says the libraries loaded and the protocol matches, which is all the window
    // waits for, so a display that is slow to answer delays the page and never the window.
    say(&hello);
    // GDK_DPI_SCALE scales the page's layout though winit reads it not, so the window's scale is the only one in force.
    std::env::remove_var("GDK_DPI_SCALE");
    // GTK starts no accessibility bridge here. The bridge crashes the helper at the page's embedding when it could not join
    // the accessibility bus and WebKit's web process could: every session of an account has its bus at one address, so a
    // second session's answers there, which WebKit takes and the bridge refuses. Set here, before GTK reads it and while the
    // helper has one thread, so no other reads the environment as it changes.
    std::env::set_var("NO_AT_BRIDGE", "1");
    if let Err(why) = gtk::init() {
        say(&Event::Gone(format!("the system web view could not start: no display for GTK: {why}")));
        return ExitCode::FAILURE;
    }
    // The desktop's own window scale (an XSETTINGS value) would double the page again, so GDK is held to 1.
    if let Some(display) = gtk::gdk::Display::default().and_then(|d| d.downcast::<gdkx11::X11Display>().ok()) {
        display.set_window_scale(1);
    }
    watch_keys();
    no_emoji_keys();
    std::thread::spawn(read_commands);
    gtk::main();
    // The helper's own end destroys the view too, and nobody is listening for it.
    LIVE.with(|live| live.borrow_mut().take().inspect(|l| l.page.ended.set(true)));
    ExitCode::SUCCESS
}
