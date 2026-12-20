//! The link's tests, against fake servers of the test's own over loopback TLS (the certificates of `tests.rs`), under
//! tokio's paused clock, so a wait of 30 s costs nothing. A fake server hands each request to the test with a way to
//! answer it, so the test decides what the server does and when.
//!
//! The clock moves only when a test advances it. A test never parks the runtime while the link or a server has real
//! network or disk work in flight: tokio moves a paused clock to the next timer whenever the runtime parks, which would
//! fire the connection's own 3 s and 40 s bounds at once. So a test waits by yielding (`spin_until`, `settle`), awaits
//! the link or the store only through `unparked`, and reads a file the link writes only after `eventually` has seen
//! the write: the copy is written by a loop of its own, at no fixed time after an answer.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde_json::{json, Value as Json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};
use tokio::time::advance;
use tokio_rustls::TlsAcceptor;

use crate::{Key, Link, LinkState, Pin, ReadAnswer, Record, Set, Store, Value};

const A_PEM: &str = include_str!("fixtures/a.pem");
const A_KEY: &str = include_str!("fixtures/a.key");
const B_PEM: &str = include_str!("fixtures/b.pem");
const B_KEY: &str = include_str!("fixtures/b.key");
const WS: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
const ME: &str = "a1a2a3a4a5a6a7a8a9aaabacadaeaf00";
const TASK: &str = "11111111111111111111111111111111";
const MADE_AT: i64 = 1_800_000_000;

fn pin_of(pem: &str) -> Pin {
    Pin::of_certificate(
        CertificateDer::from_pem_slice(pem.as_bytes())
            .unwrap()
            .as_ref(),
    )
}

fn local_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// What a fake server does with a request.
enum Reply {
    Json(u16, Json),
    /// The head of an answer and two body bytes, then the connection closed.
    Cut,
}

/// A request a fake server read, and the way to answer it. Dropping it closes the connection with no answer.
struct Seen {
    created: i64,
    nonce: String,
    body: Json,
    reply: oneshot::Sender<Reply>,
}

impl Seen {
    fn answer(self, status: u16, body: Json) {
        let _ = self.reply.send(Reply::Json(status, body));
    }
}

struct Fake {
    addr: String,
    reads: mpsc::UnboundedReceiver<Seen>,
    changes: mpsc::UnboundedReceiver<Seen>,
    /// Connections whose client left while the request was unanswered.
    left: Arc<AtomicUsize>,
}

impl Fake {
    async fn read(&mut self) -> Seen {
        spin_until(|| self.reads.try_recv().ok()).await
    }

    async fn change(&mut self) -> Seen {
        spin_until(|| self.changes.try_recv().ok()).await
    }
}

/// Yields, with the clock where it is, until `found` returns something; a test that is stuck fails after 10 s.
async fn spin_until<T>(mut found: impl FnMut() -> Option<T>) -> T {
    let end = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(t) = found() {
            return t;
        }
        assert!(std::time::Instant::now() < end, "nothing happened in 10 s");
        tokio::task::yield_now().await;
    }
}

/// Awaits `work` without parking the runtime, so the clock stays where it is while the link or the store does real work.
async fn unparked<F: std::future::Future>(work: F) -> F::Output {
    tokio::pin!(work);
    loop {
        tokio::select! {
            biased;
            out = &mut work => return out,
            () = tokio::task::yield_now() => {}
        }
    }
}

/// Lets everything that can run, run: 100 ms of real time spent yielding, the clock where it is.
async fn settle() {
    let end = std::time::Instant::now() + Duration::from_millis(100);
    while std::time::Instant::now() < end {
        tokio::task::yield_now().await;
    }
}

/// Moves the clock by `by`, then lets what it released run.
async fn pass(by: Duration) {
    advance(by).await;
    settle().await;
}

const MS: Duration = Duration::from_millis(1);
const SECOND: Duration = Duration::from_secs(1);

/// A server showing `cert`, serving every connection until the test ends.
async fn fake(cert: &str, key: &str) -> Fake {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from_pem_slice(cert.as_bytes()).unwrap()],
            PrivateKeyDer::from_pem_slice(key.as_bytes()).unwrap(),
        )
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let ((reads_tx, reads), (changes_tx, changes)) =
        (mpsc::unbounded_channel(), mpsc::unbounded_channel());
    let left = Arc::new(AtomicUsize::new(0));
    let seen_left = left.clone();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (acceptor, reads, changes) =
                (acceptor.clone(), reads_tx.clone(), changes_tx.clone());
            let left = seen_left.clone();
            tokio::spawn(async move {
                let Ok(tls) = acceptor.accept(tcp).await else {
                    return;
                };
                serve(tls, reads, changes, left).await;
            });
        }
    });
    Fake {
        addr,
        reads,
        changes,
        left,
    }
}

