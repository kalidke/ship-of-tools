use super::*;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use serde_json::json;
use verbs::RowRef;

/// Admission happens before every capability closure, including the read-only states verb.
#[tokio::test]
async fn a_refused_page_request_calls_no_capability_and_sends_no_command() {
    let root = tempfile::tempdir().unwrap();
    const OWNER: u64 = 8_000_000_051;
    let nonce = set_root(OWNER, Site::plain(root.path().to_path_buf())).unwrap();
    let (reads, lookups, windows) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (fe, mut commands) = tokio::sync::broadcast::channel(16);
    let (r, l, w) = (reads.clone(), lookups.clone(), windows.clone());
    let verbs = Arc::new(PageVerbs::new(
        Arc::new(move || { r.fetch_add(1, SeqCst); Ok(Vec::new()) }),
        Arc::new(move |_| {
            l.fetch_add(1, SeqCst);
            Ok(RowRef { workspace_id: "row".into(), project_root: PathBuf::new(), page: String::new() })
        }),
        Arc::new(move |owner| {
            assert_eq!(owner, OWNER);
            w.fetch_add(1, SeqCst);
            Some(crate::clients::ActiveFrontend { serial: 42, handle: "fe@test".into() })
        }),
        fe,
    ));
    let listener = crate::pages::bind_page_listener(0).unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "page-test", move |stream| {
        let verbs = verbs.clone();
        async move { handle_conn(stream, ServeMode::Prefix, verbs).await.expect("page connection"); }
    }));
    let send = |path: String, headers: String, body: String| async move {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(format!("POST {path} HTTP/1.1\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        let mut bytes = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut bytes)).await.unwrap().unwrap();
        let text = String::from_utf8(bytes).unwrap();
        text.split_whitespace().nth(1).unwrap().parse::<u16>().unwrap()
    };
    let own = format!("Host: {addr}\r\nOrigin: http://{addr}\r\n");
    let states = json!({"verb": "states"}).to_string();
    assert_eq!(send(format!("/{nonce}/no-file-needed"), own.clone(), states.clone()).await, 200);
    assert_eq!(reads.load(SeqCst), 1);
    for verb in ["states", "goto"] {
        let body = json!({"verb": verb, "handle": "handle"}).to_string();
        assert_eq!(send("/unknown/".into(), own.clone(), body.clone()).await, 404);
        for headers in [
            format!("Host: {addr}\r\n"),
            format!("Host: {addr}\r\nOrigin: null\r\n"),
            format!("Host: {addr}\r\nOrigin: http://127.0.0.1:{}\r\n", if addr.port() == 1 { 2 } else { 1 }),
            format!("{own}Origin: http://{addr}\r\n"),
        ] {
            assert_eq!(send(format!("/{nonce}/"), headers, body.clone()).await, 403);
        }
        // No Host, or two, is refused before the Origin is read.
        for headers in [format!("Origin: http://{addr}\r\n"), format!("{own}Host: {addr}\r\n")] {
            assert_eq!(send(format!("/{nonce}/"), headers, body.clone()).await, 421);
        }
    }
    assert_eq!(reads.load(SeqCst), 1);
    assert_eq!(lookups.load(SeqCst), 0);
    assert_eq!(windows.load(SeqCst), 0);
    assert!(commands.try_recv().is_err());
    let body = json!({"verb": "goto", "handle": "handle"}).to_string();
    assert_eq!(send(format!("/{nonce}/"), own, body).await, 202);
    let command = commands.try_recv().expect("the admitted command");
    assert_eq!(command.target_serial, Some(42));
    assert_eq!(command.args, json!({"workspace": "row"}));
    assert_eq!(lookups.load(SeqCst), 1);
    assert_eq!(windows.load(SeqCst), 1);
    remove_root(OWNER);
}

#[tokio::test]
async fn a_failed_page_read_is_a_json_error_and_the_connection_stays() {
    let root = tempfile::tempdir().unwrap();
    const OWNER: u64 = 8_000_000_052;
    let nonce = set_root(OWNER, Site::plain(root.path().to_path_buf())).unwrap();
    let (fe, mut commands) = tokio::sync::broadcast::channel(16);
    let calls = AtomicUsize::new(0);
    let verbs = Arc::new(PageVerbs::new(
        Arc::new(move || {
            if calls.fetch_add(1, SeqCst) == 0 { panic!("fixture read failed"); }
            Ok(Vec::new())
        }),
        Arc::new(|_| panic!("read must not look up a handle")),
        Arc::new(|_| panic!("read needs no window")),
        fe,
    ));
    let listener = crate::pages::bind_page_listener(0).unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        handle_conn(stream, ServeMode::Prefix, verbs).await.unwrap();
    });
    let mut stream = TcpStream::connect(addr).await.unwrap();
    for status in [500, 200] {
        let body = json!({"verb": "states"}).to_string();
        stream.write_all(format!("POST /{nonce}/ HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        let read = async {
            let mut head = Vec::new();
            let mut byte = [0; 1];
            while !head.ends_with(b"\r\n\r\n") {
                assert_eq!(stream.read(&mut byte).await.unwrap(), 1);
                head.push(byte[0]);
            }
            let head = String::from_utf8(head).unwrap();
            assert_eq!(head.split_whitespace().nth(1).unwrap().parse::<u16>().unwrap(), status);
            assert!(head.contains("Cache-Control: no-store\r\n"));
            let len: usize = head.lines().find_map(|line| line.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
            let mut body = vec![0; len];
            stream.read_exact(&mut body).await.unwrap();
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()
        };
        let answer = tokio::time::timeout(Duration::from_secs(5), read).await.unwrap();
        if status == 500 { assert_eq!(answer["code"], "handler_error"); }
        else { assert_eq!(answer["ok"], true); }
    }
    assert!(commands.try_recv().is_err());
    remove_root(OWNER);
}

#[tokio::test]
async fn an_expired_grant_cannot_finish_a_verb_that_was_already_reading() {
    let (entered, mut started) = tokio::sync::mpsc::channel(1);
    let (release, wait) = std::sync::mpsc::channel();
    let wait = std::sync::Mutex::new(wait);
    let (fe, mut commands) = tokio::sync::broadcast::channel(16);
    let verbs = Arc::new(PageVerbs::new(
        Arc::new(move || {
            entered.try_send(()).unwrap();
            wait.lock().unwrap().recv().unwrap();
            Ok(Vec::new())
        }),
        Arc::new(|_| panic!("states must not look up a handle")),
        Arc::new(|_| panic!("states needs no window")), fe,
    ));
    const OWNER: u64 = 8_000_000_054;
    let root = tempfile::tempdir().unwrap();
    let nonce = set_root(OWNER, Site::plain(root.path().to_path_buf())).unwrap();
    let listener = crate::pages::bind_page_listener(0).unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        handle_conn(stream, ServeMode::Prefix, verbs).await.unwrap();
    });
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let body = "{\"verb\":\"states\"}";
    stream.write_all(format!("POST /{nonce}/ HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
    tokio::time::timeout(Duration::from_secs(3), started.recv()).await.unwrap().unwrap();
    remove_root(OWNER);
    release.send(()).unwrap();
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut bytes)).await.unwrap().unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    assert_eq!(head.split_whitespace().nth(1), Some("403"));
    assert_eq!(serde_json::from_str::<serde_json::Value>(body).unwrap()["code"], "forbidden");
    assert!(commands.try_recv().is_err());
    server.await.unwrap();
}

