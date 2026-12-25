//! The counts of new posts through the daemon's own composition, against the exported fake Slack with a live socket: the
//! hub counts what is posted in a paired channel by anyone but the person, names the sessions that show it, and tells each window.

use super::chat_ops_tests::{code, connect, connect_counting, rig, rig_delivering, target, Conn, Rig};
use super::chat_watch_tests::{after_hello, asks_as_person, live, message, stamp, until, Levers};
use crate::chat::tests::row;
use crate::rows::WorkspaceChanged;
use sot_chat::count::{AskPace, Count};
use sot_chat::delivery::Timing;
use sot_chat::fake_slack::{FakeSlack, History};
use serde_json::{json, Value};
use sot_protocol::ops::{op, ChatChannel, ChatCounts, ChatMarks, ChatTarget};
use std::sync::Arc;
use std::time::Duration;

/// The rig once its service's socket has said hello and the counts' task runs on the services' workspace bus.
async fn counting(fake: &FakeSlack) -> Rig {
    counting_in(rig(fake).await).await
}

async fn counting_in(rig: Rig) -> Rig {
    let target = ChatTarget { row: rig.alpha.clone(), workspace: "T0AAAA".into(), channel: ChatChannel::try_from("C0AAAA".to_string()).unwrap() };
    after_hello(&rig.services.chat, &rig.rows, &target).await;
    rig.services.chat.start_counts(rig.rows.clone(), rig.services.ws_events_tx.subscribe());
    rig
}

/// A member's post in `channel`: sent as Slack's socket sends it, under its own envelope.
fn post(lv: &Levers, channel: &str, n: u32) {
    lv.feed.send(message(channel, n)).unwrap();
}

fn posts(rig: &Rig, channel: &str) -> usize {
    rig.services.chat.hub().count_of("T0AAAA", channel).map_or(0, |c| c.posts)
}

/// The sessions the published counts name for `channel`.
fn named(rig: &Rig, channel: &str) -> Option<Vec<String>> {
    rig.services.chat.hub().counts().channels.iter().find(|c| c.channel.as_str() == channel).map(|c| c.rows.clone())
}

