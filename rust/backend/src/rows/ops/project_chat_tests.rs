use super::*;

fn project(node: &str) -> ProjectRef {
    ProjectRef { workspace: "ws-1".into(), node: node.into() }
}

fn create_req(value: serde_json::Value) -> WorkspaceCreateReq {
    let mut base = serde_json::json!({"label": "", "project_root": ""});
    base.as_object_mut().unwrap().extend(value.as_object().unwrap().clone());
    serde_json::from_value(base).expect("a create request")
}

/// Only a create that names a project, does not say no and gives no folder is a project's chat.
#[test]
fn a_create_is_a_project_chat_only_with_a_project_no_folder_and_no_refusal() {
    let atlas = serde_json::json!({"workspace": "ws-1", "node": "Atlas"});
    assert!(is_project_chat(&create_req(serde_json::json!({"project": atlas}))), "the flag defaults to true");
    assert!(!is_project_chat(&create_req(serde_json::json!({}))), "no project");
    assert!(!is_project_chat(&create_req(serde_json::json!({"project": atlas, "project_root": "/p"}))), "a folder given");
    assert!(!is_project_chat(&create_req(serde_json::json!({"project": atlas, "project_chat": false}))), "asked not to");
}

/// The name part keeps ASCII letters, digits and hyphens, lowercased, at most 40 characters, with no hyphen at either end,
/// and is `project` when nothing is left; the whole folder name ends with the node's first 8 characters passed through the
/// same filter, so nothing a name or an id holds, a separator or a dot dot included, reaches the path.
#[test]
fn a_folder_name_holds_only_letters_digits_and_hyphens() {
    assert_eq!(name_slug("Atlas Run 2", "project"), "atlasrun2");
    assert_eq!(name_slug("--Atlas--", "project"), "atlas");
    assert_eq!(name_slug("../../etc", "project"), "etc");
    assert_eq!(name_slug("\u{e9}\u{4e2d}!", "project"), "project");
    assert_eq!(name_slug("", "project"), "project");
    assert_eq!(name_slug(&"a".repeat(80), "project"), "a".repeat(40));
    assert_eq!(name_slug(&format!("{}-{}", "a".repeat(39), "b"), "project"), "a".repeat(39), "a hyphen the cut leaves last is dropped");
    assert_eq!(folder_name("Atlas", "0123456789abcdef", "project"), "atlas-01234567");
    assert_eq!(folder_name("Atlas", "AB/../cd-ef.gh0123", "project"), "atlas-abcd-efg");
    assert_eq!(folder_name("", "///", "project"), "project-x");
    assert_eq!(folder_name("..", "0123456789", "place"), "place-01234567", "a place's link has a word of its own");
    for hostile in ["../x", "a/b", "a\\b", "x\0y", ".."] {
        let name = folder_name(hostile, hostile, "place");
        assert!(name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{hostile:?} gave {name:?}");
    }
    let home = Path::new("/home/u");
    assert_eq!(next_chat_folder(home, "Atlas", &project("0123456789")), home.join("sot-projects").join("atlas-01234567"));
}

#[cfg(unix)]
mod folder {
    use super::*;
    use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};

    fn mode(p: &Path) -> u32 {
        std::fs::symlink_metadata(p).unwrap().mode() & 0o777
    }

    fn scratch() -> tempfile::TempDir {
        tempfile::Builder::new().prefix("sot-chat-folder-").tempdir().unwrap()
    }

    /// A folder is made owner-only, with its parent, and made again it is the same folder.
    #[test]
    fn a_chat_folder_is_made_owner_only_and_made_again_is_the_same() {
        let home = scratch();
        let folder = next_chat_folder(home.path(), "Atlas", &project("0123456789"));
        make_chat_folder(&folder).expect("made").keep();
        assert_eq!((mode(&folder), mode(folder.parent().unwrap())), (0o700, 0o700));
        std::fs::write(folder.join("kept"), "x").unwrap();
        drop(make_chat_folder(&folder).expect("made again"));
        assert!(folder.join("kept").exists(), "the second call did not touch what was there");
        std::fs::remove_file(folder.join("kept")).unwrap();
        drop(make_chat_folder(&folder).expect("made again"));
        assert!(folder.is_dir(), "a folder that was there before went");
    }

    /// The folder goes with what its making returned, unless something else is in it by then.
    #[test]
    fn a_folder_that_is_not_kept_goes_only_while_it_is_empty() {
        let home = scratch();
        let folder = next_chat_folder(home.path(), "Atlas", &project("0123456789"));
        let made = make_chat_folder(&folder).expect("made");
        assert!(folder.is_dir());
        drop(made);
        assert!(!folder.exists() && folder.parent().unwrap().is_dir(), "the chat's folder alone goes");
        let made = make_chat_folder(&folder).expect("made");
        std::fs::write(folder.join("notes"), "x").unwrap();
        drop(made);
        assert_eq!(std::fs::read_to_string(folder.join("notes")).unwrap(), "x");
    }

    /// A folder that is a link, a file, wide open or under a link is refused with words, and nothing is made by the
    /// refusal (no parent either, where there was none to verify).
    #[test]
    fn a_chat_folder_that_is_not_a_private_directory_is_refused_and_nothing_is_made() {
        let home = scratch();
        let chats = home.path().join("sot-projects");
        let other = home.path().join("elsewhere");
        std::fs::create_dir(&other).unwrap();
        std::fs::create_dir(&chats).unwrap();
        std::fs::set_permissions(&chats, std::fs::Permissions::from_mode(0o700)).unwrap();

        let wide = chats.join("wide-00000001");
        std::fs::create_dir(&wide).unwrap();
        std::fs::set_permissions(&wide, std::fs::Permissions::from_mode(0o755)).unwrap();
        let linked = chats.join("linked-00000002");
        symlink(&other, &linked).unwrap();
        let file = chats.join("file-00000003");
        std::fs::write(&file, "x").unwrap();
        for (what, folder) in [("a wide folder", &wide), ("a link", &linked), ("a file", &file)] {
            let words = make_chat_folder(folder).expect_err(what);
            assert!(words.contains("refusing") && words.contains(&folder.display().to_string()), "{what}: {words}");
        }
        assert_eq!(mode(&wide), 0o755, "the wide folder was not changed");
        assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0, "nothing was made through the link");

        // The parent itself a link, or wide open: refused before the leaf is touched.
        let home2 = scratch();
        symlink(&other, home2.path().join("sot-projects")).unwrap();
        make_chat_folder(&home2.path().join("sot-projects").join("x-00000004")).expect_err("a parent that is a link");
        assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0, "nothing was made through the parent link");
        let home3 = scratch();
        std::fs::create_dir(home3.path().join("sot-projects")).unwrap();
        std::fs::set_permissions(home3.path().join("sot-projects"), std::fs::Permissions::from_mode(0o755)).unwrap();
        make_chat_folder(&home3.path().join("sot-projects").join("x-00000005")).expect_err("a wide parent");
        assert_eq!(std::fs::read_dir(home3.path().join("sot-projects")).unwrap().count(), 0);
    }
}

