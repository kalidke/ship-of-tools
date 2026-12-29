//! Page verbs through a real daemon, scratch registry, docs.open and HTTP listener.
//! No agent is started: the target is an inert row with a declared handle.

mod support;

use serde_json::{json, Value};
use sot_protocol::{codec, op, Frame, HelloReq, Kind};
use std::path::Path;
use std::time::Duration;
use support::{call, Conn, Env, TEST_STATE_HOST};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const BOUND: Duration = Duration::from_secs(30);
const QUIET: Duration = Duration::from_secs(2);
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const ROW: &str = "page-row";
const HANDLE: &str = "row-here";

async fn window(env: &Env, instance: &str) -> Conn {
    let ready = tokio::time::timeout(BOUND, async {
        loop {
            if let Some(stream) = support::try_connect(&env.socket_path).await {
                return Ok(stream);
            }
            let status = env.daemon_try_wait();
            if let Some(status) = status {
                return Err(status);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }).await;
    let stream = match ready {
        Ok(Ok(stream)) => stream,
        Ok(Err(status)) => panic!("page daemon exited before binding: {status}\n{}", env.daemon_log_since(0)),
        Err(_) => panic!("timed out waiting for page daemon\n{}", env.daemon_log_since(0)),
    };
    let mut conn = tokio::io::BufReader::new(stream);
    // Both windows deliberately share a name. Only the connection serial distinguishes them.
    let hello = HelloReq {
        instance: Some(instance.into()), name: Some("fe@test-window".into()),
        ..HelloReq::this_process("page-test", "fe", Some("test-window".into())).unwrap()
    };
    let res = call(&mut conn, 1, op::HELLO, serde_json::to_value(hello).unwrap()).await;
    assert!(res.payload.get("error").is_none(), "{res:?}");
    conn
}

async fn setup(tag: &str) -> (Env, Conn) {
    setup_with_slug(tag, ROW).await
}

async fn setup_with_slug(tag: &str, slug: &str) -> (Env, Conn) {
    setup_with_env(tag, slug, &[]).await
}

async fn setup_with_env(tag: &str, slug: &str, extra: &[(&str, &str)]) -> (Env, Conn) {
    let env = Env::new(tag);
    env.seed_capsule_toml(ROW, slug, &env.workspace_project_root, "none");
    // The page belongs to the default workspace; its actions target a different row.
    let site = env.daemon_project_root.join("queue");
    std::fs::create_dir_all(&site).unwrap();
    std::fs::write(site.join("index.html"), include_str!("fixtures/page_channel/index.html")).unwrap();
    std::fs::write(env.workspace_project_root.join("decision.html"), "<p>Decision</p>").unwrap();
    env.spawn_sotd_with_env(&[&[("SOT_DOCS_PORT", "0"), ("SOT_VIDEO_PORT", "0")], extra].concat());
    let mut conn = window(&env, "window-a").await;
    let joined = call(&mut conn, 2, op::AGENT_JOIN, json!({"workspace_id": ROW, "handle": HANDLE})).await;
    assert_eq!(joined.payload["ok"], true, "{joined:?}");
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "workspace_id": ROW, "state": "idle"}));
    (env, conn)
}

fn set_entry(env: &Env, handle: &str, entry: Value) {
    support::write_registry(&env.comm_root, |doc| { doc["agents"][handle] = entry; });
}

#[derive(Clone)]
struct SiteUrl { host: String, target: String }

impl SiteUrl {
    fn parse(url: &str) -> Self {
        let (host, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
        Self { host: host.into(), target: format!("/{path}") }
    }

    fn port(&self) -> u16 {
        self.host.rsplit_once(':').unwrap().1.parse().unwrap()
    }

    /// A path at this document's address.
    fn with(&self, target: &str) -> Self {
        Self { target: target.into(), ..self.clone() }
    }

    /// The same document asked on another listener of the daemon, as a browser would write the URL.
    fn on_port(&self, port: u16) -> Self {
        Self { host: format!("127.0.0.1:{port}"), target: self.target.clone() }
    }

    async fn connect(&self) -> TcpStream {
        tokio::time::timeout(BOUND, TcpStream::connect(self.host.as_str())).await.unwrap().unwrap()
    }

    fn foreign_origin(&self) -> String {
        let port = self.port();
        format!("http://127.0.0.1:{}", if port == 1 { 2 } else { 1 })
    }

    async fn post(&self, body: Value) -> Reply {
        self.raw("POST", Some(&format!("http://{}", self.host)), "", &body.to_string()).await
    }

    /// A request with the Host the caller writes (none when `None`) and the Origin it writes, whatever the listener.
    async fn raw_host(&self, method: &str, host: Option<&str>, origin: Option<&str>, body: &str) -> Reply {
        let mut stream = self.connect().await;
        let host = host.map(|h| format!("Host: {h}\r\n")).unwrap_or_default();
        let origin = origin.map(|o| format!("Origin: {o}\r\n")).unwrap_or_default();
        let head = format!("{method} {} HTTP/1.1\r\n{host}{origin}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", self.target, body.len());
        exchange(&mut stream, &head, method == "HEAD").await
    }

    async fn raw(&self, method: &str, origin: Option<&str>, extra: &str, body: &str) -> Reply {
        let mut stream = self.connect().await;
        let origin = origin.map(|s| format!("Origin: {s}\r\n")).unwrap_or_default();
        let head = format!(
            "{method} {} HTTP/1.1\r\nHost: {}\r\n{origin}{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.target, self.host, body.len(),
        );
        exchange(&mut stream, &head, method == "HEAD").await
    }
}

struct Reply { status: u16, headers: String, body: Vec<u8> }

/// A sandboxed response: an opaque origin that can still download, open a tab, submit a form, show a dialog and read what
/// the page server answers it, and never the flags that would give the origin back or let it leave the sandbox.
fn assert_sandboxed(headers: &str) {
    let policy = headers.lines().find(|l| l.starts_with("Content-Security-Policy: ")).unwrap_or_else(|| panic!("not sandboxed: {headers}"));
    assert_eq!(policy, "Content-Security-Policy: sandbox allow-scripts allow-downloads allow-popups allow-forms allow-modals");
    assert!(headers.contains("Access-Control-Allow-Origin: *\r\n"), "{headers}");
}

/// A document that is not sandboxed: no policy, and never the cross-origin header a sandboxed page's reads need.
fn assert_plain(headers: &str) {
    assert!(!headers.contains("Content-Security-Policy") && !headers.contains("Access-Control-Allow-Origin"), "{headers}");
}

impl Reply {
    fn json(&self) -> Value {
        assert!(self.headers.contains("Cache-Control: no-store\r\n"), "{}", self.headers);
        assert!(self.headers.contains("Content-Type: application/json"), "{}", self.headers);
        serde_json::from_slice(&self.body).expect("JSON reply")
    }
    fn code(&self, status: u16, code: &str) {
        assert_eq!(self.status, status, "{}", String::from_utf8_lossy(&self.body));
        let body = self.json();
        assert_eq!(body["code"], code);
        assert!(!body["error"].as_str().unwrap().is_empty());
    }
}

async fn exchange<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(stream: &mut S, request: &str, head_only: bool) -> Reply {
    tokio::time::timeout(BOUND, async {
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut head = Vec::new();
        let mut byte = [0; 1];
        while !head.ends_with(b"\r\n\r\n") {
            assert_eq!(stream.read(&mut byte).await.unwrap(), 1, "closed mid-head");
            head.push(byte[0]);
            assert!(head.len() < 16 * 1024);
        }
        let headers = String::from_utf8(head).unwrap();
        let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
        let len: usize = headers.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
        let mut body = vec![0; if head_only { 0 } else { len }];
        stream.read_exact(&mut body).await.unwrap();
        Reply { status, headers, body }
    }).await.expect("whole HTTP exchange within bound")
}

async fn open(conn: &mut Conn, path: &Path) -> SiteUrl {
    let res = call(conn, 10, op::DOCS_OPEN, json!({"path": path})).await;
    assert!(res.payload.get("error").is_none(), "{res:?}");
    SiteUrl::parse(res.payload["url"].as_str().unwrap())
}

async fn open_scoped(conn: &mut Conn, path: &Path, direct: Value) -> SiteUrl {
    let res = call(conn, 10, op::DOCS_OPEN, json!({"path": path, "direct": direct})).await;
    assert!(res.payload.get("error").is_none(), "{res:?}");
    SiteUrl::parse(res.payload["url"].as_str().unwrap())
}

async fn open_shared(conn: &mut Conn, path: &Path, direct: Value) -> SiteUrl {
    let res = call(conn, 10, op::DOCS_OPEN, json!({"path": path, "direct": direct, "shared": true})).await;
    assert!(res.payload.get("error").is_none(), "{res:?}");
    SiteUrl::parse(res.payload["url"].as_str().unwrap())
}

async fn shared_right(site: &SiteUrl) -> Value {
    let res = site.post(json!({"verb": "states"})).await;
    assert_eq!(res.status, 200, "{}", String::from_utf8_lossy(&res.body));
    res.json()["shared"].clone()
}

async fn reply_scope(site: &SiteUrl) -> Value {
    let res = site.post(json!({"verb": "states"})).await;
    assert_eq!(res.status, 200, "{}", String::from_utf8_lossy(&res.body));
    res.json()["reply_scope"].clone()
}

#[tokio::test]
async fn states_reports_the_entry_scope_with_a_canonical_row_id() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup_with_slug("page-scopes", "direct-alias").await;
    let ordinary = queue(&env, &mut a).await;
    assert_eq!(reply_scope(&ordinary).await, json!({"scope": "none"}), "an old frontend sends only path");
    let all = open_scoped(&mut a, &env.daemon_project_root.join("queue/index.html"), json!({"scope": "all"})).await;
    assert_eq!(reply_scope(&all).await, json!({"scope": "all"}));
    let row = open_scoped(&mut a, &env.workspace_project_root.join("decision.html"),
        json!({"scope": "row", "workspace_id": "direct-alias"})).await;
    assert_eq!(reply_scope(&row).await, json!({"scope": "row", "workspace_id": ROW}));
    std::fs::write(env.workspace_project_root.join("index.html"), "<p>Row index</p>").unwrap();
    let directory = open_scoped(&mut a, &env.workspace_project_root, json!({"scope": "row", "workspace_id": ROW})).await;
    assert_eq!(reply_scope(&directory).await, json!({"scope": "row", "workspace_id": ROW}));
    assert_eq!(directory.raw("GET", None, "", "").await.status, 200);
}

#[tokio::test]
async fn a_direct_row_open_refuses_a_page_in_another_known_workspace() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-scope-outside").await;
    let outside = env.daemon_project_root.join("queue/index.html");
    let refused = call(&mut a, 10, op::DOCS_OPEN,
        json!({"path": outside, "direct": {"scope": "row", "workspace_id": ROW}})).await;
    assert_eq!(refused.payload["code"], "page_outside", "{refused:?}");
    assert!(!refused.payload["error"].as_str().unwrap().is_empty());
    assert!(refused.payload.get("url").is_none(), "refusal must not downgrade to an ordinary open");
    #[cfg(unix)]
    {
        let link = env.workspace_project_root.join("escape.html");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        let refused = call(&mut a, 11, op::DOCS_OPEN,
            json!({"path": link, "direct": {"scope": "row", "workspace_id": ROW}})).await;
        assert_eq!(refused.payload["code"], "page_outside");
        assert!(refused.payload.get("url").is_none());
        let directory = env.workspace_project_root.join("escaped-index");
        std::fs::create_dir_all(&directory).unwrap();
        std::os::unix::fs::symlink(&outside, directory.join("index.html")).unwrap();
        let refused = call(&mut a, 11, op::DOCS_OPEN,
            json!({"path": directory, "direct": {"scope": "row", "workspace_id": ROW}})).await;
        assert_eq!(refused.payload["code"], "page_outside");
    }
    let missing = call(&mut a, 12, op::DOCS_OPEN,
        json!({"path": outside, "direct": {"scope": "row", "workspace_id": "unregistered-row"}})).await;
    assert_eq!(missing.payload["code"], "unknown_workspace");
}

