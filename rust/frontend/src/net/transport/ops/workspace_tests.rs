use super::*;

// --- ADR 0042 slice L1b: the attach_direct switch. ---

#[test]
fn is_attach_direct_declines_every_other_response_shape() {
    let attach = serde_json::json!({
        "error": "this workspace's agent pane is a capsule; attach directly instead of pty.open",
        "code": "attach_direct",
        "state_dir": "/state/workspaces/ws-1",
    });
    assert!(is_attach_direct(&attach));
    // Still recognized when the daemon couldn't resolve a state root —
    // the code alone gates this now, not the (ignored) path.
    let attach_no_dir = serde_json::json!({
        "error": "this workspace's agent pane is a capsule; attach directly instead of pty.open",
        "code": "attach_direct",
        "state_dir": serde_json::Value::Null,
    });
    assert!(is_attach_direct(&attach_no_dir));
    // Any other response shape — this build's daemon never sends
    // one for `pty.open`, but the check must still decline it.
    let ok = serde_json::json!({"cols": 80, "rows": 24});
    assert!(!is_attach_direct(&ok));
    // A DIFFERENT error code must not be mistaken for attach_direct —
    // only the exact literal switches the pane to the attach path.
    let other_error = serde_json::json!({"error": "boom", "code": "bad_target"});
    assert!(!is_attach_direct(&other_error));
}

#[test]
fn pty_open_failure_reason_prefers_code_falls_back_when_absent() {
    let coded = serde_json::json!({"error": "boom", "code": "bad_target"});
    assert_eq!(pty_open_failure_reason(&coded), "bad_target");
    let uncoded = serde_json::json!({"cols": 80, "rows": 24});
    assert_eq!(pty_open_failure_reason(&uncoded), "unsupported daemon reply");
}

/// The listing's one parse site copies each row's last activity beside its work-state stamp: the newer daemon's as it
/// sent it, an older daemon's (which sends none) empty.
#[test]
fn a_listing_carries_each_rows_last_activity() {
    let entry = |slug: &str| {
        serde_json::json!({
            "workspace_id": format!("ws-{slug}-1"),
            "slug": slug,
            "label": slug,
            "project_root": format!("/projects/{slug}"),
            "session_name": format!("sot-be-{slug}"),
            "kernel_running": false,
            "is_default": false,
            "agent_status_at": "2026-09-08T09:00:00Z",
        })
    };
    let mut told = entry("told");
    told["codex_terminal_only"] = serde_json::json!(true);
    told["active_at"] = serde_json::json!("2026-09-08T09:05:00Z");
    told["mail_waits_for_prompt"] = serde_json::json!(true);
    let payload = serde_json::json!({ "workspaces": [told, entry("older-daemon")] });
    let seen = std::cell::RefCell::new(Vec::new());
    on_workspace_list(Frame::res(1, op::WORKSPACE_LIST, payload), &|evt| {
        if let IncomingEvt::Workspaces { workspaces } = evt {
            assert!(workspaces[0].codex_terminal_only);
            assert!(!workspaces[1].codex_terminal_only);
            for w in workspaces {
                assert_eq!(w.mail_waits_for_prompt, w.slug == "told");
                seen.borrow_mut().push((w.slug, w.active_at, w.agent_status_at));
            }
        }
    });
    assert_eq!(
        seen.into_inner(),
        [
            ("told".to_string(), "2026-09-08T09:05:00Z".to_string(), "2026-09-08T09:00:00Z".to_string()),
            ("older-daemon".to_string(), String::new(), "2026-09-08T09:00:00Z".to_string()),
        ]
    );
}

/// The window reads only a daemon's own link state from its `version.query` answer: a down link is told, and an answer
/// that says nothing, an older daemon's, or one that does not parse is told as nothing, so a mark is cleared and never
/// invented.
#[test]
fn a_version_answer_tells_the_down_link_or_nothing() {
    let told = |payload: serde_json::Value| {
        let said = std::cell::RefCell::new(Vec::new());
        on_version_query(Frame::res(7, op::VERSION_QUERY, payload), &|evt| said.borrow_mut().push(evt));
        said.into_inner()
    };
    let daemon = |extra: serde_json::Value| {
        let mut d = serde_json::json!({"app_version": "0.7.7", "protocol": 4, "host": "h"});
        if !extra.is_null() {
            d["hub_link"] = extra;
        }
        serde_json::json!({"daemon": d, "clients": []})
    };
    let down = told(daemon(serde_json::json!({"down": {"since": 5, "tries": 3}})));
    assert!(matches!(&down[..], [IncomingEvt::HubLink { down: Some(d) }] if (d.since, d.tries) == (5, 3)), "{down:?}");
    // The hub's list of other computers is not this computer's own state.
    let hub = told(daemon(serde_json::json!({"unlinked": [{"host": "far", "since": 5}]})));
    assert!(matches!(&hub[..], [IncomingEvt::HubLink { down: None }]), "{hub:?}");
    for nothing in [daemon(serde_json::Value::Null), serde_json::json!({"error": "no"}), serde_json::json!(7)] {
        let said = told(nothing);
        assert!(matches!(&said[..], [IncomingEvt::HubLink { down: None }]), "{said:?}");
    }
}

