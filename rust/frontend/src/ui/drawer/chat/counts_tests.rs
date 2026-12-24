use super::*;

fn counts(rows: &[(&str, &str, u16)]) -> ChatCounts {
    let channels: Vec<_> = rows
        .iter()
        .map(|(row, channel, posts)| serde_json::json!({ "workspace": "T1", "channel": channel, "posts": posts, "rows": [row] }))
        .collect();
    serde_json::from_value(serde_json::json!({ "channels": channels })).unwrap()
}

/// A host's counts are its last state, replaced whole, and go with its link: the strip draws nothing for a session of a host
/// that is not heard from, and the next state of a host that comes back is the whole of what it knows.
#[test]
fn a_hosts_counts_go_with_its_link() {
    let (hub, other) = ("hub".to_string(), "other".to_string());
    let mut c = PostCounts::default();
    c.told(&hub, counts(&[("repo__a", "C1", 3), ("repo__b", "C2", 12)]));
    c.told(&other, counts(&[("repo__a", "C9", 5)]));
    assert_eq!((c.new_posts(&hub, "repo__a").posts, c.new_posts(&hub, "repo__b").posts, c.new_posts(&other, "repo__a").posts), (3, 12, 5), "a session's count is its own host's");
    assert_eq!(c.new_posts(&hub, "repo__none").posts, 0, "a session with no channel has none");
    c.told(&hub, counts(&[("repo__b", "C2", 1)]));
    assert_eq!((c.new_posts(&hub, "repo__a").posts, c.new_posts(&hub, "repo__b").posts), (0, 1), "a state replaces the last");
    c.gone(&hub);
    assert_eq!((c.new_posts(&hub, "repo__b").posts, c.new_posts(&other, "repo__a").posts), (0, 5), "a host's link going down drops its counts and no other's");
    assert_eq!(c.changes(), 3, "each state taken is counted, a drop is not");
}

/// The strip names a session by its slug and the hub by its workspace id: the count is found through the host's listing, and
/// a slug the listing does not hold has none, whatever a session's id happens to spell.
#[test]
fn a_strips_session_is_counted_by_its_workspace_id() {
    let hub = "hub".to_string();
    let mut c = PostCounts::default();
    c.told(&hub, counts(&[("ws-chat-0000", "C1", 7)]));
    let rows = [crate::ui::nav::ws_info("chat", "chat-session"), crate::ui::nav::ws_info("other", "other-session")];
    assert_eq!(c.new_posts_of_slug(&hub, Some(&rows), "chat", None).posts, 7);
    assert_eq!(c.new_posts_of_slug(&hub, Some(&rows), "other", None).posts, 0, "a session of no counted channel");
    assert_eq!(c.new_posts_of_slug(&hub, Some(&rows), "ws-chat-0000", None).posts, 0, "the id is not a slug");
    assert_eq!(c.new_posts_of_slug(&hub, None, "chat", None).posts, 0, "a host with no listing");
}

/// The key goes to the first session after the shown one, in the strip's order, whose channel has a count; at the end of the
/// strip it wraps, and the shown session's own count is the last it tries.
#[test]
fn the_next_session_with_posts_is_found_after_the_shown_one_wrapping_to_it_last() {
    assert_eq!(next_with_posts(&[0, 4, 0, 2], Some(0)), Some(1), "the first counted after the shown");
    assert_eq!(next_with_posts(&[0, 4, 0, 2], Some(1)), Some(3), "a count on the shown one is passed over for a later one");
    assert_eq!(next_with_posts(&[0, 4, 0, 2], Some(3)), Some(1), "it wraps round the end of the strip");
    assert_eq!(next_with_posts(&[0, 4, 0, 0], Some(1)), Some(1), "the shown session's own count is the last tried");
    assert_eq!(next_with_posts(&[0, 4, 0, 2], None), Some(1), "with no session shown it starts at the strip's first");
    assert_eq!(next_with_posts(&[3, 0, 0], None), Some(0));
}

/// With no count in the strip the key names no session, whatever is shown, and an empty strip names none.
#[test]
fn no_count_switches_nothing() {
    for shown in [None, Some(0), Some(2)] {
        assert_eq!(next_with_posts(&[0, 0, 0], shown), None, "{shown:?}");
    }
    assert_eq!(next_with_posts(&[], None), None);
}

