use super::*;
use serde_json::json;

fn declared(extra: serde_json::Value) -> serde_json::Value {
    let mut base = json!({"handle": "agent@host-a", "state": "working", "summary": "", "status_at": "2026-12-21T00:00:00Z"});
    base.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    base
}

fn atlas() -> ProjectRef {
    ProjectRef { workspace: "ws-1".into(), node: "Atlas".into() }
}

/// Rule 3: both fields are defaulted and left out when none, so an older peer's declaration (no such keys) is read and
/// one with both round-trips, in the shape another repository's page reads.
#[test]
fn a_declared_session_with_neither_field_reads_as_none_and_one_with_both_round_trips() {
    let older: DeclaredSession = serde_json::from_value(declared(json!({}))).expect("an older peer's declaration reads");
    assert_eq!((older.project.clone(), older.widget.clone()), (None, None));
    let wire = serde_json::to_value(&older).unwrap();
    assert!(wire.get("project").is_none() && wire.get("widget").is_none(), "neither key is written when none: {wire}");

    let both = DeclaredSession {
        project: Some(atlas()),
        widget: Some(Widget {
            label: "epoch".into(),
            at: 1_767_225_600,
            form: WidgetForm::Progress { value: 3.0, of: 10.0 },
        }),
        ..older
    };
    let wire = serde_json::to_value(&both).unwrap();
    assert_eq!(wire["project"], json!({"workspace": "ws-1", "node": "Atlas"}));
    assert_eq!(wire["widget"], json!({"form": "progress", "label": "epoch", "at": 1_767_225_600u64, "value": 3.0, "of": 10.0}));
    let back: DeclaredSession = serde_json::from_value(wire).unwrap();
    assert_eq!(back, both);

    // Each form's JSON, as a reader sees it.
    for (form, json) in [
        (WidgetForm::Value { text: "ok".into(), unit: Some("GB".into()) }, json!({"form": "value", "text": "ok", "unit": "GB"})),
        (WidgetForm::Value { text: "ok".into(), unit: None }, json!({"form": "value", "text": "ok"})),
        (WidgetForm::Series { points: vec![1.0, 2.5], unit: None }, json!({"form": "series", "points": [1.0, 2.5]})),
    ] {
        let widget = Widget { label: "l".into(), at: 7, form };
        let mut want = json!({"label": "l", "at": 7});
        want.as_object_mut().unwrap().extend(json.as_object().unwrap().clone());
        assert_eq!(serde_json::to_value(&widget).unwrap(), want);
        assert_eq!(serde_json::from_value::<Widget>(want).unwrap(), widget);
    }
    // A key this build does not know is ignored.
    let newer: DeclaredSession = serde_json::from_value(declared(json!({"hue": "x"}))).unwrap();
    assert_eq!(newer.project, None);
}

/// Rule 2: a widget past a bound is cut on a character boundary and never refused, for each form.
#[test]
fn a_widget_past_each_bound_is_cut_and_not_refused() {
    // Two-byte characters: a cut by bytes would split one, or keep half as many characters.
    let wide = |n: usize| "é".repeat(n);
    let cases = [
        (
            WidgetForm::Value { text: wide(MAX_WIDGET_TEXT + 5), unit: Some(wide(MAX_WIDGET_UNIT + 5)) },
            WidgetForm::Value { text: wide(MAX_WIDGET_TEXT), unit: Some(wide(MAX_WIDGET_UNIT)) },
        ),
        (
            WidgetForm::Series { points: (0..MAX_WIDGET_POINTS + 30).map(|i| i as f64).collect(), unit: Some(wide(MAX_WIDGET_UNIT + 1)) },
            WidgetForm::Series { points: (30..MAX_WIDGET_POINTS + 30).map(|i| i as f64).collect(), unit: Some(wide(MAX_WIDGET_UNIT)) },
        ),
        (WidgetForm::Progress { value: 1.0, of: 2.0 }, WidgetForm::Progress { value: 1.0, of: 2.0 }),
    ];
    for (form, want) in cases {
        let big = Widget { label: wide(MAX_WIDGET_LABEL + 9), at: 5, form };
        let cut = big.clone().bounded().expect("a cut is not a refusal");
        assert_eq!(cut, Widget { label: wide(MAX_WIDGET_LABEL), at: 5, form: want });
        // A reader of a peer's oversized widget cuts it the same way, and does not drop the session.
        let session: DeclaredSession =
            serde_json::from_value(declared(json!({"widget": serde_json::to_value(&big).unwrap()}))).unwrap();
        assert_eq!(session.widget, Some(cut));
    }
    let exact = Widget { label: wide(MAX_WIDGET_LABEL), at: 1, form: WidgetForm::Value { text: wide(MAX_WIDGET_TEXT), unit: None } };
    assert_eq!(exact.clone().bounded(), Some(exact), "a widget at its bounds is kept whole");
}

