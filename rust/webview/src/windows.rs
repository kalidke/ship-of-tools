//! The Windows view: wry's WebView2 as a child window of the window's own, in this process. WebView2 runs the page in
//! processes of its own, so a page that hangs does not hang the window.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use raw_window_handle::HasWindowHandle;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Controller2, ICoreWebView2Settings5, ICoreWebView2_2, ICoreWebView2_3, ICoreWebView2_8, COREWEBVIEW2_COLOR,
    COREWEBVIEW2_KEY_EVENT_KIND,
    COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
    COREWEBVIEW2_PHYSICAL_KEY_STATUS, COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, COREWEBVIEW2_WEB_ERROR_STATUS,
    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
};
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler, DOMContentLoadedEventHandler, FocusChangedEventHandler, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, ProcessFailedEventHandler, SourceChangedEventHandler, TrySuspendCompletedHandler, WindowCloseRequestedEventHandler,
};
use windows::core::{Interface, BOOL, HRESULT, PWSTR};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

use crate::chord::from_virtual_key;
use crate::rules::{browser_args, data_folder, keep_fragment, Left, Loads, Repeats, ASKED, BLANK};
use crate::{failed, Bounds, Event, Events, Origin, Spec, Unavailable, View};

pub(crate) struct WindowsView {
    view: WebView,
    /// The origin the view admits; `navigate` moves it before it loads, since the handler sees that load too.
    origin: Rc<RefCell<Origin>>,
    /// The loads still to come, so that one a later load overtook is not told as the view's end.
    loads: Rc<RefCell<Loads>>,
    /// The window's own background, which the engine draws where it has no page; none where WebView2 does not tell when a page has come.
    background: Option<[u8; 3]>,
    /// Where the page's answer to `ask` goes.
    events: Events,
    /// The page makes no sound and is suspended while the view is hidden (`Spec::quiet`).
    quiet: bool,
    /// The view was emptied last: its address may be the page's until the engine has moved on, and no place of that page is to be kept.
    emptied: bool,
}

fn rect(b: Bounds) -> Rect {
    Rect { position: PhysicalPosition::new(b.x, b.y).into(), size: PhysicalSize::new(b.width, b.height).into() }
}

/// What the engine draws under every page, so where it has none too, and where a page sets no background of its own.
fn set_background(controller: &ICoreWebView2Controller, [r, g, b]: [u8; 3]) {
    // SAFETY: sets a property of the view's own controller.
    let _ = unsafe { controller.cast::<ICoreWebView2Controller2>().and_then(|c| c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: r, G: g, B: b })) };
}

/// The page's sound is off or on; a runtime that cannot turn it off leaves it on.
fn set_muted(core: &ICoreWebView2, muted: bool) {
    // SAFETY: sets a property of the view's own page.
    let _ = unsafe { core.cast::<ICoreWebView2_8>().and_then(|core| core.SetIsMuted(muted)) };
}

fn held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: reads the calling thread's keyboard state.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

/// The words for a build that failed: the one error a person can act on in plain terms, and the engine's own for the rest.
fn build_failed(why: &wry::Error) -> Unavailable {
    // ERROR_FILE_NOT_FOUND, which the engine answers when no runtime is installed
    const NO_RUNTIME: HRESULT = HRESULT(0x8007_0002_u32 as i32);
    match why {
        wry::Error::WebView2Error(webview2_com::Error::WindowsError(e)) if e.code() == NO_RUNTIME => {
            Unavailable("this computer has no WebView2 runtime".into())
        }
        _ => failed(why),
    }
}

