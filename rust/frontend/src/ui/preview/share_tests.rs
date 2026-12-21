use super::*;
use crate::ui::preview::image::{ink::InkLayer, words_select::PdfSelect};
use sot_protocol::ops::SelectionState;

fn host() -> HostKey { "h".to_string() }

fn want_in(host_name: &str, row: &str, node: &str, text: &str) -> Option<Want> {
    Want::new(host_name.to_string(), row.to_string(), node.to_string(), ((0, 0), (0, text.len())), text)
}

fn want(text: &str) -> Option<Want> { want_in("h", "r1", "files:a.txt", text) }

fn up() -> SelectionShare {
    let mut s = SelectionShare::default();
    s.on_connection(&host(), true);
    s
}

fn req(out: Option<(HostKey, OutgoingReq)>) -> SelectionSetReq {
    match out {
        Some((_, OutgoingReq::SelectionSet { req })) => req,
        _ => panic!("one selection.set expected"),
    }
}

/// Runs `reconcile` with a send that succeeds and returns what it was handed.
fn go(s: &mut SelectionShare, desired: Option<Want>) -> Option<(HostKey, OutgoingReq)> {
    let mut out = None;
    s.reconcile(desired, &[], |h, r| {
        out = Some((h.clone(), r));
        Ok::<(), ()>(())
    });
    out
}

fn done() -> SelectionReply { SelectionReply::Done(SelectionState::Shared) }

/// R10. The orderings of the share plan that a text selection has: 1 (a released range sends), 2 (the range gone sends a
/// clear), 5 (a row switch clears the old row, then sends the new), 6 (only the latest at the reply), 7 (a refusal is
/// not retried), 8 (a failed send waits for the reconnect), 9 and 10 (a connection's end forgets, a stale reply is
/// dropped), and an ended reply shows nothing and is sent again after `Connected`. Ordering 11, nothing during a drag,
/// is `flowed_selection_tests.rs::the_released_range_is_ordered_and_absent_during_a_drag`.
#[test]
fn the_window_shares_its_selection_and_withdraws_it() {
    // Nothing desired, nothing sent; a host that is down is not written to.
    let mut s = SelectionShare::default();
    assert!(go(&mut s, want("abc")).is_none());
    s.on_connection(&host(), true);

    // 1: a released range sends once; the same state again sends nothing, and the reply names the status line.
    let first = req(go(&mut s, want("abc")));
    assert_eq!(first.selection.as_ref().unwrap().len, 3);
    assert!(go(&mut s, want("abc")).is_none(), "one request in flight");
    assert_eq!(s.on_reply(&host(), &first, done()).as_deref(), Some("selection shared: the agent sees it at its next prompt"));
    assert!(go(&mut s, want("abc")).is_none());

    // 6: changes while a request is in flight send only the latest, at the reply.
    let second = req(go(&mut s, want("abcd")));
    assert!(go(&mut s, want("abcde")).is_none());
    assert!(go(&mut s, None).is_none());
    assert!(go(&mut s, want("xy")).is_none());
    s.on_reply(&host(), &second, done());
    let third = req(go(&mut s, want("xy")));
    assert_eq!(third.selection.as_ref().unwrap().len, 2);
    s.on_reply(&host(), &third, done());

    // 2: the range gone sends one clear, which earns no status line.
    let clear = req(go(&mut s, None));
    assert!(clear.selection.is_none() && clear.workspace_id == "r1");
    assert!(s.on_reply(&host(), &clear, done()).is_none());
    assert!(go(&mut s, None).is_none());

    // 5: a row switch clears the row that held the share, then shares the new row's.
    let held = req(go(&mut s, want("abc")));
    s.on_reply(&host(), &held, SelectionReply::Done(SelectionState::Held));
    let other = want_in("h", "r2", "files:b.txt", "q");
    let clear = req(go(&mut s, other.clone()));
    assert!(clear.selection.is_none() && clear.workspace_id == "r1");
    assert!(go(&mut s, other.clone()).is_none());
    s.on_reply(&host(), &clear, done());
    assert_eq!(req(go(&mut s, other)).workspace_id, "r2");
}

/// Ordering 7 and the status lines: a refusal is not retried until the state changes, and each reply kind has its line.
#[test]
fn a_refusal_is_shown_and_not_retried() {
    let mut s = up();
    let r = req(go(&mut s, want("abc")));
    let line = s.on_reply(&host(), &r, SelectionReply::Refused { code: Some("not_file_text".into()), error: "x".into() });
    assert_eq!(line.as_deref(), Some("selection not shared: this view is not the file's text"));
    assert!(go(&mut s, want("abc")).is_none());
    let r = req(go(&mut s, want("abcd")));
    let line = s.on_reply(&host(), &r, SelectionReply::Refused { code: Some("no_agent".into()), error: "x".into() });
    assert_eq!(line.as_deref(), Some("selection not shared: this row's agent takes none"));
    let r = req(go(&mut s, want("ab")));
    assert_eq!(s.on_reply(&host(), &r, SelectionReply::Refused { code: None, error: "boom".into() }).as_deref(), Some("selection not shared: boom"));
    let r = req(go(&mut s, want("abc")));
    let refused = SelectionReply::Refused { code: Some("bad_node_id".into()), error: "selection not shared: bad_node_id".into() };
    assert_eq!(s.on_reply(&host(), &r, refused).as_deref(), Some("selection not shared: bad_node_id"));
    let r = req(go(&mut s, want("ab")));
    assert_eq!(s.on_reply(&host(), &r, SelectionReply::Unsupported).as_deref(), Some("selection not shared: this host's daemon does not take selections"));
    let r = req(go(&mut s, want("abcd")));
    assert_eq!(s.on_reply(&host(), &r, SelectionReply::Done(SelectionState::Other)).as_deref(), Some("selection not shared: unknown answer"));
    let r = req(go(&mut s, want("a")));
    let held = s.on_reply(&host(), &r, SelectionReply::Done(SelectionState::Held)).unwrap();
    assert!(held.starts_with("selection held:") && held.contains("Windows Codex") && held.contains("send a prompt"), "{held}");
}