/// On Windows a create of a project's chat, one more of it and an ended one started again are refused with their words before
/// anything is made: no row, no claim left held, and no folder under the account's home.
#[cfg(windows)]
#[tokio::test]
async fn a_projects_chat_is_refused_on_windows_before_anything_is_made() {
    let workspaces = Workspaces::new();
    let (ws_events, _rx) = tokio::sync::broadcast::channel(16);
    let node = format!("{:08x}", std::process::id());
    let request = serde_json::json!({
        "label": "", "project_root": "", "agent": "none", "project": {"workspace": "ws-1", "node": node}, "project_name": "Atlas",
        // a regressed refusal stops at the account check, before any row or capsule exists
        "account": "no-such-account",
    });
    let session = crate::session::Session::new();
    let mut another = request.clone();
    another["another"] = serde_json::json!(true);
    let reopen = serde_json::json!({"label": "", "project_root": "", "reopen": chat_name("Atlas", &project(&node))});
    for request in [request, another, reopen] {
        let out = crate::rows::ops::create::handle_workspace_create(1, request, &session, &workspaces, &ws_events).await.unwrap();
        let reply = &out[0].0.payload;
        assert_eq!(reply["code"], "chat_folder_refused", "{reply}");
        assert_eq!(reply["error"], "a project's chat is not made on Windows until its folder can be made owner-only");
    }
    assert!(workspaces.list().is_empty(), "a refused create made a row");
    assert!(workspaces.claim_create(&claim_key(&project(&node))).is_some(), "a refused create left its claim held");
    let home = crate::agents::accounts::account_home().expect("the account has a home folder");
    assert!(!home.join(CHATS_FOLDER).join(chat_name("Atlas", &project(&node))).exists(), "a refused create made the chat's folder");
}