/// A page reached through a symbolic link is confined by the link's target, not by where the link sits: a link under a
/// workspace's root whose target lies under no registered workspace is refused `outside_workspace` for an ordinary open
/// (the shared right adds none), and one whose target lies under another registered workspace is opened.
#[cfg(unix)]
#[tokio::test]
async fn a_page_through_a_link_is_confined_by_its_target() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-link-target").await;
    let outside = env._runtime_tmp.path().join("outside.html");
    std::fs::write(&outside, "<p>Outside</p>").unwrap();
    let out_link = env.workspace_project_root.join("out.html");
    std::os::unix::fs::symlink(&outside, &out_link).unwrap();
    for shared in [false, true] {
        let refused = call(&mut a, 11, op::DOCS_OPEN, json!({"path": out_link, "shared": shared})).await;
        assert_eq!(refused.payload["code"], "outside_workspace", "{refused:?}");
        assert_eq!(
            refused.payload["error"],
            format!("{} is outside every known workspace root", out_link.display()),
            "the words name the link as asked"
        );
        assert!(refused.payload.get("url").is_none());
    }
    let other = env.daemon_project_root.join("queue/index.html");
    let in_link = env.workspace_project_root.join("queue.html");
    std::os::unix::fs::symlink(&other, &in_link).unwrap();
    let opened = open(&mut a, &in_link).await;
    assert_eq!(opened.raw("GET", None, "", "").await.status, 200, "a link to a page of another registered workspace is served");
}

#[tokio::test]
async fn the_open_verb_always_grants_the_targets_row_and_never_all() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-open-scope").await;
    let page = env.workspace_project_root.join("decision.html");
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "workspace_id": ROW, "state": "blocked",
        "question": format!("Land it? Page: {}", page.display())}));
    for scope in [json!({"scope": "none"}), json!({"scope": "row", "workspace_id": ROW}), json!({"scope": "all"})] {
        let opener = open_scoped(&mut a, &page, scope).await;
        let offered = opener.post(json!({"verb": "open", "handle": HANDLE, "direct": {"scope": "all"}})).await;
        assert_eq!(offered.status, 202);
        let args = command(&mut a, "docs").await;
        // Neither a forged POST field nor a wider redemption request may upgrade the already-made grant.
        let res = call(&mut a, 11, op::DOCS_OPEN, json!({"path": args["path"], "direct": {"scope": "all"}})).await;
        let decision = SiteUrl::parse(res.payload["url"].as_str().unwrap());
        assert_eq!(reply_scope(&decision).await, json!({"scope": "row", "workspace_id": ROW}));
        assert_eq!(decision.raw("GET", None, "", "").await.status, 200);
    }
}

/// `open` with `embed: true` answers the question page's URL for the calling page's own frame and sends the window
/// nothing: a path on the caller's origin, an ordinary grant (the frame cannot answer), one per calling page (a second
/// embed replaces the first), and the caller's own grant kept.
#[tokio::test]
async fn an_embedded_question_page_is_on_the_callers_origin_and_one_per_caller() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-embed").await;
    let page = env.workspace_project_root.join("decision.html");
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "workspace_id": ROW, "state": "blocked",
        "question": format!("Land it? Page: {}", page.display())}));
    let caller = queue(&env, &mut a).await;
    let first = caller.post(json!({"verb": "open", "handle": HANDLE, "embed": true})).await;
    assert_eq!(first.status, 200, "{:?}", first.json());
    let url = first.json()["url"].as_str().expect("an embed URL").to_string();
    assert!(url.starts_with('/') && url.ends_with("/decision.html"), "a path on the caller's origin: {url}");
    no_command(&mut a).await;
    let framed = SiteUrl { target: url, ..caller.clone() };
    let framed_file = framed.raw("GET", None, "", "").await;
    assert_eq!(framed_file.status, 200);
    // The frame has an opaque origin: it cannot read its parent, and its POSTs carry `Origin: null`, which is refused.
    assert_sandboxed(&framed_file.headers);
    assert_plain(&caller.raw("GET", None, "", "").await.headers);
    // At its own address and at the calling page's, which holds the rights.
    for site in [&framed, &caller] {
        let mut stream = site.connect().await;
        let head = format!("POST {} HTTP/1.1\r\nHost: {}\r\nOrigin: null\r\nContent-Length: 17\r\nConnection: close\r\n\r\n{{\"verb\":\"states\"}}",
            site.target, site.host);
        exchange(&mut stream, &head, false).await.code(403, "forbidden");
    }
    assert_eq!(reply_scope(&framed).await, json!({"scope": "none"}), "an embedded page cannot answer");
    let second = caller.post(json!({"verb": "open", "handle": HANDLE, "embed": true})).await;
    assert_eq!(second.status, 200, "{:?}", second.json());
    assert_eq!(framed.raw("GET", None, "", "").await.status, 404, "the second embed replaced the first");
    assert_eq!(caller.post(json!({"verb": "states"})).await.status, 200, "the calling page keeps its grant");
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "workspace_id": ROW, "state": "blocked", "question": "Land it?"}));
    caller.post(json!({"verb": "open", "handle": HANDLE, "embed": true})).await.code(409, "no_page");
}

/// A person may read a question's page in the release's Queue after the question went, and the page asks its address again when the
/// question is back. So the address goes on answering, with the files the page shows and as they are then, until the Queue asks for another
/// page: while the question is over, while the session asks about another page, after more opens than a window keeps, and once the session
/// is closed. A refused open leaves it too.
#[tokio::test]
async fn a_decision_page_being_read_goes_on_answering_until_the_queue_opens_another() {
    let _serial = SERIAL.lock().await;
    let release = release_with_a_page();
    let (env, mut a) = setup_with_env("page-stays", ROW, &[("SOT_RESOURCE_ROOT", release.path().to_str().unwrap())]).await;
    let folder = &env.workspace_project_root;
    let page = folder.join("decision.html");
    std::fs::write(folder.join("figure.svg"), "<svg>first</svg>").unwrap();
    std::fs::write(folder.join("other.html"), "<p>Another question</p>").unwrap();
    let asks = |state: &str, question: String| set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "workspace_id": ROW, "state": state, "question": question}));
    asks("blocked", format!("Land it? Page: {}", page.display()));
    let granted = call(&mut a, 10, op::PROJECTS_PAGE, json!({})).await.payload;
    let queue = SiteUrl::parse(granted["url"].as_str().unwrap_or_else(|| panic!("{granted}")));
    let embed = json!({"verb": "open", "handle": HANDLE, "embed": true});
    let opened = queue.post(embed.clone()).await;
    assert_eq!(opened.status, 200, "{:?}", opened.json());
    let framed = SiteUrl { target: opened.json()["url"].as_str().unwrap().into(), ..queue.clone() };
    let figure = SiteUrl { target: framed.target.replace("decision.html", "figure.svg"), ..queue.clone() };
    let still = async |when: &str, words: &str, drawn: &str| {
        let (text, picture) = (framed.raw("GET", None, "", "").await, figure.raw("GET", None, "", "").await);
        assert_eq!((text.status, picture.status), (200, 200), "{when}");
        assert!(text.body.starts_with(words.as_bytes()), "{when}: {}", String::from_utf8_lossy(&text.body));
        assert_eq!(picture.body, drawn.as_bytes(), "{when}");
    };
    still("while the question waits", "<p>Decision</p>", "<svg>first</svg>").await;
    asks("idle", String::new());
    still("once the question is over", "<p>Decision</p>", "<svg>first</svg>").await;
    queue.post(embed.clone()).await.code(409, "no_page");
    still("after a refused open", "<p>Decision</p>", "<svg>first</svg>").await;
    asks("blocked", format!("And this? Page: {}", folder.join("other.html").display()));
    still("while the session asks something else", "<p>Decision</p>", "<svg>first</svg>").await;
    for _ in 0..9 {
        open(&mut a, &env.daemon_project_root.join("queue/index.html")).await;
    }
    still("after nine other opens", "<p>Decision</p>", "<svg>first</svg>").await;
    std::fs::write(&page, "<p>Decision, again</p>").unwrap();
    std::fs::write(folder.join("figure.svg"), "<svg>second</svg>").unwrap();
    still("written anew", "<p>Decision, again</p>", "<svg>second</svg>").await;
    let again = queue.post(embed.clone()).await;
    assert_eq!(again.status, 200, "{:?}", again.json());
    assert_eq!(framed.raw("GET", None, "", "").await.status, 404, "the next page ends it");
    let framed = SiteUrl { target: again.json()["url"].as_str().unwrap().into(), ..queue.clone() };
    let closed = call(&mut a, 30, op::WORKSPACE_DESTROY, json!({"workspace_id": ROW})).await.payload;
    assert_eq!(closed["toml_removed"], true, "{closed}");
    support::write_registry(&env.comm_root, |doc| { doc["agents"].as_object_mut().unwrap().remove(HANDLE); });
    queue.post(embed).await.code(409, "not_a_row");
    assert_eq!(framed.raw("GET", None, "", "").await.status, 200, "once the session is closed");
}