/// Orderings 8 to 10 and the ended reply: nothing is replayed, the share is sent again after `Connected`.
#[test]
fn a_lost_connection_is_answered_after_it_returns() {
    // 8: a send that fails leaves nothing in flight and waits for the reconnect.
    let mut s = up();
    s.reconcile(want("abc"), &[], |_, _| Err::<(), ()>(()));
    assert!(go(&mut s, want("abc")).is_none());
    s.on_connection(&host(), true);
    let r = req(go(&mut s, want("abc")));

    // 10: a reply that does not answer the request in flight is dropped.
    let stale = SelectionSetReq { workspace_id: "r1".into(), selection: None, drawing: None, words: None };
    assert!(s.on_reply(&host(), &stale, done()).is_none());

    // The ended reply shows nothing; the host reads as down until `Connected`, then the state is sent again.
    assert!(s.on_reply(&host(), &r, SelectionReply::Ended).is_none());
    assert!(go(&mut s, want("abc")).is_none());
    s.on_connection(&host(), true);
    let r = req(go(&mut s, want("abc")));
    s.on_reply(&host(), &r, done());

    // 9: the link ends: what the daemon held is forgotten (it withdrew it), the request in flight is retired, and the
    // late reply of the ended connection is dropped.
    let r2 = req(go(&mut s, want("abcd")));
    s.on_connection(&host(), false);
    assert!(s.on_reply(&host(), &r2, done()).is_none());
    s.on_connection(&host(), true);
    assert!(go(&mut s, None).is_none(), "nothing is held after the end, so no clear");
    assert!(go(&mut s, want("abcd")).is_some());
}

/// The wire cannot describe an empty or oversized text.
#[test]
fn text_the_wire_cannot_describe_is_not_wanted() {
    assert!(want("").is_none());
    assert!(want("a").is_some());
}

/// What the daemon checks: the range, `len` and the digest of the text.
#[test]
fn the_want_carries_what_the_daemon_checks() {
    let Share::Text(w) = Want::new("h".into(), "r1".into(), "files:a.txt".into(), ((1, 2), (3, 4)), "hello").unwrap().share else { panic!() };
    assert_eq!((w.start.line, w.start.byte, w.end.line, w.end.byte), (1, 2, 3, 4));
    assert_eq!(w.len, 5);
    assert_eq!(w.digest, selection_digest("hello"));
    assert!(Want::new("h".into(), "r".into(), "n".into(), ((0, 0), (0, 0)), &"a".repeat(MAX_SELECTION_LEN as usize + 1)).is_none());
}

/// Two hosts: one's end leaves the other's share and flight alone; a row with the same id on the other host clears the
/// first host's share before it shares; a failed send forgets that host's share, so another host can share.
#[test]
fn hosts_are_kept_apart() {
    let mut s = up();
    s.on_connection(&"g".to_string(), true);
    let r = req(go(&mut s, want("abc")));
    assert!(s.on_reply(&"g".to_string(), &r, done()).is_none(), "a reply from another host answers nothing");
    s.on_connection(&"g".to_string(), false);
    assert!(s.on_reply(&host(), &r, done()).is_some(), "the flight on h still answers");
    assert!(go(&mut s, want("abc")).is_none(), "the share on h survives g's end");
    s.on_connection(&"g".to_string(), true);
    let other = want_in("g", "r1", "files:a.txt", "abc");
    let (to, out) = go(&mut s, other.clone()).unwrap();
    assert_eq!(to, "h");
    let OutgoingReq::SelectionSet { req: clear } = out else { panic!() };
    assert!(clear.selection.is_none());
    s.on_reply(&host(), &clear, done());
    assert_eq!(go(&mut s, other).unwrap().0, "g");

    // A failed send on h, then a selection on g: g shares at once.
    let mut s = up();
    s.on_connection(&"g".to_string(), true);
    let r = req(go(&mut s, want("abc")));
    s.on_reply(&host(), &r, done());
    s.reconcile(want("abcd"), &[], |_, _| Err::<(), ()>(()));
    assert_eq!(go(&mut s, want_in("g", "r2", "files:b.txt", "q")).unwrap().0, "g");
}

/// The table of `wanted`: each missing piece gives nothing.
#[test]
fn wanted_needs_every_piece() {
    let h = host();
    let rel = || Some((((0, 0), (0, 3)), "abc".to_string()));
    assert!(wanted(true, &h, Some("r".into()), Some("n"), rel()).is_some());
    assert!(wanted(false, &h, Some("r".into()), Some("n"), rel()).is_none(), "preview not shown");
    assert!(wanted(true, &h, None, Some("n"), rel()).is_none(), "no row id");
    assert!(wanted(true, &h, Some("r".into()), None, rel()).is_none(), "no node");
    assert!(wanted(true, &h, Some("r".into()), Some("n"), None).is_none(), "mid-drag or none");
}

fn ink_want(row: &str, node: &str, revision: u64) -> Option<Want> {
    let base = InkBase::Figure { node_id: node.to_string(), page: None };
    Some(Want { host: host(), workspace_id: row.to_string(), share: Share::Ink { base, revision } })
}

fn strokes(n: usize) -> Vec<Vec<[u16; 2]>> { vec![vec![[1, 2], [3, 4]]; n] }

/// Runs `reconcile` with the drawing's strokes.
fn go_ink(s: &mut SelectionShare, desired: Option<Want>, n: usize) -> Option<(HostKey, OutgoingReq)> {
    let mut out = None;
    s.reconcile(desired, &strokes(n), |h, r| {
        out = Some((h.clone(), r));
        Ok::<(), ()>(())
    });
    out
}