/// Builds the view hidden. wry pumps the window's messages while WebView2 starts (the first build takes about half a
/// second), so the caller builds outside any callback that holds the window's state. The engine's handlers queue an event
/// and wake the window, and touch nothing else of it.
pub(crate) fn open(window: &dyn HasWindowHandle, spec: Spec) -> Result<WindowsView, Unavailable> {
    let mut context = WebContext::new(Some(data_folder()));
    let origin = Origin::of(&spec.url).ok_or_else(|| failed(&"the page's address names no origin"))?;
    let origin = Rc::new(RefCell::new(origin));
    let (events, named_are_told) = (spec.events, spec.named_are_told);
    // The chords the page's title leaves to it now, and the virtual key of the one whose repeats are the page's (0 for none).
    let (left, page_key) = (Rc::new(RefCell::new(Left::default())), Rc::new(Cell::new(0u32)));
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(spec.url)
        .with_bounds(rect(spec.bounds))
        .with_visible(false)
        .with_focused(false)
        // Nothing the page stores outlives the window; no host channel (no IPC handler) and no developer tools.
        .with_incognito(true)
        .with_devtools(false)
        // The engine's own reload, find, print and zoom keys are the page's to have, not ours; the window's chords
        // are the ones this view reports.
        .with_browser_accelerator_keys(false)
        .with_additional_browser_args(browser_args())
        // A navigation off the granted origin, a new window and a download are refused in the view and go to the
        // browser instead.
        .with_navigation_handler({
            let (events, origin) = (events.clone(), origin.clone());
            move |url| {
                let admitted = url == BLANK || origin.borrow().admits(&url);
                if !admitted {
                    events.push(Event::Outside(url));
                }
                admitted
            }
        })
        .with_new_window_req_handler({
            let events = events.clone();
            move |url, _| {
                events.push(Event::Outside(url));
                NewWindowResponse::Deny
            }
        })
        .with_download_started_handler({
            let events = events.clone();
            move |url, _| {
                events.push(Event::Outside(url));
                false
            }
        })
        .with_document_title_changed_handler({
            let (left, events) = (left.clone(), events.clone());
            move |title| {
                left.borrow_mut().titled(&spec.by_title, &title);
                if named_are_told {
                    events.push(Event::Titled(title));
                }
            }
        })
        .build_as_child(&window)
        .map_err(|e| build_failed(&e))?;
    // The chords of the window's own key table are taken before the page sees them (the controller's accelerator key
    // event comes ahead of the page's own key handling, and Handled keeps the key from it).
    let chords = spec.chords;
    let on_key = AcceleratorKeyPressedEventHandler::create(Box::new({
        let (events, page_key) = (events.clone(), page_key.clone());
        move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND(0);
        let mut vk = 0u32;
        let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
        // SAFETY: reads the event's own arguments.
        unsafe {
            args.KeyEventKind(&mut kind)?;
            args.VirtualKey(&mut vk)?;
            args.PhysicalKeyStatus(&mut status)?;
            let is_down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
            let chord = from_virtual_key(vk, held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT), held(VK_LWIN) || held(VK_RWIN));
            if let Some(index) = chord.filter(|_| is_down).and_then(|c| chords.iter().position(|taken| *taken == c)) {
                // a press goes on as it began, whatever the title says since: the first one decides whose its repeats are
                let first = !status.WasKeyDown.as_bool();
                let gives = (first && !named_are_told).then(|| left.borrow_mut().gives(&chords[index])).flatten();
                if first {
                    page_key.set(if gives == Some(Repeats::ThePages) { vk } else { 0 });
                }
                if gives.is_some() || page_key.get() == vk {
                    return Ok(());
                }
                // every repeat of a held key is Handled, and only its first press is told
                args.SetHandled(true)?;
                if first {
                    let named = named_are_told && left.borrow().names(&chords[index]);
                    events.push(if named { Event::Named(index) } else { Event::Chord(index) });
                }
            }
        }
        Ok(())
        }
    }));
    // The build asked for the first load. A move inside the page begins no load, by the documentation; the address says it.
    let loads = Rc::new(RefCell::new(Loads::default()));
    loads.borrow_mut().asked();
    let on_begun = NavigationStartingEventHandler::create(Box::new({
        let loads = loads.clone();
        move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut id = 0u64;
            // SAFETY: reads the event's own arguments.
            unsafe { args.NavigationId(&mut id)? };
            loads.borrow_mut().began(id);
            Ok(())
        }
    }));
    let on_moved = SourceChangedEventHandler::create(Box::new({
        let loads = loads.clone();
        move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut new_page = BOOL(0);
            // SAFETY: reads the event's own arguments.
            unsafe { args.IsNewDocument(&mut new_page)? };
            if !new_page.as_bool() {
                loads.borrow_mut().stands();
            }
            Ok(())
        }
    }));
    // A page that loaded is nothing, and so is one the view refused (a cancelled navigation, already told as `Outside`) and one a
    // later load overtook (`Loads`); any other failed load, the engine's processes ending and the page closing its own window end the view.
    let on_loaded = NavigationCompletedEventHandler::create(Box::new({
        let (events, loads) = (events.clone(), loads.clone());
        move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut id, mut loaded, mut status) = (0u64, BOOL(0), COREWEBVIEW2_WEB_ERROR_STATUS(0));
            // SAFETY: reads the event's own arguments.
            unsafe {
                args.NavigationId(&mut id)?;
                args.IsSuccess(&mut loaded)?;
                args.WebErrorStatus(&mut status)?;
            }
            if loaded.as_bool() {
                loads.borrow_mut().stands();
            } else if loads.borrow_mut().failed(id) && status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                events.push(Event::Gone(format!("the page did not load (WebView2 error {})", status.0)));
            }
            Ok(())
        }
    }));
    // WebView2 tells of no draw, so a view can be shown before its page has drawn, and the engine then draws its background, which is
    // the window's until a page's document has been read. From there on it is the engine's own white, for a page that sets none. The
    // empty page keeps the window's (`navigate`).
    let on_read = DOMContentLoadedEventHandler::create(Box::new({
        let controller = view.controller();
        move |core, _| {
            let Some(core) = core else { return Ok(()) };
            let mut at = PWSTR::null();
            // SAFETY: reads the view's own address, which `take_pwstr` frees.
            unsafe { core.Source(&mut at)? };
            if take_pwstr(at) != BLANK {
                set_background(&controller, [255; 3]);
            }
            Ok(())
        }
    }));
    let on_process_failed = ProcessFailedEventHandler::create(Box::new({
        let events = events.clone();
        move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
            // SAFETY: reads the event's own arguments.
            unsafe { args.ProcessFailedKind(&mut kind)? };
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
            {
                events.push(Event::Gone("the web view's process ended".into()));
            }
            Ok(())
        }
    }));
    // The controller takes the focus when a person clicks into the page, and when the window's own `focus_view` gives it;
    // the window drops the second, which it holds already.
    let on_focus = FocusChangedEventHandler::create(Box::new({
        let events = events.clone();
        move |_, _| {
            // a key down now was begun elsewhere
            page_key.set(0);
            events.push(Event::TookKeys);
            Ok(())
        }
    }));
    let on_close = WindowCloseRequestedEventHandler::create(Box::new({
        let events = events.clone();
        move |_, _| {
            events.push(Event::Gone("the page closed its window".into()));
            Ok(())
        }
    }));
    let (mut token, controller, core) = (0i64, view.controller(), view.webview());
    // SAFETY: the controller and the view are this view's own, and the handlers live as long as they do.
    let registered = unsafe {
        controller
            .add_AcceleratorKeyPressed(&on_key, &mut token)
            .and_then(|()| controller.add_GotFocus(&on_focus, &mut token))
            .and_then(|()| core.add_NavigationStarting(&on_begun, &mut token))
            .and_then(|()| core.add_SourceChanged(&on_moved, &mut token))
            .and_then(|()| core.add_NavigationCompleted(&on_loaded, &mut token))
            .and_then(|()| core.add_ProcessFailed(&on_process_failed, &mut token))
            .and_then(|()| core.add_WindowCloseRequested(&on_close, &mut token))
    };
    registered.map_err(|e| failed(&e))?;
    // A touchpad's pinch comes to the page as the wheel with Ctrl, and enlarges a page that does not take it. wry has one switch for this and
    // for the engine's own zoom keys, which stay off. It holds from the first page on: that page's load begins only as the window's loop runs again.
    // SAFETY: as above.
    let _ = unsafe { core.Settings().and_then(|s| s.cast::<ICoreWebView2Settings5>()).and_then(|s| s.SetIsPinchZoomEnabled(true)) };
    // A view is never lost for its color: one whose WebView2 does not tell when a page has come keeps the engine's white.
    // SAFETY: as above.
    let told = core.cast::<ICoreWebView2_2>().and_then(|core| unsafe { core.add_DOMContentLoaded(&on_read, &mut token) });
    let background = told.is_ok().then_some(spec.background);
    if let Some(color) = background {
        set_background(&controller, color);
    }
    set_muted(&core, spec.quiet);
    Ok(WindowsView { view, origin, loads, background, events, quiet: spec.quiet, emptied: false })
}