/// The Queue names the address it shows (`shown`) when it asks for a question's page again. It is told `same`, and that address goes on
/// answering, only where the page is the same file and all that was served there stands as it did: every file asked for, whatever asked for it,
/// a missing one by its absence. Anything else is a new address, with no word of why, as it is for a page that names none.
#[tokio::test]
async fn an_open_that_names_the_address_shown_is_told_whether_what_was_served_there_changed() {
    let _serial = SERIAL.lock().await;
    let release = release_with_a_page();
    let (env, mut a) = setup_with_env("page-shown", ROW, &[("SOT_RESOURCE_ROOT", release.path().to_str().unwrap())]).await;
    let folder = &env.workspace_project_root;
    // A folder for each case, so that all their files grow old enough at once for a change of one to show in its times.
    let cases = ["same", "page", "figure", "replaced", "comes", "goes", "other", "many", "moved"];
    for case in cases {
        std::fs::create_dir(folder.join(case)).unwrap();
        for (name, text) in [("page.html", "<p>one</p>"), ("other.html", "<p>one</p>"), ("figure.svg", "<svg>one</svg>")] {
            std::fs::write(folder.join(case).join(name), text).unwrap();
        }
    }
    tokio::time::sleep(Duration::from_millis(2300)).await;
    let granted = call(&mut a, 10, op::PROJECTS_PAGE, json!({})).await.payload;
    let queue = SiteUrl::parse(granted["url"].as_str().unwrap_or_else(|| panic!("{granted}")));
    let asks = |file: &str| set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "workspace_id": ROW, "state": "blocked",
        "question": format!("Land it? Page: {}", folder.join(file).display())}));
    let open = async |caller: &SiteUrl, shown: Value| {
        let answer = caller.post(json!({"verb": "open", "handle": HANDLE, "embed": true, "shown": shown})).await;
        assert_eq!(answer.status, 200, "{:?}", answer.json());
        answer.json()
    };
    let get = async |address: &str| queue.with(address).raw("GET", None, "", "").await;
    // The page of a case opened and read as a frame reads it: the page, its figure in two pieces, and a file that is not there.
    let read = async |case: &str| {
        asks(&format!("{case}/page.html"));
        let url = open(&queue, Value::Null).await["url"].as_str().expect("a new address").to_string();
        let beside = |name: &str| url.replace("page.html", name);
        assert_eq!(get(&url).await.status, 200, "{case}");
        for range in ["bytes=0-3", "bytes=4-"] {
            assert_eq!(queue.with(&beside("figure.svg")).raw("GET", None, &format!("Range: {range}\r\n"), "").await.status, 206, "{case}");
        }
        assert_eq!(get(&beside("late.svg")).await.status, 404, "{case}");
        url
    };
    let is_new = |answer: &Value, shown: &str, what: &str| {
        assert_eq!(answer.get("same"), None, "{what}: {answer}");
        assert!(answer["url"].as_str().is_some_and(|url| url != shown), "{what}: {answer}");
        assert_eq!(answer.as_object().unwrap().len(), 2, "{what}: no word of why: {answer}");
    };

    let shown = read("same").await;
    for _ in 0..2 {
        assert_eq!(open(&queue, json!(shown)).await, json!({"ok": true, "same": true}));
        assert_eq!(get(&shown).await.status, 200, "the address goes on answering");
    }
    // Another caller holds none, though it names a live address; its own open leaves this one.
    let other = open_scoped(&mut a, &env.daemon_project_root.join("queue/index.html"), json!({"scope": "all"})).await;
    is_new(&open(&other, json!(shown)).await, &shown, "another page's address");
    assert_eq!(open(&queue, json!(shown)).await["same"], true, "which that did not end");
    for (what, named) in [("no address", json!("")), ("one of no grant", json!("/0123/same/page.html")), ("no text", json!(7))] {
        let held = read("same").await;
        is_new(&open(&queue, named).await, &held, what);
        assert_eq!(get(&held).await.status, 404, "{what}: the next address ended it");
    }
    let ended = read("same").await;
    let held = open(&queue, Value::Null).await["url"].as_str().unwrap().to_string();
    is_new(&open(&queue, json!(ended)).await, &held, "an ended address");
    let unread = open(&queue, Value::Null).await["url"].as_str().unwrap().to_string();
    is_new(&open(&queue, json!(unread)).await, &unread, "an address nobody read the page at");

    let write = |file: &str, text: &str| std::fs::write(folder.join(file), text).unwrap();
    let changes: [(&str, &str, &dyn Fn()); 6] = [
        ("page", "the page written in place, as long as it was", &|| write("page/page.html", "<p>two</p>")),
        ("figure", "a figure written in place, as long as it was", &|| write("figure/figure.svg", "<svg>two</svg>")),
        ("replaced", "a figure replaced by one as long and as old", &|| {
            let (old, new) = (folder.join("replaced/figure.svg"), folder.join("replaced/draft"));
            std::fs::write(&new, "<svg>two</svg>").unwrap();
            let written = std::fs::metadata(&old).unwrap().modified().unwrap();
            // Windows tells such a file from the old one by its last write alone.
            if cfg!(unix) { std::fs::File::options().write(true).open(&new).unwrap().set_modified(written).unwrap(); }
            std::fs::rename(&new, &old).unwrap();
        }),
        ("comes", "a file that was not there", &|| write("comes/late.svg", "<svg>two</svg>")),
        ("goes", "a figure taken away", &|| std::fs::remove_file(folder.join("goes/figure.svg")).unwrap()),
        ("other", "another page of the same words", &|| asks("other/other.html")),
    ];
    for (case, what, change) in changes {
        let shown = read(case).await;
        assert_eq!(open(&queue, json!(shown)).await["same"], true, "{what}: not yet");
        change();
        is_new(&open(&queue, json!(shown)).await, &shown, what);
        assert_eq!(get(&shown).await.status, 404, "{what}: the next address ended it");
    }
    // Asked for twice and served once, the figure may be shown or not: that it stands as it did at one of the two says nothing.
    let shown = read("moved").await;
    std::fs::rename(folder.join("moved"), folder.join("away")).unwrap();
    assert_eq!(get(&shown.replace("page.html", "figure.svg")).await.status, 404);
    std::fs::rename(folder.join("away"), folder.join("moved")).unwrap();
    is_new(&open(&queue, json!(shown)).await, &shown, "a figure that was there at one ask and not at the next");
    // Written a moment ago, a file could be written again and keep its times, so none is taken for the same.
    write("same/page.html", "<p>two</p>");
    let shown = read("same").await;
    is_new(&open(&queue, json!(shown)).await, &shown, "a page served right after it was written");
    let shown = read("many").await;
    for n in 0..253 {
        get(&shown.replace("page.html", &format!("none-{n}"))).await;
    }
    assert_eq!(open(&queue, json!(shown)).await["same"], true, "256 files are kept");
    get(&shown.replace("page.html", "one-more")).await;
    is_new(&open(&queue, json!(shown)).await, &shown, "more files than are kept");
}

/// A grant with a reply scope or the shared right is served on a port of its own, and every other grant on the plain one:
/// two ports are two origins. Every URL is a literal 127.0.0.1 address, as a root-relative page's pool URL is.
#[tokio::test]
async fn docs_open_answers_a_grant_with_a_right_on_a_port_of_its_own() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-ports").await;
    let page = env.daemon_project_root.join("queue/index.html");
    let plain = open(&mut a, &page).await;
    let none = open_scoped(&mut a, &page, json!({"scope": "none"})).await;
    let all = open_scoped(&mut a, &page, json!({"scope": "all"})).await;
    let row = open_scoped(&mut a, &env.workspace_project_root.join("decision.html"), json!({"scope": "row", "workspace_id": ROW})).await;
    let shared = open_shared(&mut a, &page, json!({"scope": "none"})).await;
    for site in [&plain, &none, &all, &row, &shared] {
        assert!(site.host.starts_with("127.0.0.1:"), "{}", site.host);
        assert_eq!(site.raw("GET", None, "", "").await.status, 200, "{}", site.host);
    }
    assert_eq!(plain.port(), none.port(), "plain grants share the plain port");
    assert_eq!(all.port(), row.port());
    assert_eq!(all.port(), shared.port(), "grants with a right share the rights port");
    assert_ne!(plain.port(), all.port(), "two ports are two origins");
    let folder = env.workspace_project_root.join("pool");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<script src=\"/a.js\"></script>").unwrap();
    std::fs::write(folder.join("a.js"), "").unwrap();
    let pool = open(&mut a, &folder.join("index.html")).await;
    assert!(pool.host.starts_with("127.0.0.1:") && ![plain.port(), all.port()].contains(&pool.port()), "{}", pool.host);
}

/// A grant exists only on the listener that owns it: asked on the other, any method is a 404 at the nonce lookup. An embed is asked at its caller's address, so it is served on either.
#[tokio::test]
async fn a_grant_is_found_only_on_its_own_listener() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-listeners").await;
    let entry = open_shared(&mut a, &env.daemon_project_root.join("queue/index.html"), json!({"scope": "all"})).await;
    let plain = open(&mut a, &env.workspace_project_root.join("decision.html")).await;
    let entry_on_plain = entry.on_port(plain.port());
    let plain_on_entrys = plain.on_port(entry.port());
    for (site, words) in [(&entry_on_plain, "the entry on the plain port"), (&plain_on_entrys, "the plain page on the rights port")] {
        for method in ["GET", "HEAD"] {
            assert_eq!(site.raw(method, None, "", "").await.status, 404, "{words}: {method}");
        }
        let posted = site.raw("POST", Some(&format!("http://{}", site.host)), "", &json!({"verb": "states"}).to_string()).await;
        assert_eq!(posted.status, 404, "{words}: POST");
    }
    assert_eq!(entry.raw("GET", None, "", "").await.status, 200);
    assert_eq!(plain.raw("GET", None, "", "").await.status, 200);
    let page = env.workspace_project_root.join("decision.html");
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "workspace_id": ROW, "state": "blocked",
        "question": format!("Land it? Page: {}", page.display())}));
    let framed = entry.post(json!({"verb": "open", "handle": HANDLE, "embed": true})).await;
    assert_eq!(framed.status, 200, "{:?}", framed.json());
    let framed = SiteUrl { target: framed.json()["url"].as_str().unwrap().to_string(), ..entry.clone() };
    assert_sandboxed(&framed.raw("GET", None, "", "").await.headers);
}

/// The review's measurement. A plain page can read the entry's address (its nonce is in a sandboxed document's own
/// `location` and `referrer`) and post to it with the Origin a browser gives the plain page, which is the plain port's.
/// That is not the rights listener's, so the post is refused before a body is read; and on the plain port the entry's
/// path is no grant at all.
#[tokio::test]
async fn a_plain_page_that_reads_the_entrys_address_cannot_post_with_its_rights() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-origins").await;
    let entry = open_shared(&mut a, &env.daemon_project_root.join("queue/index.html"), json!({"scope": "all"})).await;
    let plain = open(&mut a, &env.workspace_project_root.join("decision.html")).await;
    assert_eq!(shared_right(&entry).await, json!(true));
    assert_eq!(reply_scope(&entry).await, json!({"scope": "all"}));
    let from_plain = format!("http://{}", plain.host);
    let body = json!({"verb": "states"}).to_string();
    entry.raw("POST", Some(&from_plain), "", &body).await.code(403, "forbidden");
    let entry_on_plain = entry.on_port(plain.port());
    assert_eq!(entry_on_plain.raw("POST", Some(&from_plain), "", &body).await.status, 404);
    assert_plain(&entry.raw("GET", None, "", "").await.headers);
    assert_eq!(shared_right(&entry).await, json!(true), "the entry keeps its rights at its own address");
}