struct ReleaseWorkers(Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>);
impl Drop for ReleaseWorkers {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap() = true;
        self.0.1.notify_all();
    }
}

async fn budget_post(addr: std::net::SocketAddr, nonce: &str, verb: &str) -> (u16, serde_json::Value) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let body = json!({"verb": verb, "handle": "handle"}).to_string();
    stream.write_all(format!("POST /{nonce}/ HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await.unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    (head.split_whitespace().nth(1).unwrap().parse::<u16>().unwrap(), serde_json::from_str(body).unwrap())
}

async fn budget_file(addr: std::net::SocketAddr, nonce: &str) {
    let mut file = TcpStream::connect(addr).await.unwrap();
    file.write_all(format!("GET /{nonce}/index.html HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(3), file.read_to_end(&mut bytes)).await.expect("files remain available").unwrap();
    let reply = String::from_utf8(bytes).unwrap();
    assert_eq!(reply.split_whitespace().nth(1), Some("200"));
    assert!(reply.ends_with("files still serve"));
}

/// Held actions retain their slots after timeout, while states uses its own budget.
#[tokio::test]
async fn page_work_is_limited_and_a_timeout_keeps_its_slot_until_the_worker_ends() {
    budget_case(false, 8_000_000_053).await;
}

#[tokio::test]
async fn polling_has_its_own_bounded_budget_and_does_not_block_actions() {
    budget_case(true, 8_000_000_055).await;
}

#[tokio::test]
async fn incomplete_bodies_have_a_bounded_budget_that_releases_on_eof() {
    const OWNER: u64 = 8_000_000_056;
    let root = tempfile::tempdir().unwrap();
    let nonce = set_root(OWNER, Site::plain(root.path().to_path_buf())).unwrap();
    let verbs = PageVerbs::empty();
    let listener = crate::pages::bind_page_listener(0).unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "page-body-limit-test", move |stream| {
        let verbs = verbs.clone();
        async move { handle_conn(stream, ServeMode::Prefix, verbs).await.unwrap(); }
    }));
    assert_eq!(budget_post(addr, &nonce, "states").await.0, 200);
    let mut readers = Vec::new();
    for _ in 0..4 {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(format!("POST /{nonce}/ HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Length: 17\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
        readers.push(stream);
    }
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let (status, body) = budget_post(addr, &nonce, "states").await;
            if status == 503 { assert_eq!(body["code"], "server_busy"); break; }
            assert_eq!(status, 200, "{body}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("all four body readers admitted, the fifth refused");
    for mut stream in readers {
        stream.shutdown().await.unwrap();
        let mut reply = Vec::new();
        tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut reply)).await.unwrap().unwrap();
        let reply = String::from_utf8(reply).unwrap();
        assert_eq!(reply.split_whitespace().nth(1), Some("400"));
    }
    assert_eq!(budget_post(addr, &nonce, "states").await.0, 200, "EOF released the body readers");
    remove_root(OWNER);
}

async fn budget_case(states_stalled: bool, owner: u64) {
    use std::sync::{Condvar, Mutex};
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let release = ReleaseWorkers(gate.clone());
    let started = Arc::new(AtomicUsize::new(0));
    let ended = Arc::new(AtomicUsize::new(0));
    let (s, e) = (started.clone(), ended.clone());
    let work = Arc::new(move || {
        s.fetch_add(1, SeqCst);
        let mut released = gate.0.lock().unwrap();
        while !*released { released = gate.1.wait(released).unwrap(); }
        e.fetch_add(1, SeqCst);
    });
    let states_work = work.clone();
    let windows = Arc::new(AtomicUsize::new(0));
    let looked_up = windows.clone();
    let (fe, mut commands) = tokio::sync::broadcast::channel(16);
    let verbs = Arc::new(PageVerbs::new(
        Arc::new(move || {
            if states_stalled { states_work(); }
            Ok(Vec::new())
        }),
        Arc::new(move |_| {
            if !states_stalled { work(); }
            Ok(RowRef { workspace_id: "row".into(), project_root: PathBuf::new(), page: String::new() })
        }),
        Arc::new(move |requested| {
            assert_eq!(requested, owner);
            looked_up.fetch_add(1, SeqCst);
            Some(crate::clients::ActiveFrontend { serial: 42, handle: "fe@test".into() })
        }), fe,
    ));
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "files still serve").unwrap();
    let nonce = set_root(owner, Site::plain(root.path().to_path_buf())).unwrap();
    let listener = crate::pages::bind_page_listener(0).unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "page-limit-test", move |stream| {
        let verbs = verbs.clone();
        async move { handle_conn(stream, ServeMode::Prefix, verbs).await.unwrap(); }
    }));
    // Only a hang meets it: the code of each answer tells a refusal (`server_busy`) from a wait to the handler's own deadline.
    const WAIT: Duration = Duration::from_secs(60);
    let post = |nonce: String, verb: &'static str| async move { budget_post(addr, &nonce, verb).await };
    let (stalled, healthy, success) = if states_stalled { ("states", "goto", 202) } else { ("goto", "states", 200) };
    let requests: Vec<_> = (0..4).map(|_| tokio::spawn(post(nonce.clone(), stalled))).collect();
    tokio::time::timeout(WAIT, async {
        while started.load(SeqCst) != 4 { tokio::time::sleep(Duration::from_millis(10)).await; }
    }).await.expect("four workers admitted");
    let (status, body) = tokio::time::timeout(WAIT, post(nonce.clone(), stalled)).await.expect("excess work refused immediately");
    assert_eq!(status, 503);
    assert_eq!(body["code"], "server_busy");
    let (status, body) = tokio::time::timeout(WAIT, post(nonce.clone(), healthy)).await.expect("the other budget makes progress");
    assert_eq!(status, success, "{body}");
    if states_stalled { commands.try_recv().expect("the healthy goto"); }
    else { assert_eq!(body["rows"], json!([])); }
    budget_file(addr, &nonce).await;
    for request in requests {
        let (status, body) = tokio::time::timeout(WAIT, request).await.expect("handler deadline").unwrap();
        assert_eq!(status, 503);
        assert_eq!(body["code"], "handler_timeout");
    }
    let (status, body) = tokio::time::timeout(WAIT, post(nonce.clone(), stalled)).await.unwrap();
    assert_eq!(status, 503);
    assert_eq!(body["code"], "server_busy", "timed-out blocking work still owns its slots");
    let (status, body) = tokio::time::timeout(WAIT, post(nonce.clone(), healthy)).await.expect("polling and actions stay independent after timeout");
    assert_eq!(status, success, "{body}");
    if states_stalled { commands.try_recv().expect("the second healthy goto"); }
    assert_eq!(started.load(SeqCst), 4);
    drop(release);
    tokio::time::timeout(WAIT, async {
        while ended.load(SeqCst) != 4 { tokio::time::sleep(Duration::from_millis(10)).await; }
    }).await.unwrap();
    assert!(commands.try_recv().is_err(), "timed-out actions send no late command");
    assert_eq!(windows.load(SeqCst), if states_stalled { 2 } else { 0 });
    // The workers may still be dropping their permits after incrementing ended.
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let (status, body) = post(nonce.clone(), stalled).await;
            if status != 503 {
                assert_eq!(status, if states_stalled { 200 } else { 202 }, "{body}");
                break;
            }
            assert_eq!(body["code"], "server_busy");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("finished workers release their slots");
    if !states_stalled { assert_eq!(commands.try_recv().unwrap().target_serial, Some(42)); }
    remove_root(owner);
}

