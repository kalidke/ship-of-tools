use super::*;
use serde_json::json;

fn req(to: &str) -> CommFileReq {
    CommFileReq { from: "s".into(), to: to.into(), text: "hi".into(), broadcast: false, forwarded: false, expected_row: None }
}

/// A link that answers each offer with `answer(to)`, or never when it gives `None`.
fn serve(links: &Links, host: &str, answer: fn(&str) -> Option<serde_json::Value>) -> tokio::task::JoinHandle<()> {
    let mut link = Some(links.attach(host.to_string()));
    tokio::spawn(async move {
        let mut silent = Vec::new();
        loop {
            let offer = next_offer(&mut link).await;
            assert!(offer.req.forwarded, "an offer is marked forwarded");
            let end = link.as_mut().unwrap();
            let frame = end.request(offer).unwrap();
            assert_eq!(frame.op, op::COMM_FILE);
            let to = frame.payload["to"].as_str().unwrap().to_string();
            match answer(&to) {
                Some(payload) => end.answer(Frame::res(frame.id, op::COMM_FILE, payload)),
                None => silent.push(frame),
            }
        }
    })
}

fn not_here(to: &str) -> Option<serde_json::Value> {
    Some(json!({"error": format!("no box knows that handle: {to}"), "code": "not_here"}))
}

fn files_live(to: &str) -> Option<serde_json::Value> {
    match to {
        "live" => Some(json!({"ok": true})),
        "stale" => Some(json!({"error": "no live session holds @stale", "code": "no_live_session"})),
        _ => not_here(to),
    }
}

const WITHIN: Duration = Duration::from_secs(4);

#[tokio::test]
async fn no_link_attached_is_no_answer() {
    assert_eq!(Links::default().offer(&req("live"), WITHIN).await, None);
}

#[tokio::test]
async fn the_box_that_lists_the_handle_decides() {
    let links = Links::default();
    let _a = serve(&links, "a", not_here);
    let _b = serve(&links, "b", files_live);
    assert_eq!(links.offer(&req("live"), WITHIN).await, Some(Ok(())));
    assert_eq!(
        links.offer(&req("stale"), WITHIN).await,
        Some(Err(("no_live_session".into(), "no live session holds @stale".into())))
    );
    assert_eq!(
        links.offer(&req("nobody"), WITHIN).await,
        Some(Err(("not_here".into(), "no box knows that handle: nobody".into())))
    );
}

#[tokio::test(start_paused = true)]
async fn a_silent_link_is_named_and_an_ok_elsewhere_still_wins() {
    let links = Links::default();
    let _a = serve(&links, "a", |_| None);
    let _b = serve(&links, "b", files_live);
    assert_eq!(links.offer(&req("live"), WITHIN).await, Some(Ok(())));
    assert_eq!(
        links.offer(&req("nobody"), WITHIN).await,
        Some(Err((NO_ANSWER.into(), "the daemon on a did not answer within 4s; @nobody may still be filed".into())))
    );
}

/// A box that slept and came back links again: its old, dead link must not answer for it.
#[tokio::test(start_paused = true)]
async fn a_new_link_from_a_computer_replaces_its_silent_one() {
    let links = Links::default();
    let _stale = serve(&links, "a", |_| None);
    tokio::task::yield_now().await;
    let _fresh = serve(&links, "a", not_here);
    assert_eq!(links.hosts(), ["a"]);
    let verdict = links.offer(&req("nobody"), WITHIN).await.expect("a link is attached");
    assert_eq!(verdict.unwrap_err().0, "not_here");
}

#[tokio::test]
async fn a_dropped_link_leaves_and_its_owed_answers_end() {
    let links = Links::default();
    let mut link = Some(links.attach("a".into()));
    let asking = tokio::spawn({
        let links = links.clone();
        async move { links.offer(&req("live"), WITHIN).await }
    });
    let offer = next_offer(&mut link).await;
    let _frame = link.as_mut().unwrap().request(offer).unwrap();
    assert_eq!(links.hosts(), ["a"], "an attached link is named");
    drop(link);
    assert_eq!(
        asking.await.unwrap(),
        Some(Err((NO_ANSWER.into(), "the daemon on a did not answer within 4s; @live may still be filed".into())))
    );
    assert_eq!(links.offer(&req("live"), WITHIN).await, None, "the dropped link is no longer attached");
}

/// The hub's words for a computer that holds no link: one never linked is told since the daemon started, one whose link
/// ended since then, and one linked again is told no more. A link a newer one of its computer replaced is no end.
#[tokio::test]
async fn the_hub_tells_since_when_a_computer_has_had_no_link() {
    let links = Links::default();
    let missing = ["far".to_string()];
    let never = links.state(&missing).expect("a computer with no link is told").unlinked;
    assert_eq!((never[0].host.as_str(), never[0].daemon_start), ("far", true));
    assert!(never[0].words().starts_with("no link since the hub's daemon started, 20"));
    // A link that ends at a known time.
    links.0.lock().unwrap().ended.insert("far".to_string(), 1_766_243_040);
    let ended = links.state(&missing).unwrap().unlinked;
    assert_eq!(ended[0].words(), "no link since 2025-12-20 15:04 UTC");
    // Linked again: nothing is told.
    let end = links.attach("far".into());
    assert!(links.0.lock().unwrap().ended.is_empty());
    assert_eq!(links.state(&[]), None);
    // Its end is recorded now; a replaced link's end is not one.
    let newer = links.attach("far".into());
    drop(end);
    assert!(links.0.lock().unwrap().ended.is_empty(), "the replaced link's end is no end of the computer's link");
    drop(newer);
    assert!(links.0.lock().unwrap().ended.contains_key("far"));
}

/// A send's reason reads the same words as the status: `(no link since ...)` per computer.
#[tokio::test]
async fn a_send_s_reason_names_each_missing_computer_with_since_when() {
    let links = Links::default();
    links.0.lock().unwrap().ended.insert("ended-box".to_string(), 1_766_243_040);
    assert_eq!(links.unlinked("ended-box").words(), "no link since 2025-12-20 15:04 UTC");
    assert!(links.unlinked("never-box").words().starts_with("no link since the hub's daemon started"));
}

/// A computer's own down link is told with the hub's list, and clears when it is set up again.
#[tokio::test]
async fn a_computers_own_down_link_is_told_and_clears() {
    let links = Links::default();
    assert_eq!(links.state(&[]), None);
    links.link_failed(5);
    links.link_failed(9);
    assert_eq!(links.state(&[]).unwrap().down, Some(sot_protocol::LinkDown { since: 5, tries: 2 }));
    links.link_up();
    assert_eq!(links.state(&[]), None);
}

/// A run of failures counts from its first; a link whose hello was answered ends it, so the next failure starts a new
/// run at its own time; a link that could not be started is down with no try made.
#[tokio::test]
async fn a_run_of_failures_counts_from_its_first_and_an_answered_hello_ends_it() {
    let own = |links: &Links| links.state(&[]).and_then(|s| s.down);
    let links = Links::default();
    links.link_failed(100);
    links.link_failed(130);
    assert_eq!(own(&links), Some(sot_protocol::LinkDown { since: 100, tries: 2 }));
    links.link_up();
    assert_eq!(own(&links), None);
    links.link_failed(200);
    assert_eq!(own(&links), Some(sot_protocol::LinkDown { since: 200, tries: 1 }), "a run ended by an answered hello starts again");
    links.link_not_started(300);
    assert_eq!(own(&links), Some(sot_protocol::LinkDown { since: 300, tries: 0 }));
}
