use super::*;
use sot_webview::Bounds;

fn rect(x: f32, y: f32, w: f32, h: f32) -> ScreenRect {
    ScreenRect { x, y, w, h }
}

fn at(x: i32, y: i32, width: u32, height: u32) -> Option<Bounds> {
    Some(Bounds { x, y, width, height })
}

/// Each row is what the frame knows when it places the page, and where the page fills.
#[test]
fn the_pane_page_shows_only_when_nothing_covers_it() {
    let pane = rect(300.0, 40.0, 700.0, 500.0);
    // (what the row is, decided, preview rectangle, dialog, help box, where the page fills)
    let rows: [(&str, bool, ScreenRect, bool, Option<ScreenRect>, Option<Bounds>); 10] = [
        ("nothing covers it", true, pane, false, None, at(300, 40, 700, 500)),
        ("the pane does not decide on a page", false, pane, false, None, None),
        ("a full-height drawer leaves the preview no width", true, rect(300.0, 40.0, 0.0, 500.0), false, None, None),
        ("another pane maximized leaves it no height", true, rect(300.0, 40.0, 700.0, 0.0), false, None, None),
        ("the help peek over the preview", true, pane, false, Some(rect(300.0, 400.0, 700.0, 140.0)), None),
        ("the help peek over another pane", true, pane, false, Some(rect(0.0, 40.0, 290.0, 140.0)), at(300, 40, 700, 500)),
        ("a box that only touches its edge", true, pane, false, Some(rect(0.0, 40.0, 300.0, 140.0)), at(300, 40, 700, 500)),
        ("the close dialog", true, pane, true, None, None),
        ("a rectangle on fractions lies inside the pane", true, rect(300.4, 40.6, 699.3, 499.3), false, None, at(301, 41, 698, 498)),
        ("less than a pixel", true, rect(300.2, 40.0, 0.5, 500.0), false, None, None),
    ];
    for (what, decided, preview, dialog, help, want) in rows {
        assert_eq!(pane_page_bounds(decided, preview, dialog, help), want, "{what}");
    }
}

/// A page that measures its view once, as it loads, measures the pane: the view is built at the pane's rectangle where the
/// frames have laid it out, and at the window's whole area only before any has.
#[test]
fn the_view_is_built_at_the_panes_rectangle() {
    let pane = Bounds { x: 300, y: 40, width: 700, height: 500 };
    let (mut view, made) = PaneView::recording();
    view.pane_is(pane_rect(rect(300.0, 40.0, 700.0, 500.0)), true);
    view.build("http://127.0.0.1:1/p".into()).unwrap();
    assert_eq!(made.borrow()[0].bounds, pane, "built after a frame laid the pane out");
    view.pane_is(None, true);
    view.build("http://127.0.0.1:1/p".into()).unwrap();
    assert_eq!(made.borrow()[1].bounds, pane, "a frame that gives the pane no pixel leaves the last rectangle");
    let (mut view, made) = PaneView::recording();
    view.build("http://127.0.0.1:1/p".into()).unwrap();
    assert_eq!(made.borrow()[0].bounds, Bounds { x: 0, y: 0, width: 1000, height: 600 }, "built before any frame laid the pane out");
}

/// The one view of a pane that keeps none, the overview's and the Widgets page's, is given each new rectangle of the pane while hidden, so
/// a page loaded into it meanwhile is laid out at the pane's size, and a change while it shows is told once.
#[test]
fn a_hidden_view_is_given_the_panes_rectangle_when_it_changes() {
    use crate::ui::home_drive::recorder::Call;
    let (pane, moved) = (Bounds { x: 300, y: 40, width: 700, height: 500 }, Bounds { x: 200, y: 30, width: 500, height: 400 });
    let (mut view, made) = PaneView::recording();
    view.pane_is(Some(pane), true);
    view.build("http://127.0.0.1:1/p".into()).unwrap();
    view.place(Some(pane));
    view.place(None);
    view.pane_is(Some(moved), true);
    let probe = made.borrow()[0].probe.clone();
    // the build's own `SetZoom` is the first call
    let calls = || probe.calls().split_off(1);
    assert_eq!(calls(), [Call::Show, Call::Hide, Call::SetBounds(moved)], "the new rectangle reaches the hidden view, which stays hidden");
    view.pane_is(Some(moved), true);
    view.place(Some(moved));
    assert_eq!(calls()[3..], [Call::Show], "shown at the rectangle it was given, it is told nothing again");
    view.pane_is(Some(pane), true);
    view.place(Some(pane));
    assert_eq!(calls()[4..], [Call::SetBounds(pane)], "a change while shown is told once");
}