fn made(rig: &Rig) {
    let _ = rig.services.ws_events_tx.send(WorkspaceChanged { action: "create".into(), slug: "x".into(), workspace_id: "x".into() });
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_post_in_a_paired_channel_that_neither_delivers_nor_is_watched_is_counted() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    assert!(rig.services.chat.hub().slots().is_empty(), "something watches the channel");
    post(&lv, "C0AAAA", 1);
    post(&lv, "C0AAAA", 2);
    post(&lv, "C0BBBB", 3);
    until("the posts are counted", || posts(&rig, "C0AAAA") == 2 && posts(&rig, "C0BBBB") == 1).await;
    assert_eq!(rig.services.chat.hub().count_of("T0AAAA", "C0AAAA"), Some(Count { posts: 2, ..Count::default() }));
    // A channel the plan does not map is nobody's, and no post of it is kept.
    post(&lv, "C0ZZZZ", 4);
    post(&lv, "C0AAAA", 5);
    until("the later post is counted", || posts(&rig, "C0AAAA") == 3).await;
    assert_eq!(rig.services.chat.hub().count_of("T0AAAA", "C0ZZZZ"), Some(Count::default()));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_counts_name_every_session_of_the_folder_and_no_channel_without_one() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let second = rig.rows.insert(row("alpha2", &rig.folders[0])).workspace_id.clone();
    post(&lv, "C0AAAA", 1);
    post(&lv, "C0BBBB", 2);
    until("both channels are named", || named(&rig, "C0AAAA").is_some() && named(&rig, "C0BBBB").is_some()).await;
    let mut both = named(&rig, "C0AAAA").unwrap();
    both.sort();
    let mut want = vec![rig.alpha.clone(), second.clone()];
    want.sort();
    assert_eq!(both, want, "every session of the folder");
    assert_eq!(named(&rig, "C0BBBB"), Some(vec![rig.beta.clone()]));
    // The inert anchor is no session, and a channel left with none is left out.
    rig.rows.set_default(&rig.alpha);
    rig.rows.remove_by_id(&rig.beta).unwrap();
    made(&rig);
    until("the anchor and the removed session are gone", || named(&rig, "C0BBBB").is_none() && named(&rig, "C0AAAA") == Some(vec![second.clone()])).await;
    assert_eq!(posts(&rig, "C0BBBB"), 1, "the count is the hub's, not the sessions'");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_made_in_a_counted_folder_is_named_at_once() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    // The only session of the folder goes, and then a count arrives: no session shows it.
    rig.rows.remove_by_id(&rig.alpha).unwrap();
    post(&lv, "C0AAAA", 1);
    until("the post is counted", || posts(&rig, "C0AAAA") == 1).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(named(&rig, "C0AAAA"), None, "a channel with no session was published");
    // A session made, and the bus says so: the count is named to it, with nothing else changed.
    let made_id = rig.rows.insert(row("alpha-new", &rig.folders[0])).workspace_id.clone();
    made(&rig);
    until("the new session is named", || named(&rig, "C0AAAA") == Some(vec![made_id.clone()])).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_service_takes_its_counts_with_it() {
    use crate::lifecycle::retire::Participant;
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    post(&lv, "C0AAAA", 1);
    until("the count is published", || named(&rig, "C0AAAA").is_some()).await;
    let chat: Arc<_> = rig.services.chat.clone();
    chat.request_stop();
    assert!(chat.wait_retired(std::time::Duration::from_secs(60)));
    until("the counts are gone", || rig.services.chat.hub().counts().channels.is_empty()).await;
    assert_eq!(rig.services.chat.hub().count_of("T0AAAA", "C0AAAA"), None, "the counter outlived its service");
}

/// The next counts a window is told that `want` accepts, within 60 s; states it passes over are earlier ones, and one told
/// before the reply of a request already answered is among them (`Conn::event`).
async fn told(c: &mut Conn, want: impl Fn(&ChatCounts) -> bool) -> ChatCounts {
    let read = async {
        loop {
            let frame = c.event().await;
            if frame.op == op::CHAT_COUNTS {
                let counts: ChatCounts = serde_json::from_value(frame.payload).unwrap();
                if want(&counts) {
                    return counts;
                }
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(60), read).await.expect("the counts a test waits for were never told")
}

/// What `c` is told before its answer to a ping: the ops of its events.
async fn events_before_a_ping(c: &mut Conn) -> Vec<String> {
    c.ask(900, op::PING, json!({})).await;
    c.passed.drain(..).map(|event| event.op).collect()
}

fn empty(c: &ChatCounts) -> bool {
    c.channels.is_empty()
}

async fn seen(c: &mut Conn, id: u64, row: &str, channel: &str, ts: &str) -> Value {
    c.ask(id, op::CHAT_SEEN, json!({"target": target(row, channel), "ts": ts})).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_window_that_reads_counts_is_told_each_change_and_a_shell_client_nothing() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let (mut shell, mut window) = (connect(rig.services.clone()).await, connect_counting(rig.services.clone()).await);
    // Right after its hello the window is told the state, here nothing counted.
    assert!(told(&mut window, empty).await.channels.is_empty());
    post(&lv, "C0AAAA", 1);
    let one = told(&mut window, |c| c.channels.len() == 1).await;
    assert_eq!((one.channels[0].posts, one.channels[0].channel.as_str()), (1, "C0AAAA"));
    post(&lv, "C0AAAA", 2);
    assert_eq!(told(&mut window, |c| c.channels.first().is_some_and(|c| c.posts == 2)).await.channels.len(), 1);
    // A window that connects later is told the latest at once, and a client that did not ask is told no counts at all.
    let mut later = connect_counting(rig.services.clone()).await;
    assert_eq!(told(&mut later, |_| true).await.channels[0].posts, 2);
    assert!(!events_before_a_ping(&mut shell).await.iter().any(|o| o == op::CHAT_COUNTS));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_seen_from_one_window_clears_the_count_in_every_window() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let (mut a, mut b) = (connect_counting(rig.services.clone()).await, connect_counting(rig.services.clone()).await);
    post(&lv, "C0AAAA", 1);
    post(&lv, "C0AAAA", 2);
    post(&lv, "C0BBBB", 3);
    for w in [&mut a, &mut b] {
        told(w, |c| c.channels.len() == 2 && c.channels.iter().any(|c| c.posts == 2)).await;
    }
    // A seen from a thread's view changes nothing, and is answered as any other.
    let thread = a.ask(6, op::CHAT_SEEN, json!({"target": target(&rig.alpha, "C0AAAA"), "thread": stamp(1), "ts": stamp(2)})).await;
    assert_eq!(code(&thread), "none");
    assert_eq!(posts(&rig, "C0AAAA"), 2);
    assert_eq!(code(&seen(&mut a, 7, &rig.alpha, "C0AAAA", &stamp(2)).await), "none");
    // Both windows are told the channel is clear, the other channel kept.
    for w in [&mut a, &mut b] {
        let now = told(w, |c| c.channels.len() == 1).await;
        assert_eq!(now.channels[0].channel.as_str(), "C0BBBB");
    }
    // A mark never moves back: an older seen changes nothing a later post does not.
    assert_eq!(code(&seen(&mut a, 8, &rig.alpha, "C0AAAA", &stamp(1)).await), "none");
    post(&lv, "C0AAAA", 4);
    assert_eq!(told(&mut b, |c| c.channels.len() == 2).await.channels.iter().find(|c| c.channel.as_str() == "C0AAAA").unwrap().posts, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_persons_own_post_clears_what_came_before_it() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    post(&lv, "C0AAAA", 1);
    post(&lv, "C0AAAA", 2);
    let counts = told(&mut window, |c| c.channels.first().is_some_and(|c| c.posts == 2)).await;
    assert_eq!(counts.channels[0].first.as_ref().map(|t| t.as_str()), Some(stamp(1).as_str()), "the oldest new post is named");
    let mut own = message("C0AAAA", 3);
    own["payload"]["event"]["user"] = json!("U0OWNER");
    lv.feed.send(own).unwrap();
    told(&mut window, empty).await;
}

/// A post in C0AAAA by `user`, or a reply in `thread`.
fn say(lv: &Levers, n: u32, user: &str, thread: Option<u32>) {
    let mut m = message("C0AAAA", n);
    m["payload"]["event"]["user"] = json!(user);
    if let Some(t) = thread {
        m["payload"]["event"]["thread_ts"] = json!(stamp(t));
    }
    lv.feed.send(m).unwrap();
}

/// Another member's reply in the thread of the person's own post is told apart from the channel's posts, is not read with the
/// channel, and is cleared in every window by one window's seen of the thread, or by the person's own reply.
#[tokio::test(flavor = "multi_thread")]
async fn a_reply_in_the_persons_thread_is_counted_until_the_thread_is_seen() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let (mut a, mut b) = (connect_counting(rig.services.clone()).await, connect_counting(rig.services.clone()).await);
    let replies = |c: &ChatCounts, n: u16| c.channels.first().is_some_and(|c| (c.posts, c.replies) == (0, n));
    say(&lv, 1, "U0OWNER", None);
    say(&lv, 2, "U0MEMBER", Some(1));
    let counts = told(&mut a, |c| replies(c, 1)).await;
    let threads: Vec<_> = counts.channels[0].threads.iter().map(|t| (t.thread.as_str().to_string(), t.first.as_str().to_string(), t.replies)).collect();
    assert_eq!((&counts.channels[0].first, threads), (&None, vec![(stamp(1), stamp(2), 1)]), "the thread and its oldest new reply are named");
    assert_eq!(code(&seen(&mut a, 7, &rig.alpha, "C0AAAA", &stamp(9)).await), "none");
    assert_eq!(rig.services.chat.hub().count_of("T0AAAA", "C0AAAA").unwrap().replies, 1, "the channel's seen read the reply");
    let thread = a.ask(8, op::CHAT_SEEN, json!({"target": target(&rig.alpha, "C0AAAA"), "thread": stamp(1), "ts": stamp(2)})).await;
    assert_eq!(code(&thread), "none");
    told(&mut a, empty).await;
    say(&lv, 3, "U0MEMBER", Some(1));
    told(&mut b, |c| replies(c, 1)).await;
    say(&lv, 4, "U0OWNER", Some(1));
    told(&mut b, empty).await;
}

/// A post naming the person is told to the window as a mention among the channel's posts, and a post that names no one, or
/// names the whole channel, is not.
#[tokio::test(flavor = "multi_thread")]
async fn a_post_that_mentions_the_person_counts_as_a_mention() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    let saying = |n: u32, text: &str| {
        let mut m = message("C0AAAA", n);
        m["payload"]["event"]["text"] = json!(text);
        lv.feed.send(m).unwrap();
    };
    saying(1, "no one in particular");
    saying(2, "<!channel> all hands");
    let counts = told(&mut window, |c| c.channels.first().is_some_and(|c| c.posts == 2)).await;
    assert_eq!((counts.channels[0].posts, counts.channels[0].mentions), (2, 0), "no mention yet");
    saying(3, "<@U0OWNER> could you look");
    let counts = told(&mut window, |c| c.channels.first().is_some_and(|c| c.posts == 3)).await;
    assert_eq!((counts.channels[0].posts, counts.channels[0].mentions), (3, 1), "one of the three names the person");
    assert_eq!(rig.services.chat.hub().count_of("T0AAAA", "C0AAAA"), Some(Count { posts: 3, mentions: 1, ..Count::default() }));
}

/// What the hub's own app posts in C0AAAA, as Slack gives it: its bot's `user` and `bot_id`, and `more`.
fn by_app(ts: &str, more: Value) -> Value {
    let mut said = json!({"type": "message", "channel": "C0AAAA", "user": "U0BOT", "bot_id": "B0BOT", "ts": ts, "text": "a report"});
    said.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    said
}

/// The socket's event of a message.
fn event(n: u32, said: Value) -> Value {
    json!({"type": "events_api", "envelope_id": format!("env-{n}"), "payload": {"team_id": "T0AAAA", "event": said}})
}

/// Each post the hub's own app makes for a session is counted: a text post, with the session's name as its author or with
/// none of its marks, and a file's share, as the `file_share` event and as the form with no `subtype`. A `file_shared` event is
/// no message, so a share is never two. Another app's post counts too, and a session's reply that names the person is a mention
/// in a thread they never posted in.
#[tokio::test(flavor = "multi_thread")]
async fn a_sessions_posts_are_counted_and_its_reply_naming_the_person_is_a_mention() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    let (author, file) = ("build-1 (row via Ship of Tools)", json!([{"id": "F0FILE", "name": "fig.png", "mimetype": "image/png", "size": 9}]));
    for (n, more) in [
        (1, json!({"subtype": "bot_message", "username": author})),
        (2, json!({})),
        (3, json!({"subtype": "file_share", "text": format!("{author}: a figure"), "files": file})),
        (4, json!({"type": "file_shared", "file_id": "F0FILE", "channel_id": "C0AAAA"})),
        (5, json!({"text": author, "files": file})),
        (6, json!({"user": null, "bot_id": "B0OTHER", "subtype": "bot_message"})),
    ] {
        lv.feed.send(event(n, by_app(&stamp(n), more))).unwrap();
    }
    let counts = told(&mut window, |c| c.channels.first().is_some_and(|c| c.posts == 5)).await;
    assert_eq!((counts.channels[0].mentions, counts.channels[0].replies), (0, 0));
    let reply = |n: u32, text: &str| lv.feed.send(event(n, by_app(&stamp(n), json!({"username": author, "thread_ts": stamp(1), "text": text})))).unwrap();
    reply(7, "a step is done");
    reply(8, "<@U0OWNER> the run is done");
    let counts = told(&mut window, |c| c.channels.first().is_some_and(|c| c.replies > 0)).await;
    let c = &counts.channels[0];
    assert_eq!((c.posts, c.mentions, c.replies, c.reply_mentions), (5, 0, 1, 1), "the reply that names no one is in nobody's thread");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_seen_for_a_stale_row_changes_nothing() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    post(&lv, "C0AAAA", 1);
    told(&mut window, |c| c.channels.len() == 1).await;
    // A row that is gone, and a row of another folder named with this channel: each is refused and the count stands.
    assert_eq!(code(&seen(&mut window, 7, "ws-gone-0000", "C0AAAA", &stamp(1)).await), "stale_row");
    assert_eq!(code(&seen(&mut window, 8, &rig.beta, "C0AAAA", &stamp(1)).await), "stale_mapping");
    assert_eq!(posts(&rig, "C0AAAA"), 1);
    assert_eq!(code(&seen(&mut window, 9, &rig.alpha, "C0AAAA", &stamp(1)).await), "none");
    told(&mut window, empty).await;
}

/// A Slack timestamp `seconds` from the clock the daemon starts its counts at.
fn clock(seconds: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    format!("{}.000100", now + seconds)
}

/// Slack ends the socket as it routinely does, and the client takes another: a new hello.
fn drop_socket(lv: &Levers) {
    lv.feed.send(json!({"type": "disconnect", "reason": "refresh_requested"})).unwrap();
}

fn reads(lv: &Levers) -> usize {
    lv.channel.lock().unwrap().as_ref().map_or(0, |h| h.asked().len())
}

/// The catch-up's reads the fake saw, as the channels they asked for: a channel's newest page with no `oldest` bound, where
/// the mail pass's reads always have one.
fn catch_up_reads(fake: &FakeSlack) -> Vec<String> {
    fake.seen().iter().filter(|s| s.path().ends_with("/conversations.history") && s.param("oldest").is_none()).filter_map(|s| s.param("channel")).collect()
}

/// A post made while the socket was down is counted when the socket is back, once however many times it is down; a post
/// the page holds that was made before the daemon started is not, and the first socket's hello reads nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_post_made_while_the_socket_was_down_is_counted_once() {
    let (fake, lv) = live().await;
    // The channel already holds a post made after the start, which no socket event brings: the start does not read it.
    *lv.channel.lock().unwrap() = Some(Arc::new(History::new().post(&stamp(1)).post(&clock(5)).post(&clock(-3600))));
    let rig = counting(&fake).await;
    post(&lv, "C0AAAA", 1);
    until("the live post is counted", || posts(&rig, "C0AAAA") == 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!((reads(&lv), posts(&rig, "C0AAAA")), (0, 1), "the start read nothing, and counted nothing it read");
    drop_socket(&lv);
    until("the post made while the socket was down is counted", || posts(&rig, "C0AAAA") == 2).await;
    let first = reads(&lv);
    assert!(first >= 1, "the hello after the first read the page");
    drop_socket(&lv);
    until("the next hello reads the page again", || reads(&lv) > first).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(posts(&rig, "C0AAAA"), 2, "a page read again counts nothing twice: the live post, the new one, and not the old one");
}

/// The catch-up reads the mapped channels one at a time, a read pace apart: of the rig's two channels the second is asked for
/// a pace after the read before it (a second gap, as a socket made again may bring, starts the round again, so the first
/// channel may be asked for twice), and neither is asked for at the first hello.
#[tokio::test(flavor = "multi_thread")]
async fn the_catch_up_reads_one_channel_at_a_time_a_read_pace_apart() {
    let (fake, lv) = live().await;
    *lv.channel.lock().unwrap() = Some(Arc::new(History::new().post(&stamp(1))));
    let rig = counting(&fake).await;
    assert!(catch_up_reads(&fake).is_empty(), "the first hello read a channel");
    drop_socket(&lv);
    until("the second channel was read", || catch_up_reads(&fake).iter().any(|c| c == "C0BBBB")).await;
    let channels = catch_up_reads(&fake);
    let asked = lv.channel.lock().unwrap().as_ref().unwrap().asked();
    let at = channels.iter().position(|c| c == "C0BBBB").unwrap();
    assert!(at > 0 && channels[at - 1] == "C0AAAA", "the second channel was not read after the first: {channels:?}");
    let gap = asked[at].duration_since(asked[at - 1]);
    assert!(gap >= sot_chat::delivery::Timing::PRODUCT.read_pace * 9 / 10, "the second read came {gap:?} after the one before it");
    drop(rig);
}

/// A session's text post and its file's share made while the socket was down are counted where the channel delivers mail as
/// where it does not: a pass hands over mail alone, which a session's post never is, so the channel's newest page is read there too.
#[tokio::test(flavor = "multi_thread")]
async fn a_sessions_post_made_while_the_socket_was_down_is_counted_whether_or_not_the_channel_delivers() {
    for delivers in [false, true] {
        let (fake, lv) = live().await;
        let share = json!({"text": "build-1 (row via Ship of Tools)", "files": [{"id": "F0FILE"}]});
        *lv.channel.lock().unwrap() = Some(Arc::new(History::new().raw(by_app(&clock(5), json!({}))).raw(by_app(&clock(6), share))));
        let rig = counting_in(if delivers { rig_delivering(&fake).await } else { rig(&fake).await }).await;
        lv.feed.send(event(1, by_app(&stamp(1), json!({})))).unwrap();
        until("the session's live post is counted", || posts(&rig, "C0AAAA") == 1).await;
        drop_socket(&lv);
        until(&format!("its posts made while the socket was down are counted, delivering: {delivers}"), || posts(&rig, "C0AAAA") == 3).await;
    }
}

/// A deleted post the socket never told leaves the count when a page that spans it lacks it.
#[tokio::test(flavor = "multi_thread")]
async fn a_post_deleted_while_the_socket_was_down_leaves_the_count() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    for n in [1, 2, 3] {
        post(&lv, "C0AAAA", n);
    }
    until("three live posts are counted", || posts(&rig, "C0AAAA") == 3).await;
    *lv.channel.lock().unwrap() = Some(Arc::new(History::new().post(&stamp(1)).post(&stamp(3))));
    drop_socket(&lv);
    until("the deleted post leaves", || posts(&rig, "C0AAAA") == 2).await;
}