/// R-D17. The orderings of the share plan for a drawing: 1 (a new revision sends), 2 (no strokes or no shown base sends
/// a clear), 4 (the base shown again sends again), 5 (a row switch clears, then shares the new row's), 6 (only the latest
/// at the reply), 7 (the status lines, no retry), 8 to 10 (a failed send, a connection's end, a stale reply). Orderings 3, 11
/// and 12 are the next test's, on a real owner.
#[test]
fn the_window_shares_its_drawing_and_withdraws_it() {
    let mut s = up();
    // 1: a drawing sends with its strokes and no selection; the same revision sends nothing.
    let first = req(go_ink(&mut s, ink_want("r1", "files:a.png", 1), 2));
    assert!(first.selection.is_none() && first.drawing.as_ref().unwrap().strokes.len() == 2);
    assert_eq!(first.drawing.as_ref().unwrap().base, InkBase::Figure { node_id: "files:a.png".into(), page: None });
    assert!(go_ink(&mut s, ink_want("r1", "files:a.png", 1), 2).is_none(), "one request in flight");
    assert_eq!(s.on_reply(&host(), &first, done()).as_deref(), Some("drawing shared: the agent sees it at its next prompt"));
    assert!(go_ink(&mut s, ink_want("r1", "files:a.png", 1), 2).is_none());

    // 1: an undo that leaves strokes is a new revision; 6: changes in flight send only the latest at the reply.
    let second = req(go_ink(&mut s, ink_want("r1", "files:a.png", 2), 1));
    assert!(go_ink(&mut s, ink_want("r1", "files:a.png", 3), 3).is_none());
    assert!(go_ink(&mut s, None, 0).is_none());
    assert!(go_ink(&mut s, ink_want("r1", "files:a.png", 4), 4).is_none());
    s.on_reply(&host(), &second, done());
    assert_eq!(req(go_ink(&mut s, ink_want("r1", "files:a.png", 4), 4)).drawing.unwrap().strokes.len(), 4);
    let last = s.flight.as_ref().unwrap().req.clone();
    s.on_reply(&host(), &last, done());

    // 2 and 3: no strokes, or the base hidden, is one clear with no status line; 4: shown again sends again.
    let clear = req(go_ink(&mut s, None, 0));
    assert!(clear.selection.is_none() && clear.drawing.is_none() && clear.workspace_id == "r1");
    assert!(s.on_reply(&host(), &clear, done()).is_none());
    assert!(go_ink(&mut s, None, 0).is_none());
    let again = req(go_ink(&mut s, ink_want("r1", "files:a.png", 4), 4));
    s.on_reply(&host(), &again, SelectionReply::Done(SelectionState::Held));

    // 5: a row switch clears the row that held the drawing, then shares the new row's.
    let clear = req(go_ink(&mut s, ink_want("r2", "files:b.png", 5), 1));
    assert!(clear.drawing.is_none() && clear.workspace_id == "r1");
    s.on_reply(&host(), &clear, done());
    assert_eq!(req(go_ink(&mut s, ink_want("r2", "files:b.png", 5), 1)).workspace_id, "r2");
    let last = s.flight.as_ref().unwrap().req.clone();

    // 7: each reply kind has its line, and a refusal is not retried until the revision changes.
    let line = |r: SelectionReply| { let mut s = up(); let q = req(go_ink(&mut s, ink_want("r1", "n", 1), 1)); s.on_reply(&host(), &q, r) };
    let refused = |c: &str| SelectionReply::Refused { code: Some(c.into()), error: "x".into() };
    let held = line(SelectionReply::Done(SelectionState::Held)).unwrap();
    assert!(held.starts_with("drawing held:") && held.contains("Windows Codex") && held.contains("send a prompt"), "{held}");
    assert_eq!(line(refused("too_large")).as_deref(), Some("drawing not shared: the image is over 40 megapixels"));
    assert_eq!(line(refused("not_an_image")).as_deref(), Some("drawing not shared: the daemon cannot read this image"));
    assert_eq!(line(refused("no_agent")).as_deref(), Some("drawing not shared: this row's agent takes none"));
    assert_eq!(line(refused("boom")).as_deref(), Some("drawing not shared: boom"));
    // a page's base travels with its page, and its `not_an_image` (also an older daemon's answer) has its own words
    let page_line = |r: SelectionReply| {
        let (mut s, base) = (up(), InkBase::Figure { node_id: "files:doc.pdf".into(), page: Some(3) });
        let q = req(go_ink(&mut s, Some(Want { host: host(), workspace_id: "r1".into(), share: Share::Ink { base: base.clone(), revision: 1 } }), 1));
        assert_eq!(q.drawing.as_ref().unwrap().base, base);
        s.on_reply(&host(), &q, r)
    };
    // a current daemon's refusal says nothing of an update; the word for a daemon that draws no pages is fe-net's answer
    assert_eq!(page_line(refused("not_an_image")).as_deref(), Some("drawing not shared: the daemon could not render this page"));
    assert_eq!(page_line(SelectionReply::Unsupported).as_deref(), Some("drawing not shared: this daemon cannot draw on a PDF page; update it"));
    assert_eq!(page_line(refused("too_large")).as_deref(), Some("drawing not shared: the image is over 40 megapixels"));
    assert_eq!(page_line(done()).as_deref(), Some("drawing shared: the agent sees it at its next prompt"));
    assert_eq!(line(SelectionReply::Unsupported).as_deref(), Some("drawing not shared: this daemon cannot take a drawing; update it"));
    s.on_reply(&host(), &last, refused("no_agent"));
    assert!(go_ink(&mut s, ink_want("r2", "files:b.png", 5), 1).is_none());
    assert!(go_ink(&mut s, ink_want("r2", "files:b.png", 6), 1).is_some());

    // 8: a failed send leaves nothing in flight; the reconnect sends. 9 and 10: the link's end forgets, a late reply is dropped.
    let mut s = up();
    s.reconcile(ink_want("r1", "n", 1), &strokes(1), |_, _| Err::<(), ()>(()));
    assert!(go_ink(&mut s, ink_want("r1", "n", 1), 1).is_none());
    s.on_connection(&host(), true);
    let r = req(go_ink(&mut s, ink_want("r1", "n", 1), 1));
    s.on_connection(&host(), false);
    assert!(s.on_reply(&host(), &r, done()).is_none());
    assert!(go_ink(&mut s, None, 0).is_none(), "nothing is held after the end, so no clear");
    s.on_connection(&host(), true);
    assert!(go_ink(&mut s, ink_want("r1", "n", 1), 1).is_some());
    // The ended reply shows nothing; the drawing is sent again after `Connected`.
    let mut s = up();
    let r = req(go_ink(&mut s, ink_want("r1", "n", 1), 1));
    assert!(s.on_reply(&host(), &r, SelectionReply::Ended).is_none());
    s.on_connection(&host(), true);
    assert!(go_ink(&mut s, ink_want("r1", "n", 1), 1).is_some());

    // The status lines the table above did not reach: an unknown answer, and a refusal with no code.
    assert_eq!(line(SelectionReply::Done(SelectionState::Other)).as_deref(), Some("drawing not shared: unknown answer"));
    assert_eq!(
        line(SelectionReply::Refused { code: None, error: "bad".into() }).as_deref(),
        Some("drawing not shared: bad")
    );
}