/// The window's one total over the bottom border counts a channel once, however many sessions show it, and a full state of
/// 64 channels is the most a host adds; a host's other channels add (the next test: the same channel told by two hosts).
#[test]
fn a_channel_shared_by_two_sessions_counts_once_in_the_total() {
    let channel = |id: &str, posts: u16, rows: &[&str]| serde_json::json!({ "workspace": "T1", "channel": id, "posts": posts, "rows": rows });
    let state = |channels: Vec<serde_json::Value>| -> ChatCounts { serde_json::from_value(serde_json::json!({ "channels": channels })).unwrap() };
    let mut c = PostCounts::default();
    assert_eq!(c.total(None).posts, 0);
    c.told(&"hub".to_string(), state(vec![channel("C1", 3, &["repo__a", "repo__b"]), channel("C2", 12, &["repo__c"])]));
    assert_eq!(c.total(None).posts, 15, "the shared channel's three are counted once");
    c.told(&"other".to_string(), state(vec![channel("C9", 5, &["repo__d"])]));
    assert_eq!(c.total(None).posts, 20, "a second host's channels add");
    c.gone(&"other".to_string());
    assert_eq!(c.total(None).posts, 15, "a host that is gone adds nothing");
    c.told(&"hub".to_string(), state((0..64).map(|i| channel(&format!("C{i}"), 100, &["repo__a"])).collect()));
    assert_eq!(c.total(None).posts, 6400, "a full state of 64 channels of 100 posts");
}

/// Two hubs that tell the same channel of the same workspace give it once, at the larger count; a channel of another workspace
/// with the same id is another channel.
#[test]
fn a_channel_told_by_two_hosts_counts_once_in_the_total() {
    let channel = |workspace: &str, id: &str, posts: u16, mentions: u16, rows: &[&str]| serde_json::json!({ "workspace": workspace, "channel": id, "posts": posts, "mentions": mentions, "rows": rows });
    let state = |channels: Vec<serde_json::Value>| -> ChatCounts { serde_json::from_value(serde_json::json!({ "channels": channels })).unwrap() };
    let (hub, other) = ("hub".to_string(), "other".to_string());
    let mut c = PostCounts::default();
    c.told(&hub, state(vec![channel("T1", "C1", 3, 0, &["repo__a"]), channel("T1", "C2", 4, 1, &["repo__b"])]));
    c.told(&other, state(vec![channel("T1", "C1", 5, 2, &["repo__a"]), channel("T2", "C1", 7, 0, &["repo__c"])]));
    assert_eq!(c.total(None), NewPosts { posts: 5 + 4 + 7, mentions: 2 + 1 }, "C1 of T1 once at its larger count, C1 of T2 apart");
    c.gone(&other);
    assert_eq!(c.total(None), NewPosts { posts: 7, mentions: 1 });
}

/// A channel's mentions are told with its posts, a session finds them as it finds its posts, and the total adds them once
/// per channel as it adds the posts.
#[test]
fn mentions_are_counted_with_the_posts_of_their_channel() {
    let state = |channels: serde_json::Value| -> ChatCounts { serde_json::from_value(serde_json::json!({ "channels": channels })).unwrap() };
    let channel = |id: &str, posts: u16, mentions: u16, rows: &[&str]| serde_json::json!({ "workspace": "T1", "channel": id, "posts": posts, "mentions": mentions, "rows": rows });
    let hub = "hub".to_string();
    let mut c = PostCounts::default();
    c.told(&hub, state(serde_json::json!([channel("C1", 3, 1, &["repo__a", "repo__b"]), channel("C2", 12, 0, &["repo__c"]), channel("C3", 2, 2, &["repo__d"])])));
    assert_eq!(c.new_posts(&hub, "repo__a"), NewPosts { posts: 3, mentions: 1 });
    assert_eq!(c.new_posts(&hub, "repo__b"), NewPosts { posts: 3, mentions: 1 }, "a session of the same channel");
    assert_eq!(c.new_posts(&hub, "repo__c"), NewPosts { posts: 12, mentions: 0 });
    assert_eq!(c.total(None), NewPosts { posts: 17, mentions: 3 }, "each channel once");
    assert_eq!(c.new_posts(&hub, "repo__none"), NewPosts::default());
}

