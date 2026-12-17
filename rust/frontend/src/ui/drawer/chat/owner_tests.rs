use super::*;

fn host() -> HostKey {
    "h".to_string()
}

fn target(channel: &str) -> ChatTarget {
    serde_json::from_value(serde_json::json!({ "row": "repo__box", "workspace": "T1", "channel": channel })).unwrap()
}

fn post_req(text: &str) -> ChatPostReq {
    serde_json::from_value(serde_json::json!({ "target": target("C1"), "kind": "person", "name": "Ada", "text": text })).unwrap()
}

fn status(gap: bool, resync: &[&str]) -> ChatEvt {
    ChatEvt::Status(serde_json::from_value(serde_json::json!({ "service": "running", "gap": gap, "resync": resync })).unwrap())
}

fn record(ts: &str, channel: &str) -> serde_json::Value {
    serde_json::json!({ "workspace": "T1", "channel": channel, "ts": ts, "thread_ts": ts, "author": { "id": "U1", "name": "Ada" },
        "origin": "member", "text": "hi", "reply_count": 0, "files": [] })
}

fn ts(s: &str) -> Ts {
    Ts::parse(s).unwrap()
}

fn page(records: &[&str], next: Option<&str>) -> ChatReply<ChatHistoryRes> {
    let records: Vec<_> = records.iter().map(|t| record(t, "C1")).collect();
    ChatReply::Done(serde_json::from_value(serde_json::json!({ "records": records, "next": next })).unwrap())
}

fn watched(state: ChatWatchState) -> ChatEvt {
    ChatEvt::Watched { target: target("C1"), reply: ChatReply::Done(ChatWatchRes { state }) }
}

fn history_req(out: &[Out]) -> ChatHistoryReq {
    match out {
        [(_, OutgoingReq::ChatHistory { req })] => req.clone(),
        other => panic!("one history read expected, got {} requests", other.len()),
    }
}

fn is_watch(out: &[Out]) -> bool {
    matches!(out, [(_, OutgoingReq::ChatWatch { .. })])
}

fn fill(o: &ChatOwner) -> Fill {
    o.watch.as_ref().unwrap().fill
}

/// A connected, watched owner whose snapshot holds `held`, read whole: `Complete`, with no attempt counted.
fn complete_with(now: Instant, held: &[&str]) -> ChatOwner {
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, now);
    assert!(is_watch(&o.watch(host(), target("C1"), now)));
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    assert!(o.on_evt(&host(), ChatEvt::History { req, reply: page(held, None) }, now).is_empty());
    assert_eq!(fill(&o), Fill::Complete);
    o
}

fn complete(now: Instant) -> ChatOwner {
    complete_with(now, &[])
}

/// The loss rule: a lost chat bus marks the watched state incomplete and watches again; the read follows the watch's
/// `complete` reply; a lost bus of another kind says nothing about the chat.
#[test]
fn a_lost_chat_bus_marks_the_state_incomplete_and_watches_again() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    let mut o = complete(t0);
    assert!(o.on_bus_lost(&host(), "file.changed", now).is_empty());
    assert_eq!(fill(&o), Fill::Complete);
    assert!(is_watch(&o.on_bus_lost(&host(), "chat.changed", now)));
    assert_eq!(fill(&o), Fill::Needed);
    history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    assert_eq!(fill(&o), Fill::Reading);
}

/// Rule 1: a post goes out only after the last one's reply.
#[test]
fn a_post_is_sent_only_after_the_last_ones_reply() {
    let mut o = complete(Instant::now());
    assert!(o.post(host(), Posting::Text(post_req("one"))).is_some());
    assert!(o.post(host(), Posting::Text(post_req("two"))).is_none(), "the first has no reply yet");
    let reply = ChatReply::Done(ChatPostRes::Posted { ts: ts("1700000000.000100"), unlinked: Vec::new(), mentioned: Vec::new() });
    o.on_evt(&host(), ChatEvt::Posted { req: post_req("one"), reply }, Instant::now());
    assert!(matches!(o.report, Some(PostShown::Posted(..))));
    assert!(o.post(host(), Posting::Text(post_req("two"))).is_some());
}

/// The wait after a watch sent when the recovery was `age` old, restated for the tests: a quarter of the age, within
/// `SHORT_PACE` and `PACE`.
fn pace_after(age: Duration) -> Duration {
    (age / 4).clamp(SHORT_PACE, PACE)
}

/// Rule 2: a status that lists the channel is answered by a watch, never by a read of its own; losses within the pace send
/// nothing, and a watch that stays pending is sent again on the pace, which grows with the recovery's age to `PACE`
/// (the gap is `a_gap_comes_only_after_...`).
#[test]
fn a_status_is_answered_by_a_paced_watch() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    let began = t0 + PACE;
    let mut now = began;
    assert!(is_watch(&o.on_evt(&host(), status(true, &["C1"]), now)));
    assert!(o.on_evt(&host(), status(true, &["C1"]), now).is_empty(), "inside the pace");
    assert!(o.on_evt(&host(), watched(ChatWatchState::Pending), now).is_empty(), "a pending watch starts no read");
    while pace_after(now.duration_since(began)) < PACE {
        let pace = pace_after(now.duration_since(began));
        assert!(o.tick(now + pace - Duration::from_millis(1)).is_empty());
        now += pace;
        assert!(is_watch(&o.tick(now)), "an ask at {:?}", now.duration_since(began));
        assert!(o.on_evt(&host(), watched(ChatWatchState::Pending), now).is_empty());
    }
    // The last ask was at least 20 s into the recovery: the window is spent, and the next turn finds the gap.
    assert!(o.tick(now + PACE - Duration::from_millis(1)).is_empty());
    assert!(o.tick(now + PACE).is_empty());
    assert_eq!(gap_of(&o), Some(None));
}

/// After a `pending` answer the watch is asked again after a quarter of the recovery's age then (at least `SHORT_PACE`), until
/// that is `PACE`, and the owner says a frame is wanted until the last such ask has gone, so an idle window is woken for each.
/// A watch that is complete, or whose reply is awaited, wants none.
#[test]
fn a_pending_watch_is_asked_again_soon_and_the_window_is_woken() {
    let t0 = Instant::now();
    assert_eq!(complete(t0).next_ask(), None, "a complete watch names no ask though its last try is young");
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert_eq!(o.next_ask(), None, "nothing watched");
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    assert_eq!(o.next_ask(), None, "the first ask's reply is awaited: its event wakes the window");
    o.on_evt(&host(), watched(ChatWatchState::Pending), t0 + Duration::from_millis(20));
    assert_eq!(o.next_ask(), Some(t0 + SHORT_PACE), "the window is woken for the second ask");
    assert!(o.tick(t0 + SHORT_PACE - Duration::from_millis(1)).is_empty());
    let mut at = t0;
    while pace_after(at.duration_since(t0)) < PACE {
        let next = at + pace_after(at.duration_since(t0));
        assert_eq!(o.next_ask(), Some(next), "the window is woken for each ask, at {:?}", at.duration_since(t0));
        assert!(is_watch(&o.tick(next)));
        at = next;
        o.on_evt(&host(), watched(ChatWatchState::Pending), at);
    }
    assert_eq!(o.next_ask(), None, "from the ask after which the pace is PACE nothing wakes the window");
    assert!(o.tick(at + PACE - Duration::from_millis(1)).is_empty());
    assert!(o.tick(at + PACE).is_empty(), "the window is spent");
    assert_eq!(gap_of(&o), Some(None));
    history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), at + PACE + Duration::from_secs(1)));
    assert_eq!(o.next_ask(), None, "a read in flight wants no ask");
}

/// The wait does not depend on how long the snapshot takes: a snapshot the daemon holds `held` after the first watch is read
/// within the larger of `SHORT_PACE` and a quarter of `held` (and the 1 ms of the steps here), from 100 ms to 15 s. (Today's
/// 300 ms case read at 1,000 ms; a step to `PACE` at 2 s would read 2,001 ms at 7,000.) Seven cases of at most 21,000 steps.
#[test]
fn a_snapshot_is_read_within_a_quarter_of_the_time_the_daemon_took_to_hold_it() {
    let mut late = Vec::new();
    for held_ms in [100u64, 300, 600, 1200, 2001, 5000, 15000] {
        let t0 = Instant::now();
        let mut o = ChatOwner::default();
        o.on_connection(&host(), true, t0);
        let mut out = o.watch(host(), target("C1"), t0);
        let mut read = None;
        for ms in 0..=held_ms + 6000 {
            let now = t0 + Duration::from_millis(ms);
            if ms > 0 {
                out = o.tick(now);
            }
            if is_watch(&out) {
                let state = if ms >= held_ms { ChatWatchState::Complete } else { ChatWatchState::Pending };
                out = o.on_evt(&host(), watched(state), now);
            }
            if matches!(out.as_slice(), [(_, OutgoingReq::ChatHistory { .. })]) {
                read = Some(ms);
                break;
            }
        }
        let bound = 100.max(held_ms / 4) + 1;
        match read {
            Some(read) if read >= held_ms && read - held_ms <= bound => {}
            other => late.push(format!("held at {held_ms} ms, read at {other:?}, bound {bound}")),
        }
    }
    assert!(late.is_empty(), "{late:?}");
}

/// The instants of a watch's asks, in microseconds from the first, while the pace is under `PACE`: after each reply `answer`
/// gives (the watch itself answered, or the read it started), the next ask is when `next_ask` says.
fn ask_instants(answer: impl Fn(&mut ChatOwner, Instant)) -> Vec<u128> {
    let t0 = Instant::now();
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    answer(&mut o, t0);
    let mut instants = vec![0];
    while let Some(at) = o.next_ask() {
        assert!(is_watch(&o.tick(at)), "an ask at {:?}", at.duration_since(t0));
        instants.push(at.duration_since(t0).as_micros());
        answer(&mut o, at);
    }
    instants
}

/// An `unavailable` answer (the service starting) and a snapshot read the daemon refused are asked on the same schedule as
/// a pending watch: at 100 ms steps for the first 400 ms, then each after a quarter of the recovery's age; 12 asks in the
/// first 2 s and 23 to the 20 s window (the last after 17.8 s, at 22.2 s).
#[test]
fn unavailable_and_a_refused_read_are_asked_on_the_pending_schedule() {
    let unavailable = ask_instants(|o, at| {
        o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Refused(ChatCode::Unavailable) }, at);
    });
    let refused_read = ask_instants(|o, at| {
        let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), at));
        o.on_evt(&host(), ChatEvt::History { req, reply: ChatReply::Refused(ChatCode::Busy) }, at);
    });
    let pending = ask_instants(|o, at| {
        o.on_evt(&host(), watched(ChatWatchState::Pending), at);
    });
    assert_eq!(unavailable, pending);
    assert_eq!(refused_read, pending);
    let first_two_seconds: Vec<_> = pending.iter().copied().filter(|us| *us <= 2_000_000).collect();
    assert_eq!(first_two_seconds, [0, 100_000, 200_000, 300_000, 400_000, 500_000, 625_000, 781_250, 976_562, 1_220_703, 1_525_878, 1_907_348]);
    assert_eq!(pending.len(), 23, "asks to the window's end");
    assert!(pending[22] >= 20_000_000 && pending[21] < 20_000_000);
}

/// Never two asks in flight for one watch: nothing goes while the last ask has no reply, the next goes at once when the
/// reply comes (the pace has passed), and a reply that never comes is asked past after `PACE`.
#[test]
fn a_watch_is_not_asked_again_while_its_reply_is_awaited() {
    let t0 = Instant::now();
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    for ms in (10..1000).step_by(10) {
        assert!(o.tick(t0 + Duration::from_millis(ms)).is_empty(), "no second ask at {ms} ms with the first unanswered");
    }
    let slow = t0 + Duration::from_secs(1);
    assert!(is_watch(&o.on_evt(&host(), watched(ChatWatchState::Pending), slow)), "the reply came, the pace had passed: the next ask goes");
    assert!(o.tick(slow + Duration::from_millis(500)).is_empty(), "and that one is awaited too");
    assert!(is_watch(&o.tick(slow + PACE)), "a reply that never comes does not end the asks");
}

/// A late reply for another channel, or for the same channel on another link, is not the answer to the ask in flight: that
/// ask stays awaited. (One for an earlier watch of the same channel cannot be told apart: the contract states the limit.)
#[test]
fn a_late_reply_of_another_channel_or_link_leaves_the_ask_awaited() {
    let t0 = Instant::now();
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    let other_channel = ChatEvt::Watched { target: target("C2"), reply: ChatReply::Done(ChatWatchRes { state: ChatWatchState::Pending }) };
    assert!(o.on_evt(&host(), other_channel, t0 + Duration::from_millis(150)).is_empty());
    assert!(o.on_evt(&"other".to_string(), watched(ChatWatchState::Pending), t0 + Duration::from_millis(160)).is_empty());
    assert!(o.tick(t0 + Duration::from_millis(300)).is_empty(), "the ask is still awaited");
    assert_eq!(o.next_ask(), None, "and names no instant");
    assert!(is_watch(&o.on_evt(&host(), watched(ChatWatchState::Pending), t0 + Duration::from_millis(400))), "its own reply frees it");
}

