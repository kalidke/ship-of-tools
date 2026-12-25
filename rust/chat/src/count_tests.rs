//! Tests of `count`: the model of new posts alone. No clock, no network.

use std::time::Instant;

use sot_protocol::chat::{ChatAuthor, ChatRecord, Origin, Ts};
use sot_protocol::ops::{ChatMarks, ChatThreadCount};

use crate::api::ApiError;
use crate::count::{AskPace, Count, Counter, Unread, MAX_POSTS, MAX_THREADS};
use crate::normalize::Normalized;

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
    Counter::new(Some(PERSON), [C])
}

fn posts(c: &Counter) -> usize {
    c.count(C).posts
}

#[test]
fn every_top_level_post_but_the_persons_own_counts() {
    // Each row is one record arriving after an earlier read to ts 10: (origin, author, ts, thread, counts). A session's post is
    // a `Row`, or a `Bot` where Slack left its marks out.
    let cases = [
        (Origin::Member, OTHER, 20, 20, true),
        (Origin::Member, OTHER, 5, 5, false),
        (Origin::Member, OTHER, 10, 10, false),
        (Origin::Member, PERSON, 20, 20, false),
        (Origin::Member, OTHER, 20, 15, false),
        (Origin::Member, PERSON, 20, 15, false),
        (Origin::Row, OTHER, 20, 20, true),
        (Origin::Row, OTHER, 20, 15, false),
        (Origin::Bot, OTHER, 20, 20, true),
        (Origin::Bot, OTHER, 20, 15, false),
        (Origin::Drawer, OTHER, 20, 20, true),
        (Origin::Drawer, OTHER, 20, 15, false),
        (Origin::Other, OTHER, 20, 20, true),
        (Origin::Other, OTHER, 20, 15, false),
    ];
    for (origin, author, ts, thread, counts) in cases {
        let mut c = counter();
        c.record(&post(10));
        c.seen(C, None, &at(10));
        c.record(&rec(origin, author, ts, thread));
        assert_eq!(posts(&c), usize::from(counts), "{origin:?} by {author} at {ts} in thread {thread}");
    }
    // A channel nobody counts counts nothing.
    let mut c = Counter::new(Some(PERSON), []);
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
fn a_seen_moves_the_mark_forward_and_never_back() {
    let mut c = counter();
    c.record(&post(3));
    c.record(&post(7));
    // A seen between the posts reads the first only.
    c.seen(C, None, &at(5));
    assert_eq!(posts(&c), 1);
    // A lower seen leaves the mark: a post before it, handed over late, is still read.
    c.seen(C, None, &at(1));
    c.record(&post(4));
    assert_eq!(posts(&c), 1, "the mark moved back");
    // A seen reads everything at or before it, and the next post counts.
    c.seen(C, None, &at(50));
    assert_eq!(posts(&c), 0);
    c.record(&post(51));
    assert_eq!(posts(&c), 1);
    // A channel not counted is nothing.
    c.seen("C0ZZZZ", None, &at(99));
    assert_eq!(posts(&c), 1);
}

/// A seen names a time and the hub trusts it: one ahead of every post received moves the mark there, so the posts at or
/// before that time are read when they come; only the counter holds the mark, so a restart forgets it. The contract states it.
#[test]
fn a_seen_ahead_of_every_post_moves_the_mark_to_it() {
    let mut c = counter();
    c.record(&post(3));
    c.seen(C, None, &at(1_000));
    assert_eq!(posts(&c), 0);
    c.record(&post(500));
    assert_eq!(posts(&c), 0, "a post before the seen's time never counts");
    c.record(&post(1_001));
    assert_eq!(posts(&c), 1);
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

/// A post deleted is not counted by a record of it that comes afterward (a pass that held it while the delete came, the
/// socket's late copy): the delete is remembered, until the mark passes the post or `MAX_POSTS` later deletes push it out.
#[test]
fn a_post_handed_over_after_its_delete_never_counts() {
    let mut c = counter();
    for (what, n) in [("post", 5), ("post", 7), ("delete", 7), ("post", 7)] {
        match what {
            "post" => c.record(&post(n)),
            _ => c.deleted(C, &at(n)),
        }
    }
    assert_eq!(posts(&c), 1, "the deleted post came back");
    c.deleted(C, &at(9));
    c.record(&post(9));
    assert_eq!(posts(&c), 1, "a delete before its post's record refuses the post");
    c.seen(C, None, &at(5));
    assert_eq!(posts(&c), 0);
    // Only the last MAX_POSTS deletes are remembered, and the mark takes what it passes: the memory is bounded.
    for n in 1000..1000 + MAX_POSTS as u64 + 1 {
        c.deleted(C, &at(n));
    }
    c.record(&post(1000));
    assert_eq!(posts(&c), 1, "the oldest delete of MAX_POSTS + 1 is no longer remembered");
    c.record(&post(1001));
    assert_eq!(posts(&c), 1, "a delete still remembered refuses its post");
}

/// A catch-up read asked before a delete and answered after it does not bring the post back, and the delete of a post the
/// page holds, handed over before the page, leaves it out of the count.
#[test]
fn a_delete_told_while_a_catch_up_read_was_in_flight_is_not_undone_by_its_page() {
    let mut c = counter();
    let start = at(100);
    c.record(&post(150));
    c.record(&post(160));
    c.deleted(C, &at(150));
    assert_eq!(posts(&c), 1);
    c.catch_up(C, &[post(160), post(150), post(120)], &start);
    assert_eq!(posts(&c), 2, "160 once, the new 120; the deleted 150 is not back");
    let mut never_seen = counter();
    never_seen.deleted(C, &at(150));
    never_seen.catch_up(C, &[post(150)], &start);
    assert_eq!(posts(&never_seen), 0, "a delete told before the page's record of a post counted never had it");
}

/// Deletes take only the post they name: the unread posts stay however many deletes come, and a post deleted before
/// the bound is reached leaves room for another.
#[test]
fn deletes_never_take_the_place_of_an_unread_post() {
    let mut c = counter();
    for n in 1..=5 {
        c.record(&post(n));
    }
    for n in 100..100 + MAX_POSTS as u64 + 1 {
        c.record(&post(n));
        c.deleted(C, &at(n));
    }
    assert_eq!(c.count(C), Count { posts: 5, ..Count::default() });
    let mut c = counter();
    for n in 1..=MAX_POSTS as u64 {
        c.record(&post(n));
    }
    for n in MAX_POSTS as u64 / 2 + 1..=MAX_POSTS as u64 {
        c.deleted(C, &at(n));
    }
    for n in 201..201 + MAX_POSTS as u64 / 2 {
        c.record(&post(n));
    }
    assert_eq!(c.count(C), Count { posts: MAX_POSTS, ..Count::default() });
}

/// Whatever order a post, its delete and a `seen` of it come in, the posts at or before the `seen` are read: all 120
/// orders of five events give no count.
#[test]
fn a_seen_reads_what_it_covers_in_any_order() {
    fn orders(rest: Vec<u8>, now: Vec<u8>, all: &mut Vec<Vec<u8>>) {
        if rest.is_empty() {
            all.push(now);
            return;
        }
        for i in 0..rest.len() {
            let mut left = rest.clone();
            let mut next = now.clone();
            next.push(left.remove(i));
            orders(left, next, all);
        }
    }
    let mut all = Vec::new();
    orders((0..5).collect(), Vec::new(), &mut all);
    assert_eq!(all.len(), 120);
    for order in all {
        let mut c = counter();
        for event in &order {
            match event {
                0 => c.record(&post(5)),
                1 => c.record(&post(6)),
                2 => c.record(&post(7)),
                3 => c.deleted(C, &at(7)),
                _ => c.seen(C, None, &at(7)),
            }
        }
        assert_eq!(posts(&c), 0, "{order:?}");
        c.record(&post(8));
        assert_eq!(posts(&c), 1, "{order:?}: the next post did not count");
    }
}

#[test]
fn an_event_is_a_record_or_a_delete_and_nothing_else_is() {
    let mut c = counter();
    c.event(&Normalized::New(post(3)));
    c.event(&Normalized::New(post(4)));
    c.event(&Normalized::Edited(post(5)));
    c.event(&Normalized::Unsupported);
    assert_eq!(posts(&c), 2);
    c.event(&Normalized::Deleted { workspace: "T0TEAM".into(), channel: C.into(), ts: at(3) });
    assert_eq!(posts(&c), 1);
}

#[test]
fn past_a_hundred_the_oldest_leave_and_the_count_says_more() {
    let mut c = counter();
    for n in 1..=MAX_POSTS as u64 {
        c.record(&post(n));
    }
    assert_eq!(c.count(C), Count { posts: MAX_POSTS, ..Count::default() });
    c.record(&post(MAX_POSTS as u64 + 1));
    assert_eq!(c.count(C), Count { posts: MAX_POSTS, more: true, ..Count::default() }, "the oldest did not leave");
    // Reading past the dropped post ends `more`; reading only some of the held ones does not.
    c.seen(C, None, &at(50));
    assert_eq!(c.count(C), Count { posts: 51, ..Count::default() }, "the dropped post is before the mark");
    let mut c = counter();
    for n in 1..=MAX_POSTS as u64 + 5 {
        c.record(&post(n * 10));
    }
    c.seen(C, None, &at(30));
    assert!(c.count(C).more, "a post dropped after the mark was forgotten");
    c.seen(C, None, &at(60));
    assert!(!c.count(C).more);
}

#[test]
fn a_workspace_with_no_person_counts_nothing() {
    for person in [None, Some("")] {
        let mut c = Counter::new(person, [C]);
        c.record(&post(3));
        c.record(&own(4));
        c.record(&rec(Origin::Member, "", 5, 5));
        assert_eq!(c.count(C), Count::default(), "{person:?} counted");
        c.seen(C, None, &at(9));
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
    c.seen(C, None, &at(3));
    c.record(&post(3));
    assert_eq!(posts(&c), 0, "a read post came back");
    // Nor is a post dropped at the bound counted again when it is handed over again.
    for n in 10..=10 + MAX_POSTS as u64 {
        c.record(&post(n));
    }
    c.record(&post(10));
    assert_eq!(c.count(C), Count { posts: MAX_POSTS, more: true, ..Count::default() });
}

#[test]
fn counted_names_only_the_channels_that_have_a_count() {
    let mut c = Counter::new(Some(PERSON), ["C0BBBB", "C0AAAA", "C0CCCC"]);
    let mut elsewhere = post(5);
    elsewhere.channel = "C0CCCC".into();
    let mut quiet = post(6);
    quiet.channel = "C0BBBB".into();
    c.record(&elsewhere);
    c.record(&quiet);
    c.seen("C0BBBB", None, &at(6));
    c.record(&post(7));
    assert_eq!(c.counted(), [(C, Count { posts: 1, ..Count::default() }), ("C0CCCC", Count { posts: 1, ..Count::default() })]);
}

/// A counted post mentions the person only by Slack's mention token of the person's own id, `<@id>` or `<@id|label>`: not
/// another id, a whole-channel token, a user group, the id as plain words, a literal token the poster typed (sent escaped),
/// a malformed one or the id as the start of a longer id. Each post still counts as a post; a mention also leaves with its
/// post's delete and with the mark.
#[test]
fn a_mention_is_the_persons_id_in_a_mention_token_alone() {
    let said = |ts: u64, text: &str| ChatRecord { text: text.into(), ..post(ts) };
    let mut c = counter();
    let cases = [
        ("hello <@U0PERS>", true),
        ("<@U0PERS|ada> look", true),
        ("a <@U0OTHR> and <@U0PERS> and more", true),
        ("<@U0OTHR> only", false),
        ("<@U0PERSON> a longer id", false),
        ("<@U0PERS|x|y>", true),
        ("<!here> everyone", false),
        ("<!channel> everyone", false),
        ("<!subteam^S0TEAM|team> the group", false),
        ("<#C0AAAA|general> a channel", false),
        ("U0PERS and @U0PERS in words", false),
        ("&lt;@U0PERS&gt; typed as text", false),
        ("<@U0PERS", false),
        ("<@ U0PERS>", false),
        ("no token", false),
    ];
    for (n, (text, _)) in cases.iter().enumerate() {
        c.record(&said(20 + n as u64, text));
    }
    let want = cases.iter().filter(|(_, mention)| *mention).count();
    assert_eq!(c.count(C), Count { posts: cases.len(), mentions: want, ..Count::default() }, "every post counts, the mentions are counted among them");
    // Each case alone, so a count that is right in sum for the wrong posts is red.
    for (n, (text, mention)) in cases.iter().enumerate() {
        let mut one = counter();
        one.record(&said(20, text));
        assert_eq!(one.count(C).mentions, usize::from(*mention), "case {n}: {text:?}");
    }
    // A mention leaves with its post, whether deleted or read.
    c.deleted(C, &at(20));
    assert_eq!(c.count(C).mentions, want - 1);
    c.seen(C, None, &at(20 + cases.len() as u64));
    assert_eq!(c.count(C), Count::default());
    // A post handed over twice, as the socket's and a pass's are, counts once and keeps what it was first.
    let mut twice = counter();
    twice.record(&said(30, "<@U0PERS>"));
    twice.record(&said(30, "no token"));
    assert_eq!(twice.count(C), Count { posts: 1, mentions: 1, ..Count::default() });
}

/// A read of a channel's newest page after a gap: a post of another member newer than the start and the mark that the page
/// holds is counted, once however often the page is read; one the start did not precede, or one at or before the mark, is not.
#[test]
fn a_catch_up_counts_a_new_post_once_and_none_from_before_the_start() {
    let mut c = counter();
    let start = at(100);
    let page = [post(150), post(120), post(90), post(50)];
    c.catch_up(C, &page, &start);
    assert_eq!(posts(&c), 2, "the two after the start, not the two before it");
    c.catch_up(C, &page, &start);
    assert_eq!(posts(&c), 2, "a page read again counts nothing twice");
    c.record(&post(150));
    assert_eq!(posts(&c), 2, "nor does the socket's own copy of one the page held");
    c.record(&post(160));
    c.catch_up(C, &[post(160), post(150), post(120)], &start);
    assert_eq!(posts(&c), 3, "a post the socket gave and a later page holds counts once");
    // A mark the person set holds against a page: what the mark covers is never counted.
    let mut marked = counter();
    marked.seen(C, None, &at(130));
    marked.catch_up(C, &page, &start);
    assert_eq!(posts(&marked), 1, "only the post after the mark");
    // With no person known nothing counts.
    let mut nobody = Counter::new(None, [C]);
    nobody.catch_up(C, &page, &start);
    assert_eq!(nobody.count(C), Count::default());
    // A channel not counted is nobody's.
    counter().catch_up("C0ZZZZ", &page, &start);
}

/// The page is handed over whole: a counted post inside its range that the page lacks was deleted where the socket never
/// said so, and leaves; one older or newer than the page is not the page's to say, and stays.
#[test]
fn a_counted_post_the_page_lacks_leaves_the_count_and_the_ones_outside_it_stay() {
    let mut c = counter();
    for ts in [110, 120, 130, 140, 150, 160] {
        c.record(&post(ts));
    }
    assert_eq!(posts(&c), 6);
    c.catch_up(C, &[post(150), post(140), post(120)], &at(100));
    assert_eq!(posts(&c), 5, "130 is inside the page's range and missing from it: gone; 110 and 160 are outside it and stay");
    let mut kept = counter();
    kept.record(&post(200));
    kept.catch_up(C, &[post(150), post(140)], &at(100));
    assert_eq!(kept.count(C).posts, 3, "a post newer than the page stays, and the page's two are counted");
    // An empty page says nothing of the posts held.
    c.catch_up(C, &[], &at(100));
    assert_eq!(posts(&c), 5);
}

/// The person's own post in the page reads what came before it, whether or not it is before the start.
#[test]
fn the_persons_own_post_in_a_catch_up_page_reads_what_came_before_it() {
    let mut c = counter();
    c.record(&post(110));
    c.record(&post(120));
    c.catch_up(C, &[own(30), post(140), post(120), post(110)], &at(100));
    assert_eq!(posts(&c), 3, "an own post before every counted post reads nothing of them");
    c.catch_up(C, &[post(160), own(150), post(140)], &at(100));
    assert_eq!(posts(&c), 1, "an own post at 150 reads the posts before it: only 160 is left");
}

fn replies(c: &Counter) -> usize {
    c.count(C).replies
}

/// A reply that mentions nobody counts, a session's and an app's as a member's, only in a thread the person started or replied
/// in, after what the person last posted there, and apart from the channel's posts.
#[test]
fn a_reply_counts_only_in_a_thread_the_person_posted_in() {
    let mut c = counter();
    let reply = |origin, author, ts, thread| rec(origin, author, ts, thread);
    // Another member's thread, until the person replies in it.
    c.record(&post(10));
    c.record(&reply(Origin::Member, OTHER, 11, 10));
    assert_eq!((posts(&c), replies(&c)), (1, 0), "a reply in another's thread counted");
    c.record(&reply(Origin::Member, PERSON, 12, 10));
    c.record(&reply(Origin::Member, OTHER, 11, 10));
    c.record(&reply(Origin::Member, OTHER, 13, 10));
    assert_eq!((posts(&c), replies(&c)), (1, 1), "only the reply after the person's own");
    // The person's own thread, from its first post on.
    c.record(&own(20));
    c.record(&reply(Origin::Member, OTHER, 21, 20));
    c.record(&reply(Origin::Member, OTHER, 21, 20));
    assert_eq!((posts(&c), replies(&c)), (0, 2), "one more, once");
    for (n, origin) in [Origin::Row, Origin::Bot, Origin::Drawer, Origin::Other].into_iter().enumerate() {
        c.record(&reply(origin, OTHER, 22, 9));
        assert_eq!(replies(&c), 2 + n, "{origin:?}: a reply in another's thread counted");
        c.record(&reply(origin, OTHER, 30 + n as u64, 20));
        assert_eq!(replies(&c), 3 + n, "{origin:?}: a reply in the person's thread did not count");
    }
    // A mention in a reply is told apart from the posts', and a channel with replies alone is among those that have a count.
    c.record(&ChatRecord { text: "<@U0PERS> see".into(), ..reply(Origin::Member, OTHER, 23, 20) });
    let want = Count { replies: 7, reply_mentions: 1, ..Count::default() };
    assert_eq!(c.counted(), [(C, want)]);
    // A deleted reply leaves, and does not come back.
    c.deleted(C, &at(23));
    c.record(&reply(Origin::Member, OTHER, 23, 20));
    assert_eq!(c.count(C), Count { replies: 6, ..Count::default() });
}

/// A reply that mentions the person counts in a thread they never posted in, as a mention, and the thread is theirs from that
/// reply on: a later reply counts, an earlier one handed over late does not, and the thread's `seen` clears it. A post that
/// mentions them at the channel's top level makes its thread nobody's, and neither does a reply deleted before its record.
#[test]
fn a_reply_that_mentions_the_person_makes_its_thread_theirs() {
    let naming = |origin, ts, thread| ChatRecord { text: "<@U0PERS> see".into(), ..rec(origin, OTHER, ts, thread) };
    for origin in [Origin::Member, Origin::Row] {
        let mut c = counter();
        c.record(&rec(origin, OTHER, 11, 1));
        c.record(&naming(origin, 12, 1));
        assert_eq!(c.count(C), Count { replies: 1, reply_mentions: 1, ..Count::default() }, "{origin:?}");
        c.record(&naming(origin, 12, 1));
        c.record(&rec(origin, OTHER, 11, 1));
        c.record(&rec(origin, OTHER, 13, 1));
        c.record(&rec(origin, OTHER, 14, 2));
        assert_eq!(c.count(C), Count { replies: 2, reply_mentions: 1, ..Count::default() }, "{origin:?}: only the reply after it");
        c.seen(C, Some(&at(1)), &at(12));
        assert_eq!(c.count(C), Count { replies: 1, ..Count::default() }, "{origin:?}: the mention was shown");
        c.seen(C, Some(&at(1)), &at(13));
        c.record(&naming(origin, 12, 1));
        assert_eq!(c.count(C), Count::default(), "{origin:?}: a mention read came back");
    }
    let mut c = counter();
    c.record(&naming(Origin::Member, 20, 20));
    c.record(&rec(Origin::Member, OTHER, 21, 20));
    c.deleted(C, &at(23));
    c.record(&naming(Origin::Member, 23, 22));
    c.record(&rec(Origin::Member, OTHER, 24, 22));
    assert_eq!(c.count(C), Count { posts: 1, mentions: 1, ..Count::default() });
}

/// The person's own reply reads its thread and nothing else, and their top-level post the channel and no thread.
#[test]
fn an_own_reply_clears_its_thread_and_not_the_channel() {
    let mut c = counter();
    c.record(&own(1));
    c.record(&own(2));
    c.record(&rec(Origin::Member, OTHER, 11, 1));
    c.record(&rec(Origin::Member, OTHER, 12, 2));
    c.record(&post(13));
    c.record(&rec(Origin::Member, PERSON, 14, 1));
    assert_eq!((posts(&c), replies(&c)), (1, 1), "the reply read its own thread alone");
    c.record(&own(15));
    assert_eq!((posts(&c), replies(&c)), (0, 1), "the post read the channel alone");
}

/// A `seen` of a thread reads that thread up to its time, and one of the channel reads no reply; a thread nobody counts is nothing.
#[test]
fn a_threads_seen_clears_its_replies() {
    let mut c = counter();
    c.record(&own(1));
    c.record(&own(2));
    for (ts, thread) in [(11, 1), (12, 2), (13, 1)] {
        c.record(&rec(Origin::Member, OTHER, ts, thread));
    }
    c.record(&post(14));
    c.seen(C, None, &at(50));
    assert_eq!((posts(&c), replies(&c)), (0, 3), "the channel's seen read a reply");
    c.seen(C, Some(&at(1)), &at(11));
    assert_eq!(replies(&c), 2, "the reply shown, and not the one after it");
    c.seen(C, Some(&at(9)), &at(50));
    assert_eq!(replies(&c), 2);
    c.seen(C, Some(&at(1)), &at(13));
    c.seen(C, Some(&at(2)), &at(13));
    assert_eq!(c.count(C), Count::default());
}

/// Beside its sums the counter says where the counted posts are: the oldest of the channel's, and each thread that has a counted
/// reply, with its oldest, their number and the mentions among them. A read moves the oldest on, and a place read whole says nothing.
#[test]
fn the_oldest_counted_post_and_each_threads_replies_are_told() {
    let thread = |root, first, replies, mentions| ChatThreadCount { thread: at(root), first: at(first), replies, mentions };
    let mut c = counter();
    assert_eq!((c.unread(C), c.unread("C0ZZZZ")), (Unread::default(), Unread::default()));
    for root in [1, 2, 3] {
        c.record(&own(root));
    }
    for (ts, root) in [(12, 2), (11, 1), (13, 1)] {
        c.record(&rec(Origin::Row, OTHER, ts, root));
    }
    c.record(&ChatRecord { text: "<@U0PERS> see".into(), ..rec(Origin::Member, OTHER, 14, 2) });
    c.record(&post(21));
    c.record(&post(20));
    assert_eq!(c.unread(C), Unread { first: Some(at(20)), threads: vec![thread(1, 11, 2, 0), thread(2, 12, 2, 1)] });
    c.seen(C, None, &at(20));
    c.seen(C, Some(&at(1)), &at(11));
    c.seen(C, Some(&at(2)), &at(14));
    assert_eq!(c.unread(C), Unread { first: Some(at(21)), threads: vec![thread(1, 13, 1, 0)] });
}

/// At most `MAX_THREADS` threads are kept, the one read longest ago leaving with its replies, and a channel says at most
/// `MAX_POSTS` replies, with `more` past them.
#[test]
fn the_threads_and_their_replies_stop_at_their_bounds() {
    let mut c = counter();
    let n = MAX_THREADS as u64;
    for t in 1..=n {
        c.record(&own(t));
        c.record(&rec(Origin::Member, OTHER, 1_000 + t, t));
    }
    // The first thread is read again, so the second is the one read longest ago.
    c.record(&rec(Origin::Member, PERSON, 2_000, 1));
    assert_eq!(replies(&c), MAX_THREADS - 1);
    c.record(&own(3_000));
    assert_eq!(replies(&c), MAX_THREADS - 2);
    c.record(&rec(Origin::Member, OTHER, 3_001, 2));
    assert_eq!(replies(&c), MAX_THREADS - 2, "a thread that left still counts");
    c.record(&rec(Origin::Member, OTHER, 3_001, 1));
    assert_eq!(replies(&c), MAX_THREADS - 1, "the thread read again was dropped");
    for k in 0..MAX_POSTS as u64 {
        c.record(&rec(Origin::Member, OTHER, 4_000 + k, 3_000));
    }
    assert_eq!(c.count(C), Count { replies: MAX_POSTS, more: true, ..Count::default() });
    // A mention keeps a thread within the same bound: however old its first message, the one read longest ago leaves for it.
    let mut c = counter();
    for t in 1..=n + 1 {
        c.record(&ChatRecord { text: "<@U0PERS>".into(), ..rec(Origin::Row, OTHER, 1_000 + t, n + 2 - t) });
        assert_eq!(replies(&c), t.min(n) as usize, "after {t} threads");
    }
    c.record(&rec(Origin::Row, OTHER, 5_000, n + 1));
    assert_eq!(replies(&c), MAX_THREADS, "the first thread mentioned was not the one that left");
    c.record(&rec(Origin::Row, OTHER, 5_000, 1));
    assert_eq!(replies(&c), MAX_THREADS + 1, "the last one was");
}

fn slack(code: &str) -> Result<Option<Ts>, ApiError> {
    Err(ApiError::Slack(code.into()))
}

/// Slack's read marker of a channel is asked for only while the channel has counted posts: at once for one never asked for, then
/// a channel's pace after its last answer, and never two asks of one workspace closer than the workspace's pace.
#[test]
fn a_channel_is_asked_only_while_it_has_a_count_at_its_pace() {
    let (pace, t0) = (AskPace::PRODUCT, Instant::now());
    let mut c = Counter::new(Some(PERSON), [C, "C0BBBB"]);
    assert_eq!(c.next_ask(&pace), None, "no count");
    c.record(&post(10));
    assert_eq!(c.next_ask(&pace), Some((None, C, None)), "never asked: at once");
    c.answered(C, None, &Ok(Some(at(5))), t0);
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.every), C, None)));
    // Another channel's first ask waits for the workspace's pace alone.
    c.record(&ChatRecord { channel: "C0BBBB".into(), ..post(11) });
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.apart), "C0BBBB", None)));
    c.answered("C0BBBB", None, &Ok(Some(at(11))), t0 + pace.apart);
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.every), C, None)), "a channel the marker cleared is asked no more");
    c.seen(C, None, &at(10));
    assert_eq!(c.next_ask(&pace), None);
}

