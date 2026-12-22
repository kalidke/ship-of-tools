//! Tests of the poll's projection: it changes exactly when what a row shows changes.

use super::*;
use serde_json::json;
use std::path::PathBuf;

fn rows() -> Vec<Arc<Workspace>> {
    let ws = Workspace::from_label("x", PathBuf::from("/p/x"), false, "claude".into(), "x-h".into(), String::new());
    vec![Arc::new(ws)]
}

fn agents(host: &str, state: &str, last_seen: &str) -> Value {
    json!({"x-h": {"host": host, "state": state, "summary": "s", "status_at": "t", "last_seen": last_seen},
           "other": {"host": host, "state": state}})
}

/// A row's state changing, or its entry passing to another host, changes the projection.
#[test]
fn a_state_change_or_a_host_change_changes_it() {
    let rows = rows();
    let before = project(&rows, Some(&agents("hostA", "idle", "1")), "hostA");
    assert_eq!(before[0].1.state, "idle");
    assert_ne!(before, project(&rows, Some(&agents("hostA", "working", "1")), "hostA"));
    assert_ne!(before, project(&rows, Some(&agents("hostB", "idle", "1")), "hostA"), "another host's entry shows nothing here");
}

/// A field the window does not show (`last_seen`, the liveness stamp) and an entry no row binds change nothing.
#[test]
fn an_unshown_field_or_an_unbound_entry_changes_nothing() {
    let rows = rows();
    let before = project(&rows, Some(&agents("hostA", "idle", "1")), "hostA");
    assert_eq!(before, project(&rows, Some(&agents("hostA", "idle", "2")), "hostA"));
    let mut other = agents("hostA", "idle", "1");
    other["other"]["state"] = json!("blocked");
    assert_eq!(before, project(&rows, Some(&other), "hostA"));
}

#[test]
fn a_prompt_warning_alone_refreshes_the_list_within_the_same_stamp_second() {
    let ws = Workspace::from_label("x", PathBuf::from("/p/x"), false, "codex".into(), "x-h".into(), String::new());
    let rows = [Arc::new(ws)];
    let mut entry = agents("here", "idle", "1");
    let before = project(&rows, Some(&entry), "here");
    entry["x-h"]["codex_interrupted"] = json!("session");
    assert_ne!(before, project(&rows, Some(&entry), "here"));
}

/// A row's input time moving is told once, on a tick whose registry read and on one whose registry did not (a computer
/// used only for sessions with no agent has none); nothing is told when nothing moved, and a tick with no registry keeps
/// what the rows last showed for the next comparison.
#[test]
fn a_rows_input_time_alone_publishes_a_change_even_with_no_registry() {
    let rows = rows();
    let shown = |state: &str| Some(project(&rows, Some(&agents("hostA", state, "1")), "hostA"));
    let mut seen = Seen::default();
    assert!(!changed(&mut seen, shown("idle"), given_of(&rows), None), "the first tick has nothing to compare with");
    assert!(!changed(&mut seen, shown("idle"), given_of(&rows), None), "nothing moved");
    rows[0].note_input(100);
    assert!(changed(&mut seen, shown("idle"), given_of(&rows), None), "the row's input time moved");
    assert!(!changed(&mut seen, shown("idle"), given_of(&rows), None), "told once");
    rows[0].note_input(200);
    assert!(changed(&mut seen, None, given_of(&rows), None), "the input time moved on a tick whose registry could not be read");
    assert!(!changed(&mut seen, None, given_of(&rows), None), "an unreadable registry alone is no change");
    assert!(changed(&mut seen, shown("working"), given_of(&rows), None), "a state change is compared with the last tick that read");
    // A daemon that never had a registry.
    let mut seen = Seen::default();
    assert!(!changed(&mut seen, None, given_of(&rows), None));
    rows[0].note_input(300);
    assert!(changed(&mut seen, None, given_of(&rows), None), "typing is told with no registry at all");
    assert!(!changed(&mut seen, None, given_of(&rows), None));
}

#[test]
fn the_wakes_withheld_mark_alone_refreshes_the_list() {
    let rows = rows();
    let entry = agents("here", "idle", "1");
    let before = project(&rows, Some(&entry), "here");
    rows[0].set_mail_withheld(Some("input not empty"));
    let marked = project(&rows, Some(&entry), "here");
    assert_ne!(before, marked);
    rows[0].set_mail_withheld(Some("stop hook running"));
    assert_ne!(marked, project(&rows, Some(&entry), "here"), "a new reason is told too");
    rows[0].set_mail_withheld(None);
    assert_eq!(before, project(&rows, Some(&entry), "here"));
}

/// A job that sets its widget before every tick (a change each 1.5 s) tells its windows at most once in 3 s: only every
/// second tick compares widgets, the first of those taking the baseline, and the ticks between them tell nothing.
#[test]
fn a_widget_set_before_every_tick_is_told_once_in_two_ticks() {
    use sot_protocol::{Widget, WidgetForm};
    let widget_at = |tick: u64| vec![("x".to_string(), Some(Widget { label: "l".into(), at: tick, form: WidgetForm::Progress { value: tick as f64, of: 100.0 } }))];
    let mut seen = Seen::default();
    let told: Vec<u64> = (1..=8)
        .filter(|&tick| changed(&mut seen, None, vec![("x".into(), 0)], compares_widgets(tick).then(|| widget_at(tick))))
        .collect();
    assert_eq!(told, vec![4, 6, 8], "ticks 2, 4, 6 and 8 compare; 2 takes the baseline");
}

/// Mail's filing time moves a row and is told once: the next looks find the same line and say the same time, and a read
/// inbox still holds it. It stands beside the input time, which a report older than the mail does not undo.
#[test]
fn mail_filed_to_a_row_publishes_one_change_and_moves_it_once() {
    let rows = rows();
    let stamp = crate::comm::registry::registry::iso8601_utc_from_secs;
    let created = u64::try_from(rows[0].created).unwrap();
    let mut seen = Seen::default();
    rows[0].note_input(created + 10);
    changed(&mut seen, None, given_of(&rows), None);
    rows[0].note_mail(Some(created + 20));
    assert!(changed(&mut seen, None, given_of(&rows), None), "the mail moved the row");
    assert_eq!(rows[0].active_at(""), stamp(created + 20));
    rows[0].note_mail(Some(created + 20));
    rows[0].note_mail(None);
    rows[0].note_input(created + 15);
    assert!(!changed(&mut seen, None, given_of(&rows), None), "one mail told twice");
    assert_eq!(rows[0].active_at(""), stamp(created + 20));
    // The line was cut back: the look finds the one before it.
    rows[0].note_mail(Some(created + 5));
    assert_eq!(rows[0].active_at(""), stamp(created + 15));
    rows[0].note_input(created + 30);
    assert_eq!(rows[0].active_at(""), stamp(created + 30), "typing after the mail");
}
