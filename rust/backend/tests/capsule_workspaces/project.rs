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

/// The `workspace.list` rows marked as a project's chat.
#[cfg(unix)]
async fn listed_chats(conn: &mut Conn, next_id: &mut u64) -> Vec<serde_json::Value> {
    let id = *next_id;
    *next_id += 1;
    let payload = call(conn, id, op::WORKSPACE_LIST, serde_json::json!({})).await.payload;
    payload["workspaces"].as_array().expect("workspaces").iter().filter(|w| w["project_chat"] == true).cloned().collect()
}

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path).expect("the folder is there").mode() & 0o777
}

/// A project with no folder given gets a chat whose folder the daemon makes, owner-only, under the account's home; the
/// chat is marked in its list entry and in its toml, so it survives a daemon restart; a second create of the project's
/// chat answers the first's row and makes nothing; a folder that is wide open is refused with words and makes no row, and a
/// file or a link at a chat's name is passed over for the next name; another project gets a chat of its own. Not on Windows, where no project's chat is made (rows' contract).
#[cfg(unix)]
#[tokio::test]
async fn a_project_chat_is_made_owner_only_once_and_a_second_start_goes_to_it() {
    let _serial = SERIAL.lock().await;
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd[.exe] at {:?}", sot_capsule_exe());

    let env = Env::new("chat");
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let atlas = serde_json::json!({"workspace": "ws-1", "node": "0123456789abcdef"});
    let borealis = serde_json::json!({"workspace": "ws-1", "node": "fedcba9876543210"});
    let chat_request = |project: &serde_json::Value, name: &str| serde_json::json!({
        "label": "", "project_root": "", "runtime": "capsule", "project": project, "project_name": name,
    });
    let chats = env.home_root.join("sot-projects");

    let first = call(&mut conn, next_id, op::WORKSPACE_CREATE, chat_request(&atlas, "Atlas Run!")).await;
    next_id += 1;
    assert!(first.payload.get("error").is_none(), "the chat was refused: {:?}", first.payload);
    assert!(first.payload.get("existed").is_none(), "{:?}", first.payload);
    let workspace_id = first.payload["workspace_id"].as_str().expect("workspace_id").to_string();
    let folder = chats.join("atlasrun-01234567");
    assert_eq!(first.payload["project_root"], folder.to_string_lossy().as_ref(), "{:?}", first.payload);
    assert!(folder.is_dir(), "the daemon made the folder");
    #[cfg(unix)]
    assert_eq!((mode_of(&folder), mode_of(&chats)), (0o700, 0o700), "the folder and its parent are owner-only");

    let listed = listed_chats(&mut conn, &mut next_id).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!((listed[0]["workspace_id"].as_str(), &listed[0]["project"]), (Some(workspace_id.as_str()), &atlas));

    // A second start of the project's chat goes to the first, and makes nothing.
    let second = call(&mut conn, next_id, op::WORKSPACE_CREATE, chat_request(&atlas, "Atlas Run!")).await;
    next_id += 1;
    assert_eq!(second.payload["workspace_id"], workspace_id.as_str(), "{:?}", second.payload);
    assert_eq!(second.payload["existed"], true, "{:?}", second.payload);
    // Even under another name, which would name another folder.
    let renamed = call(&mut conn, next_id, op::WORKSPACE_CREATE, chat_request(&atlas, "Renamed")).await;
    next_id += 1;
    assert_eq!((renamed.payload["workspace_id"].as_str(), renamed.payload["existed"].as_bool()), (Some(workspace_id.as_str()), Some(true)));
    assert!(!chats.join("renamed-01234567").exists(), "a second start made a folder");
    assert_eq!(listed_chats(&mut conn, &mut next_id).await.len(), 1);

    // An open folder is refused with words: no row, and the folder is as it was. A file or a link is passed over: the chat is
    // made at the next name, and nothing through the link.
    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let other = |node: &str| serde_json::json!({"workspace": "ws-1", "node": node});
        let wide = chats.join("wide-aaaaaaaa");
        std::fs::create_dir(&wide).unwrap();
        std::fs::set_permissions(&wide, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(chats.join("file-bbbbbbbb"), "x").unwrap();
        let elsewhere = env.home_root.join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        symlink(&elsewhere, chats.join("link-cccccccc")).unwrap();
        let refused = call(&mut conn, next_id, op::WORKSPACE_CREATE, chat_request(&other("aaaaaaaa1"), "wide")).await;
        next_id += 1;
        assert_eq!(refused.payload["code"], "chat_folder_refused", "{:?}", refused.payload);
        assert!(refused.payload["error"].as_str().unwrap().contains("refusing"), "{:?}", refused.payload);
        assert_eq!(mode_of(&wide), 0o755, "a refusal did not change the folder");
        assert_eq!(listed_chats(&mut conn, &mut next_id).await.len(), 1, "a refused create made a row");
        for (name, node) in [("file", "bbbbbbbb1"), ("link", "cccccccc1")] {
            let made = call(&mut conn, next_id, op::WORKSPACE_CREATE, chat_request(&other(node), name)).await;
            let next = chats.join(format!("{name}-{}-2", &node[..8]));
            assert_eq!(made.payload["project_root"], next.to_string_lossy().as_ref(), "{name}: {:?}", made.payload);
            assert_eq!(mode_of(&next), 0o700);
            let id = made.payload["workspace_id"].as_str().expect("workspace_id");
            let ended = call(&mut conn, next_id + 1, op::WORKSPACE_DESTROY, serde_json::json!({"workspace_id": id})).await;
            next_id += 2;
            assert_eq!(ended.payload["chat_kept"], true, "{:?}", ended.payload);
        }
        assert_eq!(std::fs::read_to_string(chats.join("file-bbbbbbbb")).unwrap(), "x");
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0, "nothing was made through the link");
        assert_eq!(listed_chats(&mut conn, &mut next_id).await.len(), 1, "an ended chat is a session");
    }

    // A project with a folder given is an ordinary create: no chat mark, no folder of the daemon's.
    let plain_root = env.workspace_project_root.to_string_lossy().into_owned();
    let plain = call(&mut conn, next_id, op::WORKSPACE_CREATE, serde_json::json!({
        "label": "chat-plain", "project_root": plain_root, "runtime": "capsule", "project": borealis,
    }))
    .await;
    next_id += 1;
    assert!(plain.payload.get("error").is_none(), "{:?}", plain.payload);
    assert_eq!(listed_chats(&mut conn, &mut next_id).await.len(), 1, "an ordinary create is not a chat");

    // Another project has a chat of its own.
    let third = call(&mut conn, next_id, op::WORKSPACE_CREATE, chat_request(&borealis, "")).await;
    next_id += 1;
    assert!(third.payload.get("error").is_none(), "{:?}", third.payload);
    assert_ne!(third.payload["workspace_id"], workspace_id.as_str());
    assert!(chats.join("project-fedcba98").is_dir(), "no name: the folder is named for the project");
    assert_eq!(listed_chats(&mut conn, &mut next_id).await.len(), 2);

    // Started again on the same state, the chat is still the project's chat and a start of it goes to it.
    env.kill_daemon_bounded().await;
    drop(conn);
    env.spawn_sotd();
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let listed = listed_chats(&mut conn, &mut next_id).await;
    assert_eq!(listed.len(), 2, "{listed:?}");
    let again = call(&mut conn, next_id, op::WORKSPACE_CREATE, chat_request(&atlas, "Atlas Run!")).await;
    assert_eq!((again.payload["workspace_id"].as_str(), again.payload["existed"].as_bool()), (Some(workspace_id.as_str()), Some(true)));

    env.kill_daemon_bounded().await;
}
