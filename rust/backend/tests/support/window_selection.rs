//! A named window with one connection that stays open while the row resets.

use crate::support::{call, poll_until, try_connect, Conn, Env, BOUND};
use sot_protocol::ops::{SelectedText, SelectionSetReq, TextPos};
use sot_protocol::{op, selection_digest, HelloReq};

/// A hello as a window's: the role `fe` and a name, which is what `selection.set` requires of its connection.
pub(super) async fn connect_as_window(env: &Env) -> (Conn, u64) {
    let stream = poll_until(|| async { try_connect(&env.socket_path).await }, BOUND, "sotd's socket").await;
    let mut conn = tokio::io::BufReader::new(stream);
    let mut hello = HelloReq::this_process("selection-test", "fe", Some("host-a".to_string())).expect("this process's account");
    hello.name = Some("selection-window".to_string());
    let reply = call(&mut conn, 1, op::HELLO, serde_json::to_value(&hello).unwrap()).await;
    assert!(reply.payload.get("error").is_none(), "hello refused: {:?}", reply.payload);
    // The reply declares what this file's tests show: the daemon reads a drawing in `selection.set`.
    assert_eq!(reply.payload["takes_drawing"], serde_json::json!(true), "{:?}", reply.payload);
    assert_eq!(reply.payload["draws_pages"], serde_json::json!(true), "{:?}", reply.payload);
    // And the other hello flag: chat's door escapes a post's text, so a window may post to this daemon.
    assert_eq!(reply.payload["posts_plain_text"], serde_json::json!(true), "{:?}", reply.payload);
    assert_eq!(reply.payload["posts_as_person"], serde_json::json!(true), "{:?}", reply.payload);
    assert_eq!(reply.payload["serves_page_words"], serde_json::json!(true), "{:?}", reply.payload);
    assert_eq!(reply.payload["takes_page_words"], serde_json::json!(true), "{:?}", reply.payload);
    (conn, 2)
}

/// `selection.set` for `workspace`: the selection of `text` over line `line` of `a.txt`, or a clear.
pub(super) async fn set(conn: &mut Conn, id: u64, workspace: &str, text: Option<(u32, &str)>) -> serde_json::Value {
    let selection = text.map(|(line, shown)| SelectedText {
        node_id: "files:a.txt".to_string(),
        start: TextPos { line, byte: 0 },
        end: TextPos { line, byte: shown.len() as u32 },
        len: shown.len() as u32,
        digest: selection_digest(shown),
    });
    let req = SelectionSetReq { workspace_id: workspace.to_string(), selection, drawing: None, words: None };
    call(conn, id, op::SELECTION_SET, serde_json::to_value(req).unwrap()).await.payload
}