/// Slack's marker of a channel reads the channel's posts up to it and no reply, and never moves a mark back.
#[test]
fn slacks_marker_clears_top_level_posts_and_no_reply() {
    let (mut c, now) = (counter(), Instant::now());
    c.record(&own(1));
    c.record(&rec(Origin::Member, OTHER, 12, 1));
    c.record(&post(10));
    c.record(&post(20));
    assert_eq!(c.answered(C, None, &Ok(Some(at(15))), now).as_deref(), Some("slack"));
    assert_eq!(c.count(C), Count { posts: 1, replies: 1, marks: ChatMarks::Slack, ..Count::default() });
    // The person marks the channel unread in Slack: what was read here stays read.
    assert_eq!(c.answered(C, None, &Ok(Some(at(3))), now), None, "the same answer was said twice");
    c.record(&post(10));
    assert_eq!((posts(&c), replies(&c)), (1, 1));
}

/// `missing_scope` is the login's, so every channel says it; a channel Slack gives no marker for, by its absence or by
/// `channel_not_found`, says so for itself; each is asked again after ten minutes, in one ask. A call that failed another way
/// changes no mark and is asked again at the usual pace. Each answer's code is told once.
#[test]
fn a_channel_without_a_marker_is_asked_again_after_ten_minutes() {
    let (pace, t0) = (AskPace::PRODUCT, Instant::now());
    let two = || {
        let mut c = Counter::new(Some(PERSON), [C, "C0BBBB"]);
        c.record(&post(10));
        c.record(&ChatRecord { channel: "C0BBBB".into(), ..post(11) });
        c
    };
    let mut c = two();
    assert_eq!(c.answered(C, None, &slack("missing_scope"), t0).as_deref(), Some("missing_scope"));
    assert_eq!((c.count(C).marks, c.count("C0BBBB").marks), (ChatMarks::NoScope, ChatMarks::NoScope));
    assert_eq!(c.next_ask(&pace).unwrap().0, Some(t0 + pace.refused), "either channel waits the ten minutes");
    assert_eq!(c.answered("C0BBBB", None, &slack("missing_scope"), t0 + pace.refused), None, "one login, one line");
    assert_eq!(c.next_ask(&pace).unwrap().0, Some(t0 + pace.refused * 2));
    assert_eq!(c.answered(C, None, &Ok(Some(at(5))), t0 + pace.refused * 2).as_deref(), Some("slack"), "the permissions were added");
    for (answer, code) in [(Ok(None), "no_marker"), (slack("channel_not_found"), "channel_not_found")] {
        let mut c = two();
        assert_eq!(c.answered(C, None, &answer, t0).as_deref(), Some(code));
        assert_eq!((c.count(C).marks, c.count("C0BBBB").marks), (ChatMarks::NoMarker, ChatMarks::Unknown), "{code}");
        assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.apart), "C0BBBB", None)), "{code}: the other channel is asked");
        c.seen("C0BBBB", None, &at(11));
        assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.refused), C, None)), "{code}");
    }
    for (answer, code) in [(slack("invalid_auth"), "invalid_auth"), (Err(ApiError::NoPersonToken), "no_person_token")] {
        let mut c = two();
        c.seen("C0BBBB", None, &at(11));
        assert_eq!(c.answered(C, None, &answer, t0).as_deref(), Some(code));
        assert_eq!(c.count(C), Count { posts: 1, ..Count::default() });
        assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.every), C, None)), "{code}");
    }
}

