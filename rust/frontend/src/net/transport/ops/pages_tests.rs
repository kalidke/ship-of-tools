use super::*;

fn answer(payload: serde_json::Value) -> String {
    let seen = std::cell::RefCell::new(Vec::new());
    on_pluto_open(Frame::res(1, op::PLUTO_OPEN, payload), &|evt| seen.borrow_mut().push(format!("{evt:?}")));
    seen.into_inner().join("\n")
}

/// A `pluto_starting` reply is the start still going, its own event; any other error is a failed open.
#[test]
fn a_pluto_still_starting_is_not_a_failed_open() {
    let starting = serde_json::json!({ "error": "Pluto is still starting after 120 s", "code": "pluto_starting" });
    assert_eq!(answer(starting), r#"PlutoStarting { message: "Pluto is still starting after 120 s" }"#);
    let failed = serde_json::json!({ "error": "no READY", "code": "pluto_open_failed" });
    assert_eq!(answer(failed), r#"PlutoOpened { result: Err("no READY") }"#);
}

fn page_reply_answer(payload: serde_json::Value) -> String {
    let seen = std::cell::RefCell::new(Vec::new());
    on_page_reply(Frame::res(1, op::PAGE_REPLY, payload), &|evt| seen.borrow_mut().push(format!("{evt:?}")), "repo__box".into());
    seen.into_inner().join("\n")
}

/// The answer is about the handle the confirmed reply was sent for, whatever the window shows by then: the
/// daemon's outcome and reason, or an error reply's words as outcome `error`.
#[test]
fn a_page_reply_answer_carries_its_handle_outcome_and_reason() {
    let sent = serde_json::json!({ "outcome": "sent", "detail": "the marked line and Enter were recorded" });
    assert_eq!(
        page_reply_answer(sent),
        r#"PageReplied { handle: "repo__box", outcome: "sent", detail: "the marked line and Enter were recorded" }"#
    );
    let refused = serde_json::json!({ "outcome": "refused", "detail": "handle_changed" });
    assert_eq!(
        page_reply_answer(refused),
        r#"PageReplied { handle: "repo__box", outcome: "refused", detail: "handle_changed" }"#
    );
    let error = serde_json::json!({ "error": "unknown workspace", "code": "unknown_workspace" });
    assert_eq!(
        page_reply_answer(error),
        r#"PageReplied { handle: "repo__box", outcome: "error", detail: "unknown workspace [unknown_workspace]" }"#
    );
    let odd = serde_json::json!({ "something": "else" });
    assert!(page_reply_answer(odd).contains(r#"outcome: "error""#), "an unreadable answer is never a sent");
}

/// Only the daemon's actual unknown-op answer for this op is unsupported: the same words for another op, extra fields,
/// or a success that does not parse stay errors.
#[test]
fn only_the_real_unknown_op_answer_is_unsupported() {
    let unknown = serde_json::json!({ "error": "unknown op: page.reply" });
    assert_eq!(
        page_reply_answer(unknown),
        r#"PageReplied { handle: "repo__box", outcome: "unsupported", detail: "unknown op: page.reply" }"#
    );
    for payload in [
        serde_json::json!({ "error": "unknown op: pluto.open" }),
        serde_json::json!({ "error": "unknown op: page.reply", "code": "io" }),
        serde_json::json!({ "error": "unknown workspace", "code": "unknown_workspace" }),
        serde_json::json!({ "outcome": 5 }),
        serde_json::json!({ "outcome": "sent" }),
    ] {
        let shown = page_reply_answer(payload.clone());
        assert!(shown.contains(r#"outcome: "error""#), "{payload} must stay an error, got {shown}");
    }
}

fn projects_page_answer(payload: serde_json::Value) -> ProjectsPageReply {
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let mut pending = HashMap::from([(1, PendingKind::ProjectsPage)]);
    handle_response_frame(Frame::res(1, op::PROJECTS_PAGE, payload), None, &mut pending, &evt_tx, &"h".to_string());
    assert!(pending.is_empty());
    let mut events: Vec<_> = evt_rx.try_iter().collect();
    match (events.pop(), events.pop()) {
        (Some((host, IncomingEvt::ProjectsPage { reply })), None) if host == "h" => reply,
        other => panic!("one projects.page event of its host: {other:?}"),
    }
}

/// The request is an empty object and waits for its reply. The reply is the page's address, the unknown-op answer of a
/// daemon older than the op, or a refusal in the daemon's words; an answer that reads as none of them is a refusal, never an
/// address.
#[tokio::test]
async fn a_projects_page_reply_reads_as_granted_older_or_refused() {
    let (mut written, mut pending) = (Vec::new(), HashMap::new());
    send_request(&mut written, &mut pending, 9, OutgoingReq::ProjectsPage).await.unwrap();
    assert_eq!(String::from_utf8(written).unwrap().trim_end(), r#"{"v":4,"id":9,"kind":"req","op":"projects.page","payload":{}}"#);
    assert!(matches!(pending.get(&9), Some(PendingKind::ProjectsPage)));
    assert!(OutgoingReq::ProjectsPage.replayable());

    let url = "http://127.0.0.1:1241/abc/index.html";
    assert_eq!(projects_page_answer(serde_json::json!({ "url": url })), ProjectsPageReply::Granted(url.into()));
    assert_eq!(projects_page_answer(serde_json::json!({ "url": url, "later": 1 })), ProjectsPageReply::Granted(url.into()));
    assert_eq!(projects_page_answer(serde_json::json!({ "error": "unknown op: projects.page" })), ProjectsPageReply::Unsupported);
    let words = "the Projects page is not in this install";
    assert_eq!(projects_page_answer(serde_json::json!({ "error": words, "code": "page_missing" })), ProjectsPageReply::Refused(words.into()));
    // The unknown-op words for another op, or with another member, are an ordinary refusal.
    for payload in [
        serde_json::json!({ "error": "unknown op: docs.open" }),
        serde_json::json!({ "error": "unknown op: projects.page", "code": "io" }),
        serde_json::json!({}),
        serde_json::json!([]),
        serde_json::json!({ "url": 7 }),
    ] {
        assert!(matches!(projects_page_answer(payload.clone()), ProjectsPageReply::Refused(w) if !w.is_empty()), "{payload}");
    }
}
