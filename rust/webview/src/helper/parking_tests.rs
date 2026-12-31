use webkit2gtk::LoadEvent::{Committed, Finished, Redirected};

use super::*;

const A: &str = "http://127.0.0.1:1/a/page.html";
const B: &str = "http://127.0.0.1:1/b/page.html";

const FIRST: &str = "http://127.0.0.1:1/first/page.html";

/// A view that has shown its first page and is hidden, as the window leaves it between pages.
fn hidden() -> Parking {
    let mut p = Parking::new();
    assert!(!p.give(FIRST, None), "a view was to be mapped before the document of its first page had come");
    assert_eq!(p.show(false), Show::Wait, "shown before its first page had come");
    assert!(come(&mut p, FIRST).map);
    let ticket = drawn(&mut p, FIRST).expect("the first page draws");
    assert_eq!(p.settle(ticket), Settle::MoveIn);
    assert!(p.hide());
    p
}

/// The document of the page given has come.
fn come(p: &mut Parking, address: &str) -> Came {
    p.load(Committed, Some(address), Some(address))
}

/// The page given, whose document has come or comes now, has finished loading as its own, and drew.
fn drawn(p: &mut Parking, address: &str) -> Option<u64> {
    come(p, address);
    p.load(Finished, Some(address), Some(address));
    p.drew()
}

#[test]
fn a_move_inside_the_page_held_needs_a_new_fragment() {
    let page = "http://127.0.0.1:1/c/page.html?n=1";
    assert!(same_document(page, &format!("{page}#a")), "a fragment where there was none");
    assert!(same_document(&format!("{page}#a"), &format!("{page}#b")), "a different fragment");
    // the page loads again for each of these
    assert!(!same_document(&format!("{page}#a"), &format!("{page}#a")), "the same address and fragment is a load");
    assert!(!same_document(page, page), "the same address");
    assert!(!same_document(&format!("{page}#a"), page), "no fragment on the target");
    assert!(!same_document(page, "http://127.0.0.1:1/c/page.html?n=2#a"), "another query");
    assert!(!same_document("about:blank", &format!("{page}#a")));
}

#[test]
fn a_settle_queued_for_one_address_does_nothing_for_the_next() {
    let mut p = hidden();
    assert!(p.give(A, None));
    assert_eq!(p.show(false), Show::Wait);
    let ticket = drawn(&mut p, A).expect("a parked view settles when its page has drawn");
    // the next address arrives between the draw and the settle that it queued
    assert!(!p.give(B, None), "a parked view was to be parked again");
    assert_eq!(p.settle(ticket), Settle::Nothing, "the first page's settle moved the view in for the second");
    assert_eq!(p.stand(), Stand::Parked);
    let ticket = drawn(&mut p, B).expect("the second page draws");
    assert_eq!(p.settle(ticket), Settle::MoveIn);
    assert_eq!(p.stand(), Stand::Shown);
}

#[test]
fn a_bound_set_for_one_address_does_nothing_for_the_next() {
    let mut p = hidden();
    p.give(A, None);
    let (first, _) = come(&mut p, A).settle.expect("a parked view's document sets a bound");
    p.give(B, None);
    let (second, _) = come(&mut p, B).settle.expect("so does the next one's");
    assert_eq!(p.settle(first), Settle::Nothing);
    assert_eq!(p.settle(second), Settle::Unmap, "no show asked for it");
}

#[test]
fn the_load_of_another_address_is_not_the_pages() {
    let mut p = hidden();
    p.give(A, None);
    p.give(B, None);
    // the empty page's load events can arrive after the page was given, naming it as the view's address; it has no main
    // resource
    assert_eq!(p.load(Committed, Some(B), None), Came::default());
    p.load(Finished, Some(B), None);
    assert_eq!(p.drew(), None, "the empty page's load settled the view");
    // so can the load of the page before, whose document sets no bound: at it the view would show the page left
    assert_eq!(p.load(Committed, Some(B), Some(A)), Came::default(), "the page left set the bound of the next");
    p.load(Finished, Some(B), Some(A));
    assert_eq!(p.drew(), None, "an older page's load settled the view");
    assert!(drawn(&mut p, B).is_some());
}

#[test]
fn a_redirect_of_the_load_makes_its_address_the_pages() {
    let mut p = hidden();
    p.give(A, None);
    assert_eq!(p.load(Redirected, Some(B), None), Came::default(), "a redirect is no document");
    assert!(drawn(&mut p, B).is_some(), "the page that redirected never settled");
}

#[test]
fn a_view_settles_once_for_each_address() {
    let mut p = hidden();
    p.give(A, None);
    let ticket = drawn(&mut p, A).unwrap();
    assert_eq!(p.settle(ticket), Settle::Unmap);
    assert_eq!(p.stand(), Stand::Unmapped);
    assert_eq!(p.settle(ticket), Settle::Nothing, "a second settle of the same address");
    assert_eq!(p.drew(), None, "a second draw of the same page");
}