/// Rule 2: a number JSON cannot carry never reaches the wire.
#[test]
fn a_number_json_cannot_carry_never_reaches_the_wire() {
    let series = Widget {
        label: "l".into(),
        at: 1,
        form: WidgetForm::Series { points: vec![1.0, f64::NAN, 2.0, f64::INFINITY, f64::NEG_INFINITY, 3.0], unit: None },
    };
    let WidgetForm::Series { points, .. } = series.bounded().unwrap().form else { panic!("still a series") };
    assert_eq!(points, [1.0, 2.0, 3.0], "a point that is not finite is dropped");
    for (value, of) in [(f64::NAN, 1.0), (1.0, f64::INFINITY)] {
        let progress = Widget { label: "l".into(), at: 1, form: WidgetForm::Progress { value, of } };
        assert_eq!(progress.bounded(), None, "a progress with such a number is no widget");
    }
}

/// Rule 2: a form this build does not know reads as no widget, and the sessions beside it are read as before.
#[test]
fn a_widget_form_this_build_does_not_know_reads_as_no_widget_and_its_neighbors_are_read() {
    let answer = json!({"sessions": [
        declared(json!({"handle": "a@host-a", "widget": {"form": "picture", "label": "l", "at": 1, "src": "x.png"}})),
        declared(json!({"handle": "b@host-a", "project": {"workspace": "ws-1", "node": "Atlas"},
                        "widget": {"form": "value", "label": "l", "at": 1, "text": "ok"}})),
        declared(json!({"handle": "c@host-a", "widget": {"form": "progress", "label": "l", "at": 1}})),
        declared(json!({"handle": "d@host-a", "widget": null})),
    ]});
    let req: FeSessionsReq = serde_json::from_value(answer.clone()).expect("an unknown form never fails the read");
    let by = |h: &str| req.sessions.iter().find(|s| s.handle == h).unwrap();
    assert_eq!(req.sessions.len(), 4);
    assert_eq!(by("a@host-a").widget, None, "an unknown form is no widget");
    assert_eq!(by("c@host-a").widget, None, "a widget that lacks a member is no widget");
    assert_eq!(by("d@host-a").widget, None);
    assert_eq!(by("b@host-a").project, Some(atlas()));
    assert!(matches!(by("b@host-a").widget, Some(Widget { form: WidgetForm::Value { .. }, .. })));

    // The same inside a client's declared list, the record that reaches the hub.
    let version: ClientVersion = serde_json::from_value(json!({
        "client_id": "c1", "app_version": "0.7.7", "protocol": 4, "role": "fe", "sessions": answer["sessions"],
    }))
    .expect("the record that holds an unknown form still reads");
    assert_eq!(version.sessions.unwrap().len(), 4);
}

fn list_entry(extra: serde_json::Value) -> serde_json::Value {
    let mut base = json!({
        "workspace_id": "ws-1", "slug": "atlas", "label": "atlas", "project_root": "/projects/atlas",
        "session_name": "sot-be-atlas", "kernel_running": false, "is_default": false,
    });
    base.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    base
}

/// A `workspace.list` entry carries the session's project and widget as a declared session does: an older daemon's entry
/// (no such keys) reads as none, a widget this build cannot read is none and does not fail the list, and neither key is
/// written when none.
#[test]
fn a_list_entry_with_neither_field_reads_as_none_and_one_with_both_round_trips() {
    let older: WorkspaceListEntry = serde_json::from_value(list_entry(json!({}))).expect("an older daemon's entry reads");
    assert_eq!((older.project.clone(), older.widget.clone()), (None, None));
    let wire = serde_json::to_value(&older).unwrap();
    assert!(wire.get("project").is_none() && wire.get("widget").is_none(), "neither key is written when none: {wire}");

    let both = WorkspaceListEntry {
        project: Some(atlas()),
        widget: Some(Widget { label: "loss".into(), at: 9, form: WidgetForm::Value { text: "0.4".into(), unit: None } }),
        ..older
    };
    let wire = serde_json::to_value(&both).unwrap();
    assert_eq!(wire["project"], json!({"workspace": "ws-1", "node": "Atlas"}));
    assert_eq!(wire["widget"], json!({"form": "value", "label": "loss", "at": 9, "text": "0.4"}));
    assert_eq!(serde_json::from_value::<WorkspaceListEntry>(wire).unwrap().widget, both.widget);

    let res: WorkspaceListRes = serde_json::from_value(json!({"workspaces": [
        list_entry(json!({"widget": {"form": "picture", "label": "l", "at": 1}})),
        list_entry(json!({"slug": "beside", "widget": {"form": "value", "label": "l", "at": 1, "text": "x"}})),
    ], "pluto_server_up": false}))
    .expect("an unknown form never fails the listing");
    assert_eq!(res.workspaces[0].widget, None);
    assert!(res.workspaces[1].widget.is_some());
}

