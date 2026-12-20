// The two mail marks in workspace.list are separate. Only the unhooked session can be restarted.
use super::*;
use crate::rows::workspace::{Observation, SupervisorIdentity};
use std::path::PathBuf;

fn row(label: &str, agent: &str, ready: bool) -> Arc<Workspace> {
    let mut ws = Workspace::from_label(label, PathBuf::from("/tmp").join(label), false, agent.to_string(), label.into(), String::new());
    ws.runtime = "capsule".to_string();
    let ws = Arc::new(ws);
    if ready {
        let observation = Observation::Phase { phase: Phase::Ready, supervisor: SupervisorIdentity { pid: 7, created: 7 }, run: Some("01900000-0000-7000-8000-000000000001".parse().unwrap()) };
        assert!(ws.apply_phase_observation(observation));
    }
    ws
}

fn marks(rows: &[Arc<Workspace>], root: &std::path::Path, agents: Option<&serde_json::Value>, host: &str) -> Vec<Option<MailMark>> {
    listed_work(rows, Some(root), agents, host).into_iter().map(|(_, mark)| mark).collect()
}

/// Among the rows without hooks or a binding only the Ready Codex row is marked.
#[test]
fn only_a_ready_codex_session_with_neither_marker_nor_binding_is_marked() {
    let root = tempfile::tempdir().unwrap();
    let (ready, stopped, claude, hooked, bound) = (row("ready", "codex", true), row("stopped", "codex", false), row("claude", "claude", true), row("hooked", "codex", true), row("bound", "codex", true));
    let rows = [ready.clone(), stopped.clone(), claude.clone(), hooked.clone(), bound.clone()];
    for ws in &rows {
        std::fs::create_dir_all(crate::rows::spawn::state_root::state_dir_for(root.path(), &ws.workspace_id)).unwrap();
    }
    let folder = |ws: &Workspace| crate::rows::spawn::state_root::state_dir_for(root.path(), &ws.workspace_id);
    std::fs::write(folder(&hooked).join(crate::agents::selection::MARKER_NAME), "").unwrap();
    std::fs::write(folder(&bound).join(crate::agents::env::CODEX_THREAD_FILE), "aaaaaaaa-1111-4222-8333-444444444444\n").unwrap();
    assert_eq!(marks(&rows, root.path(), None, "here"), [Some(MailMark::Unbound), None, None, cfg!(windows).then_some(MailMark::Unbound), None]);
    assert!(marks(&[], root.path(), None, "here").is_empty());
}

#[test]
fn the_interrupted_conversation_must_still_be_bound_to_this_idle_ready_row() {
    let root = tempfile::tempdir().unwrap();
    let session = "aaaaaaaa-1111-4222-8333-444444444444";
    let ready = row("ready", "codex", true);
    let rows = [ready.clone(), row("stopped", "codex", false), row("claude", "claude", true)];
    let mut agents = json!({});
    for ws in &rows {
        let dir = crate::rows::spawn::state_root::state_dir_for(root.path(), &ws.workspace_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::agents::selection::MARKER_NAME), "").unwrap();
        std::fs::write(dir.join(crate::agents::env::CODEX_THREAD_FILE), format!("{session}\n")).unwrap();
        agents[ws.agent_name()] = json!({"host":"here", "codex_interrupted":session});
    }
    let here = |agents: &serde_json::Value| marks(&rows, root.path(), Some(agents), "here");
    assert_eq!(here(&agents), [Some(MailMark::Interrupted), None, None]);
    assert_eq!(marks(&rows, root.path(), Some(&agents), "elsewhere"), [None, None, None]);
    agents["ready"]["floor"] = json!("machine");
    assert_eq!(here(&agents), [None, None, None]);
    agents["ready"].as_object_mut().unwrap().remove("floor");
    let dir = crate::rows::spawn::state_root::state_dir_for(root.path(), &ready.workspace_id);
    std::fs::write(dir.join(crate::agents::env::CODEX_THREAD_FILE), "bbbbbbbb-1111-4222-8333-444444444444").unwrap();
    assert_eq!(here(&agents), [None, None, None]);
}

/// The wake's word that a session's unread mail has had no wake typed marks a Ready session with the wake's reason, with no
/// state folder and whatever its agent; a session that is not Ready is not marked, and the Codex marks are as they were.
#[test]
fn a_ready_session_the_wake_has_withheld_its_mail_from_is_marked_with_the_reason() {
    let root = tempfile::tempdir().unwrap();
    let (claude, stopped, plain) = (row("claude", "claude", true), row("stopped", "claude", false), row("plain", "claude", true));
    let rows = [claude.clone(), stopped.clone(), plain];
    claude.set_mail_withheld(Some("not in an input box"));
    stopped.set_mail_withheld(Some("not in an input box"));
    assert_eq!(marks(&rows, root.path(), None, "here"), [Some(MailMark::Withheld("not in an input box")), None, None]);
    assert_eq!(listed_work(&rows, None, None, "here").into_iter().map(|(_, m)| m).collect::<Vec<_>>(), [Some(MailMark::Withheld("not in an input box")), None, None], "no state folder is read for it");
    claude.set_mail_withheld(None);
    assert_eq!(marks(&rows, root.path(), None, "here"), [None, None, None]);
}