async fn serve(
    mut tls: tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
    reads: mpsc::UnboundedSender<Seen>,
    changes: mpsc::UnboundedSender<Seen>,
    left: Arc<AtomicUsize>,
) {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 4096];
    let (head_len, length) = loop {
        let Ok(n @ 1..) = tls.read(&mut chunk).await else {
            return;
        };
        bytes.extend_from_slice(&chunk[..n]);
        if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&bytes[..at]).to_lowercase();
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length: "))
                .and_then(|n| n.trim().parse::<usize>().ok())
                .unwrap_or(0);
            break (at + 4, length);
        }
    };
    while bytes.len() < head_len + length {
        let Ok(n @ 1..) = tls.read(&mut chunk).await else {
            return;
        };
        bytes.extend_from_slice(&chunk[..n]);
    }
    let head = String::from_utf8_lossy(&bytes[..head_len]).to_string();
    let header = |name: &str| {
        head.lines()
            .find_map(|l| {
                l.to_lowercase()
                    .strip_prefix(&format!("{name}: "))
                    .map(|_| l[name.len() + 2..].to_string())
            })
            .unwrap_or_default()
    };
    let signature = header("signature-input");
    let created = signature.split("created=").nth(1).map_or(0, |t| {
        t.split(';').next().unwrap_or("").parse().unwrap_or(0)
    });
    let nonce = signature
        .split("nonce=\"")
        .nth(1)
        .map_or("", |t| t.split('"').next().unwrap_or(""));
    let (reply, wait) = oneshot::channel();
    let seen = Seen {
        created,
        nonce: nonce.to_string(),
        body: serde_json::from_slice(&bytes[head_len..head_len + length]).unwrap(),
        reply,
    };
    let _ = if head.starts_with("POST /v1/change ") {
        &changes
    } else {
        &reads
    }
    .send(seen);
    let mut probe = [0u8; 1];
    let outcome = tokio::select! {
        reply = wait => Some(reply),
        _ = tls.read(&mut probe) => None,
    };
    let text = match outcome {
        Some(Ok(Reply::Json(status, ref json))) => (status, json.to_string()),
        Some(Ok(Reply::Cut)) => (200, "x".repeat(100)),
        Some(Err(_)) => return,
        None => {
            left.fetch_add(1, Ordering::SeqCst);
            return;
        }
    };
    let cut = matches!(outcome, Some(Ok(Reply::Cut)));
    let body = if cut { &text.1[..2] } else { &text.1 };
    let answer = format!(
        "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        text.0,
        text.1.len()
    );
    let _ = tls.write_all(answer.as_bytes()).await;
    let _ = tls.shutdown().await;
}

fn task_set(id: &str, title: &str) -> Vec<Set> {
    vec![Set {
        kind: "task".into(),
        id: id.into(),
        field: "title".into(),
        expected: Value::Null,
        value: Value::Text(title.into()),
    }]
}

fn id(n: u8) -> String {
    format!("{n:032x}")
}

fn open(dir: &Path) -> Store {
    Store::open(&dir.join("w"), WS, ME).unwrap()
}

struct Rig {
    dir: tempfile::TempDir,
    link: Link,
}

impl Rig {
    async fn start(addresses: &[&str], cert: &str) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        Rig::start_in(dir, addresses, cert, |_| ()).await
    }

    /// `before` runs on the store before the link starts, to queue changes.
    async fn start_in(
        dir: tempfile::TempDir,
        addresses: &[&str],
        cert: &str,
        before: impl FnOnce(&mut Store),
    ) -> Rig {
        let mut store = open(dir.path());
        before(&mut store);
        let store = Arc::new(tokio::sync::Mutex::new(store));
        let addresses = addresses.iter().map(|a| a.to_string()).collect();
        let started = Link::start(pin_of(cert), addresses, Key::from_seed(&[7; 32]), store);
        let link = unparked(started).await.unwrap();
        Rig { dir, link }
    }

    async fn queue(&self, n: u8) -> String {
        let queued = self
            .link
            .queue(task_set(&id(n), "a title"), MADE_AT, "test");
        unparked(queued).await.unwrap().0
    }

    /// The store as a page is shown it.
    async fn shown(&self) -> Json {
        let store = unparked(self.link.store().lock()).await;
        serde_json::to_value(store.view()).unwrap()
    }

    /// Whether a change is still queued.
    async fn waiting(&self) -> bool {
        unparked(self.link.store().lock()).await.next().is_some()
    }
}