/// Rule 1 by the request's form: a `session.widget` request names only the row the asker runs in. A member that would name
/// another session, or a time, is no member of it, so it is read as nothing; the widget's time is the daemon's.
#[test]
fn a_widget_request_names_only_the_askers_row_and_carries_no_time() {
    assert!(op::ALL.contains(&op::SESSION_WIDGET));
    let req: SessionWidgetReq = serde_json::from_value(json!({
        "by": {"row": "ws-a", "handle": "other@host-a", "slug": "other"},
        "set": {"form": "progress", "label": "epoch", "value": 3, "of": 10, "at": 5, "handle": "other@host-a", "workspace_id": "ws-b"},
        "handle": "other@host-a", "session": "ws-b", "for": "ws-b",
    }))
    .expect("members that name no one's session are read as nothing");
    assert_eq!(req.by, WidgetBy { row: "ws-a".into() });
    let set = req.set.expect("a set");
    assert_eq!(set.label, "epoch");
    assert_eq!(set.at(99).unwrap().at, 99, "the time is the daemon's, whatever the request said");
    assert!(!req.clear);
    // The request's own JSON holds the asker's row and the set or the clear, nothing else.
    let clear = SessionWidgetReq { by: WidgetBy { row: "ws-a".into() }, set: None, clear: true };
    assert_eq!(serde_json::to_value(&clear).unwrap(), json!({"by": {"row": "ws-a"}, "clear": true}));
    let set = SessionWidgetReq {
        by: WidgetBy { row: "ws-a".into() },
        set: Some(WidgetSet { label: "loss".into(), form: WidgetForm::Series { points: vec![1.0, 2.0], unit: Some("nm".into()) } }),
        clear: false,
    };
    assert_eq!(
        serde_json::to_value(&set).unwrap(),
        json!({"by": {"row": "ws-a"}, "set": {"label": "loss", "form": "series", "points": [1.0, 2.0], "unit": "nm"}})
    );
    // No `by` is no request: nothing is set for a session that names no row.
    assert!(serde_json::from_value::<SessionWidgetReq>(json!({"clear": true})).is_err());
    // A form this build does not know is not a set.
    assert!(serde_json::from_value::<SessionWidgetReq>(json!({"by": {"row": "r"}, "set": {"form": "picture", "label": "l"}})).is_err());
}

/// Rule 2 for the project: one this build cannot read (a text, a member missing or of the wrong type, a shape a later build
/// gives it, `null`) reads as no project in a declared session, in a client's declared list and in a `workspace.list`
/// entry, and the entries beside it are read as before.
#[test]
fn a_project_this_build_cannot_read_reads_as_none_and_its_neighbors_are_read() {
    let bad = [json!("Atlas"), json!({"workspace": "ws-1"}), json!({"workspace": 3, "node": "Atlas"}), json!({"workspace": ["ws-1"], "node": {"id": "Atlas"}}), json!(null)];
    for project in bad {
        let answer = json!({"sessions": [
            declared(json!({"handle": "a@host-a", "project": project})),
            declared(json!({"handle": "b@host-a", "project": {"workspace": "ws-1", "node": "Atlas"}})),
        ]});
        let req: FeSessionsReq = serde_json::from_value(answer.clone()).unwrap_or_else(|e| panic!("{project}: never fails the read: {e}"));
        assert_eq!((req.sessions[0].project.clone(), req.sessions[1].project.clone()), (None, Some(atlas())), "{project}");
        let version: ClientVersion = serde_json::from_value(json!({
            "client_id": "c1", "app_version": "0.7.7", "protocol": 4, "role": "fe", "sessions": answer["sessions"],
        }))
        .unwrap_or_else(|e| panic!("{project}: the record that holds it still reads: {e}"));
        assert_eq!(version.sessions.unwrap().len(), 2);
        let res: WorkspaceListRes = serde_json::from_value(json!({"workspaces": [
            list_entry(json!({"project": project})),
            list_entry(json!({"slug": "beside", "project": {"workspace": "ws-1", "node": "Atlas"}})),
        ], "pluto_server_up": false}))
        .unwrap_or_else(|e| panic!("{project}: never fails the listing: {e}"));
        assert_eq!((res.workspaces[0].project.clone(), res.workspaces[1].project.clone()), (None, Some(atlas())), "{project}");
    }
}

