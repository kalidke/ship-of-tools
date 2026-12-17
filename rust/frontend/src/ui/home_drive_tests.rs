use super::*;
use recorder::Call;

const URL: &str = "http://127.0.0.1:1236/nonce/index.html";

fn granted(owner: &mut HomeBase, view: &mut HomeView) -> Ran {
    view.run(owner, Event::Granted(Ok(URL.into())), &[])
}

#[test]
fn home_toggle_shows_the_view_then_gives_it_the_keys() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    granted(&mut owner, &mut view);
    let probe = made.borrow()[0].probe.clone();
    assert_eq!(probe.calls(), [Call::SetZoom(1.0)], "the grant builds the view hidden");
    let ran = view.run(&mut owner, Event::Toggle, &[]);
    assert!(ran.pressed && ran.unavailable.is_none());
    assert_eq!(probe.calls()[1..], [Call::Show, Call::FocusView], "shown first, then given the keys");
}

#[test]
fn a_cut_in_gives_the_window_the_keys_before_it_hides_the_view() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    granted(&mut owner, &mut view);
    let probe = made.borrow()[0].probe.clone();
    for event in [Event::GoTo, Event::CloseRequest] {
        view.run(&mut owner, Event::Toggle, &[]);
        let before = probe.calls().len();
        view.run(&mut owner, event, &[]);
        assert_eq!(probe.calls()[before..], [Call::FocusParent, Call::Hide]);
    }
    let before = probe.calls().len();
    view.run(&mut owner, Event::GoTo, &[]);
    assert_eq!(probe.calls().len(), before, "a go-to while the page is hidden touches nothing");
}

#[test]
fn the_view_is_built_with_the_resolved_chords_and_the_windows_area() {
    let (mut view, made) = HomeView::recording(None);
    let chord = Chord { ctrl: true, alt: false, shift: true, super_: false, key: sot_webview::ChordKey::Char('h') };
    view.run(&mut HomeBase::new(), Event::Granted(Ok(URL.into())), &[chord]);
    let made = made.borrow();
    assert_eq!((made[0].chords.clone(), made[0].bounds), (vec![chord], Bounds { x: 0, y: 0, width: 1000, height: 600 }));
}

#[test]
fn a_resize_sets_the_bounds_shown_or_hidden() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    let area = |w, h| Bounds { x: 0, y: 0, width: w, height: h };
    view.resized(winit::dpi::PhysicalSize::new(800, 500), 1.0);
    granted(&mut owner, &mut view);
    assert_eq!(made.borrow()[0].bounds, area(800, 500), "a resize before the view stands is the view's first bounds");
    let probe = made.borrow()[0].probe.clone();
    view.resized(winit::dpi::PhysicalSize::new(1200, 700), 2.0);
    view.run(&mut owner, Event::Toggle, &[]);
    view.resized(winit::dpi::PhysicalSize::new(640, 480), 1.5);
    assert_eq!(
        probe.calls(),
        [
            Call::SetZoom(1.0), Call::SetBounds(area(1200, 700)), Call::SetZoom(2.0),
            Call::Show, Call::FocusView,
            Call::SetBounds(area(640, 480)), Call::SetZoom(1.5),
        ],
        "hidden, then shown"
    );
}

#[test]
fn a_press_with_no_view_to_make_says_why_and_the_next_press_tries_again() {
    let (mut view, made) = HomeView::recording(Some("no view here"));
    let mut owner = HomeBase::new();
    let ran = granted(&mut owner, &mut view);
    assert_eq!((ran.pressed, ran.unavailable.as_deref()), (false, Some("no view here")), "the grant says it, the window does not");
    for _ in 0..2 {
        let ran = view.run(&mut owner, Event::Toggle, &[]);
        assert_eq!((ran.pressed, ran.unavailable.as_deref(), ran.says.len()), (true, Some("no view here"), 0));
        assert!(!owner.shown(), "the page is not shown, so no frame is held back");
    }
    assert!(made.borrow().is_empty());
}

#[test]
fn a_view_that_ended_is_built_again_at_the_next_press() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    granted(&mut owner, &mut view);
    made.borrow()[0].events.push(sot_webview::Event::Gone("the engine ended".into()));
    assert_eq!(view.take_events(false), [sot_webview::Event::Gone("the engine ended".into())]);
    view.run(&mut owner, Event::Gone("the engine ended".into()), &[]);
    view.run(&mut owner, Event::Toggle, &[]);
    assert_eq!(made.borrow().len(), 2, "a new view");
    assert_eq!(made.borrow()[1].probe.calls()[1..], [Call::Show, Call::FocusView]);
}