/// A kept page that is hidden keeps the size it was left at, whatever size the pane has for the session shown meanwhile, one with no page
/// too; it is given the pane's as it shows again, and with the next address it is sent to.
#[test]
fn a_hidden_page_is_not_given_another_size() {
    use crate::ui::home_drive::recorder::Call;
    let (pane, moved) = (Bounds { x: 300, y: 40, width: 700, height: 500 }, Bounds { x: 200, y: 30, width: 500, height: 400 });
    let (mut view, made) = PaneView::recording();
    view.settle(Some(pane), None, false);
    view.bring(1);
    view.build("http://127.0.0.1:1/n/p.html".into()).unwrap();
    view.settle(Some(pane), Some(pane), false);
    let calls = || made.borrow()[0].probe.calls().split_off(1);
    view.settle(Some(moved), None, false);
    assert_eq!(calls(), [Call::Show, Call::Hide], "the next session has no page and another drawer");
    view.settle(Some(pane), Some(pane), false);
    assert_eq!(calls()[2..], [Call::Show], "back at the size it was left at");
    view.settle(Some(pane), None, false);
    view.settle(Some(moved), Some(moved), false);
    assert_eq!(calls()[3..], [Call::Hide, Call::SetBounds(moved), Call::Show]);
    view.settle(Some(pane), None, false);
    view.navigate("http://127.0.0.1:1/n/q.html");
    assert_eq!(calls()[6..], [Call::Hide, Call::SetBounds(pane), Call::Navigate("http://127.0.0.1:1/n/q.html".into())]);
}

/// Each page kept has a view of its own, and the pane one in front: another comes to the front with the pane's rectangle before it shows,
/// the one before it is hidden and gives up the keys, the click's pane is remembered, and a view ends alone.
#[test]
fn a_kept_view_comes_to_the_front_at_the_panes_rectangle() {
    use crate::ui::home_drive::recorder::Call;
    let (pane, moved) = (Bounds { x: 300, y: 40, width: 700, height: 500 }, Bounds { x: 200, y: 30, width: 500, height: 400 });
    let (mut view, made) = PaneView::recording();
    for name in [1, 2] {
        view.bring(name);
        view.build(format!("http://127.0.0.1:1/n{name}/p.html")).unwrap();
        view.settle(Some(pane), Some(pane), true);
    }
    let calls = |at: usize| made.borrow()[at].probe.calls();
    assert_eq!(calls(0)[1..], [Call::SetBounds(pane), Call::Show, Call::FocusView, Call::FocusParent, Call::Hide]);
    view.settle(Some(moved), Some(moved), true);
    view.bring(1);
    view.settle(Some(moved), Some(moved), true);
    assert_eq!(calls(0)[6..], [Call::SetBounds(moved), Call::Show, Call::FocusView], "nothing while it was behind");
    assert_eq!(calls(1).last(), Some(&Call::Hide));
    made.borrow()[1].events.push(sot_webview::Event::TookKeys);
    made.borrow()[1].events.push(sot_webview::Event::Gone("it ended".into()));
    assert!(view.drain(false).ended.is_empty());
    assert_eq!(view.ended_behind(), [(2, "it ended".to_string())]);
    view.end(2);
    assert_eq!(calls(1).last(), Some(&Call::Ended));
    assert!(view.shown() && view.keys());
}
