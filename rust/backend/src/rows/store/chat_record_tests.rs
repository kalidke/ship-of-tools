use super::*;
use crate::rows::Workspaces;
use sot_protocol::ProjectRef;
use std::path::PathBuf;

/// A scratch home with an environment of its own.
struct Home {
    _home: crate::paths::EnvGuard,
    _pin: crate::paths::EnvPinned,
    dir: tempfile::TempDir,
}

fn home() -> Home {
    let dir = tempfile::Builder::new().prefix("sot-chat-record-").tempdir_in(sot_platform::test_scratch::durable_temp_dir()).unwrap();
    let pin = crate::paths::EnvPinned::new(&dir.path().join("env"));
    let guard = crate::paths::EnvGuard::capture("HOME");
    sot_platform::host::paths::secure_private_dir(&dir.path().join("sot-projects")).unwrap();
    std::env::set_var("HOME", dir.path());
    Home { _home: guard, _pin: pin, dir }
}

fn atlas() -> ProjectRef {
    ProjectRef { workspace: "ws-1".into(), node: "0123456789".into() }
}

/// A Claude row in a folder of its own under `home`, a project's chat when `chat`.
fn row(home: &Home, name: &str, chat: bool) -> Workspace {
    let folder = home.dir.path().join("sot-projects").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let mut ws = Workspace::from_label(name, folder, true, "claude".into(), String::new(), String::new());
    ws.project = std::sync::Mutex::new(Some(atlas()));
    ws.project_chat = chat;
    ws
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect()
}

/// A chat's record says what its row says at every save, an ordinary row has none, a `.sot` that leads out of the folder takes
/// no record and leaves the save good, a row with no record gets one at a start, and a create whose start fails leaves the
/// folder as it was: empty, or with the record that was there.
#[cfg(unix)]
#[tokio::test]
async fn a_chats_record_follows_its_row() {
    let home = home();
    let save = |ws: &Workspace| super::super::save(ws).expect("the row's file is written");
    let made = row(&home, "atlas-01234567", true);
    let file = save(&made);
    let record = read(&made.project_root).expect("a record");
    assert_eq!((record.host.as_str(), record.row.project(), record.row.agent()), (super::super::declared_host().as_str(), Some(atlas()), "claude".into()));
    assert!(std::fs::read_to_string(made.project_root.join(FILE)).unwrap().starts_with(&std::fs::read_to_string(&file).unwrap()), "the keys of the row's file");
    assert_eq!(record.conversation, None);

    *made.account.lock().unwrap() = "team".into();
    *made.project.lock().unwrap() = Some(ProjectRef { node: "Beacon".into(), ..atlas() });
    save(&made);
    let record = read(&made.project_root).expect("a record");
    assert_eq!((record.row.account(), record.row.project().unwrap().node), ("team".to_string(), "Beacon".to_string()));

    let plain = row(&home, "plain", false);
    save(&plain);
    assert!(entries(&plain.project_root).is_empty(), "an ordinary row has no record");

    let linked = row(&home, "linked-01234567", true);
    let outside = home.dir.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, linked.project_root.join(".sot")).unwrap();
    save(&linked);
    assert!(entries(&outside).is_empty(), "a record was written through a link");
    std::fs::create_dir(outside.join("chat")).unwrap();
    std::fs::write(outside.join("chat/record.toml"), std::fs::read(made.project_root.join(FILE)).unwrap()).unwrap();
    assert!(read(&linked.project_root).is_none(), "a record was read through a link");

    // A chat made before the record was: its row's file alone, and a daemon's start.
    std::fs::remove_dir_all(made.project_root.join(".sot")).unwrap();
    let reg = Workspaces::new();
    super::super::scan_disk(&reg, false).unwrap();
    assert_eq!(read(&made.project_root).expect("a start writes the record").row.account(), "team");

    // A create whose start fails: no sot-capsule beside the test binary.
    let reg = Workspaces::new();
    let (ws_events, _rx) = tokio::sync::broadcast::channel(16);
    let request = serde_json::json!({"label": "", "project_root": "", "agent": "none", "project_name": "Crane", "project": {"workspace": "ws-1", "node": "abcdefgh"}});
    let out = crate::rows::ops::create::handle_workspace_create(1, request, &crate::session::Session::new(), &reg, &ws_events).await.unwrap();
    assert_eq!(out[0].0.payload["code"], "capsule_spawn_failed", "{:?}", out[0].0.payload);
    let folder = home.dir.path().join("sot-projects/crane-abcdefgh");
    assert!(folder.is_dir() && entries(&folder).is_empty(), "the folder is empty again: {:?}", entries(&folder));
}

/// A session's end notes the conversation its hooks last named and when the chat was last used; a save after it and an end
/// that names none keep what was noted, and a later conversation replaces it.
#[cfg(unix)]
#[test]
fn a_sessions_end_notes_its_conversation_in_the_record() {
    let home = home();
    let ws = row(&home, "atlas-01234567", true);
    super::super::save(&ws).unwrap();
    let state = crate::rows::spawn::state_root::state_dir_for(&sot_platform::host::state_dir::sot_state_dir().unwrap(), &ws.workspace_id);
    std::fs::create_dir_all(&state).unwrap();
    let noted = || read(&ws.project_root).unwrap();
    let ends = || assert!(crate::rows::run::end::remove_row_files(&ws));
    ends();
    assert_eq!(noted().conversation, None, "no hook had named one");

    let ids = ["0f8fad5b-d9cb-469f-a165-70867728950e", "7c9e6679-7425-40de-944b-e07fc1f90ae7"];
    std::fs::write(state.join("claude-session"), format!("{}\n", ids[0])).unwrap();
    let prompted = std::time::UNIX_EPOCH + std::time::Duration::from_secs(4_000_000_000);
    std::fs::File::options().write(true).open(state.join("claude-session")).unwrap().set_modified(prompted).unwrap();
    ends();
    assert_eq!((noted().conversation.as_deref(), noted().used_at.as_str()), (Some(ids[0]), "2096-10-02T07:06:40Z"));

    std::fs::remove_file(state.join("claude-session")).unwrap();
    super::super::save(&ws).unwrap();
    assert_eq!((noted().conversation.as_deref(), noted().used_at.as_str()), (Some(ids[0]), "2096-10-02T07:06:40Z"), "a save keeps what the end noted");
    ends();
    assert_eq!(noted().conversation.as_deref(), Some(ids[0]), "an end with nothing typed keeps it");
    assert_ne!(noted().used_at, "2096-10-02T07:06:40Z", "and says when it was used now");

    std::fs::write(state.join("claude-session"), ids[1]).unwrap();
    ends();
    assert_eq!(noted().conversation.as_deref(), Some(ids[1]));
}