#[test]
fn a_first_page_waits_out_of_the_window_from_its_document_on_and_briefly_for_its_draw() {
    let mut p = Parking::new();
    assert!(!p.give(A, None));
    assert_eq!(p.show(false), Show::Wait);
    let came = come(&mut p, A);
    assert_eq!(came, Came { map: true, settle: Some((1, PARK_BOUND)) });
    assert_eq!(p.load(Finished, Some(A), Some(A)), Came { map: false, settle: Some((1, FIRST_DRAW)) }, "on some computers no draw follows");
    assert_eq!(p.settle(1), Settle::MoveIn);
    // a later page's view would show the page it left, so it waits for the draw
    assert!(p.hide());
    assert!(p.give(B, None));
    assert_eq!(come(&mut p, B), Came { map: false, settle: Some((2, PARK_BOUND)) });
    assert_eq!(p.load(Finished, Some(B), Some(B)), Came::default());
}

#[test]
fn the_bound_counts_from_the_document_and_once() {
    let mut p = hidden();
    p.give(A, None);
    assert_eq!(p.show(false), Show::Wait);
    let (ticket, after) = come(&mut p, A).settle.expect("the document set no bound");
    assert_eq!(after, PARK_BOUND);
    assert_eq!(come(&mut p, A), Came::default(), "a second bound for one address");
    assert_eq!(p.settle(ticket), Settle::MoveIn, "the page as far as it has come");
}

#[test]
fn an_empty_page_no_page_follows_has_a_bound_and_no_draw_that_settles_it() {
    let mut p = hidden();
    p.give(BLANK, None);
    let (ticket, _) = p.load(Committed, Some(BLANK), None).settle.expect("the empty page set no bound");
    p.load(Finished, Some(BLANK), None);
    assert_eq!(p.drew(), None, "the empty page's draw settled the view, which a rectangle given next would not reach");
    assert_eq!(p.settle(ticket), Settle::Unmap);
}

/// The window tells its overview a new fragment while the page is on its way: the engine ends the load, tells it as finished with the
/// page's own address, and asks again.
#[test]
fn a_new_fragment_on_the_way_ends_the_load_and_shows_nothing_yet() {
    for mut p in [Parking::new(), hidden()] {
        p.give(&format!("{A}#one"), None);
        assert_eq!(p.show(false), Show::Wait);
        let to = format!("{A}#two");
        assert_eq!(p.load(Finished, Some(&to), Some(&format!("{A}#one"))), Came::default());
        assert_eq!(p.drew(), None, "a load that another replaced was taken for the page");
        assert!(drawn(&mut p, &to).is_some(), "the page asked for by its new fragment was taken for another");
    }
}

#[test]
fn a_page_under_another_name_shows_late_and_not_never() {
    // the engine's own spelling is a name of the page, told right after the ask
    let (given, spelled) = (format!("{A}?x=a|b"), format!("{A}?x=a%7Cb"));
    let mut p = hidden();
    p.give(&given, Some(&spelled));
    assert!(drawn(&mut p, &spelled).is_some());
    // what the view tells right after the ask can be the page's before, or the empty page's: neither is a name of this one
    for stale in [Some(A), Some(BLANK), None] {
        let mut p = hidden();
        p.give(A, None);
        p.give(B, stale);
        assert_eq!(p.load(Committed, Some(B), Some(A)), Came::default(), "{stale:?}: the page left was taken for the next");
        assert!(drawn(&mut p, B).is_some(), "{stale:?}: the page is known by the address given");
    }
    // a name that nothing told: the bound shows the page
    let mut p = Parking::new();
    p.give(A, None);
    assert_eq!(p.show(false), Show::Wait);
    assert_eq!(come(&mut p, B), Came { map: true, settle: Some((1, PARK_BOUND)) });
    assert_eq!(p.settle(1), Settle::MoveIn);
}

/// A page kept while its pane took another size comes in at its draw at that size: the first draw is of the frame WebKit holds. Where no
/// other follows, the ticket brings it in. A hide meanwhile takes the ask back.
#[test]
fn a_page_shown_at_another_size_comes_in_at_its_draw_at_that_size() {
    let kept = || {
        let mut p = Parking::new();
        p.give("http://127.0.0.1:1/n/a.html", None);
        let _ = p.load(LoadEvent::Committed, Some("http://127.0.0.1:1/n/a.html"), Some("http://127.0.0.1:1/n/a.html"));
        assert_eq!(p.show(false), Show::Wait);
        let _ = p.load(LoadEvent::Finished, Some("http://127.0.0.1:1/n/a.html"), Some("http://127.0.0.1:1/n/a.html"));
        let drawn = p.drew().unwrap();
        assert_eq!(p.settle(drawn), Settle::MoveIn);
        assert!(p.hide());
        p
    };
    let mut p = kept();
    let Show::Draw(ticket) = p.show(true) else { panic!("mapped with its old frame") };
    assert_eq!(p.drew(), None, "the frame it held");
    assert_eq!(p.drew(), Some(ticket));
    assert_eq!(p.settle(ticket), Settle::MoveIn);
    assert!(p.hide());
    assert_eq!(p.show(false), Show::Map, "drawn at this size by now");
    let mut p = kept();
    let Show::Draw(ticket) = p.show(true) else { panic!() };
    assert_eq!(p.settle(ticket), Settle::MoveIn, "no draw came");
    let mut p = kept();
    let Show::Draw(ticket) = p.show(true) else { panic!() };
    assert!(!p.hide());
    assert_eq!(p.settle(ticket), Settle::Unmap);
}
