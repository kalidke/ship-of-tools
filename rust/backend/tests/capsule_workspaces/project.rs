//! A session's project, the person's word kept on its row, across a daemon restart, and a project's chat.

use super::*;

/// The `project` of the row in a `workspace.list` answer, `None` when the entry leaves it out.
async fn listed_project(conn: &mut Conn, next_id: &mut u64, workspace_id: &str) -> Option<serde_json::Value> {
    let id = *next_id;
    *next_id += 1;
    let payload = call(conn, id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
    let row = find_row(&payload, workspace_id).expect("the row is listed");
    row.get("project").cloned()
}

/// A session created with a project, placed in another, and cleared has the project each answer says, read back
/// through `workspace.list`, and the one it was last given after the daemon is started again on the same state. A
/// project's ids past their bound are refused with words and change nothing.
#[tokio::test]
async fn a_session_placed_in_a_project_keeps_it_after_a_daemon_restart() {
    let _serial = SERIAL.lock().await;
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?}", sot_capsule_exe());

    let env = Env::new("prj");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let atlas = serde_json::json!({"workspace": "ws-1", "node": "Atlas"});
    let borealis = serde_json::json!({"workspace": "ws-1", "node": "Borealis"});

    let create = call(&mut conn, next_id, op::WORKSPACE_CREATE, serde_json::json!({
        "label": "prj-one",
        "project_root": env.workspace_project_root.to_string_lossy(),
        "runtime": "capsule",
        "project": atlas,
    }))
    .await;
    next_id += 1;
    assert!(create.payload.get("error").is_none(), "workspace.create failed: {:?}", create.payload);
    let workspace_id = create.payload["workspace_id"].as_str().expect("workspace_id").to_string();
    assert_eq!(listed_project(&mut conn, &mut next_id, &workspace_id).await, Some(atlas.clone()), "created with a project");

    let place = |project: serde_json::Value| serde_json::json!({"workspace_id": workspace_id, "project": project});
    let placed = call(&mut conn, next_id, op::WORKSPACE_PLACE, place(borealis.clone())).await;
    next_id += 1;
    assert_eq!(placed.payload["project"], borealis, "{:?}", placed.payload);
    assert_eq!(placed.payload["workspace_id"], workspace_id.as_str());
    assert_eq!(listed_project(&mut conn, &mut next_id, &workspace_id).await, Some(borealis.clone()), "placed in another");

    let cleared = call(&mut conn, next_id, op::WORKSPACE_PLACE, place(serde_json::Value::Null)).await;
    next_id += 1;
    assert!(cleared.payload.get("error").is_none() && cleared.payload.get("project").is_none(), "{:?}", cleared.payload);
    assert_eq!(listed_project(&mut conn, &mut next_id, &workspace_id).await, None, "cleared");

    // Past the bound, an empty id and an unknown row are refused in words, and the row keeps what it had.
    let long = "x".repeat(129);
    for bad in [serde_json::json!({"workspace": "ws-1", "node": long}), serde_json::json!({"workspace": "", "node": "Atlas"})] {
        let refused = call(&mut conn, next_id, op::WORKSPACE_PLACE, place(bad)).await;
        next_id += 1;
        assert_eq!(refused.payload["code"], "bad_project", "{:?}", refused.payload);
    }
    let unknown = call(&mut conn, next_id, op::WORKSPACE_PLACE, serde_json::json!({"workspace_id": "ws-nope", "project": atlas})).await;
    next_id += 1;
    assert_eq!(unknown.payload["code"], "unknown_workspace", "{:?}", unknown.payload);
    assert_eq!(listed_project(&mut conn, &mut next_id, &workspace_id).await, None, "a refused place changes nothing");

    let last = call(&mut conn, next_id, op::WORKSPACE_PLACE, place(borealis.clone())).await;
    assert!(last.payload.get("error").is_none(), "{:?}", last.payload);

    // Started again on the same state, the daemon lists the row in the project it was last given.
    env.kill_daemon_bounded().await;
    drop(conn);
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    assert_eq!(listed_project(&mut conn, &mut next_id, &workspace_id).await, Some(borealis), "after the daemon was started again");

    env.kill_daemon_bounded().await;
}
