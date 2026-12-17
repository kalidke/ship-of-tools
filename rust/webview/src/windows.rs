//! The Windows view: wry's WebView2 as a child window of the window's own, in this process. WebView2 runs the page in
//! processes of its own, so a page that hangs does not hang the window.

use raw_window_handle::HasWindowHandle;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

use crate::{browser_args, data_folder, failed, keep_fragment, Bounds, Event, Spec, Unavailable, View};

pub(crate) struct WindowsView {
    view: WebView,
}

fn rect(b: Bounds) -> Rect {
    Rect { position: PhysicalPosition::new(b.x, b.y).into(), size: PhysicalSize::new(b.width, b.height).into() }
}

/// Builds the view hidden. wry pumps the window's messages while WebView2 starts (the first build takes about half a
/// second), so the caller builds outside any callback that holds the window's state.
pub(crate) fn open(window: &dyn HasWindowHandle, spec: Spec) -> Result<WindowsView, Unavailable> {
    let mut context = WebContext::new(Some(data_folder().map_err(|e| failed(&e))?));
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
        .with_on_page_load_handler(move |event, _| {
            if matches!(event, PageLoadEvent::Finished) {
                events.push(Event::Ready);
            }
        })
        .build_as_child(&window)
        .map_err(|e| failed(&e))?;
    Ok(WindowsView { view })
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
