//! The Linux helper: wry's view on WebKitGTK 4.1 as a child X window of the window of another process, on this process's
//! own GTK main loop, so the window itself links no GTK or WebKit. It reads [`Command`] lines from standard input, writes a
//! [`Hello`] and then one [`Event`] line each to standard output, and ends when standard input does.

mod x11;

use std::cell::{Cell, RefCell};
use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::{Cast, ObjectExt, WidgetExt};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle};
use webkit2gtk::{
    LoadEvent, NavigationPolicyDecision, NavigationPolicyDecisionExt, NetworkError, NetworkProxyMode, NetworkProxySettings, PolicyDecisionExt,
    PolicyDecisionType, PolicyError, SettingsExt, URIRequestExt, WebContextExt, WebResourceExt, WebViewExt, WebsiteDataManagerExt,
};
use wry::WebViewExtUnix;

use crate::chord::from_gdk_key;
use crate::wire::{Command, Hello, PROTOCOL};
use crate::rules::{keep_fragment, BLANK, DEAD_PROXY};
use crate::{Bounds, Chord, Event, Origin};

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
    /// `Gone` has been told and the helper is ending.
    ended: Cell<bool>,
    /// The hardware key of the chord last told, while it is held: its repeats are taken and not told again.
    held: Cell<u16>,
    /// The keys that were down when the keyboard came to the view (a bit for each hardware key), until each is released: a
    /// press of one is the person's earlier press going on, and is taken and not told as a chord.
    down_at_focus: Cell<[u8; 32]>,
}

