use super::*;

#[test]
fn delivery_outcomes_never_turn_uncertainty_into_success() {
    for (result, expected) in [
        (Ok(WakeOutcome::Woke), "sent"),
        (Ok(WakeOutcome::NotFree { reason: "dialog", shape: Shape::default(), draft: Typed::default() }), "not_free"),
        (Ok(WakeOutcome::TypedNoEnter { reason: "wrapped", shape: Shape::default() }), "typed_not_sent"),
        (Ok(WakeOutcome::EnterRefused { detail: "stale".into() }), "typed_not_sent"),
        (Ok(WakeOutcome::Unconfirmed { step: "text", detail: "stale run".into() }), "not_free"),
        (Ok(WakeOutcome::Unconfirmed { step: "enter", detail: "lost answer".into() }), "unknown"),
        (Ok(WakeOutcome::TextUnknown { detail: "lost text answer".into() }), "unknown"),
        (Ok(WakeOutcome::RunChanged), "not_free"),
        (Err(HeadlessError { phase: "record", detail: "timeout".into(), submitted: true }), "unknown"),
        (Err(HeadlessError { phase: "attach", detail: "absent".into(), submitted: false }), "not_free"),
    ] {
        let Tried { outcome, detail, .. } = delivery(result);
        assert_eq!(outcome, expected);
        assert!(!detail.is_empty());
        let frames = answer(42, outcome, &detail);
        assert_eq!(frames.len(), 1);
        let (frame, blob) = &frames[0];
        assert_eq!(frame.id, 42);
        assert_eq!(frame.op, "page.reply");
        assert_eq!(frame.payload, json!({"outcome": expected, "detail": detail}));
        assert!(blob.is_none());
    }
}

/// A refusal at a draft quotes what the box holds, cut and with a direction character replaced, and is still a draft:
/// refused, never held. Any other refusal carries the gate's words alone.
#[test]
fn a_draft_refusal_quotes_the_box_and_is_still_refused() {
    let not_free = |reason, draft: &str| {
        let Tried { outcome, detail, draft, .. } = delivery(Ok(WakeOutcome::NotFree { reason, shape: Shape::default(), draft: draft.to_string().into() }));
        (outcome, with_draft(detail, draft.words()))
    };
    let (outcome, detail) = not_free("cursor not at the prompt", "w");
    assert_eq!((outcome, detail.as_str()), ("not_free", "cursor not at the prompt; the box holds \"w\""));
    assert_eq!(not_free("input not empty", &"a".repeat(50)).1, format!("input not empty; the box holds \"{}\u{2026}\"", "a".repeat(40)));
    assert_eq!(not_free("input not empty", "x\u{202e}y").1, "input not empty; the box holds \"x\u{fffd}y\"");
    assert_eq!(not_free("stop hook running", "w").1, "stop hook running");
    assert_eq!(not_free("cursor not at the prompt", "").1, "cursor not at the prompt");
    let receipt = settle(asked("draft-quote".into(), "ws-draft-quote", Some("")), outcome, detail);
    assert_eq!((receipt.outcome, receipt.detail.as_str()), ("refused", "draft: cursor not at the prompt; the box holds \"w\""));
}

fn asked(request_id: String, row: &str, question: Option<&str>) -> Held {
    Held { request_id, workspace_id: row.into(), handle: "h".into(), line: "[sot-page] a".to_string().into(), question: question.map(String::from), last_attempt: None }
}

/// A line from a widget that its page was told waits is kept at a person's text and at a dialog, and ends as it is typed or its session or
/// handle goes; the first try of one is refused there at once, and so is an answer to a question that waits, whose card says so.
#[test]
fn a_widgets_line_that_waits_ends_only_as_it_is_typed_or_its_session_goes() {
    let once = |row: &str, question, waits: bool, outcome, detail: &str| {
        let mut held = asked(format!("{row}-1"), row, question);
        if waits {
            held.last_attempt = Some(("not_free", "working".into()));
        }
        settle(held, outcome, detail.into()).outcome
    };
    for (n, detail) in ["cursor not at the prompt; the box holds \"w\"", "input not empty", "not in an input box"].into_iter().enumerate() {
        assert_eq!(once(&format!("ws-stays-{n}"), None, true, "not_free", detail), "held", "{detail}");
        assert_eq!(once(&format!("ws-first-{n}"), None, false, "not_free", detail), "refused", "{detail}");
        assert_eq!(once(&format!("ws-answer-{n}"), Some("q?"), true, "not_free", detail), "refused", "{detail}");
    }
    for (outcome, detail, told) in [("not_ready", "the row is not Ready", "held"), ("sent", "typed", "sent"), ("unknown", "lost", "unknown"),
        ("typed_not_sent", "no Enter", "refused"), ("refused", "row_gone", "refused"), ("refused", "handle_changed", "refused")] {
        assert_eq!(once("ws-stays-ends", None, true, outcome, detail), told, "{outcome}: {detail}");
    }
}

