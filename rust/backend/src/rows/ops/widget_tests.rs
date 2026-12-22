//! Tests of `session.widget` and of the store behind it: the widget a session sets is on its own `states` entry and on no
//! other, is never refused for pace or size, and ends with the session.

use super::*;
use crate::rows::work_state::{poll, shown_of, states};
use crate::rows::workspace::{Observation, Phase, SupervisorIdentity};
use crate::rows::Workspace;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

const HOST: &str = "host-a";

/// A row of `rows`' registry whose session runs: the handle it was made with is its comm handle, and the supervisor
/// reports it Ready on run number `run`.
fn ready_row(rows: &Workspaces, handle: &str, run: u128) -> Arc<Workspace> {
    let ws = rows.insert(Workspace::from_label(handle, PathBuf::from("/p").join(handle), false, "claude".into(), handle.into(), String::new()));
    run_of(&ws, Phase::Ready, run);
    ws
}

fn run_of(ws: &Workspace, phase: Phase, run: u128) {
    let observation = Observation::Phase { phase, supervisor: SupervisorIdentity { pid: 7, created: 7 }, run: Some(uuid::Uuid::from_u128(run)) };
    assert!(ws.apply_phase_observation(observation));
}

/// The reply payload of one `session.widget` request.
fn ask(rows: &Workspaces, payload: Value) -> Value {
    let out = handle_session_widget(1, payload, rows).expect("the handler answers");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0.op, op::SESSION_WIDGET);
    out[0].0.payload.clone()
}

fn set(rows: &Workspaces, ws: &Workspace, widget: Value) -> Value {
    ask(rows, json!({"by": {"row": ws.workspace_id}, "set": widget}))
}

fn clear(rows: &Workspaces, ws: &Workspace) -> Value {
    ask(rows, json!({"by": {"row": ws.workspace_id}, "clear": true}))
}

fn ok(reply: &Value) -> bool {
    reply == &json!({"ok": true})
}

/// The `states` entry of `handle`, as the page reads it.
fn entry(rows: &Workspaces, handle: &str) -> Value {
    let agents: serde_json::Map<String, Value> =
        rows.list().iter().map(|ws| (ws.agent_name(), json!({"host": HOST, "state": "working", "summary": ""}))).collect();
    let view = states(&rows.list(), &agents, HOST, &[]);
    serde_json::to_value(view.iter().find(|r| r.handle == handle).expect("its entry")).unwrap()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}

/// The first done test: a session's set is on its own `states` entry, with the daemon's clock at the set, until it clears.
#[test]
fn a_widget_set_by_a_session_is_on_its_states_entry_until_clear() {
    let rows = Workspaces::new();
    let alpha = ready_row(&rows, "alpha", 1);
    assert!(entry(&rows, "alpha").get("widget").is_none(), "no widget before a set");

    let (before, reply) = (now(), set(&rows, &alpha, json!({"form": "progress", "label": "epoch", "value": 3, "of": 10})));
    assert!(ok(&reply), "{reply}");
    let shown = entry(&rows, "alpha")["widget"].clone();
    let at = shown["at"].as_u64().expect("the daemon's second");
    assert!((before..=now()).contains(&at), "at is the daemon's clock at the set: {at}");
    assert_eq!(shown, json!({"form": "progress", "label": "epoch", "at": at, "value": 3.0, "of": 10.0}));
    // The list entry reads the same function.
    assert_eq!(crate::rows::work_state::widget_of(Some(&alpha)).map(|w| w.at), Some(at));

    // The caller's own time is not taken.
    let reply = set(&rows, &alpha, json!({"form": "value", "label": "loss", "text": "0.41", "unit": "nm", "at": 5}));
    assert!(ok(&reply), "{reply}");
    let shown = entry(&rows, "alpha")["widget"].clone();
    assert_eq!(shown["form"], "value");
    assert!(shown["at"].as_u64().unwrap() >= before, "{shown}");

    assert!(ok(&clear(&rows, &alpha)));
    assert!(entry(&rows, "alpha").get("widget").is_none(), "gone at the clear");
    assert!(ok(&clear(&rows, &alpha)), "a clear with none is no refusal");
}