/// A drawing fe-net answered for was never sent, so the daemon still holds what the row shared before it (a text
/// selection replaced in place by a page's drawing on a daemon that draws no pages, or by any drawing on one that reads
/// none): the row is told to hold nothing, once, and the drawing is not asked again until it changes. After that
/// clear's reply the daemon holds nothing of this window's for the row, so hiding the drawing or switching session
/// sends the row no second clear (which would remove what another window shared there since).
#[test]
fn a_drawing_answered_here_leaves_nothing_shared() {
    // The text is shared, the drawing that replaces it is answered here, and the one clear is sent and answered.
    let refused = || {
        let mut s = up();
        let text = req(go(&mut s, want("abc")));
        s.on_reply(&host(), &text, done());
        let drawing = req(go_ink(&mut s, ink_want("r1", "files:doc.pdf", 1), 1));
        assert!(drawing.drawing.is_some() && drawing.workspace_id == "r1", "the drawing replaces the text in place");
        assert!(s.on_reply(&host(), &drawing, SelectionReply::Unsupported).unwrap().starts_with("drawing not shared: "));
        let clear = req(go_ink(&mut s, ink_want("r1", "files:doc.pdf", 1), 1));
        assert_eq!(clear, SelectionSetReq { workspace_id: "r1".into(), selection: None, drawing: None, words: None }, "the row is cleared");
        assert_eq!(s.on_reply(&host(), &clear, done()), None, "a clear is not announced");
        s
    };
    // a switch of session shares the new row's drawing with no clear to the row left
    let mut s = refused();
    let next = req(go_ink(&mut s, ink_want("r2", "files:b.png", 1), 1));
    assert!(next.workspace_id == "r2" && next.drawing.is_some(), "a second clear went to the row left: {next:?}");
    let mut s = refused();
    assert!(go_ink(&mut s, ink_want("r1", "files:doc.pdf", 1), 1).is_none(), "the same drawing is not asked again");
    // hiding the drawing sends no second clear; shown again it is asked again, and with nothing held no clear follows
    assert!(go_ink(&mut s, None, 0).is_none(), "a second clear went to the row");
    let again = req(go_ink(&mut s, ink_want("r1", "files:doc.pdf", 1), 1));
    assert!(again.drawing.is_some());
    s.on_reply(&host(), &again, SelectionReply::Unsupported);
    assert!(go_ink(&mut s, ink_want("r1", "files:doc.pdf", 1), 1).is_none(), "a clear for a row that held nothing");
    assert!(req(go_ink(&mut s, ink_want("r1", "files:doc.pdf", 2), 1)).drawing.is_some(), "a changed drawing is");
    // a link that goes before the clear is sent owes none: the daemon withdrew everything at the connection's end
    let q = s.flight.as_ref().unwrap().req.clone();
    s.on_reply(&host(), &q, SelectionReply::Unsupported);
    s.on_connection(&host(), false);
    s.on_connection(&host(), true);
    assert!(req(go_ink(&mut s, ink_want("r1", "files:doc.pdf", 2), 1)).drawing.is_some(), "after a reconnect the drawing goes, no clear first");
}

/// R-D17, orderings 3, 11 and 12, on a real owner: the shown base and the committed strokes decide, a drag sends nothing
/// until it ends, a clear or an undo to no strokes withdraws and never sends an empty drawing, and a drawing beats text.
#[test]
fn the_drawing_is_wanted_from_the_owner_and_held_during_a_drag() {
    use crate::ui::preview::image::ink::InkLayer;
    use crate::ui::ScreenRect;
    const R: ScreenRect = ScreenRect { x: 100.0, y: 50.0, w: 400.0, h: 200.0 };
    let (fig, canvas) = (InkBase::Figure { node_id: "files:a.png".into(), page: None }, InkBase::Canvas);
    let mut ink = InkLayer::default();
    ink.set_on(true);
    ink.set_frame(R, R);
    let mut s = up();
    let text = || want("abc");
    // One frame: the decision and the send, with an immediate reply; what went out.
    let frame = |s: &mut SelectionShare, ink: &InkLayer, shown: Option<&InkBase>, row: Option<&str>, text: Option<Want>| {
        let mut out = None;
        step(s, ink, shown.cloned(), &host(), row.map(String::from), (false, None), text, |h, r| {
            out = Some((h.clone(), r));
            Ok::<(), ()>(())
        });
        let sent = out.map(|o| req(Some(o)));
        if let Some(q) = &sent {
            s.on_reply(&host(), q, done());
        }
        sent
    };
    let stroke = |ink: &mut InkLayer, x: f32| {
        ink.press(Some(&fig), (x, 100.0), &R, &R, (400, 200));
        ink.release();
    };

    // No strokes: the text is wanted, so the text goes. 12: once a stroke is committed the drawing beats it.
    let q = frame(&mut s, &ink, Some(&fig), Some("r1"), text()).unwrap();
    assert!(q.selection.is_some() && q.drawing.is_none());
    stroke(&mut ink, 150.0);
    let q = frame(&mut s, &ink, Some(&fig), Some("r1"), text()).unwrap();
    assert!(q.selection.is_none() && q.drawing.as_ref().unwrap().strokes == ink.strokes());
    assert!(frame(&mut s, &ink, Some(&fig), Some("r1"), text()).is_none(), "the same revision sends nothing");

    // 11: a live stroke and a right drag send nothing; the end of a drag sends the final strokes once.
    stroke(&mut ink, 250.0);
    stroke(&mut ink, 350.0);
    frame(&mut s, &ink, Some(&fig), Some("r1"), None);
    ink.right(true, Some(&fig), (150.0, 100.0));
    assert!(frame(&mut s, &ink, Some(&fig), Some("r1"), None).is_none(), "an erase drag is held");
    ink.moved(Some(&fig), (250.0, 100.0));
    assert!(frame(&mut s, &ink, Some(&fig), Some("r1"), None).is_none(), "still held");
    ink.right(false, Some(&fig), (250.0, 100.0));
    assert_eq!(frame(&mut s, &ink, Some(&fig), Some("r1"), None).unwrap().drawing.unwrap().strokes.len(), 1);
    ink.press(Some(&fig), (200.0, 100.0), &R, &R, (400, 200));
    assert!(frame(&mut s, &ink, Some(&fig), Some("r1"), None).is_none(), "a live stroke is held");
    ink.release();
    assert_eq!(frame(&mut s, &ink, Some(&fig), Some("r1"), None).unwrap().drawing.unwrap().strokes.len(), 2);

    // 3: another base shown, or none, is a clear; a canvas drawing is a drawing.
    assert!(frame(&mut s, &ink, Some(&canvas), Some("r1"), None).unwrap().drawing.is_none());
    assert!(frame(&mut s, &ink, Some(&fig), Some("r1"), None).unwrap().drawing.is_some());
    assert!(frame(&mut s, &ink, Some(&fig), None, None).is_some(), "no row id: the held share is cleared");

    // A clear and an undo to no strokes withdraw with no drawing in the request.
    ink.clear(Some(&fig));
    let q = frame(&mut s, &ink, Some(&fig), Some("r1"), None);
    assert!(q.is_none() || q.unwrap().drawing.is_none());
    ink.undo(Some(&fig));
    assert_eq!(frame(&mut s, &ink, Some(&fig), Some("r1"), None).unwrap().drawing.unwrap().strokes.len(), 2);
    ink.undo(Some(&fig));
    ink.undo(Some(&fig));
    assert!(ink.strokes().is_empty());
    let q = frame(&mut s, &ink, Some(&fig), Some("r1"), None).unwrap();
    assert!(q.drawing.is_none() && q.selection.is_none(), "an empty drawing is never sent");
}

