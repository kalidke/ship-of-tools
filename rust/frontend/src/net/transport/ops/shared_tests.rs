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
    // A read: it may be written again on a later connection, and none ends it with an event.
    assert!(OutgoingReq::SharedProjects { after: Some(1) }.replayable());
}

#[test]
fn a_tree_answer_is_read_whole_and_a_short_answer_reads_with_defaults() {
    let SharedProjectsReply::Tree(tree) = answer(full()) else { panic!("a tree") };
    assert_eq!((tree.revision, tree.server_revision, tree.connected, tree.workspace.as_str(), tree.chosen), (41, Some(10), true, "w1", true));
    assert_eq!(tree.workspace_name, "Lab");
    assert_eq!((tree.top.as_slice(), tree.others.as_slice()), (["b".to_string(), "a".to_string()].as_slice(), ["z".to_string()].as_slice()));
    assert_eq!(tree.nodes["a"], ProjectNode { name: "Alpha".into(), kind: "project".into(), parts: vec!["c".into()] });
    assert_eq!(tree.nodes["b"].kind, "paper");
    // What an older or a later peer leaves out reads as its default, and a member it adds is ignored.
    let SharedProjectsReply::Tree(short) = answer(json!({ "ok": true, "revision": 3, "top": ["a"], "added_later": [1], "nodes": { "a": { "name": "A", "extra": 1 } } })) else { panic!("a tree") };
    assert_eq!((short.revision, short.server_revision, short.connected, short.chosen, short.workspace.as_str()), (3, None, false, false, ""));
    assert_eq!(short.workspace_name, "", "a daemon that sends no name, or a copy that holds none");
    assert_eq!(short.nodes["a"], ProjectNode { name: "A".into(), kind: String::new(), parts: vec![] });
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
