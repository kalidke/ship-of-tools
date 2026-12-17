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
    assert_eq!((c.posts(&hub, "repo__a"), c.posts(&hub, "repo__b"), c.posts(&other, "repo__a")), (3, 12, 5), "a session's count is its own host's");
    assert_eq!(c.posts(&hub, "repo__none"), 0, "a session with no channel has none");
    c.told(&hub, counts(&[("repo__b", "C2", 1)]));
    assert_eq!((c.posts(&hub, "repo__a"), c.posts(&hub, "repo__b")), (0, 1), "a state replaces the last");
    c.gone(&hub);
    assert_eq!((c.posts(&hub, "repo__b"), c.posts(&other, "repo__a")), (0, 5), "a host's link going down drops its counts and no other's");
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
    assert_eq!(c.posts_of_slug(&hub, Some(&rows), "chat", None), 7);
    assert_eq!(c.posts_of_slug(&hub, Some(&rows), "other", None), 0, "a session of no counted channel");
    assert_eq!(c.posts_of_slug(&hub, Some(&rows), "ws-chat-0000", None), 0, "the id is not a slug");
    assert_eq!(c.posts_of_slug(&hub, None, "chat", None), 0, "a host with no listing");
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
    let at = |host: &HostKey, slug: &str| c.posts_of_slug(host, Some(&rows), slug, Some((&hub, &reading)));
    assert_eq!((at(&hub, "chat"), at(&hub, "other"), at(&other, "chat")), (0, 4, 2));
    assert_eq!(c.posts_of_slug(&hub, Some(&rows), "chat", None), 7, "the drawer reading nothing leaves the count");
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

/// The window's one total over the bottom border counts a channel once, however many sessions show it and however many hosts
/// say so, and a full state of 64 channels is the most a host adds.
#[test]
fn a_channel_shared_by_two_sessions_counts_once_in_the_total() {
    let channel = |id: &str, posts: u16, rows: &[&str]| serde_json::json!({ "workspace": "T1", "channel": id, "posts": posts, "rows": rows });
    let state = |channels: Vec<serde_json::Value>| -> ChatCounts { serde_json::from_value(serde_json::json!({ "channels": channels })).unwrap() };
    let mut c = PostCounts::default();
    assert_eq!(c.total(None), 0);
    c.told(&"hub".to_string(), state(vec![channel("C1", 3, &["repo__a", "repo__b"]), channel("C2", 12, &["repo__c"])]));
    assert_eq!(c.total(None), 15, "the shared channel's three are counted once");
    c.told(&"other".to_string(), state(vec![channel("C9", 5, &["repo__d"])]));
    assert_eq!(c.total(None), 20, "a second host's channels add");
    c.gone(&"other".to_string());
    assert_eq!(c.total(None), 15, "a host that is gone adds nothing");
    c.told(&"hub".to_string(), state((0..64).map(|i| channel(&format!("C{i}"), 100, &["repo__a"])).collect()));
    assert_eq!(c.total(None), 6400, "a full state of 64 channels of 100 posts");
}

/// The list's and the border's counts leave out the channel a drawer reads, as the strip's does, and no other.
#[test]
fn the_list_and_the_total_leave_out_the_channel_a_drawer_reads() {
    let hub = "hub".to_string();
    let mut c = PostCounts::default();
    c.told(&hub, counts(&[("ws-chat-0000", "C1", 7), ("ws-other-0000", "C2", 4)]));
    let reading = ChatTarget { row: "chat-session".into(), workspace: "T1".into(), channel: serde_json::from_value(serde_json::json!("C1")).unwrap() };
    let at = Some((&hub, &reading));
    assert_eq!((c.posts_drawn(&hub, "ws-chat-0000", at), c.posts_drawn(&hub, "ws-other-0000", at)), (0, 4));
    assert_eq!((c.total(at), c.total(None)), (4, 11), "the border's total drops the channel read");
}
