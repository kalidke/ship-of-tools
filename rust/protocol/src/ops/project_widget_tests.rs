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

/// A widget of a running job, with no name.
fn widget(label: &str, at: u64, form: WidgetForm) -> Widget {
    Widget { label: label.into(), ..Widget::new("", at, form) }
}

/// Rule 3: each field is defaulted and left out when none, so an older peer's declaration (no such keys) is read and
/// one with all of them round-trips, in the shape another repository's page reads.
#[test]
fn a_declared_session_with_neither_field_reads_as_none_and_one_with_both_round_trips() {
    let older: DeclaredSession = serde_json::from_value(declared(json!({}))).expect("an older peer's declaration reads");
    assert_eq!((older.project.clone(), older.widget.clone()), (None, None));
    let wire = serde_json::to_value(&older).unwrap();
    assert!(["project", "widget", "widgets"].iter().all(|key| wire.get(key).is_none()), "no key is written when none: {wire}");

    let epoch = widget("epoch", 1_767_225_600, WidgetForm::Progress { value: 3.0, of: 10.0 });
    let both = DeclaredSession { project: Some(atlas()), widget: Some(epoch.clone()), widgets: vec![epoch], ..older };
    let wire = serde_json::to_value(&both).unwrap();
    assert_eq!(wire["project"], json!({"workspace": "ws-1", "node": "Atlas"}));
    assert_eq!(wire["widget"], json!({"form": "progress", "label": "epoch", "at": 1_767_225_600u64, "value": 3.0, "of": 10.0}));
    assert_eq!(wire["widgets"], json!([wire["widget"]]));
    let back: DeclaredSession = serde_json::from_value(wire).unwrap();
    assert_eq!(back, both);

    // Each form's JSON, as a reader sees it.
    for (form, json) in [
        (WidgetForm::Value { text: "ok".into(), unit: Some("GB".into()) }, json!({"form": "value", "text": "ok", "unit": "GB"})),
        (WidgetForm::Value { text: "ok".into(), unit: None }, json!({"form": "value", "text": "ok"})),
        (WidgetForm::Series { points: vec![1.0, 2.5], unit: None }, json!({"form": "series", "points": [1.0, 2.5]})),
        (WidgetForm::Image { file: "out/fit.png".into() }, json!({"form": "image", "file": "out/fit.png"})),
    ] {
        let widget = widget("l", 7, form);
        let mut want = json!({"label": "l", "at": 7});
        want.as_object_mut().unwrap().extend(json.as_object().unwrap().clone());
        assert_eq!(serde_json::to_value(&widget).unwrap(), want);
        assert_eq!(serde_json::from_value::<Widget>(want).unwrap(), widget);
    }
    let ended = Widget { name: "epoch".into(), state: Some(WidgetState::Done), ..widget("l", 7, WidgetForm::Progress { value: 1.0, of: 1.0 }) };
    let want = json!({"name": "epoch", "label": "l", "at": 7, "state": "done", "form": "progress", "value": 1.0, "of": 1.0});
    assert_eq!(serde_json::to_value(&ended).unwrap(), want);
    assert_eq!(serde_json::from_value::<Widget>(want).unwrap(), ended);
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
        let big = Widget { name: wide(MAX_WIDGET_NAME), ..widget(&wide(MAX_WIDGET_LABEL + 9), 5, form) };
        let cut = big.clone().bounded().expect("a cut is not a refusal");
        assert_eq!(cut, Widget { name: wide(MAX_WIDGET_NAME), ..widget(&wide(MAX_WIDGET_LABEL), 5, want) });
        // A reader of a peer's oversized widget cuts it the same way, and does not drop the session.
        let session: DeclaredSession =
            serde_json::from_value(declared(json!({"widget": serde_json::to_value(&big).unwrap()}))).unwrap();
        assert_eq!(session.widget, Some(cut));
    }
    let exact = widget(&wide(MAX_WIDGET_LABEL), 1, WidgetForm::Value { text: wide(MAX_WIDGET_TEXT), unit: None });
    assert_eq!(exact.clone().bounded(), Some(exact), "a widget at its bounds is kept whole");
    let unit = widget("l", 1, WidgetForm::Value { text: "3".into(), unit: Some(String::new()) }).bounded().unwrap();
    assert_eq!(unit.form, WidgetForm::Value { text: "3".into(), unit: None }, "an empty unit is none");
    // Neither a name nor a path can be cut: it would be another widget's, and name another file.
    let long = Widget { name: wide(MAX_WIDGET_NAME + 1), ..widget("l", 1, WidgetForm::Progress { value: 1.0, of: 2.0 }) };
    assert_eq!(long.bounded(), None);
    for file in [String::new(), "p".repeat(MAX_WIDGET_FILE + 1)] {
        assert_eq!(widget("l", 1, WidgetForm::Image { file }).bounded(), None);
    }
}

