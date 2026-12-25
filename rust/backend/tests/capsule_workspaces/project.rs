//! A session's project, the person's word kept on its row, across a daemon restart, and a project's chats: made, kept, started
//! again and deleted.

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

/// The conversation the stand-in agent of the test below is in.
#[cfg(target_os = "linux")]
const CHATTED: &str = "0f0e0d0c-aaaa-4bbb-8ccc-000000000007";

/// Stand-ins in `dir`, first on the daemon's `PATH`: a `claude` that writes the folder and the arguments of each start as a
/// line of `starts`, and its environment to `env`, and waits; and a `gio` that writes its arguments to `gio-asked` and fails.
#[cfg(target_os = "linux")]
fn write_stand_ins(dir: &Path) {
    std::fs::create_dir_all(dir).expect("mkdir stand-ins");
    let at = dir.display();
    let claude = format!("#!/bin/sh\nenv -0 > '{at}/env'\nprintf '%s\\n' \"$PWD $(echo \"$*\" | tr '\\n' ' ')\" >> '{at}/starts'\nwhile :; do sleep 1; done\n");
    sot_platform::test_exec::write_executable(&dir.join("claude"), claude);
    sot_platform::test_exec::write_executable(&dir.join("gio"), format!("#!/bin/sh\necho \"$*\" >> '{at}/gio-asked'\nexit 1\n"));
}

/// The installed prompt hook run as Claude Code runs it, in the environment the agent of the last start was given, with a
/// prompt's event of the conversation `id`. The script it calls for the work-state is a stand-in.
#[cfg(target_os = "linux")]
fn run_prompt_hook(env: &Env, agent_env: &Path, id: &str) {
    use std::io::Write as _;
    use std::os::unix::ffi::OsStrExt as _;
    std::fs::create_dir_all(env.comm_root.join("bin")).expect("mkdir comm bin");
    sot_platform::test_exec::write_executable(&env.comm_root.join("bin/comm-status.sh"), "#!/bin/sh\nexit 0\n");
    let hook = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../comm/work_state/hooks/comm-status-working.sh");
    let given = std::fs::read(agent_env).expect("the agent's environment");
    let pairs = given.split(|b| *b == 0).filter_map(|pair| {
        let cut = pair.iter().position(|b| *b == b'=')?;
        Some((std::ffi::OsStr::from_bytes(&pair[..cut]), std::ffi::OsStr::from_bytes(&pair[cut + 1..])))
    });
    let mut run = std::process::Command::new("bash")
        .arg(hook)
        .env_clear()
        .envs(pairs)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("run the hook");
    let event = serde_json::json!({ "hook_event_name": "UserPromptSubmit", "session_id": id, "prompt": "a made-up prompt" });
    run.stdin.take().unwrap().write_all(event.to_string().as_bytes()).unwrap();
    assert!(run.wait().expect("the hook ends").success());
}