/// A grant with a reply scope types through rows' direct delivery and answers its receipt, with no window; a row scope
/// answers only its own row, and `states` carries the scope and the receipts.
#[tokio::test]
async fn a_scoped_reply_is_delivered_directly_and_a_row_scope_answers_only_its_row() {
    let log = sot_platform::test_log::capture();
    let root = tempfile::tempdir().unwrap();
    const OWNER: u64 = 8_000_000_077;
    let site = || Site::plain(root.path().to_path_buf());
    let row_nonce = set_root_scoped(OWNER, site(), "index.html", ReplyScope::Row { workspace_id: "row".into() }, false).unwrap();
    let all_nonce = set_root_scoped(OWNER, site(), "index.html", ReplyScope::All, false).unwrap();
    let delivered = Arc::new(std::sync::Mutex::new(Vec::new()));
    let d = delivered.clone();
    let verbs = Arc::new(PageVerbs::new(
        Arc::new(|| Ok(Vec::new())),
        Arc::new(|handle| Ok(RowRef {
            workspace_id: if handle == "mine" { "row".into() } else { "other".into() },
            project_root: PathBuf::new(), page: String::new(),
        })),
        Arc::new(|_| None),
        tokio::sync::broadcast::channel(16).0,
    ).with_direct(
        Arc::new(move |ws: String, handle: String, line: String, id: String, _| -> verbs::DirectReply {
            d.lock().unwrap().push((ws.clone(), line));
            Box::pin(async move { Ok(json!({"request_id": id, "workspace_id": ws, "handle": handle, "outcome": "refused", "detail": "draft: cursor not at the prompt; the box holds \"hunter two\""})) })
        }),
        Arc::new(|| json!([{"request_id": "r1", "outcome": "sent"}])),
    ));
    let listener = crate::pages::bind_page_listener(0).unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "page-test", move |stream| {
        let verbs = verbs.clone();
        async move { handle_conn(stream, ServeMode::Rights, verbs).await.expect("page connection"); }
    }));
    let post = |nonce: String, body: serde_json::Value| async move {
        let body = body.to_string();
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(format!("POST /{nonce}/ HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        let mut bytes = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut bytes)).await.unwrap().unwrap();
        let text = String::from_utf8(bytes).unwrap();
        let status = text.split_whitespace().nth(1).unwrap().parse::<u16>().unwrap();
        (status, serde_json::from_str::<serde_json::Value>(text.split("\r\n\r\n").nth(1).unwrap_or("null")).unwrap_or_default())
    };
    let (status, answer) = post(row_nonce.clone(), json!({"verb": "reply", "handle": "theirs", "text": "approve", "request_id": "r0"})).await;
    assert_eq!((status, answer["code"].as_str()), (403, Some("out_of_scope")), "{answer}");
    assert!(delivered.lock().unwrap().is_empty(), "an out-of-scope reply reached delivery");
    let (status, answer) = post(row_nonce.clone(), json!({"verb": "reply", "handle": "mine", "text": "approve", "request_id": "r1"})).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!((answer["receipt"]["request_id"].as_str(), answer["receipt"]["outcome"].as_str()), (Some("r1"), Some("refused")));
    let (status, _) = post(all_nonce, json!({"verb": "reply", "handle": "theirs", "text": "approve"})).await;
    assert_eq!(status, 200);
    let seen = delivered.lock().unwrap().clone();
    assert_eq!(seen.iter().map(|(ws, _)| ws.as_str()).collect::<Vec<_>>(), ["row", "other"]);
    assert!(seen.iter().all(|(_, line)| line.starts_with("[sot-page] ")), "{seen:?}");
    let (status, states) = post(row_nonce, json!({"verb": "states"})).await;
    assert_eq!(status, 200);
    assert_eq!((states["reply_scope"]["scope"].as_str(), states["reply_scope"]["workspace_id"].as_str()), (Some("row"), Some("row")));
    assert_eq!(states["replies"][0]["outcome"], "sent");
    // Each reply left one line with its handle, its request's id and what became of it, the refusal here and the receipt, and no word of the reply or of
    // what the receipt tells the page.
    let text = log.text();
    assert!(text.contains("page reply answered") && text.contains("handle=\"theirs\""), "{text}");
    assert!(text.contains("request=\"r0\" became=\"out_of_scope\""), "a reply refused before its delivery has no id: {text}");
    assert!(text.contains("handle=\"mine\"") && text.contains("became=\"refused\"") && text.contains("request=\"r1\""), "{text}");
    assert!(!text.contains("hunter two") && !text.contains("approve"), "{text}");
    remove_root(OWNER);
}

/// The rights listener over `verbs`, where a grant with a right is found.
async fn serve_posts(verbs: Arc<PageVerbs>) -> std::net::SocketAddr {
    serve_posts_in(verbs, ServeMode::Rights).await
}

/// The plain listener over `verbs`, where a grant with neither right is found.
async fn serve_plain_posts(verbs: Arc<PageVerbs>) -> std::net::SocketAddr {
    serve_posts_in(verbs, ServeMode::Prefix).await
}

async fn serve_posts_in(verbs: Arc<PageVerbs>, mode: ServeMode) -> std::net::SocketAddr {
    let listener = crate::pages::bind_page_listener(0).unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "page-shared-test", move |stream| {
        let verbs = verbs.clone();
        async move { handle_conn(stream, mode, verbs).await.expect("page connection"); }
    }));
    addr
}

async fn post_raw(addr: std::net::SocketAddr, nonce: &str, body: &str) -> (u16, serde_json::Value) {
    post_declared(addr, nonce, body.len(), body).await
}

/// A post that declares `length` bytes and sends `body`: a refusal for the length alone is answered unread, so a test of
/// one sends the head only, as the cap's other tests do.
async fn post_declared(addr: std::net::SocketAddr, nonce: &str, length: usize, body: &str) -> (u16, serde_json::Value) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(format!("POST /{nonce}/index.html HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}").as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(8), stream.read_to_end(&mut bytes)).await.unwrap().unwrap();
    let text = String::from_utf8(bytes).unwrap();
    (text.split_whitespace().nth(1).unwrap().parse().unwrap(), serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("null")).unwrap_or_default())
}

async fn post_json(addr: std::net::SocketAddr, nonce: &str, body: serde_json::Value) -> (u16, serde_json::Value) {
    post_raw(addr, nonce, &body.to_string()).await
}

/// What the stand-in operations were called with, in order.
type Calls = Arc<std::sync::Mutex<Vec<String>>>;