/// A page of a PDF drawn 1000 by 2000 at (100, 50), the whole of it in view.
const PDF_C: crate::ui::ScreenRect = crate::ui::ScreenRect { x: 100.0, y: 50.0, w: 1000.0, h: 2000.0 };

/// The screen position of a fraction of that page.
fn pdf_at(x: f32, y: f32) -> (f32, f32) { (PDF_C.x + x * PDF_C.w, PDF_C.y + y * PDF_C.h) }

/// The shown page's key: page `n` of `files:doc.pdf` in row r1.
fn pdf_key(n: u32) -> Option<crate::ui::preview::image::words_select::PageKey> {
    Some((host(), Some("r1".to_string()), "files:doc.pdf".to_string(), n))
}

/// The words owner on page 2, its words ("alpha beta" on a line near the top, "gamma" lower) held and none selected.
fn pdf_owner() -> PdfSelect {
    use sot_protocol::ops::{PageWord, PageWords};
    let word = |l: u16, t: u16, r: u16, b: u16, text: &str| PageWord { left: l, top: t, right: r, bottom: b, text: text.into() };
    let lines = vec![
        vec![word(6554, 6554, 19661, 13107, "alpha"), word(32768, 6554, 45875, 13107, "beta")],
        vec![word(6554, 32768, 19661, 39322, "gamma")],
    ];
    let mut select = PdfSelect::default();
    select.sync(pdf_key(2));
    select.set_frame(PDF_C, PDF_C);
    let serial = select.press(pdf_at(0.2, 0.15)).flatten().expect("the first press asks for the words");
    let reply = crate::net::transport::PageWordsReply::Words(PageWords { page: 2, cut: false, lines });
    select.arrived(reply, serial, &host());
    select.released();
    select
}

/// A drag from `from` to `to` over words held, released or not.
fn pdf_drag(select: &mut PdfSelect, from: (f32, f32), to: (f32, f32), release: bool) {
    assert_eq!(select.press(from), Some(None), "the words are held");
    select.moved(to);
    if release {
        select.released();
    }
}

/// A drawing of one stroke on page 2.
fn pdf_ink() -> InkLayer {
    let mut ink = InkLayer::default();
    ink.set_on(true);
    ink.press(Some(&pdf_base()), pdf_at(0.5, 0.5), &PDF_C, &PDF_C, (1000, 2000));
    ink.release();
    ink
}

fn pdf_base() -> InkBase { InkBase::Figure { node_id: "files:doc.pdf".into(), page: Some(2) } }

/// One frame over page 2 with an immediate reply: what went out and the line its reply earned.
fn pdf_frame(
    s: &mut SelectionShare, select: &PdfSelect, ink: &InkLayer, current: bool, reply: SelectionReply,
) -> Option<(SelectionSetReq, Option<String>)> {
    let mut out = None;
    step(s, ink, Some(pdf_base()), &host(), Some("r1".into()), wanted_words(select, current), None, |h, r| {
        out = Some((h.clone(), r));
        Ok::<(), ()>(())
    });
    let q = req(Some(out?));
    let line = s.on_reply(&host(), &q, reply);
    Some((q, line))
}

