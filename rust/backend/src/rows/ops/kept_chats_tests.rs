#![cfg(unix)]
use super::*;
use crate::rows::Workspace;
use sot_protocol::ProjectRef;
use std::os::unix::fs::symlink;

pub(super) const HOST: &str = "host-a";

/// A scratch home with a daemon environment of its own, on `HOST`.
pub(super) struct Home {
    _guards: [crate::paths::EnvGuard; 2],
    _pin: crate::paths::EnvPinned,
    pub(super) dir: tempfile::TempDir,
}

pub(super) fn home() -> Home {
    let dir = tempfile::Builder::new().prefix("sot-kept-chats-").tempdir_in(sot_platform::test_scratch::durable_temp_dir()).unwrap();
    let pin = crate::paths::EnvPinned::new(&dir.path().join("env"));
    let guards = ["HOME", "SOT_SELF_HOST"].map(crate::paths::EnvGuard::capture);
    std::env::set_var("HOME", dir.path());
    std::env::set_var("SOT_SELF_HOST", HOST);
    Home { _guards: guards, _pin: pin, dir }
}

impl Home {
    pub(super) fn chats(&self) -> PathBuf {
        self.dir.path().join("sot-projects")
    }

    /// A chat of Atlas named `name`, its record written by a save; the row is registered nowhere.
    pub(super) fn chat(&self, name: &str) -> Workspace {
        let folder = self.chats().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let mut ws = Workspace::from_label(name, folder, true, "claude".into(), String::new(), String::new());
        ws.project = std::sync::Mutex::new(Some(ProjectRef { workspace: "ws-1".into(), node: "Atlas".into() }));
        ws.project_chat = true;
        crate::rows::store::save(&ws).unwrap();
        assert!(ws.project_root.join(RECORD).is_file(), "the save wrote no record");
        ws
    }

    /// `edit` applied to the text of `ws`'s record.
    pub(super) fn edit(&self, ws: &Workspace, edit: impl Fn(String) -> String) {
        let record = ws.project_root.join(RECORD);
        std::fs::write(&record, edit(std::fs::read_to_string(&record).unwrap())).unwrap();
    }
}

pub(super) const RECORD: &str = ".sot/chat/record.toml";

fn names(home: &Home, workspaces: &Workspaces) -> Vec<String> {
    ended_in(home.dir.path(), HOST, workspaces).into_iter().map(|chat| chat.listed.chat).collect()
}

/// An ended chat is a real folder of the account's in the chats folder, with a record this host wrote, that no registered row
/// has as its root; the last used comes first. Nothing else there is one.
#[test]
fn an_ended_chat_is_a_record_in_its_folder_that_no_session_holds() {
    let home = home();
    let workspaces = Workspaces::new();
    assert!(names(&home, &workspaces).is_empty(), "no chats folder");

    let used = |at: &'static str| move |text: String| format!("{text}used_at = \"{at}\"\n");
    home.edit(&home.chat("ended-old"), used("2026-12-20T10:00:00Z"));
    home.edit(&home.chat("ended-new"), used("2026-12-21T10:00:00Z"));
    home.edit(&home.chat("ended-old-2"), used("2026-12-20T10:00:00Z"));
    workspaces.insert(home.chat("running"));
    // A session that is no chat, in a chat's folder, by another spelling of it.
    let held = home.chat("held");
    symlink(&held.project_root, home.dir.path().join("spelled")).unwrap();
    workspaces.insert(Workspace::from_label("shell", home.dir.path().join("spelled"), false, "none".into(), String::new(), String::new()));

    home.edit(&home.chat("elsewhere"), |text| text.replace(HOST, "host-b"));
    symlink(home.chats().join("ended-new"), home.chats().join("linked")).unwrap();
    home.edit(&home.chat("no-row"), |_| "words".into());
    home.edit(&home.chat("no-chat"), |text| text.replace("project_chat  = true", ""));
    home.edit(&home.chat("no-project"), |text| text.replace("project_node", "later_node"));
    home.edit(&home.chat("too-long"), |text| format!("{text}# {}\n", "x".repeat(64 * 1024)));
    let fifo = home.chat("fifo").project_root.join(RECORD);
    std::fs::remove_file(&fifo).unwrap();
    let name = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
    // SAFETY: a NUL-terminated path of the test's own.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    std::fs::create_dir(home.chats().join("empty")).unwrap();
    std::fs::write(home.chats().join("a-file"), "x").unwrap();
    home.chat(".sot-trash/1-thrown");

    let listed = ended_in(home.dir.path(), HOST, &workspaces);
    let order: Vec<_> = listed.iter().map(|chat| chat.listed.chat.as_str()).collect();
    assert_eq!(order, ["ended-new", "ended-old", "ended-old-2"]);
    let first = &listed[0].listed;
    assert_eq!(first.project_root, home.chats().join("ended-new").to_string_lossy(), "spelled as a create spells it");
    assert_eq!((first.agent.as_str(), first.project.node.as_str(), first.used_at.as_str()), ("claude", "Atlas", "2026-12-21T10:00:00Z"));

    // The folder a record is found in is the chat's, whatever path the record holds.
    std::fs::rename(home.chats().join("ended-old"), home.chats().join("moved")).unwrap();
    let moved = ended_in(home.dir.path(), HOST, &workspaces).into_iter().find(|chat| chat.listed.chat == "moved").expect("listed by its folder");
    assert_eq!(moved.folder, home.chats().join("moved"));
}