fn applied(change_id: &str) -> Json {
    json!({"change_id": change_id, "position": 5, "sets": [{"result": "applied"}]})
}

fn unavailable() -> Json {
    json!({"refused": "unavailable", "words": "busy"})
}

fn task(title: &str) -> Json {
    json!({"kind": "task", "id": TASK, "fields": {"title": title}})
}

async fn eventually(mut done: impl FnMut() -> bool) {
    spin_until(|| done().then_some(())).await;
}

/// The state the link has stopped in, once it has.
async fn stopped(link: &Link) -> String {
    spin_until(|| match link.status().state {
        LinkState::Stopped(words) => Some(words),
        _ => None,
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn a_reads_records_reach_the_store_and_survive_a_reopen() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let first = server.read().await;
    assert_eq!(
        first.body,
        json!({"workspace": WS, "since": null, "wait": 0})
    );
    first.answer(
        200,
        json!({"whole": true, "records": [task("one")], "since": "s1"}),
    );
    let held = server.read().await;
    assert_eq!(
        held.body["since"], "s1",
        "the next read follows at once, from the answer's since"
    );
    let Rig { dir, link } = rig;
    // The copy is written by a loop of its own: the next read does not wait for it, so the test does.
    eventually(|| open(dir.path()).since() == Some("s1")).await;
    drop(link);
    let reopened = open(dir.path());
    assert_eq!(reopened.since(), Some("s1"));
    let shown = serde_json::to_value(reopened.view()).unwrap();
    assert_eq!(shown["records"][0]["fields"]["title"], "one");
}

#[tokio::test(start_paused = true)]
async fn more_reads_again_at_once() {
    let mut server = fake(A_PEM, A_KEY).await;
    let _rig = Rig::start(&[&server.addr], A_PEM).await;
    server.read().await.answer(
        200,
        json!({"records": [task("a")], "since": "s1", "more": true}),
    );
    let second = server.read().await;
    assert_eq!(second.body["since"], "s1");
    second.answer(200, json!({"since": "s2"}));
    let third = server.read().await;
    assert_eq!(
        third.body["since"], "s2",
        "with the clock where it was, no wait came between the reads"
    );
}

#[tokio::test(start_paused = true)]
async fn the_copy_is_written_at_most_every_two_seconds() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    server.read().await.answer(200, json!({"since": "s1"}));
    eventually(|| open(rig.dir.path()).since() == Some("s1")).await;
    server
        .read()
        .await
        .answer(200, json!({"records": [task("b")], "since": "s2"}));
    let held = server.read().await;
    assert_eq!(
        held.body["since"], "s2",
        "the read does not wait for the write"
    );
    settle().await;
    assert_eq!(
        open(rig.dir.path()).since(),
        Some("s1"),
        "the second answer is not written yet"
    );
    pass(Duration::from_secs(2)).await;
    eventually(|| open(rig.dir.path()).since() == Some("s2")).await;
}

#[tokio::test(start_paused = true)]
async fn two_changes_go_out_in_order_the_second_after_the_first_is_answered_while_a_read_is_held() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let _held = server.read().await;
    let (one, two) = (rig.queue(1).await, rig.queue(2).await);
    let first = server.change().await;
    assert_eq!(first.body["change_id"], one.as_str());
    assert_eq!(first.body["for"], ME);
    pass(Duration::from_secs(10)).await;
    assert!(
        server.changes.try_recv().is_err(),
        "the second waits for the first's answer"
    );
    first.answer(200, applied(&one));
    let second = server.change().await;
    assert_eq!(second.body["change_id"], two.as_str());
    second.answer(200, applied(&two));
    eventually(|| {
        rig.link
            .store()
            .try_lock()
            .is_ok_and(|s| s.next().is_none())
    })
    .await;
    // No read has brought them, so both are still listed, oldest first, though neither is queued.
    let waiting = rig.shown().await["waiting"].clone();
    let ids: Vec<_> = waiting.as_array().unwrap().iter().map(|w| w["change_id"].clone()).collect();
    assert_eq!(ids, [json!(one), json!(two)]);
}