/// A page listener answers a request only when its Host is literally `127.0.0.1:<port>`, whatever the port (a window's
/// proxy listens on a port of its own and its browser's Host names that). Any other Host, and none, is refused for every
/// method on both listeners before the nonce is looked up, so a name that reaches the listener (`localhost`, a rebinding
/// name, another spelling of the address) never posts with an entry's rights, which the Origin check alone admitted for
/// any name whose Origin matched its Host.
#[tokio::test]
async fn a_page_listener_answers_only_a_host_that_is_a_literal_loopback_address() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-hosts").await;
    let entry = open_shared(&mut a, &env.daemon_project_root.join("queue/index.html"), json!({"scope": "all"})).await;
    let plain = open(&mut a, &env.workspace_project_root.join("decision.html")).await;
    let body = json!({"verb": "states"}).to_string();
    for site in [&entry, &plain] {
        let port = site.port();
        let names = [
            format!("localhost:{port}"), format!("[::1]:{port}"), format!("evil.example:{port}"), format!("127.1:{port}"),
            format!("2130706433:{port}"), format!("0x7f.0.0.1:{port}"), format!("127.0.0.1.evil.example:{port}"),
            "127.0.0.1".to_string(), "127.0.0.1:".to_string(), "127.0.0.1:port".to_string(), format!("127.0.0.1:{port}x"),
            format!(" 127.0.0.1:{port}, evil.example:{port}"),
        ];
        for host in names.iter().map(String::as_str).map(Some).chain([None]) {
            for method in ["GET", "HEAD", "POST", "OPTIONS"] {
                let origin = host.map(|h| format!("http://{h}"));
                let reply = site.raw_host(method, host, origin.as_deref(), &body).await;
                assert_eq!(reply.status, 421, "{method} with Host {host:?} on port {port}");
                if method != "HEAD" {
                    assert!(String::from_utf8_lossy(&reply.body).contains("127.0.0.1"), "words of its own: {}", String::from_utf8_lossy(&reply.body));
                }
            }
        }
        // Two Host headers are no Host.
        let mut stream = site.connect().await;
        let head = format!("GET {} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n", site.target);
        assert_eq!(exchange(&mut stream, &head, false).await.status, 421);
        // The address at a port the system gave a window's proxy is answered, and a post from that origin is the window's own.
        let proxied = format!("127.0.0.1:{}", if port == 54321 { 54322 } else { 54321 });
        assert_eq!(site.raw_host("GET", Some(&proxied), None, "").await.status, 200);
        assert_eq!(site.raw_host("GET", Some(&site.host), None, "").await.status, 200);
    }
    let proxied = "127.0.0.1:54321";
    assert_eq!(entry.raw_host("POST", Some(proxied), Some(&format!("http://{proxied}")), &body).await.status, 200);
    assert_eq!(shared_right(&entry).await, json!(true));
}

/// A scoped grant's reply scope belongs to its entry document alone. Every other document it serves is sandboxed and has
/// no scope, so a link from the entry exchanges nothing: the page stays on the grant's own address.
#[tokio::test]
async fn a_document_other_than_the_entry_of_a_scoped_grant_is_sandboxed_with_no_scope() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-scope-navigation").await;
    let folder = env.workspace_project_root.join("prefix");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<p>Entry</p>").unwrap();
    std::fs::write(folder.join("other page.html"), "<p>Other document</p>").unwrap();
    for scope in [json!({"scope": "row", "workspace_id": ROW}), json!({"scope": "all"})] {
        let direct = open_scoped(&mut a, &folder.join("index.html"), scope.clone()).await;
        assert_eq!(reply_scope(&direct).await, scope);
        assert_plain(&direct.raw("GET", None, "", "").await.headers);
        let parent = direct.target.rsplit_once('/').unwrap().0;
        let other = SiteUrl { target: format!("{parent}/other%20page.html"), ..direct.clone() };
        let file = other.raw("GET", None, "", "").await;
        assert_eq!(file.status, 200, "another document exchanges nothing");
        assert_eq!(file.body, b"<p>Other document</p>");
        assert_sandboxed(&file.headers);
        assert_eq!(reply_scope(&other).await, json!({"scope": "none"}));
        assert_eq!(reply_scope(&direct).await, scope, "the entry keeps its own scope");
    }
}

/// A page that uses root-relative links rides a pool port, whose cookie every earlier page on the port also holds, so it
/// is opened with no right: a reply scope or the shared right is refused, with words that say to use relative paths.
#[tokio::test]
async fn a_root_relative_page_is_refused_a_reply_scope_with_words_that_say_what_to_do() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-scope-pool").await;
    let folder = env.workspace_project_root.join("pool");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<script src=\"/a.js\"></script>").unwrap();
    std::fs::write(folder.join("a.js"), "// asset").unwrap();
    for (scope, shared) in [(json!({"scope": "row", "workspace_id": ROW}), false), (json!({"scope": "all"}), false), (json!({"scope": "none"}), true)] {
        let res = call(&mut a, 22, op::DOCS_OPEN, json!({"path": folder.join("index.html"), "direct": scope, "shared": shared})).await;
        assert_eq!(res.payload["code"], "rights_need_relative_urls", "{res:?}");
        let words = res.payload["error"].as_str().unwrap();
        assert!(words.contains("relative paths") && words.contains("assets/app.js"), "{words}");
        assert!(res.payload.get("url").is_none());
    }
    let open = open(&mut a, &folder.join("index.html")).await;
    assert!(open.target.contains("?secret="), "without a right the page opens on its pool port");
    assert_plain(&open.raw("GET", None, "", "").await.headers);
}

#[tokio::test]
async fn a_post_cannot_change_scope_and_an_unscoped_reply_is_refused() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-post-scope").await;
    let page = env.workspace_project_root.join("decision.html");
    for scope in [json!({"scope": "none"}), json!({"scope": "row", "workspace_id": ROW}), json!({"scope": "all"})] {
        let site = open_scoped(&mut a, &page, scope.clone()).await;
        let forged = json!({"scope": "all", "workspace_id": "another-row"});
        let res = site.post(json!({"verb": "states", "direct": forged, "reply_scope": forged})).await;
        assert_eq!(res.status, 200);
        assert_eq!(res.json()["reply_scope"], scope);
        let reply = site.post(json!({"verb": "reply", "handle": HANDLE, "text": "approve", "direct": forged})).await;
        if scope == json!({"scope": "none"}) {
            // No reply waits on the window's bar: an unscoped page is told why, and nothing is offered or typed.
            reply.code(403, "no_reply_scope");
            no_command(&mut a).await;
        } else {
            assert_eq!(reply.status, 200, "a scoped reply is rows' to deliver: {:?}", reply.json());
            assert!(reply.json()["receipt"]["outcome"].is_string(), "{:?}", reply.json());
            no_command(&mut a).await;
        }
        assert_eq!(reply_scope(&site).await, scope);
        let elsewhere = SiteUrl { target: site.target.replace("decision.html", "no-file-needed"), ..site.clone() };
        assert_eq!(reply_scope(&elsewhere).await, json!({"scope": "none"}), "a POST path beneath the nonce does not inherit entry authority");
    }
}

#[tokio::test]
async fn states_reports_the_shared_right_of_the_grant_and_an_ordinary_open_has_none() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-shared-states").await;
    let page = env.workspace_project_root.join("decision.html");
    let ordinary = open(&mut a, &page).await;
    assert_eq!(shared_right(&ordinary).await, json!(false), "an older window sends no field");
    let direct_only = open_scoped(&mut a, &page, json!({"scope": "row", "workspace_id": ROW})).await;
    assert_eq!(shared_right(&direct_only).await, json!(false), "a reply scope is not the shared right");
    let shared = open_shared(&mut a, &page, json!({"scope": "none"})).await;
    assert_eq!(shared_right(&shared).await, json!(true));
    assert_eq!(reply_scope(&shared).await, json!({"scope": "none"}), "the right is independent of the reply scope");
    let both = open_shared(&mut a, &page, json!({"scope": "row", "workspace_id": ROW})).await;
    assert_eq!(shared_right(&both).await, json!(true));
    assert_eq!(reply_scope(&both).await, json!({"scope": "row", "workspace_id": ROW}));
    assert_eq!(shared_right(&ordinary).await, json!(false), "another open's grant never has it");
    // The right adds no confinement rule and removes none: a page outside every workspace is refused as an ordinary open is.
    let outside = env._runtime_tmp.path().join("outside.html");
    std::fs::write(&outside, "<p>Outside</p>").unwrap();
    for shared in [false, true] {
        let refused = call(&mut a, 11, op::DOCS_OPEN, json!({"path": outside, "shared": shared})).await;
        assert_eq!(refused.payload["code"], "outside_workspace", "{refused:?}");
        assert!(refused.payload.get("url").is_none());
    }
}

#[tokio::test]
async fn a_document_other_than_the_entry_of_a_shared_grant_has_neither_right_and_the_entry_keeps_both() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-shared-navigation").await;
    let folder = env.workspace_project_root.join("shared-prefix");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<p>Entry</p>").unwrap();
    std::fs::write(folder.join("other page.html"), "<p>Other document</p>").unwrap();
    for scope in [json!({"scope": "none"}), json!({"scope": "row", "workspace_id": ROW}), json!({"scope": "all"})] {
        let entry = open_shared(&mut a, &folder.join("index.html"), scope.clone()).await;
        assert_eq!(shared_right(&entry).await, json!(true));
        let entry_file = entry.raw("GET", None, "", "").await;
        assert_eq!(entry_file.status, 200);
        assert_plain(&entry_file.headers);
        // A link in the page, `<a href="other page.html">`, is what a browser sends: the page's own nonce path.
        let parent = entry.target.rsplit_once('/').unwrap().0;
        let other = SiteUrl { target: format!("{parent}/other%20page.html"), ..entry.clone() };
        let file = other.raw("GET", None, "", "").await;
        assert_eq!(file.status, 200, "a shared grant exchanges nothing, scoped or not");
        assert_eq!(file.body, b"<p>Other document</p>");
        assert_sandboxed(&file.headers);
        assert_eq!((shared_right(&other).await, reply_scope(&other).await), (json!(false), json!({"scope": "none"})));
        let back = SiteUrl { target: other.target.replace("other%20page.html", "index.html"), ..other.clone() };
        assert_eq!((shared_right(&back).await, reply_scope(&back).await), (json!(true), scope.clone()));
        assert_eq!(back.target, entry.target, "the same address on the way back");
    }
}

/// The home page's site: the window's slot grant, with the reply scope `all` and the shared right, moves between two
/// documents of its folder and back: the entry (the map) has both rights each time and keeps its address, the other
/// document has neither, and the window's later opens do not end the grant.
#[tokio::test]
async fn the_home_pages_entry_keeps_its_address_and_both_rights_while_its_other_documents_have_neither() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-home-site").await;
    let folder = env.workspace_project_root.join("home-site");
    std::fs::create_dir_all(folder.join("space")).unwrap();
    std::fs::create_dir_all(folder.join("home")).unwrap();
    // The site's top is the outermost folder holding an index, so both documents are inside it.
    std::fs::write(folder.join("index.html"), "<p>Front</p>").unwrap();
    std::fs::write(folder.join("space/index.html"), "<p>Map</p>").unwrap();
    std::fs::write(folder.join("home/index.html"), "<p>Project</p>").unwrap();
    let map = open_slot(&mut a, 10, &folder.join("space/index.html"), "home_base", json!({"direct": {"scope": "all"}, "shared": true})).await;
    let map = SiteUrl::parse(map["url"].as_str().unwrap_or_else(|| panic!("{map}")));
    let prefix = map.target.split('/').nth(1).unwrap().to_string();
    let project = SiteUrl { target: format!("/{prefix}/home/index.html"), ..map.clone() };
    let all = json!({"scope": "all"});
    let rights = |own: bool| if own { (all.clone(), json!(true)) } else { (json!({"scope": "none"}), json!(false)) };
    for (page, name, own) in [(&project, "project", false), (&map, "map", true), (&project, "project again", false), (&map, "map again", true)] {
        assert_eq!(page.raw("GET", None, "", "").await.status, 200, "{name}");
        assert_eq!((reply_scope(page).await, shared_right(page).await), rights(own), "{name}");
    }
    // Nine ordinary opens by the same window (the eight-site limit is passed) leave the page's address alive.
    for i in 0..9 {
        let page = env.workspace_project_root.join(format!("later-{i}.html"));
        std::fs::write(&page, "<p>later</p>").unwrap();
        let reply = call(&mut a, 20 + i, op::DOCS_OPEN, json!({"path": page})).await.payload;
        assert!(reply["url"].is_string(), "{reply}");
    }
    assert_eq!(reply_scope(&map).await, all, "eight later opens did not end the home page");
    assert_eq!(reply_scope(&project).await, json!({"scope": "none"}));
}

