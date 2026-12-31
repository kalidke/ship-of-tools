use serde_json::{json, Value};

use super::*;

fn region() -> Value {
    json!({"width": 400, "height": 300, "x": 10, "y": 20, "w": 100, "h": 50})
}

fn image_req() -> Value {
    json!({"row": {"workspace_id": "ws-1", "covered": false, "preview": {
        "kind": "file", "node_id": "files:a/b.png", "pinned": true,
        "view": {"kind": "image", "zoom": 2.5, "region": region()}}}})
}

fn refused(v: Value) -> bool {
    serde_json::from_value::<FeShownReq>(v).is_err()
}

fn with_view(view: Value) -> Value {
    let mut v = image_req();
    v["row"]["preview"]["view"] = view;
    v
}

#[test]
fn the_shown_payloads_round_trip_and_refuse_what_is_out_of_bounds() {
    assert_eq!(op::FE_SHOWN, "fe.shown");
    assert_eq!(op::FE_SHOWN_READ, "fe.shown.read");
    assert!(op::ALL.contains(&op::FE_SHOWN) && op::ALL.contains(&op::FE_SHOWN_READ));

    // the report round-trips for each preview and each view, and no row is a report of none
    let file = |view| ShownPreview::File {
        node_id: "files:a/b.md".into(),
        pinned: false,
        view,
        web_page: None,
    };
    let page = |drawn, why: Option<&str>| ShownPreview::File {
        node_id: "files:a/b.html".into(),
        pinned: false,
        view: FileView::Text,
        web_page: Some(ShownWebPage { drawn, why: why.map(Into::into) }),
    };
    let reg = Region {
        width: 400,
        height: 300,
        x: 10,
        y: 20,
        w: 100,
        h: 50,
    };
    for preview in [
        ShownPreview::Empty,
        ShownPreview::Canvas,
        ShownPreview::ChatPicture,
        ShownPreview::Other,
        file(FileView::Image {
            zoom: 2.5,
            region: Some(reg),
        }),
        file(FileView::Image {
            zoom: 1.0,
            region: None,
        }),
        file(FileView::Page {
            page: 2,
            pages: 3,
            zoom: 1.0,
            region: Some(reg),
        }),
        file(FileView::Page {
            page: 3,
            pages: 3,
            zoom: 1.0,
            region: None,
        }),
        file(FileView::Picture),
        file(FileView::Lines { first: 4, last: 9 }),
        file(FileView::Text),
        file(FileView::Editing),
        page(true, None),
        page(false, None),
        page(false, Some("no web view")),
    ] {
        let req = FeShownReq {
            row: Some(ShownRow {
                workspace_id: "ws-1".into(),
                covered: true,
                preview,
            }),
            draws_web_pages: Some(true),
        };
        let back: FeShownReq = serde_json::from_value(serde_json::to_value(&req).unwrap()).unwrap();
        assert_eq!(back, req);
    }
    let none = FeShownReq::default();
    assert_eq!(serde_json::to_value(&none).unwrap(), json!({}));
    assert_eq!(serde_json::from_value::<FeShownReq>(json!({})).unwrap(), none);
    assert_eq!(
        serde_json::from_value::<FeShownReq>(json!({"row": null})).unwrap(),
        none
    );
    assert_eq!(
        serde_json::to_value(FeShownRes { ok: true }).unwrap(),
        json!({"ok": true})
    );

    // the wire form of one report is pinned
    let req: FeShownReq = serde_json::from_value(image_req()).unwrap();
    assert_eq!(serde_json::to_value(&req).unwrap(), image_req());

    // the read's reply round-trips, and an older one with no row reads as none
    let res = FeShownReadRes {
        window: "fe@h".into(),
        why: "last-used".into(),
        used_s: Some(3),
        report_s: 1,
        row: Some(ShownRowRead {
            workspace_id: "ws-1".into(),
            slug: Some("s".into()),
            covered: false,
            preview: ShownPreview::Other,
            path: Some("/p/a".into()),
            in_project: Some("a".into()),
        }),
        draws_web_pages: Some(false),
    };
    assert_eq!(
        serde_json::from_value::<FeShownReadRes>(serde_json::to_value(&res).unwrap()).unwrap(),
        res
    );
    assert_eq!(serde_json::to_value(FeShownReadReq {}).unwrap(), json!({}));
    let bare: FeShownReadRes =
        serde_json::from_value(json!({"window": "fe@h", "why": "same-computer", "report_s": 0})).unwrap();
    assert_eq!((bare.used_s, bare.row, bare.draws_web_pages), (None, None, None));

    // an id at its bound is read, one byte past is refused
    let mut v = image_req();
    v["row"]["workspace_id"] = json!("w".repeat(MAX_SHOWN_WORKSPACE));
    assert!(!refused(v.clone()));
    v["row"]["workspace_id"] = json!("w".repeat(MAX_SHOWN_WORKSPACE + 1));
    assert!(refused(v));
    let mut v = image_req();
    v["row"]["preview"]["node_id"] = json!("n".repeat(MAX_SHOWN_NODE));
    assert!(!refused(v.clone()));
    v["row"]["preview"]["node_id"] = json!("n".repeat(MAX_SHOWN_NODE + 1));
    assert!(refused(v));

    // why a page is not drawn, at its bound and one byte past; a window that predates the field tells none
    let why = |n: usize| {
        let mut v = image_req();
        v["row"]["preview"]["web_page"] = json!({"drawn": false, "why": "w".repeat(n)});
        v
    };
    assert!(!refused(why(MAX_SHOWN_WHY)) && refused(why(MAX_SHOWN_WHY + 1)));

    // a zoom is finite and positive (null is how JSON carries a NaN or an infinity)
    for (zoom, ok) in [
        (json!(0.25), true),
        (json!(0.0), false),
        (json!(-1.0), false),
        (Value::Null, false),
        (json!("2"), false),
    ] {
        assert_eq!(
            !refused(with_view(json!({"kind": "image", "zoom": zoom, "region": region()}))),
            ok,
            "zoom {zoom}"
        );
    }

    // lines run first to last
    for (first, last, ok) in [(3, 3, true), (3, 9, true), (4, 3, false)] {
        assert_eq!(
            !refused(with_view(json!({"kind": "lines", "first": first, "last": last}))),
            ok,
            "lines {first} to {last}"
        );
    }

    // a page is within its count, from 1
    for (page, pages, ok) in [(1, 1, true), (3, 3, true), (4, 3, false), (0, 3, false)] {
        let view = json!({"kind": "page", "page": page, "pages": pages, "zoom": 1.0, "region": region()});
        assert_eq!(!refused(with_view(view)), ok, "page {page} of {pages}");
    }

    // a region stays inside its size, and nothing in it overflows
    for (x, y, w, h, ok) in [
        (0, 0, 400, 300, true),
        (300, 250, 100, 50, true),
        (301, 250, 100, 50, false),
        (300, 251, 100, 50, false),
        (u32::MAX, 0, 1, 1, false),
        (0, 0, 401, 1, false),
    ] {
        let r = json!({"width": 400, "height": 300, "x": x, "y": y, "w": w, "h": h});
        assert_eq!(
            !refused(with_view(json!({"kind": "image", "zoom": 1.0, "region": r}))),
            ok,
            "region {x} {y} {w} {h}"
        );
    }

    // a region is left out while the preview is covered, and then it is none whichever way the sender leaves it out
    for view in [
        json!({"kind": "image", "zoom": 2.0}),
        json!({"kind": "image", "zoom": 2.0, "region": null}),
        json!({"kind": "page", "page": 1, "pages": 2, "zoom": 1.0}),
    ] {
        let req: FeShownReq = serde_json::from_value(with_view(view.clone())).unwrap();
        let Some(ShownRow {
            preview: ShownPreview::File { view: back, .. },
            ..
        }) = req.row
        else {
            panic!("no file view in {view}")
        };
        assert!(matches!(
            back,
            FileView::Image { region: None, .. } | FileView::Page { region: None, .. }
        ));
    }

    // an added field is ignored, and an unknown kind is refused
    let mut v = image_req();
    v["zz"] = json!(1);
    v["row"]["preview"]["view"]["zz"] = json!(1);
    assert!(!refused(v));
    let mut v = image_req();
    v["row"]["preview"]["kind"] = json!("hologram");
    assert!(refused(v));
}

#[test]
fn the_refusal_codes_are_fixed() {
    use shown_code::*;
    assert_eq!(
        (NO_WINDOW, AWAY, NO_REPORT, NOT_A_WINDOW),
        ("no_window", "away", "no_report", "not_a_window")
    );
}
