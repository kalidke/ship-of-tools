//! `open` and the event queue.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle};

use super::{available, open, Bounds, Event, Events, Spec};

struct Handle(RawWindowHandle);

impl HasWindowHandle for Handle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the handle is never dereferenced.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}

#[test]
fn no_platform_builds_a_view_yet_and_says_so_before_and_at_the_open() {
    let handle = Handle(RawWindowHandle::Xlib(XlibWindowHandle::new(1)));
    let spec = Spec {
        url: "http://127.0.0.1:1/".into(),
        bounds: Bounds { x: 0, y: 0, width: 10, height: 10 },
        chords: Vec::new(),
        events: Events::new(Arc::new(|| {})),
    };
    let (Err(before), Err(at)) = (available(&handle), open(&handle, spec)) else { panic!("a view was made") };
    assert_eq!(before, at, "one answer, before and at the open");
}

#[test]
fn events_queue_in_order_and_each_push_wakes_the_loop() {
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = woken.clone();
    let events = Events::new(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    events.clone().push(Event::Ready);
    events.push(Event::Chord(0));
    assert_eq!(woken.load(Ordering::SeqCst), 2);
    assert_eq!(events.take(), vec![Event::Ready, Event::Chord(0)]);
    assert!(events.take().is_empty());
}

#[test]
fn a_failed_build_is_unavailable_with_words() {
    let why = super::failed(&"WebView2 runtime is not installed");
    assert_eq!(why.0, "the system web view could not start: WebView2 runtime is not installed");
}