fn reply(ts: u64, thread: u64) -> ChatRecord {
    rec(Origin::Member, OTHER, ts, thread)
}

/// A thread is asked for as a channel is, only while it has counted replies: at once when never asked for, then a place's pace
/// after its last answer, the one that has waited longest first, channel or thread.
#[test]
fn a_thread_is_asked_for_only_while_it_has_counted_replies() {
    let (pace, t0) = (AskPace::PRODUCT, Instant::now());
    let mut c = counter();
    c.record(&own(1));
    c.record(&own(2));
    assert_eq!(c.next_ask(&pace), None, "two threads and no reply");
    c.record(&reply(11, 1));
    assert_eq!(c.next_ask(&pace), Some((None, C, Some(at(1)))), "never asked: at once");
    c.answered(C, Some(&at(1)), &Ok(Some(at(5))), t0);
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.every), C, Some(at(1)))));
    // The other thread, then the channel, each wait for the workspace's pace alone.
    c.record(&reply(12, 2));
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.apart), C, Some(at(2)))));
    c.answered(C, Some(&at(2)), &Ok(Some(at(5))), t0 + pace.apart);
    c.record(&post(13));
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.apart * 2), C, None)));
    c.answered(C, None, &Ok(Some(at(5))), t0 + pace.apart * 2);
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.every), C, Some(at(1)))), "the first asked has waited longest");
    c.seen(C, Some(&at(1)), &at(11));
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.apart + pace.every), C, Some(at(2)))), "a thread read is asked for no more");
}