/// Rule 3: a status entry for another channel, a bare gap flag, or any status once nothing is watched starts nothing.
#[test]
fn a_status_entry_for_an_unwatched_channel_is_ignored() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    let mut o = complete(t0);
    assert!(o.on_evt(&host(), status(false, &["C2"]), now).is_empty());
    assert!(o.on_evt(&host(), status(true, &["C2"]), now).is_empty(), "the gap flag alone says nothing about this channel");
    assert_eq!(fill(&o), Fill::Complete);
    assert!(is_watch(&o.on_evt(&host(), status(false, &["C1"]), now)));
    o.watch = None;
    assert!(o.on_evt(&host(), status(false, &["C1"]), now).is_empty());
}

/// Rule 4: the unsupported state is per reply, and the connection coming back clears it.
#[test]
fn the_unsupported_state_clears_when_the_connection_comes_back() {
    let now = Instant::now();
    let mut o = complete(now);
    o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Unsupported }, now);
    assert!(o.unsupported.contains(&host()));
    o.on_connection(&host(), false, now);
    assert!(o.unsupported.contains(&host()), "a lost link does not clear it");
    o.on_connection(&host(), true, now);
    assert!(o.unsupported.is_empty());
}

/// Rule 5: two replies to one queued read apply once.
#[test]
fn a_second_reply_to_one_read_is_not_applied() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    o.on_evt(&host(), ChatEvt::History { req: req.clone(), reply: page(&[], None) }, t0 + PACE);
    assert_eq!(fill(&o), Fill::Complete);
    o.watch.as_mut().unwrap().fill = Fill::Needed;
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&[], None) }, t0 + PACE);
    assert_eq!(fill(&o), Fill::Needed, "the second reply found no read in flight");
}

/// Rule 6: a chat event that did not parse is a gap to watch again from, not silence.
#[test]
fn an_unreadable_chat_event_watches_again() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    assert!(o.on_evt(&"other".to_string(), ChatEvt::Unreadable, t0 + PACE).is_empty(), "another link's loss is not this watch's");
    assert!(is_watch(&o.on_evt(&host(), ChatEvt::Unreadable, t0 + PACE)));
}

/// Rule 7: a post waiting when its link ends is unknown (it may exist); one never written is refused, not unknown.
#[test]
fn a_post_is_unknown_only_when_it_may_exist() {
    let now = Instant::now();
    let mut o = complete(now);
    assert!(o.post(host(), Posting::Text(post_req("one"))).is_some());
    o.on_connection(&host(), false, now);
    assert_eq!(o.report, Some(PostShown::Unknown), "written, and the link ended before its reply");
    assert!(o.post(host(), Posting::Text(post_req("two"))).is_none());
    assert_eq!(o.report, Some(PostShown::Refused(ChatCode::Unavailable)), "never written");
}

/// A post refused locally (the connection's hello did not say the daemon posts plain text) was never written: it reads as
/// not posted, frees the post slot, and a notice for another post changes nothing.
#[test]
fn a_post_not_sent_reads_as_outdated_and_frees_the_slot() {
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, Instant::now());
    assert!(o.post(host(), Posting::Text(post_req("one"))).is_some());
    o.on_evt(&host(), ChatEvt::PostNotSent { req: post_req("other") }, Instant::now());
    assert!(o.posting.is_some() && o.report.is_none(), "a notice for another post clears nothing");
    o.on_evt(&"b".to_string(), ChatEvt::PostNotSent { req: post_req("one") }, Instant::now());
    assert!(o.posting.is_some() && o.report.is_none(), "a notice from another host clears nothing");
    o.on_evt(&host(), ChatEvt::PostNotSent { req: post_req("one") }, Instant::now());
    assert_eq!(o.report, Some(PostShown::Outdated));
    assert!(o.posting.is_none());
    assert!(o.post(host(), Posting::Text(post_req("two"))).is_some());
}

/// Every post reply reads as what it proves, and a reply for another request changes nothing.
#[test]
fn a_posts_outcome_reads_as_the_reply_proves() {
    let cases: Vec<(ChatReply<ChatPostRes>, PostShown)> = vec![
        (ChatReply::Done(ChatPostRes::Posted { ts: ts("1700000000.000100"), unlinked: Vec::new(), mentioned: Vec::new() }), PostShown::Posted(Vec::new(), Vec::new())),
        (ChatReply::Done(ChatPostRes::Refused { code: ChatCode::Busy }), PostShown::Refused(ChatCode::Busy)),
        (ChatReply::Done(ChatPostRes::Limited { retry_after_secs: 30, assumed: true }), PostShown::Limited(30, true)),
        (ChatReply::Done(ChatPostRes::Unknown), PostShown::Unknown),
        (ChatReply::Unsupported, PostShown::Refused(ChatCode::Unavailable)),
    ];
    for (reply, want) in cases {
        let mut o = complete(Instant::now());
        o.post(host(), Posting::Text(post_req("one")));
        o.on_evt(&host(), ChatEvt::Posted { req: post_req("other"), reply: ChatReply::Done(ChatPostRes::Posted { ts: ts("1.000001"), unlinked: Vec::new(), mentioned: Vec::new() }) }, Instant::now());
        assert!(o.posting.is_some() && o.report.is_none(), "a reply for another post clears nothing");
        o.on_evt(&host(), ChatEvt::Posted { req: post_req("one"), reply }, Instant::now());
        assert_eq!(o.report, Some(want));
        assert!(o.posting.is_none());
        assert_eq!(o.unsupported.contains(&host()), matches!(o.report, Some(PostShown::Refused(ChatCode::Unavailable))));
    }
}

/// A snapshot replaces what was held: a record deleted during the loss is gone, and a first page with an older-history
/// cursor is a whole snapshot.
#[test]
fn a_snapshot_replaces_the_held_records_and_a_next_cursor_is_not_a_gap() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["1.000001", "2.000001"]);
    assert_eq!(o.watch.as_ref().unwrap().records.len(), 2);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&["1.000001"], Some("older")) }, t0 + PACE);
    assert_eq!(fill(&o), Fill::Complete);
    assert_eq!(o.watch.as_ref().unwrap().records.keys().collect::<Vec<_>>(), [&ts("1.000001")]);
}

/// The reply of a read a loss outdated merges nothing and does not make the state whole.
#[test]
fn the_late_reply_of_a_stale_read_leaves_the_state_needed() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    assert!(o.on_evt(&host(), status(false, &["C1"]), t0 + PACE * 2).is_empty(), "the read in flight is the only one");
    let late = o.on_evt(&host(), ChatEvt::History { req, reply: page(&["3.000001"], None) }, t0 + PACE * 2);
    assert_eq!(fill(&o), Fill::Needed);
    assert!(o.watch.as_ref().unwrap().records.is_empty());
    assert!(is_watch(&late), "the next step is a watch, never a second read beside it");
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE * 2));
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&["4.000001"], None) }, t0 + PACE * 2);
    assert_eq!(fill(&o), Fill::Complete, "the next read is not outdated");
    assert_eq!(o.watch.as_ref().unwrap().records.len(), 1);
}

/// A refused watch is a shown gap, and a duplicate `complete` reply starts no second read.
#[test]
fn a_refused_watch_is_a_gap_and_a_duplicate_reply_starts_no_read() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    assert!(o.on_evt(&host(), watched(ChatWatchState::Complete), t0).is_empty(), "the state needs no read");
    o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Refused(ChatCode::Busy) }, t0);
    assert_eq!(fill(&o), Fill::Complete, "a late reply to a watch the state no longer waits on changes nothing");
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Refused(ChatCode::Busy) }, t0 + PACE);
    assert_eq!(fill(&o), Fill::Gap(Some(ChatCode::Busy)));
    assert!(o.tick(t0 + PACE * 3).is_empty());
}

/// `chat.changed` for the watched channel puts and deletes records; another channel's is ignored.
#[test]
fn changed_events_put_and_delete_the_watched_channels_records() {
    let now = Instant::now();
    let mut o = complete_with(now, &["1.000001"]);
    let changed = |channel: &str, put: &[&str], deleted: &[&str]| {
        let put: Vec<_> = put.iter().map(|t| record(t, channel)).collect();
        ChatEvt::Changed(serde_json::from_value(serde_json::json!({ "workspace": "T1", "channel": channel, "put": put, "deleted": deleted })).unwrap())
    };
    o.on_evt(&host(), changed("C1", &["2.000001"], &[]), now);
    o.on_evt(&host(), changed("C2", &["3.000001"], &["1.000001"]), now);
    assert_eq!(o.watch.as_ref().unwrap().records.len(), 2, "C2's event changed nothing");
    o.on_evt(&host(), changed("C1", &[], &["1.000001"]), now);
    let w = o.watch.as_ref().unwrap();
    assert_eq!(w.records.len(), 2, "the delete leaves a tombstone");
    assert!(deleted(&o, &ts("1.000001")) && !deleted(&o, &ts("2.000001")));
    assert!(w.records[&ts("1.000001")].0.text.is_empty() && w.records[&ts("2.000001")].0.text == "hi");
}

fn stopped() -> ChatEvt {
    ChatEvt::Status(serde_json::from_value(serde_json::json!({ "service": "stopped", "gap": false, "resync": [] })).unwrap())
}

/// The last watch attempt gets its full pace to be answered: a `complete` reply that crosses the link after the window's
/// last watch still ends complete, and the gap comes one pace after that send.
#[test]
fn a_slow_last_watch_still_ends_complete() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    let mut now = t0 + PACE;
    assert!(is_watch(&o.on_evt(&host(), status(false, &["C1"]), now)));
    o.on_evt(&host(), watched(ChatWatchState::Pending), now);
    for ms in [100, 5100, 10100, 15100, 20100] {
        now = t0 + PACE + Duration::from_millis(ms);
        assert!(is_watch(&o.tick(now)));
    }
    assert!(o.tick(now + Duration::from_millis(16)).is_empty());
    assert_eq!(fill(&o), Fill::Needed);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now + Duration::from_millis(100)));
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&[], None) }, now + Duration::from_millis(200));
    assert_eq!(fill(&o), Fill::Complete);
}

/// A `chat.changed` that came while the read was in flight is newer than its snapshot and wins over it.
#[test]
fn a_change_during_the_read_is_kept_over_the_older_snapshot() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["1.000001"]);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    let changed = serde_json::json!({ "workspace": "T1", "channel": "C1", "put": [record("3.000001", "C1")], "deleted": ["1.000001"] });
    o.on_evt(&host(), ChatEvt::Changed(serde_json::from_value(changed).unwrap()), t0 + PACE);
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&["1.000001", "2.000001"], None) }, t0 + PACE);
    let mut held: Vec<_> = o.watch.as_ref().unwrap().records.keys().cloned().collect();
    held.sort_by_key(|t| String::from(t.clone()));
    assert_eq!(held, [ts("1.000001"), ts("2.000001"), ts("3.000001")], "1 is a tombstone");
    assert!(deleted(&o, &ts("1.000001")));
    assert!(o.watch.as_ref().unwrap().overlay.is_empty());
}

/// The link going and returning starts the watch over: nothing is sent while it is down, one watch when it is up, and no
/// gap, outdated read or old attempt count survives it.
#[test]
fn the_link_returning_starts_the_watch_over() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Refused(ChatCode::Busy) }, t0 + PACE);
    assert_eq!(fill(&o), Fill::Gap(Some(ChatCode::Busy)));
    assert!(o.on_evt(&host(), status(false, &["C1"]), t0 + PACE * 2).is_empty(), "a gap ends with the link, not a status");
    assert_eq!(fill(&o), Fill::Gap(Some(ChatCode::Busy)));
    assert!(o.on_connection(&host(), false, t0 + PACE * 2).is_empty());
    assert!(o.tick(t0 + PACE * 9).is_empty(), "no send while the link is down");
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE * 9)));
    assert_eq!(fill(&o), Fill::Needed);
    assert_eq!(o.watch.as_ref().unwrap().began, t0 + PACE * 9, "the recovery started over");
    history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE * 9));

    let mut o = complete(t0);
    o.on_connection(&host(), false, t0);
    assert!(is_watch(&o.on_connection(&host(), true, t0)), "a registration does not outlive the link");

    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    assert!(o.watch.as_ref().unwrap().stale);
    o.on_connection(&host(), false, t0 + PACE);
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE)), "the read in flight died with the link");
    assert!(!o.watch.as_ref().unwrap().stale);
    history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
}

/// A refused read goes back to the watch on the pace, not to another read at once, and the next read is not outdated.
#[test]
fn a_refused_read_goes_back_to_the_watch_on_the_pace() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    let refused = ChatReply::Refused(ChatCode::Busy);
    assert!(o.on_evt(&host(), ChatEvt::History { req, reply: refused }, t0 + PACE).is_empty());
    assert_eq!(fill(&o), Fill::Needed);
    assert!(is_watch(&o.tick(t0 + PACE * 2)));
}

/// An older daemon's unknown-op answer, to a watch, a read or a post, stops the sends; the state stays needed, not gap.
#[test]
fn an_unsupported_answer_stops_the_sends_for_every_op() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Unsupported }, t0 + PACE);
    assert!(o.tick(t0 + PACE * 20).is_empty());
    assert_eq!(fill(&o), Fill::Needed);

    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    o.on_evt(&host(), ChatEvt::History { req, reply: ChatReply::Unsupported }, t0 + PACE);
    assert!(o.unsupported.contains(&host()));
    assert!(o.tick(t0 + PACE * 20).is_empty());
}