/// The landing's rule for the window, on a real words owner: a released selection on a PDF page is shared once, with its
/// page, its words and the length and digest of their text as wire's one join gives it; nothing goes while a drag is
/// selecting; it is withdrawn as a text selection is, by a press that selects nothing, a clear (a press elsewhere,
/// Escape), a page turn and a page no longer shown; the words win over a drawing on the same page, which goes once
/// they are gone; and the replies earn the text selection's lines, with a page's own for a changed page and an older
/// daemon, neither asked again.
#[test]
fn a_released_pdf_selection_is_shared_and_withdrawn_as_text_is() {
    let (at, drag, frame) = (pdf_at, pdf_drag, pdf_frame);
    let mut select = pdf_owner();
    let ink = InkLayer::default();
    let mut s = up();

    // A drag over "alpha beta" sends nothing while the button is down, then the words once at the release.
    drag(&mut select, at(0.2, 0.15), at(0.6, 0.15), false);
    assert!(frame(&mut s, &select, &ink, true, done()).is_none(), "nothing while the drag selects");
    select.released();
    let (q, line) = frame(&mut s, &select, &ink, true, done()).expect("the released words go");
    let w = q.words.as_ref().expect("a words request");
    assert!(q.selection.is_none() && q.drawing.is_none() && q.workspace_id == "r1");
    assert_eq!((w.node_id.as_str(), w.page, w.first, w.last), ("files:doc.pdf", 2, 0, 1));
    assert_eq!((w.len, w.digest), (10, selection_digest("alpha beta")));
    assert_eq!(line.as_deref(), Some("selection shared: the agent sees it at its next prompt"));
    assert!(frame(&mut s, &select, &ink, true, done()).is_none(), "the same words send nothing");

    // Over two lines: the text is wire's join, LF between the lines.
    drag(&mut select, at(0.2, 0.15), at(0.2, 0.55), true);
    let (q, _) = frame(&mut s, &select, &ink, true, done()).unwrap();
    let w = q.words.unwrap();
    assert_eq!((w.first, w.last, w.len, w.digest), (0, 2, 16, selection_digest("alpha beta\ngamma")));

    // Withdrawn as text is: a press and release that select nothing, a clear, a page turn, a page no longer shown.
    let withdrawn = |s: &mut SelectionShare, select: &PdfSelect, current: bool, why: &str| {
        let (q, line) = frame(s, select, &InkLayer::default(), current, done()).unwrap_or_else(|| panic!("{why}: a clear"));
        assert!(q.words.is_none() && q.selection.is_none() && q.drawing.is_none() && line.is_none(), "{why}: one quiet clear");
    };
    let reshare = |s: &mut SelectionShare, select: &mut PdfSelect| {
        drag(select, at(0.2, 0.15), at(0.6, 0.15), true);
        assert!(frame(s, select, &InkLayer::default(), true, done()).unwrap().0.words.is_some());
    };
    assert_eq!(select.press(at(0.2, 0.15)), Some(None));
    assert!(frame(&mut s, &select, &ink, true, done()).is_none(), "held while the button is down");
    select.released();
    withdrawn(&mut s, &select, true, "a press that selects nothing");
    reshare(&mut s, &mut select);
    select.clear();
    withdrawn(&mut s, &select, true, "a clear");
    reshare(&mut s, &mut select);
    withdrawn(&mut s, &select, false, "a page no longer shown");
    assert!(frame(&mut s, &select, &ink, true, done()).unwrap().0.words.is_some(), "shown again, shared again");
    select.sync(pdf_key(3));
    withdrawn(&mut s, &select, true, "a page turn");

    // The words win over a drawing on their page; the drawing goes once they are gone.
    select = pdf_owner();
    drag(&mut select, at(0.2, 0.15), at(0.6, 0.15), true);
    let inked = pdf_ink();
    assert!(frame(&mut s, &select, &inked, true, done()).unwrap().0.words.is_some(), "the words, not the drawing");
    select.clear();
    assert!(frame(&mut s, &select, &inked, true, done()).unwrap().0.drawing.is_some(), "then the drawing");

    // The lines a words reply earns; a refused share is not asked again.
    let refused = |code: &str| SelectionReply::Refused { code: Some(code.into()), error: "x".into() };
    let mut s = up();
    drag(&mut select, at(0.2, 0.15), at(0.6, 0.15), true);
    let (_, line) = frame(&mut s, &select, &ink, true, refused("not_file_text")).unwrap();
    assert_eq!(line.as_deref(), Some("selection not shared: the page's text changed or could not be read"));
    assert!(frame(&mut s, &select, &ink, true, done()).is_none(), "not asked again");
    drag(&mut select, at(0.2, 0.15), at(0.2, 0.55), true);
    let (_, line) = frame(&mut s, &select, &ink, true, SelectionReply::Unsupported).unwrap();
    assert_eq!(line.as_deref(), Some("selection not shared: this daemon cannot share text from a PDF page; update it"));
    assert!(frame(&mut s, &select, &ink, true, done()).is_none(), "not asked again");
    drag(&mut select, at(0.2, 0.15), at(0.6, 0.15), true);
    let (_, line) = frame(&mut s, &select, &ink, true, refused("no_agent")).unwrap();
    assert_eq!(line.as_deref(), Some("selection not shared: this row's agent takes none"));
}

/// A words share the daemon cannot take (fe-net's `Unsupported`, for a daemon that serves a page's words and takes none)
/// or refuses leaves the drawing under the words on the same page shared: a refused candidate counts as not wanted, so
/// the next one, the drawing, is what the daemon should hold. After the unsupported answer nothing is sent, frame after
/// frame (no clear of the drawing the daemon still holds, and the words are not asked again while they stay selected);
/// after a refusal that withdrew the row's selection the drawing is shared again, once.
#[test]
fn a_refused_words_share_falls_back_to_the_drawing_under_it() {
    let (mut select, ink, mut s) = (pdf_owner(), pdf_ink(), up());
    let quiet = |s: &mut SelectionShare, select: &PdfSelect, why: &str| {
        for _ in 0..3 {
            assert!(pdf_frame(s, select, &ink, true, done()).is_none(), "{why}: nothing is sent");
        }
    };
    assert!(pdf_frame(&mut s, &select, &ink, true, done()).unwrap().0.drawing.is_some(), "the drawing is shared");
    quiet(&mut s, &select, "the drawing is held");
    pdf_drag(&mut select, pdf_at(0.2, 0.15), pdf_at(0.6, 0.15), true);
    assert!(pdf_frame(&mut s, &select, &ink, true, SelectionReply::Unsupported).unwrap().0.words.is_some());
    quiet(&mut s, &select, "after an older daemon's answer the drawing stays");
    pdf_drag(&mut select, pdf_at(0.2, 0.15), pdf_at(0.2, 0.55), true);
    let refused = SelectionReply::Refused { code: Some("not_file_text".into()), error: "x".into() };
    assert!(pdf_frame(&mut s, &select, &ink, true, refused).unwrap().0.words.is_some());
    let (q, _) = pdf_frame(&mut s, &select, &ink, true, done()).expect("the withdrawn drawing is shared again");
    assert!(q.drawing.is_some() && q.words.is_none());
    quiet(&mut s, &select, "the drawing is held again");
    select.clear();
    quiet(&mut s, &select, "the words gone, the drawing is what the daemon holds");
}

impl crate::ui::State {
    /// A drawing's share reply is boxed with the status line; a text selection's stays on the status line alone.
    #[allow(dead_code, reason = "runs only inside a native State, from the premise overlays; no libtest body can construct one")]
    pub(in crate::ui) fn a_text_selections_reply_stays_off_the_box(&mut self) -> anyhow::Result<()> {
        self.selection_share = up();
        self.preview_notice.clear();
        let text = req(go(&mut self.selection_share, want("some words")));
        self.on_selection_reply(&host(), &text, done());
        anyhow::ensure!(self.status.text().starts_with("selection shared"), "the status line says `{}`", self.status.text());
        anyhow::ensure!(self.preview_notice.text().is_none(), "a text selection's reply was boxed");
        let drawing = req(go_ink(&mut self.selection_share, ink_want("r1", "files:a.png", 1), 2));
        self.on_selection_reply(&host(), &drawing, done());
        anyhow::ensure!(self.preview_notice.text() == Some(self.status.text()) && self.status.text().starts_with("drawing shared"),
            "a drawing's reply was not on both: `{}` and `{:?}`", self.status.text(), self.preview_notice.text());
        Ok(())
    }
}

