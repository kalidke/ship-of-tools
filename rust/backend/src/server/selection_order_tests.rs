//! `selection.set` off the connection's loop (`ORDERED`), through real connections served by the real loop over rows
//! whose state folder is the test's own: a share that waits on its row's kernel holds no other request of its
//! connection, one connection's shares apply in the order they arrived, and none publishes after its connection's end.

use super::*;
use crate::agents::selection::FILE_NAME;
use crate::rows::spawn::state_root::state_dir_for;
use crate::server::conn::handle_connection;
use serde_json::json;
use sot_platform::test_hold::Holds;
use sot_protocol::ops::{Drawing, InkBase, SelectionSetReq};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a test waits for a reply that must come.
const BOUND: Duration = Duration::from_secs(10);

type Reader = tokio::io::BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>;
type Writer = tokio::io::WriteHalf<tokio::io::DuplexStream>;

/// A window's connection to `services`, served by the real loop: its halves and the task serving it.
async fn window(services: &Services) -> (Writer, Reader, tokio::task::JoinHandle<Result<()>>) {
    let (client, server) = tokio::io::duplex(1 << 16);
    let (srx, stx) = tokio::io::split(server);
    let task = tokio::spawn(handle_connection(srx, stx, services.clone(), None));
    let (crx, mut tx) = tokio::io::split(client);
    let mut rx = codec::buffered(crx);
    let hello = json!({
        "client_id": "sel-window", "protocol": sot_protocol::PROTOCOL_VERSION, "app_version": sot_protocol::app_version(),
        "host": "test-host", "os_user": "test-user", "role": "fe", "name": "fe@test-host",
    });
    send(&mut tx, 1, op::HELLO, hello).await;
    assert_eq!(reply(&mut rx).await.op, op::HELLO);
    (tx, rx, task)
}

async fn send(tx: &mut Writer, id: u64, op: &str, payload: serde_json::Value) {
    codec::write_frame(tx, &Frame::req(id, op, payload), None).await.unwrap();
}

/// The next reply on the connection, within `BOUND`; events are passed over.
async fn reply(rx: &mut Reader) -> Frame {
    let next = async {
        loop {
            let (frame, _) = codec::read_frame(rx).await.unwrap();
            if frame.kind == Kind::Res {
                return frame;
            }
        }
    };
    tokio::time::timeout(BOUND, next).await.expect("a reply within the bound")
}

/// The row's selection file, its state folder made.
fn file_of(services: &Services, id: &str) -> PathBuf {
    let folder = state_dir_for(services.state_root.as_deref().unwrap(), id);
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(FILE_NAME)
}

/// A Claude row in `project` whose stand-in kernel (in `kernel`) reads `alpha beta` on page 2 of `doc.pdf`.
#[cfg(unix)]
fn words_row(services: &Services, project: &Path, kernel: &Path, id: &str) -> PathBuf {
    use base64::Engine as _;
    let words = br#"{"page":2,"cut":false,"lines":[[[0,0,1000,1000,"alpha"],[2000,0,3000,1000,"beta"]]]}"#;
    let blob = base64::engine::general_purpose::STANDARD.encode(words);
    let answer = json!({"matched": true, "mime": sot_protocol::ops::PAGE_WORDS_MIME, "blob_base64": blob});
    std::fs::write(project.join("doc.pdf"), b"%PDF-1.4").unwrap();
    services.workspaces.insert(crate::files::preview::ink_tests::row_with_kernel(kernel, project, id, "claude", answer));
    file_of(services, id)
}

/// `alpha beta` selected on page 2 of the row's `doc.pdf`.
#[cfg(unix)]
fn words(id: &str) -> serde_json::Value {
    let text = "alpha beta";
    let digest = sot_protocol::selection_digest(text);
    let words = sot_protocol::ops::SelectedWords { node_id: "files:doc.pdf".into(), page: 2, first: 0, last: 1, len: text.len() as u32, digest };
    serde_json::to_value(SelectionSetReq { workspace_id: id.into(), selection: None, drawing: None, words: Some(words) }).unwrap()
}

/// A share that waits on its row's kernel holds no other request of its connection: a ping sent behind it is answered
/// while the share's kernel step is held, and the share is answered once it is released.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_ping_is_answered_while_a_shares_kernel_step_is_held() {
    let (root, project, kernel) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let services = Services::for_test("sel", root.path());
    let file = words_row(&services, project.path(), kernel.path(), "ws-so-1");
    let arm = Holds::here().arm("agents.selection.kernel").key("ws-so-1").hold(1);
    let (mut tx, mut rx, task) = window(&services).await;

    send(&mut tx, 2, op::SELECTION_SET, words("ws-so-1")).await;
    arm.reached_async(0).await;
    send(&mut tx, 3, op::PING, json!({})).await;
    let first = reply(&mut rx).await;
    assert_eq!((first.id, first.op.as_str()), (3, op::PING), "the ping is answered while the share waits: {first:?}");
    arm.release(0);
    let shared = reply(&mut rx).await;
    assert_eq!((shared.id, shared.payload["state"].as_str()), (2, Some("held")), "{shared:?}");
    assert!(file.exists(), "the share is published once its kernel step ends");

    drop((tx, rx));
    tokio::time::timeout(BOUND, task).await.unwrap().unwrap().unwrap();
}

