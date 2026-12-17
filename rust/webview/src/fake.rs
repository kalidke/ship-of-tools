//! A view that only records what the window asked of it, so the window's tests of the cut, its order and its bounds run on
//! any computer. Events are queued by the test through the [`Events`](crate::Events) it built the [`Spec`] with.

use std::sync::{Arc, Mutex, PoisonError};

use crate::{keep_fragment, Bounds, Spec, View};

#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    Show,
    Hide,
    SetBounds(Bounds),
    SetZoom(f64),
    /// What the view loaded: the asked URL with the page's fragment kept.
    Navigate(String),
    FocusView,
    FocusParent,
}

/// The test's side of a [`FakeView`]: the calls it has had and the page it holds.
#[derive(Clone)]
pub struct Probe {
    calls: Arc<Mutex<Vec<Call>>>,
    page: Arc<Mutex<String>>,
}

impl Probe {
    /// Every call so far, oldest first.
    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The URL the view shows now.
    pub fn page(&self) -> String {
        self.page.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The page moves itself (its own fragment changes); the view's current URL follows.
    pub fn page_moved_to(&self, url: &str) {
        *self.page.lock().unwrap_or_else(PoisonError::into_inner) = url.into();
    }
}

pub struct FakeView(Probe);

/// A view of `spec`'s URL and the test's handle on it.
pub fn fake(spec: &Spec) -> (FakeView, Probe) {
    let probe = Probe { calls: Arc::default(), page: Arc::new(Mutex::new(spec.url.clone())) };
    (FakeView(probe.clone()), probe)
}

impl FakeView {
    fn record(&self, call: Call) {
        self.0.calls.lock().unwrap_or_else(PoisonError::into_inner).push(call);
    }
}

impl View for FakeView {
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
        let target = keep_fragment(&self.0.page(), url);
        self.0.page_moved_to(&target);
        self.record(Call::Navigate(target));
    }
    fn focus_view(&mut self) {
        self.record(Call::FocusView);
    }
    fn focus_parent(&mut self) {
        self.record(Call::FocusParent);
    }
}

#[cfg(test)]
#[path = "fake_tests.rs"]
mod tests;