fn stand_in(calls: &Calls, refusal: Option<(verbs::SharedCode, &'static str)>) -> verbs::SharedOps {
    let refuse = move || refusal.map(|(code, words)| verbs::SharedRefusal { code, words: words.into() });
    let (a, b, c, d) = (calls.clone(), calls.clone(), calls.clone(), calls.clone());
    verbs::SharedOps {
        read: Arc::new(move |after| {
            a.lock().unwrap().push(format!("read {after:?}"));
            refuse().map_or_else(|| Ok(json!({"ok": true, "revision": 17, "after": after})), Err)
        }),
        change: Arc::new(move |sets| {
            b.lock().unwrap().push(format!("change {}", serde_json::Value::Array(sets)));
            refuse().map_or_else(|| Ok(json!({"ok": true, "change_id": "c1", "revision": 18})), Err)
        }),
        dismiss: Arc::new(move |id| {
            c.lock().unwrap().push(format!("dismiss {id}"));
            refuse().map_or_else(|| Ok(json!({"ok": true, "revision": 19})), Err)
        }),
        projects: Arc::new(move |after| {
            d.lock().unwrap().push(format!("projects {after:?}"));
            refuse().map_or_else(|| Ok(json!({"ok": true, "revision": 20, "after": after})), Err)
        }),
    }
}

fn plain_verbs() -> PageVerbs {
    PageVerbs::new(Arc::new(|| Ok(Vec::new())), Arc::new(|_| Err("no row".into())), Arc::new(|_| None), tokio::sync::broadcast::channel(16).0)
}

/// Each shared verb is answered only to a document holding the right, and only once the daemon has the operations.
#[tokio::test]
async fn the_shared_verbs_need_the_right_and_the_operations_and_pass_their_fields() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    const OWNER: u64 = 8_000_000_081;
    let site = || Site::plain(root.path().to_path_buf());
    let ordinary = set_root(OWNER, site()).unwrap();
    let shared = set_root_scoped(OWNER, site(), "index.html", ReplyScope::None, true).unwrap();
    let requests = [
        json!({"verb": "shared.read"}),
        json!({"verb": "shared.projects"}),
        json!({"verb": "shared.change", "sets": [{"kind": "task"}]}),
        json!({"verb": "shared.dismiss", "change_id": "c1"}),
    ];
    let calls: Calls = Arc::default();
    let verbs = Arc::new(plain_verbs().with_shared(stand_in(&calls, None)));
    let (addr, plain) = (serve_posts(verbs.clone()).await, serve_plain_posts(verbs).await);
    for request in &requests {
        let (status, answer) = post_json(plain, &ordinary, request.clone()).await;
        assert_eq!((status, answer["code"].as_str()), (403, Some("no_shared_scope")), "{request}: {answer}");
        assert!(answer["error"].as_str().unwrap().contains("home page") && answer["error"].as_str().unwrap().contains("[home] page"), "{answer}");
        assert!(answer["error"].as_str().unwrap().contains("Projects page"), "both pages that have the right are named: {answer}");
    }
    assert!(calls.lock().unwrap().is_empty(), "a document without the right reached an operation");
    // A daemon without the operations (one that does not serve the shared workspace) answers every verb 409 not_joined, and still 403 to a document without the right.
    let none = Arc::new(plain_verbs());
    let (addr_none, plain_none) = (serve_posts(none.clone()).await, serve_plain_posts(none).await);
    for request in &requests {
        let (status, answer) = post_json(addr_none, &shared, request.clone()).await;
        assert_eq!((status, answer["code"].as_str()), (409, Some("not_joined")), "{request}: {answer}");
        assert_eq!(post_json(plain_none, &ordinary, request.clone()).await.0, 403);
    }
    let (status, answer) = post_json(addr, &shared, json!({"verb": "shared.read"})).await;
    assert_eq!((status, answer["revision"].clone(), answer["after"].clone()), (200, json!(17), json!(null)), "{answer}");
    let (status, answer) = post_json(addr, &shared, json!({"verb": "shared.read", "after": 16})).await;
    assert_eq!((status, answer["after"].clone()), (200, json!(16)), "{answer}");
    let sets = json!([{"kind": "task", "id": "a", "field": "title", "expected": null, "value": "Fit"}]);
    let (status, answer) = post_json(addr, &shared, json!({"verb": "shared.change", "sets": sets})).await;
    assert_eq!((status, answer["change_id"].as_str()), (200, Some("c1")), "{answer}");
    let (status, answer) = post_json(addr, &shared, json!({"verb": "shared.dismiss", "change_id": "c1"})).await;
    assert_eq!((status, answer["revision"].clone()), (200, json!(19)), "{answer}");
    assert_eq!(calls.lock().unwrap().clone(), ["read None", "read Some(16)", &format!("change {sets}"), "dismiss c1"]);
    // A request the pages layer can see is wrong calls nothing.
    calls.lock().unwrap().clear();
    for (request, code) in [
        (json!({"verb": "shared.dismiss"}), "bad_request"),
        (json!({"verb": "shared.dismiss", "change_id": ""}), "bad_request"),
        (json!({"verb": "shared.read", "after": "17"}), "bad_request"),
        (json!({"verb": "shared.change"}), "bad_change"),
        (json!({"verb": "shared.change", "sets": "x"}), "bad_change"),
    ] {
        let (status, answer) = post_json(addr, &shared, request.clone()).await;
        assert_eq!((status, answer["code"].as_str()), (400, Some(code)), "{request}: {answer}");
    }
    assert!(calls.lock().unwrap().is_empty(), "a malformed request reached an operation");
    remove_root(OWNER);
}

/// The operations' refusal codes become the statuses the page was promised, with the operation's words. The codes are a
/// closed set, so no other code can reach a page.
#[tokio::test]
async fn a_refusal_from_a_shared_operation_keeps_its_code_and_words_and_takes_its_status() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    const OWNER: u64 = 8_000_000_082;
    let shared = set_root_scoped(OWNER, Site::plain(root.path().to_path_buf()), "index.html", ReplyScope::None, true).unwrap();
    use verbs::SharedCode::*;
    for (refusal, code, status) in [(BadChange, "bad_change", 400), (NotJoined, "not_joined", 409), (OutboxFull, "outbox_full", 409), (BadRequest, "bad_request", 400), (Fault, "handler_error", 500)] {
        let calls: Calls = Arc::default();
        let addr = serve_posts(Arc::new(plain_verbs().with_shared(stand_in(&calls, Some((refusal, "words of the operation")))))).await;
        for request in [json!({"verb": "shared.read"}), json!({"verb": "shared.projects"}), json!({"verb": "shared.change", "sets": []}), json!({"verb": "shared.dismiss", "change_id": "c"})] {
            let (got, answer) = post_json(addr, &shared, request.clone()).await;
            assert_eq!((got, answer["code"].as_str(), answer["error"].as_str()), (status, Some(code), Some("words of the operation")), "{request}");
        }
    }
    remove_root(OWNER);
}