/// A service that is not running sends the watched channel to watch again.
#[test]
fn a_stopped_service_watches_again() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    assert!(is_watch(&o.on_evt(&host(), stopped(), t0 + PACE)));
}

/// An event, reply or status for another link, workspace or channel changes nothing, and the late reply of one channel's
/// read never fills another's.
#[test]
fn what_is_for_another_link_or_channel_changes_nothing() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    let other = "other".to_string();
    let mut o = complete_with(t0, &["1.000001"]);
    let put = |ws: &str, ch: &str| {
        let body = serde_json::json!({ "workspace": ws, "channel": ch, "put": [record("9.000001", ch)], "deleted": ["1.000001"] });
        ChatEvt::Changed(serde_json::from_value(body).unwrap())
    };
    assert!(o.on_evt(&other, put("T1", "C1"), now).is_empty());
    assert!(o.on_evt(&host(), put("T2", "C1"), now).is_empty());
    assert!(o.on_evt(&other, status(false, &["C1"]), now).is_empty());
    assert!(o.on_bus_lost(&other, "chat.changed", now).is_empty());
    assert!(o.on_connection(&other, false, now).is_empty());
    assert_eq!(fill(&o), Fill::Complete);
    assert_eq!(o.watch.as_ref().unwrap().records.keys().collect::<Vec<_>>(), [&ts("1.000001")]);
    o.on_evt(&host(), status(false, &["C1"]), now);
    assert!(o.on_evt(&other, watched(ChatWatchState::Complete), now).is_empty(), "another link's watch reply");
    let c2 = ChatEvt::Watched { target: target("C2"), reply: ChatReply::Done(ChatWatchRes { state: ChatWatchState::Complete }) };
    assert!(o.on_evt(&host(), c2, now).is_empty(), "another channel's watch reply");
    let c1_read = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    assert!(o.on_evt(&other, ChatEvt::History { req: c1_read.clone(), reply: page(&[], None) }, now).is_empty());
    assert_eq!(fill(&o), Fill::Reading, "another link's read reply");
    let out = o.watch(host(), target("C2"), now + PACE);
    assert!(matches!(out.as_slice(), [(_, OutgoingReq::ChatUnwatch { .. }), (_, OutgoingReq::ChatWatch { .. })]), "{}", out.len());
    let c2 = ChatEvt::Watched { target: target("C2"), reply: ChatReply::Done(ChatWatchRes { state: ChatWatchState::Complete }) };
    history_req(&o.on_evt(&host(), c2, now + PACE));
    o.on_evt(&host(), ChatEvt::History { req: c1_read, reply: page(&["5.000001"], None) }, now + PACE);
    assert_eq!(fill(&o), Fill::Reading, "C1's late reply is not C2's read");
    assert!(o.watch.as_ref().unwrap().records.is_empty());
}

fn record_with(ts: &str, thread_ts: &str, channel: &str, text: &str) -> serde_json::Value {
    let mut r = record(ts, channel);
    r["thread_ts"] = thread_ts.into();
    r["text"] = text.into();
    r
}

fn snapshot(records: Vec<serde_json::Value>) -> ChatReply<ChatHistoryRes> {
    ChatReply::Done(serde_json::from_value(serde_json::json!({ "records": records, "next": null })).unwrap())
}

/// A snapshot that is not the whole channel: older history follows.
fn snapshot_with_next(records: Vec<serde_json::Value>) -> ChatReply<ChatHistoryRes> {
    ChatReply::Done(serde_json::from_value(serde_json::json!({ "records": records, "next": "older" })).unwrap())
}

fn changed(put: Vec<serde_json::Value>) -> ChatEvt {
    ChatEvt::Changed(serde_json::from_value(serde_json::json!({ "workspace": "T1", "channel": "C1", "put": put, "deleted": [] })).unwrap())
}

fn text_of(o: &ChatOwner, t: &str) -> String {
    o.watch.as_ref().unwrap().records[&ts(t)].0.text.clone()
}

/// The daemon answers a watch from its published state when the watch arrives and never says later that a snapshot
/// completed, so a `Gap` is asked again every minute, with no cap, and a `complete` reply ends it. The ticks inside the
/// minute send nothing.
#[test]
fn a_gap_is_asked_again_every_minute_and_a_complete_reply_ends_it() {
    let t0 = Instant::now();
    let pending = || watched(ChatWatchState::Pending);
    // A snapshot slower than the window, told by a status; the gap, then the minute's watch succeeds.
    let mut o = complete(t0);
    let mut now = t0 + PACE;
    assert!(is_watch(&o.on_evt(&host(), status(true, &["C1"]), now)));
    o.on_evt(&host(), pending(), now);
    let begun = now;
    for s in [1, 6, 11, 16, 21] {
        now = begun + Duration::from_secs(s);
        assert!(is_watch(&o.tick(now)));
        o.on_evt(&host(), pending(), now);
    }
    assert!(o.tick(now + PACE).is_empty());
    assert_eq!(fill(&o), Fill::Gap(None));
    assert!(o.tick(now + GAP_PACE - PACE * 2).is_empty(), "inside the minute");
    let late = now + GAP_PACE;
    assert!(is_watch(&o.tick(late)));
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), late));
    assert_eq!(req.limit, MAX_PAGE, "the daemon's snapshot size");
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&[], None) }, late);
    assert_eq!(fill(&o), Fill::Complete);

    // One snapshot slower than three paces: only ticks, every reply pending, a refusal stays a gap, and no cap.
    let mut o = complete(t0);
    let mut now = t0 + PACE;
    assert!(is_watch(&o.on_evt(&host(), status(true, &["C1"]), now)));
    o.on_evt(&host(), pending(), now);
    let begun = now;
    for s in [1, 6, 11, 16, 21] {
        now = begun + Duration::from_secs(s);
        assert!(is_watch(&o.tick(now)));
    }
    o.tick(now + PACE);
    assert_eq!(fill(&o), Fill::Gap(None));
    let mut at = now;
    for _ in 0..5 {
        at += GAP_PACE;
        assert!(is_watch(&o.tick(at)), "no cap in a gap");
        assert!(o.tick(at + PACE).is_empty());
        o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Refused(ChatCode::Busy) }, at);
        assert_eq!(fill(&o), Fill::Gap(Some(ChatCode::Busy)), "a refusal stays a gap");
    }
    at += GAP_PACE;
    assert!(is_watch(&o.tick(at)));
    history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), at));
    assert_eq!(fill(&o), Fill::Reading);
}

/// The snapshot keeps the channel's top-level messages, as the daemon's model does (it never sends an edit or delete for a
/// thread reply sent to the channel); an edit of a record older than every held one is not added, a hole otherwise.
#[test]
fn the_owner_holds_only_what_the_daemon_tracks() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    let reply = snapshot_with_next(vec![
        record_with("10.000001", "10.000001", "C1", "top"),
        record_with("11.000001", "9.000001", "C1", "a thread reply sent to the channel"),
        record_with("12.000001", "12.000001", "C2", "another channel"),
    ]);
    o.on_evt(&host(), ChatEvt::History { req, reply }, t0 + PACE);
    assert_eq!(o.watch.as_ref().unwrap().records.keys().collect::<Vec<_>>(), [&ts("10.000001")]);

    o.on_evt(&host(), changed(vec![record_with("2.000001", "2.000001", "C1", "edited below the page")]), t0 + PACE);
    assert_eq!(o.watch.as_ref().unwrap().records.len(), 1, "older than every held one");
    o.on_evt(&host(), changed(vec![record_with("10.000001", "10.000001", "C1", "edited")]), t0 + PACE);
    o.on_evt(&host(), changed(vec![record_with("9.000001", "9.000001", "C1", "new, older than 10 by a digit")]), t0 + PACE);
    assert_eq!(text_of(&o, "10.000001"), "edited", "an edit of a held record replaces it");
    assert_eq!(o.watch.as_ref().unwrap().records.len(), 1, "9 is below 10 whatever its length");
    o.on_evt(&host(), changed(vec![record_with("100.000001", "100.000001", "C1", "newest")]), t0 + PACE);
    assert_eq!(o.watch.as_ref().unwrap().records.len(), 2, "a newer record is added");
}

/// The same host and target watched again is nothing; the same channel on the same host is a watch alone, since the
/// daemon's watch replaces the connection's earlier one and an unwatch would let it drop the channel.
#[test]
fn watching_again_sends_only_what_changes() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    assert!(o.watch(host(), target("C1"), t0).is_empty(), "unchanged");
    assert_eq!(fill(&o), Fill::Complete, "and the state is kept");
    let mut other_row = target("C1");
    other_row.row = "other__box".into();
    assert!(is_watch(&o.watch(host(), other_row, t0)), "same channel: the watch alone");
    let out = o.watch("other".to_string(), target("C1"), t0);
    assert!(matches!(out.as_slice(), [(_, OutgoingReq::ChatUnwatch { .. })]), "another host: the old host is released (the new one is not connected)");
}

/// The events kept over a snapshot are those of the read in flight: one from before a refused read, a link loss or with no
/// read at all never covers a newer snapshot. While the link is down the state is not whole.
#[test]
fn only_the_events_of_the_read_in_flight_cover_a_snapshot() {
    let t0 = Instant::now();
    let event = || changed(vec![record_with("5.000001", "5.000001", "C1", "event")]);
    let newer = || snapshot(vec![record_with("5.000001", "5.000001", "C1", "snapshot")]);

    // A change during a read, then the read is refused; the next snapshot wins.
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    o.on_evt(&host(), event(), t0 + PACE);
    o.on_evt(&host(), ChatEvt::History { req, reply: ChatReply::Refused(ChatCode::Busy) }, t0 + PACE);
    assert!(is_watch(&o.tick(t0 + PACE * 2)));
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE * 2));
    o.on_evt(&host(), ChatEvt::History { req, reply: newer() }, t0 + PACE * 2);
    assert_eq!(text_of(&o, "5.000001"), "snapshot");

    let mut down = complete(t0);
    down.on_connection(&host(), false, t0);
    assert_ne!(fill(&down), Fill::Complete, "a whole state does not stay whole over a dead link");

    // A change during a read, then the link flaps; the newer snapshot wins, and the state is not whole while it is down.
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    o.on_evt(&host(), event(), t0 + PACE);
    o.on_connection(&host(), false, t0 + PACE);
    assert_ne!(fill(&o), Fill::Complete, "the link is down");
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE)));
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    o.on_evt(&host(), ChatEvt::History { req, reply: newer() }, t0 + PACE);
    assert_eq!(text_of(&o, "5.000001"), "snapshot");

    // A change with no read in flight is not kept for the next one.
    let mut o = complete(t0);
    o.on_evt(&host(), event(), t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    o.on_evt(&host(), ChatEvt::History { req, reply: newer() }, t0 + PACE);
    assert_eq!(text_of(&o, "5.000001"), "snapshot");
}

/// A post reply from another host, equal in value, answers nothing.
#[test]
fn a_post_reply_from_another_host_answers_nothing() {
    let now = Instant::now();
    let mut o = complete(now);
    assert!(o.post(host(), Posting::Text(post_req("one"))).is_some());
    let reply = ChatReply::Done(ChatPostRes::Posted { ts: ts("1700000000.000100"), unlinked: Vec::new(), mentioned: Vec::new() });
    o.on_evt(&"other".to_string(), ChatEvt::Posted { req: post_req("one"), reply }, now);
    assert!(o.posting.is_some() && o.report.is_none());
}

/// Whether the held record at `t` is flagged deleted.
fn deleted(o: &ChatOwner, t: &Ts) -> bool {
    o.watch.as_ref().unwrap().records[t].1
}

fn held(o: &ChatOwner) -> usize {
    o.watch.as_ref().unwrap().records.len()
}

/// The owner keeps up to `KEPT` records: past them the oldest go, and an edit of one
/// of them is never sent, so it must not stay shown.
#[test]
fn the_owner_keeps_at_most_the_daemons_newest_records() {
    let t0 = Instant::now();
    let old: Vec<String> = (0..20).map(|i| format!("{}.000001", 10 + i)).collect();
    let mut o = complete_with(t0, &old.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(held(&o), 20);
    for i in 0..KEPT {
        o.on_evt(&host(), changed(vec![record_with(&format!("{}.000001", 100 + i), &format!("{}.000001", 100 + i), "C1", "new")]), t0);
    }
    assert_eq!(held(&o), KEPT);
    assert!(!o.watch.as_ref().unwrap().records.contains_key(&ts("10.000001")), "the oldest are gone");
    assert!(o.watch.as_ref().unwrap().records.contains_key(&ts("199.000001")));
}

/// Deleted records stay held, so the floor of the snapshot stands: an older record the daemon holds is not added alone.
#[test]
fn a_put_below_the_floor_is_refused_after_deletes_too() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    let reply = snapshot_with_next(vec![record_with("20.000001", "20.000001", "C1", "a"), record_with("30.000001", "30.000001", "C1", "b")]);
    o.on_evt(&host(), ChatEvt::History { req, reply }, t0 + PACE);
    let gone = serde_json::json!({ "workspace": "T1", "channel": "C1", "put": [], "deleted": ["20.000001", "30.000001"] });
    o.on_evt(&host(), ChatEvt::Changed(serde_json::from_value(gone).unwrap()), t0 + PACE);
    assert_eq!(held(&o), 2, "two tombstones");
    o.on_evt(&host(), changed(vec![record_with("10.000001", "10.000001", "C1", "older")]), t0 + PACE);
    assert_eq!(held(&o), 2, "below the floor");
}