/// The listing's one parse site copies each row's project and widgets: a daemon's as it listed them, an older daemon's
/// (which lists none) as none.
#[test]
fn a_listing_carries_each_rows_project_and_widgets() {
    let entry = |slug: &str| {
        serde_json::json!({
            "workspace_id": format!("ws-{slug}-1"), "slug": slug, "label": slug, "project_root": format!("/projects/{slug}"),
            "session_name": format!("sot-be-{slug}"), "kernel_running": false, "is_default": false,
        })
    };
    let mut told = entry("told");
    told["project"] = serde_json::json!({"workspace": "ws-1", "node": "Atlas"});
    told["widgets"] = serde_json::json!([{"form": "progress", "label": "epoch", "at": 5, "value": 3, "of": 10}]);
    let payload = serde_json::json!({ "workspaces": [told, entry("older-daemon")] });
    let seen = std::cell::RefCell::new(Vec::new());
    on_workspace_list(Frame::res(1, op::WORKSPACE_LIST, payload), &|evt| {
        if let IncomingEvt::Workspaces { workspaces } = evt {
            seen.borrow_mut().extend(workspaces.into_iter().map(|w| (w.slug, w.project, w.widgets)));
        }
    });
    let seen = seen.into_inner();
    assert_eq!(seen[0].1, Some(sot_protocol::ProjectRef { workspace: "ws-1".into(), node: "Atlas".into() }));
    assert!(matches!(seen[0].2[..], [sot_protocol::Widget { at: 5, .. }]));
    assert_eq!((seen[1].1.clone(), seen[1].2.len()), (None, 0));
}

/// A list's ended chats are one event just before its sessions, an empty one from a daemon that lists none; a chat that does
/// not read is left out and its neighbors are read.
#[test]
fn a_lists_ended_chats_come_before_its_sessions_and_a_bad_one_is_skipped() {
    let told = |payload: serde_json::Value| {
        let seen = std::cell::RefCell::new(Vec::new());
        on_workspace_list(Frame::res(1, op::WORKSPACE_LIST, payload), &|evt| {
            seen.borrow_mut().push(match evt {
                IncomingEvt::EndedChats { chats } => format!("ended {}", chats.iter().map(|c| c.chat.as_str()).collect::<Vec<_>>().join(" ")),
                IncomingEvt::Workspaces { workspaces } => format!("sessions {}", workspaces.len()),
                other => panic!("unexpected {other:?}"),
            });
        });
        seen.into_inner()
    };
    let chat = |name: &str| serde_json::json!({"chat": name, "project_root": format!("/home/u/sot-projects/{name}"), "agent": "claude",
        "project": {"workspace": "ws-1", "node": "Atlas"}, "used_at": "2026-12-21T21:05:00Z"});
    let mut bad = chat("atlas-1a2b3c4d-2");
    bad["project"] = serde_json::json!("Atlas");
    let list = serde_json::json!({"workspaces": [], "ended_chats": [chat("atlas-1a2b3c4d-3"), bad, chat("atlas-1a2b3c4d")]});
    assert_eq!(told(list), ["ended atlas-1a2b3c4d-3 atlas-1a2b3c4d", "sessions 0"]);
    assert_eq!(told(serde_json::json!({"workspaces": []})), ["ended ", "sessions 0"], "an older daemon's list");
}

/// A reopening's answer says whether the conversation came back, an end's that the chat stays, and a delete's where the folder
/// went, or the daemon's words, an older daemon's unknown op among them.
#[test]
fn a_chats_reopening_end_and_delete_are_told_as_the_daemon_says() {
    let one = |answer: &dyn Fn(&dyn Fn(IncomingEvt))| {
        let seen = std::cell::RefCell::new(Vec::new());
        answer(&|evt| seen.borrow_mut().push(evt));
        assert_eq!(seen.borrow().len(), 1);
        seen.into_inner().remove(0)
    };
    let mut row = serde_json::json!({"workspace_id": "w", "slug": "s", "label": "s", "project_root": "/p", "session_name": "n",
        "tmux_killed": false, "toml_removed": true, "chat_kept": true, "reopened": {"resumed": false, "why": "it runs no agent"}});
    let created = |row: &serde_json::Value| one(&|emit| on_workspace_create(Frame::res(1, op::WORKSPACE_CREATE, row.clone()), &emit));
    let IncomingEvt::WorkspaceCreated { result: Ok(info) } = created(&row) else { panic!("created") };
    assert_eq!(info.reopened, Some(sot_protocol::Reopened { resumed: false, why: "it runs no agent".into() }));
    let IncomingEvt::WorkspaceDestroyed { result: Ok(info) } = one(&|emit| on_workspace_destroy(Frame::res(1, op::WORKSPACE_DESTROY, row.clone()), &emit)) else { panic!("destroyed") };
    assert!(info.chat_kept);
    row.as_object_mut().unwrap().remove("reopened");
    let IncomingEvt::WorkspaceCreated { result: Ok(info) } = created(&row) else { panic!("created") };
    assert_eq!(info.reopened, None);

    let deleted = |payload: serde_json::Value| match one(&|emit| on_delete_chat(Frame::res(1, op::WORKSPACE_DELETE_CHAT, payload.clone()), &emit, "atlas-1a2b3c4d".into())) {
        IncomingEvt::ChatDeleted { chat, result } if chat == "atlas-1a2b3c4d" => result,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(deleted(serde_json::json!({"chat": "atlas-1a2b3c4d"})), Ok(None));
    assert_eq!(deleted(serde_json::json!({"chat": "atlas-1a2b3c4d", "trash_path": "/t"})), Ok(Some("/t".into())));
    assert_eq!(deleted(serde_json::json!({"error": "a session runs in it", "code": "chat_running"})), Err("a session runs in it".into()));
    assert_eq!(deleted(serde_json::json!({"error": "unknown op: workspace.delete_chat"})), Err("unknown op: workspace.delete_chat".into()));
    assert!(deleted(serde_json::json!({})).unwrap_err().contains("parse"));
}