/// The second done test: a request names only the row the asker runs in, so whatever else it says, another session's entry
/// stays without a widget; and a request that names no row sets nothing at all.
#[test]
fn a_session_cannot_set_another_sessions_widget() {
    let rows = Workspaces::new();
    let (alpha, beta) = (ready_row(&rows, "alpha", 1), ready_row(&rows, "beta", 2));
    let reply = ask(&rows, json!({
        "by": {"row": alpha.workspace_id, "handle": "beta", "slug": beta.slug, "workspace_id": beta.workspace_id},
        "set": {"form": "value", "label": "mine", "text": "x", "handle": "beta", "workspace_id": beta.workspace_id, "row": beta.workspace_id},
        "handle": "beta", "session": beta.workspace_id, "for": "beta", "workspace_id": beta.workspace_id,
    }));
    assert!(ok(&reply), "{reply}");
    assert_eq!(entry(&rows, "alpha")["widget"]["label"], "mine");
    assert!(entry(&rows, "beta").get("widget").is_none(), "no member of the request moved it to another session");
    // A request with no `by` has no session to set: refused, and nothing is set anywhere.
    for payload in [json!({"set": {"form": "value", "label": "x", "text": "y"}}), json!({"clear": true})] {
        assert_eq!(ask(&rows, payload)["code"], "bad_request");
    }
    // A clear by one session leaves the other's.
    assert!(ok(&set(&rows, &beta, json!({"form": "value", "label": "theirs", "text": "y"}))));
    assert!(ok(&clear(&rows, &alpha)));
    assert!(entry(&rows, "alpha").get("widget").is_none());
    assert_eq!(entry(&rows, "beta")["widget"]["label"], "theirs");
}

/// Rule 2: a thousand sets in a row are none refused, whatever their length, and the last is the one kept. Seconds on one
/// thread.
#[test]
fn a_thousand_sets_in_a_row_are_none_refused_and_the_last_is_kept() {
    let rows = Workspaces::new();
    let alpha = ready_row(&rows, "alpha", 1);
    let started = std::time::Instant::now();
    let long = "x".repeat(5000);
    for i in 0..1000u32 {
        let widget = match i % 3 {
            0 => json!({"form": "value", "label": long, "text": long, "unit": long}),
            1 => json!({"form": "progress", "label": long, "value": i, "of": 1000}),
            _ => json!({"form": "series", "label": "loss", "points": (0..300).collect::<Vec<u32>>()}),
        };
        let reply = set(&rows, &alpha, widget);
        assert!(ok(&reply), "set {i}: {reply}");
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "a thousand sets took {:?}", started.elapsed());
    let last = set(&rows, &alpha, json!({"form": "progress", "label": "last", "value": 1000, "of": 1000}));
    assert!(ok(&last));
    assert_eq!(entry(&rows, "alpha")["widget"]["label"], "last");
    // The bounds cut and never refuse.
    assert!(ok(&set(&rows, &alpha, json!({"form": "value", "label": long, "text": long, "unit": long}))));
    let shown = entry(&rows, "alpha")["widget"].clone();
    assert_eq!(shown["label"].as_str().unwrap().len(), sot_protocol::MAX_WIDGET_LABEL);
    assert_eq!(shown["text"].as_str().unwrap().len(), sot_protocol::MAX_WIDGET_TEXT);
    assert_eq!(shown["unit"].as_str().unwrap().len(), sot_protocol::MAX_WIDGET_UNIT);
}