/// Two creates of one project's chat take turns: while the first is on its way the second is refused in words, whatever name it
/// gives the project, and one of another project goes on. The first is held at the hold point just after it took its turn; each
/// that goes on is refused before any row, at the latest for an account this computer has not.
#[cfg(not(windows))]
#[tokio::test]
async fn a_second_create_of_a_projects_chat_waits_for_the_first_to_end() {
    let _pin = crate::paths::EnvPinned::fresh();
    let _home = crate::paths::EnvGuard::capture("HOME");
    let home = tempfile::tempdir().unwrap();
    std::env::set_var("HOME", home.path());
    let workspaces = Workspaces::new();
    let create = |node: &str, name: &str| {
        let request = serde_json::json!({
            "label": "", "project_root": "", "agent": "none", "project": {"workspace": "ws-1", "node": node}, "project_name": name,
            "account": "no-such-account",
        });
        let workspaces = workspaces.clone();
        async move {
            let (ws_events, _rx) = tokio::sync::broadcast::channel(16);
            let session = crate::session::Session::new();
            let out = crate::rows::ops::create::handle_workspace_create(1, request, &session, &workspaces, &ws_events).await.unwrap();
            out[0].0.payload["code"].as_str().unwrap_or_default().to_string()
        }
    };
    let arm = sot_platform::test_hold::Holds::here().arm("rows.create.chat").key("0123456789-turns").hold(1);
    let first = tokio::spawn(create("0123456789-turns", "Atlas"));
    arm.reached_async(0).await;
    assert_eq!(create("0123456789-turns", "Renamed").await, "chat_being_created");
    let another = create("fedcba9876-turns", "Borealis").await;
    assert_ne!(another, "chat_being_created", "another project's chat waited");
    arm.release(0);
    assert_eq!(first.await.unwrap(), another, "the first went on to its own end");
    assert_eq!(create("0123456789-turns", "Atlas").await, another, "its turn was kept after it ended");
    assert_eq!(arm.arrivals(), 2, "the second create went on beside the first");
    assert!(workspaces.list().is_empty());
}

/// The running chat of a project is the marked row whose project it is: an unmarked row of the project and a marked row of
/// another are not it.
#[test]
fn the_chat_of_a_project_is_the_marked_row_with_that_project() {
    let workspaces = Workspaces::new();
    let row = |label: &str, node: &str, chat: bool| {
        let mut ws = Workspace::from_label(label, PathBuf::from("/p"), false, "none".into(), String::new(), String::new());
        ws.project = std::sync::Mutex::new(Some(project(node)));
        ws.project_chat = chat;
        workspaces.insert(ws)
    };
    row("plain", "Atlas", false);
    row("other", "Borealis", true);
    assert!(existing_chat(&workspaces, &project("Atlas")).is_none());
    let chat = row("chat", "Atlas", true);
    assert_eq!(existing_chat(&workspaces, &project("Atlas")).unwrap().workspace_id, chat.workspace_id);
    assert_eq!(claim_key(&project("Atlas")), "project-chat:ws-1:Atlas");
    assert!(claim_key(&project("Atlas")).contains(':'), "a slug holds no colon, so a claim key never meets a label's");
}