/// A caller whose bound runs out while the outbox is being written drops the future; the write still ends on the
/// blocking pool, and the change must still be sent.
#[tokio::test(start_paused = true)]
async fn a_change_whose_caller_gave_up_during_its_write_is_still_sent() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let _held = server.read().await;
    settle().await;
    let queued = rig.link.queue(task_set(&id(1), "a title"), MADE_AT, "test");
    tokio::pin!(queued);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(
        std::future::Future::poll(queued.as_mut(), &mut cx).is_pending(),
        "the write is in flight"
    );
    drop(queued);
    let sent = server.change().await;
    assert_eq!(sent.body["for"], ME);
}

/// The revision comes back with the id, read under the same lock as the write.
#[tokio::test(start_paused = true)]
async fn a_queued_change_answers_with_its_id_and_the_revision_it_made() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let _held = server.read().await;
    settle().await;
    let before = revision(&rig).await;
    let (_, made) = unparked(rig.link.queue(task_set(&id(1), "a title"), MADE_AT, "test"))
        .await
        .unwrap();
    assert_eq!(made, before + 1);
}

#[tokio::test(start_paused = true)]
async fn unavailable_is_retried_after_1_2_4_to_30_seconds_and_the_wait_resets_after_an_answer() {
    let mut server = fake(A_PEM, A_KEY).await;
    let _rig = Rig::start(&[&server.addr], A_PEM).await;
    let mut seen = server.read().await;
    for secs in [1, 2, 4, 8, 16, 30, 30] {
        seen.answer(503, unavailable());
        settle().await;
        pass(Duration::from_secs(secs) - MS).await;
        assert!(server.reads.try_recv().is_err(), "not before {secs} s");
        advance(MS).await;
        seen = server.read().await;
    }
    seen.answer(200, json!({"since": "s"}));
    server.read().await.answer(503, unavailable());
    settle().await;
    pass(SECOND - MS).await;
    assert!(
        server.reads.try_recv().is_err(),
        "the wait began again at 1 s: not before 1 s"
    );
    advance(MS).await;
    server.read().await;
}

/// Setting the state takes the store's lock, which a page or the copy's write may hold for a while: the wait is still
/// counted from the refusal, so the clock is moved while the page holds the store.
#[tokio::test(start_paused = true)]
async fn the_wait_is_counted_from_the_refusal_while_a_page_holds_the_store() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    server.read().await.answer(200, json!({"since": "s1"}));
    let held = server.read().await;
    let page = spin_until(|| rig.link.store().try_lock().ok()).await;
    held.answer(503, unavailable());
    eventually(|| matches!(rig.link.status().state, LinkState::Connecting(Some(_)))).await;
    pass(SECOND - MS).await;
    drop(page);
    settle().await;
    assert!(server.reads.try_recv().is_err(), "not before 1 s");
    advance(MS).await;
    server.read().await;
}

#[tokio::test(start_paused = true)]
async fn clock_corrects_created_and_sends_once_more_and_never_moves_made_at() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let first = server.read().await;
    assert!((first.created - local_now()).abs() < 5);
    let nonce = first.nonce.clone();
    first.answer(
        401,
        json!({"refused": "clock", "words": "off", "now": local_now() + 1000}),
    );
    let second = server.read().await;
    assert!(
        (second.created - local_now() - 1000).abs() < 5,
        "{} {}",
        second.created,
        local_now()
    );
    assert_ne!(second.nonce, nonce);
    let change = rig.queue(1).await;
    let sent = server.change().await;
    assert_eq!(sent.body["change_id"], change.as_str());
    assert_eq!(sent.body["made_at"], MADE_AT);
    assert!((sent.created - local_now() - 1000).abs() < 5);
    second.answer(
        401,
        json!({"refused": "clock", "words": "off", "now": local_now() + 1000}),
    );
    settle().await;
    assert!(
        server.reads.try_recv().is_err(),
        "a second clock refusal is waited out, not sent at once"
    );
    pass(SECOND).await;
    server.read().await;
}

#[tokio::test(start_paused = true)]
async fn replay_is_signed_again_once() {
    let mut server = fake(A_PEM, A_KEY).await;
    let _rig = Rig::start(&[&server.addr], A_PEM).await;
    let first = server.read().await;
    let nonce = first.nonce.clone();
    first.answer(401, json!({"refused": "replay", "words": "again"}));
    let second = server.read().await;
    assert_ne!(second.nonce, nonce, "signed again, at once");
    second.answer(401, json!({"refused": "replay", "words": "again"}));
    settle().await;
    assert!(
        server.reads.try_recv().is_err(),
        "a second replay is waited out"
    );
    pass(SECOND).await;
    server.read().await;
}