/// Slack's marker of a thread reads that thread's replies up to it, no other thread's and no post, and never moves a mark back.
#[test]
fn slacks_marker_of_a_thread_clears_its_replies_alone() {
    let (mut c, now) = (counter(), Instant::now());
    c.record(&own(1));
    c.record(&own(2));
    for r in [post(10), reply(11, 1), reply(12, 2), reply(13, 1)] {
        c.record(&r);
    }
    assert_eq!(c.answered(C, Some(&at(1)), &Ok(Some(at(12))), now).as_deref(), Some("slack"));
    assert_eq!(c.count(C), Count { posts: 1, replies: 2, ..Count::default() });
    assert_eq!(c.answered(C, Some(&at(1)), &Ok(Some(at(3))), now), None, "the same answer was said twice");
    c.record(&reply(11, 1));
    assert_eq!(replies(&c), 2, "a mark moved back");
    c.answered(C, Some(&at(1)), &Ok(Some(at(50))), now);
    assert_eq!((posts(&c), replies(&c)), (1, 1), "the post and the other thread's reply stay");
}

/// The threads' ask and the channel's need different permissions: a refusal of one holds back every place of its kind for ten
/// minutes, one counted later too, and none of the other's. The count says the channel's first, and each is told once.
#[test]
fn a_permission_missing_for_threads_holds_back_no_channel_and_the_reverse() {
    let (pace, t0) = (AskPace::PRODUCT, Instant::now());
    let refused = slack("missing_scope");
    let two = || {
        let mut c = counter();
        c.record(&own(1));
        c.record(&own(2));
        c.record(&reply(11, 1));
        c.record(&post(12));
        c
    };
    let mut c = two();
    assert_eq!(c.answered(C, Some(&at(1)), &refused, t0).as_deref(), Some("missing_scope"));
    assert_eq!(c.count(C).marks, ChatMarks::NoThreadScope);
    c.record(&reply(13, 2));
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.apart), C, None)), "the channel is asked, and no thread");
    assert_eq!(c.answered(C, None, &Ok(Some(at(12))), t0 + pace.apart).as_deref(), Some("slack"));
    assert_eq!((posts(&c), c.count(C).marks), (0, ChatMarks::NoThreadScope));
    let again = t0 + pace.refused;
    assert_eq!(c.next_ask(&pace), Some((Some(again), C, Some(at(2)))), "a thread counted later waits as the first does");
    assert_eq!(c.answered(C, Some(&at(2)), &Ok(Some(at(5))), again).as_deref(), Some("slack"), "the permissions were added");
    assert_eq!(c.count(C).marks, ChatMarks::Slack);
    assert_eq!(c.next_ask(&pace), Some((Some(again + pace.apart), C, Some(at(1)))));

    let mut c = two();
    c.answered(C, None, &refused, t0);
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.apart), C, Some(at(1)))), "the thread is asked");
    assert_eq!(c.answered(C, Some(&at(1)), &refused, t0 + pace.apart).as_deref(), Some("missing_scope"));
    assert_eq!(c.count(C).marks, ChatMarks::NoScope, "the channel's is said first");
    assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.refused), C, None)));

    // So is a channel's want of a marker, and the threads' word goes with any other answer of a thread's.
    for (channels, threads, marks) in [(Ok(None), refused.clone(), ChatMarks::NoMarker), (slack("internal_error"), Ok(None), ChatMarks::Unknown)] {
        let mut c = two();
        c.answered(C, Some(&at(1)), &refused, t0);
        c.answered(C, None, &channels, t0);
        c.answered(C, Some(&at(1)), &threads, again);
        assert_eq!(c.count(C).marks, marks, "{channels:?} {threads:?}");
    }
}