/// One step of a scripted walk over the share.
enum Step {
    /// The view wants this (a drawing with this many strokes); the request it hands out, if any, is left in flight.
    Want(Option<Want>, usize),
    /// The request in flight is answered: the fake daemon does what its code does for that answer, then the share hears it.
    Reply(SelectionReply),
    /// A reply that answers no request in flight.
    Stale,
    Down,
    Up,
}

/// A request as the table names it: its row, then `clear`, `text:<len>`, `words:<page>:<first>-<last>` or
/// `ink:<node>[#<page>]:<strokes>`.
fn named(req: &SelectionSetReq) -> String {
    let what = match (&req.selection, &req.drawing, &req.words) {
        (Some(t), _, _) => format!("text:{}", t.len),
        (_, _, Some(w)) => format!("words:{}:{}-{}", w.page, w.first, w.last),
        (_, Some(Drawing { base: InkBase::Figure { node_id, page }, strokes }), _) => {
            format!("ink:{node_id}{}:{}", page.map_or_else(String::new, |p| format!("#{p}")), strokes.len())
        }
        (_, Some(d), _) => format!("ink:canvas:{}", d.strokes.len()),
        _ => "clear".into(),
    };
    format!("{} {what}", req.workspace_id)
}

/// Runs `steps` over a fresh share with its link up. Returns every request the share handed out, in order, and what the
/// fake daemon holds at the end, a request per row. The fake does what `agents/selection.rs` does for each answer: a
/// request answered done is held (a clear holds nothing), a refusal it answers only after withdrawing the row's
/// selection (the five codes written out below, not read from the product's list) removes the row's, any other refusal
/// and a request fe-net answered for (`Unsupported`) change nothing, and the link's end removes everything.
fn walk(steps: Vec<Step>) -> (Vec<String>, Vec<String>) {
    let (mut s, mut asked, mut daemon) = (up(), Vec::new(), std::collections::BTreeMap::<String, String>::new());
    for step in steps {
        match step {
            Step::Want(want, strokes) => {
                if let Some(out) = go_ink(&mut s, want, strokes) {
                    asked.push(named(&req(Some(out))));
                }
            }
            Step::Reply(reply) => {
                // A walk that answers a request the share never handed out says so in its list and goes on.
                let Some(q) = s.flight.as_ref().map(|f| f.req.clone()) else {
                    asked.push("an answer with nothing in flight".into());
                    continue;
                };
                match &reply {
                    SelectionReply::Done(_) if q.selection.is_some() || q.drawing.is_some() || q.words.is_some() => {
                        drop(daemon.insert(q.workspace_id.clone(), named(&q)));
                    }
                    SelectionReply::Done(_) => drop(daemon.remove(&q.workspace_id)),
                    SelectionReply::Refused { code: Some(c), .. }
                        if ["not_file_text", "bad_node_id", "no_agent", "not_an_image", "too_large"].contains(&c.as_str()) =>
                    {
                        drop(daemon.remove(&q.workspace_id));
                    }
                    SelectionReply::Ended => daemon.clear(),
                    _ => {}
                }
                s.on_reply(&host(), &q, reply);
            }
            Step::Stale => {
                let stale = SelectionSetReq { workspace_id: "nowhere".into(), selection: None, drawing: None, words: None };
                assert!(s.on_reply(&host(), &stale, done()).is_none());
            }
            Step::Down => {
                daemon.clear();
                s.on_connection(&host(), false);
            }
            Step::Up => s.on_connection(&host(), true),
        }
    }
    (asked, daemon.into_values().collect())
}

