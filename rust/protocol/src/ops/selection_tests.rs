use serde_json::{json, Value};

use super::*;

fn sel() -> Value {
    json!({"node_id": "a/b.md", "start": {"line": 1, "byte": 2}, "end": {"line": 3, "byte": 0}, "len": 9, "digest": 5})
}

fn req(selection: Value) -> Value {
    json!({"workspace_id": "ws-1", "selection": selection})
}

fn refused(v: Value) -> bool {
    serde_json::from_value::<SelectionSetReq>(v).is_err()
}

#[test]
fn selection_set_round_trips_and_the_digest_is_fnv1a_64() {
    assert_eq!(op::SELECTION_SET, "selection.set");
    assert!(op::ALL.contains(&op::SELECTION_SET));
    let r = SelectionSetReq {
        workspace_id: "ws-1".into(),
        selection: Some(SelectedText {
            node_id: "a/b.md".into(),
            start: TextPos { line: 1, byte: 2 },
            end: TextPos { line: 3, byte: 0 },
            len: 9,
            digest: 5,
        }),
        drawing: None,
        words: None,
    };
    assert_eq!(serde_json::to_value(&r).unwrap(), req(sel()));
    assert_eq!(serde_json::from_value::<SelectionSetReq>(req(sel())).unwrap(), r);
    let clear = SelectionSetReq { workspace_id: "ws-1".into(), selection: None, drawing: None, words: None };
    assert_eq!(serde_json::to_value(&clear).unwrap(), req(Value::Null));
    assert_eq!(serde_json::from_value::<SelectionSetReq>(req(Value::Null)).unwrap(), clear);
    for (s, v) in [("shared", SelectionState::Shared), ("held", SelectionState::Held)] {
        let res = SelectionSetRes { state: v };
        assert_eq!(serde_json::to_value(res.clone()).unwrap(), json!({"state": s}));
        assert_eq!(serde_json::from_value::<SelectionSetRes>(json!({"state": s})).unwrap(), res);
    }
    // the published FNV-1a 64 vectors, then multi-byte and LF-joined texts from an independent implementation
    assert_eq!(selection_digest(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(selection_digest("a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(selection_digest("foobar"), 0x8594_4171_f739_67e8);
    assert_ne!(selection_digest("a\nb"), selection_digest("a\r\nb"));
    assert_eq!(crate::selection_digest("é"), 0x0ac2_1707_b718_1e01);
    assert_eq!(selection_digest("a\nb"), 0xe5be_b119_0415_e670);
    assert_eq!(selection_digest("日本\n語"), 0xf969_a301_a4d5_b1d7);
}

#[test]
fn a_missing_selection_is_refused_not_read_as_a_clear() {
    assert!(refused(json!({"workspace_id": "ws-1"})));
}

#[test]
fn ids_are_bounded_at_decode() {
    let mut v = req(sel());
    v["workspace_id"] = json!("w".repeat(MAX_SELECTION_WORKSPACE));
    assert!(!refused(v.clone()));
    v["workspace_id"] = json!("w".repeat(MAX_SELECTION_WORKSPACE + 1));
    assert!(refused(v));
    let mut v = req(sel());
    v["selection"]["node_id"] = json!("n".repeat(MAX_SELECTION_NODE));
    assert!(!refused(v.clone()));
    v["selection"]["node_id"] = json!("n".repeat(MAX_SELECTION_NODE + 1));
    assert!(refused(v));
}

#[test]
fn a_range_starts_before_it_ends() {
    for (s, e, ok) in [((1, 2), (1, 3), true), ((1, 9), (2, 0), true), ((1, 2), (1, 2), false), ((2, 0), (1, 9), false), ((1, 3), (1, 2), false)] {
        let mut v = req(sel());
        v["selection"]["start"] = json!({"line": s.0, "byte": s.1});
        v["selection"]["end"] = json!({"line": e.0, "byte": e.1});
        assert_eq!(!refused(v), ok, "{s:?} to {e:?}");
    }
}

#[test]
fn len_is_one_to_two_mib() {
    for (len, ok) in [(0u64, false), (1, true), (u64::from(MAX_SELECTION_LEN), true), (u64::from(MAX_SELECTION_LEN) + 1, false)] {
        let mut v = req(sel());
        v["selection"]["len"] = json!(len);
        assert_eq!(!refused(v), ok, "len {len}");
    }
}

#[test]
fn a_wrong_type_is_refused_and_an_added_field_is_ignored() {
    for (field, bad) in [("len", json!("9")), ("digest", json!("5")), ("start", json!({"line": "1", "byte": 2})), ("end", json!({"line": 3, "byte": -1}))] {
        let mut v = req(sel());
        v["selection"][field] = bad;
        assert!(refused(v), "{field}");
    }
    let mut v = req(sel());
    v["zz"] = json!(1);
    v["selection"]["zz"] = json!(1);
    assert!(!refused(v));
    // a state that is neither value reads as `other`; a reader never takes it for shared
    let res: SelectionSetRes = serde_json::from_value(json!({"state": "later"})).unwrap();
    assert_eq!(res.state, SelectionState::Other);
}

#[test]
fn the_refusal_codes_are_fixed() {
    use selection_code::*;
    assert_eq!(
        [UNKNOWN_WORKSPACE, BAD_NODE_ID, NOT_FILE_TEXT, NO_AGENT, NOT_A_WINDOW, PUBLISH_FAILED, NOT_AN_IMAGE, TOO_LARGE],
        ["unknown_workspace", "bad_node_id", "not_file_text", "no_agent", "not_a_window", "publish_failed", "not_an_image", "too_large"]
    );
}

fn drawing_req(drawing: Value) -> Value {
    json!({"workspace_id": "ws-1", "selection": null, "drawing": drawing})
}

#[test]
fn a_drawing_rides_selection_set_within_its_bounds() {
    let figure = json!({"base": {"figure": {"node_id": "plots/fit.png"}}, "strokes": [[[0, 0], [65535, 65535]], [[7, 9]]]});
    let r = serde_json::from_value::<SelectionSetReq>(drawing_req(figure.clone())).unwrap();
    assert_eq!(r.selection, None);
    let d = r.drawing.clone().unwrap();
    assert_eq!(d.base, InkBase::Figure { node_id: "plots/fit.png".into(), page: None });
    assert_eq!(d.strokes, vec![vec![[0, 0], [65535, 65535]], vec![[7, 9]]]);
    assert_eq!(serde_json::to_value(&r).unwrap(), drawing_req(figure));
    let canvas = json!({"base": "canvas", "strokes": [[[1, 2]]]});
    let r = serde_json::from_value::<SelectionSetReq>(drawing_req(canvas.clone())).unwrap();
    assert_eq!(r.drawing.as_ref().unwrap().base, InkBase::Canvas);
    assert_eq!(serde_json::to_value(&r).unwrap(), drawing_req(canvas));
    // a request without the field decodes as before, and a clear carries no drawing key
    let old = serde_json::from_value::<SelectionSetReq>(req(sel())).unwrap();
    assert_eq!(old.drawing, None);
    assert!(serde_json::to_value(&old).unwrap().get("drawing").is_none());
    // both, no stroke, an empty stroke
    let mut both = drawing_req(json!({"base": "canvas", "strokes": [[[1, 2]]]}));
    both["selection"] = sel();
    assert!(refused(both));
    assert!(refused(drawing_req(json!({"base": "canvas", "strokes": []}))));
    assert!(refused(drawing_req(json!({"base": "canvas", "strokes": [[[1, 2]], []]}))));
    // points in all, one stroke or many: the last allowed, then one more (the points also bound the strokes)
    let strokes = |n: usize, per: usize| json!({"base": "canvas", "strokes": vec![vec![[1, 2]; per]; n]});
    assert!(!refused(drawing_req(strokes(MAX_INK_POINTS, 1))));
    assert!(refused(drawing_req(strokes(MAX_INK_POINTS + 1, 1))));
    assert!(!refused(drawing_req(strokes(1, MAX_INK_POINTS))));
    assert!(refused(drawing_req(strokes(1, MAX_INK_POINTS + 1))));
    assert!(!refused(drawing_req(strokes(2, MAX_INK_POINTS / 2))));
    assert!(refused(drawing_req(json!({"base": "canvas", "strokes": [vec![[1, 2]; MAX_INK_POINTS / 2], vec![[1, 2]; MAX_INK_POINTS / 2 + 1]]}))));
    // a coordinate is a u16, a node id is bounded
    assert!(refused(drawing_req(json!({"base": "canvas", "strokes": [[[65536, 0]]]}))));
    let fig = |n: usize| json!({"base": {"figure": {"node_id": "n".repeat(n)}}, "strokes": [[[1, 2]]]});
    assert!(!refused(drawing_req(fig(MAX_SELECTION_NODE))));
    assert!(refused(drawing_req(fig(MAX_SELECTION_NODE + 1))));
    // the largest drawing, at its widest numbers, encodes under the envelope
    let (n, per) = (1024, MAX_INK_POINTS / 1024);
    let widest = SelectionSetReq {
        workspace_id: "w".repeat(MAX_SELECTION_WORKSPACE),
        selection: None,
        drawing: Some(Drawing {
            base: InkBase::Figure { node_id: "n".repeat(MAX_SELECTION_NODE), page: None },
            strokes: vec![vec![[65535, 65535]; per]; n],
        }),
        words: None,
    };
    let bytes = serde_json::to_vec(&widest).unwrap().len();
    assert!(bytes < crate::codec::MAX_ENVELOPE_BYTES / 2, "{bytes}");
    assert!(serde_json::from_slice::<SelectionSetReq>(&serde_json::to_vec(&widest).unwrap()).is_ok());
}

/// A figure base may name a page. Without one it is written and read as before the field, so an image's base and
/// its digest do not change and an older window's request decodes; an older daemon ignores the field (an unknown
/// field is ignored) and reads the node alone.
#[test]
fn a_figure_base_may_name_a_page_and_stays_additive() {
    let paged = json!({"base": {"figure": {"node_id": "docs/paper.pdf", "page": 3}}, "strokes": [[[1, 2]]]});
    let r = serde_json::from_value::<SelectionSetReq>(drawing_req(paged.clone())).unwrap();
    assert_eq!(r.drawing.as_ref().unwrap().base, InkBase::Figure { node_id: "docs/paper.pdf".into(), page: Some(3) });
    assert_eq!(serde_json::to_value(&r).unwrap(), drawing_req(paged));
    let plain = InkBase::Figure { node_id: "plots/fit.png".into(), page: None };
    assert_eq!(serde_json::to_value(&plain).unwrap(), json!({"figure": {"node_id": "plots/fit.png"}}));
    assert_eq!(serde_json::from_value::<InkBase>(json!({"figure": {"node_id": "plots/fit.png"}})).unwrap(), plain);
    // an image's base is written byte for byte as before the field: these bytes are the input of its drawing's digest
    let image = Drawing { base: plain, strokes: vec![vec![[1, 2]]] };
    assert_eq!(serde_json::to_string(&image).unwrap(), r#"{"base":{"figure":{"node_id":"plots/fit.png"}},"strokes":[[[1,2]]]}"#);
    // the reader of a daemon built before the field (its type, copied here) reads a page's base as the node alone
    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum OldInkBase {
        Canvas,
        Figure { node_id: String },
    }
    let old: OldInkBase = serde_json::from_value(json!({"figure": {"node_id": "docs/paper.pdf", "page": 3}})).unwrap();
    assert_eq!(old, OldInkBase::Figure { node_id: "docs/paper.pdf".into() });
    assert_eq!(serde_json::from_value::<OldInkBase>(json!("canvas")).unwrap(), OldInkBase::Canvas);
    // a page is a whole number that fits `u32`
    for bad in [json!(-1), json!(1.5), json!("3"), json!(u64::from(u32::MAX) + 1)] {
        assert!(refused(drawing_req(json!({"base": {"figure": {"node_id": "a.pdf", "page": bad}}, "strokes": [[[1, 2]]]}))), "{bad}");
    }
}

fn words() -> Value {
    json!({"node_id": "docs/paper.pdf", "page": 3, "first": 4, "last": 9, "len": 30, "digest": 7})
}

/// A request shares one thing: a text selection, a drawing or a page's words, or none (a clear). Each alone decodes and
/// is written as it was read; any two, and all three, are refused.
#[test]
fn a_request_shares_one_thing() {
    let drawing = json!({"base": "canvas", "strokes": [[[1, 2]]]});
    for (selection, drawing, words, ok) in [
        (sel(), None, None, true),
        (Value::Null, Some(drawing.clone()), None, true),
        (Value::Null, None, Some(words()), true),
        (sel(), Some(drawing.clone()), None, false),
        (sel(), None, Some(words()), false),
        (Value::Null, Some(drawing.clone()), Some(words()), false),
        (sel(), Some(drawing.clone()), Some(words()), false),
    ] {
        let mut v = req(selection);
        if let Some(d) = drawing {
            v["drawing"] = d;
        }
        if let Some(w) = words {
            v["words"] = w;
        }
        let read = serde_json::from_value::<SelectionSetReq>(v.clone());
        assert_eq!(read.is_ok(), ok, "{v}");
        if let Ok(r) = read {
            assert_eq!(serde_json::to_value(&r).unwrap(), v, "written as read");
        }
    }
}

/// A page's words ride `selection.set` within their bounds: the page from 1, `first` not after `last`, `len` 1 to 2 MiB,
/// a bounded node id, numbers typed. A request without the field decodes as before and a clear carries no `words` key.
#[test]
fn a_words_selection_is_bounded_at_decode_and_stays_additive() {
    let r = serde_json::from_value::<SelectionSetReq>(json!({"workspace_id": "ws-1", "selection": null, "words": words()})).unwrap();
    let want = SelectedWords { node_id: "docs/paper.pdf".into(), page: 3, first: 4, last: 9, len: 30, digest: 7 };
    assert_eq!(r.words, Some(want));
    let old = serde_json::from_value::<SelectionSetReq>(req(Value::Null)).unwrap();
    assert!(old.words.is_none() && serde_json::to_value(&old).unwrap().get("words").is_none());
    let max = u64::from(MAX_SELECTION_LEN);
    for (field, value, ok) in [
        ("page", json!(1), true), ("page", json!(0), false), ("first", json!(9), true), ("first", json!(10), false),
        ("len", json!(1), true), ("len", json!(max), true), ("len", json!(0), false), ("len", json!(max + 1), false),
        ("node_id", json!("n".repeat(MAX_SELECTION_NODE)), true), ("node_id", json!("n".repeat(MAX_SELECTION_NODE + 1)), false),
        ("last", json!(-1), false), ("digest", json!("7"), false),
    ] {
        let mut w = words();
        w[field] = value;
        let read = serde_json::from_value::<SelectionSetReq>(json!({"workspace_id": "ws-1", "selection": null, "words": w}));
        assert_eq!(read.is_ok(), ok, "{field}: {}", w[field]);
    }
}

#[test]
fn whole_lines_names_a_files_lines_as_the_daemon_reads_them() {
    assert_eq!(whole_lines("a\nb\nc\n", 2, 3), Some((((1, 0), (2, 1)), "b\nc".to_string())));
    assert_eq!(whole_lines("a\r\nb\r\nc", 2, 3), Some((((1, 0), (2, 1)), "b\nc".to_string())));
    assert_eq!(whole_lines("a\nb", 2, 2), Some((((1, 0), (1, 1)), "b".to_string())));
    assert_eq!(whole_lines("a\n\nb", 1, 2), Some((((0, 0), (1, 0)), "a\n".to_string())));
    assert_eq!(whole_lines("é\nx", 1, 1), Some((((0, 0), (0, 2)), "é".to_string())));
    assert_eq!(whole_lines("a\n", 1, 2), Some((((0, 0), (1, 0)), "a\n".to_string())), "an empty last piece is a line");
    assert_eq!(whole_lines("a\n\n\nb", 2, 3), Some((((1, 0), (2, 0)), "\n".to_string())), "two empty lines hold a byte");
    assert_eq!(whole_lines("a\r\r\nb", 1, 1), Some((((0, 0), (0, 2)), "a\r".to_string())), "one CR strips");
    assert_eq!(whole_lines("a\r", 1, 1), Some((((0, 0), (0, 1)), "a".to_string())), "a CR ending the text strips");
    assert_eq!(whole_lines("\n\n", 1, 2), Some((((0, 0), (1, 0)), "\n".to_string())));
    assert_eq!(whole_lines("a\nb", 0, 1), None, "first is 0");
    assert_eq!(whole_lines("a\nb", 2, 1), None, "first after last");
    assert_eq!(whole_lines("a\nb", 2, 4), None, "last past the text");
    assert_eq!(whole_lines("a\n\nb", 2, 2), None, "a single empty line");
}
