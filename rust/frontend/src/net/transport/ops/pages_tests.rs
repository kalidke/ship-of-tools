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

/// A release page's request, with its op.
type ReleasePage = (OutgoingReq, &'static str);

fn release_page_answer((req, op): &ReleasePage, payload: serde_json::Value) -> ProjectsPageReply {
    let (evt_tx, evt_rx) = std::sync::mpsc::channel();
    let widgets = matches!(req, OutgoingReq::WidgetsPage);
    let mut pending = HashMap::from([(1, if widgets { PendingKind::WidgetsPage } else { PendingKind::ProjectsPage })]);
    handle_response_frame(Frame::res(1, op, payload), None, &mut pending, &evt_tx, &"h".to_string());
    assert!(pending.is_empty());
    let mut events: Vec<_> = evt_rx.try_iter().collect();
    match (events.pop(), events.pop()) {
        (Some((host, IncomingEvt::ProjectsPage { reply })), None) if host == "h" && !widgets => reply,
        (Some((host, IncomingEvt::WidgetsPage { reply })), None) if host == "h" && widgets => reply,
        other => panic!("one {op} event of its host: {other:?}"),
    }
}

/// The ask for each page of the release is an empty object and waits for its reply. The reply is the page's address, the unknown-op answer
/// of a daemon older than the op, or a refusal in the daemon's words; an answer that reads as none of them is a refusal, never an
/// address.
#[tokio::test]
async fn a_release_page_reply_reads_as_granted_older_or_refused() {
    for page in [(OutgoingReq::ProjectsPage, op::PROJECTS_PAGE), (OutgoingReq::WidgetsPage, op::WIDGETS_PAGE)] {
        let (mut written, mut pending) = (Vec::new(), HashMap::new());
        assert!(page.0.replayable());
        let (ask, op) = &page;
        send_request(&mut written, &mut pending, 9, if matches!(ask, OutgoingReq::WidgetsPage) { OutgoingReq::WidgetsPage } else { OutgoingReq::ProjectsPage }).await.unwrap();
        assert_eq!(String::from_utf8(written).unwrap().trim_end(), format!(r#"{{"v":4,"id":9,"kind":"req","op":"{op}","payload":{{}}}}"#));
        assert_eq!(pending.len(), 1);

        let answer = |payload| release_page_answer(&page, payload);
        let url = "http://127.0.0.1:1241/abc/index.html";
        assert_eq!(answer(serde_json::json!({ "url": url })), ProjectsPageReply::Granted(url.into()));
        assert_eq!(answer(serde_json::json!({ "url": url, "later": 1 })), ProjectsPageReply::Granted(url.into()));
        assert_eq!(answer(serde_json::json!({ "error": format!("unknown op: {op}") })), ProjectsPageReply::Unsupported);
        let words = "the page is not in this install";
        assert_eq!(answer(serde_json::json!({ "error": words, "code": "page_missing" })), ProjectsPageReply::Refused(words.into()));
        // The unknown-op words for another op, or with another member, are an ordinary refusal.
        for payload in [
            serde_json::json!({ "error": "unknown op: docs.open" }),
            serde_json::json!({ "error": format!("unknown op: {op}"), "code": "io" }),
            serde_json::json!({}),
            serde_json::json!([]),
            serde_json::json!({ "url": 7 }),
        ] {
            assert!(matches!(answer(payload.clone()), ProjectsPageReply::Refused(w) if !w.is_empty()), "{payload}");
        }
    }
    assert!(!OutgoingReq::FeWidgets(Vec::new()).replayable(), "what a connection was told of other computers' widgets ends with it");
}