/// One connection's shares apply in the order they arrived: a clear sent behind a share that waits on its row's kernel
/// runs after that share, so the row ends cleared, where the clear alone would have finished first.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_later_clear_never_loses_to_an_earlier_share_that_finishes_later() {
    let (root, project, kernel) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let services = Services::for_test("sel", root.path());
    let file = words_row(&services, project.path(), kernel.path(), "ws-so-2");
    let arm = Holds::here().arm("agents.selection.kernel").key("ws-so-2").hold(1);
    let (mut tx, mut rx, task) = window(&services).await;

    send(&mut tx, 2, op::SELECTION_SET, words("ws-so-2")).await;
    arm.reached_async(0).await;
    send(&mut tx, 3, op::SELECTION_SET, json!({"workspace_id": "ws-so-2", "selection": null})).await;
    // the ping's reply says the loop has read the clear before it
    send(&mut tx, 4, op::PING, json!({})).await;
    let mut answered = vec![reply(&mut rx).await.id];
    while answered.last() != Some(&4) {
        answered.push(reply(&mut rx).await.id);
    }
    arm.release(0);
    while answered.len() < 3 {
        answered.push(reply(&mut rx).await.id);
    }
    assert!(!file.exists(), "the clear, sent last, is the row's last word (replies in order {answered:?})");

    drop((tx, rx));
    tokio::time::timeout(BOUND, task).await.unwrap().unwrap().unwrap();
}

/// A Claude row in `project` that takes a drawing.
fn canvas_row(services: &Services, project: &Path, id: &str) -> PathBuf {
    let mut row = crate::rows::Workspace::from_label(id, project.to_path_buf(), false, "claude".into(), String::new(), String::new());
    row.workspace_id = id.to_string();
    services.workspaces.insert(row);
    file_of(services, id)
}

/// A drawing on a canvas, one stroke from `at`.
fn canvas(id: &str, at: u16) -> serde_json::Value {
    let drawing = Drawing { base: InkBase::Canvas, strokes: vec![vec![[at, at], [at + 10_000, at + 20_000]]] };
    serde_json::to_value(SelectionSetReq { workspace_id: id.into(), selection: None, drawing: Some(drawing), words: None }).unwrap()
}

/// A share that finishes after its connection's end publishes nothing: one window's drawing is the row's selection,
/// and another window's drawing on the row, held after its composite while its connection ends, leaves the row's file
/// and the picture that file names as the first window's drawing left them, at the hold and once it has run.
#[tokio::test(flavor = "multi_thread")]
async fn a_share_that_finishes_after_its_connections_end_publishes_nothing() {
    let (root, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let services = Services::for_test("sel", root.path());
    let file = canvas_row(&services, project.path(), "ws-so-3");
    let picture = project.path().join(".sot/captures/ink-ws-so-3.png");
    let (mut tx, mut rx, task) = window(&services).await;
    send(&mut tx, 2, op::SELECTION_SET, canvas("ws-so-3", 10_000)).await;
    assert_eq!(reply(&mut rx).await.payload["state"], "held");
    let (held, drawn) = (std::fs::read(&file).unwrap(), std::fs::read(&picture).unwrap());

    let arm = Holds::here().arm("agents.selection.publish").key("ws-so-3").hold(1);
    let ran = Holds::here().arm("agents.selection.drawn").key("ws-so-3").hold(0);
    let (mut gone_tx, gone_rx, gone_task) = window(&services).await;
    send(&mut gone_tx, 2, op::SELECTION_SET, canvas("ws-so-3", 30_000)).await;
    arm.reached_async(0).await;
    assert!(std::fs::read(&picture).unwrap() == drawn, "the held drawing has not replaced the row's picture");
    drop((gone_tx, gone_rx));
    tokio::time::timeout(BOUND, gone_task).await.expect("the connection ends while its share is held").unwrap().unwrap();
    arm.release(0);
    ran.reached_async(0).await;
    assert!(std::fs::read(&file).unwrap() == held, "the first window's file stays");
    assert!(std::fs::read(&picture).unwrap() == drawn, "the picture it names stays");

    drop((tx, rx));
    tokio::time::timeout(BOUND, task).await.unwrap().unwrap().unwrap();
}

/// A folder that does not answer holds its own row's tree reads, which are answered in the order sent once it does, and
/// nothing else of the connection: a ping and another row's tree sent behind it are answered while it is held.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_does_not_answer_holds_its_own_rows_tree_alone() {
    let (root, folders) = (tempfile::tempdir().unwrap(), [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()]);
    let services = Services::for_test("tree-order", root.path());
    let ids = [0, 1].map(|n| {
        std::fs::create_dir(folders[n].path().join("raw")).unwrap();
        let row = crate::rows::Workspace::from_label(&format!("tree-order-{n}"), folders[n].path().to_path_buf(), false, "none".into(), String::new(), String::new());
        services.workspaces.insert(row).workspace_id.clone()
    });
    let arm = Holds::here().arm("files.listing").key(&ids[0]).hold(1);
    let (mut tx, mut rx, task) = window(&services).await;

    send(&mut tx, 2, op::TREE_CHILDREN, json!({ "node_id": "files:raw", "workspace_id": ids[0] })).await;
    arm.reached_async(0).await;
    // The same row by its slug is the same queue.
    send(&mut tx, 3, op::TREE_ROOT, json!({ "mode": "files", "workspace_id": "tree-order-0" })).await;
    send(&mut tx, 4, op::PING, json!({})).await;
    send(&mut tx, 5, op::TREE_ROOT, json!({ "mode": "files", "workspace_id": ids[1] })).await;
    let mut before = [reply(&mut rx).await.id, reply(&mut rx).await.id];
    before.sort_unstable();
    assert_eq!(before, [4, 5], "answered while the folder is held");
    arm.release(0);
    let after = [reply(&mut rx).await, reply(&mut rx).await];
    assert_eq!(after.each_ref().map(|r| r.id), [2, 3], "the row's own reads keep their order");
    assert!(after.iter().all(|r| r.payload.get("error").is_none()), "{after:?}");

    drop((tx, rx));
    tokio::time::timeout(BOUND, task).await.unwrap().unwrap().unwrap();
}

