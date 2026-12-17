//! `available`, `open` and the event queue.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use raw_window_handle::{
    AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WaylandWindowHandle, WindowHandle,
};

use super::{available, open, Bounds, Event, Events, Spec, WHERE_VIEWS_WORK};

struct Handle(RawWindowHandle);

impl HasWindowHandle for Handle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the handle is never dereferenced; `open` reads which windowing system it names.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}

fn spec() -> Spec {
    Spec {
        url: "http://127.0.0.1:1/".into(),
        bounds: Bounds { width: 10, height: 10 },
        chords: Vec::new(),
        events: Events::new(Arc::new(|| {})),
    }
}

/// The window asks `available` before it asks the daemon for a page's grant, so it says what `open` will.
#[test]
fn open_on_appkit_or_wayland_is_unavailable_with_words_and_available_says_the_same() {
    let dangling = NonNull::<std::ffi::c_void>::dangling();
    for raw in [
        RawWindowHandle::AppKit(AppKitWindowHandle::new(dangling)),
        RawWindowHandle::Wayland(WaylandWindowHandle::new(dangling)),
    ] {
        let Err(why) = open(&Handle(raw), spec()) else { panic!("no view on {raw:?}") };
        assert_eq!(why.0, WHERE_VIEWS_WORK);
        assert!(why.0.contains("Windows") && why.0.contains("X11"), "the words say where views work: {}", why.0);
        assert_eq!(available(&Handle(raw)), Err(why), "one answer, before and at the open");
    }
}

#[test]
fn events_queue_in_order_and_each_push_wakes_the_loop() {
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = woken.clone();
    let events = Events::new(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    events.clone().push(Event::Chord(0));
    events.push(Event::Gone("it ended".into()));
    assert_eq!(woken.load(Ordering::SeqCst), 2);
    assert_eq!(events.take(), vec![Event::Chord(0), Event::Gone("it ended".into())]);
    assert!(events.take().is_empty());
}