#[tokio::test(start_paused = true)]
async fn revoked_stops_with_words_and_the_change_stays_queued() {
    let mut server = fake(A_PEM, A_KEY).await;
    let dir = tempfile::tempdir().unwrap();
    let rig = Rig::start_in(dir, &[&server.addr], A_PEM, |s| {
        s.queue(task_set(&id(1), "kept"), MADE_AT, "test").unwrap();
    })
    .await;
    server
        .read()
        .await
        .answer(401, json!({"refused": "revoked", "words": "gone"}));
    let words = stopped(&rig.link).await;
    assert!(words.contains("revoked"), "{words}");
    assert!(rig.waiting().await, "the change stays queued");
    pass(Duration::from_secs(90)).await;
    assert!(server.reads.try_recv().is_err(), "no read after the stop");
}

#[tokio::test(start_paused = true)]
async fn each_refusal_that_ends_the_link_says_why() {
    for (code, status, extra, wanted) in [
        (
            "unknown_key",
            401,
            json!({}),
            "does not know this computer's key",
        ),
        (
            "wrong_workspace",
            404,
            json!({}),
            "does not hold this workspace",
        ),
        (
            "unsupported_version",
            404,
            json!({"versions": ["v2", "v3"]}),
            "v2, v3",
        ),
    ] {
        let mut server = fake(A_PEM, A_KEY).await;
        let rig = Rig::start(&[&server.addr], A_PEM).await;
        let mut body = json!({"refused": code, "words": "no"});
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        server.read().await.answer(status, body);
        let words = stopped(&rig.link).await;
        assert!(words.contains(wanted), "{code}: {words}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_stores_server_record_is_used_from_the_start() {
    let (mut old, mut new) = (fake(A_PEM, A_KEY).await, fake(A_PEM, A_KEY).await);
    let held = Record {
        kind: "server".into(),
        id: WS.into(),
        fields: [("addresses".to_string(), Value::List(vec![new.addr.clone()]))].into(),
        ..Record::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let _rig = Rig::start_in(dir, &[&old.addr], A_PEM, |s| {
        s.apply_read(&ReadAnswer {
            records: vec![held],
            since: Some("s0".into()),
            ..ReadAnswer::default()
        });
        s.flush().unwrap();
    })
    .await;
    assert_eq!(new.read().await.body["since"], "s0");
    assert!(old.reads.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn a_read_refused_as_a_fault_of_the_client_stops_the_link() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    server
        .read()
        .await
        .answer(400, json!({"refused": "bad_request", "words": "no"}));
    assert!(stopped(&rig.link).await.contains("fault"));
}

#[tokio::test(start_paused = true)]
async fn a_change_refused_not_allowed_is_kept_as_refused_and_the_next_is_sent() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let _held = server.read().await;
    let (one, two) = (rig.queue(1).await, rig.queue(2).await);
    server
        .change()
        .await
        .answer(403, json!({"refused": "not_allowed", "words": "not yours"}));
    let second = server.change().await;
    assert_eq!(second.body["change_id"], two.as_str());
    assert_eq!(
        rig.link.status().state,
        LinkState::Connected,
        "a refusal the link handles is an answer"
    );
    second.answer(200, applied(&two));
    eventually(|| {
        rig.link
            .store()
            .try_lock()
            .is_ok_and(|s| s.next().is_none())
    })
    .await;
    let shown = rig.shown().await;
    assert_eq!(shown["refused"][0]["change_id"], one.as_str());
    assert_eq!(shown["refused"][0]["code"], "not_allowed");
}

#[tokio::test(start_paused = true)]
async fn an_address_showing_another_certificate_is_passed_over() {
    let mut other = fake(B_PEM, B_KEY).await;
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&other.addr, &server.addr], A_PEM).await;
    server.read().await.answer(200, json!({"since": "s1"}));
    assert!(
        other.reads.try_recv().is_err(),
        "the other certificate's server read nothing"
    );
    assert_eq!(server.read().await.body["since"], "s1");
    assert_eq!(rig.link.status().state, LinkState::Connected);
}

#[tokio::test(start_paused = true)]
async fn a_server_records_addresses_are_tried_before_the_invitations() {
    let (mut old, mut new) = (fake(A_PEM, A_KEY).await, fake(A_PEM, A_KEY).await);
    let rig = Rig::start(&[&old.addr], A_PEM).await;
    assert_eq!(rig.link.addresses(), vec![old.addr.clone()]);
    let record = json!({"kind": "server", "id": WS, "fields": {"addresses": [new.addr]}});
    old.read()
        .await
        .answer(200, json!({"records": [record], "since": "s1"}));
    assert_eq!(new.read().await.body["since"], "s1");
    assert!(old.reads.try_recv().is_err());
    assert_eq!(
        rig.link.addresses(),
        vec![new.addr.clone(), old.addr.clone()],
        "the link's list, which an invitation made for someone else carries"
    );
}

#[tokio::test(start_paused = true)]
async fn a_connection_closed_mid_answer_is_retried() {
    let mut server = fake(A_PEM, A_KEY).await;
    let _rig = Rig::start(&[&server.addr], A_PEM).await;
    let _ = server.read().await.reply.send(Reply::Cut);
    settle().await;
    assert!(server.reads.try_recv().is_err(), "the retry waits 1 s");
    pass(SECOND).await;
    server.read().await;
}

#[tokio::test(start_paused = true)]
async fn stopping_the_link_ends_both_connections_within_a_second() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let _held = server.read().await;
    rig.queue(1).await;
    let _sending = server.change().await;
    drop(rig);
    let end = std::time::Instant::now() + SECOND;
    while server.left.load(Ordering::SeqCst) < 2 && std::time::Instant::now() < end {
        tokio::task::yield_now().await;
    }
    assert_eq!(
        server.left.load(Ordering::SeqCst),
        2,
        "both connections ended within a second"
    );
}