/// The right is the window's to give, and only to a page that rides the prefix server: a connection of no window is
/// refused, and so is a page whose root-relative links put it on a pool port (whose cookie an earlier page on the port
/// also holds). The same page opens without the right.
#[tokio::test]
async fn the_shared_right_is_refused_to_a_connection_of_no_window_and_to_a_pool_page() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-shared-refused").await;
    let page = env.workspace_project_root.join("decision.html");
    let (mut session, _) = support::connect_and_hello(&env.socket_path).await;
    let refused = call(&mut session, 20, op::DOCS_OPEN, json!({"path": page, "shared": true})).await;
    assert_eq!(refused.payload["code"], "not_a_window", "{refused:?}");
    assert!(refused.payload.get("url").is_none());
    let ordinary = call(&mut session, 21, op::DOCS_OPEN, json!({"path": page})).await;
    assert!(ordinary.payload["url"].is_string(), "the same page opens without the right: {ordinary:?}");
    let folder = env.workspace_project_root.join("shared-pool");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<script src=\"/a.js\"></script>").unwrap();
    std::fs::write(folder.join("a.js"), "// asset").unwrap();
    for scope in [json!({"scope": "none"}), json!({"scope": "row", "workspace_id": ROW})] {
        let res = call(&mut a, 22, op::DOCS_OPEN,
            json!({"path": folder.join("index.html"), "direct": scope, "shared": true})).await;
        assert_eq!(res.payload["code"], "rights_need_relative_urls", "{res:?}");
        assert!(res.payload.get("url").is_none());
    }
    let open = open(&mut a, &folder.join("index.html")).await;
    assert!(open.target.contains("?secret="), "without the right the page opens on its pool port");
    assert_eq!(shared_right(&open).await, json!(false));
}

#[tokio::test]
async fn a_post_cannot_set_the_shared_right_and_a_page_it_opens_or_embeds_has_none() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-shared-post").await;
    let page = env.workspace_project_root.join("decision.html");
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "workspace_id": ROW, "state": "blocked",
        "question": format!("Land it? Page: {}", page.display())}));
    let ordinary = open(&mut a, &page).await;
    let forged = SiteUrl { target: format!("{}?shared=true", ordinary.target), ..ordinary.clone() };
    let res = forged.post(json!({"verb": "states", "shared": true, "direct": {"scope": "all"}, "reply_scope": {"scope": "all"}})).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.json()["shared"], json!(false), "neither a body nor a query field raises it");
    let elsewhere = SiteUrl { target: ordinary.target.replace("decision.html", "no-file-needed"), ..ordinary.clone() };
    assert_eq!(shared_right(&elsewhere).await, json!(false));
    let caller = queue_shared(&env, &mut a).await;
    assert_eq!(shared_right(&caller).await, json!(true));
    // The window's redemption of a page the shared page asked to open is the row's own grant: a wider request in it is ignored.
    assert_eq!(caller.post(json!({"verb": "open", "handle": HANDLE, "shared": true})).await.status, 202);
    let args = command(&mut a, "docs").await;
    let res = call(&mut a, 11, op::DOCS_OPEN, json!({"path": args["path"], "direct": {"scope": "all"}, "shared": true})).await;
    let opened = SiteUrl::parse(res.payload["url"].as_str().unwrap());
    assert_eq!(shared_right(&opened).await, json!(false), "a page a shared page asks to open is another grant");
    let framed = caller.post(json!({"verb": "open", "handle": HANDLE, "embed": true})).await;
    assert_eq!(framed.status, 200, "{:?}", framed.json());
    let framed = SiteUrl { target: framed.json()["url"].as_str().unwrap().to_string(), ..caller.clone() };
    assert_eq!(shared_right(&framed).await, json!(false), "an embedded page is another grant");
    assert_eq!(shared_right(&caller).await, json!(true));
}

/// A daemon with nothing joined always has the shared operations: each verb answers `not_joined` from them, with words
/// naming the command, and the daemon's own ops say so and refuse text that is no invitation; a window's read of the project
/// tree and its open of a place say it too.
#[tokio::test]
async fn a_daemon_that_has_joined_nothing_answers_the_shared_verbs_not_joined_naming_the_command() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-shared-not-joined").await;
    let page = queue_shared(&env, &mut a).await;
    let sets = json!([{"kind": "task", "id": "a", "field": "title", "expected": null, "value": "Fit"}]);
    for request in [json!({"verb": "shared.read"}), json!({"verb": "shared.change", "sets": sets}), json!({"verb": "shared.dismiss", "change_id": "c"})] {
        let res = page.post(request.clone()).await;
        let answer = res.json();
        assert_eq!((res.status, answer["code"].as_str()), (409, Some("not_joined")), "{request}: {answer}");
        assert!(answer["error"].as_str().unwrap().contains("sotd shared join"), "{answer}");
    }
    let status = call(&mut a, 30, op::SHARED_STATUS, json!({})).await;
    assert_eq!(status.payload["line"], "shared workspace: not joined", "{status:?}");
    let join = call(&mut a, 31, op::SHARED_JOIN, json!({"invitation": "not an invitation"})).await;
    assert!(join.payload["error"].as_str().unwrap().starts_with("this is not an invitation:"), "{join:?}");
    assert!(join.payload.get("workspace").is_none());
    let made = [(op::SHARED_NODE, json!({"type": "project", "name": "Drift"})), (op::SHARED_INVITE, json!({"node": "Drift", "level": "see", "name": "Ben"}))];
    for (n, (verb, payload)) in made.into_iter().enumerate() {
        let said = call(&mut a, 32 + n as u64, verb, payload).await;
        assert!(said.payload["error"].as_str().unwrap().contains("sotd shared join"), "{said:?}");
    }
    // A window's read of the project tree and its open of a place reach the daemon's own handlers (not the unknown-op
    // answer) and say the same.
    for (n, verb, payload) in [(34, op::SHARED_PROJECTS, json!({})), (35, op::SHARED_OPEN_PLACE, json!({"place": {"pointer": "0".repeat(32), "address": "/srv/data/run3"}}))] {
        let said = call(&mut a, n, verb, payload).await;
        assert_eq!(said.payload["code"], "not_joined", "{said:?}");
        assert!(said.payload["error"].as_str().unwrap().contains("sotd shared join"), "{said:?}");
    }
}

/// The page's read of the project tree needs the shared right (403 `no_shared_scope`) and, with nothing joined, says
/// `not_joined` (409) with words naming the command to join, as the other shared verbs do; a malformed `after` is a 400.
#[tokio::test]
async fn the_shared_projects_verb_needs_the_shared_right_and_says_not_joined() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-projects-not-joined").await;
    queue(&env, &mut a).await.post(json!({"verb": "shared.projects"})).await.code(403, "no_shared_scope");
    let page = queue_shared(&env, &mut a).await;
    for request in [json!({"verb": "shared.projects"}), json!({"verb": "shared.projects", "after": 3})] {
        let res = page.post(request.clone()).await;
        let answer = res.json();
        assert_eq!((res.status, answer["code"].as_str()), (409, Some("not_joined")), "{request}: {answer}");
        assert!(answer["error"].as_str().unwrap().contains("sotd shared join"), "{answer}");
    }
    page.post(json!({"verb": "shared.projects", "after": "3"})).await.code(400, "bad_request");
}

async fn queue_shared(env: &Env, conn: &mut Conn) -> SiteUrl {
    open_shared(conn, &env.daemon_project_root.join("queue/index.html"), json!({"scope": "none"})).await
}

async fn queue(env: &Env, conn: &mut Conn) -> SiteUrl {
    open(conn, &env.daemon_project_root.join("queue/index.html")).await
}

async fn command(conn: &mut Conn, cmd: &str) -> Value {
    tokio::time::timeout(BOUND, async {
        loop {
            let (frame, _) = codec::read_frame(conn).await.expect("window frame");
            if frame.kind == Kind::Evt && frame.op == op::FE_COMMAND {
                assert_eq!(frame.payload["cmd"], cmd);
                assert_eq!(frame.payload["target"], "fe@test-window");
                return frame.payload["args"].clone();
            }
        }
    }).await.expect("command for page's window")
}

async fn no_command(conn: &mut Conn) {
    let got = tokio::time::timeout(QUIET, async {
        loop {
            let (frame, _) = codec::read_frame(conn).await.expect("window still connected");
            if frame.kind == Kind::Evt && frame.op == op::FE_COMMAND { return frame; }
        }
    }).await;
    assert!(got.is_err(), "unexpected command: {got:?}");
}

#[tokio::test]
async fn a_go_to_reaches_only_the_window_that_opened_the_page() {
    let _serial = SERIAL.lock().await;
    let (env, mut old) = setup("page-route").await;
    let site_a = queue(&env, &mut old).await;
    let mut b = window(&env, "window-b").await;
    let site_b = queue(&env, &mut b).await;
    let mut newest = window(&env, "window-a").await;
    assert_eq!(site_a.post(json!({"verb": "goto", "handle": HANDLE})).await.status, 202);
    assert_eq!(command(&mut newest, "goto_workspace").await, json!({"workspace": ROW}));
    tokio::join!(no_command(&mut old), no_command(&mut b));
    assert_eq!(site_b.post(json!({"verb": "goto", "handle": HANDLE})).await.status, 202);
    assert_eq!(command(&mut b, "goto_workspace").await, json!({"workspace": ROW}));
    tokio::join!(no_command(&mut old), no_command(&mut newest));
}

/// `select` goes by `goto`'s route: to the window that opened the page, and to no other, whichever is newer; a page without
/// the shared right is refused and no command is sent.
#[tokio::test]
async fn a_select_reaches_only_the_window_that_opened_the_page() {
    let _serial = SERIAL.lock().await;
    let (env, mut old) = setup("page-select-route").await;
    let site_a = queue_shared(&env, &mut old).await;
    let mut b = window(&env, "window-b").await;
    let site_b = queue_shared(&env, &mut b).await;
    let mut newest = window(&env, "window-a").await;
    assert_eq!(site_a.post(json!({"verb": "select", "node": "n1", "open": true})).await.status, 202);
    assert_eq!(command(&mut newest, "projects_select").await, json!({"node": "n1", "open": true}));
    tokio::join!(no_command(&mut old), no_command(&mut b));
    assert_eq!(site_b.post(json!({"verb": "select"})).await.status, 202);
    assert_eq!(command(&mut b, "projects_select").await, json!({"node": "", "open": false}));
    tokio::join!(no_command(&mut old), no_command(&mut newest));
    let ordinary = queue(&env, &mut old).await;
    ordinary.post(json!({"verb": "select", "node": "n1"})).await.code(403, "no_shared_scope");
    tokio::join!(no_command(&mut old), no_command(&mut b), no_command(&mut newest));
}