#[test]
fn an_address_outside_the_page_is_heard_only_while_the_page_shows() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    granted(&mut owner, &mut view);
    let events = made.borrow()[0].events.clone();
    let outside = || sot_webview::Event::Outside("https://example.org/a".into());
    events.push(outside());
    events.push(sot_webview::Event::Ready);
    assert_eq!(view.take_events(false), [sot_webview::Event::Ready], "hidden: dropped");
    events.push(outside());
    assert_eq!(view.take_events(true), [outside()], "shown: told");
}

#[test]
fn the_home_page_has_the_same_rights_in_the_window_and_in_the_browser() {
    use sot_protocol::{PageSlot, ReplyScope};
    for slot in [PageSlot::HomeBase, PageSlot::None] {
        let asked = home_request("/site/home.html".into(), slot);
        assert!(
            matches!(&asked, OutgoingReq::DocsOpen { path, direct: ReplyScope::All, shared: true, slot: got } if path == "/site/home.html" && *got == slot),
            "{asked:?}"
        );
    }
}

#[test]
fn focus_regained_gives_the_page_the_keys() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    granted(&mut owner, &mut view);
    let probe = made.borrow()[0].probe.clone();
    let before = probe.calls().len();
    view.run(&mut owner, Event::FocusRegained, &[]);
    assert_eq!(probe.calls().len(), before, "hidden: the page is not given the keys");
    view.run(&mut owner, Event::Toggle, &[]);
    view.run(&mut owner, Event::FocusRegained, &[]);
    assert_eq!(probe.calls()[before..], [Call::Show, Call::FocusView, Call::FocusView]);
}

#[test]
fn a_gone_view_cuts_in_and_is_built_again() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    granted(&mut owner, &mut view);
    view.run(&mut owner, Event::Toggle, &[]);
    made.borrow()[0].events.push(sot_webview::Event::Gone("the engine ended".into()));
    assert_eq!(view.take_events(true), [sot_webview::Event::Gone("the engine ended".into())]);
    let ran = view.run(&mut owner, Event::Gone("the engine ended".into()), &[]);
    assert_eq!(ran.says, ["the engine ended"], "its words are told");
    assert!(!owner.shown(), "the window has the keys again");
    assert!(made.borrow()[0].probe.calls().ends_with(&[Call::FocusParent, Call::Hide]), "the cut gave the window the keys first");
    let ended_calls = made.borrow()[0].probe.calls().len();
    view.resized(winit::dpi::PhysicalSize::new(10, 10), 1.0);
    assert_eq!(made.borrow()[0].probe.calls().len(), ended_calls, "the ended view is dropped, and hears nothing more");
    view.run(&mut owner, Event::Toggle, &[]);
    assert_eq!(made.borrow().len(), 2, "the next press builds a new view");
}

#[test]
fn a_daemon_restart_reloads_the_page_in_place() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    granted(&mut owner, &mut view);
    view.run(&mut owner, Event::Toggle, &[]);
    let probe = made.borrow()[0].probe.clone();
    let moved = "http://127.0.0.1:1236/restarted/index.html";
    view.run(&mut owner, Event::Granted(Ok(moved.into())), &[]);
    assert_eq!(probe.calls().last(), Some(&Call::Navigate(moved.into())));
    assert_eq!((made.borrow().len(), owner.shown()), (1, true), "the same view, still shown");
}

#[test]
fn a_dropped_views_late_event_acts_on_nothing() {
    let (mut view, made) = HomeView::recording(None);
    let mut owner = HomeBase::new();
    granted(&mut owner, &mut view);
    view.run(&mut owner, Event::Toggle, &[]);
    view.run(&mut owner, Event::Gone("the engine ended".into()), &[]);
    view.run(&mut owner, Event::Toggle, &[]);
    assert_eq!(made.borrow().len(), 2);
    made.borrow()[0].events.push(sot_webview::Event::Gone("late".into()));
    assert!(view.take_events(true).is_empty(), "the first view's queue is nobody's now");
    made.borrow()[1].events.push(sot_webview::Event::Chord(0));
    assert_eq!(view.take_events(true), [sot_webview::Event::Chord(0)]);
}

#[test]
fn a_window_where_no_view_can_be_made_says_so_before_any_grant() {
    let (view, made) = HomeView::recording_where_none_can_be_made("nowhere");
    assert_eq!(view.unavailable(), Some("nowhere"));
    assert!(made.borrow().is_empty());
    assert_eq!(HomeView::recording(None).0.unavailable(), None);
}