/// An address nothing listens at: a connection to it is refused at once.
async fn dead_address() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().to_string()
}

/// An address that accepts a connection and never speaks.
async fn silent_address() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((tcp, _)) = listener.accept().await {
            held.push(tcp);
        }
    });
    addr
}

async fn revision(rig: &Rig) -> u64 {
    spin_until(|| rig.link.store().try_lock().ok().map(|s| s.revision())).await
}

#[tokio::test(start_paused = true)]
async fn a_read_applied_while_a_page_holds_the_store_does_not_lock_it_for_good() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    server.read().await.answer(200, json!({"since": "s1"}));
    server.read().await.answer(200, json!({"since": "s2"}));
    let held = server.read().await;
    // A change is told to wait, so the state is `Connecting` when the read is answered.
    rig.queue(1).await;
    server.change().await.answer(503, unavailable());
    settle().await;
    let page = spin_until(|| rig.link.store().try_lock().ok()).await;
    held.answer(200, json!({"since": "s3"}));
    settle().await;
    pass(Duration::from_secs(2)).await;
    drop(page);
    settle().await;
    assert_eq!(
        server.read().await.body["since"],
        "s3",
        "the link reads again"
    );
    eventually(|| rig.link.store().try_lock().is_ok()).await;
}

#[tokio::test(start_paused = true)]
async fn addresses_are_tried_in_order() {
    let (mut first, mut second) = (fake(A_PEM, A_KEY).await, fake(A_PEM, A_KEY).await);
    let _rig = Rig::start(&[&first.addr, &second.addr], A_PEM).await;
    first.read().await.answer(200, json!({"since": "s1"}));
    let _held = first.read().await;
    settle().await;
    assert!(
        second.reads.try_recv().is_err(),
        "the second address was never needed"
    );
}

#[tokio::test(start_paused = true)]
async fn each_request_starts_at_the_address_that_last_answered() {
    let (silent, mut server) = (silent_address().await, fake(A_PEM, A_KEY).await);
    let rig = Rig::start(&[&silent, &server.addr], A_PEM).await;
    settle().await;
    pass(Duration::from_millis(3010)).await;
    server.read().await.answer(200, json!({"since": "s1"}));
    let _held = server.read().await;
    rig.queue(1).await;
    let change = server.change().await;
    assert!(
        change.body["change_id"].is_string(),
        "sent without waiting out the silent address again"
    );
}