/// A project names its shared workspace and its node, each non-empty and at most `MAX_PROJECT_ID` characters; the
/// words of a refusal are the daemon's `bad_project` error. A character is counted, not a byte.
#[test]
fn a_project_with_an_empty_or_overlong_id_is_refused_in_words() {
    assert_eq!(atlas().refusal(), None);
    let at_bound = ProjectRef { workspace: "w".repeat(MAX_PROJECT_ID), node: "\u{e9}".repeat(MAX_PROJECT_ID) };
    assert_eq!(at_bound.refusal(), None, "ids at the bound pass, by characters");
    for bad in [
        ProjectRef { workspace: String::new(), node: "n".into() },
        ProjectRef { workspace: "w".into(), node: String::new() },
        ProjectRef { workspace: "w".repeat(MAX_PROJECT_ID + 1), node: "n".into() },
        ProjectRef { workspace: "w".into(), node: "n".repeat(MAX_PROJECT_ID + 1) },
    ] {
        let words = bad.refusal().expect("refused");
        assert!(words.contains("project"), "{words}");
    }
}

/// `workspace.place` and `workspace.create` carry a project as a defaulted field: absent or null is none, and none is not
/// written, so an older peer's request reads and a daemon that predates the field is sent nothing it would drop.
#[test]
fn place_and_create_requests_carry_the_project_defaulted() {
    let place: WorkspacePlaceReq = serde_json::from_value(json!({"workspace_id": "ws-a"})).unwrap();
    assert_eq!(place.project, None);
    let cleared: WorkspacePlaceReq = serde_json::from_value(json!({"workspace_id": "ws-a", "project": null})).unwrap();
    assert_eq!(cleared.project, None);
    assert_eq!(serde_json::to_value(&place).unwrap(), json!({"workspace_id": "ws-a"}));
    let set = WorkspacePlaceReq { workspace_id: "ws-a".into(), project: Some(atlas()) };
    assert_eq!(serde_json::to_value(&set).unwrap(), json!({"workspace_id": "ws-a", "project": {"workspace": "ws-1", "node": "Atlas"}}));
    let res = WorkspacePlaceRes { workspace_id: "ws-a".into(), slug: "a".into(), project: None };
    assert_eq!(serde_json::to_value(&res).unwrap(), json!({"workspace_id": "ws-a", "slug": "a"}));

    let old: WorkspaceCreateReq = serde_json::from_value(json!({"label": "l", "project_root": "/p"})).unwrap();
    assert_eq!(old.project, None);
    assert!(serde_json::to_value(&old).unwrap().get("project").is_none());
    let with: WorkspaceCreateReq = serde_json::from_value(json!({"label": "l", "project_root": "/p", "project": {"workspace": "ws-1", "node": "Atlas"}})).unwrap();
    assert_eq!(with.project, Some(atlas()));
}

/// A project's chat is asked for by two more defaulted fields of `workspace.create` and told by two more of its answers:
/// `project_chat` defaults to true and is written only when false, `project_name` is written only when set, `existed`
/// and a list entry's `project_chat` only when true. An older peer's JSON reads with the defaults.
#[test]
fn the_chat_fields_default_and_are_written_only_when_they_differ() {
    let older: WorkspaceCreateReq = serde_json::from_value(json!({"label": "l", "project_root": ""})).unwrap();
    assert!(older.project_chat && older.project_name.is_empty(), "absent reads as a chat, with no name");
    let wire = serde_json::to_value(&older).unwrap();
    assert!(wire.get("project_chat").is_none() && wire.get("project_name").is_none(), "{wire}");
    let plain = WorkspaceCreateReq { project_chat: false, project_name: "Atlas".into(), ..older };
    let wire = serde_json::to_value(&plain).unwrap();
    assert_eq!((wire["project_chat"].clone(), wire["project_name"].clone()), (json!(false), json!("Atlas")));
    let back: WorkspaceCreateReq = serde_json::from_value(wire).unwrap();
    assert!(!back.project_chat && back.project_name == "Atlas");

    let res = |extra: serde_json::Value| {
        let mut base = json!({"workspace_id": "w", "slug": "s", "label": "l", "project_root": "/p", "session_name": "n"});
        base.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        serde_json::from_value::<WorkspaceCreateRes>(base).unwrap()
    };
    let (made, existed) = (res(json!({})), res(json!({"existed": true})));
    assert!(!made.existed && existed.existed);
    assert!(serde_json::to_value(&made).unwrap().get("existed").is_none());
    assert_eq!(serde_json::to_value(&existed).unwrap()["existed"], json!(true));

    let entry = |chat: bool| WorkspaceListEntry { project_chat: chat, ..serde_json::from_value(list_entry(json!({}))).unwrap() };
    assert!(serde_json::to_value(entry(false)).unwrap().get("project_chat").is_none());
    let wire = serde_json::to_value(entry(true)).unwrap();
    assert_eq!(wire["project_chat"], json!(true));
    assert!(serde_json::from_value::<WorkspaceListEntry>(wire).unwrap().project_chat);
}