impl Page {
    /// The view is over: told once, and the helper ends, since the window builds a new one.
    fn gone(&self, words: &str) {
        if !self.ended.replace(true) {
            say(&Event::Gone(words.into()));
            gtk::main_quit();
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

/// Where the view stands for the person. WebKitGTK draws nothing while its widget is unmapped and paints the last frame it
/// received when it is mapped again, so a view that is hidden, emptied and given the next page would show the page it left
/// for as long as the next page takes to draw. Between pages the view is therefore kept mapped, where no part of it is on
/// the window, so the engine goes on drawing, and moved in only when the page it was given has drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stand {
    /// Hidden by `Hide`, under a dialog or a drawer, say, on a page it keeps: the window is unmapped and WebKit draws
    /// nothing, so the page is slowed.
    Unmapped,
    /// Between pages, from the page given to a hidden view (the empty page first) until that page has drawn: mapped, at a
    /// place where no part of it is on the window, so the engine goes on drawing.
    Parked,
    /// Mapped in the window's rectangle.
    Shown,
}

/// How far the page the view was last given has come, from the engine's own events: `Committed` and `Finished` of a load
/// whose main resource is the address given, and then the first draw of its widget, which carries the page's frame. The
/// engine marks no load as the one asked for: the empty page's `Committed` and `Finished` can arrive after the next page
/// was asked for, and report that page's address as the view's. Only the main resource the engine holds says whose they
/// are, and the empty page has none. The empty page never takes a step, so a view is never settled on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Given,
    Committed,
    Finished,
    Drawn,
}

/// The longest a view stays parked, from the address it was last given: a page that never finishes loading (an image that
/// is never answered) is then moved in as the engine has it if a show asks, the page as far as it has come, or the empty
/// page's white where it has none, and is unmapped, as a settled view is, if none does.
const PARK_BOUND: Duration = Duration::from_secs(2);

/// Where a parked view is: the rectangle given, moved to this row, which no window of 30000 pixels or fewer reaches.
const PARKED_Y: i32 = 30000;

/// Whether loading `target` where the view holds `current` is a move inside the page held: the same address but for a
/// fragment the target carries, which WebKit does with no load and so with no event to await.
fn same_document(current: &str, target: &str) -> bool {
    let (Ok(mut current), Ok(mut target)) = (url::Url::parse(current), url::Url::parse(target)) else { return false };
    let moves = target.fragment().is_some();
    current.set_fragment(None);
    target.set_fragment(None);
    moves && current == target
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
    /// The rectangle last given, by `Open` or `Bounds`.
    bounds: Bounds,
    stand: Stand,
    /// The view has been shown once: it has a frame of a page that WebKit would paint again when it is mapped.
    framed: bool,
    /// The address last given, the empty page included, with the addresses its load was redirected to, and how far the
    /// load has come.
    given: Option<url::Url>,
    redirects: Vec<url::Url>,
    step: Step,
    /// A `Show` waits for the page given: the view is moved in when it has drawn, or at `PARK_BOUND`.
    asked: bool,
    /// Counts the addresses given, so a bound that was set for an earlier one does nothing.
    gives: u64,
}

/// The X id of a GTK window.
fn xid(window: Option<gtk::gdk::Window>) -> Option<u64> {
    window.and_then(|w| w.downcast::<gdkx11::X11Window>().ok()).map(|w| w.xid())
}

impl Live {
    /// Built hidden, in `parent`, with no page and no host channel (no IPC handler, so no `window.ipc`), that loads
    /// `origin` only, takes `chords` from the page, and reaches this computer only.
    fn build(parent: u64, bounds: Bounds, origin: Origin, chords: Vec<Chord>) -> Result<Live, String> {
        let x = X::open()?;
        let origin = Rc::new(RefCell::new(origin));
        let page = Rc::new(Page::default());
        let view = wry::WebViewBuilder::new()
            .with_bounds(rect(bounds))
            // Nothing is mapped before the first show: wry maps its container window, painted black, at the build
            // unless it is told not to, and the build takes a while.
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
        // shown again for the reason `set_visible` gives, so a rectangle given before the first show reaches the page
        view.webview().show();
        // The proxy is set before the first address, so nothing is asked of the network before it is in force. wry's own
        // setting gives WebKit no exempt names, so loopback would go to the dead proxy too.
        let wk = view.webview();
        let manager = wk.context().and_then(|c| c.website_data_manager()).ok_or("the view has no data manager")?;
        let exempt = ["127.0.0.1"];
        manager.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut NetworkProxySettings::new(Some(DEAD_PROXY), &exempt)));
        // The proxy carries http and https only; a page's WebRTC would send UDP to any address, so it is off.
        WebViewExt::settings(&wk).ok_or("the view has no settings")?.set_enable_webrtc(false);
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
        wk.connect_key_press_event(move |_, key| {
            use gtk::gdk::ModifierType as Held;
            let state = key.state();
            let chord = from_gdk_key(
                *key.keyval(),
                state.contains(Held::CONTROL_MASK),
                state.contains(Held::MOD1_MASK),
                state.contains(Held::SHIFT_MASK),
                state.contains(Held::SUPER_MASK),
            );
            match chord.and_then(|c| chords.iter().position(|taken| *taken == c)) {
                Some(index) => {
                    let (byte, bit) = (key.hardware_keycode() as usize / 8, key.hardware_keycode() % 8);
                    if held.down_at_focus.get()[byte] >> bit & 1 == 1 {
                        return glib::Propagation::Stop;
                    }
                    if held.held.replace(key.hardware_keycode()) != key.hardware_keycode() {
                        say(&Event::Chord(index));
                    }
                    glib::Propagation::Stop
                }
                None => glib::Propagation::Proceed,
            }
        });
        // The release ends the hold; so does the keyboard moving between the view and the window, where it would not come.
        let held = page.clone();
        wk.connect_key_release_event(move |_, key| {
            if held.held.get() == key.hardware_keycode() {
                held.held.set(0);
            }
            let mut down = held.down_at_focus.get();
            down[key.hardware_keycode() as usize / 8] &= !(1 << (key.hardware_keycode() % 8));
            held.down_at_focus.set(down);
            glib::Propagation::Proceed
        });
        // A press in the page is a person going to type there: the keyboard goes to the page, as the window's own call gives it.
        wk.connect_button_press_event(|_, _| {
            with_live(|l| l.focus(l.inner));
            glib::Propagation::Proceed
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
            with_live(|l| l.load_changed(event, now.as_deref(), resource.as_deref()));
        });
        wk.connect_draw(|_, _| {
            with_live(|l| l.drew());
            glib::Propagation::Proceed
        });
        let live = Live { view, x, parent, container, inner, keyed, origin, page, bounds, stand: Stand::Unmapped, framed: false, given: None, redirects: Vec::new(), step: Step::Given, asked: false, gives: 0 };
        live.keys(false);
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
        match self.stand {
            // a parked view waits for the page it was given, at most until its bound
            Stand::Parked => self.asked = true,
            Stand::Unmapped | Stand::Shown => {
                self.set_visible(true);
                self.stand = Stand::Shown;
                self.framed = true;
                // A view built at another rectangle than the one it is shown at has its page laid out at the build's size after the
                // show, whatever `Bounds` said meanwhile (measured: built at the window's area, given the pane's, shown); the
                // same rectangle given again after the show lays it out at the rectangle.
                let _ = self.view.set_bounds(rect(self.bounds));
            }
        }
    }

    fn hide(&mut self) {
        match self.stand {
            // a parked view stays where it is until its page has drawn, and is then unmapped, hidden as a covered page is
            Stand::Parked => self.asked = false,
            Stand::Unmapped | Stand::Shown => {
                self.set_visible(false);
                self.stand = Stand::Unmapped;
            }
        }
    }

    /// The view stands mapped where no part of the window is, drawing.
    fn park(&mut self) {
        self.stand = Stand::Parked;
        self.asked = false;
        let away = Self::parked_at(self.bounds);
        // moved before it is mapped, or it is mapped for a moment where the page it left was
        self.x.move_to(self.container, away.x, away.y);
        let _ = self.view.set_bounds(rect(away));
        let _ = self.view.set_visible(true);
    }

    /// The page given has drawn (or its bound has come): into the window's rectangle if a show asked,
    /// and otherwise unmapped, where a page that is wanted later is kept.
    fn move_in(&mut self) {
        self.asked = false;
        self.stand = Stand::Shown;
        self.framed = true;
        let _ = self.view.set_bounds(rect(self.bounds));
    }

    /// The page last given is the one the view keeps from here on (it has drawn, or its bound has come).
    fn settle(&mut self) {
        if self.stand != Stand::Parked {
            return;
        }
        if self.asked {
            self.move_in();
        } else {
            self.stand = Stand::Unmapped;
            self.set_visible(false);
        }
    }

    /// `url` is given to the view: its load is awaited, and a view that is out of the window and has been shown before is
    /// parked, since what WebKit holds of the page it had is drawn first when the view is mapped. A parked view is settled
    /// when its page has drawn or `PARK_BOUND` after the address last given, whichever comes first.
    fn give(&mut self, url: &str) {
        self.given = url::Url::parse(url).ok();
        self.redirects.clear();
        self.step = Step::Given;
        self.gives += 1;
        if self.stand == Stand::Unmapped && self.framed {
            self.park();
        }
        if self.stand == Stand::Parked {
            let given = self.gives;
            glib::timeout_add_local_once(PARK_BOUND, move || with_live(|l| if l.gives == given { l.settle() }));
        }
    }

    /// A load event of the engine; `now` is the address the view holds, and `resource` the address of the main resource it
    /// holds, which is the page's after it commits and none for the empty page. A redirect of the load in flight makes
    /// its new address one the page's own load may carry.
    fn load_changed(&mut self, event: LoadEvent, now: Option<&str>, resource: Option<&str>) {
        let parse = |a: Option<&str>| a.and_then(|a| url::Url::parse(a).ok());
        if let (LoadEvent::Redirected, Some(to)) = (event, parse(now)) {
            self.redirects.push(to);
        }
        let ours = parse(resource).is_some_and(|r| self.given.as_ref() == Some(&r) || self.redirects.contains(&r));
        match (event, self.step) {
            (LoadEvent::Committed, Step::Given) if ours => self.step = Step::Committed,
            (LoadEvent::Finished, Step::Committed) if ours => self.step = Step::Finished,
            _ => {}
        }
    }

    /// WebKit's widget drew: the first draw after the page's load finished holds the page's frame.
    fn drew(&mut self) {
        if self.step != Step::Finished {
            return;
        }
        self.step = Step::Drawn;
        // never from the draw itself: the view moves in the next turn of the loop
        if self.stand == Stand::Parked {
            glib::idle_add_local_once(|| with_live(|l| l.settle()));
        }
    }

    fn navigate(&mut self, url: &str) {
        if url == BLANK {
            self.give(url);
            let _ = self.view.load_url(BLANK);
            return;
        }
        let Some(origin) = Origin::of(url) else { return };
        *self.origin.borrow_mut() = origin;
        let current = self.view.webview().uri().map(|u| u.to_string()).unwrap_or_default();
        let target = keep_fragment(&current, url);
        // A fragment on the page the view holds moves inside it, with no load: nothing is awaited, and nothing is parked.
        if !same_document(&current, &target) {
            self.give(&target);
        }
        let _ = self.view.load_url(&target);
    }

    /// The keyboard goes to `window`; a key still down was begun elsewhere, and a press of it is not told as a chord here until
    /// it has been released, so a chord the window took is not taken again by the page it opens. X gives a key to the
    /// deepest window under the pointer that selects it, at or below the focus window, so a view the keys are not given
    /// to selects none: a pointer resting over the page does not take the window's keys.
    fn focus(&mut self, window: u64) {
        self.page.held.set(0);
        self.page.down_at_focus.set(if window == self.inner { self.x.keys_down() } else { [0; 32] });
        self.keys(window == self.inner);
        self.x.focus(window);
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

fn with_live(f: impl FnOnce(&mut Live)) {
    LIVE.with(|live| {
        if let Some(live) = live.borrow_mut().as_mut() {
            f(live);
        }
    });
}

fn handle(command: Command) {
    match command {
        Command::Open { parent, url, bounds, chords } => {
            if LIVE.with(|live| live.borrow().is_some()) {
                return;
            }
            let built = Origin::of(&url).ok_or("the page's address names no origin".to_string()).and_then(|o| Live::build(parent, bounds, o, chords));
            match built {
                Ok(mut live) => {
                    live.give(&url);
                    let _ = live.view.load_url(&url);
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
        Command::Bounds(b) => with_live(|l| {
            l.bounds = b;
            let _ = l.view.set_bounds(rect(if l.stand == Stand::Parked { Live::parked_at(b) } else { b }));
        }),
        Command::Navigate(url) => with_live(|l| l.navigate(&url)),
        Command::FocusView => with_live(|l| l.focus(l.inner)),
        Command::FocusParent => with_live(|l| l.focus(l.parent)),
        Command::Zoom(scale) => with_live(|l| l.zoom(scale)),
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
    if let Err(why) = gtk::init() {
        say(&Event::Gone(format!("the system web view could not start: no display for GTK: {why}")));
        return ExitCode::FAILURE;
    }
    // The desktop's own window scale (an XSETTINGS value) would double the page again, so GDK is held to 1.
    if let Some(display) = gtk::gdk::Display::default().and_then(|d| d.downcast::<gdkx11::X11Display>().ok()) {
        display.set_window_scale(1);
    }
    std::thread::spawn(read_commands);
    gtk::main();
    // The helper's own end destroys the view too, and nobody is listening for it.
    LIVE.with(|live| live.borrow_mut().take().inspect(|l| l.page.ended.set(true)));
    ExitCode::SUCCESS
}