/// A delete keeps the record's place, author and time and drops its text; the tombstone counts against the bound, shows as
/// `(message deleted)`, and a replacing snapshot drops it. A delete of a record not held adds nothing.
#[test]
fn a_delete_leaves_a_tombstone_in_place() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    let mut full = record_with("5.000001", "5.000001", "C1", "secret");
    full["reply_count"] = 3.into();
    full["origin"] = "bot".into();
    full["truncated"] = true.into();
    full["limited"] = true.into();
    full["omitted"] = true.into();
    full["files_omitted"] = 2.into();
    full["latest_reply"] = "6.000001".into();
    full["files"] = serde_json::json!([{ "id": "F1", "name": "a.png", "mime": "image/png", "bytes": 10, "thumbnail": false }]);
    o.on_evt(&host(), changed(vec![full]), t0);
    let gone = |ts: &str| ChatEvt::Changed(serde_json::from_value(serde_json::json!({ "workspace": "T1", "channel": "C1", "put": [], "deleted": [ts] })).unwrap());
    o.on_evt(&host(), gone("9.000001"), t0);
    assert_eq!(held(&o), 1, "a delete of a record not held adds nothing");
    o.on_evt(&host(), gone("5.000001"), t0);
    assert_eq!(held(&o), 1, "the record stays");
    // Identity, author, time and origin kept; everything else cleared; the pair says it was deleted.
    let mut kept = record_with("5.000001", "5.000001", "C1", "");
    kept["origin"] = "bot".into();
    let kept: ChatRecord = serde_json::from_value(kept).unwrap();
    let (r, flag) = o.records()[0];
    assert_eq!((r, flag), (&kept, true));
    for i in 0..KEPT {
        o.on_evt(&host(), changed(vec![record_with(&format!("{}.000001", 100 + i), &format!("{}.000001", 100 + i), "C1", "new")]), t0);
    }
    assert_eq!(held(&o), KEPT, "a tombstone counts against the bound");
    assert!(!o.watch.as_ref().unwrap().records.contains_key(&ts("5.000001")), "and is the oldest to go");
    o.on_evt(&host(), changed(vec![record_with("500.000001", "500.000001", "C1", "x")]), t0);
    o.on_evt(&host(), gone("500.000001"), t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    o.on_evt(&host(), ChatEvt::History { req, reply: snapshot(vec![record_with("7.000001", "7.000001", "C1", "kept")]) }, t0 + PACE);
    assert_eq!(o.records().len(), 1, "a replacing snapshot drops every tombstone");
}

/// A put after a delete for the same time brings the message back with the new text; a message the daemon could not read
/// is never a deleted one.
#[test]
fn a_put_after_a_delete_brings_the_message_back() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), changed(vec![record_with("5.000001", "5.000001", "C1", "first")]), t0);
    let gone = serde_json::json!({ "workspace": "T1", "channel": "C1", "put": [], "deleted": ["5.000001"] });
    o.on_evt(&host(), ChatEvt::Changed(serde_json::from_value(gone).unwrap()), t0);
    assert!(deleted(&o, &ts("5.000001")));
    o.on_evt(&host(), changed(vec![record_with("5.000001", "5.000001", "C1", "again")]), t0);
    assert!(!deleted(&o, &ts("5.000001")));
    assert_eq!(text_of(&o, "5.000001"), "again");
    let mut unreadable = record_with("6.000001", "6.000001", "C1", "");
    unreadable["omitted"] = true.into();
    unreadable["truncated"] = true.into();
    o.on_evt(&host(), changed(vec![unreadable]), t0);
    assert!(!deleted(&o, &ts("6.000001")), "an unreadable message is not a deleted one");
}

/// A whole, empty channel has no floor: its first message is held.
#[test]
fn the_first_message_of_an_empty_channel_is_held() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), changed(vec![record_with("5.000001", "5.000001", "C1", "first")]), t0);
    assert_eq!(held(&o), 1);
}

/// A watch reply that is not `complete`, arriving during a read, means the daemon began a snapshot the read may not hold:
/// the read is outdated.
#[test]
fn a_pending_watch_reply_during_a_read_outdates_it() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    o.on_evt(&host(), status(false, &["C1"]), t0 + PACE);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    assert!(!o.watch.as_ref().unwrap().stale);
    o.on_evt(&host(), watched(ChatWatchState::Pending), t0 + PACE);
    assert!(o.watch.as_ref().unwrap().stale, "the read in flight is not the snapshot");
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&["5.000001"], None) }, t0 + PACE);
    assert_ne!(fill(&o), Fill::Complete);
}

/// A gap with no attempt on record asks at once.
#[test]
fn a_gap_with_no_last_try_asks_at_once() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    let w = o.watch.as_mut().unwrap();
    (w.fill, w.last_try) = (Fill::Gap(None), None);
    assert!(is_watch(&o.tick(t0)));
}

/// What the drawer would say of the state: `None` when it claims nothing, else the gap and its reason.
fn gap_of(o: &ChatOwner) -> Option<Option<ChatCode>> {
    match fill(o) {
        Fill::Gap(code) => Some(code),
        _ => None,
    }
}

/// A watched channel on a clock of whole seconds: the daemon's reply to each watch sent at second `s` is `answer(s)`, a
/// history read is answered at once, and `status_at` injects a status that lists the channel (which must send nothing
/// inside the pace). Returns the seconds a watch went out, and the first second the state was a gap.
fn run_seconds(until: u64, status_at: Option<u64>, answer: impl Fn(u64) -> ChatReply<ChatWatchRes>) -> (ChatOwner, Vec<u64>, Option<u64>) {
    run_reads(until, status_at, answer, |_| page(&[], None))
}

/// `run_seconds` with the reply to each history read sent at second `s` given too.
fn run_reads(
    until: u64,
    status_at: Option<u64>,
    answer: impl Fn(u64) -> ChatReply<ChatWatchRes>,
    read: impl Fn(u64) -> ChatReply<ChatHistoryRes>,
) -> (ChatOwner, Vec<u64>, Option<u64>) {
    let t0 = Instant::now();
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    let (mut sent, mut gap) = (Vec::new(), None);
    let mut out = o.watch(host(), target("C1"), t0);
    for s in 0..=until {
        let now = t0 + Duration::from_secs(s);
        if status_at == Some(s) {
            assert!(o.on_evt(&host(), status(true, &["C1"]), now).is_empty(), "a status inside the pace sends nothing");
        }
        if s > 0 {
            out = o.tick(now);
        }
        while !out.is_empty() {
            let mut next = Vec::new();
            for (_, req) in out.drain(..) {
                match req {
                    OutgoingReq::ChatWatch { .. } => {
                        sent.push(s);
                        next.extend(o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: answer(s) }, now));
                    }
                    OutgoingReq::ChatHistory { req } => next.extend(o.on_evt(&host(), ChatEvt::History { req, reply: read(s) }, now)),
                    _ => {}
                }
            }
            out = next;
        }
        if gap.is_none() && gap_of(&o).is_some() {
            gap = Some(s);
        }
    }
    (o, sent, gap)
}

/// The gap comes only after the daemon has had time to start its service and for its slowest snapshot (20 s from the first
/// watch it admits), and always says why; a target refused for good is not asked again.
#[test]
fn a_gap_comes_only_after_the_daemons_slowest_snapshot_and_says_why() {
    let pending = || ChatReply::Done(ChatWatchRes { state: ChatWatchState::Pending });
    let complete = || ChatReply::Done(ChatWatchRes { state: ChatWatchState::Complete });
    let refused = |c| ChatReply::Refused(c);

    // Pending to 23 s, then complete at 24 s, the last ask of the window (the pace grows with the recovery's age, and the
    // clock here has whole seconds: the asks of 100 ms to 1 s steps are the 0 to 5 s ones).
    let (o, sent, gap) = run_seconds(40, None, |s| if s <= 23 { pending() } else { complete() });
    assert_eq!((fill(&o), gap, sent), (Fill::Complete, None, vec![0, 1, 2, 3, 4, 5, 7, 9, 12, 15, 19, 24]));

    // Always pending: the gap comes at 29 s of this whole-second grid (27.2 s on the real schedule) and not before, and a
    // status at 8 s changes nothing.
    for status_at in [None, Some(8)] {
        let (o, sent, gap) = run_seconds(30, status_at, |_| pending());
        assert_eq!((gap, gap_of(&o), sent), (Some(29), Some(None), vec![0, 1, 2, 3, 4, 5, 7, 9, 12, 15, 19, 24]));
    }

    // A starting service refuses unavailable to 11 s; its snapshot is then slow, and completes at 34 s.
    let (o, sent, gap) = run_seconds(50, None, |s| match s {
        0..=11 => refused(ChatCode::Unavailable),
        12..=29 => pending(),
        _ => complete(),
    });
    assert_eq!((fill(&o), gap, sent), (Fill::Complete, None, vec![0, 1, 2, 3, 4, 5, 7, 9, 12, 15, 19, 24, 29, 34]));

    // Refusals that can clear: shown at once with their reason, asked again each minute.
    let (o, sent, gap) = run_seconds(200, None, |_| refused(ChatCode::TooManyWatches));
    assert_eq!((gap, gap_of(&o), sent), (Some(0), Some(Some(ChatCode::TooManyWatches)), vec![0, 60, 120, 180]));
    let (_, sent, gap) = run_seconds(60, None, |_| refused(ChatCode::Unavailable));
    assert_eq!((gap, sent), (Some(24), vec![0, 1, 2, 3, 4, 5, 7, 9, 12, 15, 19, 24]));
    let (o, _, _) = run_seconds(60, None, |_| refused(ChatCode::Unavailable));
    assert_eq!(gap_of(&o), Some(Some(ChatCode::Unavailable)));

    // Refused for good: asked once, and not again for an hour; the others are asked each minute.
    for (code, for_good) in [(ChatCode::StaleRow, true), (ChatCode::StaleMapping, true), (ChatCode::Unmapped, true), (ChatCode::TooManyWatches, false), (ChatCode::Unavailable, false)] {
        let (o, sent, _) = run_seconds(3600, None, |_| refused(code));
        assert_eq!(gap_of(&o), Some(Some(code)));
        assert_eq!(sent.len() == 1, for_good, "{code:?} asked at {sent:?}");
        assert!(for_good || sent.last() > Some(&3500), "{code:?} is asked each minute");
    }

    // The watch complete but every read refused: a gap with the read's reason, asked again each minute.
    let (o, sent, gap) = run_reads(300, None, |_| complete(), |_| ChatReply::Refused(ChatCode::Busy));
    assert_eq!((gap, gap_of(&o)), (Some(29), Some(Some(ChatCode::Busy))), "watched at {sent:?}");

    // A gap's reason does not outlive a pending reply: the service that was not running now is.
    let (o, _, _) = run_seconds(100, None, |s| if s < 30 { refused(ChatCode::Unavailable) } else { pending() });
    assert_eq!(gap_of(&o), Some(None));

    // A pending answer drops the read's refusal before the gap as well as inside it.
    let (o, _, _) = run_reads(40, None, |s| if s == 0 { complete() } else { pending() }, |_| ChatReply::Refused(ChatCode::Busy));
    assert_eq!(gap_of(&o), Some(None));

    // A refusal from before a complete snapshot is not the reason of a later gap (here a watch never answered).
    let (mut o, _, _) = run_reads(10, None, |_| complete(), |s| if s == 0 { ChatReply::Refused(ChatCode::Busy) } else { page(&[], None) });
    assert_eq!(fill(&o), Fill::Complete);
    let t = Instant::now() + Duration::from_secs(100);
    assert!(is_watch(&o.on_evt(&host(), status(true, &["C1"]), t)));
    for s in [5, 10, 15, 20, 25] {
        o.tick(t + Duration::from_secs(s));
    }
    assert_eq!(gap_of(&o), Some(None));
}

/// A watch the daemon never answers still ends in a gap: the window runs from the recovery's start.
#[test]
fn a_watch_never_answered_still_ends_in_a_gap() {
    let t0 = Instant::now();
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    for s in [5, 10, 15, 20] {
        assert!(is_watch(&o.tick(t0 + Duration::from_secs(s))), "an ask unanswered for PACE is asked past");
    }
    assert!(o.tick(t0 + Duration::from_secs(24)).is_empty());
    assert_eq!(gap_of(&o), None);
    assert!(o.tick(t0 + Duration::from_secs(25)).is_empty());
    assert_eq!(gap_of(&o), Some(None));
}

/// The window is dated from the last watch sent before the admitting answer, which can be later than the admitted watch when
/// the answer is slow; the last watch of the window gets one pace, and the gap comes then, not a pace later.
#[test]
fn a_late_admission_still_ends_the_window_at_twenty_seconds() {
    let t0 = Instant::now();
    let at = |s: u64| t0 + Duration::from_secs(s);
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    assert!(is_watch(&o.tick(at(5))));
    o.on_evt(&host(), watched(ChatWatchState::Pending), at(5) + Duration::from_millis(500));
    for s in [10, 15, 20, 25] {
        assert!(is_watch(&o.tick(at(s))));
    }
    assert!(o.tick(at(29)).is_empty());
    assert_eq!(gap_of(&o), None);
    assert!(o.tick(at(30)).is_empty());
    assert_eq!(gap_of(&o), Some(None));
}