#[tokio::test]
async fn a_verb_without_its_sites_capability_or_from_another_origin_is_refused() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-auth").await;
    let site = queue(&env, &mut a).await;
    let body = json!({"verb": "goto", "handle": HANDLE});
    assert_eq!(site.post(body.clone()).await.status, 202);
    command(&mut a, "goto_workspace").await;
    let unknown = SiteUrl { target: "/unknown/index.html".into(), ..site.clone() };
    assert_eq!(unknown.post(body.clone()).await.status, 404);
    let foreign = site.foreign_origin();
    for origin in [None, Some("null"), Some(foreign.as_str())] {
        site.raw("POST", origin, "", &body.to_string()).await.code(403, "forbidden");
    }
    // A pool site's cookie travels across loopback ports: Origin still has to match.
    let pool_root = env.workspace_project_root.join("pool");
    std::fs::create_dir_all(&pool_root).unwrap();
    std::fs::write(pool_root.join("index.html"), "<script src=\"/a.js\"></script>").unwrap();
    std::fs::write(pool_root.join("a.js"), "").unwrap();
    let pool = open(&mut a, &pool_root.join("index.html")).await;
    let first = pool.raw("GET", None, "", "").await;
    assert_eq!(first.status, 200);
    let cookie = first.headers.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap().split(';').next().unwrap();
    let bare = SiteUrl { target: pool.target.split('?').next().unwrap().into(), ..pool.clone() };
    bare.post(body.clone()).await.code(403, "forbidden");
    let header = format!("Cookie: {cookie}\r\n");
    bare.raw("POST", Some(&bare.foreign_origin()), &header, &body.to_string()).await.code(403, "forbidden");
    no_command(&mut a).await;
    let origin = format!("http://{}", bare.host);
    bare.raw("POST", Some(&origin), &header, &body.to_string()).await.code(403, "forbidden");
    assert_eq!(pool.raw("POST", Some(&origin), &header, &body.to_string()).await.status, 202);
    command(&mut a, "goto_workspace").await;
}

#[tokio::test]
async fn read_states_lists_every_session_with_its_question_parts() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-states").await;
    let page = env.workspace_project_root.join("decision.html");
    let question = format!("Land it? Options: (a) merge; (b) send back. Recommend (a). Page: {}", page.display());
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST.to_uppercase(), "workspace_id": ROW, "repo": "demo",
        "state": "blocked", "summary": question, "question": question, "waiting": "build",
        "status_at": "status-time", "last_seen": "seen-time"}));
    set_entry(&env, "outside", json!({"host": TEST_STATE_HOST, "state": "waiting", "waiting": "job"}));
    set_entry(&env, "foreign", json!({"host": "other-daemon", "workspace_id": ROW, "state": "blocked"}));
    set_entry(&env, "unknown-host", json!({"state": "idle"}));
    let site = queue(&env, &mut a).await;
    let res = site.post(json!({"verb": "states"})).await;
    assert_eq!(res.status, 200);
    let body = res.json();
    assert_eq!(body["ok"], true);
    let rows = body["rows"].as_array().unwrap();
    assert_eq!(rows.iter().map(|r| r["handle"].as_str().unwrap()).collect::<Vec<_>>(), vec!["outside", HANDLE]);
    let row = &rows[1];
    assert_eq!(row["row"], ROW);
    assert_eq!(row["question"], "Land it?");
    assert_eq!(row["options"], json!([{"key": "a", "text": "merge"}, {"key": "b", "text": "send back"}]));
    assert_eq!(row["recommend"], "a");
    assert_eq!(row["page"], page.to_str().unwrap());
    for (key, value) in [("repo", "demo"), ("state", "blocked"), ("waiting", "build"), ("status_at", "status-time"), ("last_seen", "seen-time")] {
        assert_eq!(row[key], value);
    }
    let unpaged = question.split(" Page:").next().unwrap();
    assert_eq!(row["summary"], unpaged, "the summary without its page clause, which is the row's page");
    for key in ["row", "repo", "summary", "question", "recommend", "page", "status_at", "last_seen"] {
        assert_eq!(rows[0][key], "", "absent {key}");
    }
    assert_eq!(rows[0]["options"], json!([]));
    // No cached answer: the next request reads the new question.
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "question": "Changed?"}));
    assert_eq!(site.post(json!({"verb": "states"})).await.json()["rows"][1]["question"], "Changed?");
}

#[tokio::test]
async fn open_opens_only_the_page_the_rows_question_names_inside_its_folder() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-open").await;
    let site = queue(&env, &mut a).await;
    let page = env.workspace_project_root.join("decision.html");
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "question": format!("Decide? Page: {}", page.display())}));
    let res = site.post(json!({"verb": "open", "handle": HANDLE, "path": "ignored.html"})).await;
    assert_eq!(res.status, 202);
    let args = command(&mut a, "docs").await;
    assert_eq!(args["workspace"], ROW);
    let mut b = window(&env, "other-open-window").await;
    let wrong_owner = call(&mut b, 11, op::DOCS_OPEN, json!({"path": args["path"]})).await;
    assert_eq!(wrong_owner.payload["code"], "page_gone", "{wrong_owner:?}");
    let opened = call(&mut a, 11, op::DOCS_OPEN, json!({"path": args["path"]})).await;
    let granted = SiteUrl::parse(opened.payload["url"].as_str().expect("granted page URL"));
    assert_eq!(granted.raw("GET", None, "", "").await.body.as_slice(), b"<p>Decision</p>");
    let outside = env.daemon_project_root.join("outside.html");
    std::fs::write(&outside, "outside").unwrap();
    let mut paths = vec![outside.clone(), "relative.html".into(), env.workspace_project_root.join("missing.html")];
    #[cfg(unix)]
    {
        let link = env.workspace_project_root.join("linked.html");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        paths.push(link);
    }
    #[cfg(windows)]
    {
        let link = env.workspace_project_root.join("linked.html");
        std::os::windows::fs::symlink_file(&outside, &link).expect("the test runner must allow a scratch symlink");
        paths.push(link);
    }
    for path in paths {
        set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "question": format!("Decide? Page: {}", path.display())}));
        site.post(json!({"verb": "open", "handle": HANDLE})).await.code(403, "page_outside");
    }
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "question": "No page"}));
    site.post(json!({"verb": "open", "handle": HANDLE})).await.code(409, "no_page");
    no_command(&mut a).await;
}

/// Red at the first landing by behavior: its later docs.open follows the replacement into another known row.
#[tokio::test]
async fn a_decision_page_replaced_after_the_verb_cannot_escape_its_row() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-swap").await;
    let site = queue(&env, &mut a).await;
    let page = env.workspace_project_root.join("decision.html");
    let outside = env.daemon_project_root.join("other-row.html");
    std::fs::write(&outside, "other row's private page").unwrap();
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "question": format!("Decide? Page: {}", page.display())}));
    assert_eq!(site.post(json!({"verb": "open", "handle": HANDLE})).await.status, 202);
    let args = command(&mut a, "docs").await;
    std::fs::remove_file(&page).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, &page).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(&outside, &page).expect("the runner must allow a scratch symlink");
    let opened = call(&mut a, 12, op::DOCS_OPEN, json!({"path": args["path"]})).await;
    let granted = SiteUrl::parse(opened.payload["url"].as_str().expect("row-confined page URL"));
    let reply = granted.raw("GET", None, "", "").await;
    assert_eq!(reply.status, 403, "{}", String::from_utf8_lossy(&reply.body));
    assert!(!reply.body.windows(b"private page".len()).any(|w| w == b"private page"));
    let nonce = granted.target.split('/').nth(1).unwrap();
    for path in ["../other-row.html", ".git/config"] {
        let forbidden = SiteUrl { target: format!("/{nonce}/{path}"), ..granted.clone() };
        assert_eq!(forbidden.raw("GET", None, "", "").await.status, 403);
    }
}

/// Red at b9a079069 by behavior: a different directory at the same pathname serves the other row's bytes.
#[cfg(unix)]
#[tokio::test]
async fn a_decision_grant_refuses_a_row_folder_replaced_after_the_grant() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-root-swap").await;
    let site = queue(&env, &mut a).await;
    let page = env.workspace_project_root.join("decision.html");
    std::fs::write(env.daemon_project_root.join("decision.html"), "other row's private bytes").unwrap();
    set_entry(&env, HANDLE, json!({"host": TEST_STATE_HOST, "question": format!("Decide? Page: {}", page.display())}));
    assert_eq!(site.post(json!({"verb": "open", "handle": HANDLE})).await.status, 202);
    let args = command(&mut a, "docs").await;
    let opened = call(&mut a, 12, op::DOCS_OPEN, json!({"path": args["path"]})).await;
    let granted = SiteUrl::parse(opened.payload["url"].as_str().unwrap());
    assert_eq!(granted.raw("GET", None, "", "").await.body.as_slice(), b"<p>Decision</p>");
    std::fs::create_dir(env.workspace_project_root.join("assets")).unwrap();
    std::fs::write(env.workspace_project_root.join("assets/app.js"), "relative asset").unwrap();
    let prefix = granted.target.rsplit_once('/').unwrap().0;
    let asset = SiteUrl { target: format!("{prefix}/assets/app.js"), ..granted.clone() };
    assert_eq!(asset.raw("GET", None, "", "").await.body.as_slice(), b"relative asset");
    let original = env._tmp.path().join("original-row");
    std::fs::rename(&env.workspace_project_root, &original).unwrap();
    std::os::unix::fs::symlink(&env.daemon_project_root, &env.workspace_project_root).unwrap();
    let reply = granted.raw("GET", None, "", "").await;
    assert!(matches!(reply.status, 403 | 404), "the replacement link is refused: {}", String::from_utf8_lossy(&reply.body));
    // A plain directory replacement defeats canonical-path equality too, so this is the behavioral red control.
    std::fs::remove_file(&env.workspace_project_root).unwrap();
    std::fs::rename(&env.daemon_project_root, &env.workspace_project_root).unwrap();
    let reply = granted.raw("GET", None, "", "").await;
    assert_eq!(reply.status, 403, "a different folder at the same path is refused: {}", String::from_utf8_lossy(&reply.body));
    std::fs::rename(&env.workspace_project_root, &env.daemon_project_root).unwrap();
    std::fs::rename(&original, &env.workspace_project_root).unwrap();
    assert_eq!(granted.raw("GET", None, "", "").await.body.as_slice(), b"<p>Decision</p>");
}

/// Red at the first landing by behavior: a damaged registry answered 200 with an empty rows array.
#[tokio::test]
async fn a_registry_failure_is_visible_and_recovers_on_the_next_read() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-registry-error").await;
    let site = queue(&env, &mut a).await;
    for bytes in [b"not JSON".as_slice(), b"{\"agents\":null}", b""] {
        support::set_registry_fixture(&env.comm_root, support::RegistryFixture::Bytes(bytes));
        site.post(json!({"verb": "states"})).await.code(500, "handler_error");
    }
    // A directory is unreadable as registry bytes even when tests run as root.
    support::set_registry_fixture(&env.comm_root, support::RegistryFixture::Directory);
    site.post(json!({"verb": "states"})).await.code(500, "handler_error");
    support::set_registry_fixture(&env.comm_root, support::RegistryFixture::Missing);
    site.post(json!({"verb": "states"})).await.code(500, "handler_error");
    support::set_registry_fixture(&env.comm_root, support::RegistryFixture::Bytes(b"{\"agents\":{}}"));
    let reply = site.post(json!({"verb": "states"})).await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.json()["rows"], json!([]));
}