/// Whether a session holds a chat's folder is told from what its row holds in memory, for the list, for a chat asked for by its
/// name and for a delete: here the links the rows' folders were given by are gone, so nothing asked of the file system would
/// find them.
#[test]
fn a_row_is_told_from_an_ended_chat_with_nothing_asked_of_its_folder() {
    let home = home();
    let workspaces = Workspaces::new();
    let above = home.chat("above").project_root;
    std::fs::create_dir(above.join("code")).unwrap();
    let held = home.chat("held").project_root;
    let links = home.dir.path().join("links");
    std::fs::create_dir(&links).unwrap();
    for (label, folder) in [("shell", held), ("deep", above.join("code"))] {
        symlink(folder, links.join(label)).unwrap();
        workspaces.insert(Workspace::from_label(label, links.join(label), false, "none".into(), String::new(), String::new()));
    }
    std::fs::remove_dir_all(&links).unwrap();

    assert_eq!(names(&home, &workspaces), ["above"]);
    assert!(matches!(find(&workspaces, "held"), Found::Running(row) if row.label == "shell"));
    for (chat, label) in [("held", "'shell'"), ("above", "'deep'")] {
        let (code, words) = delete(&workspaces, chat, |_, _| panic!("the trash was asked")).expect_err(chat);
        assert!(code == "chat_running" && words.contains(label), "{chat}: {code}: {words}");
    }
}

/// What a reopened chat's first leg is: the recorded conversation by its id when the account still has it and it was started
/// in the chat's folder, and otherwise the ordinary leg, with the reason in words.
#[test]
fn a_reopened_chat_resumes_its_recorded_conversation_or_says_why_not() {
    let home = home();
    let id = "0f8fad5b-d9cb-469f-a165-70867728950e";
    let folder = home.chat("atlas").project_root;
    let conversation = |config: &str, started_in: &Path| {
        let kept = home.dir.path().join(config).join("projects/a-folder");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join(format!("{id}.jsonl")), format!("{{\"type\":\"summary\"}}\n{}\n", serde_json::json!({"cwd": started_in}))).unwrap();
    };
    let leg = |agent: &str, account: &str, recorded: Option<&str>| {
        let mut chat = ended_in(home.dir.path(), HOST, &Workspaces::new()).remove(0);
        (chat.listed.agent, chat.account, chat.conversation) = (agent.into(), account.into(), recorded.map(String::from));
        let (argv, said) = chat.leg(home.dir.path(), vec!["ordinary".into()], |id| Ok(vec!["claude".into(), "--resume".into(), id.into()]));
        assert_eq!(said.resumed, said.why.is_empty());
        assert_eq!(argv == ["ordinary"], !said.resumed, "{argv:?}");
        if said.resumed { argv.join(" ") } else { said.why }
    };
    let resumed = format!("claude --resume {id}");
    assert_eq!(leg("claude", "", Some(id)), NO_LONGER_THERE);
    conversation(".claude", home.dir.path());
    assert_eq!(leg("claude", "", Some(id)), NOT_ITS_FOLDER);
    conversation(".claude", &folder);
    assert_eq!(leg("claude", "", Some(id)), resumed);
    // The chat's own account is the one that must have it.
    assert_eq!(leg("claude", "team", Some(id)), NO_LONGER_THERE);
    conversation(".claude-auth/team", &folder);
    assert_eq!(leg("claude", "team", Some(id)), resumed);
    for none in [None, Some(""), Some("--continue"), Some("../0f8fad5b")] {
        assert_eq!(leg("claude", "", none), NONE_RECORDED);
    }
    assert_eq!(leg("codex", "", Some(id)), CODEX);
    assert_eq!(leg("none", "", None), NO_AGENT);
}