/// A shared document may post 64 KiB, any other 4 KiB; the cap is chosen before the verb is known.
#[tokio::test]
async fn a_shared_document_may_post_64_kib_and_any_other_only_4_kib() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    const OWNER: u64 = 8_000_000_083;
    let site = || Site::plain(root.path().to_path_buf());
    let ordinary = set_root(OWNER, site()).unwrap();
    let shared = set_root_scoped(OWNER, site(), "index.html", ReplyScope::None, true).unwrap();
    let calls: Calls = Arc::default();
    let verbs = Arc::new(plain_verbs().with_shared(stand_in(&calls, None)));
    let (addr, plain) = (serve_posts(verbs.clone()).await, serve_plain_posts(verbs).await);
    let padded = |verb: &str, total: usize| {
        let head = format!("{{\"verb\":\"{verb}\"}}");
        format!("{head}{}", " ".repeat(total - head.len()))
    };
    let sets = |total: usize| {
        // One set whose value is a list of 15 strings of 4 KiB, then padding to the exact size.
        let value: Vec<String> = (0..15).map(|_| "v".repeat(4096)).collect();
        let head = format!("{{\"verb\":\"shared.change\",\"sets\":[{{\"kind\":\"task\",\"value\":{}}}]}}", json!(value));
        format!("{head}{}", " ".repeat(total - head.len()))
    };
    for (at, nonce) in [(plain, &ordinary), (addr, &shared)] {
        assert_eq!(post_raw(at, nonce, &padded("states", 4096)).await.0, 200, "4 KiB passes both");
    }
    let (status, answer) = post_raw(addr, &shared, &sets(64 * 1024)).await;
    assert_eq!(status, 200, "a 64 KiB change from a shared document: {answer}");
    assert!(calls.lock().unwrap().last().is_some_and(|c| c.starts_with("change ")));
    let (status, answer) = post_declared(plain, &ordinary, 64 * 1024, "").await;
    assert_eq!((status, answer["code"].as_str()), (413, Some("body_too_large")), "{answer}");
    let (status, answer) = post_declared(addr, &shared, 64 * 1024 + 1, "").await;
    assert_eq!((status, answer["code"].as_str()), (413, Some("body_too_large")), "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("64 KiB"), "{answer}");
    // With no operations to answer, a shared document gets the ordinary cap too.
    let addr_none = serve_posts(Arc::new(plain_verbs())).await;
    assert_eq!(post_declared(addr_none, &shared, 4097, "").await.0, 413);
    remove_root(OWNER);
}

/// Changes and dismissals share the action slots and reads the polling slots: four stalled calls of one class leave the
/// other class answering, and a fifth of the stalled class is refused.
#[tokio::test]
async fn stalled_shared_changes_do_not_stop_reads_and_stalled_reads_do_not_stop_changes() {
    for (reads_stalled, owner) in [(false, 8_000_000_084), (true, 8_000_000_085)] {
        use std::sync::{Condvar, Mutex};
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let _release = ReleaseWorkers(gate.clone());
        let started = Arc::new(AtomicUsize::new(0));
        let s = started.clone();
        let stall = Arc::new(move || {
            s.fetch_add(1, SeqCst);
            let mut released = gate.0.lock().unwrap();
            while !*released { released = gate.1.wait(released).unwrap(); }
        });
        let (read_stall, change_stall) = (stall.clone(), stall);
        let ops = verbs::SharedOps {
            read: Arc::new(move |_| { if reads_stalled { read_stall(); } Ok(json!({"ok": true})) }),
            change: Arc::new(move |_| { if !reads_stalled { change_stall(); } Ok(json!({"ok": true})) }),
            dismiss: Arc::new(|_| Ok(json!({"ok": true}))),
            projects: Arc::new(|_| Ok(json!({"ok": true}))),
        };
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
        let shared = set_root_scoped(owner, Site::plain(root.path().to_path_buf()), "index.html", ReplyScope::None, true).unwrap();
        let addr = serve_posts(Arc::new(plain_verbs().with_shared(ops))).await;
        let read = json!({"verb": "shared.read"});
        let change = json!({"verb": "shared.change", "sets": []});
        let (stalled, healthy) = if reads_stalled { (read, change) } else { (change, read) };
        let requests: Vec<_> = (0..4).map(|_| {
            let (nonce, request) = (shared.clone(), stalled.clone());
            tokio::spawn(async move { post_json(addr, &nonce, request).await })
        }).collect();
        tokio::time::timeout(Duration::from_secs(3), async {
            while started.load(SeqCst) != 4 { tokio::time::sleep(Duration::from_millis(10)).await; }
        }).await.expect("four stalled calls admitted");
        let (status, answer) = tokio::time::timeout(Duration::from_secs(1), post_json(addr, &shared, stalled.clone())).await.expect("refused at once");
        assert_eq!((status, answer["code"].as_str()), (503, Some("server_busy")), "{answer}");
        let (status, answer) = tokio::time::timeout(Duration::from_secs(1), post_json(addr, &shared, healthy)).await.expect("the other class answers");
        assert_eq!(status, 200, "{answer}");
        // A dismissal is an action as a change is.
        let dismissed = post_json(addr, &shared, json!({"verb": "shared.dismiss", "change_id": "c"})).await;
        assert_eq!(dismissed.0, if reads_stalled { 200 } else { 503 }, "{}", dismissed.1);
        for request in requests {
            let (status, answer) = tokio::time::timeout(Duration::from_secs(7), request).await.expect("handler deadline").unwrap();
            assert_eq!((status, answer["code"].as_str()), (503, Some("handler_timeout")), "{answer}");
        }
        remove_root(owner);
    }
}

/// A change or a dismissal the operation made is answered with its outcome even when the grant ended while it ran, as a
/// reply is; a read is not answered to a grant that ended.
#[tokio::test]
async fn a_grant_that_ends_during_a_shared_operation_hears_a_change_but_not_a_read() {
    const OWNER: u64 = 8_000_000_086;
    let made = Arc::new(AtomicUsize::new(0));
    let ends = |made: &Arc<AtomicUsize>| { let made = made.clone(); move || { remove_root(OWNER); made.fetch_add(1, SeqCst); Ok(json!({"ok": true})) } };
    let (read, change, dismiss) = (ends(&made), ends(&made), ends(&made));
    let ops = verbs::SharedOps {
        read: Arc::new(move |_| read()),
        change: Arc::new(move |_| change()),
        dismiss: Arc::new(move |_| dismiss()),
        projects: Arc::new(|_| Ok(json!({"ok": true}))),
    };
    let addr = serve_posts(Arc::new(plain_verbs().with_shared(ops))).await;
    for (request, status, code) in [
        (json!({"verb": "shared.change", "sets": []}), 200, None),
        (json!({"verb": "shared.dismiss", "change_id": "c"}), 200, None),
        (json!({"verb": "shared.read"}), 403, Some("forbidden")),
    ] {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
        let shared = set_root_scoped(OWNER, Site::plain(root.path().to_path_buf()), "index.html", ReplyScope::None, true).unwrap();
        let before = made.load(SeqCst);
        let (got, answer) = post_json(addr, &shared, request.clone()).await;
        assert_eq!((got, answer["code"].as_str()), (status, code), "{request}: {answer}");
        assert_eq!(made.load(SeqCst), before + 1, "{request}: the operation ran");
    }
    remove_root(OWNER);
}

