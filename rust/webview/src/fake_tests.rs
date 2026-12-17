//! The recording surface records every call in order and loads as a view does.

use std::sync::Arc;

use super::{fake, Call};
use crate::{Bounds, Events, Spec, View};

#[test]
fn the_fake_records_calls_in_order_and_keeps_the_fragment() {
    let spec = Spec {
        url: "http://127.0.0.1:1/p/#a".into(),
        bounds: Bounds { x: 0, y: 0, width: 4, height: 3 },
        chords: Vec::new(),
        events: Events::new(Arc::new(|| {})),
    };
    let (mut view, probe) = fake(&spec);
    view.set_bounds(spec.bounds);
    view.set_zoom(2.0);
    view.show();
    view.focus_view();
    probe.page_moved_to("http://127.0.0.1:1/p/#b");
    view.navigate("http://127.0.0.1:2/q/");
    view.focus_parent();
    view.hide();
    assert_eq!(
        probe.calls(),
        vec![
            Call::SetBounds(spec.bounds),
            Call::SetZoom(2.0),
            Call::Show,
            Call::FocusView,
            Call::Navigate("http://127.0.0.1:2/q/#b".into()),
            Call::FocusParent,
            Call::Hide,
        ]
    );
    assert_eq!(probe.page(), "http://127.0.0.1:2/q/#b");
}