/// A replacing snapshot read after a resync: `status` then the watch's `complete` then the read's reply.
fn replace_with(o: &mut ChatOwner, now: Instant, reply: ChatReply<ChatHistoryRes>) {
    o.on_evt(&host(), status(false, &["C1"]), now);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    o.on_evt(&host(), ChatEvt::History { req, reply }, now);
}

fn top_level(range: std::ops::RangeInclusive<u32>) -> Vec<serde_json::Value> {
    range.map(|i| record_with(&format!("{i}.000001"), &format!("{i}.000001"), "C1", "m")).collect()
}

/// The held timestamps' seconds, oldest first.
fn seconds(o: &ChatOwner) -> Vec<u32> {
    o.records().iter().map(|(r, _)| r.ts.as_str().split_once('.').unwrap().0.parse().unwrap()).collect()
}

/// The store: up to `KEPT` records above the floor, a replacing snapshot's three cases, and a trim that never takes the
/// record a reader is anchored on.
#[test]
fn older_pages_preserve_the_anchor_within_the_bound() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    // A put older than the floor is not added.
    let mut o = complete(t0);
    replace_with(&mut o, now, snapshot_with_next(top_level(82..=101)));
    o.on_evt(&host(), changed(top_level(80..=80)), now);
    assert_eq!(held(&o), 20, "r80 is below the floor");
    // Without `next` a snapshot is the whole channel and replaces everything.
    let mut o = complete(t0);
    replace_with(&mut o, now, snapshot_with_next(top_level(70..=90)));
    replace_with(&mut o, now, snapshot(top_level(85..=95)));
    assert_eq!(seconds(&o), (85..=95).collect::<Vec<_>>());
    // With `next` and overlapping, it keeps the older records, a tombstone below it included, and replaces those in its range.
    let mut o = complete(t0);
    replace_with(&mut o, now, snapshot_with_next(top_level(70..=90)));
    let gone = serde_json::json!({ "workspace": "T1", "channel": "C1", "put": [], "deleted": ["72.000001", "85.000001"] });
    o.on_evt(&host(), ChatEvt::Changed(serde_json::from_value(gone).unwrap()), now);
    replace_with(&mut o, now, snapshot_with_next(top_level(80..=100)));
    assert_eq!(seconds(&o), (70..=100).collect::<Vec<_>>());
    assert!(deleted(&o, &ts("72.000001")), "a tombstone below the snapshot stays");
    assert!(!deleted(&o, &ts("85.000001")), "one in its range is replaced");
    o.on_evt(&host(), changed(top_level(60..=60)), now);
    assert_eq!(held(&o), 31, "the floor stays below the kept records");
    // With `next` and not overlapping, the older records go and its oldest is the floor.
    replace_with(&mut o, now, snapshot_with_next(top_level(200..=210)));
    assert_eq!(seconds(&o), (200..=210).collect::<Vec<_>>());
    o.on_evt(&host(), changed(top_level(150..=150)), now);
    assert_eq!(held(&o), 11, "the new oldest is the floor");
    // The trim never takes the reader's record: one on the oldest keeps it while records arrive, one in the middle loses
    // only the records older than it, and one following loses the oldest.
    let mut o = complete(t0);
    top_level(1000..=1255).into_iter().for_each(|r| drop(o.on_evt(&host(), changed(vec![r]), now)));
    assert_eq!(held(&o), 256);
    o.anchored(Some(ts("1000.000001")));
    o.on_evt(&host(), changed(top_level(2000..=2004)), now);
    assert_eq!(held(&o), 261, "the anchored oldest stays, and the bound is passed meanwhile");
    assert_eq!(seconds(&o)[0], 1000);
    o.anchored(Some(ts("1010.000001")));
    o.on_evt(&host(), changed(top_level(2005..=2005)), now);
    assert_eq!(held(&o), 256);
    assert_eq!(seconds(&o)[0], 1006, "only records older than the anchor went, down to the bound");
    o.anchored(None);
    o.on_evt(&host(), changed(top_level(2006..=2006)), now);
    assert_eq!((held(&o), seconds(&o)[0]), (256, 1007));
}

/// A reader parked on the oldest record holds the store to the ceiling, and the oldest go past it, in one pass.
#[test]
fn a_parked_reader_holds_the_store_to_the_ceiling() {
    let t0 = Instant::now();
    let mut o = complete(t0);
    top_level(1000..=1255).into_iter().for_each(|r| drop(o.on_evt(&host(), changed(vec![r]), t0)));
    o.anchored(Some(ts("1000.000001")));
    let mut peak = 0;
    for i in 1256..2256 {
        o.on_evt(&host(), changed(top_level(i..=i)), t0);
        assert!(held(&o) <= CEILING, "{} records after {i}", held(&o));
        peak = peak.max(held(&o));
    }
    assert_eq!(peak, CEILING, "the parked reader holds exactly the ceiling");
    assert!(held(&o) >= KEPT, "and the trim keeps the bound");
    assert!(seconds(&o)[0] > 1000, "the anchored record went at the ceiling");
    assert_eq!(o.watch.as_ref().unwrap().floor.as_ref(), Some(&ts(&format!("{}.000001", seconds(&o)[0]))), "the floor is the oldest held");
}

/// One trim runs after every change to the records, the merge of an overlapping snapshot included; the overlap is "at or before"
/// the newest held record; and a snapshot reaching below the floor lowers it.
#[test]
fn every_change_is_bounded_and_the_overlap_is_at_or_before() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    let mut o = complete(t0);
    top_level(1000..=1255).into_iter().for_each(|r| drop(o.on_evt(&host(), changed(vec![r]), t0)));
    replace_with(&mut o, now, snapshot_with_next(top_level(1250..=1269)));
    assert_eq!((held(&o), seconds(&o)[0]), (KEPT, 1014), "the merge is trimmed");
    o.on_evt(&host(), changed(top_level(1000..=1000)), now);
    assert_eq!(held(&o), KEPT, "the trim raised the floor");
    // The snapshot's oldest equal to the newest held record still overlaps.
    let mut o = complete(t0);
    replace_with(&mut o, now, snapshot_with_next(top_level(70..=90)));
    replace_with(&mut o, now, snapshot_with_next(top_level(90..=99)));
    assert_eq!(seconds(&o), (70..=99).collect::<Vec<_>>());
    // Below the floor, the floor goes down with it.
    let mut o = at_floor_82(t0);
    replace_with(&mut o, now, snapshot_with_next(top_level(79..=98)));
    assert_eq!(o.watch.as_ref().unwrap().floor, Some(ts("79.000001")));
    o.on_evt(&host(), changed(top_level(78..=78)), now);
    assert_eq!(held(&o), 20, "78 is below the new floor");
}

fn at_floor_82(t0: Instant) -> ChatOwner {
    let mut o = complete(t0);
    replace_with(&mut o, t0 + PACE, snapshot_with_next(top_level(82..=101)));
    o
}

/// A snapshot of nothing but thread replies, with older history, takes its floor from the oldest reply, so an edit below it
/// is not held.
#[test]
fn a_snapshot_of_only_thread_replies_still_sets_the_floor() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    let mut o = complete(t0);
    replace_with(&mut o, now, snapshot_with_next(vec![record_with("50.000002", "1.000001", "C1", "a reply")]));
    assert_eq!(o.watch.as_ref().unwrap().floor, Some(ts("50.000002")));
    o.on_evt(&host(), changed(top_level(40..=40)), now);
    assert_eq!(held(&o), 0, "below the floor");
    replace_with(&mut o, now, snapshot_with_next(vec![]));
    assert_eq!(o.watch.as_ref().unwrap().floor, None, "no record at all has no edge");
}

/// An owner holding `[82..=101]` with older history, the reader at the oldest record.
fn at_the_oldest(t0: Instant) -> ChatOwner {
    let mut o = complete(t0);
    replace_with(&mut o, t0 + PACE, snapshot_with_next(top_level(82..=101)));
    o.reaches(true);
    o
}

/// The page read the owner asks for now, with its floor.
fn asks(o: &mut ChatOwner, now: Instant) -> Option<Ts> {
    match o.tick(now).as_slice() {
        [] => None,
        [(_, OutgoingReq::ChatHistory { req })] => match &req.upper {
            Some(ChatUpper::Before(f)) if req.limit == MAX_PAGE && req.cursor.is_none() && req.thread.is_none() && req.after.is_none() => Some(f.clone()),
            other => panic!("not a page below a floor: {other:?}"),
        },
        other => panic!("{} requests", other.len()),
    }
}

fn page_reply(o: &ChatOwner, records: Vec<serde_json::Value>, next: bool, limited: bool) -> ChatEvt {
    let req = o.paging().unwrap().1;
    let reply = serde_json::json!({ "records": records, "next": next.then_some("older"), "limited": limited });
    ChatEvt::History { req, reply: ChatReply::Done(serde_json::from_value(reply).unwrap()) }
}

/// Paging: a page `before(floor)` is asked for when the reader is at the oldest record and older history exists, once at a
/// time; it joins below the floor without a hole and its top-level records only; the page after every record is deleted
/// is `before(floor)`; a page for the previous row changes nothing; and paging asks again as a condition, not a latch.
#[test]
fn older_pages_join_below_the_floor_without_a_hole() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    let mut o = at_the_oldest(t0);
    o.reaches(false);
    assert_eq!(asks(&mut o, now), None, "the reader is not at the oldest record");
    o.reaches(true);
    assert_eq!(asks(&mut o, now), Some(ts("82.000001")));
    assert_eq!(asks(&mut o, now), None, "one page read at a time");
    let mut records = top_level(62..=81);
    records[3] = record_with("65.000002", "1.000001", "C1", "a reply sent to the channel");
    o.on_evt(&host(), page_reply(&o, records, true, false), now);
    assert_eq!(seconds(&o), (62..=101).filter(|&s| s != 65).collect::<Vec<_>>(), "top-level records only, no hole");
    o.on_evt(&host(), changed(top_level(60..=60)), now);
    assert_eq!(held(&o), 39, "the floor fell to the page's oldest");
    o.reaches(true);
    assert_eq!(asks(&mut o, now), Some(ts("62.000001")), "paging is a condition: asked again");
    o.on_evt(&host(), page_reply(&o, top_level(50..=61), false, false), now);
    o.reaches(true);
    assert_eq!(asks(&mut o, now), None, "the page without a next was the last");
    o.on_evt(&host(), changed(top_level(40..=40)), now);
    assert_eq!(held(&o), 52, "no floor, so an older put is held");
    // After every held record is deleted, the page is still below the floor.
    let mut o = at_the_oldest(t0);
    let all: Vec<String> = (82..=101).map(|i| format!("{i}.000001")).collect();
    let gone = serde_json::json!({ "workspace": "T1", "channel": "C1", "put": [], "deleted": all });
    o.on_evt(&host(), ChatEvt::Changed(serde_json::from_value(gone).unwrap()), now);
    assert_eq!(asks(&mut o, now), Some(ts("82.000001")));
    let mut tomb = at_the_oldest(t0);
    tomb.on_evt(&host(), ChatEvt::Changed(serde_json::from_value(serde_json::json!({ "workspace": "T1", "channel": "C1", "put": [], "deleted": ["82.000001"] })).unwrap()), now);
    assert!(asks(&mut tomb, now).is_some());
    tomb.on_evt(&host(), page_reply(&tomb, top_level(82..=82), true, false), now);
    assert!(deleted(&tomb, &ts("82.000001")), "a record at the floor is not replaced by the page");
    // A page for the previous row, arriving after a switch, changes nothing.
    let old = o.paging().unwrap().1;
    o.watch(host(), target("C2"), now);
    let late = ChatEvt::History { req: old, reply: snapshot(top_level(61..=81)) };
    assert!(o.on_evt(&host(), late, now).is_empty());
    assert_eq!(held(&o), 0);
    // A snapshot that does not reach back to what was held leaves the page read as an orphan.
    let mut o = at_the_oldest(t0);
    assert!(asks(&mut o, now).is_some());
    let old = o.paging().unwrap().1;
    replace_with(&mut o, now, snapshot_with_next(top_level(300..=310)));
    o.on_evt(&host(), ChatEvt::History { req: old, reply: snapshot(top_level(61..=81)) }, now);
    assert_eq!(seconds(&o), (300..=310).collect::<Vec<_>>());
    // A page read dropped at its link's end is asked again.
    let mut o = at_the_oldest(t0);
    assert!(asks(&mut o, now).is_some());
    o.on_connection(&host(), false, now);
    o.on_connection(&host(), true, now);
    replace_with(&mut o, now + PACE, snapshot_with_next(top_level(82..=101)));
    o.reaches(true);
    assert_eq!(asks(&mut o, now + PACE), Some(ts("82.000001")));
}