/// Red at the first landing by behavior: the old document rides the new document's browser cookie.
#[tokio::test]
async fn a_reassigned_pool_port_refuses_the_old_document_with_the_new_cookie() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-pool-grant").await;
    let root = env.workspace_project_root.join("pool");
    std::fs::create_dir(&root).unwrap();
    let entry = root.join("index.html");
    std::fs::write(&entry, "<script src=\"/a.js\"></script>").unwrap();
    let old = open(&mut a, &entry).await;
    assert_eq!(old.raw("GET", None, "", "").await.status, 200, "A's document loads before A goes away");
    let mut held = Vec::new();
    for i in 0..3 {
        let mut window = window(&env, &format!("pool-held-{i}")).await;
        open(&mut window, &entry).await;
        held.push(window);
    }
    drop(a);
    // A successful states read needs no window; goto shows when the roster sees A away.
    support::poll_until(|| async {
        (old.post(json!({"verb": "goto", "handle": HANDLE})).await.status == 503).then_some(())
    }, BOUND, "pool window A away").await;
    let mut b = window(&env, "pool-new").await;
    let new = open(&mut b, &entry).await;
    assert_eq!(old.host, new.host, "B takes A's away port");
    let first = new.raw("GET", None, "", "").await;
    assert_eq!(first.status, 200);
    let cookie = first.headers.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap().split(';').next().unwrap();
    let headers = format!("Cookie: {cookie}\r\n");
    let origin = format!("http://{}", new.host);
    let body = json!({"verb": "goto", "handle": HANDLE}).to_string();
    let bare = SiteUrl { target: old.target.split('?').next().unwrap().into(), ..old.clone() };
    bare.raw("POST", Some(&origin), &headers, &body).await.code(403, "forbidden");
    old.raw("POST", Some(&origin), &headers, &body).await.code(403, "forbidden");
    no_command(&mut b).await;
    let accepted = new.raw("POST", Some(&origin), &headers, &body).await;
    assert_eq!(accepted.status, 202);
    assert!(!accepted.headers.contains("Set-Cookie:"), "a verb never replaces the browser's file cookie");
    command(&mut b, "goto_workspace").await;
}

#[tokio::test]
async fn a_page_keeps_working_after_it_opens_another() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-sites").await;
    let first = queue(&env, &mut a).await;
    let decision = env.workspace_project_root.join("decision.html");
    for _ in 0..7 { open(&mut a, &decision).await; }
    assert_eq!(first.raw("GET", None, "", "").await.status, 200);
    assert_eq!(first.post(json!({"verb": "states"})).await.status, 200);
    open(&mut a, &decision).await;
    assert_eq!(first.raw("GET", None, "", "").await.status, 404);
    assert_eq!(first.post(json!({"verb": "states"})).await.status, 404);
}

#[tokio::test]
async fn a_page_whose_window_is_away_is_answered_503() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-away").await;
    let site = queue(&env, &mut a).await;
    drop(a);
    let refused = support::poll_until(|| async {
        let res = site.post(json!({"verb": "goto", "handle": HANDLE})).await;
        (res.status == 503).then_some(res)
    }, BOUND, "window away").await;
    refused.code(503, "window_gone");
    assert_eq!(site.post(json!({"verb": "states"})).await.status, 200);
    let mut back = window(&env, "window-a").await;
    assert_eq!(site.post(json!({"verb": "goto", "handle": HANDLE})).await.status, 202);
    command(&mut back, "goto_workspace").await;
}

#[tokio::test]
async fn two_requests_ride_one_connection() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-keep").await;
    let site = queue(&env, &mut a).await;
    let mut stream = site.connect().await;
    let body = json!({"verb": "states"}).to_string();
    let request = format!("POST {} HTTP/1.1\r\nHost: {}\r\nOrigin: http://{}\r\nContent-Length: {}\r\n\r\n{body}", site.target, site.host, site.host, body.len());
    // Pipeline a second request behind the first body to exercise bytes read past each head.
    let res = exchange(&mut stream, &format!("{request}{request}"), false).await;
    assert_eq!(res.status, 200);
    assert!(!res.headers.contains("Connection: close"));
    assert_eq!(exchange(&mut stream, "", false).await.status, 200);
    let get = format!("GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n", site.target, site.host);
    assert_eq!(exchange(&mut stream, &get, false).await.status, 200);
    let mut byte = [0; 1];
    assert_eq!(tokio::time::timeout(BOUND, stream.read(&mut byte)).await.unwrap().unwrap(), 0);
}

#[tokio::test]
async fn page_verbs_work_through_the_page_proxy_with_the_windows_local_origin() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-proxy").await;
    let site = queue(&env, &mut a).await;
    let port: u16 = site.host.rsplit_once(':').unwrap().1.parse().unwrap();
    let mut proxy = support::handoff(&env.socket_path, &Frame::req(2, op::PROXY_CONNECT, json!({"port": port}))).await;
    let (res, _) = tokio::time::timeout(BOUND, codec::read_frame(&mut proxy)).await.unwrap().unwrap();
    assert_eq!(res.payload["ok"], true, "{res:?}");
    // The browser sees a port chosen by the window, not the daemon's listener port.
    let local = "127.0.0.1:54321";
    for verb in ["states", "goto"] {
        let body = json!({"verb": verb, "handle": HANDLE}).to_string();
        let request = format!("POST {} HTTP/1.1\r\nHost: {local}\r\nOrigin: http://{local}\r\nContent-Length: {}\r\n\r\n{body}", site.target, body.len());
        let reply = exchange(&mut proxy, &request, false).await;
        assert_eq!(reply.status, if verb == "states" { 200 } else { 202 });
        assert_eq!(reply.json()["ok"], true);
    }
    command(&mut a, "goto_workspace").await;
}

/// A window of any release reaches a page on the rights listener as it reaches every other served port: `proxy.connect`
/// dials the port the page's URL names, and the daemon's allowlist holds the rights listener's as well as the plain one's.
#[tokio::test]
async fn the_page_proxy_reaches_the_rights_listener() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-proxy-rights").await;
    let entry = open_shared(&mut a, &env.daemon_project_root.join("queue/index.html"), json!({"scope": "all"})).await;
    let mut proxy = support::handoff(&env.socket_path, &Frame::req(2, op::PROXY_CONNECT, json!({"port": entry.port()}))).await;
    let (res, _) = tokio::time::timeout(BOUND, codec::read_frame(&mut proxy)).await.unwrap().unwrap();
    assert_eq!(res.payload["ok"], true, "{res:?}");
    let local = "127.0.0.1:54322";
    let body = json!({"verb": "states"}).to_string();
    let request = format!("POST {} HTTP/1.1\r\nHost: {local}\r\nOrigin: http://{local}\r\nContent-Length: {}\r\n\r\n{body}", entry.target, body.len());
    let reply = exchange(&mut proxy, &request, false).await;
    assert_eq!(reply.status, 200);
    assert_eq!((reply.json()["reply_scope"].clone(), reply.json()["shared"].clone()), (json!({"scope": "all"}), json!(true)));
}

#[tokio::test]
async fn a_handle_that_binds_no_row_here_is_refused() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-not-row").await;
    let site = queue(&env, &mut a).await;
    set_entry(&env, "outside", json!({"host": TEST_STATE_HOST}));
    set_entry(&env, "foreign", json!({"host": "other-daemon", "workspace_id": ROW}));
    // Even a name declared on a local row may not borrow a foreign registry entry.
    set_entry(&env, HANDLE, json!({"host": "other-daemon", "workspace_id": ROW}));
    for verb in ["goto", "open", "reply"] {
        for handle in ["outside", "missing", "foreign", HANDLE] {
            let res = site.post(json!({"verb": verb, "handle": handle, "text": "approve"})).await;
            res.code(409, "not_a_row");
            if handle == "foreign" || handle == HANDLE {
                assert!(res.json()["error"].as_str().unwrap().contains("other-daemon"));
            }
        }
    }
    no_command(&mut a).await;
}

#[tokio::test]
async fn malformed_verbs_and_unframed_or_oversize_bodies_run_nothing() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-bodies").await;
    let site = queue(&env, &mut a).await;
    for body in ["[]", "null", "{", "{}", "{\"verb\":\"goto\"}", "{\"verb\":\"open\",\"handle\":1}", "{\"verb\":\"reply\",\"handle\":\"row-here\"}", "{\"verb\":\"reply\",\"handle\":\"row-here\",\"text\":1}", "{\"verb\":\"confirm\"}"] {
        site.raw("POST", Some(&format!("http://{}", site.host)), "", body).await.code(400, "bad_request");
    }
    for (framing, status) in [("", 411), ("Transfer-Encoding: chunked\r\n", 411), ("Content-Length: 4097\r\n", 413), ("Content-Length: nope\r\n", 411), ("Content-Length: 2\r\nContent-Length: 2\r\n", 411)] {
        let mut stream = site.connect().await;
        let req = format!("POST {} HTTP/1.1\r\nHost: {}\r\nOrigin: http://{}\r\n{framing}\r\n", site.target, site.host, site.host);
        assert_eq!(exchange(&mut stream, &req, false).await.status, status);
    }
    let body = format!("{{\"verb\":\"states\"}}{}", " ".repeat(4096 - 17));
    assert_eq!(body.len(), 4096);
    assert_eq!(site.raw("POST", Some(&format!("http://{}", site.host)), "", &body).await.status, 200);
    for method in ["OPTIONS", "PUT", "DELETE", "PATCH"] {
        assert_eq!(site.raw(method, None, "", "").await.status, 405);
    }
    assert_eq!(site.raw("HEAD", None, "", "").await.status, 200);
    no_command(&mut a).await;
}

/// Hostile text is refused as bad_text, and a valid line from an unscoped page is refused as no_reply_scope: no window
/// is offered either.
#[tokio::test]
async fn a_reply_with_hostile_text_is_refused_and_opens_no_bar() {
    let _serial = SERIAL.lock().await;
    let (env, mut old) = setup("page-reply").await;
    let site = queue(&env, &mut old).await;
    let mut other = window(&env, "window-b").await;
    let mut newest = window(&env, "window-a").await;
    for text in ["\u{1b}[201~", "a\nb", "", "   ", "a\rb", "\u{2066}"] {
        site.post(json!({"verb": "reply", "handle": HANDLE, "text": text})).await.code(400, "bad_text");
    }
    site.post(json!({"verb": "reply", "handle": HANDLE, "text": "a".repeat(513)})).await.code(400, "bad_text");
    tokio::join!(no_command(&mut old), no_command(&mut other), no_command(&mut newest));
    for text in ["approve", " /clear "] {
        site.post(json!({"verb": "reply", "handle": HANDLE, "text": text})).await.code(403, "no_reply_scope");
    }
    tokio::join!(no_command(&mut old), no_command(&mut other), no_command(&mut newest));
}

/// Red at the base: fe.command.send publishes the reserved command.
#[tokio::test]
async fn a_session_cannot_open_a_reply_bar() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-reserved").await;
    let mut b = window(&env, "window-b").await;
    let (mut sender, _) = support::connect_and_hello(&env.socket_path).await;
    for target in [Value::Null, json!("fe@test-window")] {
        let res = call(&mut sender, 90, op::FE_COMMAND_SEND, json!({
            "cmd": "page_reply", "target": target,
            "args": {"workspace": ROW, "handle": HANDLE, "line": "[sot-page] approve"}
        })).await;
        assert_eq!(res.payload["code"], "reserved", "{res:?}");
        assert!(res.payload["error"].as_str().unwrap().contains("page_reply"));
        tokio::join!(no_command(&mut a), no_command(&mut b));
    }
}