/// The lines of a row's widgets wait beside one another, eight of them and no more: the next is refused in words and never told that it waits,
/// and what waits is as it was. An answer to the row's question, and another row's line, take none of their places.
#[test]
fn widgets_lines_wait_beside_one_another_and_one_past_the_bound_is_refused_at_once() {
    let busy = |id: String, row: &str, question| settle(asked(id, row, question), "not_free", "working".into());
    for n in 0..8 {
        assert_eq!(busy(format!("line-{n}"), "ws-bound", None).outcome, "held", "{n}");
    }
    let ninth = busy("line-8".into(), "ws-bound", None);
    assert_eq!((ninth.outcome, ninth.detail.split(';').next()), ("refused", Some("the session has 8 answers from widgets waiting")));
    assert_eq!(busy("beside".into(), "ws-bound-2", None).outcome, "held");
    assert_eq!(busy("the answer".into(), "ws-bound", Some("q?")).outcome, "held");
    let told = |id: &str| receipts().into_iter().find(|r| r.request_id == id).map(|r| r.outcome);
    for n in 0..8 {
        assert_eq!(told(&format!("line-{n}")), Some("held"), "{n}");
    }
    let first = || firsts(all_held().iter().filter(|h| h.workspace_id.starts_with("ws-bound")).cloned().collect()).into_iter().map(|h| h.request_id).collect::<Vec<_>>();
    assert_eq!(first(), ["the answer", "beside"], "a row is offered one at a tick, the answer first");
    settle(asked("the answer".into(), "ws-bound", Some("q?")), "sent", "typed".into());
    assert_eq!(first(), ["line-0", "beside"], "then what came first");
}

/// The log says once why a reply begins to wait and once why it ends, whatever ended it: an answer that a newer one replaced on its first
/// try too. A look that finds it still waiting adds nothing, and what the person's box holds is in no line.
#[test]
fn the_log_says_once_why_a_reply_waits_and_why_it_ends() {
    let log = sot_platform::test_log::capture();
    let look = |id: &str, waited: bool, detail: &str| {
        let mut held = asked(id.into(), "ws-why", Some("q?"));
        held.last_attempt = waited.then(|| ("not_free", "working".into()));
        settle(held, "not_free", detail.into()).outcome
    };
    let told = |id: &str| log.text().lines().filter(|line| line.contains(id)).map(String::from).collect::<Vec<_>>();
    assert_eq!((look("why-newer", false, "working"), look("why-older", false, "working")), ("held", "refused"));
    let older = told("why-older");
    assert!(older.len() == 1 && older[0].contains("outcome=\"refused\"") && older[0].contains("superseded: a newer reply replaced it"), "{older:?}");
    look("why-newer", true, "stop hook running");
    assert_eq!(told("why-newer").len(), 1, "a line for a look that changed nothing");
    look("why-newer", true, "cursor not at the prompt; the box holds \"hunter two\"");
    let newer = told("why-newer");
    assert!(newer.len() == 2 && newer[1].contains("draft: cursor not at the prompt"), "{newer:?}");
    assert!(!log.text().contains("hunter"), "{}", log.text());
}

/// Only a sent answer ends its question: not an unknown outcome, a held one, a refusal, or an answer to no question.
#[test]
fn only_a_sent_answer_ends_its_question() {
    assert_eq!(answered("sent", "q?"), Some(Event::Answered("q?".into())));
    for outcome in ["unknown", "held", "refused", "not_free", "not_ready", "typed_not_sent"] {
        assert_eq!(answered(outcome, "q?"), None, "{outcome}");
    }
    assert_eq!(answered("sent", ""), None, "no question stood when the answer was asked");
}