/// A reopening is found by the chat's folder's name and goes on as its record says: a chat a session holds is answered as that
/// session, a name no ended chat has (a path among them) is refused, and one whose start fails stays ended with its record.
#[tokio::test]
async fn a_reopening_finds_its_chat_by_name_and_a_failed_one_leaves_it_ended() {
    let home = home();
    sot_platform::host::paths::secure_private_dir(&home.dir.path().join("sot-projects")).unwrap();
    let workspaces = Workspaces::new();
    let private = |ws: &Workspace| std::fs::set_permissions(&ws.project_root, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let running = workspaces.insert(home.chat("atlas-running"));
    let ended = home.chat("atlas-ended");
    private(&ended);
    home.edit(&ended, |text| text.replace("\"claude\"", "\"none\""));
    let reopen = |name: &str| {
        let request = serde_json::json!({"label": "", "project_root": "", "reopen": name, "project": {"workspace": "", "node": ""}});
        let workspaces = workspaces.clone();
        async move {
            let (ws_events, _rx) = tokio::sync::broadcast::channel(16);
            let session = crate::session::Session::new();
            crate::rows::ops::create::handle_workspace_create(1, request, &session, &workspaces, &ws_events).await.unwrap()[0].0.payload.clone()
        }
    };
    let answer = reopen("atlas-running").await;
    assert_eq!((answer["workspace_id"].as_str(), answer["existed"].as_bool()), (Some(running.workspace_id.as_str()), Some(true)), "{answer}");
    assert!(answer.get("reopened").is_none(), "{answer}");
    let whole = ended.project_root.to_string_lossy().into_owned();
    for none in ["", "..", "nothing-here", "../sot-projects/atlas-ended", "atlas-ended/", whole.as_str()] {
        assert_eq!(reopen(none).await["code"], "no_such_chat", "{none:?}");
    }
    // No sot-capsule beside the test binary: the start fails after the row was made.
    let record = std::fs::read(ended.project_root.join(RECORD)).unwrap();
    let answer = reopen("atlas-ended").await;
    assert_eq!(answer["code"], "capsule_spawn_failed", "{answer}");
    assert_eq!(std::fs::read(ended.project_root.join(RECORD)).unwrap(), record, "the record is what it was");
    assert_eq!(names(&home, &workspaces), ["atlas-ended"]);
    assert_eq!(workspaces.list().len(), 1);
}

/// A delete moves an ended chat's own folder, whole and with the links in it, by the trash step it is given, and what a link
/// leads to stays; a chat that runs, is being started or has a session beneath its folder, another computer's, and every name
/// no ended chat has are refused with nothing asked of the trash, and a trash that fails leaves the chat listed.
#[test]
fn a_delete_moves_only_an_ended_chats_own_folder_to_the_trash() {
    let home = home();
    let workspaces = Workspaces::new();
    let outside = home.dir.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("frames"), "frames").unwrap();
    let ended = home.chat("ended").project_root;
    symlink(&outside, ended.join("data")).unwrap();
    let beside = home.chat("ended-2").project_root;
    let running = workspaces.insert(home.chat("running"));
    let above = home.chat("above").project_root;
    std::fs::create_dir(above.join("code")).unwrap();
    workspaces.insert(Workspace::from_label("deep", above.join("code"), false, "none".into(), String::new(), String::new()));
    home.edit(&home.chat("elsewhere"), |text| text.replace(HOST, "host-b"));
    std::fs::create_dir(home.chats().join(".sot-trash")).unwrap();

    let asked = std::cell::Cell::new(0);
    // The trash step's own fallback, with no program run.
    let to_trash = |folder: &Path, root: &Path| {
        asked.set(asked.get() + 1);
        let place = root.join(".sot-trash").join(folder.file_name().unwrap());
        std::fs::rename(folder, &place)?;
        Ok(Some(place))
    };
    let refused = |name: &str| delete(&workspaces, name, to_trash).expect_err(name);
    assert_eq!(refused("running").0, "chat_running");
    assert!(refused("running").1.contains(&running.label), "{}", refused("running").1);
    let (code, words) = refused("above");
    assert!(code == "chat_running" && words.contains("'deep'"), "{code}: {words}");
    let claim = workspaces.claim_create("ended").expect("free");
    let (code, words) = refused("ended");
    assert!(code == "chat_running" && words.contains("is being started, ended or deleted"), "claimed by another: {code}: {words}");
    drop(claim);
    let whole = ended.to_string_lossy().into_owned();
    for none in ["elsewhere", "..", "../x", "../sot-projects/ended", "ended/", "ended/.", whole.as_str(), ".sot-trash", ""] {
        assert_eq!(refused(none).0, "no_such_chat", "{none:?}");
    }
    assert_eq!(asked.get(), 0, "a refusal asked the trash");
    let (code, words) = delete(&workspaces, "ended", |_, _| anyhow::bail!("no room")).expect_err("a trash that fails");
    assert!(code == "chat_delete_failed" && words.contains("no room"), "{code}: {words}");
    assert!(ended.is_dir() && names(&home, &workspaces).contains(&"ended".to_string()));

    let place = delete(&workspaces, "ended", to_trash).expect("deleted").expect("the folder's own trash");
    assert_eq!((place.parent().unwrap().file_name().unwrap().to_str(), asked.get()), (Some(".sot-trash"), 1));
    assert!(!ended.exists() && place.join(RECORD).is_file() && place.join("data").is_symlink(), "moved whole");
    assert_eq!(std::fs::read_to_string(outside.join("frames")).unwrap(), "frames");
    assert_eq!(names(&home, &workspaces), ["above", "ended-2"]);
    assert!(beside.join(RECORD).is_file() && running.project_root.join(RECORD).is_file() && above.join(RECORD).is_file());
    // Put back by hand, it is an ended chat again.
    std::fs::rename(&place, &ended).unwrap();
    assert!(names(&home, &workspaces).contains(&"ended".to_string()));
}

/// A link put in an ended chat's place after the delete found it is what goes to the trash, never the folder it leads to.
#[test]
fn a_link_put_in_a_deleted_chats_place_is_not_followed() {
    let home = home();
    let workspaces = Workspaces::new();
    // A name only this test's arrival carries at the hold point.
    let chat = home.chat("swapped-for-a-link").project_root;
    let outside = home.dir.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("frames"), "frames").unwrap();
    let arm = sot_platform::test_hold::Holds::here().arm("rows.chat.delete").key("swapped-for-a-link").hold(1);
    let given = std::thread::scope(|threads| {
        let deletes = threads.spawn(|| {
            let mut given = None;
            delete(&workspaces, "swapped-for-a-link", |folder, _| {
                given = Some(folder.to_path_buf());
                Ok(None)
            })
            .expect("deleted");
            given.expect("the trash was asked")
        });
        arm.reached(0);
        std::fs::rename(&chat, home.dir.path().join("aside")).unwrap();
        symlink(&outside, &chat).unwrap();
        arm.release(0);
        deletes.join().unwrap()
    });
    assert_eq!(given, home.chats().canonicalize().unwrap().join("swapped-for-a-link"));
}
