//! The shared workspace service's tests, against a fake server of the test's own over loopback TLS 1.3, shown under the
//! test certificate of `sot-shared`. A request the fake holds (`None`) stays open until the client leaves, as a server's
//! held read does. The operations are called as the page channel calls them, on a blocking thread.

use std::sync::atomic::{AtomicBool, AtomicUsize};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde_json::Value as Json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use super::*;
use crate::lifecycle::retire::{retire, Registry};

const PEM: &str = include_str!("../../shared/src/fixtures/a.pem");
const KEY: &str = include_str!("../../shared/src/fixtures/a.key");
pub(crate) const WS: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
const OTHER_WS: &str = "1f1e2d3c4b5a69788796a5b4c3d2e1f0";
const ME: &str = "a1a2a3a4a5a6a7a8a9aaabacadaeaf00";
const OTHER_MEMBER: &str = "b1b2b3b4b5b6b7b8b9babbbcbdbebf00";
const TASK: &str = "11111111111111111111111111111111";
const CODE: &str = "c0c1c2c3c4c5c6c7c8c9cacbcccdcecf";

#[derive(Clone)]
pub(crate) struct Seen {
    path: String,
    keyid: String,
    /// The `created` of the request's signature, in seconds.
    created: i64,
    body: Json,
}

pub(crate) struct Fake {
    pub(crate) addr: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    /// Connections whose client left while the request was held.
    left: Arc<AtomicUsize>,
    /// While set, a join is answered only once this is cleared.
    hold_join: Arc<AtomicBool>,
    /// Accepts the connections; aborted, the port listens no more.
    accepting: tokio::task::JoinHandle<()>,
}

impl Fake {
    /// The server goes away: nothing listens at its address until another is started there.
    pub(crate) async fn away(self) -> String {
        self.accepting.abort();
        let _ = self.accepting.await;
        self.addr
    }

    fn count(&self, path: &str) -> usize {
        lock(&self.seen).iter().filter(|s| s.path == path).count()
    }

    fn first(&self, path: &str) -> Seen {
        lock(&self.seen).iter().find(|s| s.path == path).cloned().unwrap_or_else(|| panic!("the server saw no {path}"))
    }
}

/// The records a first read answers with.
fn whole() -> Json {
    let by = json!({ "position": 1, "by": ME, "key": "k", "for": ME, "via": "page", "made_at": 1, "at": 1 });
    json!({
        "whole": true, "since": "s1", "names": { ME: "Ann" },
        "records": [{ "kind": "task", "id": TASK, "fields": { "title": "Fit the drift data", "state": "open" }, "made": by, "changed": by }],
    })
}

/// A server that joins anyone, answers a first read with `whole()`, and holds every later read and every change.
fn normal(seen: &Seen) -> Option<(u16, Json)> {
    match seen.path.as_str() {
        "/v1/join" => Some((200, json!({ "member": ME, "key": seen.keyid }))),
        "/v1/read" if seen.body["since"].is_null() => Some((200, whole())),
        _ => None,
    }
}

async fn fake(answer: impl Fn(&Seen) -> Option<(u16, Json)> + Send + Sync + 'static) -> Fake {
    fake_at("127.0.0.1:0", answer).await
}

pub(crate) async fn fake_at(address: &str, answer: impl Fn(&Seen) -> Option<(u16, Json)> + Send + Sync + 'static) -> Fake {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from_pem_slice(PEM.as_bytes()).unwrap()], PrivateKeyDer::from_pem_slice(KEY.as_bytes()).unwrap())
        .unwrap();
    let listener = TcpListener::bind(address).await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (acceptor, answer) = (TlsAcceptor::from(Arc::new(config)), Arc::new(answer));
    let (seen, left) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicUsize::new(0)));
    let hold_join = Arc::new(AtomicBool::new(false));
    let (seen_by, left_by, hold_by) = (seen.clone(), left.clone(), hold_join.clone());
    let accepting = tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (acceptor, answer, seen, left, hold) = (acceptor.clone(), answer.clone(), seen_by.clone(), left_by.clone(), hold_by.clone());
            tokio::spawn(async move {
                let Ok(mut tls) = acceptor.accept(tcp).await else { return };
                let mut bytes = Vec::new();
                let mut chunk = [0u8; 4096];
                let (head, length) = loop {
                    let Ok(n @ 1..) = tls.read(&mut chunk).await else { return };
                    bytes.extend_from_slice(&chunk[..n]);
                    if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&bytes[..at]).to_string();
                        let length = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|n| n.trim().parse().ok())).unwrap_or(0usize);
                        break (head, (at + 4, length));
                    }
                };
                while bytes.len() < length.0 + length.1 {
                    let Ok(n @ 1..) = tls.read(&mut chunk).await else { return };
                    bytes.extend_from_slice(&chunk[..n]);
                }
                let keyid = head.split("keyid=\"").nth(1).map_or("", |t| t.split('"').next().unwrap_or("")).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
                let created = head.split("created=").nth(1).and_then(|t| t.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(0);
                let request = Seen { path, keyid, created, body: serde_json::from_slice(&bytes[length.0..length.0 + length.1]).unwrap() };
                lock(&seen).push(request.clone());
                while request.path == "/v1/join" && hold.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                // A held request is asked again every 20 ms until the client leaves, so what the server answers can follow
                // what it was sent meanwhile, as a held read's does.
                let mut probe = [0u8; 1];
                loop {
                    if let Some((status, body)) = answer(&request) {
                        let body = body.to_string();
                        let _ = tls.write_all(format!("HTTP/1.1 {status} x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
                        let _ = tls.shutdown().await;
                        break;
                    }
                    if tokio::time::timeout(Duration::from_millis(20), tls.read(&mut probe)).await.is_ok() {
                        left.fetch_add(1, Ordering::SeqCst);
                        break;
                    }
                }
            });
        }
    });
    Fake { addr, seen, left, hold_join, accepting }
}

pub(crate) fn invitation(workspace: &str, addr: &str) -> String {
    invitation_of(workspace, &[addr])
}

fn invitation_of(workspace: &str, addresses: &[&str]) -> String {
    let certificate = Pin::of_certificate(CertificateDer::from_pem_slice(PEM.as_bytes()).unwrap().as_ref());
    Invitation { workspace: workspace.into(), certificate, addresses: addresses.iter().map(|a| a.to_string()).collect(), code: CODE.into() }.encode().unwrap()
}

/// An operation on a blocking thread, as the page channel runs it.
async fn on_a_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(f).await.unwrap()
}

async fn read(service: &Arc<SharedService>, after: Option<u64>) -> Json {
    let ops = service.ops(Workspaces::new());
    on_a_thread(move || (ops.read)(after)).await.unwrap_or_else(|e| panic!("read refused: {}", e.words))
}

