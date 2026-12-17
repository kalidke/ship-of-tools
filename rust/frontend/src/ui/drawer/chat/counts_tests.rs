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