/// A full store asks for nothing and says so in the title; room (a replacing snapshot; a delete leaves a tombstone that still counts) asks again. A refused page is
/// asked again after the pace, 30 seconds for `limited`, and the title names the code; a page Slack's plan cut ends the paging.
#[test]
fn a_full_store_a_refused_page_and_a_hidden_history_are_told() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    // Paging goes on past 235 held, as far as 256, where the words show.
    let mut o = at_the_oldest(t0);
    for i in 1000..1220 {
        o.on_evt(&host(), changed(top_level(i..=i)), now);
    }
    assert_eq!((held(&o), o.older_words()), (240, None));
    assert_eq!(asks(&mut o, now), Some(ts("82.000001")), "240 held: a page still fits");
    o.on_evt(&host(), page_reply(&o, top_level(62..=81), true, false), now);
    assert_eq!(held(&o), 256);
    o.reaches(true);
    assert_eq!(asks(&mut o, now), None);
    let mut o = at_the_oldest(t0);
    for i in 1000..1236 {
        o.on_evt(&host(), changed(top_level(i..=i)), now);
    }
    assert_eq!(held(&o), 256);
    assert_eq!(asks(&mut o, now), None, "no room for a page");
    assert_eq!(o.older_words().as_deref(), Some("older messages beyond the limit are not shown"));
    replace_with(&mut o, now, snapshot_with_next(top_level(2000..=2010)));
    o.reaches(true);
    assert_eq!(o.older_words(), None);
    assert_eq!(asks(&mut o, now), Some(ts("2000.000001")), "room again");
    for (code, wait) in [(ChatCode::Busy, PACE), (ChatCode::Limited, LIMITED_PACE)] {
        let mut o = at_the_oldest(t0);
        assert!(asks(&mut o, now).is_some());
        let req = o.paging().unwrap().1;
        o.on_evt(&host(), ChatEvt::History { req, reply: ChatReply::Refused(code) }, now);
        assert_eq!(o.older_words(), Some(format!("older messages are not read: {}", code.text())));
        assert_eq!(asks(&mut o, now + wait - Duration::from_millis(1)), None, "inside the pace");
        assert_eq!(asks(&mut o, now + wait), Some(ts("82.000001")), "after the pace");
        o.on_evt(&host(), page_reply(&o, top_level(62..=81), true, false), now + wait);
        assert_eq!(o.older_words(), None, "a page that succeeds clears the refusal's words");
    }
    let mut o = at_the_oldest(t0);
    assert!(asks(&mut o, now).is_some());
    o.on_evt(&host(), page_reply(&o, top_level(62..=81), true, true), now);
    assert_eq!(o.older_words().as_deref(), Some("your Slack plan hides older messages"));
    assert_eq!(asks(&mut o, now + LIMITED_PACE), None, "the plan hides the rest");
    // A snapshot that clears the store clears the stop with it.
    replace_with(&mut o, now, snapshot_with_next(top_level(2000..=2010)));
    o.reaches(true);
    assert_eq!(o.older_words(), None);
    assert_eq!(asks(&mut o, now), Some(ts("2000.000001")));
}

/// The store at 235 records with the page `before(82)` in flight; `arrivals` then come, newest records.
fn page_in_flight_with(arrivals: u32, t0: Instant) -> ChatOwner {
    let now = t0 + PACE;
    let mut o = at_the_oldest(t0);
    for i in 0..215 {
        o.on_evt(&host(), changed(top_level(1000 + i..=1000 + i)), now);
    }
    assert_eq!(held(&o), 235);
    assert_eq!(asks(&mut o, now), Some(ts("82.000001")));
    o.anchored(None);
    for i in 0..arrivals {
        o.on_evt(&host(), changed(top_level(2000 + i..=2000 + i)), now);
    }
    o
}

/// A page is taken only while its upper bound is still `before(floor)`, and only as many of its newest records join as fit.
#[test]
fn a_page_is_taken_only_below_the_floor_it_was_asked_for_and_within_the_bound() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    // The trim raised the floor during the flight: the page would leave a hole.
    let mut o = page_in_flight_with(22, t0);
    assert_eq!(held(&o), 256);
    o.on_evt(&host(), page_reply(&o, top_level(62..=81), true, false), now);
    assert_eq!((held(&o), seconds(&o)[0]), (256, 83), "the page is dropped");
    // The store reached exactly 256: nothing fits.
    let mut o = page_in_flight_with(21, t0);
    o.on_evt(&host(), page_reply(&o, top_level(62..=81), true, false), now);
    assert_eq!((held(&o), seconds(&o)[0]), (256, 82), "no room, none joins");
    assert_eq!(o.watch.as_ref().unwrap().floor, Some(ts("82.000001")));
    // Room for ten: the newest ten join and the floor is the oldest of them.
    let mut o = page_in_flight_with(11, t0);
    o.on_evt(&host(), page_reply(&o, top_level(62..=81), true, false), now);
    assert_eq!((held(&o), seconds(&o)[0]), (256, 72));
    assert_eq!(o.watch.as_ref().unwrap().floor, Some(ts("72.000001")));
    // The floor rose by a trim and an overlapping snapshot then dropped the store below the bound: the page asked below the old
    // floor would leave a hole.
    let mut o = page_in_flight_with(30, t0);
    assert_eq!((held(&o), seconds(&o)[0]), (256, 91));
    let mut newest = top_level(1205..=1214);
    newest.extend(top_level(2020..=2029));
    replace_with(&mut o, now, snapshot_with_next(newest));
    assert_eq!(held(&o), 236);
    o.on_evt(&host(), page_reply(&o, top_level(62..=81), true, false), now);
    assert_eq!((held(&o), seconds(&o)[0]), (236, 91), "the page was asked below a floor that has moved");
}

/// An empty page that says more history exists keeps the floor, stops the paging and says so, until a replacing snapshot; so
/// does a snapshot of nothing but thread replies, which is not an empty channel.
#[test]
fn an_empty_page_with_more_history_stops_the_paging_and_says_so() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    let mut o = at_the_oldest(t0);
    assert!(asks(&mut o, now).is_some());
    o.on_evt(&host(), page_reply(&o, vec![], true, false), now);
    o.reaches(true);
    assert_eq!(asks(&mut o, now + PACE * 10), None, "not asked again every frame");
    assert_eq!(o.older_words().as_deref(), Some("older messages could not be read"));
    o.on_evt(&host(), changed(top_level(80..=80)), now);
    assert_eq!(held(&o), 20, "the floor is kept");
    replace_with(&mut o, now, snapshot_with_next(top_level(82..=101)));
    o.reaches(true);
    assert!(asks(&mut o, now).is_some(), "a replacing snapshot ends it");
    let mut o = complete(t0);
    replace_with(&mut o, now, snapshot_with_next(vec![record_with("50.000002", "1.000001", "C1", "a reply")]));
    assert_eq!((held(&o), o.no_messages()), (0, false));
    assert_eq!(o.older_words().as_deref(), Some("older messages could not be read"));
}

/// A page refused for good is not asked again until a link change.
#[test]
fn a_page_refused_for_good_is_asked_again_only_after_a_link_change() {
    let t0 = Instant::now();
    let now = t0 + PACE;
    let mut o = at_the_oldest(t0);
    assert!(asks(&mut o, now).is_some());
    let req = o.paging().unwrap().1;
    o.on_evt(&host(), ChatEvt::History { req, reply: ChatReply::Refused(ChatCode::StaleRow) }, now);
    assert_eq!(asks(&mut o, now + Duration::from_secs(3600)), None);
    o.on_connection(&host(), false, now);
    o.on_connection(&host(), true, now);
    replace_with(&mut o, now + PACE, snapshot_with_next(top_level(82..=101)));
    o.reaches(true);
    assert!(asks(&mut o, now + PACE).is_some());
}

fn put(o: &mut ChatOwner, stamps: &[String], now: Instant) {
    for chunk in stamps.chunks(20) {
        let put: Vec<_> = chunk.iter().map(|t| record(t, "C1")).collect();
        let changed = serde_json::from_value(serde_json::json!({ "workspace": "T1", "channel": "C1", "put": put, "deleted": [] })).unwrap();
        o.on_evt(&host(), ChatEvt::Changed(changed), now);
    }
}

fn at_n(n: usize) -> String {
    format!("1700000{n:03}.000100")
}

/// An owner whose snapshot holds messages 150 to 169 with older history below, and newer ones put up to message `to`.
fn older_below(now: Instant, to: usize) -> ChatOwner {
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, now);
    o.watch(host(), target("C1"), now);
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    let snapshot: Vec<String> = (150..170).map(at_n).collect();
    let snapshot: Vec<&str> = snapshot.iter().map(String::as_str).collect();
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&snapshot, Some("older")) }, now);
    put(&mut o, &(170..to).map(at_n).collect::<Vec<_>>(), now);
    o
}

/// A thread's reserve takes room from the channel's oldest records and never from its newest 100; a page in flight joins only
/// within the channel's share; `reserve(0)` gives the room back.
#[test]
fn a_reserve_takes_room_from_the_channels_oldest_and_gives_it_back() {
    let now = Instant::now();
    let mut o = older_below(now, 406);
    assert_eq!(o.records().len(), 256);
    o.reserve(21);
    assert_eq!(o.records().len(), 235);
    o.reserve(156);
    let held = o.records();
    assert_eq!((held.len(), held[0].0.ts.clone()), (100, ts(&at_n(306))), "the newest 100 stay");
    o.reserve(0);
    put(&mut o, &(406..416).map(at_n).collect::<Vec<_>>(), now);
    assert_eq!(o.records().len(), 110, "the room is the channel's again");

    // A page in flight when the reserve comes joins only within what the channel keeps.
    let mut o = older_below(now, 250);
    assert_eq!(o.records().len(), 100);
    o.reaches(true);
    let paging = history_req(&o.tick(now));
    o.reserve(156);
    let older: Vec<String> = (130..150).map(at_n).collect();
    let older: Vec<&str> = older.iter().map(String::as_str).collect();
    o.on_evt(&host(), ChatEvt::History { req: paging, reply: page(&older, Some("older")) }, now);
    assert_eq!(o.records().len(), 100, "no room: the newest 100 never give way");
    o.reaches(true);
    assert!(o.tick(now).is_empty(), "no page is asked for a share that is full");
}

/// A snapshot of 481..=500 with older history behind it, after a `chat.changed` put of 500 that came during the recovery:
/// it does not reach the three records held from before (100..=102), so they go, and no hole is left between them.
fn snapshot_after_a_put_during_the_recovery(mut o: ChatOwner, now: Instant) {
    o.on_evt(&host(), watched(ChatWatchState::Pending), now);
    o.on_evt(&host(), changed(top_level(500..=500)), now);
    assert_eq!(held(&o), 4);
    snapshot_of_481_to_500(o, now);
}

fn snapshot_of_481_to_500(mut o: ChatOwner, now: Instant) {
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    let snap: Vec<String> = (481..=500).map(|i| format!("{i}.000001")).collect();
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&snap.iter().map(String::as_str).collect::<Vec<_>>(), Some("older")) }, now);
    assert_eq!(held(&o), 20, "the records held from before are not kept across a gap the snapshot leaves");
    assert_eq!(seconds(&o)[0], 481);
}

/// Whether a snapshot reaches back to the records held is judged against the newest held when the recovery began, not
/// against what a `chat.changed` put during it raised.
#[test]
fn a_put_between_the_take_up_and_the_snapshot_leaves_no_hole() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["100.000001", "101.000001", "102.000001"]);
    o.stop();
    assert!(is_watch(&o.watch(host(), target("C1"), t0 + PACE)));
    assert_eq!(held(&o), 3, "the parked records are drawn");
    snapshot_after_a_put_during_the_recovery(o, t0 + PACE);
}

/// The same for a link's return.
#[test]
fn a_put_between_a_links_return_and_the_snapshot_leaves_no_hole() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["100.000001", "101.000001", "102.000001"]);
    o.on_connection(&host(), false, t0 + PACE);
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE)));
    snapshot_after_a_put_during_the_recovery(o, t0 + PACE);
}

/// What is parked is trimmed to `PARKED_RECORDS`: a reader anchored on the oldest holds the live store up to `CEILING`, which
/// the parked watch must not keep.
#[test]
fn a_parked_watch_is_trimmed_to_the_kept_records() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["1.000001"]);
    o.anchored(Some(ts("1.000001")));
    for i in 0..13u32 {
        o.on_evt(&host(), changed(top_level(100 + 20 * i..=119 + 20 * i)), t0);
    }
    assert!(held(&o) > KEPT && held(&o) <= CEILING, "the anchored reader holds the live store past KEPT");
    o.stop();
    assert!(o.parked[0].records.len() <= PARKED_RECORDS);
    assert_eq!(o.parked[0].anchor, None);
}