pub(crate) async fn until(what: &str, mut ready: impl AsyncFnMut() -> bool) {
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while !ready().await {
        assert!(std::time::Instant::now() < end, "{what}: not within 10 s");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// How long a test that is not about a folder's bound lets a folder take. The product's 5 s is reached on a loaded computer:
/// the process starts its children one at a time, and a `git` that itself took under 0.2 s was seen to answer after 7 s, its
/// start in line behind those of the tests running beside it.
pub(crate) const PATIENT: Duration = Duration::from_secs(60);

/// The real `git`, asked with that patience.
pub(crate) fn patient() -> Suggest {
    Suggest::with(PathBuf::from("git"), PATIENT)
}

/// A service whose folder is in a temporary directory, joined to `server`, patient with its rows' folders.
pub(crate) async fn joined(server: &Fake) -> (tempfile::TempDir, Arc<SharedService>) {
    let dir = tempfile::tempdir().unwrap();
    let mut service = SharedService::new(dir.path().join("shared"));
    Arc::get_mut(&mut service).expect("nothing else holds a new service").suggest = patient();
    assert_eq!(service.join(&invitation(WS, &server.addr)).await, Ok((WS.to_string(), ME.to_string())));
    (dir, service)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_writes_an_owner_only_folder_starts_the_link_and_a_read_shows_the_servers_records() {
    let server = fake(normal).await;
    let dir = tempfile::tempdir().unwrap();
    let service = SharedService::new(dir.path().join("shared"));
    assert_eq!(service.line(), "shared workspace: not joined");
    assert_eq!(service.join(&invitation(WS, &server.addr)).await, Ok((WS.to_string(), ME.to_string())));
    let sent = server.first("/v1/join");
    assert_eq!((sent.body["workspace"].as_str(), sent.body["code"].as_str()), (Some(WS), Some(CODE)));
    let folder = dir.path().join("shared").join(WS);
    for file in ["key", "joined.json"] {
        assert!(folder.join(file).is_file(), "{file}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&folder), mode(&folder.join("key")), mode(&folder.join("joined.json"))), (0o700, 0o600, 0o600));
    }
    until("the server's records", async || read(&service, None).await["records"].as_array().is_some_and(|r| !r.is_empty())).await;
    let answer = read(&service, None).await;
    assert_eq!((answer["workspace"].as_str(), answer["me"]["member"].as_str(), answer["me"]["name"].as_str()), (Some(WS), Some(ME), Some("Ann")));
    assert_eq!((answer["records"][0]["id"].as_str(), answer["records"][0]["fields"]["title"].as_str()), (Some(TASK), Some("Fit the drift data")));
    until("connected", async || read(&service, None).await["connected"] == json!(true)).await;
    assert!(service.line().starts_with(&format!("shared workspace {WS}: connected")), "{}", service.line());
    let revision = read(&service, None).await["revision"].as_u64().unwrap();
    let short = read(&service, Some(revision)).await;
    assert_eq!((short["unchanged"].clone(), short["revision"].as_u64(), short.get("records")), (json!(true), Some(revision), None));
    // The whole answer says what the check takes, from the crate's one table; the short one does not.
    assert_eq!(answer["settable"], sot_shared::settable(None));
    assert!(short.get("settable").is_none(), "{short}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_workspace_is_refused_and_the_first_stays_and_the_same_one_joins_again_with_its_key() {
    let server = fake(normal).await;
    let (dir, service) = joined(&server).await;
    let refused = service.join(&invitation(OTHER_WS, &server.addr)).await.unwrap_err();
    assert!(refused.contains(WS), "{refused}");
    assert!(!dir.path().join("shared").join(OTHER_WS).exists(), "a refused join makes nothing");
    assert_eq!(server.count("/v1/join"), 1, "and sends nothing");
    assert!(service.line().contains(WS));
    assert_eq!(service.join(&invitation(WS, &server.addr)).await, Ok((WS.to_string(), ME.to_string())));
    let sent: Vec<Seen> = lock(&server.seen).iter().filter(|s| s.path == "/v1/join").cloned().collect();
    assert_eq!((sent.len(), sent[0].keyid == sent[1].keyid), (2, true), "the same key");
    until("the records after the second join", async || !read(&service, None).await["records"].as_array().unwrap().is_empty()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_join_writes_no_workspace_file_and_starts_nothing() {
    let server = fake(|_| Some((403, json!({ "refused": "bad_code", "words": "the code was used" })))).await;
    let dir = tempfile::tempdir().unwrap();
    let service = SharedService::new(dir.path().join("shared"));
    let refused = service.join(&invitation(WS, &server.addr)).await.unwrap_err();
    assert!(refused.contains("the code was used"), "{refused}");
    assert!(!dir.path().join("shared").join(WS).join("joined.json").exists());
    assert!(dir.path().join("shared").join(WS).join("key").is_file(), "the key stays, for a join answered but lost");
    assert_eq!(service.line(), "shared workspace: not joined");
    assert!(service.join("sw1_nothing").await.unwrap_err().starts_with("this is not an invitation:"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restart_opens_the_joined_store_and_starts_its_link() {
    let server = fake(normal).await;
    let (dir, service) = joined(&server).await;
    let key = server.first("/v1/join").keyid;
    drop(service);
    let restarted = SharedService::boot(dir.path().join("shared")).await;
    assert!(restarted.line().starts_with(&format!("shared workspace {WS}:")), "{}", restarted.line());
    until("the records after the restart", async || !read(&restarted, None).await["records"].as_array().unwrap().is_empty()).await;
    until("the reads", async || server.count("/v1/read") >= 2).await;
    assert_eq!(server.count("/v1/join"), 1, "a restart joins nothing");
    let reads: Vec<Seen> = lock(&server.seen).iter().filter(|s| s.path == "/v1/read").cloned().collect();
    assert!(reads.len() >= 2 && reads.iter().all(|r| r.keyid == key), "the restarted link signs with the joined key");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_that_cannot_be_read_is_reported_and_left_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("shared").join(WS).join("joined.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "not json").unwrap();
    let service = SharedService::boot(dir.path().join("shared")).await;
    assert!(service.line().starts_with("shared workspace: not running (the file ") && service.line().contains("joined.json"), "{}", service.line());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "not json");
    let refused = service.join(&invitation(OTHER_WS, "127.0.0.1:1")).await.unwrap_err();
    assert!(refused.contains("joined.json"), "{refused}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn before_a_join_each_verb_answers_not_joined_naming_the_command() {
    let service = SharedService::new(tempfile::tempdir().unwrap().path().join("shared"));
    let ops = service.ops(Workspaces::new());
    let answers = on_a_thread(move || [(ops.read)(None), (ops.change)(Vec::new()), (ops.dismiss)("x".into())]).await;
    for answer in answers {
        let Err(refused) = answer else { panic!("answered before a join") };
        assert_eq!(refused.code, SharedCode::NotJoined);
        assert!(refused.words.contains("sotd shared join"), "{}", refused.words);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_through_the_capability_shows_in_waiting_and_reaches_the_server() {
    let server = fake(normal).await;
    let (_dir, service) = joined(&server).await;
    until("connected", async || read(&service, None).await["connected"] == json!(true)).await;
    let before = read(&service, None).await["revision"].as_u64().unwrap();
    let ops = service.ops(Workspaces::new());
    let sets = vec![json!({ "kind": "task", "id": TASK, "field": "state", "expected": "open", "value": "done" })];
    let made = on_a_thread(move || (ops.change)(sets)).await.unwrap_or_else(|e| panic!("refused: {}", e.words));
    let id = made["change_id"].as_str().unwrap().to_string();
    assert_eq!(made["ok"], json!(true));
    assert!(made["revision"].as_u64().unwrap() > before, "the revision comes with the id: {made}");
    let waiting = read(&service, None).await["waiting"].clone();
    assert_eq!((waiting[0]["change_id"].as_str(), waiting[0]["sets"][0]["value"].as_str()), (Some(id.as_str()), Some("done")));
    assert!((waiting[0]["made_at"].as_i64().unwrap() - now()).abs() <= 5, "made now: {waiting}");
    until("the change at the server", async || server.count("/v1/change") > 0).await;
    let sent = server.first("/v1/change").body;
    assert_eq!((sent["change_id"].as_str(), sent["via"].as_str(), sent["for"].as_str(), sent["workspace"].as_str()), (Some(id.as_str()), Some("page"), Some(ME), Some(WS)));
    let ops = service.ops(Workspaces::new());
    let bad = on_a_thread(move || [(ops.change)(vec![json!("x")]), (ops.change)(vec![json!({ "kind": "nothing", "id": TASK, "field": "f", "expected": null, "value": "v" })])]).await;
    for answer in bad {
        let Err(refused) = answer else { panic!("a bad change was queued") };
        assert_eq!(refused.code, SharedCode::BadChange, "{}", refused.words);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dismiss_of_an_unknown_change_answers_ok() {
    let server = fake(normal).await;
    let (_dir, service) = joined(&server).await;
    let ops = service.ops(Workspaces::new());
    let answer = on_a_thread(move || (ops.dismiss)("f".repeat(32))).await.unwrap_or_else(|e| panic!("refused: {}", e.words));
    assert_eq!(answer["ok"], json!(true));
    assert!(answer["revision"].as_u64().is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_daemons_end_stops_the_link_and_closes_admission() {
    let server = fake(normal).await;
    let (_dir, service) = joined(&server).await;
    until("a read held", async || server.count("/v1/read") >= 2).await;
    let registry = Arc::new(Registry::new());
    assert!(registry.register(service.clone()));
    let held = registry.clone();
    let retirement = on_a_thread(move || retire(&held, Duration::from_secs(1))).await;
    assert!(retirement.incomplete.is_empty(), "{retirement:?}");
    until("the held read closed", async || server.left.load(Ordering::SeqCst) >= 1).await;
    assert_eq!(service.join(&invitation(WS, &server.addr)).await, Err("the daemon is ending".to_string()));
}

/// A service started over a joined folder whose outbox does not parse, and the outbox's path.
async fn boot_damaged(server: &Fake) -> (tempfile::TempDir, Arc<SharedService>, PathBuf) {
    let (dir, service) = joined(server).await;
    drop(service);
    let outbox = dir.path().join("shared").join(WS).join("outbox.json");
    std::fs::write(&outbox, "not json").unwrap();
    let booted = SharedService::boot(dir.path().join("shared")).await;
    assert!(booted.line().starts_with("shared workspace: not running ("), "{}", booted.line());
    (dir, booted, outbox)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_opens_a_folder_that_was_put_right_while_the_daemon_ran() {
    let server = fake(normal).await;
    let (_dir, service, outbox) = boot_damaged(&server).await;
    let refused = service.join(&invitation(WS, &server.addr)).await.unwrap_err();
    assert!(refused.contains("outbox.json") && refused.contains("not running"), "{refused}");
    assert_eq!(server.count("/v1/join"), 1, "a refusal asks the server nothing");
    std::fs::remove_file(&outbox).unwrap();
    assert_eq!(service.join(&invitation(WS, &server.addr)).await, Ok((WS.to_string(), ME.to_string())));
    assert!(service.line().starts_with(&format!("shared workspace {WS}:")), "{}", service.line());
    until("the records", async || !read(&service, None).await["records"].as_array().unwrap().is_empty()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn while_a_joined_folder_is_not_running_the_page_verbs_say_why() {
    let server = fake(normal).await;
    let (_dir, service, _outbox) = boot_damaged(&server).await;
    let ops = service.ops(Workspaces::new());
    let answers = on_a_thread(move || [(ops.read)(None), (ops.change)(Vec::new()), (ops.dismiss)("x".into())]).await;
    for answer in answers {
        let Err(refused) = answer else { panic!("answered with nothing running") };
        assert_eq!(refused.code, SharedCode::NotJoined);
        assert!(refused.words.starts_with("the shared workspace on this computer is not running: ") && refused.words.contains("outbox.json"), "{}", refused.words);
        assert!(!refused.words.contains("join one with"), "{}", refused.words);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_beside_the_workspace_folder_does_not_stop_the_start() {
    let server = fake(normal).await;
    let (dir, service) = joined(&server).await;
    drop(service);
    let shared = dir.path().join("shared");
    for name in [".DS_Store", "notes.txt", "a", "0", "ffffffffffffffffffffffffffffffff"] {
        std::fs::write(shared.join(name), "x").unwrap();
    }
    std::fs::create_dir(shared.join("not-a-workspace")).unwrap();
    let restarted = SharedService::boot(shared).await;
    assert!(restarted.line().starts_with(&format!("shared workspace {WS}:")), "{}", restarted.line());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_joined_folder_whose_key_was_removed_is_not_running_names_the_key_and_makes_none() {
    let server = fake(normal).await;
    let (dir, service) = joined(&server).await;
    drop(service);
    let key = dir.path().join("shared").join(WS).join("key");
    std::fs::remove_file(&key).unwrap();
    let restarted = SharedService::boot(dir.path().join("shared")).await;
    assert!(restarted.line().starts_with("shared workspace: not running (") && restarted.line().contains(key.to_str().unwrap()), "{}", restarted.line());
    assert!(!key.exists(), "a start makes no key");
    let refused = restarted.join(&invitation(WS, &server.addr)).await.unwrap_err();
    assert!(refused.contains("key"), "{refused}");
    assert!(!key.exists(), "a join into a folder that is not running makes none either");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_again_starts_the_new_link_only_when_no_operation_holds_the_old_one() {
    let server = fake(normal).await;
    let (_dir, service) = joined(&server).await;
    until("a read held", async || server.count("/v1/read") >= 2).await;
    let ops = service.ops(Workspaces::new());
    let sets = vec![json!({ "kind": "task", "id": TASK, "field": "state", "expected": "open", "value": "done" })];
    on_a_thread(move || (ops.change)(sets)).await.unwrap_or_else(|e| panic!("refused: {}", e.words));
    until("the change in flight at the server", async || server.count("/v1/change") >= 1).await;
    let held = service.current().expect("running");
    let (again, text) = (service.clone(), invitation(WS, &server.addr));
    let rejoin = tokio::spawn(async move { again.join(&text).await });
    until("the second join at the server", async || server.count("/v1/join") >= 2).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!rejoin.is_finished(), "the join waits for the operation");
    assert_eq!((server.count("/v1/read"), server.count("/v1/change")), (2, 1), "no second link while the first is held");
    drop(held);
    assert_eq!(rejoin.await.unwrap(), Ok((WS.to_string(), ME.to_string())));
    until("the new link sends the change again", async || server.count("/v1/change") >= 2).await;
    assert!(!service.line().contains("stopped"), "{}", service.line());
}

/// Whether the reader has been told since it was last asked.
async fn told(reader: &mut Reader) -> bool {
    tokio::time::timeout(Duration::from_millis(200), reader.changed()).await.is_ok()
}

#[tokio::test]
async fn a_join_again_that_an_operation_outlasts_stops_the_workspace_and_a_reader_is_told_why_at_its_end() {
    let server = fake(normal).await;
    let (_dir, service) = joined(&server).await;
    until("a read held", async || server.count("/v1/read") >= 2).await;
    let held = service.current().expect("running");
    let mut reader = service.reader();
    let (again, text) = (service.clone(), invitation(WS, &server.addr));
    let rejoin = tokio::spawn(async move { again.join(&text).await });
    until("the old workspace taken out", async || service.current().is_none()).await;
    assert!(!told(&mut reader).await, "told before the join's outcome");
    // The bound of the wait for the operation passes at once on the test's clock.
    tokio::time::pause();
    let why = rejoin.await.unwrap().unwrap_err();
    assert!(why.contains("was still held"), "{why}");
    assert!(told(&mut reader).await, "the outcome was not told");
    let refused = service.projects(None, &Workspaces::new()).await.err().map(|r| r.words);
    assert!(refused.as_ref().is_some_and(|words| words.contains("is not running") && words.contains("was still held")), "{refused:?}");
    drop(held);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_answered_with_another_member_is_refused_and_the_workspace_keeps_running() {
    let joins = Arc::new(AtomicUsize::new(0));
    let counted = joins.clone();
    let server = fake(move |seen| match seen.path.as_str() {
        "/v1/join" => {
            let member = if counted.fetch_add(1, Ordering::SeqCst) == 0 { ME } else { OTHER_MEMBER };
            Some((200, json!({ "member": member, "key": seen.keyid })))
        }
        _ => normal(seen),
    })
    .await;
    let (dir, service) = joined(&server).await;
    let refused = service.join(&invitation(WS, &server.addr)).await.unwrap_err();
    assert!(refused.contains(OTHER_MEMBER) && refused.contains(ME), "{refused}");
    until("the records", async || !read(&service, None).await["records"].as_array().unwrap().is_empty()).await;
    assert_eq!(read(&service, None).await["me"]["member"], json!(ME));
    assert_eq!(read_membership(&dir.path().join("shared")).unwrap().unwrap().member, ME, "the file keeps the member");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_answered_after_the_daemons_end_began_says_it_is_joined_and_starts_next_time() {
    let server = fake(normal).await;
    server.hold_join.store(true, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("shared");
    let service = SharedService::new(root.clone());
    let (joining, text) = (service.clone(), invitation(WS, &server.addr));
    let join = tokio::spawn(async move { joining.join(&text).await });
    until("the join at the server", async || server.count("/v1/join") >= 1).await;
    service.close_admission();
    service.request_stop();
    server.hold_join.store(false, Ordering::SeqCst);
    let said = join.await.unwrap().unwrap_err();
    assert!(said.contains(WS) && said.contains("is joined") && said.contains("next start"), "{said}");
    let next = SharedService::boot(root).await;
    assert!(next.line().starts_with(&format!("shared workspace {WS}:")), "{}", next.line());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_answered_clock_is_corrected_once_and_then_joined() {
    let joins = Arc::new(AtomicUsize::new(0));
    let counted = joins.clone();
    let ahead = now() + 1000;
    let server = fake(move |seen| {
        if seen.path == "/v1/join" && counted.fetch_add(1, Ordering::SeqCst) == 0 {
            return Some((401, json!({ "refused": "clock", "words": "the request's time is off", "now": ahead })));
        }
        normal(seen)
    })
    .await;
    let (_dir, _service) = joined(&server).await;
    let sent: Vec<Seen> = lock(&server.seen).iter().filter(|s| s.path == "/v1/join").cloned().collect();
    assert_eq!(sent.len(), 2, "one correction, one more send");
    assert!((sent[1].created - sent[0].created - 1000).abs() <= 5, "{} then {}", sent[0].created, sent[1].created);
    assert_eq!(sent[0].keyid, sent[1].keyid);
}

pub(crate) const NODE_A: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf01";
const NODE_B: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf02";
const NODE_OLD: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf03";
const NODE_SOLO: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf04";
const NODE_SOLO_RETIRED: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf05";
const SHORT: Duration = Duration::from_millis(600);
const LONG: Duration = Duration::from_secs(10);

/// The first read's answer with `more` records added.
fn whole_with(more: Vec<Json>) -> Json {
    let mut first = whole();
    first["records"].as_array_mut().unwrap().extend(more);
    first
}

/// A server whose first read carries a record of its addresses: its own first, as a real server's record names itself,
/// then `after`. A request starts at the record's first address once the list changes, so an address nothing listens at
/// must never come first: a system that is slow to refuse a connection (Windows takes about 2 s) would outlast the wait.
async fn fake_naming_itself(after: &[&str]) -> Fake {
    let own = Arc::new(std::sync::OnceLock::<String>::new());
    let (cell, after) = (own.clone(), after.iter().map(|a| a.to_string()).collect::<Vec<_>>());
    let inner = recording(whole(), Arc::new(AtomicBool::new(true)), None);
    let server = fake(move |seen| {
        if seen.path == "/v1/read" && seen.body["since"].is_null() {
            let addresses: Vec<String> = cell.get().cloned().into_iter().chain(after.clone()).collect();
            let record = json!({ "kind": "server", "id": WS, "fields": { "addresses": addresses } });
            return Some((200, whole_with(vec![record])));
        }
        inner(seen)
    })
    .await;
    own.set(server.addr.clone()).unwrap();
    server
}

fn node(id: &str, kind: &str, name: &str, state: Option<&str>) -> Json {
    let mut fields = json!({ "type": kind, "name": name });
    if let Some(state) = state {
        fields["state"] = json!(state);
    }
    json!({ "kind": "node", "id": id, "fields": fields })
}

/// The records a list of changes made, one for each kind and id, as a read gives them.
fn made_by(changes: &[Json]) -> Vec<Json> {
    let mut records: Vec<(String, String, serde_json::Map<String, Json>)> = Vec::new();
    for set in changes.iter().flat_map(|c| c["sets"].as_array().unwrap()) {
        let (kind, id) = (set["kind"].as_str().unwrap(), set["id"].as_str().unwrap());
        let at = records.iter().position(|(k, i, _)| k == kind && i == id).unwrap_or_else(|| {
            records.push((kind.into(), id.into(), Default::default()));
            records.len() - 1
        });
        records[at].2.insert(set["field"].as_str().unwrap().into(), set["value"].clone());
    }
    records.into_iter().map(|(kind, id, fields)| json!({ "kind": kind, "id": id, "fields": fields })).collect()
}

/// A server that answers a first read with `first`, applies every change it is sent, and, once `shown` is set, answers the
/// held read with the records those changes made, each once (as the real server's held read is answered when a change is made).
/// With a `refusal` it answers every change with that instead.
fn recording(first: Json, shown: Arc<AtomicBool>, refusal: Option<(u16, Json)>) -> impl Fn(&Seen) -> Option<(u16, Json)> + Send + Sync + 'static {
    let changes = Arc::new(Mutex::new(Vec::<Json>::new()));
    move |seen| match seen.path.as_str() {
        "/v1/read" if seen.body["since"].is_null() => Some((200, first.clone())),
        "/v1/read" if shown.load(Ordering::SeqCst) => {
            // `s<k>` is the read that has seen the first k - 1 changes.
            let seen_so_far = seen.body["since"].as_str().and_then(|s| s.strip_prefix('s')?.parse::<usize>().ok())? - 1;
            let held = lock(&changes);
            (held.len() > seen_so_far).then(|| (200, json!({ "since": format!("s{}", held.len() + 1), "records": made_by(&held[seen_so_far..]) })))
        }
        "/v1/change" => match &refusal {
            Some(refusal) => Some(refusal.clone()),
            None => {
                let mut held = lock(&changes);
                if !held.contains(&seen.body) {
                    held.push(seen.body.clone());
                }
                let sets = vec![json!({ "result": "applied" }); seen.body["sets"].as_array().unwrap().len()];
                Some((200, json!({ "change_id": seen.body["change_id"], "position": 7, "sets": sets })))
            }
        },
        _ => normal(seen),
    }
}

/// The service joined to `server`, once its first read is in the copy.
async fn ready(server: &Fake) -> (tempfile::TempDir, Arc<SharedService>) {
    let (dir, service) = joined(server).await;
    until("the first read", async || !read(&service, None).await["records"].as_array().unwrap().is_empty()).await;
    (dir, service)
}

fn sent_set(change: &Json, field: &str) -> Json {
    change["sets"].as_array().unwrap().iter().find(|s| s["field"] == field).unwrap_or_else(|| panic!("no set of {field}"))["value"].clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_node_is_made_with_its_two_sets_and_its_id_is_given_once_the_copy_holds_it() {
    let server = fake(recording(whole(), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let id = service.node("project", "Drift study", LONG).await.unwrap();
    assert!(is_id(&id), "{id}");
    let change = server.first("/v1/change").body;
    let sets = change["sets"].as_array().unwrap();
    assert_eq!(sets.len(), 2);
    for (set, field, value) in [(&sets[0], "type", "project"), (&sets[1], "name", "Drift study")] {
        assert_eq!((set["kind"].as_str(), set["id"].as_str(), set["field"].as_str(), set["expected"].clone(), set["value"].as_str()), (Some("node"), Some(id.as_str()), Some(field), Json::Null, Some(value)));
    }
    assert_eq!((change["via"].as_str(), change["for"].as_str()), (Some("command line"), Some(ME)));
    let held = read(&service, None).await["records"].as_array().unwrap().iter().any(|r| r["id"] == json!(id) && r["fields"]["name"] == json!("Drift study"));
    assert!(held, "the id is given when the copy holds the node");
    for (kind, name) in [("project", "  "), ("", "Name")] {
        assert!(service.node(kind, name, LONG).await.unwrap_err().contains("visible character"));
    }
    assert_eq!(server.count("/v1/change"), 1, "a blank type or name sends nothing");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invitations_string_decodes_to_the_workspace_the_pin_and_the_links_addresses_in_order() {
    let server = fake_naming_itself(&["127.0.0.1:9", "not an address/x"]).await;
    let (_dir, service) = ready(&server).await;
    until("the record's address in the link's list", async || service.current().unwrap().link.addresses().len() == 2).await;
    let string = service.invite(NODE_A, "change", "Ben", 7, LONG).await.unwrap();
    let invitation = Invitation::decode(&string).unwrap();
    let pin = Pin::of_certificate(CertificateDer::from_pem_slice(PEM.as_bytes()).unwrap().as_ref());
    assert_eq!((invitation.workspace.as_str(), invitation.certificate), (WS, pin));
    assert_eq!(invitation.addresses, vec![server.addr.clone(), "127.0.0.1:9".to_string()], "the record's usable addresses in its order, the invitation's own once");
    let change = server.first("/v1/change").body;
    assert_eq!(change["sets"].as_array().unwrap().len(), 5);
    let (node, level, name) = (sent_set(&change, "node"), sent_set(&change, "level"), sent_set(&change, "name"));
    assert_eq!((node, level, name), (json!(NODE_A), json!("change"), json!("Ben")));
    assert_eq!(sent_set(&change, "code_hash"), json!(sot_shared::code_hash(&invitation.code)));
    assert!((sent_set(&change, "expires").as_i64().unwrap() - (now() + 7 * 86_400)).abs() <= 5);
    assert!(!change.to_string().contains(&invitation.code), "the server is sent the code's hash only");
    assert_eq!((change["via"].as_str(), change["for"].as_str()), (Some("command line"), Some(ME)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_string_is_not_given_before_the_copy_holds_the_record() {
    let shown = Arc::new(AtomicBool::new(false));
    let server = fake(recording(whole(), shown.clone(), None)).await;
    let (_dir, service) = ready(&server).await;
    let asking = service.clone();
    let invite = tokio::spawn(async move { asking.invite(NODE_A, "see", "Ben", 7, LONG).await });
    until("the change at the server", async || server.count("/v1/change") >= 1).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!invite.is_finished(), "the server applied the change, and no read has shown the record");
    shown.store(true, Ordering::SeqCst);
    let string = invite.await.unwrap().unwrap();
    assert!(Invitation::decode(&string).is_ok(), "{string}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_invitation_shows_the_servers_words_and_no_string() {
    let refusal = (403, json!({ "refused": "not_allowed", "words": "you may not invite anyone to that node" }));
    let server = fake(recording(whole(), Arc::new(AtomicBool::new(true)), Some(refusal))).await;
    let (_dir, service) = ready(&server).await;
    let said = service.invite(NODE_A, "see", "Ben", 7, LONG).await.unwrap_err();
    assert!(said.contains("you may not invite anyone to that node") && !said.contains("sw1_"), "{said}");
    let again = service.node("project", "Drift study", LONG).await.unwrap_err();
    assert!(again.contains("you may not invite anyone to that node"), "a refused node says so and gives no id: {again}");
    assert_eq!(read(&service, None).await["refused"].as_array().unwrap().len(), 2, "the page shows both refusals until they are dismissed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn when_the_bound_passes_first_the_words_say_nobody_can_use_the_invitation() {
    let server = fake(recording(whole(), Arc::new(AtomicBool::new(false)), None)).await;
    let (_dir, service) = ready(&server).await;
    let said = service.invite(NODE_A, "see", "Ben", 7, SHORT).await.unwrap_err();
    for part in ["may still be made", "nobody can use it", "make another"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("sw1_"), "{said}");
    let said = service.node("project", "Drift study", SHORT).await.unwrap_err();
    for part in ["may still be made", "with the id ", "before making it again"] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_name_is_one_active_node_and_a_name_held_by_two_is_refused_with_both_ids() {
    let nodes = vec![
        node(NODE_A, "project", "Drift", None),
        node(NODE_B, "paper", "Drift", Some("active")),
        node(NODE_OLD, "project", "Old", Some("retired")),
        node(NODE_SOLO, "instrument", "Solo", None),
        node(NODE_SOLO_RETIRED, "instrument", "Solo", Some("retired")),
    ];
    let server = fake(recording(whole_with(nodes), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let said = service.invite("Drift", "see", "Ben", 7, LONG).await.unwrap_err();
    for part in [NODE_A, NODE_B, "(project)", "(paper)"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let said = service.invite("Old", "see", "Ben", 7, LONG).await.unwrap_err();
    assert!(said.contains("no active node named"), "{said}");
    assert_eq!(server.count("/v1/change"), 0, "a name that is not one node sends nothing");
    service.invite("Solo", "see", "Ben", 7, LONG).await.unwrap();
    service.invite(NODE_OLD, "see", "Ben", 7, LONG).await.unwrap();
    let sent: Vec<Json> = lock(&server.seen).iter().filter(|s| s.path == "/v1/change").map(|s| sent_set(&s.body, "node")).collect();
    assert_eq!(sent, vec![json!(NODE_SOLO), json!(NODE_OLD)], "a name resolves to its one active node, and an id is used as given");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn before_a_join_or_while_not_running_node_and_invite_answer_with_the_page_verbs_words() {
    let check = |service: Arc<SharedService>, contains: &'static str| async move {
        let ops = service.ops(Workspaces::new());
        let want = on_a_thread(move || (ops.read)(None)).await.unwrap_err().words;
        assert!(want.contains(contains), "{want}");
        assert_eq!(service.node("project", "Drift", SHORT).await, Err(want.clone()));
        assert_eq!(service.invite(NODE_A, "see", "Ben", 7, SHORT).await, Err(want.clone()));
        let said = invite_op(1, json!({ "node": NODE_A, "level": "see", "name": "Ben" }), &service).await.unwrap();
        assert_eq!(said[0].0.payload["error"], json!(want));
    };
    check(SharedService::new(tempfile::tempdir().unwrap().path().join("shared")), "sotd shared join").await;
    let server = fake(normal).await;
    let (_dir, damaged, _outbox) = boot_damaged(&server).await;
    check(damaged, "outbox.json").await;
}

/// The capture of one run, every thread of its runtime logging into it at every level (as chat's setup tests do).
struct Sink(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        lock(&self.0).extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn files_under(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        match entry.file_type().unwrap().is_dir() {
            true => files_under(&entry.path(), found),
            false => found.push(entry.path()),
        }
    }
}

#[test]
fn the_invitations_code_is_in_no_log_line_and_no_file_with_trace_logging_on() {
    let out = Arc::new(Mutex::new(Vec::new()));
    let sink = out.clone();
    let subscriber = tracing_subscriber::fmt().with_writer(move || Sink(sink.clone())).with_ansi(false).without_time().with_max_level(tracing::level_filters::LevelFilter::TRACE).finish();
    let _here = sot_platform::test_log::install(subscriber);
    let every = tracing::dispatcher::get_default(|d| d.clone());
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().on_thread_start(move || std::mem::forget(tracing::dispatcher::set_default(&every))).build().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("shared");
    let (string, code) = runtime.block_on(async {
        let server = fake(recording(whole(), Arc::new(AtomicBool::new(true)), None)).await;
        let service = SharedService::new(root.clone());
        assert_eq!(service.join(&invitation(WS, &server.addr)).await, Ok((WS.to_string(), ME.to_string())));
        until("the first read", async || !read(&service, None).await["records"].as_array().unwrap().is_empty()).await;
        // The ops as the daemon's dispatch calls them: days left out is 7, and one past 30 or not a number is refused.
        for days in [json!(31), json!("x")] {
            let said = invite_op(1, json!({ "node": NODE_A, "level": "see", "name": "Ben", "days": days }), &service).await.unwrap();
            assert!(said[0].0.payload["error"].is_string() && said[0].0.payload.get("invitation").is_none(), "{days}: {:?}", said[0].0.payload);
        }
        assert_eq!(server.count("/v1/change"), 0);
        let said = invite_op(2, json!({ "node": NODE_A, "level": "see", "name": "Ben" }), &service).await.unwrap();
        let string = said[0].0.payload["invitation"].as_str().expect("an invitation").to_string();
        let change = server.first("/v1/change").body;
        assert!((sent_set(&change, "expires").as_i64().unwrap() - (now() + 7 * 86_400)).abs() <= 5);
        until("the copy written with the invitation's record", async || std::fs::read_to_string(root.join(WS).join("cache.json")).is_ok_and(|t| t.contains("code_hash"))).await;
        let code = Invitation::decode(&string).unwrap().code;
        (string, code)
    });
    runtime.shutdown_timeout(Duration::from_secs(5));
    let log = String::from_utf8_lossy(&lock(&out)).into_owned();
    assert!(log.contains("shared workspace: started"), "the capture saw the service: {log}");
    for secret in [&code, &string] {
        assert!(!log.contains(secret.as_str()), "a log line holds the invitation's code or string");
    }
    let mut files = Vec::new();
    files_under(&root, &mut files);
    assert!(files.len() >= 4, "{files:?}");
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        for secret in [&code, &string] {
            assert!(!bytes.windows(secret.len()).any(|w| w == secret.as_bytes()), "{} holds the invitation's code or string", file.display());
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_queue_that_outlasts_its_bound_says_the_node_may_still_be_made() {
    let server = fake(recording(whole(), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let held = service.current().unwrap().link.store().clone().lock_owned().await;
    let said = service.node("project", "Drift study", LONG).await.unwrap_err();
    drop(held);
    for part in ["may still be made", "with the id ", "the link is connected"] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_the_link_stopped_a_command_is_refused_with_the_links_words_and_nothing_is_queued() {
    let revoked = (401, json!({ "refused": "revoked", "words": "this key was revoked" }));
    let server = fake(move |seen| if seen.path == "/v1/read" { Some(revoked.clone()) } else { normal(seen) }).await;
    let (_dir, service) = joined(&server).await;
    until("the link stopped", async || service.line().contains("stopped")).await;
    for said in [service.node("project", "Drift study", LONG).await, service.invite(NODE_A, "see", "Ben", 7, LONG).await] {
        let said = said.unwrap_err();
        assert!(said.contains("stopped") && said.contains("revoked"), "{said}");
    }
    assert_eq!(server.count("/v1/change"), 0);
    assert!(read(&service, None).await["waiting"].as_array().unwrap().is_empty(), "nothing was queued");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn while_the_server_does_not_answer_the_words_say_the_change_may_still_be_made_and_how_to_go_on() {
    let busy = (503, json!({ "refused": "unavailable", "words": "the server is busy" }));
    let server = fake(recording(whole(), Arc::new(AtomicBool::new(true)), Some(busy))).await;
    let (_dir, service) = ready(&server).await;
    let said = service.invite(NODE_A, "see", "Ben", 7, SHORT).await.unwrap_err();
    for part in ["may still be made", "the link is connecting (", "the server is busy", "nobody can use it", "when `sotd status` says connected"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let said = service.node("project", "Drift study", SHORT).await.unwrap_err();
    for part in ["may still be made", "the link is connecting (", "the server is busy", "with the id "] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_again_is_not_kept_waiting_by_an_invitation_that_waits() {
    let shown = Arc::new(AtomicBool::new(false));
    let server = fake(recording(whole(), shown.clone(), None)).await;
    let (_dir, service) = ready(&server).await;
    let asking = service.clone();
    let invite = tokio::spawn(async move { asking.invite(NODE_A, "see", "Ben", 7, LONG).await });
    until("the change at the server", async || server.count("/v1/change") >= 1).await;
    let again = tokio::time::timeout(Duration::from_secs(5), service.join(&invitation(WS, &server.addr))).await.expect("the join is not kept waiting for the invitation");
    assert_eq!(again, Ok((WS.to_string(), ME.to_string())));
    assert!(!invite.is_finished(), "the invitation still waits for the record");
    shown.store(true, Ordering::SeqCst);
    let string = invite.await.unwrap().unwrap();
    assert!(Invitation::decode(&string).is_ok(), "the new link brought the record: {string}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invitation_takes_the_first_32_addresses_of_the_links_list() {
    let dead: Vec<String> = (1..32).map(|n| format!("127.0.0.1:{}", 1000 + n)).collect();
    let server = fake_naming_itself(&dead.iter().map(String::as_str).collect::<Vec<_>>()).await;
    // The invitation's own second address is the 33rd of the list once the record's 32 come before it.
    let dir = tempfile::tempdir().unwrap();
    let service = SharedService::new(dir.path().join("shared"));
    assert!(service.join(&invitation_of(WS, &[&server.addr, "127.0.0.1:2000"])).await.is_ok());
    until("the first read", async || !read(&service, None).await["records"].as_array().unwrap().is_empty()).await;
    until("the record's addresses in the link's list", async || service.current().unwrap().link.addresses().len() == 33).await;
    let string = service.invite(NODE_A, "see", "Ben", 7, LONG).await.unwrap();
    let record: Vec<String> = std::iter::once(server.addr.clone()).chain(dead).collect();
    assert_eq!(Invitation::decode(&string).unwrap().addresses, record, "the record's 32, and not the invitation's own second address");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn control_characters_in_a_records_words_do_not_reach_the_terminal() {
    let nodes = vec![node(NODE_A, "pro\u{1b}[31mject", "Drift", None), node(NODE_B, "paper", "Drift", None)];
    let server = fake(recording(whole_with(nodes), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let said = invite_op(1, json!({ "node": "Drift", "level": "see", "name": "Ben" }), &service).await.unwrap();
    let error = said[0].0.payload["error"].as_str().expect("a refusal");
    assert!(error.contains("pro [31mject") && !error.chars().any(char::is_control), "{error:?}");
}

// ---- a session's read and change ----

const GOAL: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef01";
const TASK_A: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef02";
const TASK_B: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef03";
const NOTE: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef04";
const POINTER: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef05";

fn record(kind: &str, id: &str, fields: Json) -> Json {
    json!({ "kind": kind, "id": id, "fields": fields })
}

/// Two projects, a retired one, and the goal, task, note and pointer of the first, with a task of the second.
fn projects() -> Vec<Json> {
    vec![
        node(NODE_A, "project", "Drift", None),
        node(NODE_B, "project", "Other", None),
        node(NODE_OLD, "project", "Old", Some("retired")),
        record("goal", GOAL, json!({ "node": NODE_A, "title": "Resolve the drift", "state": "open" })),
        record("task", TASK_A, json!({ "node": NODE_A, "title": "Fit the drift data", "state": "open", "goal": GOAL })),
        record("task", TASK_B, json!({ "node": NODE_B, "title": "Not the first project's", "state": "open" })),
        record("note", NOTE, json!({ "node": NODE_A, "on": TASK_A, "text": "thanks" })),
        record("pointer", POINTER, json!({ "node": NODE_A, "type": "repository", "address": "forge.example/acme/widget" })),
    ]
}

fn ids(answer: &Json) -> Vec<String> {
    answer["records"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_lists_the_active_nodes_and_reads_one_project_with_what_names_it() {
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let all = service.row_read(Which::All).await.unwrap();
    assert_eq!(all["ok"], json!(true));
    assert_eq!(all["settable"], sot_shared::settable(None), "a session's read says what the check takes, as the page's does");
    assert_eq!(ids(&all), vec![NODE_A, NODE_B], "the retired node is left out, and so is every record that is no node");
    assert_eq!((all["workspace"].as_str(), all["me"]["member"].as_str(), all["me"]["name"].as_str()), (Some(WS), Some(ME), Some("Ann")));
    until("connected", async || service.row_read(Which::All).await.unwrap()["connected"] == json!(true)).await;
    // By name and by id: the node, then its goal, task, note and pointer, and nothing that names another node.
    for project in ["Drift", NODE_A] {
        let one = service.row_read(Which::Named(project)).await.unwrap();
        assert_eq!(ids(&one), vec![NODE_A, GOAL, TASK_A, NOTE, POINTER], "{project}");
        assert_eq!(one["records"][2]["fields"]["goal"], json!(GOAL));
        assert_eq!(one["names"][ME], json!("Ann"));
        for part in ["waiting", "conflicts", "refused"] {
            assert_eq!(one[part], json!([]), "{part}");
        }
    }
    let other = service.row_read(Which::Named("Other")).await.unwrap();
    assert_eq!(ids(&other), vec![NODE_B, TASK_B]);
    // A name no active node has, a retired one's included, and an id the copy does not hold, are refused with words.
    for (project, part) in [("Nothing", "no active node named"), ("Old", "no active node named"), (TASK, "is in this computer's copy")] {
        let said = service.row_read(Which::Named(project)).await.unwrap_err();
        assert!(said.contains(part) && said.contains("sot-fe shared read"), "{project}: {said}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_change_is_made_via_the_session_for_the_person_and_reports_what_the_server_applied() {
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let goal = "f1f2f3f4f5f6f7f8f9fafbfcfdfeff01";
    let sets: Vec<Set> = [("node", json!(NODE_A)), ("title", json!("Ship it")), ("state", json!("open"))]
        .into_iter()
        .map(|(field, value)| serde_json::from_value(json!({ "kind": "goal", "id": goal, "field": field, "expected": null, "value": value })).unwrap())
        .collect();
    let made = service.row_change("alpha", sets, LONG).await.unwrap();
    assert_eq!((made["ok"].clone(), made["sets"].as_u64(), made["applied"].as_u64(), made["conflicts"].clone()), (json!(true), Some(3), Some(3), json!([])));
    let sent = server.first("/v1/change").body;
    assert_eq!((sent["via"].as_str(), sent["for"].as_str(), sent["change_id"].as_str()), (Some("session alpha"), Some(ME), made["change_id"].as_str()));
    assert_eq!(sent["sets"].as_array().unwrap().len(), 3);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_set_the_server_held_back_is_a_conflict_and_the_others_are_applied() {
    let inner = recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), None);
    let server = fake(move |seen| match seen.path.as_str() {
        "/v1/change" => {
            let sets = [json!({ "result": "conflict", "stored": "done" }), json!({ "result": "applied" })];
            Some((200, json!({ "change_id": seen.body["change_id"], "position": 7, "sets": sets })))
        }
        _ => inner(seen),
    })
    .await;
    let (_dir, service) = ready(&server).await;
    let sets: Vec<Set> = [("state", json!("open"), json!("done")), ("title", json!("Fit the drift data"), json!("Fit it"))]
        .into_iter()
        .map(|(field, expected, value)| serde_json::from_value(json!({ "kind": "task", "id": TASK_A, "field": field, "expected": expected, "value": value })).unwrap())
        .collect();
    let made = service.row_change("alpha", sets, LONG).await.unwrap();
    assert_eq!((made["sets"].as_u64(), made["applied"].as_u64()), (Some(2), Some(1)));
    let conflict = &made["conflicts"][0];
    assert_eq!((conflict["field"].as_str(), conflict["mine"].as_str(), conflict["stored"].as_str()), (Some("state"), Some("done"), Some("done")));
    assert_eq!(made["conflicts"].as_array().unwrap().len(), 1);
}

fn goal_sets(goal: &str) -> Vec<Set> {
    [("node", json!(NODE_A)), ("title", json!("Ship it"))]
        .into_iter()
        .map(|(field, value)| serde_json::from_value(json!({ "kind": "goal", "id": goal, "field": field, "expected": null, "value": value })).unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_the_server_refuses_gives_its_words_and_a_server_that_does_not_know_goals_says_it_is_older() {
    // Not allowed: the server's own sentence, no code.
    let refusal = (403, json!({ "refused": "not_allowed", "words": "you may not change that node" }));
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), Some(refusal))).await;
    let (_dir, service) = ready(&server).await;
    let said = service.row_change("alpha", goal_sets(GOAL), LONG).await.unwrap_err();
    assert!(said.contains("you may not change that node") && !said.contains("older"), "{said}");
    // A server of revision 7: `bad_request` for a goal, for a task's `done_when` and for the state `ready`.
    let old = (400, json!({ "refused": "bad_request", "words": "the kind goal is not known" }));
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), Some(old.clone()))).await;
    let (_dir, service) = ready(&server).await;
    let task = |field: &str, value: Json| vec![serde_json::from_value::<Set>(json!({ "kind": "task", "id": TASK_A, "field": field, "expected": null, "value": value })).unwrap()];
    for sets in [goal_sets(GOAL), task("done_when", json!("it fits")), task("state", json!("ready"))] {
        let said = service.row_change("alpha", sets, LONG).await.unwrap_err();
        for part in ["may be older than revision 8", "update it", "the kind goal is not known"] {
            assert!(said.contains(part), "{part}: {said}");
        }
        assert!(!said.contains("bad_request"), "never a bare code: {said}");
    }
    // The same code for a change revision 7 knows is the server's own words: it is not what makes the server old.
    let said = service.row_change("alpha", task("title", json!("x")), LONG).await.unwrap_err();
    assert!(said.contains("the kind goal is not known") && !said.contains("older"), "{said}");
    // The refused change is in a later read, in the same words, with its code.
    let shown = service.row_read(Which::Named("Drift")).await.unwrap();
    let refused = shown["refused"].as_array().unwrap();
    assert_eq!(refused.len(), 4);
    assert!(refused[0]["words"].as_str().unwrap().contains("may be older than revision 8") && refused[0]["code"] == json!("bad_request"), "{}", refused[0]);
    assert!(!refused[3]["words"].as_str().unwrap().contains("older"), "{}", refused[3]);
}

const LINK_A: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef0a";
const LINK_PART: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef0b";

fn link_sets(link: &str) -> Vec<Set> {
    [("node", json!(NODE_A)), ("to", json!(NODE_B)), ("type", json!("depends_on"))]
        .into_iter()
        .map(|(field, value)| serde_json::from_value(json!({ "kind": "link", "id": link, "field": field, "expected": null, "value": value })).unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_reads_a_projects_links_and_the_page_read_holds_them_too() {
    let mut records = projects();
    records.push(record("link", LINK_A, json!({ "node": NODE_A, "to": NODE_B, "type": "depends_on" })));
    records.push(record("link", LINK_PART, json!({ "node": NODE_B, "to": NODE_A, "type": "part_of" })));
    let server = fake(recording(whole_with(records), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let one = service.row_read(Which::Named("Drift")).await.unwrap();
    assert_eq!(ids(&one), vec![NODE_A, GOAL, TASK_A, NOTE, POINTER, LINK_A, LINK_PART], "a link that starts at the project and one that ends at it");
    assert_eq!(one["records"][5]["fields"]["type"], json!("depends_on"));
    let page = read(&service, None).await;
    assert!(ids(&page).contains(&LINK_A.to_string()) && ids(&page).contains(&LINK_PART.to_string()), "{page}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_that_does_not_know_links_is_told_as_older_than_the_change() {
    let old = (400, json!({ "refused": "bad_request", "words": "the kind link is not known" }));
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), Some(old))).await;
    let (_dir, service) = ready(&server).await;
    let said = service.row_change("alpha", link_sets(LINK_A), LONG).await.unwrap_err();
    for part in ["may be older than revision 9", "the link record", "update it", "the kind link is not known"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("bad_request"), "never a bare code: {said}");
    // A change that names what revisions 8 and 9 added is told as the newer.
    let mut both = link_sets(LINK_A);
    both.extend(goal_sets(GOAL));
    let said = service.row_change("alpha", both, LONG).await.unwrap_err();
    assert!(said.contains("revision 9") && !said.contains("revision 8"), "{said}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_not_answered_in_time_is_queued_and_the_words_say_not_to_send_it_again() {
    let server = fake(normal).await;
    let (_dir, service) = ready(&server).await;
    let said = service.row_change("alpha", goal_sets(GOAL), SHORT).await.unwrap_err();
    for part in ["queued", "do not send it again", "the link is"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let waiting = service.row_read(Which::All).await.unwrap()["waiting"].clone();
    assert_eq!(waiting.as_array().unwrap().len(), 1, "the change is still queued");
}

/// A daemon's rows with one session of this handle.
fn session(handle: &str) -> (tempfile::TempDir, Workspaces, String) {
    let dir = tempfile::tempdir().unwrap();
    let rows = Workspaces::new();
    let row = crate::rows::Workspace::from_label("row", dir.path().to_path_buf(), false, "none".into(), handle.into(), String::new());
    let id = rows.insert(row).workspace_id.clone();
    (dir, rows, id)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_a_row_with_a_handle_reads_or_changes_and_its_via_is_the_daemons_whatever_handle_the_request_names() {
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let (_folder, rows, row) = session("alpha");
    let sets = json!([{ "kind": "goal", "id": GOAL, "field": "title", "expected": null, "value": "x" }]);
    // Not a row of this daemon, a row with no handle, and no `by` at all: refused, nothing sent.
    let (_bare_folder, bare_rows, bare) = session("");
    let refused = [
        (json!({ "by": { "row": "ws-nothing-0" } }), &rows),
        (json!({ "by": { "row": bare } }), &bare_rows),
        (json!({}), &rows),
    ];
    for (by, rows) in refused {
        let mut change = by.clone();
        change["sets"] = sets.clone();
        for answer in [row_read_op(1, by, &service, rows).await.unwrap(), row_change_op(1, change, &service, rows).await.unwrap()] {
            let error = answer[0].0.payload["error"].as_str().expect("a refusal");
            assert!(error.contains("only a session of this computer's daemon"), "{error}");
        }
    }
    assert_eq!(server.count("/v1/change"), 0);
    // The row reads, and a change it makes carries `via` from the row's handle whatever the payload says of it, a handle
    // it names included: a session's folder is any folder, and a handle named from one is known only at the row's root.
    let by = json!({ "row": row, "name": "beta" });
    let read = row_read_op(1, json!({ "by": by, "project": "Drift" }), &service, &rows).await.unwrap();
    assert_eq!((read[0].0.payload["ok"].clone(), ids(&read[0].0.payload)), (json!(true), [NODE_A, GOAL, TASK_A, NOTE, POINTER].map(String::from).to_vec()));
    let made = row_change_op(1, json!({ "by": by, "sets": sets, "via": "someone else", "for": OTHER_MEMBER }), &service, &rows).await.unwrap();
    assert_eq!(made[0].0.payload["ok"], json!(true), "{}", made[0].0.payload);
    let sent = server.first("/v1/change").body;
    assert_eq!((sent["via"].as_str(), sent["for"].as_str()), (Some("session alpha"), Some(ME)));
    // The shapes: a project that is not text, sets that are not a list or not sets.
    for (payload, part) in [
        (json!({ "by": by, "project": 3 }), "takes a `project` as text"),
        (json!({ "by": by, "sets": "x" }), "takes `sets`, a list"),
        (json!({ "by": by, "sets": ["x"] }), "set 1 is not an object"),
    ] {
        let op = if payload.get("project").is_some() { row_read_op(1, payload, &service, &rows).await } else { row_change_op(1, payload, &service, &rows).await };
        let error = op.unwrap()[0].0.payload["error"].as_str().expect("a refusal").to_string();
        assert!(error.contains(part), "{part}: {error}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn before_a_join_the_session_ops_answer_with_the_page_verbs_words() {
    let service = SharedService::new(tempfile::tempdir().unwrap().path().join("shared"));
    let (_folder, rows, row) = session("alpha");
    let by = json!({ "row": row });
    let read = row_read_op(1, json!({ "by": by }), &service, &rows).await.unwrap();
    let change = row_change_op(1, json!({ "by": by, "sets": [] }), &service, &rows).await.unwrap();
    for answer in [&read, &change] {
        assert!(answer[0].0.payload["error"].as_str().unwrap().contains("sotd shared join"), "{}", answer[0].0.payload);
    }
}

#[test]
fn a_sessions_read_and_change_print_and_log_no_key_and_no_invitation_with_trace_logging_on() {
    let out = Arc::new(Mutex::new(Vec::new()));
    let sink = out.clone();
    let subscriber = tracing_subscriber::fmt().with_writer(move || Sink(sink.clone())).with_ansi(false).without_time().with_max_level(tracing::level_filters::LevelFilter::TRACE).finish();
    let _here = sot_platform::test_log::install(subscriber);
    let every = tracing::dispatcher::get_default(|d| d.clone());
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().on_thread_start(move || std::mem::forget(tracing::dispatcher::set_default(&every))).build().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("shared");
    let (_folder, rows, row) = session("alpha");
    let (string, code, replies) = runtime.block_on(async {
        let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), None)).await;
        let service = SharedService::new(root.clone());
        assert_eq!(service.join(&invitation(WS, &server.addr)).await, Ok((WS.to_string(), ME.to_string())));
        until("the first read", async || !read(&service, None).await["records"].as_array().unwrap().is_empty()).await;
        let said = invite_op(1, json!({ "node": NODE_A, "level": "see", "name": "Ben" }), &service).await.unwrap();
        let string = said[0].0.payload["invitation"].as_str().expect("an invitation").to_string();
        let code = Invitation::decode(&string).unwrap().code;
        let by = json!({ "row": row });
        let sets = json!([{ "kind": "goal", "id": GOAL, "field": "title", "expected": null, "value": "x" }]);
        let mut replies = String::new();
        for answer in [
            row_read_op(2, json!({ "by": by }), &service, &rows).await.unwrap(),
            row_read_op(3, json!({ "by": by, "project": "Drift" }), &service, &rows).await.unwrap(),
            row_change_op(4, json!({ "by": by, "sets": sets }), &service, &rows).await.unwrap(),
        ] {
            assert!(answer[0].0.payload["error"].is_null(), "{}", answer[0].0.payload);
            replies.push_str(&answer[0].0.payload.to_string());
        }
        (string, code, replies)
    });
    runtime.shutdown_timeout(Duration::from_secs(5));
    let log = String::from_utf8_lossy(&lock(&out)).into_owned();
    let key = std::fs::read(root.join(WS).join("key")).unwrap();
    assert!(key.len() >= 16 && log.contains("shared workspace: started") && replies.contains("Resolve the drift"), "the capture saw the service and the replies are the reads'");
    let held = |text: &str, secret: &[u8]| text.as_bytes().windows(secret.len()).any(|w| w == secret);
    for secret in [code.as_bytes(), string.as_bytes(), key.as_slice()] {
        assert!(!held(&log, secret) && !held(&replies, secret), "a reply or a log line holds the key or the invitation");
    }
}

const POINTER_B: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef06";
const POINTER_C: &str = "e1e2e3e4e5e6e7e8e9eaebecedeeef07";

fn here(folder: &str, path: &str, remotes: &[&str]) -> Json {
    json!({ "folder": folder, "path": path, "remotes": remotes })
}

async fn read_here(service: &SharedService, rows: &Workspaces, row: &str, here: Json) -> Result<Json, String> {
    let by = json!({ "row": row });
    let said = row_read_op(1, json!({ "by": by, "here": here }), service, rows).await.unwrap();
    let payload = said[0].0.payload.clone();
    match payload["error"].as_str() {
        Some(words) => Err(words.to_string()),
        None => Ok(payload),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_in_a_folder_a_project_points_at_finds_it_with_here_and_a_tie_or_none_is_told() {
    let mut records = projects();
    records.push(record("pointer", POINTER_B, json!({ "node": NODE_B, "type": "folder", "address": "/work/other" })));
    let server = fake(recording(whole_with(records), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let (_folder, rows, row) = session("alpha");
    let ssh = "git@Forge.Example:acme/widget.git";
    // A checkout of the pointed-at repository, anywhere, in a folder of it; and a folder a folder pointer names.
    for (place, node) in [(here("/home/p/tool", "", &[ssh]), NODE_A), (here("/home/p/tool/src", "src", &[ssh, "https://example.org/mirror"]), NODE_A), (here("/work/other/deep/er", "", &[]), NODE_B), (here("/work/other/run~2", "", &[]), NODE_B)] {
        let found = read_here(&service, &rows, &row, place.clone()).await.unwrap_or_else(|e| panic!("{place}: {e}"));
        assert_eq!(found["records"][0]["id"], json!(node), "{place}");
    }
    // The first record is the node, then what names it: the same answer as a read by name.
    let by_name = service.row_read(Which::Named("Drift")).await.unwrap();
    assert_eq!(ids(&read_here(&service, &rows, &row, here("/home/p/tool", "", &[ssh])).await.unwrap()), ids(&by_name));
    // No pointer holds it: words that say what was looked for and how to go on.
    let said = read_here(&service, &rows, &row, here("/home/p/else", "", &["https://forge.example/acme/other"])).await.unwrap_err();
    assert!(said.contains("no project in the shared workspace points at this folder (/home/p/else)") && said.contains("sot-fe shared read"), "{said}");
    // Two nodes naming equally specific folders: both ids and names, no choice made.
    let mut more = projects();
    more.push(record("pointer", POINTER_C, json!({ "node": NODE_B, "type": "folder", "address": "/home/p/tool" })));
    let server = fake(recording(whole_with(more), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let said = read_here(&service, &rows, &row, here("/home/p/tool", "", &[ssh])).await.unwrap_err();
    assert!(said.contains("2 projects point at this folder equally closely") && said.contains(&format!("{NODE_A} (Drift)")) && said.contains(&format!("{NODE_B} (Other)")), "{said}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_here_that_is_not_one_and_a_here_with_a_project_are_refused() {
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let (_folder, rows, row) = session("alpha");
    let by = json!({ "row": row });
    let long = "a".repeat(5000);
    let many: Vec<String> = (0..33).map(|n| format!("https://h/{n}")).collect();
    for (bad, part) in [
        (here("relative", "", &[]), "not an absolute folder"),
        (here("/a/../b", "", &[]), "not an absolute folder"),
        (here("/a", "/abs", &[]), "not a path in a checkout"),
        (here("/a", "x/../y", &[]), "not a path in a checkout"),
        (json!({ "folder": "/a", "path": "", "remotes": "x" }), "`remotes` as a list"),
        (json!({ "folder": "/a", "path": "", "remotes": [3] }), "`remotes` as a list"),
        (json!({ "folder": "/a", "path": "" }), "`remotes` as a list"),
        (json!({ "folder": long, "path": "", "remotes": [] }), "`folder` as text of at most 4096"),
        (json!({ "folder": "/a", "path": "", "remotes": many }), "`remotes` as a list"),
        (json!("/a"), "`folder` as text"),
    ] {
        let said = read_here(&service, &rows, &row, bad.clone()).await.unwrap_err();
        assert!(said.contains(part), "{bad}: {said}");
    }
    let both = row_read_op(1, json!({ "by": by, "project": "Drift", "here": here("/a", "", &[]) }), &service, &rows).await.unwrap();
    assert!(both[0].0.payload["error"].as_str().unwrap().contains("a `project` or a `here`, not both"));
}

/// The first read's answer with the revision a server of that revision gives, as `projects()` hold it.
fn whole_at(revision: u64) -> Json {
    let mut first = whole_with(projects());
    first["revision"] = json!(revision);
    first
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_page_and_a_session_read_say_the_servers_revision_and_what_the_check_takes_at_it() {
    // A server that does not say its revision: unknown, and the whole table.
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let page = read(&service, None).await;
    assert!(page["server_revision"].is_null(), "{page}");
    assert_eq!(page["settable"], sot_shared::settable(None));
    assert!(service.row_read(Which::All).await.unwrap()["server_revision"].is_null());
    // One that says revision 8: the page's read and a session's carry it, and no link is settable.
    let server = fake(recording(whole_at(8), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let page = read(&service, None).await;
    assert_eq!(page["server_revision"], json!(8), "{page}");
    assert_eq!(page["settable"], sot_shared::settable(Some(8)));
    assert!(page["settable"].get("link").is_none() && page["settable"]["goal"].is_array());
    let session = service.row_read(Which::All).await.unwrap();
    assert_eq!((session["server_revision"].clone(), session["settable"].clone()), (json!(8), page["settable"].clone()));
    // A change the revision lacks is refused when queued, never sent.
    let said = service.row_change("alpha", link_sets(LINK_A), LONG).await.unwrap_err();
    assert!(said.contains("revision 9") && said.contains("revision 8"), "{said}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_older_server_words_are_told_only_while_the_servers_revision_is_unknown() {
    let refusal = || (400, json!({ "refused": "bad_request", "words": "the field title is not known" }));
    let server = fake(recording(whole_at(9), Arc::new(AtomicBool::new(true)), Some(refusal()))).await;
    let (_dir, service) = ready(&server).await;
    let said = service.row_change("alpha", goal_sets(GOAL), LONG).await.unwrap_err();
    assert!(said.contains("the field title is not known") && !said.contains("older"), "{said}");
    let shown = service.row_read(Which::All).await.unwrap();
    let words = shown["refused"][0]["words"].as_str().unwrap();
    assert!(!words.contains("older") && words.contains("the field title is not known"), "{words}");
}

pub(crate) const NODE_C: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf06";
const NODE_PERSON: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf05";
const NODE_OWN: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf04";

/// The records of a small lab as the person sees it: the workspace, three projects (one part of the workspace with another
/// part of it, one part of nothing), a retired one, another member's node of type person, and the person's own node, which
/// holds `top_level` when one is given.
fn lab(top_level: Option<Json>) -> Vec<Json> {
    let mut own = json!({ "type": "person", "name": "person-a", "member": ME });
    if let Some(list) = top_level {
        own["top_level"] = list;
    }
    let link = |n: u32, node: &str, to: &str| record("link", &format!("{n:032x}"), json!({ "node": node, "to": to, "type": "part_of" }));
    vec![
        node(WS, "workspace", "Lab", None),
        node(NODE_A, "project", "Drift", None),
        node(NODE_B, "project", "Other", None),
        node(NODE_C, "project", "Loose", None),
        node(NODE_OLD, "project", "Old", Some("retired")),
        node(NODE_PERSON, "person", "person-b", None),
        record("node", NODE_OWN, own),
        link(1, NODE_A, WS),
        link(2, NODE_B, NODE_A),
        link(3, NODE_OLD, WS),
    ]
}

/// `shared.projects` through the op, as a window's request reaches it: the reply's payload.
async fn tree(service: &Arc<SharedService>, payload: Json) -> Json {
    tree_of(service, payload, &Workspaces::new()).await
}

/// `tree` for a daemon that has these rows.
async fn tree_of(service: &Arc<SharedService>, payload: Json, rows: &Workspaces) -> Json {
    let frames = projects_op(1, payload, service, rows).await.unwrap();
    assert_eq!((frames.len(), frames[0].0.op.as_str()), (1, "shared.projects"));
    frames[0].0.payload.clone()
}

/// The copy's revision moved once, as any change of what the service answers moves it.
pub(crate) async fn moved(service: &SharedService) {
    service.current().expect("a workspace running").link.store().lock().await.moved();
}

/// A server that keeps links, holding the small lab: Drift is part of the workspace and Loose is part of nothing. A read that
/// does not wait is answered at once, as a link that has had no answer yet asks, also where the copy already holds the records.
pub(crate) fn keeping_links() -> impl Fn(&Seen) -> Option<(u16, Json)> + Send + Sync + 'static {
    let mut first = whole_with(lab(None));
    first["revision"] = json!(11);
    let inner = recording(first, Arc::new(AtomicBool::new(true)), None);
    move |seen| match &seen.body {
        read if seen.path == "/v1/read" && !read["since"].is_null() && read["wait"] == json!(0) => Some((200, json!({ "since": read["since"], "revision": 11, "records": [] }))),
        _ => inner(seen),
    }
}

fn texts(v: &Json) -> Vec<&str> {
    v.as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_window_reads_the_project_tree_of_the_copy_and_the_revision_it_holds_is_answered_short() {
    let server = fake(recording(whole_with(lab(None)), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    until("connected", async || tree(&service, json!({})).await["connected"] == json!(true)).await;
    let answer = tree(&service, json!({})).await;
    assert_eq!((answer["ok"].clone(), answer["workspace"].as_str(), answer["chosen"].clone()), (json!(true), Some(WS), json!(false)));
    assert_eq!((texts(&answer["top"]), texts(&answer["others"])), (vec![NODE_A, NODE_C], vec![]), "a server that does not say its revision keeps no link known: every project part of no other");
    assert_eq!(answer["nodes"].as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), vec![NODE_A, NODE_B, NODE_C], "no retired node, no person, not the workspace and not the person's own");
    assert_eq!(answer["nodes"][NODE_A], json!({ "name": "Drift", "type": "project", "parts": [NODE_B] }));
    assert!(answer["server_revision"].is_null(), "a server that does not say its revision: {answer}");
    assert_eq!((answer["workspace_name"].as_str(), answer["workspace"].as_str()), (Some("Lab"), Some(WS)), "the name of the workspace's node beside its id");
    // The revision the window holds is answered short; any other gets the whole tree.
    let revision = answer["revision"].as_u64().unwrap();
    let short = tree(&service, json!({ "after": revision })).await;
    assert_eq!((short["unchanged"].clone(), short["revision"].as_u64(), short.get("nodes")), (json!(true), Some(revision), None));
    assert!(tree(&service, json!({ "after": revision + 1 })).await.get("nodes").is_some());
    assert!(tree(&service, json!({ "after": null })).await.get("nodes").is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_with_no_node_for_the_workspace_leaves_its_name_out_of_the_answer() {
    let records: Vec<Json> = lab(None).into_iter().filter(|r| r["id"] != json!(WS)).collect();
    let server = fake(recording(whole_with(records), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let answer = tree(&service, json!({})).await;
    assert_eq!((answer["ok"].clone(), answer["workspace"].as_str(), answer.get("workspace_name")), (json!(true), Some(WS), None), "{answer}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_persons_own_list_is_the_top_level_in_its_order_and_the_servers_revision_is_carried() {
    let mut first = whole_with(lab(Some(json!([NODE_B, "gone", NODE_A]))));
    first["revision"] = json!(10);
    let server = fake(recording(first, Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let answer = tree(&service, json!({})).await;
    assert_eq!((answer["chosen"].clone(), texts(&answer["top"]), texts(&answer["others"])), (json!(true), vec![NODE_B, NODE_A], vec![NODE_C]));
    assert_eq!(answer["server_revision"], json!(10));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn before_a_join_or_while_not_running_the_tree_is_refused_not_joined_with_the_page_verbs_words() {
    let check = |service: Arc<SharedService>, contains: &'static str| async move {
        let ops = service.ops(Workspaces::new());
        let want = on_a_thread(move || (ops.read)(None)).await.unwrap_err().words;
        let said = tree(&service, json!({})).await;
        assert_eq!((said["code"].as_str(), said["error"].as_str()), (Some("not_joined"), Some(want.as_str())), "{said}");
        assert!(want.contains(contains), "{want}");
        assert!(said.get("nodes").is_none() && said.get("ok").is_none(), "{said}");
    };
    check(SharedService::new(tempfile::tempdir().unwrap().path().join("shared")), "sotd shared join").await;
    let server = fake(normal).await;
    let (_dir, damaged, _outbox) = boot_damaged(&server).await;
    check(damaged, "outbox.json").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_after_that_is_not_a_whole_number_is_a_bad_request_and_reads_nothing() {
    let server = fake(recording(whole_with(lab(None)), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    for after in [json!("3"), json!(-1), json!(1.5), json!([3])] {
        let said = tree(&service, json!({ "after": after })).await;
        assert_eq!(said["code"], json!("bad_request"), "{after}: {said}");
        assert!(said["error"].as_str().unwrap().contains("`after`") && said.get("ok").is_none(), "{said}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_starting_set_follows_whether_the_server_keeps_links_by_the_revision_it_says() {
    // The copy with its links, and the copy of a person who sees none (no right on the workspace's node).
    // Names sort Drift (A), Loose (C), Other (B).
    let with_links = || lab(None);
    let no_links = || lab(None).into_iter().filter(|r| r["kind"] != json!("link")).collect::<Vec<_>>();
    // Unknown, or revision 8: the server keeps no link the hub knows of, so the starting set is every project part of no
    // other, and a copy with no link at all gives every project.
    for revision in [None, Some(8)] {
        for (records, top) in [(with_links(), vec![NODE_A, NODE_C]), (no_links(), vec![NODE_A, NODE_C, NODE_B])] {
            let mut first = whole_with(records);
            if let Some(revision) = revision {
                first["revision"] = json!(revision);
            }
            let server = fake(recording(first, Arc::new(AtomicBool::new(true)), None)).await;
            let (_dir, service) = ready(&server).await;
            until("connected", async || tree(&service, json!({})).await["connected"] == json!(true)).await;
            let answer = tree(&service, json!({})).await;
            assert_eq!((texts(&answer["top"]), texts(&answer["others"])), (top, vec![]), "revision {revision:?}: {answer}");
        }
    }
    // Revision 9 or later keeps links: the projects part of the workspace's own node, the rest among the others, and a
    // copy with no link to the workspace's node has an empty top and every project among the others.
    for revision in [9, 11] {
        for (records, top, others) in [(with_links(), vec![NODE_A], vec![NODE_C]), (no_links(), vec![], vec![NODE_A, NODE_C, NODE_B])] {
            let mut first = whole_with(records);
            first["revision"] = json!(revision);
            let server = fake(recording(first, Arc::new(AtomicBool::new(true)), None)).await;
            let (_dir, service) = ready(&server).await;
            until("connected", async || tree(&service, json!({})).await["connected"] == json!(true)).await;
            let answer = tree(&service, json!({})).await;
            assert_eq!((texts(&answer["top"]), texts(&answer["others"])), (top, others), "revision {revision}: {answer}");
        }
    }
}

fn top_level_sets(list: Vec<&str>) -> Vec<Set> {
    vec![serde_json::from_value(json!({ "kind": "node", "id": NODE_OWN, "field": "top_level", "expected": [NODE_A], "value": list })).unwrap()]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_nodes_top_level_is_settable_at_revision_11_and_not_at_10() {
    let at = |revision: u64| {
        let mut first = whole_with(lab(None));
        first["revision"] = json!(revision);
        first
    };
    let server = fake(recording(at(11), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let page = read(&service, None).await;
    assert_eq!(page["server_revision"], json!(11), "{page}");
    assert!(page["settable"]["node"].as_array().unwrap().contains(&json!("top_level")), "{page}");
    let made = service.row_change("alpha", top_level_sets(vec![NODE_B, NODE_A]), LONG).await.unwrap();
    assert_eq!((made["ok"].clone(), made["applied"].as_u64()), (json!(true), Some(1)), "{made}");
    let server = fake(recording(at(10), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let page = read(&service, None).await;
    assert_eq!(page["settable"]["node"], json!(["type", "name", "state"]), "{page}");
    let said = service.row_change("alpha", top_level_sets(vec![NODE_B, NODE_A]), LONG).await.unwrap_err();
    assert!(said.contains("revision 11") && said.contains("revision 10") && said.contains("the field top_level of a node"), "{said}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_of_the_top_level_is_told_as_possibly_made_against_an_older_server_while_its_revision_is_unknown() {
    let old = (400, json!({ "refused": "bad_request", "words": "the field top_level is not known" }));
    let server = fake(recording(whole_with(lab(None)), Arc::new(AtomicBool::new(true)), Some(old))).await;
    let (_dir, service) = ready(&server).await;
    let said = service.row_change("alpha", top_level_sets(vec![NODE_B, NODE_A]), LONG).await.unwrap_err();
    for part in ["may be older than revision 11", "a person's own top level on their node", "update it", "the field top_level is not known"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("bad_request"), "never a bare code: {said}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_answer_says_whether_the_link_is_up() {
    let up = fake(recording(whole_with(lab(None)), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&up).await;
    until("connected", async || tree(&service, json!({})).await["connected"] == json!(true)).await;
    // A server that revokes the key: the link stops, and the answer, whole and short, says it is not up.
    let revoked = (401, json!({ "refused": "revoked", "words": "this key was revoked" }));
    let down = fake(move |seen| if seen.path == "/v1/read" { Some(revoked.clone()) } else { normal(seen) }).await;
    let (_dir, service) = joined(&down).await;
    until("the link stopped", async || service.line().contains("stopped")).await;
    let answer = tree(&service, json!({})).await;
    assert_eq!((answer["ok"].clone(), answer["connected"].clone()), (json!(true), json!(false)), "{answer}");
    let revision = answer["revision"].as_u64().unwrap();
    let short = tree(&service, json!({ "after": revision })).await;
    assert_eq!((short["unchanged"].clone(), short["connected"].clone()), (json!(true), json!(false)), "{short}");
}

/// The page verb and the window's op are one answer made by one function: for the same `after` the verb's operation gives
/// the op's reply, the whole tree, `unchanged` and, with nothing joined, the same refusal; the suggestion for a session with
/// no project is in both, and so are a project's goals and tasks.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_page_verb_and_the_windows_op_give_one_answer() {
    let widget = checkout("https://forge.example/acme/widget.git");
    let rows = Workspaces::new();
    let row = row_in(&rows, "widget", widget.path());
    let projects = |service: &Arc<SharedService>, after: Option<u64>| {
        let ops = service.ops(rows.clone());
        async move { on_a_thread(move || (ops.projects)(after)).await }
    };
    let nothing = SharedService::new(tempfile::tempdir().unwrap().path().join("shared"));
    let said = projects(&nothing, None).await.err().expect("nothing is joined");
    let op = tree_of(&nothing, json!({}), &rows).await;
    assert_eq!((said.code.code(), op["code"].as_str(), op["error"].as_str()), ("not_joined", Some("not_joined"), Some(said.words.as_str())));
    let mut records = lab(None);
    records.push(record("pointer", POINTER, json!({ "node": NODE_A, "type": "repository", "address": "forge.example/acme/widget" })));
    records.push(record("goal", GOAL, json!({ "node": NODE_A, "title": "Resolve the drift", "state": "open" })));
    records.push(record("task", TASK_A, json!({ "node": NODE_A, "title": "Fit the drift data", "state": "open", "goal": GOAL })));
    records.push(record("task", TASK_B, json!({ "node": NODE_A, "title": "Order a filter", "state": "open" })));
    let server = fake(recording(whole_with(records), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    until("connected", async || tree_of(&service, json!({}), &rows).await["connected"] == json!(true)).await;
    let whole = tree_of(&service, json!({}), &rows).await;
    assert_eq!(projects(&service, None).await.ok(), Some(whole.clone()), "the whole tree");
    let held = &whole["nodes"][NODE_A];
    assert_eq!((&held["goals"][0]["tasks"][0]["id"], &held["tasks"][0]["id"], &whole["goals_listed"]), (&json!(TASK_A), &json!(TASK_B), &json!("all")), "{whole}");
    assert_eq!(whole["workspace_name"], json!("Lab"), "the workspace's name is in the one answer, so the page verb gives it too");
    let suggestion = vec![(row.workspace_id.clone(), NODE_A.to_string())];
    assert_eq!(suggested(&whole), suggestion, "the suggestion is in the one answer too");
    let revision = whole["revision"].as_u64().unwrap();
    for after in [Some(revision), Some(revision + 1)] {
        let payload = after.map_or(json!({}), |after| json!({ "after": after }));
        assert_eq!(projects(&service, after).await.ok(), Some(tree_of(&service, payload, &rows).await), "after {after:?}");
    }
    let short = projects(&service, Some(revision)).await.ok().unwrap();
    assert_eq!((short["unchanged"].clone(), suggested(&short)), (json!(true), suggestion));
}

/// The answer's nodes carry their places as the crate's one function lists them: the first project's repository, nothing for
/// a node with none, and none in the answer that says `unchanged`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_projects_answer_carries_each_nodes_places() {
    let mut records = projects();
    records.push(record("pointer", POINTER_B, json!({ "node": NODE_A, "type": "folder", "role": "data", "address": "/srv/data/run3" })));
    records.push(record("pointer", POINTER_C, json!({ "node": NODE_A, "type": "folder", "role": "data", "address": "/srv/data/run2", "state": "ended" })));
    let server = fake(recording(whole_with(records), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let full = tree(&service, json!({})).await;
    assert_eq!(full["nodes"][NODE_A]["places"], json!([
        { "pointer": POINTER, "group": "code", "type": "repository", "address": "forge.example/acme/widget", "opens": true },
        { "pointer": POINTER_B, "group": "data", "type": "folder", "address": "/srv/data/run3", "opens": true },
    ]), "{full}");
    assert_eq!((full["nodes"][NODE_B]["name"].as_str(), full["nodes"][NODE_B].get("places")), (Some("Other"), None));
    let short = tree(&service, json!({ "after": full["revision"] })).await;
    assert_eq!((short["unchanged"].clone(), short.get("nodes")), (json!(true), None));
}

/// The records of the done test of a project's goals and tasks: Atlas with two goals in an order that is not their titles',
/// a dropped goal that still has an open task, a task of each state and one of no goal, and Beacon with none. The tasks were made
/// in the order of their numbers, which is not that of their titles.
fn atlas_with_goals() -> Vec<Json> {
    let goal = |n: u32, title: &str, state: &str, order: i64| record("goal", &gid(n), json!({ "node": NODE_A, "title": title, "state": state, "order": order }));
    let task = |n: u32, title: &str, state: &str, goal: Option<u32>| {
        let mut fields = json!({ "node": NODE_A, "title": title, "state": state });
        if let Some(goal) = goal {
            fields["goal"] = json!(gid(goal));
        }
        made_and_changed(record("task", &gid(n), fields), n, n)
    };
    vec![
        node(NODE_A, "project", "Atlas", None),
        node(NODE_B, "project", "Beacon", None),
        goal(1, "Align the frames", "open", 2),
        goal(2, "Resolve the drift", "open", 1),
        goal(3, "Try the old fit", "dropped", 3),
        task(11, "Fit the drift data", "done", Some(2)),
        task(12, "Check the fit", "ready", Some(2)),
        task(13, "Ask for a refund", "dropped", Some(2)),
        task(14, "Write to person-a", "open", Some(3)),
        task(15, "Order a filter", "open", None),
    ]
}

/// `record` with the positions of the change that made it and of its last one, as a read gives them.
fn made_and_changed(mut record: Json, made: u32, changed: u32) -> Json {
    (record["made"], record["changed"]) = (json!({ "position": made }), json!({ "position": changed }));
    record
}

/// A goal's or a task's id by number.
fn gid(n: u32) -> String {
    format!("{n:032x}")
}

/// A store of the test's own, in a folder of its own, that has read these records.
fn store_holding(records: Vec<Json>) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("shared"), WS, ME).unwrap();
    store.apply_read(&serde_json::from_value(json!({ "whole": true, "since": "s1", "records": records })).unwrap());
    (dir, store)
}

/// A project's goals are in the answer in the order the record keeps for them, each with its tasks, unfinished first, and the
/// project's tasks of no goal beside them; a project with none says nothing of them. The revision the answer gave is then
/// answered with no tree, and a read that finishes a task moves it, so a window that holds the older tree gets the new one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_projects_goals_and_tasks_are_in_the_answer_in_their_order() {
    let server = fake(recording(whole_with(atlas_with_goals()), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let full = tree(&service, json!({})).await;
    assert_eq!(full["nodes"][NODE_A], json!({
        "name": "Atlas", "type": "project", "parts": [],
        "goals": [
            { "id": gid(2), "title": "Resolve the drift", "state": "open", "tasks": [
                { "id": gid(12), "title": "Check the fit", "state": "ready" },
                { "id": gid(11), "title": "Fit the drift data", "state": "done" },
            ] },
            { "id": gid(1), "title": "Align the frames", "state": "open" },
        ],
        "tasks": [
            { "id": gid(14), "title": "Write to person-a", "state": "open" },
            { "id": gid(15), "title": "Order a filter", "state": "open" },
        ],
    }), "{full}");
    assert_eq!(full["nodes"][NODE_B], json!({ "name": "Beacon", "type": "project", "parts": [] }));
    assert_eq!(full["goals_listed"], json!("all"));
    // The link's coming up moves the revision too, so the answer whose revision is asked after is one given after it.
    until("connected", async || tree(&service, json!({})).await["connected"] == json!(true)).await;
    let short = tree(&service, json!({ "after": tree(&service, json!({})).await["revision"] })).await;
    assert_eq!(short["unchanged"], json!(true), "{short}");
    assert!(["goals_listed", "nodes", "goals", "tasks"].iter().all(|member| short.get(member).is_none()), "{short}");

    let (_dir, mut store) = store_holding(atlas_with_goals());
    let answer = |store: &Store, after: Option<u64>| projects_reply(store, after, true, WS, &[]).ok().unwrap();
    let held = answer(&store, None)["revision"].as_u64();
    assert_eq!(answer(&store, held)["unchanged"], json!(true));
    let plot = |state: &str, changed: u32| made_and_changed(record("task", &gid(16), json!({ "node": NODE_A, "title": "Plot the fit", "state": state, "goal": gid(2) })), 10, changed);
    let (another, finished) = (plot("open", 10), plot("done", 20));
    store.apply_read(&serde_json::from_value(json!({ "since": "s2", "records": [another] })).unwrap());
    let between = answer(&store, held);
    let tasks = |answer: &Json| answer["nodes"][NODE_A]["goals"][0]["tasks"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(tasks(&between), ["Plot the fit", "Check the fit", "Fit the drift data"]);
    store.apply_read(&serde_json::from_value(json!({ "since": "s3", "records": [finished] })).unwrap());
    let after = answer(&store, between["revision"].as_u64());
    assert_eq!(tasks(&after), ["Check the fit", "Plot the fit", "Fit the drift data"], "a finished task goes behind the unfinished and before the one finished earlier: {after}");
}

/// An answer that would not go in one message leaves the finished out, says so, and goes in one: 3,000 done tasks with titles
/// as long as they are ever shown, and a few open ones, which are all there. With only open ones too many, none is sent.
#[test]
fn an_answer_with_more_goals_than_fit_leaves_the_finished_out_and_stays_within_one_envelope() {
    let title = |n: u32| format!("{n:04}{}", "\u{1f52d}".repeat(96));
    let task = |n: u32, state: &str, goal: Option<u32>| {
        let mut fields = json!({ "node": NODE_A, "title": title(n), "state": state });
        if let Some(goal) = goal {
            fields["goal"] = json!(gid(goal));
        }
        record("task", &gid(n), fields)
    };
    let mut records = vec![
        node(WS, "workspace", &"w".repeat(4096), None),
        node(NODE_A, "project", "Atlas", None),
        record("goal", &gid(9001), json!({ "node": NODE_A, "title": title(9001), "state": "open", "order": 1 })),
        record("goal", &gid(9002), json!({ "node": NODE_A, "title": title(9002), "state": "met", "order": 2 })),
    ];
    records.extend((0..3000).map(|n| task(n, "done", [Some(9001), Some(9002), None][n as usize % 3])));
    records.extend([task(5001, "open", Some(9001)), task(5002, "ready", Some(9001)), task(5003, "open", None)]);
    let (_dir, store) = store_holding(records);
    let answer = projects_reply(&store, None, true, WS, &[]).ok().unwrap();
    let ids = |tasks: &Json| tasks.as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let atlas = &answer["nodes"][NODE_A];
    assert_eq!(answer["goals_listed"], json!("unfinished"));
    assert_eq!(atlas["goals"].as_array().unwrap().len(), 1, "the met goal had no unfinished task");
    assert_eq!((ids(&atlas["goals"][0]["tasks"]), ids(&atlas["tasks"])), (vec![gid(5001), gid(5002)], vec![gid(5003)]));
    let frame = |answer: Json| serde_json::to_vec(&Frame::res(1, op::SHARED_PROJECTS, answer)).unwrap().len();
    let bytes = frame(answer);
    assert!(bytes <= codec::MAX_ENVELOPE_BYTES, "{bytes} bytes");
    // With nothing finished: 2,100 open tasks fill all but some 20 KB of the tree's room and are all sent, and 2,200, which are
    // past it and by themselves within the envelope, are not, since the rest of the answer has its own share.
    for (tasks, listed) in [(2_100, "all"), (2_200, "none")] {
        let records = [node(NODE_A, "project", "Atlas", None)].into_iter().chain((0..tasks).map(|n| task(n, "open", None))).collect();
        let (_dir, store) = store_holding(records);
        let answer = projects_reply(&store, None, true, WS, &[]).ok().unwrap();
        assert_eq!(answer["goals_listed"], json!(listed), "{tasks} tasks");
        assert_eq!(answer["nodes"][NODE_A].get("tasks").is_some(), listed == "all", "{tasks} tasks");
        let bytes = frame(answer);
        assert!(bytes <= codec::MAX_ENVELOPE_BYTES && (listed == "none" || bytes > codec::MAX_ENVELOPE_BYTES / 10 * 9), "{bytes} bytes with {tasks} tasks");
    }
}

/// A checkout in a folder of its own whose `origin` is `url`, made with git itself.
fn checkout(url: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new().prefix("sot-suggested-").tempdir().unwrap();
    for args in [vec!["init", "-q"], vec!["remote", "add", "origin", url]] {
        sot_platform::test_wait::run_within(std::process::Command::new("git").current_dir(dir.path()).args(args), Duration::from_secs(30)).ok();
    }
    dir
}

fn row_in(rows: &Workspaces, label: &str, folder: &std::path::Path) -> Arc<crate::rows::Workspace> {
    rows.insert(crate::rows::Workspace::from_label(label, folder.to_path_buf(), false, "none".into(), String::new(), String::new()))
}

fn suggested(answer: &Json) -> Vec<(String, String)> {
    answer["suggested"].as_array().expect("the answer carries `suggested`").iter().map(|s| (s["workspace_id"].as_str().unwrap().to_string(), s["node"].as_str().unwrap().to_string())).collect()
}

/// A row with no project whose checkout's remote is a project's repository pointer is suggested that project, in a folder
/// of the checkout too; a row that has a project, one in no checkout and one whose checkout no pointer names are not; the
/// answer that says `unchanged` carries the suggestions as the full one does, and they follow the rows without a
/// new revision; nothing is placed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_row_whose_remote_is_a_projects_pointer_is_suggested_that_project_and_a_row_with_a_project_is_not() {
    let server = fake(recording(whole_with(projects()), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let widget = checkout("https://forge.example/acme/widget.git");
    let below = widget.path().join("src");
    std::fs::create_dir_all(&below).unwrap();
    let elsewhere = checkout("https://forge.example/acme/unnamed.git");
    let plain = tempfile::tempdir().unwrap();
    let rows = Workspaces::new();
    let (top, sub, other, none, placed) = (
        row_in(&rows, "top", widget.path()),
        row_in(&rows, "sub", &below),
        row_in(&rows, "other", elsewhere.path()),
        row_in(&rows, "none", plain.path()),
        row_in(&rows, "placed", widget.path()),
    );
    *placed.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: WS.into(), node: NODE_B.into() });

    let full = tree_of(&service, json!({}), &rows).await;
    let mut got = suggested(&full);
    got.sort();
    let mut want = vec![(top.workspace_id.clone(), NODE_A.to_string()), (sub.workspace_id.clone(), NODE_A.to_string())];
    want.sort();
    assert_eq!(got, want, "{full}");
    assert!(![&other, &none, &placed].iter().any(|r| got.iter().any(|(id, _)| *id == r.workspace_id)));
    assert_eq!(placed.project().map(|p| p.node), Some(NODE_B.to_string()), "a suggestion places nothing");
    assert_eq!(top.project(), None);

    // The revision the window holds is answered short, with the suggestions; placing a session changes them, not the revision.
    let revision = full["revision"].as_u64().unwrap();
    let short = tree_of(&service, json!({ "after": revision }), &rows).await;
    assert_eq!((short["unchanged"].clone(), short.get("nodes")), (json!(true), None));
    let mut again = suggested(&short);
    again.sort();
    assert_eq!(again, want);
    *top.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: WS.into(), node: NODE_A.into() });
    let after_place = tree_of(&service, json!({ "after": revision }), &rows).await;
    assert_eq!(suggested(&after_place), vec![(sub.workspace_id.clone(), NODE_A.to_string())], "{after_place}");
    assert_eq!(after_place["revision"].as_u64(), Some(revision));
}

/// No row, a folder in no checkout or a checkout no pointer names gives an empty list, and two projects whose pointers hold
/// the folder equally closely give none: the daemon never chooses between them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_in_no_checkout_or_held_equally_by_two_projects_is_suggested_nothing() {
    let mut records = projects();
    records.push(record("pointer", POINTER_B, json!({ "node": NODE_B, "type": "repository", "address": "forge.example/acme/twin" })));
    records.push(record("pointer", POINTER_C, json!({ "node": NODE_A, "type": "repository", "address": "forge.example/acme/twin" })));
    let server = fake(recording(whole_with(records), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    assert_eq!(suggested(&tree(&service, json!({})).await), vec![], "no rows");
    let rows = Workspaces::new();
    let twin = checkout("git@forge.example:acme/twin.git");
    let plain = tempfile::tempdir().unwrap();
    row_in(&rows, "twin", twin.path());
    row_in(&rows, "plain", plain.path());
    assert_eq!(suggested(&tree_of(&service, json!({}), &rows).await), vec![]);
}

/// The Widgets page's sessions stand under the node each was placed in, whatever its kind, by the name the copy has, and one of this
/// daemon's with none under the one it is suggested, which is said; another computer's is suggested nothing. A node the copy does not have,
/// one of another workspace and one that is retired are none, and so is every one where nothing is joined.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_widgets_sessions_stand_under_their_nodes() {
    const LAB: &str = "d1d2d3d4d5d6d7d8d9dadbdcdddedf19";
    let mut records = projects();
    records.push(node(LAB, "instrument", "", None));
    let server = fake(recording(whole_with(records), Arc::new(AtomicBool::new(true)), None)).await;
    let (_dir, service) = ready(&server).await;
    let widget = checkout("https://forge.example/acme/widget.git");
    let rows = Workspaces::new();
    let (free, placed) = (row_in(&rows, "free", widget.path()), row_in(&rows, "placed", widget.path()));
    let project = |workspace: &str, node: &str| Some(sot_protocol::ProjectRef { workspace: workspace.into(), node: node.into() });
    let of = |host: &str, row: &str, project| SessionWidgets { host: host.into(), row: row.into(), handle: String::new(), name: String::new(), state: String::new(), widgets: Vec::new(), project, group: None };
    let mut sessions = vec![
        of("here", &free.workspace_id, None), of("here", &placed.workspace_id, project(WS, NODE_B)), of("there", "ws-1", project(WS, NODE_A)), of("there", &free.workspace_id, None),
        of("there", "ws-2", project(WS, "f00d")), of("there", "ws-3", project("another", NODE_A)), of("there", "ws-4", project(WS, NODE_OLD)), of("there", "ws-5", project(WS, LAB)),
    ];
    until("the folder is asked", async || { service.group_widgets(&mut sessions, "here", &rows).await; sessions[0].group.is_some() }).await;
    let got: Vec<_> = sessions.iter().map(|s| s.group.as_ref().map(|g| (g.node.as_str(), g.name.as_str(), g.suggested))).collect();
    assert_eq!(got, [Some((NODE_A, "Drift", true)), Some((NODE_B, "Other", false)), Some((NODE_A, "Drift", false)), None, None, None, None, Some((LAB, LAB, false))]);

    let empty = tempfile::tempdir().unwrap();
    let mut none = vec![of("here", &placed.workspace_id, project(WS, NODE_B))];
    SharedService::new(empty.path().join("shared")).group_widgets(&mut none, "here", &rows).await;
    assert_eq!(none[0].group, None);
}

/// A pointer's id by number, whose first characters are its own, since a place's link is named by them.
fn pid(n: u32) -> String {
    format!("{n:08x}{n:024x}")
}

/// A pointer of `node`, with a role and a path where they are not empty.
#[cfg(unix)]
fn place(n: u32, node: &str, kind: &str, role: &str, address: &str, path: &str) -> Json {
    let mut fields = json!({ "node": node, "type": kind, "address": address });
    for (name, value) in [("role", role), ("path", path)] {
        if !value.is_empty() {
            fields[name] = json!(value);
        }
    }
    record("pointer", &pid(n), fields)
}

/// Two projects, a retired one, and these pointers, in a service that has read them, with the server it is joined to.
#[cfg(unix)]
async fn placed(pointers: Vec<Json>) -> (Fake, tempfile::TempDir, Arc<SharedService>) {
    let nodes = vec![node(NODE_A, "project", "Atlas", None), node(NODE_B, "project", "Beacon", None), node(NODE_OLD, "project", "Old", Some("retired"))];
    let server = fake(recording(whole_with([nodes, pointers].concat()), Arc::new(AtomicBool::new(true)), None)).await;
    let (dir, service) = ready(&server).await;
    (server, dir, service)
}

/// The project's chat, a session of these rows in `folder`.
#[cfg(unix)]
fn chat_in(rows: &Workspaces, folder: &std::path::Path, node: &str) -> Arc<crate::rows::Workspace> {
    let mut row = crate::rows::Workspace::from_label(&format!("chat-{node}"), folder.to_path_buf(), false, "none".into(), String::new(), String::new());
    row.project_chat = true;
    *row.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: WS.into(), node: node.into() });
    rows.insert(row)
}

/// The place a request names, opened as `shared.open_place` opens it but with patience for its folder: the reply's payload.
#[cfg(unix)]
async fn open(service: &Arc<SharedService>, rows: &Workspaces, payload: Json) -> Json {
    super::told(service.open_place(Shown::of(&payload).expect("a place"), payload["chat"].as_str(), rows, PATIENT).await)
}

/// `shared.open_place` through the op, as a window's request reaches it: the reply's payload.
async fn open_op(service: &Arc<SharedService>, rows: &Workspaces, payload: Json) -> Json {
    let frames = open_place_op(1, payload, service, rows).await.unwrap();
    assert_eq!((frames.len(), frames[0].0.op.as_str()), (1, "shared.open_place"));
    frames[0].0.payload.clone()
}

/// The place as a window's request names it: its pointer with the address and path the tree lists, which its row shows; one
/// the tree does not list has no row, and any address.
async fn on_its_row(service: &Arc<SharedService>, n: u32) -> Json {
    let answer = tree(service, json!({})).await;
    let mut places = answer["nodes"].as_object().into_iter().flatten().flat_map(|(_, node)| node["places"].as_array().into_iter().flatten());
    let mut shown = json!({ "pointer": pid(n), "address": "/srv/not/listed" });
    if let Some(place) = places.find(|p| p["pointer"] == json!(pid(n))) {
        for member in ["address", "path"] {
            if let Some(text) = place.get(member) {
                shown[member] = text.clone();
            }
        }
    }
    shown
}

#[cfg(unix)]
async fn open_it(service: &Arc<SharedService>, rows: &Workspaces, n: u32) -> Json {
    open(service, rows, json!({ "place": on_its_row(service, n).await })).await
}

#[cfg(unix)]
fn shut(why: &str) -> Json {
    json!({ "ok": true, "opened": false, "why": why })
}

#[cfg(unix)]
fn scratch() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new().prefix("sot-place-").tempdir().unwrap();
    let path = std::fs::canonicalize(dir.path()).unwrap();
    (dir, path)
}

/// Everything under `dir`, no link followed: each entry's path with a file's text, a link's target or nothing for a folder.
#[cfg(unix)]
fn standing(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let kind = std::fs::symlink_metadata(&path).unwrap().file_type();
        if kind.is_symlink() {
            found.push((path.clone(), format!("-> {}", std::fs::read_link(&path).unwrap().display())));
        } else if kind.is_dir() {
            found.push((path.clone(), String::new()));
            found.extend(standing(&path));
        } else {
            found.push((path.clone(), String::from_utf8_lossy(&std::fs::read(&path).unwrap()).to_string()));
        }
    }
    found.sort();
    found
}

/// What the row's files list at `node_id`, as the window's `tree.children` reads them, or the refusal's words.
#[cfg(unix)]
fn listed_at(row: &crate::rows::Workspace, node_id: &str) -> Result<Vec<String>, String> {
    let children = row.files_mode().unwrap().children_of(node_id).map_err(|e| format!("{e:#}"))?;
    Ok(children.into_iter().map(|c| c.id).collect())
}

/// A place of a project opens as a link in the folder of the project's chat and is read there as the chat's own files: a
/// folder by its address and a repository by the checkout one of this computer's sessions works in; one of another type is
/// no folder. Opened again it is the same place, nothing outside the chat's folder is written, and the server hears nothing.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_place_opens_as_a_link_in_its_projects_chat_and_is_read_there_as_files() {
    let ((_a, home), (_b, data)) = (scratch(), scratch());
    let run = data.join("Run 3");
    std::fs::create_dir(&run).unwrap();
    std::fs::write(run.join("frames.txt"), "frames").unwrap();
    let widget = checkout("git@forge.example:acme/widget.git");
    std::fs::create_dir(widget.path().join("analysis")).unwrap();
    std::fs::write(widget.path().join("analysis/fit.jl"), "fit").unwrap();
    let top = std::fs::canonicalize(widget.path()).unwrap();
    let (server, _dir, service) = placed(vec![
        place(1, NODE_A, "folder", "data", run.to_str().unwrap(), ""),
        place(2, NODE_A, "repository", "", "forge.example/acme/widget", "analysis"),
        place(3, NODE_A, "web page", "references", "https://forge.example/notes", ""),
    ])
    .await;
    let rows = Workspaces::new();
    let chat = chat_in(&rows, &home, NODE_A);
    let works = row_in(&rows, "widget", &widget.path().join("analysis"));
    *works.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: WS.into(), node: NODE_B.into() });
    let outside = (standing(&data), standing(&top));

    let folder = open_it(&service, &rows, 1).await;
    assert_eq!(folder, json!({ "ok": true, "opened": true, "workspace_id": chat.workspace_id, "node_id": "files:data/run3-00000001", "folder": run }));
    let code = open_it(&service, &rows, 2).await;
    assert_eq!(code, json!({ "ok": true, "opened": true, "workspace_id": chat.workspace_id, "node_id": "files:code/widget-00000002/analysis", "folder": top }));
    assert_eq!(open_it(&service, &rows, 3).await, shut("not_a_folder"));
    assert_eq!(listed_at(&chat, folder["node_id"].as_str().unwrap()), Ok(vec!["files:data/run3-00000001/frames.txt".to_string()]));
    assert_eq!(listed_at(&chat, code["node_id"].as_str().unwrap()), Ok(vec!["files:code/widget-00000002/analysis/fit.jl".to_string()]));

    let link = home.join("data/run3-00000001");
    let made = |at: &Path| std::os::unix::fs::MetadataExt::ino(&std::fs::symlink_metadata(at).unwrap());
    let (before, first) = (standing(&home), made(&link));
    assert_eq!((open_it(&service, &rows, 1).await, open_it(&service, &rows, 2).await), (folder, code));
    assert_eq!((standing(&home), made(&link)), (before, first), "a second open leaves the link as it was");
    assert_eq!(standing(&home).into_iter().map(|(path, _)| path).collect::<Vec<_>>(), ["code", "code/widget-00000002", "data", "data/run3-00000001"].map(|p| home.join(p)));
    assert_eq!((standing(&data), standing(&top)), outside, "nothing is written outside the chat's folder");
    assert_eq!(server.count("/v1/change"), 0, "the server is sent no change");
}

/// A place opens in the running chat the request names when that is a chat of the place's own project, and in the project's
/// first running one for a request that names none, a session of another project, an unknown one or one that is no chat.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_place_opens_in_the_running_chat_asked_for_and_never_in_another_projects() {
    let ((_a, home), (_b, data)) = (scratch(), scratch());
    let (_server, _dir, service) = placed(vec![place(1, NODE_A, "folder", "data", data.to_str().unwrap(), "")]).await;
    let rows = Workspaces::new();
    let session = |label: &str, node: &str, chat: bool| {
        let folder = home.join(label);
        std::fs::create_dir(&folder).unwrap();
        let mut row = crate::rows::Workspace::from_label(label, folder, false, "none".into(), String::new(), String::new());
        row.project_chat = chat;
        *row.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: WS.into(), node: node.into() });
        rows.insert(row).workspace_id.clone()
    };
    let (first, second) = (session("chat", NODE_A, true), session("chat-2", NODE_A, true));
    let (other, plain) = (session("other", NODE_B, true), session("plain", NODE_A, false));
    let named = on_its_row(&service, 1).await;
    for (chat, opens_in) in [(json!(second), &second), (json!(first), &first), (json!(null), &first), (json!(other), &first), (json!(plain), &first), (json!("ws-gone"), &first), (json!(7), &first)] {
        let said = open_op(&service, &rows, json!({ "place": named, "chat": chat })).await;
        assert_eq!((said["opened"].as_bool(), said["workspace_id"].as_str()), (Some(true), Some(opens_in.as_str())), "{chat}: {said}");
    }
    let linked = |label: &str| home.join(label).join("data").is_dir();
    assert_eq!([linked("chat"), linked("chat-2"), linked("other"), linked("plain")], [true, true, false, false]);
}

/// A request that does not say which place at which address, both as text, is a bad request, among them the pointer alone that
/// an earlier window sent; and with nothing joined every open says so with the page verbs' words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_open_without_a_place_and_its_address_is_a_bad_request_and_before_a_join_it_is_not_joined() {
    let service = SharedService::new(tempfile::tempdir().unwrap().path().join("shared"));
    let rows = Workspaces::new();
    let short = [
        json!({}),
        json!({ "pointer": pid(1) }),
        json!({ "place": pid(1) }),
        json!({ "place": { "pointer": pid(1) } }),
        json!({ "place": { "pointer": 3, "address": "/srv/x" } }),
        json!({ "place": { "pointer": pid(1), "address": null } }),
        json!({ "place": { "pointer": pid(1), "address": "/srv/x", "path": 3 } }),
    ];
    for payload in short {
        let said = open_op(&service, &rows, payload.clone()).await;
        assert_eq!((said["code"].as_str(), said.get("ok")), (Some("bad_request"), None), "{payload}: {said}");
    }
    let said = open_op(&service, &rows, json!({ "place": on_its_row(&service, 1).await })).await;
    assert_eq!(said["code"], json!("not_joined"), "{said}");
    assert!(said["error"].as_str().unwrap().contains("sotd shared join"), "{said}");
}

/// A place opens only at the address and path its row showed: where a member has changed the record since, nothing is opened or
/// made and the answer gives the address and path it has now, at which the next open opens it. An address the row cannot show
/// as it is, here one with a newline in it, opens nothing, nor does the folder it looks like.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_place_opens_only_at_the_address_its_row_showed() {
    let ((_a, home), (_b, data)) = (scratch(), scratch());
    let at = |name: &str| data.join(name).to_str().unwrap().to_string();
    for name in ["shown/run3", "private/run3", "a b", "a\nb"] {
        std::fs::create_dir_all(data.join(name)).unwrap();
    }
    let widget = checkout("https://forge.example/acme/widget.git");
    let (_server, _dir, service) = placed(vec![
        place(1, NODE_A, "folder", "data", &at("private/run3"), ""),
        place(2, NODE_A, "repository", "", "forge.example/acme/widget", "keys"),
        place(3, NODE_A, "folder", "data", &at("a\nb"), ""),
    ])
    .await;
    let rows = Workspaces::new();
    chat_in(&rows, &home, NODE_A);
    row_in(&rows, "widget", widget.path());

    let changed = |address: &str, path: Option<&str>| {
        let mut answer = shut("changed");
        answer["address"] = json!(address);
        path.into_iter().for_each(|path| answer["path"] = json!(path));
        answer
    };
    let ask = async |n: u32, address: &str, path: Option<&str>| {
        let mut named = json!({ "pointer": pid(n), "address": address });
        path.into_iter().for_each(|path| named["path"] = json!(path));
        open(&service, &rows, json!({ "place": named })).await
    };
    let widget = "forge.example/acme/widget";
    assert_eq!(ask(1, &at("shown/run3"), None).await, changed(&at("private/run3"), None), "the row showed another folder");
    assert_eq!(ask(1, &at("private/run3"), Some("x")).await, changed(&at("private/run3"), None), "the row showed a path");
    assert_eq!(ask(2, widget, Some("analysis")).await, changed(widget, Some("keys")), "the row showed another folder of the repository");
    assert_eq!(ask(2, widget, None).await, changed(widget, Some("keys")), "the row showed no path");
    assert_eq!(on_its_row(&service, 3).await["address"], json!(at("a b")), "the newline is shown as a space");
    assert_eq!(open_it(&service, &rows, 3).await, shut("not_a_folder"), "an address no row can show");
    assert_eq!(standing(&home), vec![], "nothing was made");
    assert_eq!(ask(1, &at("private/run3"), None).await["folder"], json!(at("private/run3")));
    assert_eq!(ask(2, widget, Some("keys")).await["opened"], json!(true));
}

/// Only what `shared.projects` lists opens, and only in the chat of the pointer's own project: another project's chat on
/// the same computer is never used, a session placed in the project is no chat of it, and nothing is made for a refusal.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_a_place_the_tree_lists_opens_and_only_in_its_own_projects_chat() {
    let ((_a, home), (_b, data), (_c, plain)) = (scratch(), scratch(), scratch());
    let at = data.to_str().unwrap();
    let mut ended = place(2, NODE_B, "folder", "data", at, "");
    ended["fields"]["state"] = json!("ended");
    let (_server, _dir, service) = placed(vec![
        place(1, NODE_A, "folder", "data", at, ""),
        ended,
        place(3, NODE_OLD, "folder", "data", at, ""),
        place(4, NODE_B, "folder", "", at, ""),
        place(5, NODE_B, "folder", "data", at, ""),
    ])
    .await;
    let rows = Workspaces::new();
    let beacon = chat_in(&rows, &home, NODE_B);
    let member = row_in(&rows, "member", &plain);
    *member.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: WS.into(), node: NODE_A.into() });
    for (n, what) in [(9, "an unknown id"), (2, "an ended pointer"), (3, "a retired node's"), (4, "one that fits no group")] {
        assert_eq!(open_it(&service, &rows, n).await, shut("not_listed"), "{what}");
    }
    assert_eq!(open_it(&service, &rows, 1).await, shut("no_chat"), "the project has no chat, though another has one and a session works for it");
    assert_eq!((standing(&home), standing(&plain)), (vec![], vec![]));
    let opened = open_it(&service, &rows, 5).await;
    assert_eq!((opened["opened"].clone(), opened["workspace_id"].as_str()), (json!(true), Some(beacon.workspace_id.as_str())), "{opened}");
}

/// Where a place's folder is: a folder pointer's own address when it is a folder here, a repository's the top of a checkout
/// one of this daemon's sessions works in, whatever project that session is in, and the first by its top folder of several.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_place_is_its_address_here_and_a_repository_place_is_a_checkout_among_this_computers_sessions() {
    let ((_a, home), (_b, data)) = (scratch(), scratch());
    std::fs::write(data.join("a-file"), "x").unwrap();
    let under = |name: &str| data.join(name).to_str().unwrap().to_string();
    let (_server, _dir, service) = placed(vec![
        place(1, NODE_A, "folder", "data", data.to_str().unwrap(), ""),
        place(2, NODE_A, "folder", "data", &under("missing"), ""),
        place(3, NODE_A, "folder", "data", &under("a-file"), ""),
        place(4, NODE_A, "repository", "", "forge.example/Acme/Widget", ""),
        place(5, NODE_A, "repository", "", "forge.example/acme/other", ""),
        place(6, NODE_A, "repository", "", "not a repository", ""),
    ])
    .await;
    let rows = Workspaces::new();
    chat_in(&rows, &home, NODE_A);
    let folder = async |n: u32| open_it(&service, &rows, n).await["folder"].clone();
    assert_eq!(folder(1).await, json!(data));
    for n in [2, 3] {
        assert_eq!(open_it(&service, &rows, n).await, shut("no_folder"), "place {n}");
    }
    assert_eq!(open_it(&service, &rows, 4).await, shut("no_checkout"), "no session works in it yet");
    let checkouts = [checkout("https://forge.example/acme/widget.git"), checkout("ssh://git@forge.example/acme/widget")];
    let mut tops: Vec<PathBuf> = checkouts.iter().map(|c| std::fs::canonicalize(c.path()).unwrap()).collect();
    tops.sort();
    // The later one's session first, in a folder below its top, placed in another project.
    let below = tops[1].join("src");
    std::fs::create_dir(&below).unwrap();
    let works = row_in(&rows, "later", &below);
    *works.project.lock().unwrap() = Some(sot_protocol::ProjectRef { workspace: WS.into(), node: NODE_B.into() });
    assert_eq!(folder(4).await, json!(tops[1]), "its one checkout, at its top");
    row_in(&rows, "first", &tops[0]);
    assert_eq!(folder(4).await, json!(tops[0]), "the first of two by its top folder");
    for n in [5, 6] {
        assert_eq!(open_it(&service, &rows, n).await, shut("no_checkout"), "place {n}");
    }
}

/// The boundary a place is read through, one case each: what the open makes in the chat's folder, what it answers, and that
/// nothing outside the chat's folder and the place's is read or written.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_place_is_linked_only_beneath_its_projects_chat_and_every_other_spelling_is_refused() {
    use std::os::unix::fs::symlink;
    let ((_a, home), (_b, data), (_c, other)) = (scratch(), scratch(), scratch());
    std::fs::write(data.join("frames.txt"), "frames").unwrap();
    std::fs::write(other.join("private.txt"), "private").unwrap();
    // The checkout has a folder beside it, which a path of `../..` would reach.
    let (_d, beside) = scratch();
    let top = beside.join("widget");
    std::fs::create_dir(&top).unwrap();
    std::fs::write(beside.join("secret.txt"), "secret").unwrap();
    std::fs::create_dir(top.join("etc")).unwrap();
    std::fs::write(top.join("etc/own.txt"), "own").unwrap();
    for args in [vec!["init", "-q"], vec!["remote", "add", "origin", "https://forge.example/acme/widget.git"]] {
        sot_platform::test_wait::run_within(std::process::Command::new("git").current_dir(&top).args(args), Duration::from_secs(30)).ok();
    }
    // Addresses that name another computer or no absolute folder.
    let elsewhere = ["//host/share/x", "\\\\host\\share\\x", "host:/srv/x", "file://host/srv/x", "smb://host/x", "srv/x", "/srv/../etc", ""];
    let mut pointers: Vec<Json> = elsewhere.iter().enumerate().map(|(n, address)| place(n as u32, NODE_A, "folder", "data", address, "")).collect();
    let paths = ["../..", "/etc", "a/../../.."];
    pointers.extend(paths.iter().enumerate().map(|(n, path)| place(20 + n as u32, NODE_A, "repository", "", "forge.example/acme/widget", path)));
    let at = data.to_str().unwrap();
    pointers.extend([place(30, NODE_A, "folder", "data", at, ""), place(31, NODE_A, "folder", "results", at, ""), place(32, NODE_A, "folder", "references", at, "")]);
    let (_server, _dir, service) = placed(pointers).await;
    let rows = Workspaces::new();
    let chat = chat_in(&rows, &home, NODE_A);
    row_in(&rows, "widget", &top);
    let outside = (standing(&data), standing(&other), standing(&beside));
    let files = chat.files_mode().unwrap();

    for (n, address) in elsewhere.iter().enumerate() {
        assert_eq!(open_it(&service, &rows, n as u32).await, shut("not_a_folder"), "{address:?}");
    }
    assert_eq!(standing(&home), vec![], "an address that is no folder's makes nothing");

    // A repository's path that leads out of it, or is rooted: the node lists nothing outside the checkout or is refused.
    for (n, path) in paths.iter().enumerate() {
        let said = open_it(&service, &rows, 20 + n as u32).await;
        assert_eq!(said["node_id"], json!(format!("files:code/widget-{}/{path}", &pid(20 + n as u32)[..8])), "{said}");
        match listed_at(&chat, said["node_id"].as_str().unwrap()) {
            Ok(listed) => assert_eq!((*path, listed.len(), listed[0].ends_with("/etc/own.txt")), ("/etc", 1, true), "{listed:?}"),
            Err(words) => assert!(path.contains("..") && words.contains("parent-dir"), "{path}: {words}"),
        }
    }

    // The group's folder is a link that leads out, or a file; the name holds a file or a folder: all kept, nothing made.
    symlink(&other, home.join("data")).unwrap();
    std::fs::write(home.join("results"), "mine").unwrap();
    let name = |n: u32| format!("{}-{}", crate::rows::ops::project_chat::name_slug(data.file_name().unwrap().to_str().unwrap(), "place"), &pid(n)[..8]);
    let kept = standing(&home);
    for (n, entry) in [(30, "data"), (31, "results")] {
        let said = open_it(&service, &rows, n).await;
        assert_eq!((said["opened"].clone(), said["why"].as_str()), (json!(false), Some("in_the_way")), "{said}");
        assert!(said["words"].as_str().unwrap().contains(entry), "{said}");
    }
    assert_eq!(standing(&home), kept);
    let at_name = home.join("references").join(name(32));
    std::fs::create_dir(home.join("references")).unwrap();
    for folder in [false, true] {
        if folder { std::fs::create_dir(&at_name).unwrap() } else { std::fs::write(&at_name, "mine").unwrap() }
        let kept = standing(&home);
        let said = open_it(&service, &rows, 32).await;
        assert_eq!(said["why"], json!("in_the_way"), "{said}");
        assert!(said["words"].as_str().unwrap().contains(&name(32)), "{said}");
        assert_eq!(standing(&home), kept);
        if folder { std::fs::remove_dir(&at_name).unwrap() } else { std::fs::remove_file(&at_name).unwrap() }
    }

    // A link at the name that leads elsewhere is replaced, and where it led is untouched.
    symlink(&other, &at_name).unwrap();
    let asked = json!({ "place": on_its_row(&service, 32).await, "pointer": pid(1), "row": "other", "workspace_id": "other", "path": "../..", "address": other });
    let said = open(&service, &rows, asked).await;
    assert_eq!((said["node_id"].clone(), said["folder"].clone()), (json!(format!("files:references/{}", name(32))), json!(data)), "only the place of a request is read");
    assert_eq!(std::fs::read_link(&at_name).unwrap(), data);
    // Read through the chat's files the place lists its own, and nothing above it or beside the chat; a save through it writes
    // nothing (the files contract's rule, held by its own tests, seen here at a place's link).
    let node = said["node_id"].as_str().unwrap().to_string();
    assert_eq!(listed_at(&chat, &node), Ok(vec![format!("{node}/frames.txt")]));
    for spelled in [format!("{node}/../../.."), format!("{node}/.."), "files:/etc".to_string()] {
        assert!(listed_at(&chat, &spelled).is_err(), "{spelled}");
    }
    assert!(files.write(&format!("{node}/notes.txt"), b"x").is_err());
    assert_eq!((standing(&data), standing(&other), standing(&beside)), outside, "nothing outside the chat's folder is written");
}

/// A folder that does not answer within its bound is said to be slow, and nothing is waited for past it: the look is held,
/// with a bound of its own.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_that_does_not_answer_within_its_bound_is_slow() {
    let ((_a, home), (_b, data)) = (scratch(), scratch());
    // An id only this test's arrival carries at the hold point.
    let id = 0x5107;
    let (_server, _dir, service) = placed(vec![place(id, NODE_A, "folder", "data", data.to_str().unwrap(), "")]).await;
    let rows = Workspaces::new();
    chat_in(&rows, &home, NODE_A);
    let arm = sot_platform::test_hold::Holds::here().arm("shared.open_place.folder").key(pid(id)).hold(1);
    let shown = Shown::of(&json!({ "place": on_its_row(&service, id).await })).unwrap();
    let said = service.open_place(shown, None, &rows, Duration::from_millis(50)).await.ok();
    assert_eq!(said, Some(shut("slow")));
    arm.reached_async(0).await;
    assert_eq!(standing(&home), vec![], "nothing was made while the folder did not answer");
    arm.release(0);
}

/// `git` is asked for a repository's checkout alone, and neither it nor the look at a place's folder holds the store: while
/// each is held, the tree is read, and with `git` held a folder's place opens.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn git_is_asked_for_a_repository_alone_and_no_wait_of_an_open_holds_the_store() {
    let ((_a, home), (_b, data)) = (scratch(), scratch());
    let widget = checkout("https://forge.example/acme/widget.git");
    // An id only this test's arrival carries at the hold point.
    let held = 0x5108;
    let (_server, _dir, service) = placed(vec![
        place(1, NODE_A, "folder", "data", data.to_str().unwrap(), ""),
        place(2, NODE_A, "repository", "", "forge.example/acme/widget", ""),
        place(held, NODE_A, "folder", "results", data.to_str().unwrap(), ""),
    ])
    .await;
    let rows = Arc::new(Workspaces::new());
    chat_in(&rows, &home, NODE_A);
    let works = row_in(&rows, "widget", widget.path());
    let holds = sot_platform::test_hold::Holds::here();
    for (point, key, n) in [("shared.suggest.folder", works.workspace_id.clone(), 2), ("shared.open_place.folder", pid(held), held)] {
        let arm = holds.arm(point).key(&key).hold(1);
        let (its_service, its_rows) = (service.clone(), rows.clone());
        let waits = tokio::spawn(async move { open_it(&its_service, &its_rows, n).await });
        arm.reached_async(0).await;
        assert!(tree(&service, json!({})).await["nodes"].is_object(), "the store is held at {point}");
        assert_eq!(open_it(&service, &rows, 1).await["opened"], json!(true), "a folder's place waits at {point}");
        assert!(!waits.is_finished(), "the open went past {point}");
        arm.release(0);
        assert_eq!(waits.await.unwrap()["opened"], json!(true), "{point}");
    }
}

/// A link stays in the chat's folder when its pointer has ended, and the next open of a place whose folder changed replaces
/// it; nothing about either goes to the server.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_stays_after_its_pointer_ends_and_one_whose_folder_changed_is_replaced_at_the_next_open() {
    let ((_a, home), (_b, data)) = (scratch(), scratch());
    // Two folders of one name, so the place keeps its link's name when its address changes from one to the other.
    let folders = ["one/run", "two/run"].map(|f| data.join(f));
    folders.iter().for_each(|f| std::fs::create_dir_all(f).unwrap());
    let first = place(1, NODE_A, "folder", "data", folders[0].to_str().unwrap(), "");
    let moved = place(1, NODE_A, "folder", "data", folders[1].to_str().unwrap(), "");
    let mut ended = moved.clone();
    ended["fields"]["state"] = json!("ended");
    // Each step the test takes lets the server's held read answer with one more record.
    let step = Arc::new(AtomicUsize::new(0));
    let (shown, whole) = (step.clone(), whole_with(vec![node(NODE_A, "project", "Atlas", None), first]));
    let server = fake(move |seen| match (seen.path.as_str(), seen.body["since"].as_str()) {
        ("/v1/read", None) => Some((200, whole.clone())),
        ("/v1/read", Some("s1")) if shown.load(Ordering::SeqCst) >= 1 => Some((200, json!({ "since": "s2", "records": [moved] }))),
        ("/v1/read", Some("s2")) if shown.load(Ordering::SeqCst) >= 2 => Some((200, json!({ "since": "s3", "records": [ended] }))),
        ("/v1/read", _) => None,
        _ => normal(seen),
    })
    .await;
    let (_dir, service) = ready(&server).await;
    let rows = Workspaces::new();
    chat_in(&rows, &home, NODE_A);
    let link = home.join("data/run-00000001");
    assert_eq!(open_it(&service, &rows, 1).await["folder"], json!(folders[0]));
    assert_eq!(std::fs::read_link(&link).unwrap(), folders[0]);
    step.store(1, Ordering::SeqCst);
    until("the pointer's new address", async || tree(&service, json!({})).await["nodes"][NODE_A]["places"][0]["address"] == json!(folders[1])).await;
    assert_eq!(std::fs::read_link(&link).unwrap(), folders[0], "nothing moves the link but an open");
    assert_eq!(open_it(&service, &rows, 1).await["folder"], json!(folders[1]));
    assert_eq!(std::fs::read_link(&link).unwrap(), folders[1]);
    step.store(2, Ordering::SeqCst);
    until("the pointer's end", async || tree(&service, json!({})).await["nodes"][NODE_A].get("places").is_none()).await;
    assert_eq!(open_it(&service, &rows, 1).await, shut("not_listed"));
    assert_eq!(std::fs::read_link(&link).unwrap(), folders[1], "the link stays");
    assert_eq!(server.count("/v1/change"), 0);
}
