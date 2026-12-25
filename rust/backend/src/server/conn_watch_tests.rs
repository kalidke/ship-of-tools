// Which folders the daemon watches, through real served connections: a session's folder while a connection shows the
// session (its active one, `workspace.activate`), by one watcher however many show it, and no other folder. Every test
// makes its own folders and asks its own rows for their watchers; the account's inotify instances belong to other
// programs too.
use super::*;
use crate::rows::Workspace;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// How long a test waits for what must come.
const BOUND: Duration = Duration::from_secs(20);

/// One served connection of a window.
struct Window {
    rx: tokio::io::BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
    tx: tokio::io::WriteHalf<tokio::io::DuplexStream>,
    asked: u64,
}

impl Window {
    async fn open(services: &Services) -> Self {
        let (client, server) = tokio::io::duplex(1 << 20);
        let (srx, stx) = tokio::io::split(server);
        tokio::spawn(handle_connection(srx, stx, services.clone(), None));
        let (crx, tx) = tokio::io::split(client);
        let mut window = Window { rx: codec::buffered(crx), tx, asked: 0 };
        let hello = json!({
            "client_id": "watch-window", "protocol": sot_protocol::PROTOCOL_VERSION, "app_version": sot_protocol::app_version(),
            "host": "test-host", "os_user": "test-user", "role": "fe", "name": "fe@test-host",
        });
        window.ask(op::HELLO, hello).await;
        window
    }

    async fn send(&mut self, name: &str, payload: Value) {
        self.asked += 1;
        codec::write_frame(&mut self.tx, &Frame::req(self.asked, name, payload), None).await.unwrap();
    }

    /// The first frame `wanted` takes; every other is passed over.
    async fn next(&mut self, what: &str, wanted: impl Fn(&Frame) -> bool) -> Value {
        let next = async {
            loop {
                let (frame, _) = codec::read_frame(&mut self.rx).await.unwrap();
                if wanted(&frame) {
                    return frame.payload;
                }
            }
        };
        tokio::time::timeout(BOUND, next).await.unwrap_or_else(|_| panic!("{what}: nothing within {BOUND:?}"))
    }

    async fn ask(&mut self, name: &str, payload: Value) -> Value {
        self.send(name, payload).await;
        let id = self.asked;
        self.next(name, |f| f.kind == Kind::Res && f.id == id).await
    }

    async fn show(&mut self, row: &Workspace) {
        let shown = self.ask(op::WORKSPACE_ACTIVATE, json!({"workspace_id": row.workspace_id})).await;
        assert_eq!(shown["workspace_id"], json!(row.workspace_id));
    }

    /// Waits until the window is told that `node` changed.
    async fn told_of(&mut self, node: &str) {
        self.next(node, |f| f.kind == Kind::Evt && f.op == op::PREVIEW_CHANGED && f.payload["node_id"] == json!(node)).await;
    }
}

fn row(services: &Services, label: &str, folder: &Path) -> Arc<Workspace> {
    services.workspaces.insert(Workspace::from_label(label, folder.to_path_buf(), false, "none".into(), String::new(), String::new()))
}

