//! Tests of `count`: the model of new posts alone. No clock, no network.

use sot_protocol::chat::{ChatAuthor, ChatRecord, Origin, Ts};

use crate::count::{Count, Counter, MAX_POSTS};

const C: &str = "C0AAAA";
const PERSON: &str = "U0PERS";
const OTHER: &str = "U0OTHR";

/// The second after the epoch the tests count from: `at(n)` orders by `n`.
fn at(n: u64) -> Ts {
    Ts::parse(&format!("{}.000100", 1_700_000_000 + n)).unwrap()
}

fn rec(origin: Origin, author: &str, ts: u64, thread: u64) -> ChatRecord {
    ChatRecord {
        workspace: "T0TEAM".into(),
        channel: C.into(),
        ts: at(ts),
        thread_ts: at(thread),
        author: ChatAuthor { id: author.into(), name: String::new() },
        origin,
        ..ChatRecord::fixture()
    }
}

/// Another member's top-level post.
fn post(ts: u64) -> ChatRecord {
    rec(Origin::Member, OTHER, ts, ts)
}

/// The person's own top-level post.
fn own(ts: u64) -> ChatRecord {
    rec(Origin::Member, PERSON, ts, ts)
}

fn counter() -> Counter {
    let mut c = Counter::new(Some(PERSON));
    c.track(C);
    c
}

fn posts(c: &Counter) -> usize {
    c.count(C).posts
}

#[test]
fn only_another_members_top_level_post_counts() {
    // Each row is one record arriving after an earlier read to ts 10: (origin, author, ts, thread, counts).
    let cases = [
        (Origin::Member, OTHER, 20, 20, true),
        (Origin::Member, OTHER, 5, 5, false),
        (Origin::Member, OTHER, 10, 10, false),
        (Origin::Member, PERSON, 20, 20, false),
        (Origin::Member, OTHER, 20, 15, false),
        (Origin::Member, PERSON, 20, 15, false),
        (Origin::Row, OTHER, 20, 20, false),
        (Origin::Bot, OTHER, 20, 20, false),
        (Origin::Drawer, OTHER, 20, 20, false),
        (Origin::Other, OTHER, 20, 20, false),
    ];
    for (origin, author, ts, thread, counts) in cases {
        let mut c = counter();
        c.record(&post(10));
        c.seen(C, &at(10));
        c.record(&rec(origin, author, ts, thread));
        assert_eq!(posts(&c), usize::from(counts), "{origin:?} by {author} at {ts} in thread {thread}");
    }
    // A channel nobody counts counts nothing.
    let mut c = Counter::new(Some(PERSON));
    c.record(&post(20));
    assert_eq!(c.count(C), Count::default());
}

#[test]
fn the_persons_own_post_clears_what_came_before_it() {
    let mut c = counter();
    for n in [3, 4, 8] {
        c.record(&post(n));
    }
    assert_eq!(posts(&c), 3);
    c.record(&own(5));
    assert_eq!(posts(&c), 1, "the own post did not read the two before it");
    // A later post counts again, and an earlier one handed over late does not.
    c.record(&post(9));
    c.record(&post(4));
    assert_eq!(posts(&c), 2);
    // The person's reply reads nothing of the channel.
    c.record(&rec(Origin::Member, PERSON, 12, 8));
    assert_eq!(posts(&c), 2, "a reply moved the channel's mark");
    // The mark never moves back: an own post older than the mark leaves it.
    c.record(&own(2));
    assert_eq!(posts(&c), 2);
    c.record(&post(3));
    assert_eq!(posts(&c), 2, "a post before the own post counted");
}