#[tokio::test(start_paused = true)]
async fn a_server_record_with_no_usable_address_leaves_the_list_as_it_was() {
    let (mut old, dead) = (fake(A_PEM, A_KEY).await, dead_address().await);
    let _rig = Rig::start(&[&old.addr], A_PEM).await;
    // An IPv6 address without its brackets, and an address nothing listens at.
    let record =
        json!({"kind": "server", "id": WS, "fields": {"addresses": ["2001:db8::7:7443", dead]}});
    old.read()
        .await
        .answer(200, json!({"records": [record], "since": "s1"}));
    let held = old.read().await;
    assert_eq!(
        held.body["since"], "s1",
        "the invitation's address still answers"
    );
    let unusable =
        json!({"kind": "server", "id": WS, "fields": {"addresses": ["2001:db8::7:7443"]}});
    held.answer(200, json!({"records": [unusable], "since": "s2"}));
    assert_eq!(old.read().await.body["since"], "s2");
}

#[tokio::test(start_paused = true)]
async fn each_round_may_correct_the_clock_once() {
    let mut server = fake(A_PEM, A_KEY).await;
    let _rig = Rig::start(&[&server.addr], A_PEM).await;
    let off = |by: i64| json!({"refused": "clock", "words": "off", "now": local_now() + by});
    server.read().await.answer(401, off(1000));
    server.read().await.answer(401, off(2000));
    settle().await;
    pass(SECOND).await;
    let third = server.read().await;
    assert!((third.created - local_now() - 1000).abs() < 5);
    third.answer(401, off(2000));
    let fourth = server.read().await;
    assert!(
        (fourth.created - local_now() - 2000).abs() < 5,
        "corrected again, at once"
    );
}

#[tokio::test(start_paused = true)]
async fn a_clock_refusal_without_the_time_is_waited_out() {
    let mut server = fake(A_PEM, A_KEY).await;
    let _rig = Rig::start(&[&server.addr], A_PEM).await;
    server
        .read()
        .await
        .answer(401, json!({"refused": "clock", "words": "off"}));
    settle().await;
    assert!(server.reads.try_recv().is_err());
    pass(SECOND).await;
    server.read().await;
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_copy_that_cannot_be_written_leaves_the_link_running_and_says_so() {
    use std::os::unix::fs::PermissionsExt;
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let folder = rig.dir.path().join("w");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o500)).unwrap();
    let writable = std::fs::write(folder.join("probe"), b"").is_ok();
    server
        .read()
        .await
        .answer(200, json!({"records": [task("one")], "since": "s1"}));
    let held = server.read().await;
    let (read_only, status) = (!writable, rig.link.status());
    if read_only {
        let words = spin_until(|| rig.link.status().copy).await;
        assert!(words.contains("cache.json"), "{words}");
        assert_ne!(status.state, LinkState::Stopped(String::new()));
        assert!(
            matches!(rig.link.status().state, LinkState::Connected),
            "still running"
        );
    }
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    if !read_only {
        return; // an account that ignores permissions, such as root, cannot fail a write this way
    }
    pass(Duration::from_secs(2)).await;
    eventually(|| rig.link.status().copy.is_none() && open(rig.dir.path()).since() == Some("s1"))
        .await;
    drop(held);
}

#[tokio::test(start_paused = true)]
async fn an_answer_without_since_is_waited_out_and_the_old_since_kept() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    server.read().await.answer(200, json!({"since": "s1"}));
    server
        .read()
        .await
        .answer(200, json!({"records": [task("x")]}));
    settle().await;
    assert!(
        server.reads.try_recv().is_err(),
        "waited as for unavailable"
    );
    pass(SECOND).await;
    assert_eq!(server.read().await.body["since"], "s1");
    assert_eq!(
        rig.shown().await["records"],
        json!([]),
        "the faulty answer was not applied"
    );
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_cannot_be_read_is_waited_out_and_does_not_stop_the_link() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    server.read().await.answer(200, json!("nonsense"));
    settle().await;
    assert!(server.reads.try_recv().is_err());
    pass(SECOND).await;
    server.read().await;
    assert!(!matches!(rig.link.status().state, LinkState::Stopped(_)));
}

#[tokio::test(start_paused = true)]
async fn a_failed_round_says_why_and_moves_the_revision() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    assert_eq!(rig.link.status().state, LinkState::Connecting(None));
    server.read().await.answer(200, json!({"since": "s1"}));
    let held = server.read().await;
    settle().await;
    let (connected, before) = (rig.link.status(), revision(&rig).await);
    assert_eq!(connected.state, LinkState::Connected);
    held.answer(503, json!({"refused": "unavailable", "words": "slow down"}));
    settle().await;
    let LinkState::Connecting(Some(why)) = rig.link.status().state else {
        panic!("a failed round is Connecting, with words")
    };
    assert!(why.contains("slow down"), "{why}");
    assert!(
        revision(&rig).await > before,
        "a page sees the state change"
    );
}