/// A session whose folder does not answer: however many previews of it are asked for, two threads wait in the folder, another
/// session's files and preview sent behind them on the same connection come while they wait, and each of them is refused in
/// words at its bound. Virtual time from the first ask, so the bound costs none.
#[tokio::test]
async fn a_folder_that_does_not_answer_holds_two_threads_and_no_other_sessions_preview() {
    let (root, folders) = (tempfile::tempdir().unwrap(), [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()]);
    let services = Services::for_test("dead-folder", root.path());
    let ids = [0, 1].map(|n| {
        std::fs::write(folders[n].path().join("a.png"), b"not a picture").unwrap();
        let row = crate::rows::Workspace::from_label(&format!("dead-folder-{n}"), folders[n].path().to_path_buf(), false, "none".into(), String::new(), String::new());
        services.workspaces.insert(row).workspace_id.clone()
    });
    let arm = Holds::here().arm("files.preview").key(&ids[0]).hold(100);
    let (mut tx, mut rx, task) = window(&services).await;
    let ask = |id: usize| json!({ "node_id": "files:a.png", "workspace_id": ids[id] });
    tokio::time::pause();
    for id in 10..30 {
        send(&mut tx, id, op::PREVIEW_GET, ask(0)).await;
    }
    send(&mut tx, 40, op::TREE_ROOT, json!({ "mode": "files", "workspace_id": ids[1] })).await;
    send(&mut tx, 41, op::PREVIEW_GET, ask(1)).await;
    let mut first = [reply(&mut rx).await, reply(&mut rx).await];
    first.sort_unstable_by_key(|reply| reply.id);
    assert_eq!(first.each_ref().map(|reply| reply.id), [40, 41], "answered while the folder is held");
    assert!(first.iter().all(|reply| reply.payload.get("error").is_none()), "{first:?}");

    // Read on a task of its own: the clock stands still while a thread is held, so a wait here would have no bound.
    let (replies_tx, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let reading = tokio::spawn(async move {
        while let Ok((frame, _)) = codec::read_frame(&mut rx).await {
            if frame.kind == Kind::Res && replies_tx.send(frame).is_err() { return }
        }
    });
    // The next ask, as the Widgets drawer makes one every 10 s, finds both threads still out.
    send(&mut tx, 50, op::PREVIEW_GET, ask(0)).await;
    let mut refused = Vec::new();
    for _bound in 0..4 {
        for _ in 0..500 { tokio::task::yield_now().await }
        tokio::time::advance(Duration::from_secs(10)).await;
        for _ in 0..500 { tokio::task::yield_now().await }
        while let Ok(reply) = replies.try_recv() { refused.push((reply.id, reply.payload["error"].as_str().unwrap_or_default().to_string())) }
    }
    refused.sort_unstable();
    assert_eq!(refused.iter().map(|(id, _)| *id).collect::<Vec<_>>(), (10..30).chain([50]).collect::<Vec<_>>());
    let folder = "the session's folder did not answer within 10 s";
    assert_eq!((refused[0].1.as_str(), refused[1].1.as_str()), (folder, folder));
    assert!(refused.iter().all(|(_, said)| said == folder || said.contains("timed out after 10s")), "{refused:?}");
    assert_eq!(arm.arrivals(), 2, "the threads that wait in the folder");
    arm.release(0);
    arm.release(1);

    drop(tx);
    reading.abort();
    let _ = reading.await;
    task.await.unwrap().unwrap();
}