/// A record's list: one it cannot read is left out and the others are read, the first eight are kept, and anything but a list
/// is none.
#[test]
fn a_list_of_widgets_leaves_out_what_it_cannot_read_and_keeps_eight() {
    let good = |n: usize| json!({"form": "value", "name": format!("w{n}"), "at": 1, "text": "x"});
    let read = |widgets: serde_json::Value| {
        serde_json::from_value::<DeclaredSession>(declared(json!({"widgets": widgets}))).expect("no list fails the record").widgets
    };
    let mut list = vec![json!({"form": "picture", "at": 1}), json!({"form": "value", "at": 1}), json!(3), json!(null)];
    list.extend((0..10).map(good));
    let names: Vec<String> = read(json!(list)).into_iter().map(|w| w.name).collect();
    assert_eq!(names, (0..MAX_WIDGETS).map(|n| format!("w{n}")).collect::<Vec<_>>());
    for none in [json!(null), json!("x"), json!({"form": "value"})] {
        assert!(read(none).is_empty());
    }
    let odd = read(json!([{"form": "series", "at": 1, "points": [1, null, 2.5, "x"], "state": "resting", "unit": "nm"}]));
    assert_eq!(odd, [widget("", 1, WidgetForm::Series { points: vec![1.0, 2.5], unit: Some("nm".into()) })], "no label, a point that is no number and a state this build does not know");
}

/// What a job has at hand for a text is often a number, which is read as its text, and a label of `null` is none; anything
/// else in a text's place is no widget.
#[test]
fn a_number_is_read_as_its_text_and_a_null_label_as_none() {
    let read = |text: serde_json::Value| {
        let raw = json!([{"form": "value", "name": "acc", "at": 1, "label": null, "text": text}]);
        serde_json::from_value::<DeclaredSession>(declared(json!({"widgets": raw}))).unwrap().widgets.pop()
    };
    for (text, want) in [(json!(0.93), "0.93"), (json!(12), "12"), (json!(-1e-7), "-1e-7"), (json!("0.930"), "0.930")] {
        let read = read(text).expect(want);
        assert_eq!((read.label.as_str(), &read.form), ("", &WidgetForm::Value { text: want.into(), unit: None }));
    }
    for none in [json!(null), json!(true), json!([1])] {
        assert_eq!(read(none), None);
    }
}

/// The one widget beside the list, for a page with three forms: while a job writes a bar and a line in turn it is the same one of
/// them, whichever was written last, and it stays so when the job has ended; one of an earlier job gives its place, and an image is
/// never it.
#[test]
fn the_one_widget_stays_the_same_while_a_job_writes_several() {
    let named = |name: &str, at, form| Widget { name: name.into(), ..widget("", at, form) };
    let bar = |at| named("epoch", at, WidgetForm::Progress { value: 1.0, of: 2.0 });
    let line = |at| named("loss", at, WidgetForm::Series { points: vec![1.0], unit: None });
    let image = |at| named("a-fit", at, WidgetForm::Image { file: "a.png".into() });
    let earlier = |at| named("a-stage", at, WidgetForm::Value { text: "x".into(), unit: None });
    let start = 100_000;
    for look in 0..16 {
        let (b, l) = if look % 2 == 0 { (start + look, start + look - 1) } else { (start + look - 1, start + look) };
        assert_eq!(one_widget(&[earlier(start - WIDGET_RUNS_SECS), image(b + 9), bar(b), line(l)]), Some(bar(b)), "look {look}");
    }
    assert_eq!(one_widget(&[line(start), bar(start)]), Some(bar(start)), "whatever the list's order");
    assert_eq!(one_widget(&[bar(start - WIDGET_RUNS_SECS), line(start)]), Some(line(start)), "the bar's job has stopped");
    assert_eq!(one_widget(&[image(start)]), None);
}

