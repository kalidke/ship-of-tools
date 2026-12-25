use serde_json::json;

use super::*;

fn answer(payload: serde_json::Value) -> SharedProjectsReply {
    shared_projects_reply(Frame::res(1, op::SHARED_PROJECTS, payload))
}

fn full() -> serde_json::Value {
    json!({
        "ok": true, "revision": 41, "server_revision": 10, "connected": true, "workspace": "w1", "workspace_name": "Lab", "chosen": true,
        "top": ["b", "a"], "others": ["z"],
        "nodes": {
            "a": { "name": "Alpha", "type": "project", "parts": ["c"] },
            "b": { "name": "Beta", "type": "paper", "parts": [] },
            "c": { "name": "Gamma", "type": "project", "parts": [] },
            "z": { "name": "Zeta", "type": "project", "parts": [] },
        },
    })
}

async fn line(after: Option<u64>) -> (String, bool) {
    let mut written = Vec::new();
    let mut pending = HashMap::new();
    send_shared_projects(&mut written, &mut pending, 9, after).await.unwrap();
    (String::from_utf8(written).unwrap().trim_end().to_string(), matches!(pending.get(&9), Some(PendingKind::SharedProjects)))
}

/// The request names the revision the window holds only when it holds one, and its reply is waited for as its own kind.
#[tokio::test]
async fn the_request_carries_the_revision_held_and_waits_for_its_reply() {
    assert_eq!(line(None).await, (r#"{"v":4,"id":9,"kind":"req","op":"shared.projects","payload":{}}"#.to_string(), true));
    assert_eq!(line(Some(41)).await, (r#"{"v":4,"id":9,"kind":"req","op":"shared.projects","payload":{"after":41}}"#.to_string(), true));
    // Its owner asks again at `Connected`, so one written again on the next connection would be a second read out there.
    assert!(!OutgoingReq::SharedProjects { after: Some(1) }.replayable());
}

#[test]
fn a_tree_answer_is_read_whole_and_a_short_answer_reads_with_defaults() {
    let SharedProjectsReply::Tree(tree) = answer(full()) else { panic!("a tree") };
    assert_eq!((tree.revision, tree.server_revision, tree.connected, tree.workspace.as_str(), tree.chosen), (41, Some(10), true, "w1", true));
    assert_eq!(tree.workspace_name, "Lab");
    assert_eq!((tree.top.as_slice(), tree.others.as_slice()), (["b".to_string(), "a".to_string()].as_slice(), ["z".to_string()].as_slice()));
    assert_eq!(tree.nodes["a"], ProjectNode { name: "Alpha".into(), kind: "project".into(), parts: vec!["c".into()], ..ProjectNode::default() });
    assert_eq!(tree.nodes["b"].kind, "paper");
    // What an older or a later peer leaves out reads as its default, and a member it adds is ignored.
    let SharedProjectsReply::Tree(short) = answer(json!({ "ok": true, "revision": 3, "top": ["a"], "added_later": [1], "nodes": { "a": { "name": "A", "extra": 1 } } })) else { panic!("a tree") };
    assert_eq!((short.revision, short.server_revision, short.connected, short.chosen, short.workspace.as_str()), (3, None, false, false, ""));
    assert_eq!(short.workspace_name, "", "a daemon that sends no name, or a copy that holds none");
    assert_eq!(short.nodes["a"], ProjectNode { name: "A".into(), ..ProjectNode::default() });
    // A server revision the hub has not been told is null.
    let SharedProjectsReply::Tree(unknown) = answer(json!({ "ok": true, "revision": 3, "server_revision": null })) else { panic!("a tree") };
    assert_eq!(unknown.server_revision, None);
}

#[test]
fn an_unchanged_answer_names_the_revision_and_holds_no_tree() {
    assert_eq!(answer(json!({ "ok": true, "revision": 41, "unchanged": true, "connected": false })), SharedProjectsReply::Unchanged { revision: 41, suggested: vec![] });
    // `unchanged` with no revision is not an answer the window can hold on to.
    assert!(matches!(answer(json!({ "ok": true, "unchanged": true })), SharedProjectsReply::Refused(_)));
}

/// The suggestions come with a whole answer and with an `unchanged` one; an older daemon's answer has none, and a member
/// that is no suggestion is left out.
#[test]
fn the_suggestions_are_read_from_both_answers_and_an_older_daemon_has_none() {
    let said = json!([{ "workspace_id": "ws-a", "node": "n1" }, { "workspace_id": "ws-b" }, "x", { "workspace_id": "", "node": "n2" }, { "workspace_id": "ws-c", "node": "n3", "later": 1 }]);
    let want = vec![Suggestion { workspace_id: "ws-a".into(), node: "n1".into() }, Suggestion { workspace_id: "ws-c".into(), node: "n3".into() }];
    let SharedProjectsReply::Unchanged { suggested, .. } = answer(json!({ "ok": true, "revision": 1, "unchanged": true, "suggested": said })) else { panic!("unchanged") };
    assert_eq!(suggested, want);
    let SharedProjectsReply::Tree(tree) = answer(json!({ "ok": true, "revision": 1, "suggested": [{ "workspace_id": "ws-a", "node": "n1" }] })) else { panic!("a tree") };
    assert_eq!(tree.suggested, vec![Suggestion { workspace_id: "ws-a".into(), node: "n1".into() }]);
    let SharedProjectsReply::Tree(older) = answer(json!({ "ok": true, "revision": 1 })) else { panic!("a tree") };
    assert!(older.suggested.is_empty());
    let SharedProjectsReply::Unchanged { suggested, .. } = answer(json!({ "ok": true, "revision": 1, "unchanged": true, "suggested": "no" })) else { panic!("unchanged") };
    assert!(suggested.is_empty(), "a member that is no list is no suggestion");
}

/// A place is read member by member of the list: one that does not read is no place, and its neighbors, its node and the
/// other nodes read as before; a list that is no list is none.
#[test]
fn a_place_that_does_not_read_is_skipped_and_its_neighbors_are_read() {
    let good = json!({ "pointer": "p1", "group": "code", "type": "repository", "address": "forge.example/acme/widget", "path": "analysis", "opens": true });
    let last = json!({ "pointer": "p2", "group": "later-group", "type": "web page", "address": "https://forge.example/x", "opens": false, "later": 1 });
    let mut broken = vec![json!("x"), json!(null), json!({})];
    for (member, wrong) in [("pointer", json!(1)), ("group", json!([])), ("type", json!(null)), ("address", json!({})), ("path", json!(3)), ("opens", json!("yes"))] {
        let mut place = good.clone();
        place[member] = wrong;
        broken.push(place);
        if member != "path" {
            let mut place = good.clone();
            place.as_object_mut().unwrap().remove(member);
            broken.push(place);
        }
    }
    let places: Vec<_> = [vec![good], broken, vec![last]].concat();
    let SharedProjectsReply::Tree(tree) = answer(json!({ "ok": true, "revision": 1, "nodes": {
        "a": { "name": "Atlas", "type": "project", "parts": ["b"], "places": places },
        "b": { "name": "Beacon", "type": "project", "places": "no" },
        "c": { "name": "Crane", "places": null },
    } })) else { panic!("a tree") };
    assert_eq!(tree.nodes["a"], ProjectNode { name: "Atlas".into(), kind: "project".into(), parts: vec!["b".into()], places: vec![
        ProjectPlace { pointer: "p1".into(), group: "code".into(), kind: "repository".into(), address: "forge.example/acme/widget".into(), path: Some("analysis".into()), opens: true },
        ProjectPlace { pointer: "p2".into(), group: "later-group".into(), kind: "web page".into(), address: "https://forge.example/x".into(), path: None, opens: false },
    ], ..ProjectNode::default() });
    assert_eq!((tree.nodes["b"].name.as_str(), tree.nodes["b"].places.as_slice()), ("Beacon", [].as_slice()));
    assert_eq!((tree.nodes["c"].name.as_str(), tree.nodes["c"].places.as_slice()), ("Crane", [].as_slice()));
}

/// A goal and a task are read member by member of their list, as a place is, a goal's own tasks too: one with no `id`, or with
/// a member of the wrong type, is skipped, and its neighbors, its goal, its node and the tree read as before. A title or a state
/// that is missing is empty, and a later state reads as itself. An older daemon's answer has no goal, no task and no word of
/// which it holds.
#[test]
fn a_goal_or_a_task_that_does_not_read_is_skipped_and_its_neighbors_are_read() {
    let broken = || {
        let good = json!({ "id": "x", "title": "Broken", "state": "open" });
        let mut list = vec![json!("x"), json!(null), json!({}), json!({ "title": "No id", "state": "open" })];
        for (member, wrong) in [("id", json!(1)), ("id", json!(null)), ("title", json!(3)), ("state", json!([]))] {
            let mut one = good.clone();
            one[member] = wrong;
            list.push(one);
        }
        list
    };
    let among = |first: serde_json::Value, last: serde_json::Value| json!([vec![first], broken(), vec![last]].concat());
    let task = |id: &str, title: &str, state: &str| ProjectTask { id: id.into(), title: title.into(), state: state.into() };
    let tasks = among(json!({ "id": "t1", "title": "Check the fit", "state": "ready" }), json!({ "id": "t2", "state": "later-word", "later": 1 }));
    let read = vec![task("t1", "Check the fit", "ready"), task("t2", "", "later-word")];
    let SharedProjectsReply::Tree(tree) = answer(json!({ "ok": true, "revision": 1, "goals_listed": "unfinished", "nodes": {
        "a": { "name": "Atlas", "goals": among(json!({ "id": "g1", "title": "Resolve the drift", "state": "open", "tasks": tasks }), json!({ "id": "g2", "tasks": "no" })), "tasks": tasks },
        "b": { "name": "Beacon", "goals": "no", "tasks": null },
        "c": { "name": "Crane", "goals": { "id": "g3" }, "tasks": 3 },
    } })) else { panic!("a tree") };
    assert_eq!(tree.goals_listed, "unfinished");
    assert_eq!(tree.nodes["a"], ProjectNode {
        name: "Atlas".into(),
        goals: vec![
            ProjectGoal { id: "g1".into(), title: "Resolve the drift".into(), state: "open".into(), tasks: read.clone() },
            ProjectGoal { id: "g2".into(), title: String::new(), state: String::new(), tasks: vec![] },
        ],
        tasks: read,
        ..ProjectNode::default()
    });
    assert_eq!(tree.nodes["b"], ProjectNode { name: "Beacon".into(), ..ProjectNode::default() });
    assert_eq!(tree.nodes["c"], ProjectNode { name: "Crane".into(), ..ProjectNode::default() });
    let SharedProjectsReply::Tree(older) = answer(full()) else { panic!("a tree") };
    assert_eq!(older.goals_listed, "");
    assert!(older.nodes.values().all(|n| n.goals.is_empty() && n.tasks.is_empty()));
}

/// The open's reply, through the event that names the pointer asked: opened with all three members, shut with the daemon's
/// reason whatever it is, not opened since the address changed, with the one it has now, an older daemon (one without the op,
/// and one that reads another form of the request), one with nothing joined, and any other error or shape in words.
#[test]
fn an_open_place_reply_reads_as_opened_shut_older_or_refused() {
    let opened = |payload: serde_json::Value| {
        let (evt_tx, evt_rx) = std::sync::mpsc::channel();
        let mut pending = HashMap::from([(1, PendingKind::SharedOpenPlace { pointer: "p1".into() })]);
        handle_response_frame(Frame::res(1, op::SHARED_OPEN_PLACE, payload), None, &mut pending, &evt_tx, &"h".to_string());
        let mut events: Vec<_> = evt_rx.try_iter().collect();
        match (events.pop(), events.len()) {
            (Some((host, IncomingEvt::SharedOpenPlace { pointer, reply })), 0) if host == "h" && pointer == "p1" => reply,
            other => panic!("one event for the pointer: {other:?}"),
        }
    };
    let whole = json!({ "ok": true, "opened": true, "workspace_id": "ws-a", "node_id": "files:data/run3-1a2b3c4d", "folder": "/srv/data/run3", "later": 1 });
    assert_eq!(opened(whole.clone()), OpenPlaceReply::Opened { workspace_id: "ws-a".into(), node_id: "files:data/run3-1a2b3c4d".into(), folder: "/srv/data/run3".into() });
    let shut = |why: &str, words: &str| OpenPlaceReply::Shut { why: why.into(), words: words.into() };
    assert_eq!(opened(json!({ "ok": true, "opened": false, "why": "no_folder" })), shut("no_folder", ""));
    assert_eq!(opened(json!({ "ok": true, "opened": false, "why": "in_the_way", "words": "a file stands at data/x" })), shut("in_the_way", "a file stands at data/x"));
    assert_eq!(opened(json!({ "ok": true, "opened": false, "why": "a_later_reason" })), shut("a_later_reason", ""));
    assert_eq!(opened(json!({ "error": "unknown op: shared.open_place" })), OpenPlaceReply::Unsupported);
    assert_eq!(opened(json!({ "error": "no shared workspace", "code": "not_joined" })), OpenPlaceReply::NotJoined("no shared workspace".into()));
    assert_eq!(opened(json!({ "error": "shared.open_place takes a `pointer` as text", "code": "bad_request" })), OpenPlaceReply::Unsupported);
    assert_eq!(opened(json!({ "error": "the store did not answer in time", "code": "handler_error" })), OpenPlaceReply::Refused("the store did not answer in time [handler_error]".into()));
    let changed = |path: Option<&str>| OpenPlaceReply::Changed { address: "/srv/data/run4".into(), path: path.map(String::from) };
    assert_eq!(opened(json!({ "ok": true, "opened": false, "why": "changed", "address": "/srv/data/run4" })), changed(None));
    assert_eq!(opened(json!({ "ok": true, "opened": false, "why": "changed", "address": "/srv/data/run4", "path": "raw" })), changed(Some("raw")));
    let mut unreadable = vec![json!({ "ok": true, "opened": false, "why": "changed" }), json!({}), json!({ "ok": true }), json!({ "ok": true, "opened": false }), json!({ "ok": false, "opened": false, "why": "no_folder" })];
    for member in ["workspace_id", "node_id", "folder"] {
        let mut short = whole.clone();
        short.as_object_mut().unwrap().remove(member);
        unreadable.push(short);
    }
    for payload in unreadable {
        let OpenPlaceReply::Refused(words) = opened(payload.clone()) else { panic!("refused: {payload}") };
        assert!(words.contains("shared.open_place could not be read"), "{payload}: {words}");
    }
}

/// An older daemon's unknown-op answer is the window's cue that the hub is older, and no other error reads as it; a daemon
/// with nothing joined is told apart from one that failed, since only the first has a command that puts it right.
#[test]
fn an_older_daemons_answer_and_the_daemons_refusals_read_as_the_words_the_window_shows() {
    assert_eq!(answer(json!({ "error": "unknown op: shared.projects" })), SharedProjectsReply::Unsupported);
    let words = "this daemon has joined no shared workspace; join one with `sotd shared join`, giving the invitation on standard input";
    assert_eq!(answer(json!({ "error": words, "code": "not_joined" })), SharedProjectsReply::NotJoined(words.to_string()));
    assert_eq!(answer(json!({ "error": "the store did not answer in time", "code": "handler_error" })), SharedProjectsReply::Refused("the store did not answer in time [handler_error]".to_string()));
    assert_eq!(answer(json!({ "error": "no code" })), SharedProjectsReply::Refused("no code".to_string()));
    // The unknown-op words for another op, or with another member, are an ordinary refusal.
    assert!(matches!(answer(json!({ "error": "unknown op: shared.read" })), SharedProjectsReply::Refused(_)));
    assert!(matches!(answer(json!({ "error": "unknown op: shared.projects", "code": "x" })), SharedProjectsReply::Refused(_)));
    // An answer that is none of these is unreadable, never a tree: no `ok`, a list for the tree, a text for a number.
    for payload in [json!({}), json!([]), json!({ "ok": false }), json!({ "ok": true, "revision": "7" }), json!({ "ok": true, "nodes": [] })] {
        let SharedProjectsReply::Refused(words) = answer(payload.clone()) else { panic!("refused: {payload}") };
        assert!(words.contains("could not be read"), "{words}");
    }
}

/// The reply is one event, tagged by nothing but its kind: the connection's host is the transport's.
#[test]
fn a_reply_becomes_one_typed_event() {
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let mut pending = HashMap::from([(1, PendingKind::SharedProjects)]);
    handle_response_frame(Frame::res(1, op::SHARED_PROJECTS, full()), None, &mut pending, &evt_tx, &"h".to_string());
    assert!(pending.is_empty());
    let events: Vec<_> = evt_rx.try_iter().collect();
    assert!(matches!(events.as_slice(), [(host, IncomingEvt::SharedProjects { reply: SharedProjectsReply::Tree(t) })] if host == "h" && t.revision == 41), "{events:?}");
}