/// A change or a dismissal past its deadline says it may still have been made and where to look; a page that took the
/// 503 for "try again" would send a change twice.
#[tokio::test]
async fn a_shared_change_past_its_deadline_says_it_may_still_be_made() {
    use std::sync::{Condvar, Mutex};
    const OWNER: u64 = 8_000_000_087;
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let _release = ReleaseWorkers(gate.clone());
    let stall = Arc::new(move || {
        let mut released = gate.0.lock().unwrap();
        while !*released { released = gate.1.wait(released).unwrap(); }
    });
    let (c, d) = (stall.clone(), stall);
    let ops = verbs::SharedOps {
        read: Arc::new(|_| Ok(json!({"ok": true}))),
        change: Arc::new(move |_| { c(); Ok(json!({"ok": true})) }),
        dismiss: Arc::new(move |_| { d(); Ok(json!({"ok": true})) }),
        projects: Arc::new(|_| Ok(json!({"ok": true}))),
    };
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    let shared = set_root_scoped(OWNER, Site::plain(root.path().to_path_buf()), "index.html", ReplyScope::None, true).unwrap();
    let addr = serve_posts(Arc::new(plain_verbs().with_shared(ops))).await;
    let (change, dismiss) = tokio::join!(
        post_json(addr, &shared, json!({"verb": "shared.change", "sets": []})),
        post_json(addr, &shared, json!({"verb": "shared.dismiss", "change_id": "c"})),
    );
    for (status, answer) in [change, dismiss] {
        assert_eq!((status, answer["code"].as_str()), (503, Some("handler_timeout")), "{answer}");
        let words = answer["error"].as_str().unwrap();
        assert!(words.contains("may still") && words.contains("waiting") && words.contains("refused") && !words.contains("direct reply"), "{words}");
    }
    remove_root(OWNER);
}

/// Only a reply waits the longer deadline: on a grant that has a reply scope a stalled shared read and a stalled
/// `states` answer at the five seconds, and a reply that takes six still answers.
#[tokio::test]
async fn only_a_reply_gets_the_longer_deadline_on_a_grant_with_a_reply_scope() {
    use std::sync::{Condvar, Mutex};
    const OWNER: u64 = 8_000_000_088;
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let _release = ReleaseWorkers(gate.clone());
    let (stall_read, stall_states) = (gate.clone(), gate);
    let stall = |gate: Arc<(Mutex<bool>, Condvar)>| move || {
        let mut released = gate.0.lock().unwrap();
        while !*released { released = gate.1.wait(released).unwrap(); }
    };
    let (stall_read, stall_states) = (stall(stall_read), stall(stall_states));
    let ops = verbs::SharedOps {
        read: Arc::new(move |_| { stall_read(); Ok(json!({"ok": true})) }),
        change: Arc::new(|_| Ok(json!({"ok": true}))),
        dismiss: Arc::new(|_| Ok(json!({"ok": true}))),
        projects: Arc::new(|_| Ok(json!({"ok": true}))),
    };
    let verbs = PageVerbs::new(
        Arc::new(move || { stall_states(); Ok(Vec::new()) }),
        Arc::new(|_| Ok(RowRef { workspace_id: "row".into(), project_root: PathBuf::new(), page: String::new() })),
        Arc::new(|_| None),
        tokio::sync::broadcast::channel(16).0,
    ).with_direct(
        Arc::new(|_, _, _, id: String, _| -> verbs::DirectReply {
            Box::pin(async move { tokio::time::sleep(Duration::from_secs(6)).await; Ok(json!({"request_id": id, "outcome": "sent"})) })
        }),
        Arc::new(|| json!([])),
    ).with_shared(ops);
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    let nonce = set_root_scoped(OWNER, Site::plain(root.path().to_path_buf()), "index.html", ReplyScope::All, true).unwrap();
    let addr = serve_posts(Arc::new(verbs)).await;
    let (read, states, reply) = tokio::join!(
        post_json(addr, &nonce, json!({"verb": "shared.read"})),
        post_json(addr, &nonce, json!({"verb": "states"})),
        post_json(addr, &nonce, json!({"verb": "reply", "handle": "h", "text": "approve"})),
    );
    // The answer names the deadline it met: a clock here would measure the computer's load too.
    for (status, answer) in [read, states] {
        assert_eq!((status, answer["code"].as_str()), (503, Some("handler_timeout")), "{answer}");
        assert!(answer["error"].as_str().unwrap().contains(" 5 s"), "{answer}");
    }
    assert_eq!(reply.0, 200, "{}", reply.1);
    remove_root(OWNER);
}

/// `select` is answered only to a document holding the shared right, whether or not the daemon has the shared operations,
/// and only for well-formed fields; a refused one sends no command. An absent node is sent as `""` and an absent open as
/// `false`, and a null is as absent.
#[tokio::test]
async fn a_select_needs_the_shared_right_and_well_formed_fields() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    const OWNER: u64 = 8_000_000_091;
    let site = || Site::plain(root.path().to_path_buf());
    let ordinary = set_root(OWNER, site()).unwrap();
    let shared = set_root_scoped(OWNER, site(), "index.html", ReplyScope::None, true).unwrap();
    let (fe, mut commands) = tokio::sync::broadcast::channel(16);
    let verbs = Arc::new(PageVerbs::new(
        Arc::new(|| Ok(Vec::new())), Arc::new(|_| Err("no row".into())),
        Arc::new(|_| Some(crate::clients::ActiveFrontend { serial: 42, handle: "fe@test".into() })), fe));
    let (addr, plain) = (serve_posts(verbs.clone()).await, serve_plain_posts(verbs).await);
    let (status, answer) = post_json(plain, &ordinary, json!({"verb": "select", "node": "n1", "open": true})).await;
    assert_eq!((status, answer["code"].as_str()), (403, Some("no_shared_scope")), "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("[home] page"), "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("Projects page"), "both pages that have the right are named: {answer}");
    assert!(commands.try_recv().is_err(), "a document without the right sent a command");
    for (request, words) in [
        (json!({"verb": "select", "node": 7}), "node"),
        (json!({"verb": "select", "node": ["n1"]}), "node"),
        (json!({"verb": "select", "node": "n1", "open": "yes"}), "open"),
        (json!({"verb": "select", "open": 1}), "open"),
    ] {
        let (status, answer) = post_json(addr, &shared, request.clone()).await;
        assert_eq!((status, answer["code"].as_str()), (400, Some("bad_request")), "{request}: {answer}");
        assert!(answer["error"].as_str().unwrap().contains(words), "the words name the field: {answer}");
        assert!(commands.try_recv().is_err(), "{request}: a malformed select sent a command");
    }
    for (request, node, open) in [
        (json!({"verb": "select", "node": "n1", "open": true}), "n1", true),
        (json!({"verb": "select", "node": "n1"}), "n1", false),
        (json!({"verb": "select"}), "", false),
        (json!({"verb": "select", "node": null, "open": null}), "", false),
        (json!({"verb": "select", "open": true}), "", true),
    ] {
        let (status, answer) = post_json(addr, &shared, request.clone()).await;
        assert_eq!((status, answer["ok"].clone()), (202, json!(true)), "{request}: {answer}");
        let sent = commands.try_recv().expect("the command");
        assert_eq!((sent.cmd.as_str(), sent.args.clone(), sent.target_serial, sent.target.as_deref()), ("projects_select", json!({"node": node, "open": open}), Some(42), Some("fe@test")), "{request}");
    }
    remove_root(OWNER);
}