/// Waits for `row`'s watcher to end: a connection's end and a walk's step let it go on threads of their own.
async fn let_go(row: &Workspace, why: &str) {
    let gone = async {
        while row.watcher().is_some() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    assert!(tokio::time::timeout(BOUND, gone).await.is_ok(), "{} is still watched: {why}", row.slug);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_is_watched_while_a_connection_shows_it_and_by_one_watcher() {
    let (root, a_dir, b_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let services = Services::for_test("watch", root.path());
    let (a, b) = (row(&services, "a", a_dir.path()), row(&services, "b", b_dir.path()));
    let (mut one, mut two) = (Window::open(&services).await, Window::open(&services).await);
    assert!(a.watcher().is_none() && b.watcher().is_none(), "a folder is watched before any connection shows its session");

    one.show(&a).await;
    let watcher = a.watcher().expect("a shown session is watched");
    two.show(&a).await;
    one.show(&a).await;
    assert!(Arc::ptr_eq(&watcher, &a.watcher().unwrap()), "a second watcher for a session shown already");
    drop(watcher);
    assert!(b.watcher().is_none(), "a session nobody shows is watched");

    one.show(&b).await;
    assert!(b.watcher().is_some() && a.watcher().is_some(), "the other window still shows the first session");
    two.show(&b).await;
    let_go(&a, "both windows show the other session").await;
    drop(one);
    drop(two);
    let_go(&b, "both connections have ended").await;
}

/// The system allows an account few watchers, so stepping through many sessions and back leaves nothing behind: each
/// watcher's dispatcher holds the bus until the system's instance is closed, so the bus closes only once all have ended.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stepping_through_sixty_sessions_and_back_leaves_no_watcher() {
    let (root, folders) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let services = Services { preview_changed_tx: broadcast::channel(256).0, ..Services::for_test("watch-steps", root.path()) };
    let rows: Vec<_> = (0..60).map(|i| {
        let folder = folders.path().join(format!("s{i}"));
        for sub in 0..20 { std::fs::create_dir_all(folder.join(format!("d{sub}/e"))).unwrap(); }
        row(&services, &format!("s{i}"), &folder)
    }).collect();
    let mut bus = services.preview_changed_tx.subscribe();
    let mut window = Window::open(&services).await;
    for row in rows.iter().chain(rows.iter().rev()) {
        window.send(op::WORKSPACE_ACTIVATE, json!({"workspace_id": row.workspace_id})).await;
    }
    window.ask(op::PING, json!({})).await;
    for row in &rows[1..] {
        let_go(row, "the window has stepped on").await;
    }
    window.show(&rows[0]).await;
    assert!(rows[0].watcher().is_some(), "the session shown last is watched");

    drop(window);
    drop(services);
    let closed = async { while !matches!(bus.recv().await, Err(broadcast::error::RecvError::Closed)) {} };
    assert!(tokio::time::timeout(BOUND, closed).await.is_ok(), "a watcher outlives the connection that held it");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_watcher_that_could_not_start_is_tried_again_at_the_next_activation() {
    let (root, folders) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let services = Services::for_test("watch-again", root.path());
    let row = row(&services, "late", &folders.path().join("late"));
    let mut window = Window::open(&services).await;
    window.show(&row).await;
    assert!(row.watcher().is_none(), "test setup: a folder that is not there cannot be watched");
    std::fs::create_dir(folders.path().join("late")).unwrap();
    window.show(&row).await;
    assert!(row.watcher().is_some(), "the failed start was not tried again");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_removed_while_shown_is_watched_no_longer() {
    let (root, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let services = Services::for_test("watch-removed", root.path());
    let row = row(&services, "gone", folder.path());
    let mut window = Window::open(&services).await;
    window.show(&row).await;
    assert!(row.watcher().is_some());
    services.workspaces.remove_by_id(&row.workspace_id).unwrap();
    let removed = WorkspaceChanged { action: "destroyed".into(), slug: row.slug.clone(), workspace_id: row.workspace_id.clone() };
    services.ws_events_tx.send(removed).unwrap();
    let_go(&row, "the session is removed").await;
    window.ask(op::PING, json!({})).await;
}

/// A session whose agent has ended can be made again under its name with another folder. It keeps its id, so a window that
/// shows it goes on showing it, and is told of the new folder's files.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_made_again_with_another_folder_while_shown_is_watched_there() {
    let (root, old, new) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let services = Services { preview_changed_tx: broadcast::channel(256).0, ..Services::for_test("watch-moved", root.path()) };
    let before = row(&services, "moved", old.path());
    let mut window = Window::open(&services).await;
    window.show(&before).await;
    let after = row(&services, "moved", new.path());
    assert_eq!(after.workspace_id, before.workspace_id, "test setup: a session made again keeps its id");
    let made = WorkspaceChanged { action: "created".into(), slug: after.slug.clone(), workspace_id: after.workspace_id.clone() };
    services.ws_events_tx.send(made).unwrap();
    let_go(&before, "the session has another folder").await;
    assert!(after.watcher().is_some(), "the session's new folder is not watched");
    window.ask(op::TREE_ROOT, json!({"mode": "files", "workspace_id": after.workspace_id})).await;
    std::fs::write(new.path().join("new.txt"), "new").unwrap();
    window.told_of("files:new.txt").await;
}

/// The walk of a folder takes seconds on a network drive, and a window asks for the tree and the file it shows as it
/// switches. What it was given is watched already, wherever the walk is: here the walk is held before its first folder.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_after_a_read_is_told_while_the_walk_has_not_come_there() {
    let (root, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::create_dir_all(folder.path().join("sub/deep")).unwrap();
    std::fs::write(folder.path().join("sub/notes.txt"), "old").unwrap();
    let services = Services { preview_changed_tx: broadcast::channel(256).0, ..Services::for_test("watch-ahead", root.path()) };
    let row = row(&services, "ahead", folder.path());
    let walked = row.canonical_root().unwrap().display().to_string();
    let arm = sot_platform::test_hold::Holds::here().arm("files.watch.walk").key(walked).hold(1);
    let mut window = Window::open(&services).await;
    window.show(&row).await;
    arm.reached_async(0).await;

    let tree = window.ask(op::TREE_ROOT, json!({"mode": "files", "workspace_id": row.workspace_id})).await;
    assert_eq!(tree["children"].as_array().map(Vec::len), Some(1), "{tree}");
    std::fs::write(folder.path().join("new.txt"), "new").unwrap();
    window.told_of("files:new.txt").await;

    // A folder's own page: a preview that asks no kernel. Its reply is for a node of `sub`, so `sub` is watched.
    window.ask(op::PREVIEW_GET, json!({"node_id": "files:sub/deep", "workspace_id": row.workspace_id})).await;
    std::fs::write(folder.path().join("sub/notes.txt"), "new").unwrap();
    window.told_of("files:sub/notes.txt").await;
    arm.release(0);
}