/// A plain create of a project's chat goes to its first running one, in the registry's order, and one that asks for another gets
/// the next free folder: a name that is not there or an empty real folder, with another chat's folder, a file and a link
/// passed over and left as they are. Each create here is refused before its row, for an account this computer has not, and takes
/// the folder it made with it, so what it chose is asked of `next_chat_folder`, which it asks too.
#[cfg(not(windows))]
#[tokio::test]
async fn another_chat_gets_the_next_free_folder_and_a_plain_create_goes_to_the_first_running_one() {
    let home = tempfile::Builder::new().prefix("sot-chat-folder-").tempdir_in(sot_platform::test_scratch::durable_temp_dir()).unwrap();
    let _pin = crate::paths::EnvPinned::new(&home.path().join("env"));
    let _home = crate::paths::EnvGuard::capture("HOME");
    std::env::set_var("HOME", home.path());
    let chats = home.path().join("sot-projects");
    let node = "0123456789";
    let workspaces = Workspaces::new();
    let create = |another: bool| {
        let request = serde_json::json!({
            "label": "", "project_root": "", "agent": "none", "project": {"workspace": "ws-1", "node": node}, "project_name": "Atlas",
            "another": another, "account": "no-such-account",
        });
        let workspaces = workspaces.clone();
        async move {
            let (ws_events, _rx) = tokio::sync::broadcast::channel(16);
            let session = crate::session::Session::new();
            crate::rows::ops::create::handle_workspace_create(1, request, &session, &workspaces, &ws_events).await.unwrap()[0].0.payload.clone()
        }
    };
    let names = || {
        let mut names: Vec<String> = std::fs::read_dir(&chats).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    let next = || next_chat_folder(home.path(), "Atlas", &project(node)).file_name().unwrap().to_string_lossy().into_owned();
    // None runs: a plain create goes on to make the first folder.
    assert_eq!(next(), "atlas-01234567");
    assert_eq!(create(false).await["code"], "unknown_account");
    let running = |name: &str| {
        let folder = chats.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("kept"), "x").unwrap();
        let mut ws = Workspace::from_label(name, folder, false, "none".into(), String::new(), String::new());
        ws.project = std::sync::Mutex::new(Some(project(node)));
        ws.project_chat = true;
        workspaces.insert(ws)
    };
    let second = running("atlas-01234567-2");
    let first = running("atlas-01234567");
    let answer = create(false).await;
    assert_eq!((answer["workspace_id"].as_str(), answer["existed"].as_bool()), (Some(first.workspace_id.as_str()), Some(true)), "{answer}");
    assert_ne!(first.workspace_id, second.workspace_id);

    // `-3` is a file and `-4` a link to a folder elsewhere: both are passed over, and `-5` is next.
    std::fs::write(chats.join("atlas-01234567-3"), "a file").unwrap();
    let elsewhere = home.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, chats.join("atlas-01234567-4")).unwrap();
    assert_eq!(next(), "atlas-01234567-5");
    assert_eq!(create(true).await["code"], "unknown_account", "one more is asked for with two running");
    assert_eq!(names(), ["atlas-01234567", "atlas-01234567-2", "atlas-01234567-3", "atlas-01234567-4"]);
    assert_eq!(std::fs::read_to_string(chats.join("atlas-01234567-3")).unwrap(), "a file");
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0, "nothing was made through the link");
    // An empty real folder is used, before a later name.
    std::fs::create_dir(chats.join("atlas-01234567-5")).unwrap();
    assert_eq!(next(), "atlas-01234567-5", "the empty folder was passed over");
}