/// A login with one permission of a pair is refused for one place and answered for another: each has its turn, though a refusal
/// makes both due at one instant.
#[test]
fn a_place_slack_refuses_keeps_no_other_from_its_turn() {
    let pace = AskPace::PRODUCT;
    let mut c = Counter::new(Some(PERSON), [C, "C0BBBB"]);
    c.record(&post(10));
    c.record(&ChatRecord { channel: "C0BBBB".into(), ..post(11) });
    let (mut now, mut asked) = (Instant::now(), Vec::new());
    while asked.len() < 6 {
        let (due, channel, _) = c.next_ask(&pace).map(|(due, channel, thread)| (due, channel.to_string(), thread)).unwrap();
        now = due.unwrap_or(now);
        c.answered(&channel, None, &if channel == C { slack("missing_scope") } else { Ok(Some(at(5))) }, now);
        asked.push(channel);
    }
    assert_eq!(asked, [C, "C0BBBB", C, "C0BBBB", C, "C0BBBB"]);
}

/// A thread Slack gives no marker of, or has no more, is asked for again after ten minutes, the others at their own pace, and
/// says nothing of the channel.
#[test]
fn a_thread_without_a_marker_is_asked_again_after_ten_minutes() {
    let (pace, t0) = (AskPace::PRODUCT, Instant::now());
    for answer in [Ok(None), slack("thread_not_found")] {
        let mut c = counter();
        for r in [own(1), own(2), reply(11, 1), reply(12, 2)] {
            c.record(&r);
        }
        c.answered(C, Some(&at(1)), &answer, t0);
        assert_eq!(c.count(C).marks, ChatMarks::Unknown, "{answer:?}");
        assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.apart), C, Some(at(2)))), "{answer:?}");
        c.seen(C, Some(&at(2)), &at(12));
        assert_eq!(c.next_ask(&pace), Some((Some(t0 + pace.refused), C, Some(at(1)))), "{answer:?}");
    }
}
