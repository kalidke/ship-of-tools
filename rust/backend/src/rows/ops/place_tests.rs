use super::*;
use crate::rows::Workspace;
use sot_protocol::ProjectRef;

fn mk_ws(label: &str) -> Workspace {
    Workspace::from_label(label, std::path::PathBuf::from("/p"), false, "none".into(), String::new(), String::new())
}

fn project(node: &str) -> ProjectRef {
    ProjectRef { workspace: "ws-1".into(), node: node.into() }
}

async fn place(
    workspaces: &Workspaces,
    tx: &broadcast::Sender<WorkspaceChanged>,
    payload: serde_json::Value,
) -> serde_json::Value {
    let out = handle_workspace_place(1, payload, workspaces, tx).await.expect("the handler does not error");
    assert_eq!(out.len(), 1);
    out[0].0.payload.clone()
}

/// A place sets the project in the registry and in the row's toml, a second replaces it, an absent project clears it
/// (the toml loses both keys and gains no duplicate of them), and each publishes `workspace.changed`.
#[tokio::test]
async fn place_sets_replaces_and_clears_the_project_in_memory_and_in_the_toml() {
    let _pin = crate::paths::EnvPinned::fresh();
    let workspaces = Workspaces::new();
    let id = workspaces.insert(mk_ws("placeme")).workspace_id.clone();
    let (tx, mut rx) = broadcast::channel(8);
    let toml = || std::fs::read_to_string(crate::rows::store::toml_path_for("placeme")).unwrap_or_default();

    let res = place(&workspaces, &tx, serde_json::json!({"workspace_id": id, "project": {"workspace": "ws-1", "node": "Atlas"}})).await;
    assert_eq!(res["project"], serde_json::json!({"workspace": "ws-1", "node": "Atlas"}), "{res}");
    assert_eq!(workspaces.resolve(Some(&id)).unwrap().project(), Some(project("Atlas")));
    assert!(toml().contains("project_node") && toml().contains("Atlas"), "{}", toml());
    assert_eq!(rx.try_recv().expect("workspace.changed").workspace_id, id);

    place(&workspaces, &tx, serde_json::json!({"workspace_id": id, "project": {"workspace": "ws-1", "node": "Borealis"}})).await;
    assert_eq!(workspaces.resolve(Some(&id)).unwrap().project(), Some(project("Borealis")));
    assert_eq!(toml().matches("project_node").count(), 1, "a save appended a second copy of a key:\n{}", toml());

    for clear in [serde_json::json!({"workspace_id": id, "project": null}), serde_json::json!({"workspace_id": id})] {
        place(&workspaces, &tx, serde_json::json!({"workspace_id": id, "project": {"workspace": "ws-1", "node": "Atlas"}})).await;
        let res = place(&workspaces, &tx, clear).await;
        assert!(res.get("project").is_none() && res.get("error").is_none(), "{res}");
        assert_eq!(workspaces.resolve(Some(&id)).unwrap().project(), None);
        assert!(!toml().contains("project_node") && !toml().contains("project_workspace"), "{}", toml());
    }
}

/// Ids past 128 characters or empty are refused with `bad_project`, an unknown row with `unknown_workspace`, and
/// neither changes the row nor publishes anything.
#[tokio::test]
async fn place_refuses_a_bad_project_and_an_unknown_row_in_words() {
    let _pin = crate::paths::EnvPinned::fresh();
    let workspaces = Workspaces::new();
    let id = workspaces.insert(mk_ws("refuseme")).workspace_id.clone();
    let (tx, mut rx) = broadcast::channel(8);
    let ok = serde_json::json!({"workspace": "ws-1", "node": "x".repeat(128)});
    assert!(place(&workspaces, &tx, serde_json::json!({"workspace_id": id, "project": ok})).await.get("error").is_none(), "128 characters pass");
    rx.try_recv().expect("the accepted place was published");

    for bad in [
        serde_json::json!({"workspace": "ws-1", "node": "x".repeat(129)}),
        serde_json::json!({"workspace": "w".repeat(129), "node": "n"}),
        serde_json::json!({"workspace": "", "node": "n"}),
        serde_json::json!({"workspace": "ws-1", "node": ""}),
    ] {
        let res = place(&workspaces, &tx, serde_json::json!({"workspace_id": id, "project": bad})).await;
        assert_eq!(res["code"], "bad_project", "{res}");
        assert!(res["error"].as_str().unwrap().contains("project"), "{res}");
    }
    let res = place(&workspaces, &tx, serde_json::json!({"workspace_id": "ws-nope", "project": {"workspace": "a", "node": "b"}})).await;
    assert_eq!(res["code"], "unknown_workspace", "{res}");
    assert_eq!(workspaces.resolve(Some(&id)).unwrap().project().unwrap().node.len(), 128, "a refusal changed the row");
    assert!(rx.try_recv().is_err(), "a refusal published workspace.changed");
}