/// The whole life of a kept chat over a real daemon: ended, it stays with its folder and its record and is listed, before and
/// after a daemon restart that starts no agent for it; started again it is a new session in the same folder whose agent
/// resumes the conversation the prompt hook named; deleted, its folder goes whole to the chats' own trash where the system's
/// fails, and what a link in it leads to and the project's other chat are untouched; put back by hand, it is listed again.
#[cfg(target_os = "linux")]
#[tokio::test]
#[allow(clippy::too_many_lines, reason = "one test scenario: a project's chat ended, reopened, deleted and put back")]
async fn an_ended_chat_is_reopened_in_its_conversation_and_a_deleted_one_goes_to_the_trash() {
    let _serial = SERIAL.lock().await;
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd: build it first");
    let env = Env::new("kept");
    let stand_ins = env._tmp.path().join("stand-ins");
    write_stand_ins(&stand_ins);
    env.spawn_sotd_with_prepended_path(&stand_ins);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let atlas = serde_json::json!({"workspace": "ws-1", "node": "0123456789abcdef"});
    let chats = env.home_root.join("sot-projects");
    let folder = chats.join("atlas-01234567");
    let started = || -> Vec<String> {
        let starts = std::fs::read_to_string(stand_ins.join("starts")).unwrap_or_default();
        starts.lines().filter(|line| line.starts_with(&format!("{} ", folder.display()))).map(str::to_string).collect()
    };
    macro_rules! ask {
        ($op:expr, $payload:tt) => {{
            next_id += 1;
            call(&mut conn, next_id - 1, $op, serde_json::json!($payload)).await.payload
        }};
    }

    // The first chat, in a conversation its prompt hook names and Claude Code would have on disk.
    let first = ask!(op::WORKSPACE_CREATE, {"label": "", "project_root": "", "agent": "claude", "project": atlas, "project_name": "Atlas"});
    let first_id = first["workspace_id"].as_str().unwrap_or_else(|| panic!("no chat: {first}")).to_string();
    assert_eq!(first["project_root"], folder.to_string_lossy().as_ref());
    poll_for_phase(&mut conn, &mut next_id, &first_id, "ready", BOUND.max(Duration::from_secs(60))).await;
    run_prompt_hook(&env, &stand_ins.join("env"), CHATTED);
    let kept = env.home_root.join(".claude/projects/as-claude-code-names-it");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join(format!("{CHATTED}.jsonl")), format!("{}\n", serde_json::json!({"type": "user", "cwd": folder}))).unwrap();

    // Another chat of the project beside it, in the next folder.
    let second = ask!(op::WORKSPACE_CREATE, {"label": "", "project_root": "", "agent": "claude", "project": atlas, "project_name": "Atlas", "another": true});
    assert_eq!(second["project_root"], chats.join("atlas-01234567-2").to_string_lossy().as_ref(), "{second}");
    let second_id = second["workspace_id"].as_str().expect("workspace_id").to_string();
    poll_for_phase(&mut conn, &mut next_id, &second_id, "ready", BOUND.max(Duration::from_secs(60))).await;

    let outside = env.home_root.join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("frames"), "frames").unwrap();
    std::os::unix::fs::symlink(&outside, folder.join("data")).unwrap();

    // Ended, the chat stays.
    let state_dir = state_dir_from_list(&mut conn, &mut next_id, &first_id).await;
    let running = ask!(op::WORKSPACE_DELETE_CHAT, {"chat": "atlas-01234567"});
    assert_eq!(running["code"], "chat_running", "{running}");
    let ended = ask!(op::WORKSPACE_DESTROY, {"workspace_id": first_id});
    assert_eq!(ended["chat_kept"], true, "{ended}");
    poll_until(|| async { (!state_dir.exists()).then_some(()) }, BOUND, "the ended session's state folder to go").await;
    let listed = ask!(op::WORKSPACE_LIST, {});
    let chat = listed["ended_chats"].clone();
    assert_eq!(chat.as_array().map(Vec::len), Some(1), "{listed}");
    assert_eq!((chat[0]["chat"].as_str(), chat[0]["agent"].as_str(), &chat[0]["project"]), (Some("atlas-01234567"), Some("claude"), &atlas));
    assert!(find_row(&listed, &first_id).is_none() && find_row(&listed, &second_id).is_some(), "{listed}");

    // A daemon started again on the same state lists the same and starts nothing for it.
    let before = started();
    env.kill_daemon_bounded().await;
    drop(conn);
    env.spawn_sotd_with_prepended_path(&stand_ins);
    (conn, next_id) = connect_and_hello(&env.socket_path).await;
    poll_for_phase(&mut conn, &mut next_id, &second_id, "ready", BOUND.max(Duration::from_secs(60))).await;
    let again = ask!(op::WORKSPACE_LIST, {});
    assert_eq!(again["ended_chats"], chat, "{again}");
    assert_eq!((started(), before.len()), (before.clone(), 1), "a daemon's start began the ended chat's agent");

    // Started again: a new session in the old folder, its agent in the conversation it had.
    let back = ask!(op::WORKSPACE_CREATE, {"label": "", "project_root": "", "reopen": "atlas-01234567"});
    assert_eq!((&back["project_root"], &back["reopened"]), (&first["project_root"], &serde_json::json!({"resumed": true})), "{back}");
    let back_id = back["workspace_id"].as_str().expect("workspace_id").to_string();
    assert_ne!(back_id, first_id, "the reopened chat has the ended session's id");
    poll_for_phase(&mut conn, &mut next_id, &back_id, "ready", BOUND.max(Duration::from_secs(60))).await;
    let starts = started();
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert!(!starts[0].contains("--resume") && starts[1].contains(&format!("--resume {CHATTED}")), "{starts:?}");
    let listed = ask!(op::WORKSPACE_LIST, {});
    assert!(listed.get("ended_chats").is_none(), "a running chat is listed ended: {listed}");

    // Ended and deleted: the folder is moved whole, and nothing else.
    let ended = ask!(op::WORKSPACE_DESTROY, {"workspace_id": back_id});
    assert_eq!(ended["chat_kept"], true, "{ended}");
    let deleted = ask!(op::WORKSPACE_DELETE_CHAT, {"chat": "atlas-01234567"});
    let trashed = PathBuf::from(deleted["trash_path"].as_str().unwrap_or_else(|| panic!("no trash path: {deleted}")));
    assert_eq!(deleted["chat"], "atlas-01234567");
    assert_eq!(trashed.parent(), Some(chats.canonicalize().unwrap().join(".sot-trash").as_path()));
    assert_eq!(std::fs::read_to_string(stand_ins.join("gio-asked")).unwrap(), format!("trash {}\n", folder.canonicalize().unwrap_or(folder.clone()).display()));
    assert!(!folder.exists() && std::fs::symlink_metadata(trashed.join("data")).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(outside.join("frames")).unwrap(), "frames");
    assert!(chats.join("atlas-01234567-2/.sot/chat/record.toml").is_file());
    let listed = ask!(op::WORKSPACE_LIST, {});
    assert!(listed.get("ended_chats").is_none() && find_row(&listed, &second_id).is_some(), "{listed}");

    // Put back by hand, it is an ended chat again.
    std::fs::rename(&trashed, &folder).unwrap();
    let listed = ask!(op::WORKSPACE_LIST, {});
    assert_eq!(listed["ended_chats"][0]["chat"], "atlas-01234567", "{listed}");

    env.kill_daemon_bounded().await;
}