#[tokio::test(start_paused = true)]
async fn the_first_read_asks_for_an_answer_at_once_and_a_held_one_after() {
    let mut server = fake(A_PEM, A_KEY).await;
    let _rig = Rig::start(&[&server.addr], A_PEM).await;
    let first = server.read().await;
    assert_eq!(first.body["wait"], 0, "the first read after a start");
    first.answer(200, json!({"since": "s1"}));
    let held = server.read().await;
    assert_eq!(held.body["wait"], 25, "once the server has answered");
}

#[tokio::test(start_paused = true)]
async fn a_read_answered_with_nothing_new_is_not_followed_at_once() {
    let mut server = fake(A_PEM, A_KEY).await;
    let _rig = Rig::start(&[&server.addr], A_PEM).await;
    server.read().await.answer(200, json!({"since": "s1"}));
    server.read().await.answer(200, json!({"since": "s1"}));
    settle().await;
    assert!(
        server.reads.try_recv().is_err(),
        "an answer with nothing new waits out the second"
    );
    pass(SECOND).await;
    server.read().await;
}

#[tokio::test(start_paused = true)]
async fn a_change_refused_bad_code_stops_the_link_and_stays_queued() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let _held = server.read().await;
    rig.queue(1).await;
    server
        .change()
        .await
        .answer(403, json!({"refused": "bad_code", "words": "no"}));
    assert!(stopped(&rig.link).await.contains("fault"));
    assert!(rig.waiting().await);
}

#[tokio::test(start_paused = true)]
async fn an_answer_with_the_wrong_number_of_results_stops_the_link_and_stays_queued() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    let _held = server.read().await;
    let change = rig.queue(1).await;
    let wrong = json!({"change_id": change, "position": 5, "sets": []});
    server.change().await.answer(200, wrong);
    assert!(stopped(&rig.link).await.contains("did not match"));
    assert!(rig.waiting().await);
}

#[test]
fn the_list_is_the_records_usable_addresses_then_the_invitations_with_no_duplicates() {
    let list = |v: &[&str]| v.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let mut held = crate::link::Addresses::new(list(&["a:1", "b:2", "a:1"]));
    assert_eq!(
        held.list,
        list(&["a:1", "b:2"]),
        "the invitation's list, each address once, until a record is read"
    );
    held.use_record(Some(list(&["c:3", "b:2", "c:3"])));
    assert_eq!(
        held.list,
        list(&["c:3", "b:2", "a:1"]),
        "the record's first, each address once"
    );
    held.use_record(None);
    assert_eq!(
        held.list,
        list(&["a:1", "b:2"]),
        "no record: the invitation's, each once"
    );
}

#[tokio::test(start_paused = true)]
async fn a_change_no_record_confirms_is_released_by_the_last_part_of_a_read_sent_after_its_answer() {
    let mut server = fake(A_PEM, A_KEY).await;
    let rig = Rig::start(&[&server.addr], A_PEM).await;
    // The first read is sent before any answer is recorded.
    let first = server.read().await;
    let one = rig.queue(1).await;
    server.change().await.answer(200, applied(&one));
    eventually(|| rig.link.store().try_lock().is_ok_and(|s| s.next().is_none())).await;
    let listed = || async { rig.shown().await["waiting"].as_array().unwrap().len() };
    // Its complete answer reaches no record and is not enough: it was sent before the answer was recorded.
    first.answer(200, json!({"since": "s1"}));
    pass(Duration::from_secs(2)).await;
    let second = server.read().await;
    pass(Duration::from_secs(3)).await;
    assert_eq!(listed().await, 1);
    // A read sent after the answer, cut with more to come, releases nothing.
    second.answer(200, json!({"since": "s2", "more": true}));
    let third = server.read().await;
    pass(Duration::from_secs(3)).await;
    assert_eq!(listed().await, 1);
    // Its last part does.
    third.answer(200, json!({"since": "s3"}));
    pass(Duration::from_secs(5)).await;
    // Written to the outbox once the copy is: a store opened from the files lists nothing.
    eventually(|| serde_json::to_value(open(rig.dir.path()).view()).unwrap()["waiting"] == json!([])).await;
    assert_eq!(listed().await, 0);
}
