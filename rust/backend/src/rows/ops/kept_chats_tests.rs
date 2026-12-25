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
