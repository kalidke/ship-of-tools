//! The Windows view: wry's WebView2 as a child window of the window's own, in this process. WebView2 runs the page in
//! processes of its own, so a page that hangs does not hang the window.

use std::cell::RefCell;
use std::rc::Rc;

use raw_window_handle::HasWindowHandle;
use webview2_com::AcceleratorKeyPressedEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
};

use crate::chord::from_virtual_key;
use crate::{browser_args, data_folder, failed, keep_fragment, Bounds, Event, Origin, Spec, Unavailable, View};

pub(crate) struct WindowsView {
    view: WebView,
    /// The origin the view admits; `navigate` moves it before it loads, since the handler sees that load too.
    origin: Rc<RefCell<Origin>>,
}

fn rect(b: Bounds) -> Rect {
    Rect { position: PhysicalPosition::new(b.x, b.y).into(), size: PhysicalSize::new(b.width, b.height).into() }
}

fn held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: reads the calling thread's keyboard state.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

/// Builds the view hidden. wry pumps the window's messages while WebView2 starts (the first build takes about half a
/// second), so the caller builds outside any callback that holds the window's state. The engine's handlers run on this
/// thread inside that pump and touch nothing of the window: they queue an event and wake it.
pub(crate) fn open(window: &dyn HasWindowHandle, spec: Spec) -> Result<WindowsView, Unavailable> {
    let mut context = WebContext::new(Some(data_folder().map_err(|e| failed(&e))?));
    let origin = Origin::of(&spec.url).ok_or_else(|| failed(&"the page's address names no origin"))?;
    let origin = Rc::new(RefCell::new(origin));
    let events = spec.events;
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
        .with_on_page_load_handler({
            let events = events.clone();
            move |event, _| {
                if matches!(event, PageLoadEvent::Finished) {
                    events.push(Event::Ready);
                }
            }
        })
        // A navigation off the granted origin, a new window and a download are refused in the view and go to the
        // browser instead.
        .with_navigation_handler({
            let (events, origin) = (events.clone(), origin.clone());
            move |url| {
                let admitted = origin.borrow().admits(&url);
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
        .build_as_child(&window)
        .map_err(|e| failed(&e))?;
    // The chords of the window's own key table are taken before the page sees them (the controller's accelerator key
    // event comes ahead of the page's own key handling, and Handled keeps the key from it).
    let chords = spec.chords;
    let on_key = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND(0);
        let mut vk = 0u32;
        // SAFETY: reads the event's own arguments.
        unsafe {
            args.KeyEventKind(&mut kind)?;
            args.VirtualKey(&mut vk)?;
            let is_down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
            let chord = from_virtual_key(vk, held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT), held(VK_LWIN) || held(VK_RWIN));
            if let Some(index) = chord.filter(|_| is_down).and_then(|c| chords.iter().position(|taken| *taken == c)) {
                args.SetHandled(true)?;
                events.push(Event::Chord(index));
            }
        }
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: the controller is the view's own, and the handler lives as long as it does.
    unsafe { view.controller().add_AcceleratorKeyPressed(&on_key, &mut token) }.map_err(|e| failed(&e))?;
    Ok(WindowsView { view, origin })
}

impl View for WindowsView {
    fn show(&mut self) {
        let _ = self.view.set_visible(true);
    }
    fn hide(&mut self) {
        let _ = self.view.set_visible(false);
    }
    fn set_bounds(&mut self, bounds: Bounds) {
        let _ = self.view.set_bounds(rect(bounds));
    }
    /// WebView2 follows the monitor's scale itself, and bounds are physical pixels here too.
    fn set_zoom(&mut self, _scale: f64) {}
    fn navigate(&mut self, url: &str) {
        let Some(origin) = Origin::of(url) else { return };
        *self.origin.borrow_mut() = origin;
        let target = keep_fragment(&self.view.url().unwrap_or_default(), url);
        let _ = self.view.load_url(&target);
    }
    fn focus_view(&mut self) {
        let _ = self.view.focus();
    }
    fn focus_parent(&mut self) {
        let _ = self.view.focus_parent();
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
