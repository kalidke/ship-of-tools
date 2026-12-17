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
    // (what the row is, decided, preview rectangle, dialog, help box, home base, where the page fills)
    let rows: [(&str, bool, ScreenRect, bool, Option<ScreenRect>, bool, Option<Bounds>); 11] = [
        ("nothing covers it", true, pane, false, None, false, at(300, 40, 700, 500)),
        ("the pane does not decide on a page", false, pane, false, None, false, None),
        ("a full-height drawer leaves the preview no width", true, rect(300.0, 40.0, 0.0, 500.0), false, None, false, None),
        ("another pane maximized leaves it no height", true, rect(300.0, 40.0, 700.0, 0.0), false, None, false, None),
        ("the help peek over the preview", true, pane, false, Some(rect(300.0, 400.0, 700.0, 140.0)), false, None),
        ("the help peek over another pane", true, pane, false, Some(rect(0.0, 40.0, 290.0, 140.0)), false, at(300, 40, 700, 500)),
        ("a box that only touches its edge", true, pane, false, Some(rect(0.0, 40.0, 300.0, 140.0)), false, at(300, 40, 700, 500)),
        ("the close dialog", true, pane, true, None, false, None),
        ("the home base", true, pane, false, None, true, None),
        ("a rectangle on fractions lies inside the pane", true, rect(300.4, 40.6, 699.3, 499.3), false, None, false, at(301, 41, 698, 498)),
        ("less than a pixel", true, rect(300.2, 40.0, 0.5, 500.0), false, None, false, None),
    ];
    for (what, decided, preview, dialog, help, home, want) in rows {
        assert_eq!(pane_page_bounds(decided, preview, dialog, help, home), want, "{what}");
    }
}