/// Rule 4: a series adds to the one the session has under the same label and unit, keeping its last 120 points; another
/// label, another unit, another form, or a clear starts a new one; a value or a progress replaces.
#[test]
fn a_series_grows_to_its_last_120_and_starts_over_when_label_unit_form_or_clear_changes() {
    let rows = Workspaces::new();
    let alpha = ready_row(&rows, "alpha", 1);
    let points = |rows: &Workspaces| -> Vec<f64> {
        entry(rows, "alpha")["widget"]["points"].as_array().expect("a series").iter().map(|p| p.as_f64().unwrap()).collect()
    };
    let series = |label: &str, unit: Option<&str>, points: &[f64]| {
        let mut w = json!({"form": "series", "label": label, "points": points});
        if let Some(unit) = unit {
            w["unit"] = json!(unit);
        }
        w
    };
    assert!(ok(&set(&rows, &alpha, series("loss", Some("nm"), &[1.0, 2.0]))));
    assert!(ok(&set(&rows, &alpha, series("loss", Some("nm"), &[3.0]))));
    assert_eq!(points(&rows), [1.0, 2.0, 3.0], "the same label and unit grow");
    assert!(ok(&set(&rows, &alpha, series("loss", Some("um"), &[9.0]))));
    assert_eq!(points(&rows), [9.0], "another unit starts a new one");
    assert!(ok(&set(&rows, &alpha, series("loss", None, &[8.0]))));
    assert_eq!(points(&rows), [8.0], "no unit is another unit");
    assert!(ok(&set(&rows, &alpha, series("rate", None, &[7.0]))));
    assert_eq!(points(&rows), [7.0], "another label starts a new one");
    assert!(ok(&set(&rows, &alpha, series("rate", None, &[6.0]))));
    assert_eq!(points(&rows), [7.0, 6.0]);
    assert!(ok(&set(&rows, &alpha, json!({"form": "value", "label": "rate", "text": "ok"}))));
    assert!(ok(&set(&rows, &alpha, series("rate", None, &[5.0]))));
    assert_eq!(points(&rows), [5.0], "another form between starts a new one");
    assert!(ok(&clear(&rows, &alpha)));
    assert!(ok(&set(&rows, &alpha, series("rate", None, &[4.0]))));
    assert_eq!(points(&rows), [4.0], "a clear starts a new one");
    // Past the bound the last 120 stay, in order, whether they came at once or a few at a time.
    for chunk in (0..400).collect::<Vec<u32>>().chunks(7) {
        let chunk: Vec<f64> = chunk.iter().map(|n| f64::from(*n)).collect();
        assert!(ok(&set(&rows, &alpha, series("rate", None, &chunk))));
    }
    let kept = points(&rows);
    assert_eq!(kept.len(), sot_protocol::MAX_WIDGET_POINTS);
    assert_eq!(kept, (280..400).map(f64::from).collect::<Vec<_>>());
}

/// Rule 3: the widget is gone when the session ends or its agent runs again (a new run never inherits it), at the row's
/// removal, and a set with no session running is refused where nothing could keep it.
#[test]
fn a_widget_is_gone_after_the_session_ends_or_runs_again_and_at_the_rows_removal() {
    let rows = Workspaces::new();
    let alpha = ready_row(&rows, "alpha", 1);
    assert!(ok(&set(&rows, &alpha, json!({"form": "value", "label": "l", "text": "t"}))));
    for not_ready in [Phase::Unreachable, Phase::Ending] {
        run_of(&alpha, not_ready, 1);
        assert!(entry(&rows, "alpha").get("widget").is_none(), "{not_ready:?}");
        assert_eq!(set(&rows, &alpha, json!({"form": "value", "label": "l", "text": "t"}))["code"], "not_running", "{not_ready:?}");
        run_of(&alpha, Phase::Ready, 1);
    }
    assert!(ok(&set(&rows, &alpha, json!({"form": "value", "label": "old", "text": "t"}))));
    run_of(&alpha, Phase::EndedNoRespawn, 1);
    assert!(entry(&rows, "alpha").get("widget").is_none(), "the session ended");
    // The agent runs again, as a newer run: the earlier session's widget is not the new session's.
    run_of(&alpha, Phase::Ready, 2);
    assert!(entry(&rows, "alpha").get("widget").is_none(), "a new run holds none");
    assert!(ok(&set(&rows, &alpha, json!({"form": "series", "label": "s", "points": [1]}))));
    run_of(&alpha, Phase::Ready, 3);
    assert!(ok(&set(&rows, &alpha, json!({"form": "series", "label": "s", "points": [2]}))));
    assert_eq!(entry(&rows, "alpha")["widget"]["points"], json!([2.0]), "a series does not carry over a run");
    // A row that is removed holds none, and its id answers no set.
    let id = alpha.workspace_id.clone();
    rows.remove_by_id(&id);
    assert_eq!(ask(&rows, json!({"by": {"row": id}, "clear": true}))["code"], "unknown_workspace");
    // A row no session runs in is refused, and a row of no such name too.
    let idle = rows.insert(Workspace::from_label("idle", PathBuf::from("/p/idle"), false, "claude".into(), "idle".into(), String::new()));
    assert_eq!(set(&rows, &idle, json!({"form": "value", "label": "l", "text": "t"}))["code"], "not_running");
    assert_eq!(ask(&rows, json!({"by": {"row": ""}, "clear": true}))["code"], "unknown_workspace", "an empty name is no row, never the default");
}