/// No folder's widgets make an answer too long to be sent: together they are cut to their bound, the last points of a series
/// staying, and an answer within it is not touched.
#[test]
fn the_widgets_of_an_answer_are_cut_to_their_bound_together() {
    let series = |n: usize| widget(&"é".repeat(MAX_WIDGET_LABEL), n as u64, WidgetForm::Series { points: (0..MAX_WIDGET_POINTS).map(|i| -0.123456789012345 * i as f64).collect(), unit: None });
    let folder = || (0..MAX_WIDGETS).map(series).collect::<Vec<_>>();
    let total = |entries: &[Vec<Widget>]| entries.iter().map(|w| serde_json::to_vec(w).unwrap().len()).sum::<usize>();
    let mut small = vec![folder()];
    fit_widgets(&mut small.iter_mut().collect::<Vec<_>>());
    assert_eq!(small, [folder()]);
    for sessions in [40, 4000] {
        let mut many = vec![folder(); sessions];
        assert!(total(&many) > MAX_WIDGETS_BYTES);
        fit_widgets(&mut many.iter_mut().collect::<Vec<_>>());
        assert!(total(&many) <= MAX_WIDGETS_BYTES, "{sessions}: {}", total(&many));
        if sessions == 40 {
            let WidgetForm::Series { points, .. } = &many[7][3].form else { panic!("a series") };
            assert_eq!(points.last(), Some(&(-0.123456789012345 * (MAX_WIDGET_POINTS - 1) as f64)));
        }
    }
}