/// `select` and `shared.projects` answer as `goto` does when the grant's window is away: 503 `window_gone` for the first,
/// and nothing of the second needs a window.
#[tokio::test]
async fn a_select_with_no_window_is_window_gone() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    const OWNER: u64 = 8_000_000_092;
    let shared = set_root_scoped(OWNER, Site::plain(root.path().to_path_buf()), "index.html", ReplyScope::None, true).unwrap();
    let addr = serve_posts(Arc::new(plain_verbs())).await;
    let (status, answer) = post_json(addr, &shared, json!({"verb": "select", "node": "n1"})).await;
    assert_eq!((status, answer["code"].as_str()), (503, Some("window_gone")), "{answer}");
    remove_root(OWNER);
}

/// `shared.projects` is answered only to a document holding the right, passes `after` as `shared.read` does, refuses a
/// malformed one before the operation, and takes a polling slot: four stalled calls leave a change answering and refuse a
/// fifth, as four stalled reads do.
#[tokio::test]
async fn the_shared_projects_verb_passes_after_and_takes_a_polling_slot() {
    use std::sync::{Condvar, Mutex};
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    const OWNER: u64 = 8_000_000_095;
    let site = || Site::plain(root.path().to_path_buf());
    let ordinary = set_root(OWNER, site()).unwrap();
    let shared = set_root_scoped(OWNER, site(), "index.html", ReplyScope::None, true).unwrap();
    let calls: Calls = Arc::default();
    let verbs = Arc::new(plain_verbs().with_shared(stand_in(&calls, None)));
    let (addr, plain) = (serve_posts(verbs.clone()).await, serve_plain_posts(verbs).await);
    let (status, answer) = post_json(plain, &ordinary, json!({"verb": "shared.projects"})).await;
    assert_eq!((status, answer["code"].as_str()), (403, Some("no_shared_scope")), "{answer}");
    assert!(calls.lock().unwrap().is_empty(), "a document without the right reached the operation");
    for (request, after) in [(json!({"verb": "shared.projects"}), None), (json!({"verb": "shared.projects", "after": null}), None), (json!({"verb": "shared.projects", "after": 16}), Some(16))] {
        let (status, answer) = post_json(addr, &shared, request.clone()).await;
        assert_eq!((status, answer["revision"].clone(), answer["after"].clone()), (200, json!(20), json!(after)), "{request}: {answer}");
    }
    assert_eq!(calls.lock().unwrap().clone(), ["projects None", "projects None", "projects Some(16)"]);
    calls.lock().unwrap().clear();
    for after in [json!("17"), json!(-1), json!(1.5)] {
        let (status, answer) = post_json(addr, &shared, json!({"verb": "shared.projects", "after": after})).await;
        assert_eq!((status, answer["code"].as_str()), (400, Some("bad_request")), "{after}: {answer}");
    }
    assert!(calls.lock().unwrap().is_empty(), "a malformed request reached the operation");
    // The polling slots: four stalled projects reads, a fifth refused, a change still answered.
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let _release = ReleaseWorkers(gate.clone());
    let started = Arc::new(AtomicUsize::new(0));
    let s = started.clone();
    let ops = verbs::SharedOps {
        read: Arc::new(|_| Ok(json!({"ok": true}))),
        change: Arc::new(|_| Ok(json!({"ok": true}))),
        dismiss: Arc::new(|_| Ok(json!({"ok": true}))),
        projects: Arc::new(move |_| {
            s.fetch_add(1, SeqCst);
            let mut released = gate.0.lock().unwrap();
            while !*released { released = gate.1.wait(released).unwrap(); }
            Ok(json!({"ok": true}))
        }),
    };
    let addr = serve_posts(Arc::new(plain_verbs().with_shared(ops))).await;
    let requests: Vec<_> = (0..4).map(|_| { let nonce = shared.clone(); tokio::spawn(async move { post_json(addr, &nonce, json!({"verb": "shared.projects"})).await }) }).collect();
    tokio::time::timeout(Duration::from_secs(3), async {
        while started.load(SeqCst) != 4 { tokio::time::sleep(Duration::from_millis(10)).await; }
    }).await.expect("four stalled calls admitted");
    let (status, answer) = tokio::time::timeout(Duration::from_secs(1), post_json(addr, &shared, json!({"verb": "shared.projects"}))).await.expect("refused at once");
    assert_eq!((status, answer["code"].as_str()), (503, Some("server_busy")), "{answer}");
    let (status, answer) = tokio::time::timeout(Duration::from_secs(1), post_json(addr, &shared, json!({"verb": "shared.change", "sets": []}))).await.expect("a change answers");
    assert_eq!(status, 200, "{answer}");
    for request in requests {
        let (status, answer) = tokio::time::timeout(Duration::from_secs(7), request).await.expect("handler deadline").unwrap();
        assert_eq!((status, answer["code"].as_str()), (503, Some("handler_timeout")), "{answer}");
        assert!(answer["error"].as_str().unwrap().contains("read again"), "{answer}");
    }
    remove_root(OWNER);
}