/// The parked store is bounded: eight channels, each its newest hundred records with the floor at the oldest kept, so at most
/// `PARKED` x `PARKED_RECORDS` records of wire's 32 KiB bound, 25 MiB; a ninth channel pushes the oldest parked one out.
#[test]
fn the_parked_store_holds_eight_channels_of_their_newest_hundred() {
    assert_eq!((PARKED, PARKED_RECORDS), (8, 100));
    assert!(PARKED * PARKED_RECORDS * sot_protocol::chat::MAX_RECORD_BYTES <= 25 << 20, "the worst case is 25 MiB");
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["1.000001"]);
    for i in 0..8u32 {
        o.on_evt(&host(), changed(top_level(100 + 20 * i..=119 + 20 * i)), t0);
    }
    assert_eq!(held(&o), 161);
    o.stop();
    let p = &o.parked[0];
    assert_eq!(p.records.len(), PARKED_RECORDS, "a park keeps the newest hundred");
    assert_eq!(p.floor, Some(ts("160.000001")), "the floor is the oldest kept");
    assert!(p.records.contains_key(&ts("259.000001")) && !p.records.contains_key(&ts("159.000001")));
    // A channel with fewer is kept whole, and each park past eight pushes the oldest parked out.
    for i in 0..PARKED + 2 {
        let c = format!("D{i}");
        o.watch(host(), target(&c), t0);
        let req = history_req(&o.on_evt(&host(), ChatEvt::Watched { target: target(&c), reply: ChatReply::Done(ChatWatchRes { state: ChatWatchState::Complete }) }, t0));
        let records = vec![record("5.000001", &c)];
        o.on_evt(&host(), ChatEvt::History { req, reply: ChatReply::Done(serde_json::from_value(serde_json::json!({ "records": records })).unwrap()) }, t0);
        o.stop();
        assert!(o.parked.len() <= PARKED);
    }
    assert_eq!(o.parked.len(), PARKED);
    assert!(o.parked_records(&host(), "T1", "C1").is_empty(), "the first channel parked has been pushed out");
    assert_eq!(o.parked_records(&host(), "T1", "D9").len(), 1);
    // A watch whose older history Slack's plan hides, trimmed at its park, pages back again from its new floor (the trimmed
    // records are newer than the plan's limit); one that loses nothing keeps the word.
    let mut o = complete_with(t0, &["1.000001"]);
    for i in 0..8u32 {
        o.on_evt(&host(), changed(top_level(100 + 20 * i..=119 + 20 * i)), t0);
    }
    o.watch.as_mut().unwrap().stop = Some(Stop::Hides);
    o.stop();
    assert!(o.parked[0].stop.is_none(), "the trim asks the plan's limit afresh");
    let mut o = complete_with(t0, &["1.000001"]);
    o.watch.as_mut().unwrap().stop = Some(Stop::Hides);
    o.stop();
    assert!(o.parked[0].stop == Some(Stop::Hides), "a park that trims nothing keeps what Slack's plan hides");
    assert!(o.parked_records(&"other".to_string(), "T1", "D9").is_empty(), "a channel is keyed by its host too");
}

/// A channel passed through before its read holds nothing and parks nothing, so it does not push out a channel that does.
#[test]
fn a_watch_that_held_nothing_parks_nothing() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["1.000001"]);
    o.stop();
    for c in ["C2", "C3", "C4"] {
        o.watch(host(), target(c), t0);
        o.stop();
    }
    assert_eq!(o.parked.len(), 1);
}

/// A daemon that does not know the chat ops is never asked again, so no frame is wanted for an ask that will not go; nor
/// is one wanted while the link is down.
#[test]
fn no_frame_is_wanted_for_an_ask_that_will_not_go() {
    let t0 = Instant::now();
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    o.on_evt(&host(), watched(ChatWatchState::Pending), t0);
    assert!(o.next_ask().is_some());
    o.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Unsupported }, t0);
    assert_eq!(o.next_ask(), None, "an unsupported daemon is not asked again");
    // A watch refused at once is a gap, asked again only on `GAP_PACE`: no frame is wanted for the short paces.
    let mut g = ChatOwner::default();
    g.on_connection(&host(), true, t0);
    assert!(is_watch(&g.watch(host(), target("C1"), t0)));
    g.on_evt(&host(), ChatEvt::Watched { target: target("C1"), reply: ChatReply::Refused(ChatCode::Busy) }, t0);
    assert_eq!(fill(&g), Fill::Gap(Some(ChatCode::Busy)));
    assert_eq!(g.next_ask(), None, "a gap names no short ask");
    assert!(is_watch(&o.on_connection(&host(), true, t0)));
    o.on_evt(&host(), watched(ChatWatchState::Pending), t0);
    assert!(o.next_ask().is_some());
    o.on_connection(&host(), false, t0);
    assert_eq!(o.next_ask(), None, "a link that is down sends nothing");
}

/// A recovery that begins again before its snapshot has landed keeps the reach it began with: the put of the first one has
/// raised the newest held, which is no measure of what was held before.
#[test]
fn two_link_flaps_with_a_put_between_leave_no_hole() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["100.000001", "101.000001", "102.000001"]);
    o.on_connection(&host(), false, t0 + PACE);
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE)));
    o.on_evt(&host(), watched(ChatWatchState::Pending), t0 + PACE);
    o.on_evt(&host(), changed(top_level(500..=500)), t0 + PACE);
    o.on_connection(&host(), false, t0 + PACE);
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE)));
    o.on_evt(&host(), watched(ChatWatchState::Pending), t0 + PACE);
    assert_eq!(held(&o), 4);
    snapshot_of_481_to_500(o, t0 + PACE);
}

/// The same for a person who passes away from the channel and back twice inside one recovery.
#[test]
fn two_switches_away_and_back_with_a_put_between_leave_no_hole() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["100.000001", "101.000001", "102.000001"]);
    o.stop();
    assert!(is_watch(&o.watch(host(), target("C1"), t0 + PACE)));
    o.on_evt(&host(), watched(ChatWatchState::Pending), t0 + PACE);
    o.on_evt(&host(), changed(top_level(500..=500)), t0 + PACE);
    o.stop();
    assert!(is_watch(&o.watch(host(), target("C1"), t0 + PACE)));
    assert_eq!(held(&o), 4, "the parked records are drawn");
    snapshot_of_481_to_500(o, t0 + PACE);
}

/// A resync while the snapshot read is in flight (the read is stale, the state `Needed`) names no ask: the watch is not
/// sent again until the read's reply, so the window is not woken for it.
#[test]
fn no_ask_is_named_while_a_read_is_in_flight() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &[]);
    assert!(is_watch(&o.on_evt(&host(), status(false, &["C1"]), t0 + PACE)));
    history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), t0 + PACE));
    assert!(o.on_evt(&host(), status(false, &["C1"]), t0 + PACE).is_empty());
    assert_eq!(fill(&o), Fill::Needed);
    assert!(o.watch.as_ref().unwrap().reading.is_some());
    assert_eq!(o.next_ask(), None);
}

/// The four orders in which records held before the state was ever whole (puts of the first recovery) were taken for
/// history: the snapshot then kept them above a hole, or kept a floor of none so older pages were never read.
fn first_recovery_with_puts(then_away_and_back: bool, loss: bool) -> ChatOwner {
    let t0 = Instant::now();
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    o.on_evt(&host(), watched(ChatWatchState::Pending), t0);
    let (first, second) = if loss { (73, 107) } else { (501, 501) };
    o.on_evt(&host(), changed(top_level(first..=first)), t0);
    if loss {
        o.on_evt(&host(), status(false, &["C1"]), t0);
        o.on_evt(&host(), changed(top_level(second..=second)), t0);
    }
    if then_away_and_back {
        o.stop();
        assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    }
    o
}

fn first_snapshot(mut o: ChatOwner, range: std::ops::RangeInclusive<u32>) -> ChatOwner {
    let now = Instant::now();
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    let snap: Vec<String> = range.map(|i| format!("{i}.000001")).collect();
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&snap.iter().map(String::as_str).collect::<Vec<_>>(), Some("older")) }, now);
    o
}

fn floor_of(o: &ChatOwner) -> Option<Ts> {
    o.watch.as_ref().unwrap().floor.clone()
}

#[test]
fn a_first_snapshot_with_a_put_during_its_read_keeps_a_floor() {
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, Instant::now());
    o.watch(host(), target("C1"), Instant::now());
    let now = Instant::now();
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    o.on_evt(&host(), changed(top_level(501..=501)), now);
    let snap: Vec<String> = (481..=500).map(|i| format!("{i}.000001")).collect();
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&snap.iter().map(String::as_str).collect::<Vec<_>>(), Some("older")) }, now);
    assert_eq!((held(&o), floor_of(&o)), (21, Some(ts("481.000001"))), "older pages are owed");
}

#[test]
fn a_put_in_the_first_read_then_away_and_back_keeps_a_floor() {
    let o = first_snapshot(first_recovery_with_puts(true, false), 482..=501);
    assert_eq!((held(&o), floor_of(&o)), (20, Some(ts("482.000001"))));
}

#[test]
fn puts_around_a_loss_in_the_first_recovery_leave_no_break() {
    let o = first_snapshot(first_recovery_with_puts(false, true), 88..=107);
    assert_eq!((held(&o), seconds(&o)[0], floor_of(&o)), (20, 88, Some(ts("88.000001"))));
}

#[test]
fn the_same_puts_away_and_back_leave_no_break() {
    let o = first_snapshot(first_recovery_with_puts(true, true), 88..=107);
    assert_eq!((held(&o), seconds(&o)[0], floor_of(&o)), (20, 88, Some(ts("88.000001"))));
}

/// The one state a snapshot may be judged against is the newest record held when the state was last whole; a snapshot
/// takes it, so a later recovery is judged against what that one left.
#[test]
fn a_snapshot_takes_the_reach_it_was_judged_against() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["100.000001", "101.000001", "102.000001"]);
    o.on_evt(&host(), changed(top_level(103..=122)), t0);
    o.on_evt(&host(), changed(top_level(123..=130)), t0);
    o.on_connection(&host(), false, t0 + PACE);
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE)));
    snapshot_overlapping(&mut o, t0 + PACE, 111..=130);
    assert_eq!(held(&o), 31, "the snapshot reaches back, so what was held below it stays");
    assert!(o.watch.as_ref().unwrap().reach.is_none(), "and the reach is spent");
    // A second recovery is judged against what the first one left, 140, not against 130.
    o.on_evt(&host(), changed(top_level(131..=140)), t0 + PACE);
    o.on_connection(&host(), false, t0 + PACE * 2);
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE * 2)));
    snapshot_overlapping(&mut o, t0 + PACE * 2, 135..=140);
    assert_eq!(held(&o), 41, "135 reaches back to 140");
}

fn snapshot_overlapping(o: &mut ChatOwner, now: Instant, range: std::ops::RangeInclusive<u32>) {
    let req = history_req(&o.on_evt(&host(), watched(ChatWatchState::Complete), now));
    let snap: Vec<String> = range.map(|i| format!("{i}.000001")).collect();
    o.on_evt(&host(), ChatEvt::History { req, reply: page(&snap.iter().map(String::as_str).collect::<Vec<_>>(), Some("older")) }, now);
}

/// A deterministic generator (splitmix64), so a failing walk is its seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// The channels' messages are `1..=world[c]`, so a held set is whole when it is a run of consecutive numbers ending there.
struct Walk {
    o: ChatOwner,
    rng: Rng,
    world: [u32; 3],
    connected: bool,
    /// The daemon holds the watch, so its changes reach the window: a watch answered, on a link that is up.
    answered: bool,
    reads: Vec<(ChatHistoryReq, u32)>,
    now: Instant,
    trail: Vec<String>,
    snapshots: u32,
}

fn chan(i: usize) -> String {
    format!("C{}", i + 1)
}

fn number(t: &Ts) -> u32 {
    t.as_str().split_once('.').unwrap().0.parse().unwrap()
}

impl Walk {
    fn watched_channel(&self) -> Option<usize> {
        self.o.watch.as_ref().map(|w| w.target.channel.as_str().trim_start_matches('C').parse::<usize>().unwrap() - 1)
    }

    fn put_event(&self, c: usize, range: std::ops::RangeInclusive<u32>) -> ChatEvt {
        let put: Vec<_> = range.map(|i| record(&format!("{i}.000001"), &chan(c))).collect();
        ChatEvt::Changed(serde_json::from_value(serde_json::json!({ "workspace": "T1", "channel": chan(c), "put": put, "deleted": [] })).unwrap())
    }

    /// A page of up to 20 messages ending at `upto` or just below `below`; `limited` is Slack's plan hiding what is older.
    fn page_reply(&self, c: usize, upto: u32, below: Option<u32>, limited: bool) -> ChatReply<ChatHistoryRes> {
        let top = below.map_or(upto, |b| b - 1);
        let low = top.saturating_sub(19).max(1);
        let records: Vec<_> = (low..=top).map(|i| record(&format!("{i}.000001"), &chan(c))).collect();
        let next = (low > 1).then_some("older");
        ChatReply::Done(serde_json::from_value(serde_json::json!({ "records": records, "next": next, "limited": limited && next.is_some() })).unwrap())
    }

    fn sent(&mut self, outs: Vec<Out>) {
        for (_, req) in outs {
            match req {
                OutgoingReq::ChatWatch { .. } => self.answered = false,
                OutgoingReq::ChatHistory { req } => {
                    let c = req.target.channel.as_str().trim_start_matches('C').parse::<usize>().unwrap() - 1;
                    self.reads.push((req, self.world[c]));
                }
                _ => {}
            }
        }
    }

