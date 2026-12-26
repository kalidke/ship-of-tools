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
/// no record and leaves the save good, a row with no record gets one at a start, and a create whose start fails takes the folder
/// it made with it. A record that was not there before goes with its folders, also where its file was never written.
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
    assert!(!home.dir.path().join("sot-projects/crane-abcdefgh").exists(), "the folder it made was left");
    let cut_short = row(&home, "cut-01234567", true);
    std::fs::create_dir_all(cut_short.project_root.join(".sot/chat")).unwrap();
    put_back(&cut_short, None);
    assert!(entries(&cut_short.project_root).is_empty(), "the record's folders were left: {:?}", entries(&cut_short.project_root));
    std::fs::remove_file(outside.join("chat/record.toml")).unwrap();
    put_back(&linked, None);
    assert!(outside.join("chat").is_dir(), "a folder was removed through a link");
}

/// The state folder of `ws`'s session, made.
#[cfg(unix)]
fn state_of(ws: &Workspace) -> PathBuf {
    let state = crate::rows::spawn::state_root::state_dir_for(&sot_platform::host::state_dir::sot_state_dir().unwrap(), &ws.workspace_id);
    std::fs::create_dir_all(&state).unwrap();
    state
}

/// The file in `state` that names the conversation `id`, last written at the Unix second `at`.
#[cfg(unix)]
fn name_conversation(state: &Path, id: &str, at: u64) {
    let file = state.join("claude-session");
    std::fs::write(&file, format!("{id}\n")).unwrap();
    std::fs::File::options().write(true).open(file).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(at)).unwrap();
}

/// After the computer's restart every chat's agent starts in a new conversation, whose leg removes the file that names the old
/// one: the daemon's start has noted it by then, so an end with nothing typed keeps it, and the start counts as no use of the
/// chat. A row whose session still runs through a daemon's restart keeps its file, and a start with nothing new to note writes
/// nothing.
#[cfg(unix)]
#[test]
fn a_start_notes_the_conversation_a_restarted_computers_agents_would_lose() {
    let home = home();
    let id = "0f8fad5b-d9cb-469f-a165-70867728950e";
    let mut chats: Vec<(Workspace, PathBuf)> = Vec::new();
    for name in ["atlas-01234567", "atlas-01234567-2"] {
        let mut ws = row(&home, name, true);
        ws.created = 1_700_000_000;
        super::super::save(&ws).unwrap();
        let state = state_of(&ws);
        name_conversation(&state, id, 1_750_000_000);
        chats.push((ws, state));
    }
    let start = || {
        let reg = Workspaces::new();
        super::super::scan_disk(&reg, false).unwrap();
        reg
    };
    let said = |ws: &Workspace| read(&ws.project_root).map(|r| (r.conversation, r.used_at)).unwrap();
    let last_prompt = (Some(id.to_string()), "2025-06-15T15:06:40Z".to_string());

    let reg = start();
    for (ws, state) in &chats {
        assert_eq!(said(ws), last_prompt, "noted at the start");
        assert!(state.join("claude-session").is_file(), "the start took the file a running agent is resumed by");
    }
    // What a new conversation's leg does first, and the end with nothing typed.
    let (restarted, state) = &chats[0];
    std::fs::remove_file(state.join("claude-session")).unwrap();
    assert!(crate::rows::run::end::remove_row_files(&reg.resolve(Some(&restarted.workspace_id)).expect("the row")));
    assert_eq!(said(restarted), last_prompt, "the end after the restart");

    // The other still runs, and goes on to another conversation.
    let (running, state) = &chats[1];
    let record = running.project_root.join(FILE);
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_760_000_000);
    std::fs::File::options().write(true).open(&record).unwrap().set_modified(old).unwrap();
    start();
    assert_eq!(std::fs::metadata(&record).unwrap().modified().unwrap(), old, "a start with nothing new wrote the record");
    let next = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
    name_conversation(state, next, 1_770_000_000);
    start();
    assert_eq!(said(running), (Some(next.to_string()), "2026-02-02T02:40:00Z".to_string()));
}

/// A session's end notes the conversation its hooks last named and when the chat was last used; a save after it and an end
/// that names none keep what was noted, and a later conversation replaces it.
#[cfg(unix)]
#[test]
fn a_sessions_end_notes_its_conversation_in_the_record() {
    let home = home();
    let ws = row(&home, "atlas-01234567", true);
    super::super::save(&ws).unwrap();
    let state = state_of(&ws);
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
    assert_eq!(noted().used_at, "2096-10-02T07:06:40Z", "and when it was last used never goes back");

    std::fs::write(state.join("claude-session"), ids[1]).unwrap();
    ends();
    assert_eq!(noted().conversation.as_deref(), Some(ids[1]));
}