/// A place whose save fails puts the project the row had back, one or none, and says so: memory never holds a project the disk
/// does not. The save fails because a folder stands where the row's toml goes.
#[tokio::test]
async fn a_place_whose_save_fails_leaves_the_project_as_it_was() {
    let _pin = crate::paths::EnvPinned::fresh();
    let workspaces = Workspaces::new();
    let id = workspaces.insert(mk_ws("unsaved")).workspace_id.clone();
    std::fs::create_dir_all(crate::rows::store::toml_path_for("unsaved").join("in-the-way")).unwrap();
    let (tx, mut rx) = broadcast::channel(8);
    for before in [None, Some(project("Atlas"))] {
        workspaces.set_project_on(&workspaces.resolve(Some(&id)).unwrap(), before.clone()).expect("registered");
        for to in [serde_json::json!({"workspace": "ws-1", "node": "Borealis"}), serde_json::Value::Null] {
            let res = place(&workspaces, &tx, serde_json::json!({"workspace_id": id, "project": to})).await;
            assert_eq!(res["code"], "persist_failed", "{before:?} to {to}: {res}");
            assert_eq!(workspaces.resolve(Some(&id)).unwrap().project(), before, "to {to}: the row kept a project its toml does not hold");
        }
    }
    assert!(rx.try_recv().is_err(), "a place that was not kept published workspace.changed");
}

/// A project's chat stays in its project: another project, no project and its own are refused in words, whichever window asks,
/// so the project keeps its one chat and no other gets a second.
#[tokio::test]
async fn place_refuses_a_projects_chat_and_it_stays_its_projects_chat() {
    let _pin = crate::paths::EnvPinned::fresh();
    let workspaces = Workspaces::new();
    let mut chat = mk_ws("chat");
    chat.project = std::sync::Mutex::new(Some(project("Atlas")));
    chat.project_chat = true;
    let id = workspaces.insert(chat).workspace_id.clone();
    crate::rows::store::save(&workspaces.resolve(Some(&id)).unwrap()).expect("seed save");
    let toml = || std::fs::read_to_string(crate::rows::store::toml_path_for("chat")).unwrap();
    let (before, (tx, mut rx)) = (toml(), broadcast::channel(8));
    for to in [serde_json::json!({"workspace": "ws-1", "node": "Borealis"}), serde_json::Value::Null, serde_json::json!({"workspace": "ws-1", "node": "Atlas"})] {
        let res = place(&workspaces, &tx, serde_json::json!({"workspace_id": id, "project": to})).await;
        assert_eq!(res["code"], "chat_stays", "to {to}: {res}");
        assert_eq!(res["error"], "a project's chat stays in its project");
    }
    let chat = crate::rows::ops::project_chat::existing_chat(&workspaces, &project("Atlas")).expect("Atlas still has its chat");
    assert_eq!((chat.workspace_id.as_str(), toml()), (id.as_str(), before));
    assert!(rx.try_recv().is_err(), "a refusal published workspace.changed");
}

/// A place that waits on the row's guard while a destroy removes the row answers `unknown_workspace` and writes no toml.
#[tokio::test]
async fn place_after_a_destroy_that_held_the_guard_does_not_bring_the_row_back() {
    let _pin = crate::paths::EnvPinned::fresh();
    let workspaces = std::sync::Arc::new(Workspaces::new());
    let id = workspaces.insert(mk_ws("gone")).workspace_id.clone();
    crate::rows::store::save(&workspaces.resolve(Some(&id)).unwrap()).expect("seed save");
    let guard = workspaces.capsule_guard(&id).expect("registered");
    let held = guard.lock().await;
    let (tx, _rx) = broadcast::channel(8);
    let task = tokio::spawn({
        let (workspaces, id, tx) = (workspaces.clone(), id.clone(), tx.clone());
        async move { place(&workspaces, &tx, serde_json::json!({"workspace_id": id, "project": {"workspace": "a", "node": "b"}})).await }
    });
    assert!(tokio::time::timeout(std::time::Duration::from_millis(200), async { while !task.is_finished() { tokio::task::yield_now().await } }).await.is_err(), "the place did not wait for the guard");
    let _ = std::fs::remove_file(crate::rows::store::toml_path_for("gone"));
    workspaces.remove_by_id(&id);
    drop(held);
    let res = task.await.unwrap();
    assert_eq!(res["code"], "unknown_workspace", "{res}");
    assert!(!crate::rows::store::toml_path_for("gone").exists(), "the place wrote the destroyed row's toml again");
}