/// Replies add to a channel's posts wherever a count is drawn, and stay where the drawer reads the channel at its newest post:
/// no thread is read there.
#[test]
fn replies_are_drawn_with_the_posts_and_stay_where_only_the_channel_is_read() {
    let hub = "hub".to_string();
    let mut c = PostCounts::default();
    let state = |channel: serde_json::Value| -> ChatCounts { serde_json::from_value(serde_json::json!({ "channels": [channel] })).unwrap() };
    c.told(&hub, state(serde_json::json!({ "workspace": "T1", "channel": "C1", "posts": 7, "mentions": 2, "replies": 3, "reply_mentions": 1, "rows": ["ws-chat-0000"] })));
    let reading = ChatTarget { row: "chat-session".into(), workspace: "T1".into(), channel: serde_json::from_value(serde_json::json!("C1")).unwrap() };
    let at = Some((&hub, &reading));
    assert_eq!((c.new_posts_drawn(&hub, "ws-chat-0000", None), c.total(None)), (NewPosts { posts: 10, mentions: 3 }, NewPosts { posts: 10, mentions: 3 }));
    assert_eq!((c.new_posts_drawn(&hub, "ws-chat-0000", at), c.total(at)), (NewPosts { posts: 3, mentions: 1 }, NewPosts { posts: 3, mentions: 1 }));
    assert_eq!((c.new_posts(&hub, "ws-chat-0000").posts, c.has_replies(&hub, "ws-chat-0000"), c.has_replies(&hub, "ws-none")), (7, true, false));
}

/// The strip draws no count for the channel the drawer reads at its newest, and the count of any other channel, or of the same
/// channel's name on another computer, stays.
#[test]
fn the_channel_a_drawer_reads_is_not_counted_in_the_strip() {
    let (hub, other) = ("hub".to_string(), "other".to_string());
    let mut c = PostCounts::default();
    c.told(&hub, counts(&[("ws-chat-0000", "C1", 7), ("ws-other-0000", "C2", 4)]));
    c.told(&other, counts(&[("ws-chat-0000", "C1", 2)]));
    let rows = [crate::ui::nav::ws_info("chat", "chat-session"), crate::ui::nav::ws_info("other", "other-session")];
    let reading = ChatTarget { row: "chat-session".into(), workspace: "T1".into(), channel: serde_json::from_value(serde_json::json!("C1")).unwrap() };
    let at = |host: &HostKey, slug: &str| c.new_posts_of_slug(host, Some(&rows), slug, Some((&hub, &reading))).posts;
    assert_eq!((at(&hub, "chat"), at(&hub, "other"), at(&other, "chat")), (0, 4, 2));
    assert_eq!(c.new_posts_of_slug(&hub, Some(&rows), "chat", None).posts, 7, "the drawer reading nothing leaves the count");
}

/// The list's and the border's counts leave out the channel a drawer reads, as the strip's does, mentions included, and no other.
#[test]
fn the_list_and_the_total_leave_out_the_channel_a_drawer_reads() {
    let hub = "hub".to_string();
    let mut c = PostCounts::default();
    let state: ChatCounts = serde_json::from_value(serde_json::json!({ "channels": [
        { "workspace": "T1", "channel": "C1", "posts": 7, "mentions": 2, "rows": ["ws-chat-0000"] },
        { "workspace": "T1", "channel": "C2", "posts": 4, "mentions": 1, "rows": ["ws-other-0000"] } ] })).unwrap();
    c.told(&hub, state);
    let reading = ChatTarget { row: "chat-session".into(), workspace: "T1".into(), channel: serde_json::from_value(serde_json::json!("C1")).unwrap() };
    let at = Some((&hub, &reading));
    assert_eq!((c.new_posts_drawn(&hub, "ws-chat-0000", at), c.new_posts_drawn(&hub, "ws-other-0000", at)), (NewPosts::default(), NewPosts { posts: 4, mentions: 1 }));
    assert_eq!((c.total(at), c.total(None)), (NewPosts { posts: 4, mentions: 1 }, NewPosts { posts: 11, mentions: 3 }), "the border's total drops the channel read");
}
