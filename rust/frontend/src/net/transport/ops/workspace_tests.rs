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

/// The listing's one parse site copies each row's project and widget: a daemon's as it listed them, an older daemon's
/// (which lists none) as none.
#[test]
fn a_listing_carries_each_rows_project_and_widget() {
    let entry = |slug: &str| {
        serde_json::json!({
            "workspace_id": format!("ws-{slug}-1"), "slug": slug, "label": slug, "project_root": format!("/projects/{slug}"),
            "session_name": format!("sot-be-{slug}"), "kernel_running": false, "is_default": false,
        })
    };
    let mut told = entry("told");
    told["project"] = serde_json::json!({"workspace": "ws-1", "node": "Atlas"});
    told["widget"] = serde_json::json!({"form": "progress", "label": "epoch", "at": 5, "value": 3, "of": 10});
    let payload = serde_json::json!({ "workspaces": [told, entry("older-daemon")] });
    let seen = std::cell::RefCell::new(Vec::new());
    on_workspace_list(Frame::res(1, op::WORKSPACE_LIST, payload), &|evt| {
        if let IncomingEvt::Workspaces { workspaces } = evt {
            seen.borrow_mut().extend(workspaces.into_iter().map(|w| (w.slug, w.project, w.widget)));
        }
    });
    let seen = seen.into_inner();
    assert_eq!(seen[0].1, Some(sot_protocol::ProjectRef { workspace: "ws-1".into(), node: "Atlas".into() }));
    assert!(matches!(seen[0].2, Some(sot_protocol::Widget { at: 5, .. })));
    assert_eq!((seen[1].1.clone(), seen[1].2.clone()), (None, None));
}