    fn step(&mut self) {
        let host = host();
        let now = self.now;
        let c = self.rng.below(3) as usize;
        let note;
        match self.rng.below(24) {
            0..=3 => {
                // Messages arrive on the watched channel (told to the window while the daemon holds its watch) or elsewhere.
                let on = self.watched_channel().filter(|_| self.rng.below(4) != 0).unwrap_or(c);
                let k = 1 + self.rng.below(20) as u32;
                let range = self.world[on] + 1..=self.world[on] + k;
                self.world[on] += k;
                let told = self.connected && self.answered && self.watched_channel() == Some(on);
                note = format!("put {on} +{k} told={told}");
                if told {
                    let evt = self.put_event(on, range);
                    let outs = self.o.on_evt(&host, evt, now);
                    self.sent(outs);
                }
            }
            4 => {
                note = "stop".into();
                self.o.stop();
                self.reads.clear();
                self.answered = false;
            }
            5 | 6 => {
                note = format!("watch {c}");
                // The same target again is nothing.
                let same = self.watched_channel() == Some(c);
                let outs = self.o.watch(host.clone(), target(&chan(c)), now);
                if !same {
                    self.reads.clear();
                    self.answered = false;
                }
                self.sent(outs);
            }
            7 => {
                note = format!("link {}", if self.connected { "down" } else { "up" });
                self.connected = !self.connected;
                self.answered = false;
                if !self.connected {
                    self.reads.clear();
                }
                let outs = self.o.on_connection(&host, self.connected, now);
                self.sent(outs);
            }
            8..=12 => {
                // The daemon's answer to the watch: pending, complete, or a service still starting.
                let Some(w) = self.o.watch.as_ref().filter(|w| self.connected && w.fill != Fill::Complete) else { return self.trail.push("no watch to answer".into()) };
                let (target, kind) = (w.target.clone(), self.rng.below(10));

                note = format!("watched {kind}");
                let reply = match kind {
                    0 => ChatReply::Refused(ChatCode::Unavailable),
                    1..=4 => ChatReply::Done(ChatWatchRes { state: ChatWatchState::Pending }),
                    _ => ChatReply::Done(ChatWatchRes { state: ChatWatchState::Complete }),
                };
                self.answered = kind != 0;
                let outs = self.o.on_evt(&host, ChatEvt::Watched { target, reply }, now);
                self.sent(outs);
            }
            13..=17 => {
                if self.reads.is_empty() {
                    return self.trail.push("no read to answer".into());
                }
                let i = self.rng.below(self.reads.len() as u64) as usize;
                let (req, at_send) = self.reads.remove(i);
                let ch = req.target.channel.as_str().trim_start_matches('C').parse::<usize>().unwrap() - 1;
                let refused = self.rng.below(5) == 0;
                let reply = if refused {
                    ChatReply::Refused(if self.rng.below(2) == 0 { ChatCode::Busy } else { ChatCode::Limited })
                } else if let Some(ChatUpper::Before(floor)) = &req.upper {
                    let limited = self.rng.below(6) == 0;
                    self.page_reply(ch, 0, Some(number(floor)), limited)
                } else {
                    let upto = if self.rng.below(2) == 0 { at_send } else { self.world[ch] };
                    self.page_reply(ch, upto, None, false)
                };
                note = format!("history {} refused={refused}", if req.upper.is_some() { "page" } else { "snapshot" });
                let snapshot = req.upper.is_none();
                let outs = self.o.on_evt(&host, ChatEvt::History { req, reply }, now);
                self.snapshots += u32::from(snapshot && !refused);
                self.sent(outs);
            }
            18 | 19 => {
                // A loss: the daemon's bus dropped events, or a status lists the channel, after some messages nobody told.
                let Some(on) = self.watched_channel().filter(|_| self.connected) else { return self.trail.push("no loss".into()) };
                let lost = self.rng.below(46) as u32;
                self.world[on] += lost;
                note = format!("loss +{lost}");
                let outs = if self.rng.below(2) == 0 { self.o.on_bus_lost(&host, "chat.changed", now) } else { self.o.on_evt(&host, status(false, &[&chan(on)]), now) };
                self.answered = false;
                self.sent(outs);
            }
            20 => {
                note = "reader at the oldest".into();
                self.o.reaches(true);
                let outs = self.o.tick(now);
                self.sent(outs);
            }
            _ => {
                let dt = [1, 20, 300, 1_200, 6_000, 61_000][self.rng.below(6) as usize];
                self.now += Duration::from_millis(dt);
                note = format!("tick +{dt} ms");
                let outs = self.o.tick(self.now);
                self.sent(outs);
            }
        }
        self.trail.push(note);
    }

    /// What the owner holds is always the watched channel's, within its bounds, and in `Complete` one run of consecutive
    /// messages ending at the channel's newest, with a floor wherever older history is owed.
    fn check(&self, seed: u64) {
        let trail = || format!("seed {seed}: {}", self.trail.join(", "));
        assert!(self.o.parked.len() <= PARKED && self.o.parked.iter().all(|p| p.records.len() <= KEPT), "parked bounds; {}", trail());
        let Some(w) = self.o.watch.as_ref() else { return };
        assert!(w.records.len() <= CEILING, "the live bound; {}", trail());
        assert!(w.records.values().all(|(r, _)| r.channel == w.target.channel.as_str()), "another channel's record; {}", trail());
        if w.fill == Fill::Complete && !w.records.is_empty() {
            let mut ids: Vec<u32> = w.records.keys().map(number).collect();
            ids.sort_unstable();
            let c = self.watched_channel().unwrap();
            assert!(ids.windows(2).all(|p| p[1] == p[0] + 1), "a hole in {ids:?}; {}", trail());
            assert_eq!(*ids.last().unwrap(), self.world[c], "not ending at the newest; {}", trail());
            assert!(ids[0] == 1 || w.floor.is_some() || w.stop == Some(Stop::Hides), "no floor or word with older history owed, held {ids:?}; {}", trail());
        }
    }
}

/// The owner's rule for what it holds, walked: 12,000 seeds of 40 steps over three channels of row switches, link losses and
/// returns, change events, lost messages, snapshots as of the read's send or its reply, refused reads and older pages.
#[test]
fn a_walk_over_three_channels_leaves_no_hole_and_a_floor_wherever_one_is_owed() {
    let mut snapshots = 0;
    for seed in 0..12_000u64 {
        let mut w = Walk { o: ChatOwner::default(), rng: Rng(seed), world: [0; 3], connected: false, answered: false, reads: Vec::new(), now: Instant::now(), trail: Vec::new(), snapshots: 0 };
        w.o.on_connection(&host(), true, w.now);
        w.connected = true;
        for _ in 0..40 {
            w.step();
            w.check(seed);
        }
        snapshots += w.snapshots;
    }
    assert!(snapshots > 4_000, "the walk lands snapshots: {snapshots}");
}

/// A park of a whole state keeps what it held as history: the snapshot of the take-up that reaches back to it keeps it.
#[test]
fn a_snapshot_reaching_back_to_a_parked_whole_state_keeps_what_it_held() {
    let t0 = Instant::now();
    let mut o = complete_with(t0, &["100.000001", "101.000001", "102.000001"]);
    o.stop();
    assert!(is_watch(&o.watch(host(), target("C1"), t0 + PACE)));
    snapshot_overlapping(&mut o, t0 + PACE, 101..=120);
    assert_eq!(held(&o), 21, "100 stays below the snapshot's oldest");
}

/// A channel whose older history Slack's plan hides: 82..=101 held with a floor, the reader at the oldest, a page 62..=81
/// answered `limited`. Hides is a fact about the history below the held records, which neither a row switch nor a link change
/// alters, so it survives both, and the snapshot after either that reaches back keeps what is held and the word.
fn hidden_below_62(t0: Instant) -> ChatOwner {
    let mut o = ChatOwner::default();
    o.on_connection(&host(), true, t0);
    assert!(is_watch(&o.watch(host(), target("C1"), t0)));
    snapshot_overlapping(&mut o, t0, 82..=101);
    o.reaches(true);
    let req = match o.tick(t0).as_slice() {
        [(_, OutgoingReq::ChatHistory { req })] => req.clone(),
        other => panic!("one page read expected, got {} requests", other.len()),
    };
    let recs: Vec<_> = (62..=81).map(|i| record(&format!("{i}.000001"), "C1")).collect();
    let reply = ChatReply::Done(serde_json::from_value(serde_json::json!({ "records": recs, "next": "older", "limited": true })).unwrap());
    o.on_evt(&host(), ChatEvt::History { req, reply }, t0);
    assert_eq!((held(&o), o.older_words().as_deref()), (40, Some("your Slack plan hides older messages")));
    o
}

#[test]
fn hidden_history_survives_a_switch_back() {
    let t0 = Instant::now();
    let mut o = hidden_below_62(t0);
    o.stop();
    assert!(is_watch(&o.watch(host(), target("C1"), t0 + PACE)));
    snapshot_overlapping(&mut o, t0 + PACE, 82..=101);
    assert_eq!((held(&o), o.older_words().as_deref()), (40, Some("your Slack plan hides older messages")));
}

#[test]
fn hidden_history_survives_a_links_return() {
    let t0 = Instant::now();
    let mut o = hidden_below_62(t0);
    o.on_connection(&host(), false, t0 + PACE);
    assert!(is_watch(&o.on_connection(&host(), true, t0 + PACE)));
    snapshot_overlapping(&mut o, t0 + PACE, 82..=101);
    assert_eq!((held(&o), o.older_words().as_deref()), (40, Some("your Slack plan hides older messages")));
}

use sot_protocol::ops::ChatCounts;

fn counted(posts: Option<u16>) -> ChatCounts {
    let channels: Vec<_> = posts.iter().map(|p| serde_json::json!({ "workspace": "T1", "channel": "C1", "posts": p, "rows": ["repo__box"] })).collect();
    serde_json::from_value(serde_json::json!({ "channels": channels })).unwrap()
}

fn seen_ts(out: Option<Out>) -> Ts {
    match out {
        Some((h, OutgoingReq::ChatSeen { req })) => {
            assert_eq!((h, req.target, req.thread), (host(), target("C1"), None));
            req.ts
        }
        other => panic!("one seen expected, got {other:?}"),
    }
}

/// The hub is told the newest held record was seen once for each new newest, while the drawer shows a whole channel at the
/// newest; and again at each state of its counts that still shows a count for the row, never at one that shows none.
#[test]
fn the_drawer_tells_the_hub_once_when_the_newest_is_in_view() {
    let now = Instant::now();
    let mut o = complete_with(now, &["1700000001.000100", "1700000002.000100"]);
    let mut counts = PostCounts::default();
    assert!(o.seen(&counts).is_none(), "nothing while the drawer shows no records");
    o.shown(true);
    assert_eq!(seen_ts(o.seen(&counts)), ts("1700000002.000100"));
    assert!(o.seen(&counts).is_none(), "once for each newest");
    let put = serde_json::json!({ "workspace": "T1", "channel": "C1", "put": [record("1700000003.000100", "C1")], "deleted": [] });
    o.on_evt(&host(), ChatEvt::Changed(serde_json::from_value(put).unwrap()), now);
    assert_eq!(seen_ts(o.seen(&counts)), ts("1700000003.000100"), "a new newest");
    counts.told(&host(), counted(Some(1)));
    assert_eq!(seen_ts(o.seen(&counts)), ts("1700000003.000100"), "a state that still shows a count: again");
    assert!(o.seen(&counts).is_none());
    counts.told(&host(), counted(None));
    assert!(o.seen(&counts).is_none(), "a state that shows none: nothing");
    o.on_connection(&host(), false, now);
    counts.told(&host(), counted(Some(1)));
    assert!(o.seen(&counts).is_none(), "nothing while the link is down");
}

/// The channel is read, for the hub and for the strip, only while the drawer shows its records at the newest of a whole
/// watch: the same test that `seen` asks, and the watched host and target are what it names.
#[test]
fn a_channel_is_read_only_at_the_newest_of_a_whole_watch_with_its_records_shown() {
    let now = Instant::now();
    let mut o = complete_with(now, &["1700000001.000100"]);
    assert!(o.at_newest().is_none(), "records not shown");
    o.shown(true);
    assert_eq!(o.at_newest().map(|(h, t)| (h.clone(), t.clone())), Some((host(), target("C1"))));
    o.anchored(Some(ts("1700000001.000100")));
    assert!(o.at_newest().is_none(), "scrolled up");
    o.anchored(None);
    o.on_bus_lost(&host(), "chat.changed", now + PACE);
    assert!(o.at_newest().is_none(), "the state is not whole");
    assert!(ChatOwner::default().at_newest().is_none(), "no watch");
}

/// A reader scrolled up, a watch that is not whole, a thread or a modal screen over the records (`shown` false) or no
/// channel have seen nothing of the newest: nothing is told.
#[test]
fn a_reader_scrolled_up_tells_nothing() {
    let now = Instant::now();
    let counts = PostCounts::default();
    let mut o = complete_with(now, &["1700000001.000100"]);
    o.shown(true);
    o.anchored(Some(ts("1700000001.000100")));
    assert!(o.seen(&counts).is_none(), "scrolled up");
    o.anchored(None);
    o.shown(false);
    assert!(o.seen(&counts).is_none(), "records covered or the drawer hidden");
    o.shown(true);
    o.on_bus_lost(&host(), "chat.changed", now + PACE);
    assert!(o.seen(&counts).is_none(), "the state is not whole");
    assert!(ChatOwner::default().seen(&counts).is_none(), "no watch");
    let mut o = complete_with(now, &["1700000001.000100"]);
    o.shown(true);
    assert_eq!(seen_ts(o.seen(&counts)), ts("1700000001.000100"), "at the newest of a whole state it is told");
}
