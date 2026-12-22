// The telling of the shared workspace through a real served connection (`shared.changed`): a window hears that what
// `shared.projects` answers changed, whatever changed it, and reads it again itself. The workspace's server is the
// service's own fake.
use super::*;
use crate::shared_service::tests::{fake_at, invitation, joined, keeping_links, moved, until, NODE_A, NODE_C, WS};
use crate::shared_service::SharedService;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

/// One served connection that said hello as `role` and `name`.
struct Served {
    rx: tokio::io::BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
    tx: tokio::io::WriteHalf<tokio::io::DuplexStream>,
    asked: u64,
    _root: tempfile::TempDir,
}

async fn serve(shared_ws: &Arc<SharedService>, role: &str, name: Option<&str>) -> Served {
    let root = tempfile::tempdir().unwrap();
    let services = Services { shared_ws: shared_ws.clone(), ..Services::for_test("shared", root.path()) };
    let (client, server) = tokio::io::duplex(1 << 20);
    let (srx, stx) = tokio::io::split(server);
    tokio::spawn(handle_connection(srx, stx, services, None));
    let (crx, tx) = tokio::io::split(client);
    let mut served = Served { rx: codec::buffered(crx), tx, asked: 0, _root: root };
    let hello = json!({
        "client_id": "shared-client", "protocol": sot_protocol::PROTOCOL_VERSION, "app_version": sot_protocol::app_version(),
        "host": "test-host", "os_user": "test-user", "role": role, "name": name,
    });
    let (_, told) = served.ask(op::HELLO, hello).await;
    assert_eq!(told, 0, "told before its hello was answered");
    served
}

impl Served {
    /// The answer to one request, and how many `shared.changed` came before it.
    async fn ask(&mut self, name: &str, payload: Value) -> (Value, usize) {
        self.asked += 1;
        codec::write_frame(&mut self.tx, &Frame::req(self.asked, name, payload), None).await.unwrap();
        let mut told = 0;
        loop {
            let (frame, _) = codec::read_frame(&mut self.rx).await.unwrap();
            match frame.kind {
                Kind::Evt if frame.op == op::SHARED_CHANGED => {
                    assert_eq!(frame.payload, json!({}), "the event carries nothing of the workspace");
                    told += 1;
                }
                Kind::Res if frame.id == self.asked => return (frame.payload, told),
                _ => {}
            }
        }
    }

    /// Waits for the next `shared.changed`; what else comes is passed over. False when none came within the bound.
    async fn told(&mut self) -> bool {
        let next = async {
            loop {
                let (frame, _) = codec::read_frame(&mut self.rx).await.unwrap();
                if frame.kind == Kind::Evt && frame.op == op::SHARED_CHANGED {
                    return;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(10), next).await.is_ok()
    }

    /// Whether the hub's link is up, by the tree as this connection reads it, with its top level.
    async fn tree(&mut self) -> (Value, Value) {
        let (answer, _) = self.ask(op::SHARED_PROJECTS, json!({})).await;
        (answer["connected"].clone(), answer["top"].clone())
    }
}

const WINDOW: (&str, Option<&str>) = ("fe", Some("fe@test"));

/// The daemon starts while the server is away and the server comes back: a window that read the tree meanwhile is told, and
/// the tree it reads then has the link up and the top level right, with nothing asked in between. The link's coming up and
/// the first read's records are two changes, so it is told once or twice, and then no more.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_window_is_told_when_the_server_comes_back_after_a_start_without_it() {
    let server = fake_at("127.0.0.1:0", keeping_links()).await;
    let (dir, service) = joined(&server).await;
    until("the first records are on disk", async || std::fs::read_to_string(dir.path().join("shared").join(WS).join("cache.json")).is_ok_and(|c| c.contains(NODE_C))).await;
    let address = server.away().await;
    drop(service);
    let service = SharedService::boot(dir.path().join("shared")).await;
    until("the link says why it is down", async || service.line().contains(": connecting (")).await;
    let mut window = serve(&service, WINDOW.0, WINDOW.1).await;
    // The server's revision is not known, so every project that is part of no other is at the top.
    assert_eq!(window.tree().await, (json!(false), json!([NODE_A, NODE_C])));

    let _server = fake_at(&address, keeping_links()).await;
    let mut tells = 0;
    let after = loop {
        assert!(window.told().await, "the server is back and the window was not told (told {tells} times)");
        tells += 1;
        let tree = window.tree().await;
        if tree == (json!(true), json!([NODE_A])) {
            break tree;
        }
        assert!(tells < 2, "told twice, and the tree is still {tree:?}");
    };
    assert_eq!(after.1, json!([NODE_A]), "Loose is part of nothing, so it is among the others");
    let (_, more) = window.ask(op::PING, json!({})).await;
    assert!(tells + more <= 2, "told {tells} times and {more} more");
}

/// One change is one event, to each window and to no other connection; and a window is not told what it could read at its
/// hello.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_change_is_told_once_to_each_window_and_to_nothing_else() {
    let server = fake_at("127.0.0.1:0", keeping_links()).await;
    let (_dir, service) = joined(&server).await;
    until("the first records", async || service.projects(None, &crate::rows::Workspaces::new()).await.is_ok_and(|a| a["connected"] == json!(true) && a["top"] == json!([NODE_A]))).await;
    let (mut one, mut two, mut shell) = (serve(&service, WINDOW.0, WINDOW.1).await, serve(&service, "fe", Some("fe@other")).await, serve(&service, "cli", None).await);
    for conn in [&mut one, &mut two, &mut shell] {
        assert_eq!(conn.ask(op::PING, json!({})).await.1, 0, "told of nothing new");
    }
    moved(&service).await;
    for window in [&mut one, &mut two] {
        assert!(window.told().await, "the change was not told");
        assert_eq!(window.ask(op::PING, json!({})).await.1, 0, "one change was told twice");
    }
    assert_eq!(shell.ask(op::PING, json!({})).await.1, 0, "a connection that is no window was told");
}

/// A daemon that has joined nothing tells a window once it joins, and its own end tells nothing: a window keeps the tree it
/// holds through the daemon's restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_join_is_told_and_the_daemons_end_is_not() {
    use crate::lifecycle::retire::Participant;
    let server = fake_at("127.0.0.1:0", keeping_links()).await;
    let dir = tempfile::tempdir().unwrap();
    let service = SharedService::new(dir.path().join("shared"));
    let mut window = serve(&service, WINDOW.0, WINDOW.1).await;
    assert_eq!(window.ask(op::SHARED_PROJECTS, json!({})).await.0["code"], json!("not_joined"));
    service.join(&invitation(WS, &server.addr)).await.unwrap();
    assert!(window.told().await, "the join was not told");
    until("the tree", async || service.projects(None, &crate::rows::Workspaces::new()).await.is_ok_and(|a| a["connected"] == json!(true) && a["top"] == json!([NODE_A]))).await;
    // What the first read brought is told as well, on the copy the join put in service.
    while window.tree().await != (json!(true), json!([NODE_A])) {
        assert!(window.told().await, "the first records were not told");
    }
    let _ = window.ask(op::PING, json!({})).await;
    service.close_admission();
    service.request_stop();
    let quiet = tokio::time::timeout(Duration::from_millis(300), window.told()).await;
    assert!(quiet.is_err(), "the daemon's end was told");
}
