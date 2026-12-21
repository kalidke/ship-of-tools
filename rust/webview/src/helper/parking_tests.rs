use webkit2gtk::LoadEvent::{Finished, Redirected};

use super::*;

const A: &str = "http://127.0.0.1:1/a/page.html";
const B: &str = "http://127.0.0.1:1/b/page.html";

/// A view that has been shown once and is hidden, as the window leaves it between pages.
fn hidden() -> Parking {
    let mut p = Parking::new();
    assert_eq!(p.show(), Show::Map);
    assert!(p.hide());
    p
}

/// The page given has finished loading as its own, and drew.
fn drawn(p: &mut Parking, address: &str) -> Option<u64> {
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
    assert!(p.give(A).park);
    assert_eq!(p.show(), Show::Wait);
    let ticket = drawn(&mut p, A).expect("a parked view settles when its page has drawn");
    // the next address arrives between the draw and the settle that it queued
    assert!(p.give(B).bound.is_some());
    assert_eq!(p.settle(ticket), Settle::Nothing, "the first page's settle moved the view in for the second");
    assert_eq!(p.stand(), Stand::Parked);
    let ticket = drawn(&mut p, B).expect("the second page draws");
    assert_eq!(p.settle(ticket), Settle::MoveIn);
    assert_eq!(p.stand(), Stand::Shown);
}

#[test]
fn a_bound_set_for_one_address_does_nothing_for_the_next() {
    let mut p = hidden();
    let first = p.give(A).bound.expect("parked");
    let second = p.give(B).bound.expect("parked");
    assert_eq!(p.settle(first), Settle::Nothing);
    assert_eq!(p.settle(second), Settle::Unmap, "no show asked for it");
}

#[test]
fn the_load_of_another_address_is_not_the_pages() {
    let mut p = hidden();
    p.give(A);
    // the empty page's load events can arrive after the page was given, naming it as the view's address; it has no main
    // resource
    p.load(Finished, Some(A), None);
    assert_eq!(p.drew(), None, "the empty page's load settled the view");
    // so can the load of an older page
    p.load(Finished, Some(A), Some(B));
    assert_eq!(p.drew(), None, "an older page's load settled the view");
    p.load(Finished, Some(A), Some(A));
    assert!(p.drew().is_some());
}

#[test]
fn a_redirect_of_the_load_makes_its_address_the_pages() {
    let mut p = hidden();
    p.give(A);
    p.load(Redirected, Some(B), None);
    p.load(Finished, Some(B), Some(B));
    assert!(p.drew().is_some(), "the page that redirected never settled");
}

#[test]
fn a_view_settles_once_for_each_address() {
    let mut p = hidden();
    p.give(A);
    let ticket = drawn(&mut p, A).unwrap();
    assert_eq!(p.settle(ticket), Settle::Unmap);
    assert_eq!(p.stand(), Stand::Unmapped);
    assert_eq!(p.settle(ticket), Settle::Nothing, "a second settle of the same address");
    assert_eq!(p.drew(), None, "a second draw of the same page");
}

#[test]
fn a_view_never_shown_is_not_parked() {
    let mut p = Parking::new();
    assert_eq!(p.give(A), Give { park: false, bound: None });
}