/// However a create of a project's chat ends without a row, the folder it made is gone and its name is free again, and a folder
/// that was there before, empty and the account's own, stays. The start's own failure (no sot-capsule beside the test binary)
/// comes after the row and its record were written, which go too.
#[cfg(not(windows))]
#[tokio::test]
async fn a_create_that_ends_without_a_row_leaves_no_folder_it_made() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::Builder::new().prefix("sot-chat-folder-").tempdir_in(sot_platform::test_scratch::durable_temp_dir()).unwrap();
    let _pin = crate::paths::EnvPinned::new(&home.path().join("env"));
    let _home = crate::paths::EnvGuard::capture("HOME");
    std::env::set_var("HOME", home.path());
    let chats = home.path().join("sot-projects");
    let folder = chats.join("atlas-01234567");
    let workspaces = Workspaces::new();
    let create = |more: serde_json::Value| {
        let mut request = serde_json::json!({
            "label": "", "project_root": "", "agent": "none", "project": {"workspace": "ws-1", "node": "0123456789"}, "project_name": "Atlas",
        });
        request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let workspaces = workspaces.clone();
        async move {
            let (ws_events, _rx) = tokio::sync::broadcast::channel(16);
            let session = crate::session::Session::new();
            crate::rows::ops::create::handle_workspace_create(1, request, &session, &workspaces, &ws_events).await.unwrap()[0].0.payload.clone()
        }
    };
    let mut busy = Workspace::from_label("busy", home.path().join("busy"), false, "none".into(), String::new(), String::new());
    busy.runtime = "tmux".into();
    let busy = workspaces.insert(busy);
    let _claimed = workspaces.claim_create("claimed").unwrap();
    // A registration that cannot be read: a folder at its name.
    std::fs::create_dir_all(crate::rows::store::toml_path_for("unreadable")).unwrap();
    let refusals = [
        ("bad_agent_name", serde_json::json!({"agent_name": "a b"})),
        ("bad_agent", serde_json::json!({"agent": "robot"})),
        ("bad_runtime", serde_json::json!({"runtime": "tmux"})),
        ("unknown_account", serde_json::json!({"account": "no-such-account"})),
        ("label_in_use", serde_json::json!({"label": "busy"})),
        ("label_in_use", serde_json::json!({"label": "claimed"})),
        ("capsule_spawn_failed", serde_json::json!({"label": "unreadable"})),
        // No Codex where the test runs, and else no sot-capsule.
        ("", serde_json::json!({"agent": "codex"})),
        ("capsule_spawn_failed", serde_json::json!({})),
    ];
    let refused = async |what: &str| {
        for (code, more) in &refusals {
            let answer = create(more.clone()).await;
            assert!(answer["error"].is_string() && (code.is_empty() || answer["code"] == *code), "{what} {more}: {answer}");
            assert_eq!(folder.is_dir(), what == "there before", "{what} {more}: {answer}");
            assert_eq!(std::fs::read_dir(&chats).unwrap().count(), usize::from(folder.is_dir()), "{what} {more}: something else was left");
        }
    };
    refused("made").await;
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    refused("there before").await;
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "what a create put in it was left");
    std::fs::remove_dir(&folder).unwrap();
    assert!(workspaces.close_gate_and_settle(std::time::Instant::now()));
    let answer = create(serde_json::json!({})).await;
    assert!(answer["error"].as_str().is_some_and(|words| words.contains("shutting down")), "{answer}");
    assert!(!folder.exists(), "a start refused by the shutdown left its folder");
    let rows: Vec<String> = workspaces.list().iter().map(|row| row.workspace_id.clone()).collect();
    assert_eq!(rows, [busy.workspace_id.clone()]);
}