/// The computer's restart ends the daemon and every agent, and the next daemon starts each chat's agent in a new conversation.
/// A chat ended then with nothing typed is opened again in the conversation it had before.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_chat_ended_after_its_computers_restart_comes_back_in_its_conversation() {
    let _serial = SERIAL.lock().await;
    assert!(sot_capsule_exe().is_file(), "{CAPSULE_EXE_NAME} not found next to sotd: build it first");
    let env = Env::new("reboot");
    let stand_ins = env._tmp.path().join("stand-ins");
    write_stand_ins(&stand_ins);
    env.spawn_sotd_with_prepended_path(&stand_ins);
    let (mut conn, mut next_id) = connect_and_hello(&env.socket_path).await;
    let request = serde_json::json!({"label": "", "project_root": "", "agent": "claude", "project": {"workspace": "ws-1", "node": "0123456789abcdef"}, "project_name": "Atlas"});
    let made = call(&mut conn, next_id, op::WORKSPACE_CREATE, request).await.payload;
    next_id += 1;
    let id = made["workspace_id"].as_str().unwrap_or_else(|| panic!("no chat: {made}")).to_string();
    let folder = env.home_root.join("sot-projects/atlas-01234567");
    poll_for_phase(&mut conn, &mut next_id, &id, "ready", BOUND.max(Duration::from_secs(60))).await;
    run_prompt_hook(&env, &stand_ins.join("env"), CHATTED);
    let kept = env.home_root.join(".claude/projects/as-claude-code-names-it");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join(format!("{CHATTED}.jsonl")), format!("{}\n", serde_json::json!({"type": "user", "cwd": folder}))).unwrap();

    env.kill_daemon_bounded().await;
    drop(conn);
    kill_capsule(&env.state_root);
    let starts = || std::fs::read_to_string(stand_ins.join("starts")).unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>();
    assert_eq!(starts().len(), 1);
    env.spawn_sotd_with_prepended_path(&stand_ins);
    (conn, next_id) = connect_and_hello(&env.socket_path).await;
    poll_until(|| async { (starts().len() == 2).then_some(()) }, BOUND.max(Duration::from_secs(60)), "the chat's agent to start after the restart").await;
    assert!(!starts()[1].contains("--resume"), "the restart resumed the conversation by itself: {:?}", starts());
    poll_for_phase(&mut conn, &mut next_id, &id, "ready", BOUND.max(Duration::from_secs(60))).await;

    let ended = call(&mut conn, next_id, op::WORKSPACE_DESTROY, serde_json::json!({"workspace_id": id})).await.payload;
    assert_eq!(ended["chat_kept"], true, "{ended}");
    let back = call(&mut conn, next_id + 1, op::WORKSPACE_CREATE, serde_json::json!({"label": "", "project_root": "", "reopen": "atlas-01234567"})).await.payload;
    assert_eq!(back["reopened"], serde_json::json!({"resumed": true}), "{back}");
    poll_until(|| async { (starts().len() == 3).then_some(()) }, BOUND.max(Duration::from_secs(60)), "the reopened chat's agent to start").await;
    assert!(starts()[2].contains(&format!("--resume {CHATTED}")), "{:?}", starts());
    env.kill_daemon_bounded().await;
}
