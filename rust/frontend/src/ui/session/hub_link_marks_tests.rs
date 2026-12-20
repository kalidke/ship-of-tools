use super::*;
use std::time::{Duration, Instant};

fn down() -> Option<LinkDown> {
    Some(LinkDown { since: 1_766_239_380, tries: 2 })
}

/// A computer whose daemon says its link is down is marked in words a person understands; one that says nothing is not,
/// and the mark goes when the link comes back.
#[test]
fn a_down_link_is_marked_and_the_mark_goes_when_the_link_comes_back() {
    let (far, other) = ("far".to_string(), "other".to_string());
    let mut marks = HubLinkMarks::default();
    marks.connected(&far);
    marks.connected(&other);
    assert_eq!(marks.mark(&far), None, "nothing said yet");
    marks.told(&far, down());
    assert_eq!(
        marks.mark(&far).as_deref(),
        Some("[no link to the hub since 2025-12-20 14:03 UTC: mail from the hub does not reach these sessions]")
    );
    assert_eq!(marks.mark(&other), None, "another computer's silence is its own");
    marks.told(&far, None);
    assert_eq!(marks.mark(&far), None, "the link came back");
}

/// A connection that ends takes the mark with it, and a reconnect begins with nothing said; a word for a computer the
/// window is not connected to is dropped.
#[test]
fn a_mark_lives_with_its_connection() {
    let far = "far".to_string();
    let mut marks = HubLinkMarks::default();
    marks.told(&far, down());
    assert_eq!(marks.mark(&far), None, "no connection, no mark");
    marks.connected(&far);
    marks.told(&far, down());
    marks.disconnected(&far);
    assert_eq!(marks.mark(&far), None);
    marks.connected(&far);
    assert_eq!(marks.mark(&far), None, "a reconnect begins with nothing said");
}

/// Each connected daemon is asked at once and then again at the pace, never before it.
#[test]
fn a_daemon_is_asked_at_once_and_then_at_a_pace() {
    let (far, other) = ("far".to_string(), "other".to_string());
    let mut marks = HubLinkMarks::default();
    let t0 = Instant::now();
    assert!(marks.due(t0).is_empty(), "nothing connected, nothing asked");
    marks.connected(&far);
    assert_eq!(marks.due(t0), vec![far.clone()]);
    assert!(marks.due(t0 + Duration::from_secs(1)).is_empty());
    marks.connected(&other);
    assert_eq!(marks.due(t0 + Duration::from_secs(2)), vec![other.clone()], "a new connection is asked at once");
    assert!(marks.due(t0 + ASK_EVERY - Duration::from_secs(1)).is_empty());
    let mut again = marks.due(t0 + ASK_EVERY + Duration::from_secs(2));
    again.sort();
    assert_eq!(again, vec![far, other]);
}