#[test]
fn a_seen_is_clamped_to_the_newest_record_received_and_never_lowers_the_mark() {
    let mut c = counter();
    c.record(&post(3));
    c.record(&post(7));
    // A seen between the posts reads the first only.
    c.seen(C, &at(5));
    assert_eq!(posts(&c), 1);
    // A seen of a post not yet made reads what was received, no more: the post that arrives next still counts.
    c.seen(C, &at(50));
    assert_eq!(posts(&c), 0);
    c.record(&post(20));
    assert_eq!(posts(&c), 1, "a seen of the future cleared a post made after it");
    // The newest record of any origin and of a reply bounds a seen.
    c.record(&rec(Origin::Row, OTHER, 30, 30));
    c.record(&post(25));
    c.seen(C, &at(30));
    assert_eq!(posts(&c), 0);
    c.record(&post(31));
    // A lower seen leaves the mark; one for a channel not counted changes nothing.
    c.seen(C, &at(1));
    assert_eq!(posts(&c), 1);
    c.record(&post(26));
    assert_eq!(posts(&c), 1, "the mark moved back");
    c.seen("C0ZZZZ", &at(99));
}

#[test]
fn a_deleted_post_leaves_the_count() {
    let mut c = counter();
    c.record(&post(3));
    c.record(&post(4));
    c.deleted(C, &at(3));
    assert_eq!(posts(&c), 1);
    // A delete of a post not held, or of a channel not counted, changes nothing.
    c.deleted(C, &at(3));
    c.deleted("C0ZZZZ", &at(4));
    assert_eq!(posts(&c), 1);
}

#[test]
fn past_a_hundred_the_oldest_leave_and_the_count_says_more() {
    let mut c = counter();
    for n in 1..=MAX_POSTS as u64 {
        c.record(&post(n));
    }
    assert_eq!(c.count(C), Count { posts: MAX_POSTS, more: false });
    c.record(&post(MAX_POSTS as u64 + 1));
    assert_eq!(c.count(C), Count { posts: MAX_POSTS, more: true }, "the oldest did not leave");
    // Reading past the dropped post ends `more`; reading only some of the held ones does not.
    c.seen(C, &at(50));
    assert_eq!(c.count(C), Count { posts: 51, more: false }, "the dropped post is before the mark");
    let mut c = counter();
    for n in 1..=MAX_POSTS as u64 + 5 {
        c.record(&post(n * 10));
    }
    c.seen(C, &at(30));
    assert!(c.count(C).more, "a post dropped after the mark was forgotten");
    c.seen(C, &at(60));
    assert!(!c.count(C).more);
}

#[test]
fn a_workspace_with_no_person_counts_nothing() {
    for person in [None, Some("")] {
        let mut c = Counter::new(person);
        c.track(C);
        c.record(&post(3));
        c.record(&own(4));
        c.record(&rec(Origin::Member, "", 5, 5));
        assert_eq!(c.count(C), Count::default(), "{person:?} counted");
        // Nothing was received as far as a seen is concerned.
        c.seen(C, &at(9));
        assert_eq!(c.count(C), Count::default());
    }
}

#[test]
fn a_post_received_twice_is_counted_once() {
    let mut c = counter();
    c.record(&post(3));
    c.record(&post(3));
    assert_eq!(posts(&c), 1, "the socket's post and a pass's counted twice");
    // Nor after it was read: a replay of a read post is before the mark.
    c.seen(C, &at(3));
    c.record(&post(3));
    assert_eq!(posts(&c), 0, "a read post came back");
    // Nor is a post dropped at the bound counted again when it is handed over again.
    for n in 10..=10 + MAX_POSTS as u64 {
        c.record(&post(n));
    }
    c.record(&post(10));
    assert_eq!(c.count(C), Count { posts: MAX_POSTS, more: true });
}

#[test]
fn counted_names_only_the_channels_that_have_a_count() {
    let mut c = Counter::new(Some(PERSON));
    for ch in ["C0BBBB", "C0AAAA", "C0CCCC"] {
        c.track(ch);
    }
    let mut elsewhere = post(5);
    elsewhere.channel = "C0CCCC".into();
    let mut quiet = post(6);
    quiet.channel = "C0BBBB".into();
    c.record(&elsewhere);
    c.record(&quiet);
    c.seen("C0BBBB", &at(6));
    c.record(&post(7));
    assert_eq!(c.counted(), [(C, Count { posts: 1, more: false }), ("C0CCCC", Count { posts: 1, more: false })]);
}
