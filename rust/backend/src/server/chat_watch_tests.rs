//! The chat watches through real connections, against the exported fake Slack with a live socket.

use super::chat_ops_tests::{code, connect, rig, running, starter, watch, Conn, Rig, HOLD, OK};
use super::*;
use crate::chat::tests::{row, Home, SELF};
use crate::chat::watch::{Evt, Hub};
use crate::chat::{Chat, Status};
use crate::lifecycle::retire::{Participant, Registry};
use serde_json::{json, Value};
use sot_chat::config::{self, CONFIG_FILE};
use sot_chat::fake_slack::{eventually, FakeSlack, History, Identity, Posts, Reply, Upload};
use sot_chat::service::Status as ServiceStatus;
use sot_platform::test_hold::Holds;
use sot_protocol::ops::{ChatChannel, ChatService, ChatTarget, ChatWatchState};
use std::future::Future;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// What the fake answers a history call with, besides `OK` and `HOLD`.
pub(super) const FAIL: u8 = 3;
/// A bound no test relies on meeting: a wait that finishes is what a test asserts.
const LONG: Duration = Duration::from_secs(30);

async fn bounded<T>(what: &str, f: impl Future<Output = T>) -> T {
    tokio::time::timeout(LONG, f).await.unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// `eventually` with the file's own deadline, for waits on many snapshots at once.
pub(super) async fn until(what: &str, mut check: impl FnMut() -> bool) {
    bounded(what, async {
        while !check() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
}

/// The fake's levers: its history answer, a gate the first history call waits on, the socket's feed and what it saw.
pub(super) struct Levers {
    pub(super) mode: Arc<AtomicU8>,
    gate: Arc<Mutex<Option<std::sync::mpsc::Receiver<()>>>>,
    pub(super) feed: tokio::sync::mpsc::UnboundedSender<Value>,
    /// Envelopes the socket's client acknowledged.
    pub(super) acked: Arc<AtomicUsize>,
    /// When set, the channel the fake's history and replies answer as measured (`fake_slack::History`), in place of the
    /// empty page.
    pub(super) channel: Arc<Mutex<Option<Arc<History>>>>,
    /// While set, a thread read (`conversations.replies`) is answered 500, and counted in the second field.
    pub(super) replies_fail: Arc<std::sync::atomic::AtomicBool>,
    pub(super) replies_failed: Arc<AtomicUsize>,
    /// While set, a channel's name lookup (`conversations.info`) is never answered.
    names_hang: Arc<std::sync::atomic::AtomicBool>,
    /// History calls that reached the fake, counted before the gate.
    histories: Arc<AtomicUsize>,
    /// Permits the socket takes, one, before it says hello: plenty at first, so a test closes the gate with
    /// `forget_permits` and opens it with `add_permits`.
    hello: Arc<tokio::sync::Semaphore>,
    /// The app `bots.info` names as the bot's (unset: the call is unknown, so the bot's app is unchecked) and the app the
    /// socket's hello names in its `connection_info` (unset: it names none).
    pub(super) bot_app: Arc<Mutex<Option<String>>>,
    pub(super) hello_app: Arc<Mutex<Option<String>>>,
    /// The name `conversations.info` answers for any channel (unset: the call is unknown, so no channel has a name).
    pub(super) channel_name: Arc<Mutex<Option<String>>>,
    /// While set, a file's share answers no `ts` of its own, as Slack's answers have.
    pub(super) no_share_ts: Arc<std::sync::atomic::AtomicBool>,
    /// When set, a post's reads and deletes (`conversations.history`, `conversations.replies`, `files.info`,
    /// `files.delete`, `chat.delete`) are answered by this world of messages and files (`fake_slack::Posts`), in place of the
    /// empty page and a delete that is always `ok`.
    pub(super) posts: Arc<Mutex<Option<Arc<Posts>>>>,
    /// What Slack answers the person's ask of a channel's read marker (`conversations.info` under the user token): the marker, or
    /// a refusal's code; unset, the call is unknown.
    pub(super) marker: Arc<Mutex<Option<Result<String, &'static str>>>>,
    /// The same of a thread's read marker (`conversations.replies` under the user token), whichever thread is asked for.
    pub(super) thread_marker: Arc<Mutex<Option<Result<String, &'static str>>>>,
}

/// A fake Slack with a live socket: `auth.test` names the workspace, history answers an empty page, a file's upload is
/// answered as `Upload` answers it, and the socket says hello and then sends what the test feeds it.
pub(super) async fn live() -> (FakeSlack, Levers) {
    let (feed, rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let rx = Arc::new(tokio::sync::Mutex::new(rx));
    let lv = Levers {
        mode: Arc::new(AtomicU8::new(OK)),
        gate: Arc::new(Mutex::new(None)),
        feed,
        acked: Arc::new(AtomicUsize::new(0)),
        channel: Arc::new(Mutex::new(None)),
        replies_fail: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        replies_failed: Arc::new(AtomicUsize::new(0)),
        names_hang: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        histories: Arc::new(AtomicUsize::new(0)),
        hello: Arc::new(tokio::sync::Semaphore::new(1000)),
        bot_app: Arc::new(Mutex::new(None)),
        hello_app: Arc::new(Mutex::new(None)),
        channel_name: Arc::new(Mutex::new(None)),
        no_share_ts: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        posts: Arc::new(Mutex::new(None)),
        marker: Arc::new(Mutex::new(None)),
        thread_marker: Arc::new(Mutex::new(None)),
    };
    let (mode, gate, acked, histories, hello, channel) = (lv.mode.clone(), lv.gate.clone(), lv.acked.clone(), lv.histories.clone(), lv.hello.clone(), lv.channel.clone());
    let (replies_fail, replies_failed, names_hang) = (lv.replies_fail.clone(), lv.replies_failed.clone(), lv.names_hang.clone());
    let (bot_app, hello_app, channel_name, no_share_ts) = (lv.bot_app.clone(), lv.hello_app.clone(), lv.channel_name.clone(), lv.no_share_ts.clone());
    let (marker, thread_marker) = (lv.marker.clone(), lv.thread_marker.clone());
    let (upload, upload_no_ts, posts) = (Upload::new(), Upload::new().no_ts(), lv.posts.clone());
    let fake = FakeSlack::start(Identity::Trusted, move |seen, port| {
        let path = seen.path();
        let person = asks_as_person(seen);
        if person && path.ends_with("/conversations.info") {
            return Reply::json(&match marker.lock().unwrap().clone().unwrap_or(Err("unknown_method")) {
                Ok(ts) => json!({"ok": true, "channel": {"id": seen.param("channel"), "last_read": ts}}),
                Err(code) => json!({"ok": false, "error": code}),
            });
        }
        if person && path.ends_with("/conversations.replies") {
            return Reply::json(&match thread_marker.lock().unwrap().clone().unwrap_or(Err("unknown_method")) {
                Ok(ts) => json!({"ok": true, "messages": [{"ts": seen.param("ts"), "thread_ts": seen.param("ts"), "subscribed": true, "last_read": ts}], "has_more": true}),
                Err(code) => json!({"ok": false, "error": code}),
            });
        }
        if path.ends_with("/auth.test") {
            // Under the user token the account is the person's, who has no bot.
            if person {
                return Reply::json(&json!({"ok": true, "team_id": "T0AAAA", "user_id": "U0OWNER"}));
            }
            return Reply::json(&json!({"ok": true, "team_id": "T0AAAA", "user_id": "U0BOT", "bot_id": "B0BOT"}));
        }
        let world = posts.lock().unwrap().clone();
        if let Some(r) = world.and_then(|w| w.reply(seen)) {
            return r;
        }
        if let Some(r) = (if no_share_ts.load(Ordering::SeqCst) { &upload_no_ts } else { &upload }).reply(seen, port) {
            return r;
        }
        if path.ends_with("/chat.delete") {
            return Reply::json(&json!({"ok": true}));
        }
        if let (true, Some(app)) = (path.ends_with("/bots.info"), bot_app.lock().unwrap().clone()) {
            return Reply::json(&json!({"ok": true, "bot": {"id": "B0BOT", "app_id": app}}));
        }
        if path.ends_with("/users.info") {
            let user = seen.param("user").unwrap_or_default();
            return Reply::json(&json!({"ok": true, "user": {"profile": {"display_name": format!("Name-{user}")}}}));
        }
        if path.ends_with("/apps.connections.open") {
            let url = format!("wss://wss-primary.slack.com:{port}/link/?ticket=sentinel-ticket");
            return Reply::json(&json!({"ok": true, "url": url}));
        }
        if path.ends_with("/chat.postMessage") {
            // A post to this channel is refused as lacking the scope, so a test can make the client forget a user token.
            if seen.json().is_some_and(|b| b["channel"] == "C0REFUSED") {
                return Reply::json(&json!({"ok": false, "error": "missing_scope"}));
            }
            return Reply::json(&json!({"ok": true, "ts": "1700000250.000100"}));
        }
        if path.ends_with("/conversations.info") && names_hang.load(Ordering::SeqCst) {
            return Reply::Hang;
        }
        if let (true, Some(name)) = (path.ends_with("/conversations.info"), channel_name.lock().unwrap().clone()) {
            return Reply::json(&json!({"ok": true, "channel": {"name": name, "is_private": false}}));
        }
        if path.ends_with("/conversations.replies") && replies_fail.load(Ordering::SeqCst) {
            replies_failed.fetch_add(1, Ordering::SeqCst);
            return Reply::Status { code: 500, headers: Vec::new(), body: Vec::new() };
        }
        let played = channel.lock().unwrap().clone();
        if let (Some(h), true) = (played, path.ends_with("/conversations.history") || path.ends_with("/conversations.replies")) {
            return h.answer(seen);
        }
        if path.ends_with("/conversations.history") {
            histories.fetch_add(1, Ordering::SeqCst);
            let gated = gate.lock().unwrap().take();
            if let Some(open) = gated {
                // The wait must not keep its worker's queued tasks from running, one of which opens the gate.
                let _ = tokio::task::block_in_place(|| open.recv_timeout(LONG));
            }
            return match mode.load(Ordering::SeqCst) {
                HOLD => Reply::Hang,
                FAIL => Reply::json(&json!({"ok": false, "error": "internal_error"})),
                _ => Reply::json(&json!({"ok": true, "messages": [], "has_more": false})),
            };
        }
        if seen.upgrade {
            let (rx, acked, hello, hello_app) = (rx.clone(), acked.clone(), hello.clone(), hello_app.clone());
            return Reply::socket(move |mut peer| {
                let (rx, acked, hello, hello_app) = (rx.clone(), acked.clone(), hello.clone(), hello_app.clone());
                async move {
                    hello.acquire().await.unwrap().forget();
                    let mut said = json!({"type": "hello", "num_connections": 1});
                    if let Some(app) = hello_app.lock().unwrap().clone() {
                        said["connection_info"] = json!({"app_id": app});
                    }
                    peer.send(&said).await;
                    let mut rx = rx.lock().await;
                    // Until the client goes, so a later socket (a reload's) takes the feed.
                    loop {
                        let envelope = tokio::select! {
                            e = rx.recv() => e,
                            () = peer.drain() => None,
                        };
                        let Some(envelope) = envelope else { break };
                        peer.send(&envelope).await;
                        if peer.recv(Duration::from_secs(10)).await.is_some() {
                            acked.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                }
            });
        }
        Reply::json(&json!({"ok": false, "error": "unknown_method"}))
    })
    .await;
    (fake, lv)
}

/// Whether a call was made under the person's user token.
pub(super) fn asks_as_person(seen: &sot_chat::fake_slack::Seen) -> bool {
    seen.authorization.as_deref() == Some(format!("Bearer {}", crate::chat::tests::USER).as_str())
}

pub(super) fn stamp(n: u32) -> String {
    format!("17001{n:05}.000100")
}

/// A new message in `channel`, as Slack's socket delivers it.
pub(super) fn message(channel: &str, n: u32) -> Value {
    message_saying(channel, n, "hello")
}

fn message_saying(channel: &str, n: u32, text: &str) -> Value {
    json!({
        "type": "events_api",
        "envelope_id": format!("env-{n}"),
        "payload": {"team_id": "T0AAAA", "event": {"type": "message", "channel": channel, "user": "U0MEMBER", "ts": stamp(n), "text": text}},
    })
}

fn alpha_target(rig: &Rig) -> ChatTarget {
    ChatTarget { row: rig.alpha.clone(), workspace: "T0AAAA".into(), channel: ChatChannel::try_from("C0AAAA".to_string()).unwrap() }
}

/// The rig, once the service's socket has said hello (so its first gap is latched before any watch begins).
async fn live_rig(fake: &FakeSlack) -> Rig {
    let rig = rig(fake).await;
    after_hello(&rig.services.chat, &rig.rows, &alpha_target(&rig)).await;
    rig
}

/// Waits until the service `target` is admitted against has had its socket say hello.
pub(super) async fn after_hello(chat: &Chat, rows: &Workspaces, target: &ChatTarget) {
    let service = chat.admit(rows, target).expect("the service runs");
    eventually("the socket's hello", || matches!(service.status(), ServiceStatus::Running { socket, .. } if socket.connected)).await;
}

impl Conn {
    /// The next frame, or a failure naming `what` was awaited.
    async fn frame(&mut self, what: &str) -> Frame {
        bounded(what, codec::read_frame(&mut self.crx)).await.unwrap().0
    }

    /// The next evt frame of the connection: its op and payload.
    async fn evt(&mut self, what: &str) -> (String, Value) {
        loop {
            let f = self.frame(what).await;
            if f.kind == Kind::Evt {
                return (f.op, f.payload);
            }
        }
    }

    /// The next `chat.changed`'s first put timestamp.
    async fn put_ts(&mut self, what: &str) -> String {
        let (name, payload) = self.evt(what).await;
        assert_eq!(name, op::CHAT_CHANGED, "{payload}");
        payload["put"][0]["ts"].as_str().unwrap().to_string()
    }
}

/// Waits until the owner holds every channel's snapshot.
#[track_caller]
fn complete<'a>(hub: &'a Arc<Hub>, channels: &'a [impl AsRef<str>]) -> impl Future<Output = ()> + 'a {
    let at = std::panic::Location::caller();
    async move {
        let probe = hub.connect();
        until(&format!("the snapshots (waited at {at})"), || channels.iter().all(|c| probe.conn.state("T0AAAA", c.as_ref()) == ChatWatchState::Complete)).await;
    }
}

/// `C0000`... for `n` channels.
fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("C{i:04}")).collect()
}

fn ok_watch(reply: &Value) -> bool {
    matches!(reply["state"].as_str(), Some("pending" | "complete"))
}

/// `n` rows with mapped folders (channels `C0000`...) and a spare row mapped to nothing.
async fn many(fake: &FakeSlack, n: usize) -> (Home, Services, Workspaces, Vec<(String, std::path::PathBuf)>, String, tempfile::TempDir) {
    let home = Home::new(Some(SELF));
    let folders: Vec<_> = (0..n).map(|i| home.folder(&format!("r{i}"))).collect();
    let channels: Vec<String> = (0..n).map(|i| format!("\"C{i:04}\"")).collect();
    // 33 mappings is more than a delivering file may hold, so this file has no hub `mail_after`.
    let mut text = format!("workspace = \"T0AAAA\"\nchannels = [{}]\n", channels.join(", "));
    for (i, f) in folders.iter().enumerate() {
        text += &format!("[[mapping]]\nfolder = '{}'\nchannel = \"C{i:04}\"\n", f.to_string_lossy());
    }
    home.write(CONFIG_FILE, &text);
    home.secrets();
    let rows = Workspaces::new();
    let ids: Vec<(String, std::path::PathBuf)> = folders.iter().enumerate().map(|(i, f)| (rows.insert(row(&format!("r{i}"), f)).workspace_id.clone(), f.clone())).collect();
    let spare = rows.insert(row("spare", &home.folder("spare"))).workspace_id.clone();
    let chat = Chat::begin_unowned(&home.env, &|p| config::read_file(p), &Registry::new(), starter(fake));
    running(&chat).await;
    assert_eq!(chat.status(), Status::Running);
    // The socket's hello owes every complete watch a snapshot again, and owed snapshots are asked for by a watch, so a
    // snapshot begun or completed before the hello would leave its channel `Needed`: watch only after it.
    after_hello(&chat, &rows, &ChatTarget { row: ids[0].0.clone(), workspace: "T0AAAA".into(), channel: ChatChannel::try_from("C0000".to_string()).unwrap() }).await;
    let root = tempfile::tempdir().unwrap();
    let mut services = Services::for_test("t", root.path());
    services.chat = chat;
    services.workspaces = rows.clone();
    (home, services, rows, ids, spare, root)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_watch_is_admitted_and_bounded_per_connection() {
    let (fake, lv) = live().await;
    let n = sot_protocol::ops::MAX_WATCHED + 1;
    let (_home, services, rows, mut ids, spare, _root) = many(&fake, n).await;
    let hub = services.chat.hub().clone();
    let mut conn = connect(services.clone()).await;
    let mut id = 10;
    // The row's folder maps to C0000: another channel is a changed mapping.
    id += 1;
    assert_eq!(code(&conn.ask(id, op::CHAT_WATCH, watch(&ids[0].0, "C0001")).await), "stale_mapping", "remapped");
    // The anchor never acts.
    rows.set_default(&ids[0].0);
    id += 1;
    assert_eq!(code(&conn.ask(id, op::CHAT_WATCH, watch(&ids[0].0, "C0000")).await), "unmapped", "anchor");
    rows.set_default(&spare);
    // Removed, and replaced under a new id: the old id is gone.
    let (old, folder) = ids[n - 1].clone();
    rows.remove_by_id(&old).unwrap();
    ids[n - 1] = (rows.insert(row(&format!("r{}", n - 1), &folder)).workspace_id.clone(), folder);
    id += 1;
    assert_eq!(code(&conn.ask(id, op::CHAT_WATCH, watch(&old, &format!("C{:04}", n - 1))).await), "stale_row", "replaced");
    assert_eq!((lv.histories.load(Ordering::SeqCst), hub.slots().len()), (0, 0), "a refused watch reached Slack or held a slot");
    // The bound: a connection watches at most MAX_WATCHED channels, and a refused one holds nothing.
    for (i, (row_id, _)) in ids.iter().enumerate() {
        id += 1;
        let reply = conn.ask(id, op::CHAT_WATCH, watch(row_id, &format!("C{i:04}"))).await;
        if i < n - 1 {
            assert!(ok_watch(&reply), "watch {i}: {reply}");
        } else {
            assert_eq!(code(&reply), "too_many_watches", "{reply}");
        }
    }
    assert_eq!(hub.slots().len(), n - 1);
    // The daemon's model is bounded in all: a second connection may join a channel held, not add one.
    let mut other = connect(services.clone()).await;
    assert_eq!(code(&other.ask(2, op::CHAT_WATCH, watch(&ids[n - 1].0, &format!("C{:04}", n - 1))).await), "too_many_watches");
    assert!(ok_watch(&other.ask(3, op::CHAT_WATCH, watch(&ids[0].0, "C0000")).await));
    complete(&hub, &names(n - 1)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_events_reach_only_the_connections_that_watch() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let (mut a, mut b) = (connect(rig.services.clone()).await, connect(rig.services.clone()).await);
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    assert!(ok_watch(&b.ask(2, op::CHAT_WATCH, watch(&rig.beta, "C0BBBB")).await));
    complete(&hub, &["C0AAAA", "C0BBBB"]).await;
    // Each event is read by the connection it is for before the next is sent, so a connection's frames are in order
    // with what it was sent: an event for the other channel, if it were written, would stand between its own two.
    lv.feed.send(message("C0AAAA", 1)).unwrap();
    let first = a.put_ts("a's first chat.changed").await;
    lv.feed.send(message("C0BBBB", 2)).unwrap();
    let second = b.put_ts("b's first chat.changed").await;
    lv.feed.send(message("C0AAAA", 3)).unwrap();
    let third = a.put_ts("a's second chat.changed").await;
    lv.feed.send(message("C0BBBB", 4)).unwrap();
    let fourth = b.put_ts("b's second chat.changed").await;
    assert_eq!((first, second, third, fourth), (stamp(1), stamp(2), stamp(3), stamp(4)));
    // A connection that never watched is written nothing.
    let never = hub.connect();
    let mut written = Vec::new();
    let channel = ChatChannel::try_from("C0AAAA".to_string()).unwrap();
    let evt = sot_protocol::ops::ChatChangedEvt { workspace: "T0AAAA".into(), channel, put: Vec::new(), deleted: Vec::new() };
    let wrote = super::super::events::write_chat_event(&mut written, Ok(Evt::Changed(evt)), &never.conn).await.unwrap();
    assert!(!wrote && written.is_empty(), "a connection that never watched was written a chat event");
}

/// A live record names its author and the people its text mentions from the names a history read already looked up, and
/// asks Slack for no more.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_event_carries_the_names_the_cache_holds() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let mut a = connect(rig.services.clone()).await;
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    let api = rig.services.chat.admit(&rig.rows, &alpha_target(&rig)).expect("the service runs").api().expect("it runs");
    for id in ["U0MEMBER", "U0KNOWN"] {
        api.author_name(id).await;
    }
    let lookups = || fake.seen().iter().filter(|s| s.path().ends_with("/users.info")).count();
    let before = lookups();
    lv.feed.send(message_saying("C0AAAA", 1, "hello <@U0KNOWN> and <@U0STRANGER>")).unwrap();
    let (name, payload) = a.evt("the chat.changed").await;
    assert_eq!(name, op::CHAT_CHANGED, "{payload}");
    let put = &payload["put"][0];
    assert_eq!(put["author"]["name"], "Name-U0MEMBER", "{payload}");
    assert_eq!(put["names"], json!([{"id": "U0KNOWN", "name": "Name-U0KNOWN"}]), "{payload}");
    assert_eq!(lookups(), before, "a change event asked Slack for a name");
}

#[tokio::test(flavor = "multi_thread")]
async fn unwatch_ends_only_this_connections_watch() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let (mut a, mut b) = (connect(rig.services.clone()).await, connect(rig.services.clone()).await);
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    assert!(ok_watch(&a.ask(3, op::CHAT_WATCH, watch(&rig.beta, "C0BBBB")).await));
    assert!(ok_watch(&b.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA", "C0BBBB"]).await;
    assert_eq!(a.ask(4, op::CHAT_UNWATCH, watch(&rig.alpha, "C0AAAA")).await, json!({}));
    assert_eq!(hub.slots().len(), 2, "an unwatch ended more than this connection's slot");
    // The channel is still watched by the other connection, so the owner keeps it and tells that one alone.
    lv.feed.send(message("C0AAAA", 1)).unwrap();
    let reached = b.put_ts("the other connection's chat.changed (its watch ended with this one's unwatch)").await;
    assert_eq!(reached, stamp(1));
    // This connection was sent nothing for it: its next event is for the channel it still watches.
    lv.feed.send(message("C0BBBB", 2)).unwrap();
    assert_eq!(a.put_ts("the unwatching connection's chat.changed for the channel it still watches").await, stamp(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_connection_releases_its_watches() {
    let (fake, _lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let (mut closed, mut dropped, mut kept) = (connect(rig.services.clone()).await, connect(rig.services.clone()).await, connect(rig.services.clone()).await);
    for conn in [&mut closed, &mut dropped, &mut kept] {
        assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    }
    assert_eq!(hub.slots().len(), 3);
    // A clean close, with no unwatch.
    let Conn { crx, ctx, task, .. } = closed;
    drop((crx, ctx));
    let _ = task.await.unwrap();
    assert_eq!(hub.slots().len(), 2, "a closed connection kept its slot");
    // A connection task dropped where it stands (any path that does not return through the loop's end).
    dropped.task.abort();
    let _ = (&mut dropped.task).await;
    assert_eq!(hub.slots().len(), 1, "a connection dropped mid-await kept its slot");
    drop(kept);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_watch_reply_precedes_its_first_event() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    // The first snapshot is held at the fake until the test opens it.
    let (open, gate) = std::sync::mpsc::channel();
    *lv.gate.lock().unwrap() = Some(gate);
    // The watch is held at its hold point, between the registration and the reply. While it is held: wait for the
    // snapshot to be begun, deliver a message while it is pending, open the snapshot and wait until the event is
    // published to the connections' receivers. Then release the watch: the reply is not yet written, so an event that
    // overtakes it is one the loop wrote first.
    let arm = Holds::here().arm("chat.watch.between").key(Arc::as_ptr(&hub) as usize).hold(1);
    let mut conn = connect(rig.services.clone()).await;
    let mut events = hub.subscribe();
    conn.send(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await;
    arm.reached_async(0).await;
    eventually("the snapshot's call", || lv.histories.load(Ordering::SeqCst) == 1).await;
    lv.feed.send(message("C0AAAA", 1)).unwrap();
    eventually("the message's acknowledgement", || lv.acked.load(Ordering::SeqCst) == 1).await;
    open.send(()).unwrap();
    while !matches!(bounded("the event", events.recv()).await, Ok(Evt::Changed(_))) {}
    arm.release(0);
    let first = conn.frame("the watch's first frame").await;
    assert_eq!((first.kind, first.id), (Kind::Res, 2), "an event was written before the watch's reply: {first:?}");
    let (name, payload) = conn.evt("the event made while the snapshot was pending").await;
    assert_eq!((name.as_str(), payload["put"][0]["ts"].as_str()), (op::CHAT_CHANGED, Some(stamp(1).as_str())), "the message made while the snapshot was pending was lost");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_watch_whose_row_went_away_is_refused_at_its_next_snapshot() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let mut conn = connect(rig.services.clone()).await;
    let gamma = rig.rows.insert(row("gamma", &rig.folders[2])).workspace_id.clone();
    let mut id = 1;
    for what in ["remapped", "anchor", "removed"] {
        id += 1;
        assert!(ok_watch(&conn.ask(id, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await), "{what}: the watch began");
        complete(&hub, &["C0AAAA"]).await;
        let before = lv.histories.load(Ordering::SeqCst);
        match what {
            // The same id re-rooted onto folder b maps to C0BBBB, not what the watch expects.
            "remapped" => drop(rig.rows.insert(row("alpha", &rig.folders[1]))),
            "anchor" => rig.rows.set_default(&rig.alpha),
            _ => drop(rig.rows.remove_by_id(&rig.alpha).unwrap()),
        }
        // The window's resync (a repeat watch, as a chat.status asks) is admitted again.
        id += 1;
        let want = match what {
            "remapped" => "stale_mapping",
            "anchor" => "unmapped",
            _ => "stale_row",
        };
        assert_eq!(code(&conn.ask(id, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await), want, "{what}");
        assert_eq!(lv.histories.load(Ordering::SeqCst), before, "{what}: the refused resync reached Slack");
        assert!(hub.slots().is_empty(), "{what}: the refused watch kept its slot");
        // Restore the row for the next case.
        match what {
            "remapped" => drop(rig.rows.insert(row("alpha", &rig.folders[0]))),
            "anchor" => rig.rows.set_default(&gamma),
            _ => {}
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_is_admitted_against_the_oldest_watch_whose_row_is_current() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let chat = rig.services.chat.clone();
    let target = |row: &str| ChatTarget { row: row.into(), workspace: "T0AAAA".into(), channel: ChatChannel::try_from("C0AAAA".to_string()).unwrap() };
    let stale = Mutex::new(std::collections::BTreeSet::new());
    // The oldest watch's row is gone: it is named stale, and the next watch's row is the one the snapshot runs under.
    let both = [(1, target("ws-gone-0")), (2, target(&rig.alpha))];
    assert!(crate::chat::watch::snapshot(&chat, &rig.rows, &both, "C0AAAA", &stale).await.is_ok());
    assert_eq!((stale.lock().unwrap().iter().copied().collect::<Vec<_>>(), lv.histories.load(Ordering::SeqCst)), (vec![1], 1));
    // Every watch's row gone: refused, named, and nothing is sent.
    let gone = [(1, target("ws-gone-0")), (2, target("ws-gone-1"))];
    assert_eq!(crate::chat::watch::snapshot(&chat, &rig.rows, &gone, "C0AAAA", &stale).await.err(), Some(sot_protocol::ops::ChatCode::StaleRow));
    assert_eq!((stale.lock().unwrap().len(), lv.histories.load(Ordering::SeqCst)), (2, 1), "a snapshot for a stale row reached Slack");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_stop_reaches_watchers_as_status() {
    let (fake, _lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    let mut other = connect(rig.services.clone()).await;
    complete(&hub, &["C0AAAA"]).await;
    Participant::request_stop(&*rig.services.chat);
    assert!(Participant::wait_retired(&*rig.services.chat, LONG));
    let (name, payload) = conn.evt("a chat.status for the stop").await;
    assert_eq!(name, op::CHAT_STATUS, "{payload}");
    assert!(matches!(payload["service"].as_str(), Some("stopping" | "stopped")), "{payload}");
    assert_eq!(payload["resync"], json!(["C0AAAA"]), "every watch is told to resync");
    // Their watches ended with the service, and none begins after it.
    eventually("the owner's end", || !hub.running()).await;
    assert!(hub.slots().is_empty());
    assert_eq!(code(&other.ask(5, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await), "unavailable");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_watch_through_a_reload_is_told_and_its_next_watch_is_served_by_the_new_service() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let (chat, hub) = (rig.services.chat.clone(), rig.services.chat.hub().clone());
    let first = chat.admit(&rig.rows, &alpha_target(&rig)).unwrap();
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    // A new bot token: the workspace's plan changed, so the reload restarts it.
    rig._home.rekey(config::SECRETS_FILE, "cccc");
    chat.reload_for(&chat.setup().await, &rig.rows, "T0AAAA").await;
    assert_eq!(chat.status(), Status::Running);
    // The watch is told its channel needs a snapshot, as at any stop.
    let (name, payload) = conn.evt("a chat.status for the reload's stop").await;
    assert_eq!(name, op::CHAT_STATUS, "{payload}");
    assert_eq!(payload["resync"], json!(["C0AAAA"]), "{payload}");
    // A new service with an owner of its own, and the first service's socket gone.
    let second = chat.admit(&rig.rows, &alpha_target(&rig)).unwrap();
    assert!(!Arc::ptr_eq(&first, &second));
    after_hello(&chat, &rig.rows, &alpha_target(&rig)).await;
    until("the first socket's end", || fake.sockets().0 == 1).await;
    until("the new owner", || hub.running()).await;
    // The next watch is served by the new service, and a post reaches the connection through it.
    assert!(ok_watch(&conn.ask(3, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    lv.feed.send(message("C0AAAA", 1)).unwrap();
    assert_eq!(conn.put_ts("the post through the new service").await, stamp(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reload_starts_its_service_only_after_the_old_owner_ended() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let (chat, hub) = (rig.services.chat.clone(), rig.services.chat.hub().clone());
    until("the boot's owner", || hub.running()).await;
    // The old owner is held between its service's stop and its end.
    let arm = Holds::here().arm("chat.owner.end").key(Arc::as_ptr(&hub) as usize).hold(1);
    rig._home.rekey(config::SECRETS_FILE, "cccc");
    let reloading = tokio::spawn({
        let (chat, rows) = (chat.clone(), rig.rows.clone());
        async move {
            chat.reload_for(&chat.setup().await, &rows, "T0AAAA").await;
            chat.status()
        }
    });
    arm.reached_async(0).await;
    until("the old service off", || chat.status() == Status::Stopped).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!reloading.is_finished(), "the reload went on while the old owner had not ended");
    arm.release(0);
    assert_eq!(bounded("the reload", reloading).await.unwrap(), Status::Running);
    // The new service's owner serves a watch and a post.
    after_hello(&chat, &rig.rows, &alpha_target(&rig)).await;
    until("the first socket's end", || fake.sockets().0 == 1).await;
    until("the new owner", || hub.running()).await;
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    lv.feed.send(message("C0AAAA", 1)).unwrap();
    assert_eq!(conn.put_ts("the post through the new owner").await, stamp(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lagging_connection_is_told_it_lost_chat_events() {
    let hub = Hub::new();
    let watcher = hub.connect();
    let mut written = Vec::new();
    let lagged = Err(tokio::sync::broadcast::error::RecvError::Lagged(3));
    assert!(super::super::events::write_chat_event(&mut written, lagged, &watcher.conn).await.unwrap());
    let (frame, _) = codec::read_frame(&mut &written[..]).await.unwrap();
    assert_eq!((frame.kind, frame.op.as_str()), (Kind::Evt, op::BUS_LOST));
    assert_eq!((frame.payload["bus"].as_str(), frame.payload["skipped"].as_u64()), (Some(op::CHAT_CHANGED), Some(3)));
}

#[tokio::test(flavor = "multi_thread")]
async fn held_chat_watch_does_not_delay_ping() {
    let (fake, lv) = live().await;
    lv.mode.store(HOLD, Ordering::SeqCst);
    let rig = live_rig(&fake).await;
    let mut conn = connect(rig.services.clone()).await;
    conn.send(10, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await;
    conn.send(11, op::PING, json!({})).await;
    conn.send(12, op::VERSION_QUERY, json!({})).await;
    // A snapshot run on the loop would hold these replies until the API gives up on the held call (`READ_DEADLINE`), and
    // the held call is observable only as that latency: the one time bound in these tests, a third of the deadline.
    let mut seen = Vec::new();
    let collect = async {
        while seen.len() < 3 {
            let f = conn.frame("the replies to a watch, a ping and a version query").await;
            if f.kind == Kind::Res {
                seen.push(f.id);
            }
        }
    };
    tokio::time::timeout(sot_chat::api::READ_DEADLINE / 3, collect).await.expect("a reply was held behind the snapshot");
    seen.sort_unstable();
    assert_eq!(seen, [10, 11, 12], "a reply was missing while the snapshot was held");
    // The snapshot is held at the fake still, and the connection answers.
    eventually("the held snapshot's call", || lv.histories.load(Ordering::SeqCst) == 1).await;
    assert_eq!(conn.ask(13, op::PING, json!({})).await["ok"], true);
    fake.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_snapshot_keeps_the_watch_and_asks_for_a_resync() {
    let (fake, lv) = live().await;
    lv.mode.store(FAIL, Ordering::SeqCst);
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    let (name, payload) = conn.evt("a chat.status for the failed snapshot").await;
    assert_eq!((name.as_str(), payload["resync"].clone()), (op::CHAT_STATUS, json!(["C0AAAA"])), "{payload}");
    assert_eq!(hub.slots().len(), 1, "a failed snapshot released the watch");
    // The window answers the status with a watch; the snapshot is tried again and, now served, completes.
    lv.mode.store(OK, Ordering::SeqCst);
    assert!(ok_watch(&conn.ask(3, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    assert_eq!(lv.histories.load(Ordering::SeqCst), 2, "one snapshot for each watch");
}

/// The reply to a second watch of a channel whose snapshot the owner holds says so.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_watch_of_a_complete_channel_replies_complete() {
    let (fake, _lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let mut a = connect(rig.services.clone()).await;
    assert_eq!(a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await["state"], "pending");
    complete(&hub, &["C0AAAA"]).await;
    assert_eq!(a.ask(3, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await["state"], "complete");
}

/// A row removed after the handler admitted the watch and before the owner's snapshot: no call, the slot released, and
/// the connection told after its reply.
#[tokio::test(flavor = "multi_thread")]
async fn a_row_removed_after_admission_is_refused_at_the_owners_snapshot() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let key = Arc::as_ptr(&hub) as usize;
    // The handler kicks the owner before the reply's hold point, so the owner's snapshot is held at its own: the row
    // goes while both are held, and the reply goes on only once the owner has released the slot.
    let reply = Holds::here().arm("chat.watch.between").key(key).hold(1);
    let snapshot = Holds::here().arm("chat.watch.snapshot").key(key).hold(1);
    let mut a = connect(rig.services.clone()).await;
    a.send(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await;
    reply.reached_async(0).await;
    snapshot.reached_async(0).await;
    drop(rig.rows.remove_by_id(&rig.alpha).unwrap());
    snapshot.release(0);
    eventually("the stale slot released by the owner", || hub.slots().is_empty()).await;
    reply.release(0);
    let first = a.frame("the watch's reply").await;
    assert_eq!((first.kind, first.id), (Kind::Res, 2));
    let (name, payload) = a.evt("a chat.status for the released watch").await;
    assert_eq!((name.as_str(), payload["resync"].clone()), (op::CHAT_STATUS, json!(["C0AAAA"])), "{payload}");
    assert_eq!(lv.histories.load(Ordering::SeqCst), 0, "a snapshot for a stale row reached Slack");
}

/// Two rows in one folder watch one channel; the first snapshot fails, so the channel owes one.
async fn shared_channel(fake: &FakeSlack, lv: &Levers) -> (Rig, String, Conn, Conn) {
    lv.mode.store(FAIL, Ordering::SeqCst);
    let rig = live_rig(fake).await;
    let gamma = rig.rows.insert(row("gamma", &rig.folders[0])).workspace_id.clone();
    let mut a = connect(rig.services.clone()).await;
    let mut b = connect(rig.services.clone()).await;
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    a.evt("a chat.status for the failed snapshot").await;
    assert!(ok_watch(&b.ask(2, op::CHAT_WATCH, watch(&gamma, "C0AAAA")).await));
    // The second watch begins the owed snapshot again, which fails again: both connections are told.
    b.evt("a chat.status for the failed snapshot").await;
    a.evt("a's second chat.status for the failed snapshot").await;
    (rig, gamma, a, b)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_releases_a_stale_watch_ahead_of_a_current_one() {
    let (fake, lv) = live().await;
    let (rig, _gamma, mut a, mut b) = shared_channel(&fake, &lv).await;
    let hub = rig.services.chat.hub().clone();
    drop(rig.rows.remove_by_id(&rig.alpha).unwrap());
    lv.mode.store(OK, Ordering::SeqCst);
    let before = lv.histories.load(Ordering::SeqCst);
    // Any watch of the channel begins the snapshot that was owed: b's repeat watch.
    assert!(ok_watch(&b.ask(3, op::CHAT_WATCH, watch(&_gamma, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    assert_eq!(lv.histories.load(Ordering::SeqCst), before + 1, "one snapshot, under the current row");
    let (name, payload) = a.evt("a chat.status for the released watch").await;
    assert_eq!((name.as_str(), payload["resync"].clone()), (op::CHAT_STATUS, json!(["C0AAAA"])), "{payload}");
    assert_eq!(hub.slots().len(), 1, "the stale watch kept its slot");
    lv.feed.send(message("C0AAAA", 1)).unwrap();
    assert_eq!(b.put_ts("the current watch's chat.changed").await, stamp(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_releases_a_stale_watch_behind_a_current_one() {
    let (fake, lv) = live().await;
    let (rig, gamma, mut a, mut b) = shared_channel(&fake, &lv).await;
    let hub = rig.services.chat.hub().clone();
    // The second watch's row goes; the first's is current. b also watches beta, so it has a later event to read.
    drop(rig.rows.remove_by_id(&gamma).unwrap());
    lv.mode.store(OK, Ordering::SeqCst);
    assert!(ok_watch(&b.ask(3, op::CHAT_WATCH, watch(&rig.beta, "C0BBBB")).await));
    let (name, payload) = b.evt("a chat.status for the released watch").await;
    assert_eq!((name.as_str(), payload["resync"].clone()), (op::CHAT_STATUS, json!(["C0AAAA"])), "{payload}");
    complete(&hub, &["C0AAAA", "C0BBBB"]).await;
    assert_eq!(hub.slots().iter().filter(|(_, c)| c == "C0AAAA").count(), 1, "the stale watch kept its slot");
    // No chat.changed reaches the released watch: its next event is the one for the channel it still holds.
    lv.feed.send(message("C0AAAA", 1)).unwrap();
    assert_eq!(a.put_ts("the current watch's chat.changed").await, stamp(1));
    lv.feed.send(message("C0BBBB", 2)).unwrap();
    assert_eq!(b.put_ts("the released connection's next chat.changed").await, stamp(2), "an event reached the released watch");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_tells_each_connection_its_own_channels_and_an_idle_one_nothing() {
    let (fake, _lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let (mut a, mut b, mut idle) = (connect(rig.services.clone()).await, connect(rig.services.clone()).await, connect(rig.services.clone()).await);
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    assert!(ok_watch(&b.ask(2, op::CHAT_WATCH, watch(&rig.beta, "C0BBBB")).await));
    complete(&hub, &["C0AAAA", "C0BBBB"]).await;
    Participant::request_stop(&*rig.services.chat);
    assert!(Participant::wait_retired(&*rig.services.chat, LONG));
    let (name, payload) = a.evt("a's chat.status for the stop").await;
    assert_eq!((name.as_str(), payload["resync"].clone()), (op::CHAT_STATUS, json!(["C0AAAA"])));
    let (name, payload) = b.evt("b's chat.status for the stop").await;
    assert_eq!((name.as_str(), payload["resync"].clone()), (op::CHAT_STATUS, json!(["C0BBBB"])));
    // The idle connection's first frame after its hello is the reply to its ping.
    idle.send(9, op::PING, json!({})).await;
    let first = idle.frame("the idle connection's first frame").await;
    assert_eq!((first.kind, first.id, first.op.as_str()), (Kind::Res, 9, op::PING), "{first:?}");
}

/// A burst larger than a page, delivered while the snapshot is held, reaches the watcher in pages the wire allows.
#[tokio::test(flavor = "multi_thread")]
async fn a_burst_of_changes_arrives_in_bounded_pages() {
    let (fake, lv) = live().await;
    let rig = live_rig(&fake).await;
    let (open, gate) = std::sync::mpsc::channel();
    *lv.gate.lock().unwrap() = Some(gate);
    let mut a = connect(rig.services.clone()).await;
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    eventually("the snapshot's call", || lv.histories.load(Ordering::SeqCst) == 1).await;
    for n in 1..=50u32 {
        lv.feed.send(message("C0AAAA", n)).unwrap();
    }
    eventually("every acknowledgement", || lv.acked.load(Ordering::SeqCst) == 50).await;
    open.send(()).unwrap();
    let (mut total, mut sizes) = (0, Vec::new());
    while total < 50 {
        let (name, payload) = a.evt("the burst's chat.changed").await;
        assert_eq!(name, op::CHAT_CHANGED);
        sizes.push(payload["put"].as_array().unwrap().len());
        total += sizes.last().unwrap();
    }
    assert!(sizes.iter().all(|k| *k <= sot_protocol::ops::MAX_PAGE_RECORDS), "a page past the wire's bound: {sizes:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_needed_channel_is_told_once() {
    let (fake, lv) = live().await;
    lv.mode.store(FAIL, Ordering::SeqCst);
    let rig = live_rig(&fake).await;
    let mut a = connect(rig.services.clone()).await;
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    let (name, payload) = a.evt("a chat.status for the failed snapshot").await;
    assert_eq!((name.as_str(), payload["resync"].clone()), (op::CHAT_STATUS, json!(["C0AAAA"])));
    // The channel still owes its snapshot, and the window was told: each message's event is the next frame, never a
    // second status.
    lv.feed.send(message("C0AAAA", 1)).unwrap();
    assert_eq!(a.put_ts("the first message's chat.changed, not a second status").await, stamp(1));
    lv.feed.send(message("C0AAAA", 2)).unwrap();
    assert_eq!(a.put_ts("the second message's chat.changed, not a second status").await, stamp(2));
}

/// The model holds 32 channels: channels nobody watches any more must leave it, or a later channel is never snapshotted.
#[tokio::test(flavor = "multi_thread")]
async fn a_closed_connections_channels_leave_the_model() {
    let (fake, _lv) = live().await;
    let n = sot_protocol::ops::MAX_WATCHED + 1;
    let (_home, services, _rows, ids, _spare, _root) = many(&fake, n).await;
    let hub = services.chat.hub().clone();
    let mut a = connect(services.clone()).await;
    for (i, (row_id, _)) in ids.iter().enumerate().take(n - 1) {
        assert!(ok_watch(&a.ask(10 + i as u64, op::CHAT_WATCH, watch(row_id, &format!("C{i:04}"))).await));
    }
    complete(&hub, &names(n - 1)).await;
    let Conn { crx, ctx, task, .. } = a;
    drop((crx, ctx));
    let _ = task.await.unwrap();
    assert!(hub.slots().is_empty());
    let mut b = connect(services.clone()).await;
    assert!(ok_watch(&b.ask(2, op::CHAT_WATCH, watch(&ids[n - 1].0, &format!("C{:04}", n - 1))).await));
    complete(&hub, &[format!("C{:04}", n - 1)]).await;
}

/// A watch that completes before the socket's hello (an ordinary daemon start) is owed a snapshot again by the hello:
/// the watch is told by `chat.status` with the gap, and a repeat `chat.watch` completes it and clears the gap.
#[tokio::test(flavor = "multi_thread")]
async fn a_hello_after_a_complete_snapshot_owes_the_watch_a_resync() {
    let (fake, lv) = live().await;
    lv.hello.forget_permits(1000);
    let rig = rig(&fake).await;
    let service = rig.services.chat.admit(&rig.rows, &alpha_target(&rig)).expect("the service runs");
    let hub = rig.services.chat.hub().clone();
    let mut a = connect(rig.services.clone()).await;
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    lv.hello.add_permits(1);
    let (name, payload) = a.evt("the status the hello owes").await;
    assert_eq!((name.as_str(), payload["resync"].clone(), payload["gap"].clone()), (op::CHAT_STATUS, json!(["C0AAAA"]), json!(true)));
    assert!(ok_watch(&a.ask(3, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    eventually("the gap cleared", || matches!(service.status(), ServiceStatus::Running { gap: false, .. })).await;
}

/// The same for a snapshot still under way when the hello comes: it is refused, the watch is told, and a repeat
/// `chat.watch` completes it.
#[tokio::test(flavor = "multi_thread")]
async fn a_hello_during_a_snapshot_refuses_it_and_tells_the_watch() {
    let (fake, lv) = live().await;
    lv.hello.forget_permits(1000);
    let rig = rig(&fake).await;
    let service = rig.services.chat.admit(&rig.rows, &alpha_target(&rig)).expect("the service runs");
    let hub = rig.services.chat.hub().clone();
    let (open, gate) = std::sync::mpsc::channel::<()>();
    *lv.gate.lock().unwrap() = Some(gate);
    let mut a = connect(rig.services.clone()).await;
    assert!(ok_watch(&a.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    eventually("the snapshot's call", || lv.histories.load(Ordering::SeqCst) == 1).await;
    lv.hello.add_permits(1);
    eventually("the socket's hello", || matches!(service.status(), ServiceStatus::Running { socket, gap, .. } if socket.connected && gap)).await;
    open.send(()).unwrap();
    let (name, payload) = a.evt("the status the refused snapshot owes").await;
    assert_eq!((name.as_str(), payload["resync"].clone(), payload["gap"].clone()), (op::CHAT_STATUS, json!(["C0AAAA"]), json!(true)));
    assert!(ok_watch(&a.ask(3, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
    eventually("the gap cleared", || matches!(service.status(), ServiceStatus::Running { gap: false, .. })).await;
}

/// The daemon's path: `start_owner` is called while the service is still starting, and the owner then runs with no
/// connection, applying nothing and reading no history.
#[tokio::test(flavor = "current_thread")]
async fn the_owner_runs_from_the_services_start_with_no_watch() {
    let (fake, lv) = live().await;
    let rig = super::chat_ops_tests::rig_booting(&fake).await;
    assert_eq!(rig.services.chat.status(), Status::Starting, "the owner's task is begun before the start ends");
    let hub = rig.services.chat.hub().clone();
    eventually("the owner with no connection", || hub.running()).await;
    // A watch begun before the socket's hello would leave its channel owing a resync (see `many`).
    after_hello(&rig.services.chat, &rig.rows, &alpha_target(&rig)).await;
    assert!(hub.slots().is_empty());
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(lv.histories.load(Ordering::SeqCst), 0, "an owner with nothing watched reads no history");
    // A watch that comes after finds the one owner and is served by it.
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    complete(&hub, &["C0AAAA"]).await;
}

/// The start's name lookup runs beside the start, never in front of it: with a lookup that never answers, the owner
/// still runs with no connection (a delivering hub's mail depends on it) and a first watch is served at once, well inside
/// the lookup's own deadline.
#[tokio::test(flavor = "current_thread")]
async fn a_name_lookup_that_never_answers_delays_neither_the_owner_nor_the_first_watch() {
    let (fake, lv) = live().await;
    lv.names_hang.store(true, Ordering::SeqCst);
    let rig = super::chat_ops_tests::rig_booting(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let within = Duration::from_secs(3);
    tokio::time::timeout(within, eventually("the owner with no connection", || hub.running())).await.expect("the start's lookup held the owner back");
    after_hello(&rig.services.chat, &rig.rows, &alpha_target(&rig)).await;
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    tokio::time::timeout(within, complete(&hub, &["C0AAAA"])).await.expect("the first watch waited for the lookup");
    assert!(fake.seen().iter().any(|s| s.path().ends_with("/conversations.info")), "the start did look the name up");
}

/// The capture is `test_log`'s, which no sibling's first reach of the call site can switch off.
#[tokio::test(flavor = "current_thread")]
async fn the_running_state_is_logged_once() {
    let (fake, _lv) = live().await;
    let log = sot_platform::test_log::capture();
    let rig = rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    eventually("the owner", || hub.running()).await;
    // A watch that comes after starts nothing and logs nothing more.
    after_hello(&rig.services.chat, &rig.rows, &alpha_target(&rig)).await;
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    let text = log.text();
    assert_eq!(text.matches("the chat service is running").count(), 1, "{text}");
}

/// A service that ended on its own (its socket's hello names another app than the bot's) turns the chat off with the
/// code, once, and tells its watchers as a stop does; its lock is freed, so a reload starts the next service.
#[tokio::test(flavor = "current_thread")]
async fn an_ended_service_turns_the_chat_off_with_its_code_and_frees_its_lock() {
    let (fake, lv) = live().await;
    *lv.bot_app.lock().unwrap() = Some("A0OWN".into());
    *lv.hello_app.lock().unwrap() = Some("A0OTHER".into());
    // The hello waits for the gate, so a watch is in place when the service ends.
    lv.hello.forget_permits(1000);
    let log = sot_platform::test_log::capture();
    let rig = rig(&fake).await;
    let (chat, hub) = (rig.services.chat.clone(), rig.services.chat.hub().clone());
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    lv.hello.add_permits(1);
    let payload = loop {
        let (name, payload) = conn.evt("a chat.status for the end").await;
        if name == op::CHAT_STATUS && payload["service"] != "running" {
            break payload;
        }
    };
    assert!(matches!(payload["service"].as_str(), Some("stopping" | "stopped")), "{payload}");
    assert_eq!(payload["resync"], json!(["C0AAAA"]), "{payload}");
    until("the chat off with the service's code", || chat.status() == Status::Failed("wrong_app")).await;
    until("the owner's end", || !hub.running()).await;
    let text = log.text();
    assert_eq!(text.matches("a workspace's chat service ended").count(), 1, "{text}");
    assert!(text.contains("wrong_app"), "{text}");
    assert_eq!(code(&conn.ask(3, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await), "unavailable");
    // The lock was freed with the listener: the next service, of the app the bot names, starts and holds it.
    *lv.hello_app.lock().unwrap() = None;
    lv.hello.add_permits(1);
    bounded("the reload", async { chat.reload_for(&chat.setup().await, &rig.rows, "T0AAAA").await }).await;
    assert_eq!(chat.status(), Status::Running);
    after_hello(&chat, &rig.rows, &alpha_target(&rig)).await;
    assert!(ok_watch(&conn.ask(4, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
}

/// Until a status event tells a watcher that a service is not running.
async fn told_not_running(events: &mut tokio::sync::broadcast::Receiver<Evt>) {
    loop {
        match events.recv().await {
            Ok(Evt::Status(told)) if told.iter().any(|(_, e)| !matches!(e.service, ChatService::Running)) => return,
            Ok(_) => {}
            Err(e) => panic!("{e}"),
        }
    }
}

/// A window told the service stopped resolves the row again, and the chat must already read off with the code then: it
/// would otherwise read `Stopping`, which resolves as the mapping, so the drawer shows no Connect step until a later
/// refused watch makes it resolve again. The unit's turn off is held past the owner's earlier bound (`2 * STOP_WITHIN`,
/// which was outlasted once on a hosted runner): no watcher is told while it is held, and the first told reads it off.
#[tokio::test(flavor = "multi_thread")]
async fn the_chat_is_off_with_its_code_before_a_watcher_is_told_the_service_ended() {
    let (fake, lv) = live().await;
    *lv.bot_app.lock().unwrap() = Some("A0OWN".into());
    *lv.hello_app.lock().unwrap() = Some("A0OTHER".into());
    lv.hello.forget_permits(1000);
    let rig = rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let arm = Holds::here().arm("chat.unit.off").key(Arc::as_ptr(&hub) as usize).hold(1);
    let mut events = hub.subscribe();
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, watch(&rig.alpha, "C0AAAA")).await));
    lv.hello.add_permits(1);
    arm.reached_async(0).await;
    assert_eq!(rig.services.chat.status(), Status::Stopping, "the ended service's stop is held before the chat is off");
    let early = tokio::time::timeout(4 * crate::chat::STOP_WITHIN, told_not_running(&mut events)).await;
    assert!(early.is_err(), "a watcher was told the service ended while the chat read {:?}", rig.services.chat.status());
    arm.release(0);
    bounded("a status event", told_not_running(&mut events)).await;
    assert_eq!(rig.services.chat.status(), Status::Failed("wrong_app"));
}

/// A service that ended before any owner took its `Watches` gives none, so no owner would see its end: the first start
/// of an owner turns the chat off with the code.
#[tokio::test(flavor = "current_thread")]
async fn an_ended_service_no_owner_saw_is_turned_off_when_an_owner_is_started() {
    let (fake, lv) = live().await;
    *lv.bot_app.lock().unwrap() = Some("A0OWN".into());
    *lv.hello_app.lock().unwrap() = Some("A0OTHER".into());
    let home = Home::new(Some(SELF));
    let folder = home.configured();
    let rows = Workspaces::new();
    let alpha = rows.insert(row("alpha", &folder)).workspace_id.clone();
    // `begin_unowned` has no boot task, so no owner runs until the test starts one.
    let chat = Chat::begin_unowned(&home.env, &|p| config::read_file(p), &Registry::new(), starter(&fake));
    running(&chat).await;
    let target = ChatTarget { row: alpha, workspace: "T0AAAA".into(), channel: ChatChannel::try_from("C0AAAA".to_string()).unwrap() };
    let service = chat.admit(&rows, &target).expect("the service runs");
    until("the service's end", || service.ended() == Some("wrong_app")).await;
    assert_eq!(chat.status(), Status::Running, "nothing has turned the chat off yet");
    drop(chat.start_owner(rows.clone(), vec!["T0AAAA".into()]));
    until("the chat off with the service's code", || chat.status() == Status::Failed("wrong_app")).await;
    assert!(!chat.hub().running());
}

/// The boot's wait ends with the chat when the chat is retired while starting.
#[tokio::test(flavor = "current_thread")]
async fn the_boots_wait_ends_when_the_chat_is_retired_while_starting() {
    let home = Home::new(Some(SELF));
    let folder = home.folder("a");
    home.chat_toml(&[folder.to_string_lossy().into_owned()]);
    home.secrets();
    let rows = Workspaces::new();
    rows.insert(row("alpha", &folder));
    let never: crate::chat::Starter<sot_chat::service::Service> = Box::new(|_, _, _| Box::pin(std::future::pending()));
    let chat = Chat::begin_unowned(&home.env, &|p| config::read_file(p), &Registry::new(), never);
    let task = chat.start_owner(rows.clone(), vec!["T0AAAA".into()]);
    tokio::task::yield_now().await;
    tokio::task::yield_now().await;
    assert!(!task.is_finished(), "the wait holds while the chat starts");
    Participant::request_stop(&*chat);
    bounded("the boot's wait to end", task).await.unwrap();
    assert!(!chat.hub().running());
}

/// B1 review S3: a watch refused for a workspace the daemon does not run leaves nothing of it, however many such names a
/// connection sends: no desk, no slot, nothing walked at its close.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_watch_of_an_unknown_workspace_leaves_no_desk() {
    let (fake, _lv) = live().await;
    let rig = live_rig(&fake).await;
    let hub = rig.services.chat.hub().clone();
    let mut conn = connect(rig.services.clone()).await;
    assert!(ok_watch(&conn.ask(2, op::CHAT_WATCH, json!({"target": alpha_target(&rig)})).await));
    let before = hub.desks();
    for i in 0..1_000u64 {
        let target = json!({"row": rig.alpha, "workspace": format!("T9{i:06}"), "channel": "C0AAAA"});
        assert_eq!(code(&conn.ask(10 + i, op::CHAT_WATCH, json!({"target": target})).await), "unavailable");
    }
    assert_eq!(hub.desks(), before, "a refused watch made a desk");
    assert_eq!(hub.slots().len(), 1, "a refused watch held a slot");
}