#[tokio::test]
async fn page_reply_rechecks_the_mark_the_handle_and_the_target_without_resuming_it() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("page-delivery-refusals").await;
    let send = |workspace: &str, handle: &str, line: &str| json!({
        "workspace_id": workspace, "handle": handle, "line": line
    });
    for line in ["approve", "[sot-page] a\nb", "[sot-page]  approve"] {
        let res = call(&mut a, 101, "page.reply", send(ROW, HANDLE, line)).await;
        assert_eq!(res.payload["outcome"], "refused", "{res:?}");
        assert!(res.payload["detail"].as_str().unwrap().starts_with("reply"), "{res:?}");
    }
    let res = call(&mut a, 102, "page.reply", send("missing-row", HANDLE, "[sot-page] approve")).await;
    assert_eq!(res.payload["code"], "unknown_workspace", "{res:?}");
    let res = call(&mut a, 103, "page.reply", send(ROW, "stale-handle", "[sot-page] approve")).await;
    assert_eq!(res.payload["outcome"], "refused", "{res:?}");
    assert_eq!(res.payload["detail"], "handle_changed");
    let res = call(&mut a, 104, "page.reply", send(ROW, HANDLE, "[sot-page] approve")).await;
    assert_eq!(res.payload["outcome"], "refused", "{res:?}");
    assert_eq!(res.payload["detail"], "not_typeable", "an inert or Codex row cannot be typed into");
    // A stopped Claude row exercises the Ready check without starting any process.
    env.seed_capsule_toml("stopped-reply", "stopped-slug", &env.workspace_project_root, "claude");
    env.seed_capsule_toml("codex-reply", "codex-reply", &env.workspace_project_root, "codex");
    env.kill_daemon_bounded().await;
    env.spawn_sotd_with_env(&[("SOT_DOCS_PORT", "0"), ("SOT_VIDEO_PORT", "0")]);
    let mut back = window(&env, "window-a").await;
    let joined = call(&mut back, 105, op::AGENT_JOIN, json!({"workspace_id": "stopped-reply", "handle": "stopped-handle"})).await;
    assert_eq!(joined.payload["ok"], true);
    let res = call(&mut back, 106, "page.reply", send("stopped-reply", "stopped-handle", "[sot-page] approve")).await;
    assert_eq!(res.payload["outcome"], "not_ready", "{res:?}");
    let alias = call(&mut back, 107, "page.reply", send("stopped-slug", "stopped-handle", "[sot-page] approve")).await;
    assert_eq!(alias.payload["code"], "unknown_workspace");
    let joined = call(&mut back, 108, op::AGENT_JOIN, json!({"workspace_id": "codex-reply", "handle": "codex-handle"})).await;
    assert_eq!(joined.payload["ok"], true);
    let codex = call(&mut back, 109, "page.reply", send("codex-reply", "codex-handle", "[sot-page] approve")).await;
    assert_eq!(codex.payload["outcome"], "refused");
    assert_eq!(codex.payload["detail"], "not_typeable");
    let listed = call(&mut back, 110, op::WORKSPACE_LIST, json!({})).await;
    let row = listed.payload["workspaces"].as_array().expect("workspaces").iter()
        .find(|r| r["workspace_id"] == "stopped-reply").expect("stopped row");
    assert_ne!(row["phase"], "ready");
}

async fn open_slot(conn: &mut Conn, id: u64, path: &Path, slot: &str, extra: Value) -> Value {
    let mut request = json!({"path": path, "slot": slot});
    request.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    call(conn, id, op::DOCS_OPEN, request).await.payload
}

/// A slot's open takes its reply scope and shared right from the request, as any open does, and is refused as any is:
/// the right only for a window.
#[tokio::test]
async fn a_slot_open_asks_for_its_authority_as_any_open_does() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("slot-authority").await;
    let page = env.daemon_project_root.join("queue/index.html");
    for (id, slot, extra, scope, shared) in [
        (10, "home_base", json!({"direct": {"scope": "all"}, "shared": true}), json!({"scope": "all"}), json!(true)),
        (11, "home_base", json!({}), json!({"scope": "none"}), json!(false)),
        (12, "preview", json!({}), json!({"scope": "none"}), json!(false)),
    ] {
        let reply = open_slot(&mut a, id, &page, slot, extra).await;
        let site = SiteUrl::parse(reply["url"].as_str().unwrap_or_else(|| panic!("{reply}")));
        assert_eq!((reply_scope(&site).await, shared_right(&site).await), (scope, shared), "{slot} {id}");
    }
    let (mut session, _) = support::connect_and_hello(&env.socket_path).await;
    let refused = open_slot(&mut session, 14, &page, "home_base", json!({"shared": true})).await;
    assert_eq!(refused["code"], "not_a_window", "{refused}");
}

/// A page grant is redeemed for an ordinary open only: in a slot it would carry its own authority into the slot, the home
/// base's included.
#[tokio::test]
async fn a_page_grant_is_not_opened_in_a_slot() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("slot-page-grant").await;
    let page = env.daemon_project_root.join("queue/index.html");
    let reply = open_slot(&mut a, 10, &page, "home_base", json!({"direct": {"scope": "all"}, "shared": true})).await;
    let nonce = reply["url"].as_str().unwrap().split('/').nth(3).unwrap().to_string();
    let grant = format!("sot-page:{nonce}/index.html");
    let ordinary = call(&mut a, 11, op::DOCS_OPEN, json!({"path": grant})).await.payload;
    assert!(ordinary["url"].as_str().is_some_and(|url| url.contains(&nonce)), "an ordinary open redeems it: {ordinary}");
    for (id, slot) in [(12, "preview"), (13, "home_base")] {
        let refused = open_slot(&mut a, id, Path::new(&grant), slot, json!({})).await;
        assert_eq!(refused["code"], "page_grant_in_slot", "{refused}");
        assert!(refused.get("url").is_none());
    }
}

/// A root-relative page cannot keep a slot's grant (the pool holds one site per window and mints its secret anew at each
/// open), so a slot open of one is refused, and the pool port the window holds is left as it was.
#[tokio::test]
async fn a_slot_open_of_a_root_relative_site_is_refused() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("slot-root-relative").await;
    let folder = env.workspace_project_root.join("slot-pool");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("index.html"), "<script src=\"/a.js\"></script>").unwrap();
    std::fs::write(folder.join("a.js"), "// asset").unwrap();
    let held = open(&mut a, &folder.join("index.html")).await;
    assert!(held.target.contains("?secret="), "an ordinary open rides a pool port");
    for (id, slot) in [(20, "home_base"), (21, "preview")] {
        let refused = open_slot(&mut a, id, &folder.join("index.html"), slot, json!({})).await;
        assert_eq!(refused["code"], "root_relative_links", "{refused}");
        assert!(refused.get("url").is_none());
    }
    assert_eq!(reply_scope(&held).await, json!({"scope": "none"}), "the refusals left the window's pool grant as it was");
}

#[tokio::test]
async fn a_slot_open_outside_every_session_folder_is_refused() {
    let _serial = SERIAL.lock().await;
    let (env, mut a) = setup("slot-outside").await;
    let outside = env._runtime_tmp.path().join("outside.html");
    std::fs::write(&outside, "<p>outside</p>").unwrap();
    for (id, slot) in [(10, "home_base"), (11, "preview")] {
        let refused = open_slot(&mut a, id, &outside, slot, json!({})).await;
        assert_eq!(refused["code"], "outside_workspace", "{refused}");
        assert!(refused.get("url").is_none());
    }
}

/// A resource root that holds a stand-in for the release's Projects page and nothing else, in no session's folder: the page,
/// a script of it, and a file beside its folder.
fn release_with_a_page() -> tempfile::TempDir {
    let release = tempfile::tempdir().unwrap();
    let pages = release.path().join("rust/backend/pages");
    std::fs::create_dir_all(pages.join("projects")).unwrap();
    std::fs::write(pages.join("projects/index.html"), "<script src=\"page.js\"></script>").unwrap();
    std::fs::write(pages.join("projects/page.js"), "// script").unwrap();
    std::fs::write(pages.join("beside.html"), "beside the folder").unwrap();
    release
}

/// A window is given the release's own Projects page, with both rights at its entry alone, from the folder the daemon finds
/// and no other: nothing a request carries changes the answer, and the window's next connection is answered the same URL.
#[tokio::test]
async fn the_release_page_is_granted_with_both_rights_and_no_path() {
    let _serial = SERIAL.lock().await;
    let release = release_with_a_page();
    let (env, mut a) = setup_with_env("projects-page", ROW, &[("SOT_RESOURCE_ROOT", release.path().to_str().unwrap())]).await;
    let granted = call(&mut a, 10, op::PROJECTS_PAGE, json!({})).await.payload;
    let url = granted["url"].as_str().unwrap_or_else(|| panic!("{granted}")).to_string();
    let entry = SiteUrl::parse(&url);
    assert!(entry.host.starts_with("127.0.0.1:") && entry.target.ends_with("/index.html"), "{url}");
    let page = entry.raw("GET", None, "", "").await;
    assert_eq!((page.status, page.body.as_slice()), (200, &b"<script src=\"page.js\"></script>"[..]));
    assert_plain(&page.headers);
    assert_eq!((reply_scope(&entry).await, shared_right(&entry).await), (json!({"scope": "all"}), json!(true)));
    entry.post(json!({"verb": "shared.projects"})).await.code(409, "not_joined");
    let at = |path: &str| SiteUrl { target: entry.target.replace("index.html", path), ..entry.clone() };
    let script = at("page.js");
    let served = script.raw("GET", None, "", "").await;
    assert_eq!(served.status, 200);
    assert_sandboxed(&served.headers);
    assert_eq!((reply_scope(&script).await, shared_right(&script).await), (json!({"scope": "none"}), json!(false)));
    for path in ["../beside.html", "%2e%2e/beside.html", "beside.html", "../projects/index.html"] {
        let refused = at(path).raw("GET", None, "", "").await;
        assert!((400..500).contains(&refused.status), "{path}: {}", refused.status);
        assert!(!String::from_utf8_lossy(&refused.body).contains("beside the folder"), "{path}");
    }
    let forged = json!({"path": env.workspace_project_root.join("decision.html"), "direct": {"scope": "none"}, "shared": false, "slot": "preview"});
    for payload in [forged, json!({}), json!([1]), Value::Null] {
        let again = call(&mut a, 11, op::PROJECTS_PAGE, payload.clone()).await.payload;
        assert_eq!(again, granted, "{payload}");
    }
    drop(a);
    let mut a = window(&env, "window-a").await;
    assert_eq!(call(&mut a, 12, op::PROJECTS_PAGE, json!({})).await.payload, granted, "the window's next connection");
}

/// Only a window is given the page: a connection of no window is refused and told no address.
#[tokio::test]
async fn the_release_page_is_refused_to_a_connection_of_no_window() {
    let _serial = SERIAL.lock().await;
    let release = release_with_a_page();
    let (env, mut a) = setup_with_env("projects-page-refused", ROW, &[("SOT_RESOURCE_ROOT", release.path().to_str().unwrap())]).await;
    let (mut session, _) = support::connect_and_hello(&env.socket_path).await;
    let refused = call(&mut session, 20, op::PROJECTS_PAGE, json!({})).await.payload;
    assert_eq!(refused["code"], "not_a_window", "{refused}");
    assert!(!refused["error"].as_str().unwrap().is_empty() && refused.get("url").is_none(), "{refused}");
    let granted = call(&mut a, 21, op::PROJECTS_PAGE, json!({})).await.payload;
    assert!(granted["url"].is_string(), "the window beside it is given the page: {granted}");
}