/// A name no row holds is refused in plain words, naming it as the caller wrote it (a job meets this line after its row was
/// removed and made again).
#[test]
fn a_set_for_a_row_that_is_not_there_names_it_plainly() {
    let rows = Workspaces::new();
    let reply = ask(&rows, json!({"by": {"row": "ws-nope"}, "set": {"form": "value", "label": "l", "text": "t"}}));
    assert_eq!(reply, json!({"error": "unknown workspace: ws-nope", "code": "unknown_workspace"}));
}

/// What the handler refuses by its form: neither or both of `set` and `clear`, and a form it does not know.
#[test]
fn a_request_that_is_not_exactly_a_set_or_a_clear_is_refused() {
    let rows = Workspaces::new();
    let alpha = ready_row(&rows, "alpha", 1);
    let by = json!({"row": alpha.workspace_id});
    let widget = json!({"form": "value", "label": "l", "text": "t"});
    for payload in [
        json!({"by": by}),
        json!({"by": by, "set": widget, "clear": true}),
        json!({"by": by, "set": {"form": "picture", "label": "l"}}),
        json!({"by": by, "set": {"form": "value", "label": "l"}}),
        json!({"by": by, "clear": "yes"}),
    ] {
        let reply = ask(&rows, payload.clone());
        assert_eq!(reply["code"], "bad_request", "{payload}: {reply}");
    }
    assert!(entry(&rows, "alpha").get("widget").is_none());
}

/// Rule 6: a set or a clear changes nothing the window shows or sorts by: not the row's work-state or what `shown_of` says
/// of it, not its input time (the recent order), not its phase, and no poll comparison but the widget's own.
#[test]
fn a_set_changes_no_work_state_and_no_recent_order() {
    let rows = Workspaces::new();
    let alpha = ready_row(&rows, "alpha", 1);
    alpha.note_input(100);
    let agents = json!({"alpha": {"host": HOST, "state": "idle", "summary": "s", "status_at": "t", "last_seen": "1"}});
    let all = rows.list();
    let read = || (poll::project(&all, Some(&agents), HOST), poll::given_of(&all), shown_of(&alpha, &all, Some(&agents), HOST), alpha.phase(), alpha.input_at());
    let before = read();
    assert!(ok(&set(&rows, &alpha, json!({"form": "progress", "label": "l", "value": 1, "of": 2}))));
    assert_eq!(read(), before, "a set");
    assert!(ok(&set(&rows, &alpha, json!({"form": "series", "label": "l", "points": [1, 2, 3]}))));
    assert_eq!(read(), before, "a series");
    assert!(ok(&clear(&rows, &alpha)));
    assert_eq!(read(), before, "a clear");
    // The poll's other three comparisons do not tell it either; its widget comparison, on its own ticks, does.
    let mut seen = poll::Seen::default();
    let (shown, typed) = (|| Some(poll::project(&all, Some(&agents), HOST)), || poll::given_of(&all));
    assert!(!poll::changed(&mut seen, shown(), typed(), Some(poll::widgets_of(&all))));
    assert!(ok(&set(&rows, &alpha, json!({"form": "value", "label": "l", "text": "t"}))));
    assert!(!poll::changed(&mut seen, shown(), typed(), None), "a tick that does not compare widgets tells nothing of one");
    assert!(poll::changed(&mut seen, shown(), typed(), Some(poll::widgets_of(&all))), "the next that does tells it once");
    assert!(!poll::changed(&mut seen, shown(), typed(), Some(poll::widgets_of(&all))));
    assert!(ok(&set(&rows, &alpha, json!({"form": "value", "label": "l", "text": "u"}))));
    assert!(poll::changed(&mut seen, shown(), typed(), Some(poll::widgets_of(&all))), "a new set is told");
    assert!(ok(&clear(&rows, &alpha)));
    assert!(poll::changed(&mut seen, shown(), typed(), Some(poll::widgets_of(&all))), "a clear is told");
}