/// Rule 2: a number JSON cannot carry never reaches the wire.
#[test]
fn a_number_json_cannot_carry_never_reaches_the_wire() {
    let series = widget("l", 1, WidgetForm::Series { points: vec![1.0, f64::NAN, 2.0, f64::INFINITY, f64::NEG_INFINITY, 3.0], unit: None });
    let WidgetForm::Series { points, .. } = series.bounded().unwrap().form else { panic!("still a series") };
    assert_eq!(points, [1.0, 2.0, 3.0], "a point that is not finite is dropped");
    for (value, of) in [(f64::NAN, 1.0), (1.0, f64::INFINITY)] {
        let progress = widget("l", 1, WidgetForm::Progress { value, of });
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
    assert!(["project", "widget", "widgets"].iter().all(|key| wire.get(key).is_none()), "no key is written when none: {wire}");

    let loss = widget("loss", 9, WidgetForm::Value { text: "0.4".into(), unit: None });
    let both = WorkspaceListEntry { project: Some(atlas()), widget: Some(loss.clone()), widgets: vec![loss], ..older };
    let wire = serde_json::to_value(&both).unwrap();
    assert_eq!(wire["project"], json!({"workspace": "ws-1", "node": "Atlas"}));
    assert_eq!(wire["widget"], json!({"form": "value", "label": "loss", "at": 9, "text": "0.4"}));
    let back = serde_json::from_value::<WorkspaceListEntry>(wire).unwrap();
    assert_eq!((back.widget, back.widgets), (both.widget, both.widgets));

    let res: WorkspaceListRes = serde_json::from_value(json!({"workspaces": [
        list_entry(json!({"widget": {"form": "picture", "label": "l", "at": 1}})),
        list_entry(json!({"slug": "beside", "widget": {"form": "value", "label": "l", "at": 1, "text": "x"}})),
    ], "pluto_server_up": false}))
    .expect("an unknown form never fails the listing");
    assert_eq!(res.workspaces[0].widget, None);
    assert!(res.workspaces[1].widget.is_some());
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

/// Any graphic may have a page beside it, and the form `page` is a widget with nothing else. Its `data` is not in the widget, so no list
/// carries it, and a size, which a page once had, is read by nobody. A page of the folder is an HTML file's path, one of the release's a bare
/// name; any other name is no page, which leaves a graphic as it is and a widget of the form `page` nothing.
#[test]
fn any_widget_may_have_a_page_and_its_data_travels_in_no_list() {
    let read = |form: serde_json::Value, page: serde_json::Value| {
        let mut file = json!({"label": "l", "at": 7, "page": page, "size": "l", "data": {"loss": [1, 2]}});
        file.as_object_mut().unwrap().extend(form.as_object().unwrap().clone());
        read_widget(file)
    };
    let (own, bar) = (json!({"form": "page"}), json!({"form": "progress", "value": 1.0, "of": 2.0}));
    for form in [&own, &bar] {
        let widget = read(form.clone(), json!("w/run.html")).unwrap();
        assert_eq!((widget.page.as_deref(), widget.form == WidgetForm::Page), (Some("w/run.html"), form == &own));
        let mut wire = json!({"label": "l", "at": 7, "page": "w/run.html"});
        wire.as_object_mut().unwrap().extend(form.as_object().unwrap().clone());
        assert_eq!(serde_json::to_value(&widget).unwrap(), wire);
        assert_eq!(read_widget(wire), Some(widget));
    }
    let long = "x".repeat(MAX_WIDGET_FILE);
    for (page, ready, kept) in [
        ("w/run.html", false, true), ("RUN.HTML", false, true), ("training", true, true), ("my-page_2", true, true),
        ("w/run", true, false), ("../run", true, false), ("a b", true, false), ("", true, false), (&format!("{long}.html"), false, false), (&long, true, true),
    ] {
        assert_eq!((is_ready_page(page), read(own.clone(), json!(page)).is_some()), (ready, kept), "{page:?}");
        assert_eq!(read(bar.clone(), json!(page)).unwrap().page.is_some(), kept, "{page:?}: the graphic stands");
    }
    assert_eq!((read(own.clone(), json!(7)), read(bar.clone(), json!(7)).unwrap().page), (None, None), "what is no text is no page");
    let epoch = widget("epoch", 5, WidgetForm::Progress { value: 1.0, of: 2.0 });
    let alone = read(own, json!("training")).unwrap();
    assert_eq!(one_widget(&[Widget { at: 9, ..alone.clone() }, epoch.clone()]), Some(epoch), "a page that draws one widget is given no page alone");
    assert_eq!(one_widget(&[alone]), None);
}

/// What a window tells of other computers' sessions reads as any list of widgets does: one this build cannot read is left out, and its
/// neighbors and its session stay.
#[test]
fn a_window_tells_other_computers_sessions_and_an_unknown_widget_among_them_is_left_out() {
    let bar = json!({"name": "epoch", "form": "progress", "label": "epoch", "at": 5, "value": 3.0, "of": 10.0});
    let told = json!({"sessions": [
        {"host": "host-b", "row": "ws-a-1", "handle": "a@host-b", "name": "a", "widgets": [bar, {"name": "x", "form": "hologram", "label": "", "at": 5}]},
        {"host": "host-c", "row": "ws-b-2", "project": {"workspace": "w", "node": "n"}, "group": {"node": "n", "name": "Atlas"}},
        {"host": "host-c", "row": "ws-b-3", "project": 7},
    ]});
    let read: FeWidgetsReq = serde_json::from_value(told).unwrap();
    assert_eq!((read.sessions[0].widgets.len(), read.sessions[1].widgets.len()), (1, 0));
    assert_eq!(read.sessions[1].group, Some(WidgetGroup { node: "n".into(), name: "Atlas".into(), suggested: false }));
    assert_eq!((read.sessions[1].project.is_some(), &read.sessions[2].project), (true, &None), "a project this build cannot read is none");
    let wire = serde_json::to_value(&read).unwrap();
    assert_eq!(wire["sessions"][1]["group"], json!({"node": "n", "name": "Atlas"}));
    assert_eq!(wire["sessions"][0], json!({"host": "host-b", "row": "ws-a-1", "handle": "a@host-b", "name": "a", "widgets": [bar]}));
    assert_eq!(serde_json::from_value::<FeWidgetsReq>(wire).unwrap(), read);
    assert!(crate::op::ALL.contains(&crate::op::FE_WIDGETS));
}

/// Whatever its form, a widget says of its job what runs, how far it is, when that was read and how often: read leniently, bounded, and left
/// out where it is none. A progress has the two numbers as its own, once.
#[test]
fn every_form_says_what_runs_how_far_it_is_and_when_that_was_read() {
    let facts = json!({"now": "fitting block 4", "value": 4, "of": 12, "read": 1_798_430_400.7, "every": 0.5});
    for form in [json!({"form": "value", "text": "x"}), json!({"form": "series", "points": [1.0]}), json!({"form": "image", "file": "a.png"}), json!({"form": "page", "page": "a.html"}), json!({"form": "progress"})] {
        let mut file = json!({"at": 1_798_430_500});
        for of in [&facts, &form] { file.as_object_mut().unwrap().extend(of.as_object().unwrap().clone()); }
        let read = read_widget(file).unwrap_or_else(|| panic!("{form}"));
        assert_eq!((read.now.as_str(), read.far(), read.read, read.every), ("fitting block 4", Some((4.0, Some(12.0))), Some(1_798_430_400), Some(1)), "{form}");
        assert_eq!(read.how_far == HowFar::default(), form["form"] == "progress");
        let text = serde_json::to_string(&read).unwrap();
        assert_eq!((text.matches("\"value\":").count(), text.matches("\"of\":").count()), (1, 1), "{text}");
        assert_eq!(read_widget(serde_json::from_str(&text).unwrap()), Some(read), "{text}");
    }
    let of = |facts: serde_json::Value| {
        let mut file = json!({"form": "value", "text": "x", "at": 1000});
        file.as_object_mut().unwrap().extend(facts.as_object().unwrap().clone());
        read_widget(file).expect("a widget")
    };
    let odd = of(json!({"now": null, "value": "4", "of": [], "read": "noon", "every": -1}));
    assert_eq!(odd, of(json!({})), "what is no fact is none, and the widget stands");
    assert!(["now", "value", "of", "read", "every"].iter().all(|key| serde_json::to_value(&odd).unwrap().get(key).is_none()));
    for (now, want) in [
        ("é".repeat(MAX_WIDGET_NOW), "é".repeat(MAX_WIDGET_NOW)), ("é".repeat(MAX_WIDGET_NOW + 1), "é".repeat(MAX_WIDGET_NOW - 1) + "\u{2026}"),
        ("  fitting\n block\t4 ".into(), "fitting block 4".into()), (" \u{200b}\u{2800} ".into(), String::new()), ("is \u{202e}000 fo 000".into(), "is 000 fo 000".into()),
    ] {
        let read = of(json!({"now": now}));
        assert_eq!(read.now, want);
        assert_eq!(read.clone().bounded(), Some(read), "read a second time it is the same");
    }
    for wrong in [json!(["a"]), json!(4), json!({"a": 1}), json!(true)] {
        let read = of(json!({"now": wrong, "label": wrong}));
        assert_eq!((read.now.as_str(), read.label.as_str()), ("", ""), "{wrong}: what is no text is left out, and the widget stands");
    }
    for (read, want) in [(999, 999), (1000, 1000), (1001, 1000), (1000 + 86_400, 1000), (999_000, 1000)] {
        assert_eq!(of(json!({"read": read})).read, Some(want), "a reading is never later than the write that says it: {read}");
    }
    assert_eq!(of(json!({"value": 3})).far(), Some((3.0, None)));
    let infinite = Widget { how_far: HowFar { value: Some(f64::INFINITY), of: Some(f64::NAN) }, every: Some(0), ..widget("l", 7, WidgetForm::Value { text: "x".into(), unit: None }) };
    assert_eq!(infinite.bounded().map(|w| (w.how_far, w.every)), Some((HowFar::default(), None)), "what JSON cannot carry");
}

/// A job that runs has stopped being read after three times what lies between two readings and never before a minute, or after 15 minutes where
/// it does not say, and so has a thing that is idle. One that ended is not read and has not stopped; one that waits for its person has only
/// where it says how often it is read.
#[test]
fn a_reading_that_stopped_is_told_by_the_time() {
    const NOW: u64 = 1_000_000;
    let of = |written: u64, read: Option<u64>, every: Option<u64>, state: Option<WidgetState>| {
        Widget { read: read.map(|ago| NOW - ago), every, state, ..widget("l", NOW - written, WidgetForm::Value { text: "x".into(), unit: None }) }.stopped(NOW)
    };
    use WidgetState::{Asks, Done, Failed, Idle};
    for (written, read, every, state, want) in [
        (900, None, None, None, false), (901, None, None, None, true), (0, Some(900), None, None, false), (0, Some(901), None, None, true),
        (0, Some(60), Some(2), None, false), (0, Some(61), Some(2), None, true), (0, Some(1800), Some(600), None, false), (0, Some(1801), Some(600), None, true),
        (80_000, None, None, Some(Done), false), (80_000, None, Some(5), Some(Failed), false),
        (80_000, None, None, Some(Asks), false), (60, None, Some(5), Some(Asks), false), (80_000, None, Some(5), Some(Asks), false),
        (900, None, None, Some(Idle), false), (901, None, None, Some(Idle), true), (61, None, Some(5), Some(Idle), true),
    ] {
        assert_eq!(of(written, read, every, state), want, "written {written} s ago, read {read:?}, every {every:?}, {state:?}");
    }
    let ahead = widget("l", NOW + 50, WidgetForm::Value { text: "x".into(), unit: None });
    assert!(!ahead.stopped(NOW), "the clock of the computer that keeps the folder is ahead");
    assert_eq!(serde_json::to_value([Asks, Idle]).unwrap(), json!(["asks", "idle"]));
}