/// The share's model, walked: `held` is what the daemon holds for the row from this window, by what the daemon did with
/// each request, and `refused` is the wanted share that was refused, by the daemon or by fe-net, which counts as
/// nothing wanted while the view wants exactly it. Each row gives every request the share hands out and what the
/// daemon holds at the end. No walk sends a row a clear for something the daemon does not hold from this window (it
/// would remove what another window shared there since), and none leaves the daemon holding what the view stopped
/// wanting or was told is not shared.
#[test]
fn every_walk_ends_with_the_daemon_holding_what_the_view_shows_and_no_clear_it_does_not_owe() {
    use Step::{Down, Reply, Stale, Up};
    let text = |row: &str, t: &str| Step::Want(want_in("h", row, "files:a.txt", t), 0);
    // A drawing on page 2 of a PDF, which only a daemon that draws pages takes.
    let ink = |row: &str, rev: u64| {
        let base = InkBase::Figure { node_id: "files:doc.pdf".into(), page: Some(2) };
        Step::Want(Some(Want { host: host(), workspace_id: row.into(), share: Share::Ink { base, revision: rev } }), rev as usize)
    };
    // The words "alpha beta" on page 2 of a PDF, which only a daemon that takes a page's words takes.
    let words = |row: &str| Step::Want(Want::words(host(), row.into(), "files:doc.pdf".into(), 2, (0, 1), "alpha beta"), 0);
    let hide = || Step::Want(None, 0);
    let ok = || Reply(done());
    let local = || Reply(SelectionReply::Unsupported);
    let no = |code: &str| Reply(SelectionReply::Refused { code: Some(code.into()), error: "x".into() });
    let table: Vec<(&str, Vec<Step>, &[&str], &[&str])> = vec![
        // The drawing is one fe-net answers for itself (a page on a daemon that draws none) in the first seven.
        ("shared text, a drawing answered locally, then hide",
            vec![text("r1", "abc"), ok(), ink("r1", 1), local(), ink("r1", 1), ok(), hide()],
            &["r1 text:3", "r1 ink:files:doc.pdf#2:1", "r1 clear"], &[]),
        ("the same, then another session and back",
            vec![text("r1", "abc"), ok(), ink("r1", 1), local(), ink("r1", 1), ok(), text("r2", "q"), ok(), ink("r1", 1), ok(), ink("r1", 1), local(), ink("r1", 1)],
            &["r1 text:3", "r1 ink:files:doc.pdf#2:1", "r1 clear", "r2 text:1", "r2 clear", "r1 ink:files:doc.pdf#2:1"], &[]),
        ("nothing held, a drawing answered locally, then text",
            vec![ink("r1", 1), local(), ink("r1", 1), text("r1", "abc"), ok()],
            &["r1 ink:files:doc.pdf#2:1", "r1 text:3"], &["r1 text:3"]),
        ("a drawing answered locally, then another stroke",
            vec![ink("r1", 1), local(), ink("r1", 1), ink("r1", 2), local(), ink("r1", 2)],
            &["r1 ink:files:doc.pdf#2:1", "r1 ink:files:doc.pdf#2:2"], &[]),
        ("a drawing answered locally, the link ends, and a daemon that takes it answers",
            vec![ink("r1", 1), local(), Down, Up, ink("r1", 1), ok()],
            &["r1 ink:files:doc.pdf#2:1", "r1 ink:files:doc.pdf#2:1"], &["r1 ink:files:doc.pdf#2:1"]),
        ("shared text, a drawing answered locally, then another session's text",
            vec![text("r1", "abc"), ok(), ink("r1", 1), local(), text("r2", "q"), ok(), text("r2", "q"), ok()],
            &["r1 text:3", "r1 ink:files:doc.pdf#2:1", "r1 clear", "r2 text:1"], &["r2 text:1"]),
        ("a reply that answers no request in flight changes nothing",
            vec![text("r1", "abc"), Stale, text("r1", "abcd"), ok(), text("r1", "abcd"), ok()],
            &["r1 text:3", "r1 text:4"], &["r1 text:4"]),
        // A text the daemon refused is not held: no clear follows a drawing answered locally over it.
        ("a refused text, then a drawing answered locally that stays shown",
            vec![text("r1", "abc"), no("not_file_text"), ink("r1", 1), local(), ink("r1", 1), hide()],
            &["r1 text:3", "r1 ink:files:doc.pdf#2:1"], &[]),
        ("a refused text, a drawing answered locally over it, and the text wanted again",
            vec![text("r1", "abc"), no("not_file_text"), ink("r1", 1), text("r1", "abc"), local(), text("r1", "abc"), ok()],
            &["r1 text:3", "r1 ink:files:doc.pdf#2:1", "r1 text:3"], &["r1 text:3"]),
        ("a refused text is not asked again, and a changed one is",
            vec![text("r1", "abc"), no("not_file_text"), text("r1", "abc"), text("r1", "abcd"), ok()],
            &["r1 text:3", "r1 text:4"], &["r1 text:4"]),
        ("a refused text, then a drawing the daemon takes, then hide",
            vec![text("r1", "abc"), no("no_agent"), ink("r1", 1), ok(), hide(), ok()],
            &["r1 text:3", "r1 ink:files:doc.pdf#2:1", "r1 clear"], &[]),
        ("a drawing the daemon refused, then hide",
            vec![ink("r1", 1), no("not_an_image"), ink("r1", 1), hide()],
            &["r1 ink:files:doc.pdf#2:1"], &[]),
        ("shared text, a changed text the daemon refused and withdrew, then nothing selected",
            vec![text("r1", "abc"), ok(), text("r1", "abcd"), no("not_file_text"), text("r1", "abcd"), hide()],
            &["r1 text:3", "r1 text:4"], &[]),
        // A refusal that left the row as it was (the daemon's answer to a request it could not read): the old text is
        // still held, and is cleared once.
        ("shared text, a changed text refused with the row left as it was",
            vec![text("r1", "abc"), ok(), text("r1", "abcd"), no("handler_error"), text("r1", "abcd"), ok(), text("r1", "abcd"), hide()],
            &["r1 text:3", "r1 text:4", "r1 clear"], &[]),
        // A refusal does not outlive a change of view, also one made while the owed clear is in flight.
        ("the same, and the view wants something else and the refused text again before the clear's answer",
            vec![text("r1", "abc"), ok(), text("r1", "abcd"), no("handler_error"), text("r1", "abcd"), hide(), text("r1", "abcd"), ok(), text("r1", "abcd"), ok()],
            &["r1 text:3", "r1 text:4", "r1 clear", "r1 text:4"], &["r1 text:4"]),
        // An answer that does not say what the row holds leaves `held` as it was, so the old share is cleared, never
        // left: the stand-in keeps the old text at `publish_failed`, and takes the share it answers in an unknown state.
        ("shared text, a changed text the daemon failed to publish",
            vec![text("r1", "abc"), ok(), text("r1", "abcd"), no("publish_failed"), text("r1", "abcd"), ok(), hide()],
            &["r1 text:3", "r1 text:4", "r1 clear"], &[]),
        // A page's words that fe-net answered for (an older daemon) are not held, so no clear is owed for them, and the
        // text they replaced is cleared once.
        ("words answered locally, then nothing selected",
            vec![words("r1"), local(), words("r1"), hide()],
            &["r1 words:2:0-1"], &[]),
        ("shared text, then words answered locally over it",
            vec![text("r1", "abc"), ok(), words("r1"), local(), words("r1"), ok(), words("r1")],
            &["r1 text:3", "r1 words:2:0-1", "r1 clear"], &[]),
        ("shared words, then a drawing on their page once they are gone",
            vec![words("r1"), ok(), ink("r1", 1), ok()],
            &["r1 words:2:0-1", "r1 ink:files:doc.pdf#2:1"], &["r1 ink:files:doc.pdf#2:1"]),
        ("shared text, a changed text answered done in a state this window does not know",
            vec![text("r1", "abc"), ok(), text("r1", "abcd"), Reply(SelectionReply::Done(SelectionState::Other)), text("r1", "abcd"), ok(), hide()],
            &["r1 text:3", "r1 text:4", "r1 clear"], &[]),
    ];
    // Every row runs, so one run names every walk that fails.
    let mut failed = Vec::new();
    for (name, steps, asked, holds) in table {
        let got = walk(steps);
        if got.0 != asked || got.1 != holds {
            failed.push(format!("{name}: handed out {:?} and the daemon holds {:?}; wanted {asked:?} and {holds:?}", got.0, got.1));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
