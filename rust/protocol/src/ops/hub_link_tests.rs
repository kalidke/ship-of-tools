use super::*;

const OLD_ANSWER: &str = r#"{"app_version":"0.7.7","protocol":4,"lane_build":"","host":"h","hosts_toml_hash":"","uptime_s":9}"#;

#[test]
fn a_time_is_told_in_utc_to_the_minute() {
    assert_eq!(utc_words(0), "1970-01-01 00:00 UTC");
    assert_eq!(utc_words(1_766_239_380), "2025-12-20 14:03 UTC");
    assert_eq!(utc_words(1_709_164_800 + 86_399), "2024-02-29 23:59 UTC");
    assert_eq!(utc_words(1_709_251_200), "2024-03-01 00:00 UTC");
}

/// The last release's answer reads as telling nothing, nothing is written when nothing is down, a state round-trips,
/// a reader of the answer before the field parses the grown one, and a value that is not a state reads as none.
#[test]
fn the_version_answer_carries_the_hub_link_and_stays_additive() {
    let mut daemon: DaemonVersion = serde_json::from_str(OLD_ANSWER).expect("an older daemon's answer");
    assert_eq!(daemon.hub_link, None);
    assert_eq!(serde_json::to_value(&daemon).unwrap().get("hub_link"), None, "none is not written");
    daemon.hub_link = Some(HubLink { down: Some(LinkDown { since: 1_766_239_380, tries: 2 }), unlinked: vec![] });
    let json = serde_json::to_value(&daemon).unwrap();
    assert_eq!(json["hub_link"], serde_json::json!({"down": {"since": 1_766_239_380u64, "tries": 2}}));
    let back: DaemonVersion = serde_json::from_value(json).unwrap();
    assert_eq!(back.hub_link, daemon.hub_link);
    // The reader of an answer before the field ignores it.
    #[derive(Deserialize)]
    struct Before {
        app_version: String,
        uptime_s: u64,
    }
    let before: Before = serde_json::from_value(serde_json::to_value(&daemon).unwrap()).unwrap();
    assert_eq!((before.app_version.as_str(), before.uptime_s), ("0.7.7", 9));
    for bad in [serde_json::json!(7), serde_json::json!("down"), serde_json::json!({"down": "yes"}), serde_json::json!({})] {
        let mut v: serde_json::Value = serde_json::from_str(OLD_ANSWER).unwrap();
        v["hub_link"] = bad;
        assert_eq!(serde_json::from_value::<DaemonVersion>(v).expect("never refuses the answer").hub_link, None);
    }
}

#[test]
fn a_list_of_unlinked_computers_is_cut_at_its_bound() {
    let many: Vec<_> = (0..200).map(|i| serde_json::json!({"host": format!("h{i}"), "since": 5})).collect();
    let mut v: serde_json::Value = serde_json::from_str(OLD_ANSWER).unwrap();
    v["hub_link"] = serde_json::json!({ "unlinked": many });
    let link = serde_json::from_value::<DaemonVersion>(v).unwrap().hub_link.unwrap();
    assert_eq!(link.unlinked.len(), MAX_UNLINKED);
    assert!(!link.unlinked[0].daemon_start, "daemon_start defaults to false");
}

#[test]
fn the_words_say_since_when_and_where_the_reason_is() {
    assert_eq!(
        LinkDown { since: 1_766_239_380, tries: 2 }.line(),
        "hub link: down since 2025-12-20 14:03 UTC; 2 tries have failed; mail from the hub does not reach this computer's sessions; the reason is in this computer's daemon log (`sotd log-path` prints where)"
    );
    assert!(LinkDown { since: 1_766_239_380, tries: 1 }.line().contains("1 try has failed"));
    assert!(
        LinkDown { since: 1_766_239_380, tries: 0 }.line().starts_with("hub link: could not be started since 2025-12-20 14:03 UTC; mail from the hub"),
        "a link that could not be started says so, with no tries"
    );
    assert_eq!(LinkDown { since: 1, tries: 3 }.mark(), "[no hub link]");
    assert_eq!(Unlinked { host: "far".into(), since: 1_766_243_040, daemon_start: false }.words(), "no link since 2025-12-20 15:04 UTC");
    assert_eq!(
        Unlinked { host: "far".into(), since: 1_766_239_380, daemon_start: true }.words(),
        "no link since the hub's daemon started, 2025-12-20 14:03 UTC"
    );
}