impl View for WindowsView {
    /// A suspended page goes on where it was: WebView2 resumes it as it turns visible, and one that is sent to an address too.
    fn show(&mut self) {
        set_muted(&self.view.webview(), false);
        let _ = self.view.set_visible(true);
    }
    /// The suspension is WebView2's to grant: it stops the page's scripts, timers and drawing once a running script has ended, and
    /// refuses a page that is playing a sound, for one, which is then only muted. Whether it did is not told on.
    fn hide(&mut self) {
        let _ = self.view.set_visible(false);
        if self.quiet {
            let core = self.view.webview();
            set_muted(&core, true);
            // SAFETY: a request of the view's own page, which is hidden, as WebView2 asks.
            let _ = unsafe { core.cast::<ICoreWebView2_3>().and_then(|core| core.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))))) };
        }
    }
    fn set_bounds(&mut self, bounds: Bounds) {
        let _ = self.view.set_bounds(rect(bounds));
    }
    /// WebView2 follows the monitor's scale itself, and bounds are physical pixels here too.
    fn set_zoom(&mut self, _scale: f64) {}
    fn navigate(&mut self, url: &str) {
        if url == BLANK {
            if let Some(color) = self.background {
                set_background(&self.view.controller(), color);
            }
            self.emptied = true;
            self.loads.borrow_mut().asked();
            let _ = self.view.load_url(BLANK);
            return;
        }
        let Some(origin) = Origin::of(url) else { return };
        *self.origin.borrow_mut() = origin;
        let current = if std::mem::take(&mut self.emptied) { BLANK.into() } else { self.view.url().unwrap_or_default() };
        let target = keep_fragment(&current, url);
        self.loads.borrow_mut().asked();
        let _ = self.view.load_url(&target);
    }
    fn focus_view(&mut self) {
        let _ = self.view.focus();
    }
    fn focus_parent(&mut self) {
        let _ = self.view.focus_parent();
    }
    fn ask(&mut self) {
        let events = self.events.clone();
        let _ = self.view.evaluate_script_with_callback(ASKED, move |ran| events.push(Event::Answered { framed: ran != "0" }));
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