/// The widgets verbs are answered only to an entry that answers every session. The list names this daemon's computer; one widget comes
/// whole with the address of its page on the caller's own origin, or with why that cannot be shown; and a go to a listed one, of another
/// computer too, is one command to the page's own window.
#[tokio::test]
async fn the_widgets_verbs_are_the_widgets_pages_alone_and_name_the_calling_page() {
    const OWNER: u64 = 8_000_000_211;
    let (root, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    std::fs::write(project.path().join("run.html"), "<p>run</p>").unwrap();
    std::fs::write(project.path().join("fit.png"), "x").unwrap();
    let site = || Site::plain(root.path().to_path_buf());
    let all = set_root_scoped(OWNER, site(), "index.html", ReplyScope::All, false).unwrap();
    let row = set_root_scoped(OWNER, site(), "index.html", ReplyScope::Row { workspace_id: "ws-a".into() }, false).unwrap();
    let shared = set_root_scoped(OWNER, site(), "index.html", ReplyScope::None, true).unwrap();
    let (fe, mut commands) = tokio::sync::broadcast::channel(16);
    let page = |name: &str, page: &str| serde_json::from_value::<sot_protocol::Widget>(json!({"form": "page", "name": name, "label": "", "at": 5, "page": page})).unwrap();
    let session = move |host: &str, row: &str| sot_protocol::SessionWidgets {
        host: host.into(), row: row.into(), handle: String::new(), name: "a".into(), state: "working".into(), widgets: vec![page("run", "run.html"), page("gone", "gone.html"), page("odd", "no-such")], project: None, group: None,
    };
    let folder = project.path().to_path_buf();
    let verbs = Arc::new(PageVerbs::new(
        Arc::new(|| Ok(Vec::new())), Arc::new(|_| Err("no row".into())),
        Arc::new(|_| Some(crate::clients::ActiveFrontend { serial: 42, handle: "fe@test".into() })), fe,
    ).with_widgets(verbs::WidgetOps {
        list: Arc::new(move |owner, shown| { assert_eq!((owner, shown), (OWNER, shown.map(|_| "host-a/ws-a"))); (vec![session("host-a", "ws-a"), session("host-b", "ws-b")], "host-a".into()) }),
        one: Arc::new(move |row, name, page_| {
            if (row, name) == ("ws-a", "run") && !page_ { return Ok(verbs::WidgetFile { widget: page("run", "run.html"), data: json!({}), root: folder.clone(), file: Some("fit.png".into()) }); }
            let file = match name {
                "run" => "run.html", "gone" => "gone.html", "odd" => "no-such", "torn" => return Err(verbs::NoWidget::InAWrite), "out" => return Err(verbs::NoWidget::FolderOut),
                _ => return Err(verbs::NoWidget::NotShown),
            };
            let own = (row == "ws-a").then(|| page(name, file)).ok_or(verbs::NoWidget::NotShown)?;
            Ok(verbs::WidgetFile { widget: own, data: json!({"loss": [1]}), root: folder.clone(), file: file.ends_with(".html").then(|| file.into()) })
        }),
    }));
    let addr = serve_posts(verbs).await;
    let asks = [json!({"verb": "widgets", "shown": "host-a/ws-a"}), json!({"verb": "widget", "row": "ws-a", "name": "run", "page": true}), json!({"verb": "goto", "host": "host-a", "row": "ws-a", "name": "run"})];
    for (nonce, ask) in [&row, &shared].into_iter().flat_map(|nonce| asks.iter().map(move |ask| (nonce, ask))) {
        let (status, answer) = post_json(addr, nonce, ask.clone()).await;
        assert_eq!((status, answer["code"].as_str()), (403, Some("no_widgets_scope")), "{ask}: {answer}");
    }
    let (status, list) = post_json(addr, &all, asks[0].clone()).await;
    assert_eq!((status, &list["host"], &list["sessions"][1]["row"]), (200, &json!("host-a"), &json!("ws-b")), "{list}");
    let clock = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs_f64();
    assert!(list["now"].as_f64().is_some_and(|now| (clock - 60.0..=clock).contains(&now)), "the hub's own time, by which every age is reckoned: {}", list["now"]);
    let (status, run) = post_json(addr, &all, asks[1].clone()).await;
    assert_eq!((status, &run["data"], &run["widget"]["page"]), (200, &json!({"loss": [1]}), &json!("run.html")), "{run}");
    let url = run["url"].as_str().unwrap();
    assert!(url.starts_with('/') && url.contains("/run.html?written=") && !url.contains(&all), "a path on the page's own origin, by a grant of its own: {url}");
    let (_, small) = post_json(addr, &all, json!({"verb": "widget", "row": "ws-a", "name": "run"})).await;
    assert!(small["url"].as_str().is_some_and(|url| url.contains("/fit.png?written=")), "the picture of its small card: {small}");
    for (name, words) in [("gone", "no such file"), ("odd", "computers, control, training")] {
        let (status, answer) = post_json(addr, &all, json!({"verb": "widget", "row": "ws-a", "name": name, "page": true})).await;
        assert!(status == 200 && answer.get("url").is_none() && answer["refused"].as_str().is_some_and(|said| said.contains(words)), "{name}: {answer}");
    }
    for (name, code) in [("torn", "in_a_write"), ("out", "folder_out")] {
        let (status, answer) = post_json(addr, &all, json!({"verb": "widget", "row": "ws-a", "name": name, "page": true})).await;
        assert_eq!((status, answer["code"].as_str()), (503, Some(code)), "a widget that is there is not said to be gone: {answer}");
    }
    assert!(commands.try_recv().is_err());
    for (ask, code) in [
        (json!({"verb": "widget", "row": "ws-b", "name": "run"}), "no_widget"), (json!({"verb": "widget", "row": "ws-a", "name": "none"}), "no_widget"),
        (json!({"verb": "goto", "host": "host-a", "row": "ws-b", "name": "run"}), "no_widget"), (json!({"verb": "goto", "host": "host-b", "row": "ws-b", "name": "none"}), "no_widget"),
    ] {
        let (status, answer) = post_json(addr, &all, ask.clone()).await;
        assert_eq!((status, answer["code"].as_str()), (409, Some(code)), "{ask}: {answer}");
        assert!(commands.try_recv().is_err(), "{ask} moved a window");
    }
    let (status, _) = post_json(addr, &all, json!({"verb": "goto", "host": "host-b", "row": "ws-b", "name": "run"})).await;
    let sent = commands.try_recv().expect("the command");
    assert_eq!((status, sent.cmd.as_str(), sent.args, sent.target_serial), (202, "goto_widget", json!({"host": "host-b", "workspace": "ws-b", "name": "run"}), Some(42)));
    remove_root(OWNER);
}

/// Reads of widgets' files, which may be on a drive that does not answer, have four slots of their own: four that stall leave the list,
/// the states and an action answering. Each holds its slot for the verb's bound and no longer, however long its folder is out.
#[tokio::test(flavor = "multi_thread")]
async fn stalled_reads_of_widgets_hold_up_one_another_alone() {
    const OWNER: u64 = 8_000_000_212;
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("index.html"), "<p>page</p>").unwrap();
    let all = set_root_scoped(OWNER, Site::plain(root.path().to_path_buf()), "index.html", ReplyScope::All, true).unwrap();
    let gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let (stalled, held) = (Arc::new(AtomicUsize::new(0)), gate.clone());
    let count = stalled.clone();
    let verbs = Arc::new(plain_verbs().with_widgets(verbs::WidgetOps {
        list: Arc::new(|_, _| (Vec::new(), "host-a".into())),
        one: Arc::new(move |_, _, _| {
            count.fetch_add(1, SeqCst);
            let open = held.1.wait_timeout_while(held.0.lock().unwrap(), Duration::from_secs(20), |open| !*open).unwrap();
            drop(open);
            Err(verbs::NoWidget::NotShown)
        }),
    }));
    let addr = serve_posts(verbs).await;
    let ask = || json!({"verb": "widget", "row": "ws-a", "name": "run"});
    let reads: Vec<_> = (0..4).map(|_| { let (nonce, ask) = (all.clone(), ask()); tokio::spawn(async move { post_json(addr, &nonce, ask).await }) }).collect();
    tokio::time::timeout(Duration::from_secs(10), async { while stalled.load(SeqCst) < 4 { tokio::time::sleep(Duration::from_millis(5)).await; } }).await.expect("four reads are out");
    assert_eq!(post_json(addr, &all, ask()).await.0, 503, "a fifth is refused");
    for (ask, status) in [(json!({"verb": "widgets"}), 200), (json!({"verb": "states"}), 200), (json!({"verb": "select", "node": "n"}), 503)] {
        let (got, answer) = post_json(addr, &all, ask.clone()).await;
        assert!(got == status && answer["code"] != "server_busy", "{ask}: {got} {answer}");
    }
    for read in reads { assert_eq!(read.await.unwrap().1["code"], "handler_timeout"); }
    let next = { let (nonce, ask) = (all.clone(), ask()); tokio::spawn(async move { post_json(addr, &nonce, ask).await }) };
    tokio::time::timeout(Duration::from_secs(3), async { while stalled.load(SeqCst) < 5 { tokio::time::sleep(Duration::from_millis(5)).await; } }).await.expect("the slots are free, the four reads still out");
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    assert_eq!(next.await.unwrap().0, 409);
    remove_root(OWNER);
}