/// A project's kept chats travel in defaulted fields: an older peer's JSON reads with the defaults, a field that says nothing
/// is not written, and an ended chat this build cannot read is left out of its list and never fails it.
#[test]
fn the_kept_chat_fields_default_and_are_written_only_when_they_say_something() {
    let older: WorkspaceCreateReq = serde_json::from_value(json!({"label": "l", "project_root": ""})).unwrap();
    assert!(!older.another && older.reopen.is_none());
    let wire = serde_json::to_value(&older).unwrap();
    assert!(wire.get("another").is_none() && wire.get("reopen").is_none(), "{wire}");
    let asked = WorkspaceCreateReq { another: true, reopen: Some("atlas-1a2b3c4d-2".into()), ..older };
    let wire = serde_json::to_value(&asked).unwrap();
    assert_eq!((wire["another"].clone(), wire["reopen"].clone()), (json!(true), json!("atlas-1a2b3c4d-2")));
    let back: WorkspaceCreateReq = serde_json::from_value(wire).unwrap();
    assert!(back.another && back.reopen == asked.reopen);

    let created = json!({"workspace_id": "w", "slug": "s", "label": "l", "project_root": "/p", "session_name": "n"});
    let plain: WorkspaceCreateRes = serde_json::from_value(created.clone()).unwrap();
    assert!(plain.reopened.is_none() && serde_json::to_value(&plain).unwrap().get("reopened").is_none());
    for (reopened, wire) in [
        (Reopened { resumed: true, why: String::new() }, json!({"resumed": true})),
        (Reopened { resumed: false, why: "it runs no agent".into() }, json!({"resumed": false, "why": "it runs no agent"})),
    ] {
        let res = WorkspaceCreateRes { reopened: Some(reopened.clone()), ..plain.clone() };
        assert_eq!(serde_json::to_value(&res).unwrap()["reopened"], wire);
        let mut told = created.clone();
        told["reopened"] = wire;
        assert_eq!(serde_json::from_value::<WorkspaceCreateRes>(told).unwrap().reopened, Some(reopened));
    }

    let destroyed = json!({"workspace_id": "w", "slug": "s", "label": "l", "tmux_killed": false, "toml_removed": true});
    let gone: WorkspaceDestroyRes = serde_json::from_value(destroyed).unwrap();
    assert!(!gone.chat_kept && serde_json::to_value(&gone).unwrap().get("chat_kept").is_none());
    assert_eq!(serde_json::to_value(WorkspaceDestroyRes { chat_kept: true, ..gone }).unwrap()["chat_kept"], json!(true));

    let older: WorkspaceListRes = serde_json::from_value(json!({"workspaces": []})).unwrap();
    assert!(older.ended_chats.is_empty() && serde_json::to_value(&older).unwrap().get("ended_chats").is_none());
    let chat = json!({"chat": "atlas-1a2b3c4d-2", "project_root": "/home/u/sot-projects/atlas-1a2b3c4d-2", "agent": "claude",
        "project": {"workspace": "ws-1", "node": "Atlas"}, "used_at": "2026-12-21T21:05:00Z"});
    let list: WorkspaceListRes = serde_json::from_value(json!({"workspaces": [], "ended_chats": [
        {"chat": "beacon-1", "project_root": "/p", "project": "Beacon"}, chat, 7, {"chat": 7},
    ]}))
    .expect("a chat that does not read never fails the list");
    assert_eq!(serde_json::to_value(&list).unwrap()["ended_chats"], json!([chat]));
    let odd: WorkspaceListRes = serde_json::from_value(json!({"workspaces": [], "ended_chats": "later"})).unwrap();
    assert!(odd.ended_chats.is_empty(), "a member of another shape is no chats");

    let trashed = |path: Option<&str>| serde_json::to_value(WorkspaceDeleteChatRes { chat: "c".into(), trash_path: path.map(String::from) }).unwrap();
    assert_eq!((trashed(None), trashed(Some("/t"))), (json!({"chat": "c"}), json!({"chat": "c", "trash_path": "/t"})));
}
