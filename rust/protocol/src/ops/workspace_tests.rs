use super::*;

/// A list entry as a daemon before `active_at` sends it: every field that has no default, and nothing else.
fn previous_entry() -> serde_json::Value {
    serde_json::json!({
        "workspace_id": "ws-proj-1",
        "slug": "proj",
        "label": "proj",
        "project_root": "/projects/proj",
        "session_name": "sot-be-proj",
        "kernel_running": false,
        "is_default": false,
        "agent_status_at": "2026-09-08T09:00:00Z",
    })
}

#[test]
fn a_list_entry_grows_by_its_last_activity_and_stays_additive() {
    // An older daemon's entry decodes, its last activity empty: the window's signal to sort by the status time.
    let old: WorkspaceListEntry = serde_json::from_value(previous_entry()).unwrap();
    let old = serde_json::to_value(old).unwrap();
    assert_eq!(old["active_at"], serde_json::json!(""));
    assert!(old.get("codex_terminal_only").is_none());
    assert_eq!(old["agent_status_at"], serde_json::json!("2026-09-08T09:00:00Z"));
    // A newer daemon's entry, with the field and one this reader does not know, decodes and keeps both times apart.
    let mut newer = previous_entry();
    newer["codex_terminal_only"] = serde_json::json!(true);
    newer["active_at"] = serde_json::json!("2026-09-08T09:05:00Z");
    newer["a_field_of_a_later_daemon"] = serde_json::json!(7);
    newer["mail_waits_for_prompt"] = serde_json::json!(true);
    let entry: WorkspaceListEntry = serde_json::from_value(newer.clone()).unwrap();
    let entry = serde_json::to_value(entry).unwrap();
    assert_eq!(entry["codex_terminal_only"], true);
    assert_eq!(entry["active_at"], serde_json::json!("2026-09-08T09:05:00Z"));
    assert_eq!(entry["agent_status_at"], serde_json::json!("2026-09-08T09:00:00Z"));
    // An older reader, which has no such field, reads the newer entry as before.
    #[derive(serde::Deserialize)]
    struct OlderEntry {
        slug: String,
        agent_status_at: String,
    }
    let older: OlderEntry = serde_json::from_value(newer).unwrap();
    assert_eq!((older.slug.as_str(), older.agent_status_at.as_str()), ("proj", "2026-09-08T09:00:00Z"));
}

/// `not_woken_by_mail` is absent from an entry that is not marked, reads false when absent and survives a round trip.
#[test]
fn a_list_entry_marks_a_session_mail_does_not_wake_only_when_it_is() {
    let entry: WorkspaceListEntry = serde_json::from_value(previous_entry()).unwrap();
    assert!(!entry.not_woken_by_mail, "an entry without the field reads false");
    assert!(serde_json::to_value(&entry).unwrap().get("not_woken_by_mail").is_none(), "false is sent");
    let mut marked = previous_entry();
    marked["not_woken_by_mail"] = serde_json::json!(true);
    let entry: WorkspaceListEntry = serde_json::from_value(marked).unwrap();
    assert!(entry.not_woken_by_mail);
    let again: WorkspaceListEntry = serde_json::from_value(serde_json::to_value(&entry).unwrap()).unwrap();
    assert!(again.not_woken_by_mail, "true is lost in a round trip");
}

#[test]
fn only_an_interrupted_session_sends_a_prompt_warning() {
    let mut entry: WorkspaceListEntry = serde_json::from_value(previous_entry()).unwrap();
    assert!(!entry.mail_waits_for_prompt);
    assert!(serde_json::to_value(&entry).unwrap().get("mail_waits_for_prompt").is_none());
    entry.mail_waits_for_prompt = true;
    let again: WorkspaceListEntry = serde_json::from_value(serde_json::to_value(entry).unwrap()).unwrap();
    assert!(again.mail_waits_for_prompt);
    assert!(!again.not_woken_by_mail);
}

/// The reason of a withheld wake is absent when empty and survives a round trip; an entry from a daemon that predates it reads empty.
#[test]
fn a_withheld_wakes_reason_is_sent_only_when_there_is_one() {
    let mut entry: WorkspaceListEntry = serde_json::from_value(previous_entry()).unwrap();
    assert_eq!(entry.mail_withheld_reason, "");
    assert!(serde_json::to_value(&entry).unwrap().get("mail_withheld_reason").is_none());
    entry.mail_waits_for_prompt = true;
    entry.mail_withheld_reason = "input not empty".into();
    let again: WorkspaceListEntry = serde_json::from_value(serde_json::to_value(entry).unwrap()).unwrap();
    assert_eq!((again.mail_waits_for_prompt, again.mail_withheld_reason.as_str()), (true, "input not empty"));
}

/// `repl_survives` is absent from an entry whose REPL a restart ends, so a daemon that predates it reads the same, and
/// a true survives a round trip.
#[test]
fn a_list_entry_says_its_repl_survives_only_when_it_does() {
    let entry: WorkspaceListEntry = serde_json::from_value(previous_entry()).unwrap();
    assert!(serde_json::to_value(&entry).unwrap().get("repl_survives").is_none(), "false is sent");
    let mut surviving = previous_entry();
    surviving["repl_survives"] = serde_json::json!(true);
    let entry: WorkspaceListEntry = serde_json::from_value(surviving).unwrap();
    assert_eq!(serde_json::to_value(&entry).unwrap()["repl_survives"], true, "true is lost in a round trip");
}