/// The rig with the read markers asked for every 50 ms, and those Slack gave none for no later than that.
async fn asking(fake: &FakeSlack) -> Rig {
    let rig = counting(fake).await;
    let marks = AskPace { every: Duration::from_millis(50), apart: Duration::from_millis(10), refused: Duration::from_millis(50) };
    rig.services.chat.hub().set_timing(Timing { marks, ..Timing::PRODUCT });
    rig
}

/// The channels whose read marker, or a thread's of theirs, was asked for under the person's token.
fn markers(fake: &FakeSlack) -> Vec<String> {
    let asks = |path: &str| path.ends_with("/conversations.info") || path.ends_with("/conversations.replies");
    fake.seen().iter().filter(|s| asks(&s.path()) && asks_as_person(s)).filter_map(|s| s.param("channel")).collect()
}

fn marks(c: &ChatCounts) -> Option<ChatMarks> {
    c.channels.first().map(|c| c.marks)
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_in_slack_clears_the_count_at_the_next_ask() {
    let (fake, lv) = live().await;
    *lv.marker.lock().unwrap() = Some(Ok(stamp(0)));
    let rig = asking(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    post(&lv, "C0AAAA", 1);
    post(&lv, "C0AAAA", 2);
    told(&mut window, |c| marks(c) == Some(ChatMarks::Slack) && c.channels[0].posts == 2).await;
    // The person reads the first in Slack's own app, then the second.
    *lv.marker.lock().unwrap() = Some(Ok(stamp(1)));
    told(&mut window, |c| c.channels.first().is_some_and(|c| c.posts == 1)).await;
    *lv.marker.lock().unwrap() = Some(Ok(stamp(2)));
    told(&mut window, empty).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_a_thread_in_slack_clears_its_replies_at_the_next_ask() {
    let (fake, lv) = live().await;
    *lv.marker.lock().unwrap() = Some(Ok(stamp(0)));
    *lv.thread_marker.lock().unwrap() = Some(Ok(stamp(0)));
    let rig = asking(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    say(&lv, 1, "U0OWNER", None);
    say(&lv, 2, "U0MEMBER", Some(1));
    say(&lv, 3, "U0MEMBER", Some(1));
    post(&lv, "C0AAAA", 4);
    let counted = |posts: u16, replies: u16| move |c: &ChatCounts| c.channels.first().is_some_and(|c| (c.posts, c.replies) == (posts, replies));
    told(&mut window, counted(1, 2)).await;
    // The person reads the first reply in Slack's own app, then the thread to its end; the channel's post stays.
    *lv.thread_marker.lock().unwrap() = Some(Ok(stamp(2)));
    told(&mut window, counted(1, 1)).await;
    *lv.thread_marker.lock().unwrap() = Some(Ok(stamp(9)));
    told(&mut window, counted(1, 0)).await;
}

/// A login made before the two history permissions: the threads' ask says so and keeps their replies, and the channel's own ask
/// goes on clearing its posts, whichever Slack refuses first.
#[tokio::test(flavor = "multi_thread")]
async fn a_login_without_the_history_scopes_still_clears_top_level_posts() {
    let (fake, lv) = live().await;
    *lv.marker.lock().unwrap() = Some(Ok(stamp(0)));
    *lv.thread_marker.lock().unwrap() = Some(Err("missing_scope"));
    let rig = asking(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    say(&lv, 1, "U0OWNER", None);
    say(&lv, 2, "U0MEMBER", Some(1));
    post(&lv, "C0AAAA", 3);
    told(&mut window, |c| marks(c) == Some(ChatMarks::NoThreadScope) && (c.channels[0].posts, c.channels[0].replies) == (1, 1)).await;
    *lv.marker.lock().unwrap() = Some(Ok(stamp(3)));
    let now = told(&mut window, |c| c.channels.first().is_some_and(|c| c.posts == 0)).await;
    assert_eq!((now.channels[0].replies, now.channels[0].marks), (1, ChatMarks::NoThreadScope));
    // The permissions are added in Slack, and the hub's token is the same.
    *lv.thread_marker.lock().unwrap() = Some(Ok(stamp(2)));
    told(&mut window, empty).await;
}

/// A login made before the two read permissions: the channel says so, the person's token is kept and still posts, a window's
/// seen still clears, and the log says the answer once however often it comes (its capture is one thread's, so the test runs on one).
#[tokio::test]
async fn a_login_without_the_read_scopes_keeps_posting_and_clears_by_the_window_alone() {
    let log = sot_platform::test_log::capture();
    let (fake, lv) = live().await;
    *lv.marker.lock().unwrap() = Some(Err("missing_scope"));
    let rig = asking(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    post(&lv, "C0AAAA", 1);
    told(&mut window, |c| marks(c) == Some(ChatMarks::NoScope)).await;
    until("the marker is asked for again", || markers(&fake).len() >= 3).await;
    let body = json!({"target": target(&rig.alpha, "C0AAAA"), "kind": "person", "name": "Ada", "text": "still here"});
    let posted = window.ask(7, op::CHAT_POST, body).await;
    assert_eq!(posted["outcome"], "posted", "{posted}");
    let sent = fake.seen();
    let sent = sent.iter().find(|s| s.path().ends_with("/chat.postMessage")).expect("a post reached Slack");
    assert!(asks_as_person(sent), "the post went out under another token");
    assert_eq!(code(&seen(&mut window, 8, &rig.alpha, "C0AAAA", &stamp(1)).await), "none");
    told(&mut window, empty).await;
    let said = log.text().matches("the person's read marker").count();
    assert_eq!(said, 1, "{}", log.text());
    assert!(log.text().contains("missing_scope"), "{}", log.text());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_slack_call_is_made_for_a_channel_with_no_count() {
    let (fake, lv) = live().await;
    *lv.marker.lock().unwrap() = Some(Ok(stamp(0)));
    let rig = asking(&fake).await;
    let mut window = connect_counting(rig.services.clone()).await;
    // The person's own post, and a reply in another's thread, count nothing.
    for (n, said) in [(1, json!({"user": "U0OWNER", "bot_id": null})), (2, json!({"thread_ts": stamp(0)}))] {
        lv.feed.send(event(n, by_app(&stamp(n), said))).unwrap();
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(markers(&fake), Vec::<String>::new(), "ten paces with no count");
    // A counted channel is asked for, alone, and no more once it is read.
    post(&lv, "C0BBBB", 3);
    until("the counted channel is asked for", || markers(&fake).len() >= 2).await;
    assert_eq!(code(&seen(&mut window, 7, &rig.beta, "C0BBBB", &stamp(3)).await), "none");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let asked = markers(&fake);
    assert!(asked.iter().all(|c| c == "C0BBBB"), "{asked:?}");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(markers(&fake).len(), asked.len(), "asked for with nothing counted");
}
