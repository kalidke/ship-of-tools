use super::*;

#[test]
fn docs_open_grows_by_a_defaulted_scope_and_old_payloads_grant_none() {
    let old = serde_json::json!({"path": "/site/index.html"});
    let request: DocsOpenReq = serde_json::from_value(old).unwrap();
    assert_eq!(serde_json::to_value(request).unwrap()["direct"], serde_json::json!({"scope": "none"}));
    for scope in [serde_json::json!({"scope": "none"}),
        serde_json::json!({"scope": "row", "workspace_id": "row-id"}), serde_json::json!({"scope": "all"})] {
        let request: DocsOpenReq = serde_json::from_value(serde_json::json!({"path": "/site/index.html", "direct": scope})).unwrap();
        let encoded = serde_json::to_value(request).unwrap();
        assert_eq!(encoded["direct"], scope);
        #[derive(serde::Deserialize)]
        struct OldDocsOpen { path: String }
        let old_reader: OldDocsOpen = serde_json::from_value(encoded).unwrap();
        assert_eq!(old_reader.path, "/site/index.html");
    }
}

#[test]
fn docs_open_grows_by_a_defaulted_shared_right_and_old_payloads_grant_none() {
    let old: DocsOpenReq = serde_json::from_value(serde_json::json!({"path": "/site/index.html", "direct": {"scope": "all"}})).unwrap();
    assert!(!old.shared);
    assert!(serde_json::to_value(&old).unwrap().get("shared").is_none(), "false is left out of the frame");
    let shared: DocsOpenReq = serde_json::from_value(serde_json::json!({"path": "/site/index.html", "shared": true})).unwrap();
    assert!(shared.shared);
    assert_eq!(shared.direct, ReplyScope::None, "the right is independent of the reply scope");
    let encoded = serde_json::to_value(&shared).unwrap();
    assert_eq!(encoded["shared"], true);
    #[derive(serde::Deserialize)]
    struct OldDocsOpen { path: String }
    assert_eq!(serde_json::from_value::<OldDocsOpen>(encoded).unwrap().path, "/site/index.html");
}

#[test]
fn docs_open_slot_defaults_and_none_is_left_out() {
    let old: DocsOpenReq = serde_json::from_value(serde_json::json!({"path": "/site/index.html"})).unwrap();
    assert_eq!(old.slot, PageSlot::None);
    assert!(serde_json::to_value(&old).unwrap().get("slot").is_none(), "none is left out of the frame");
    for (name, slot) in [("home_base", PageSlot::HomeBase), ("preview", PageSlot::Preview)] {
        let request: DocsOpenReq = serde_json::from_value(serde_json::json!({"path": "/site/index.html", "slot": name})).unwrap();
        assert_eq!(request.slot, slot);
        let encoded = serde_json::to_value(&request).unwrap();
        assert_eq!(encoded["slot"], name);
        #[derive(serde::Deserialize)]
        struct OldDocsOpen { path: String }
        assert_eq!(serde_json::from_value::<OldDocsOpen>(encoded).unwrap().path, "/site/index.html");
    }
}

/// The pages a window keeps and the word of how a file stands are left out where there are none, and read as none from a program
/// that does not know them.
#[test]
fn docs_open_names_the_pages_kept_and_its_answer_how_the_file_stands() {
    let mut request: DocsOpenReq = serde_json::from_value(serde_json::json!({"path": "/site/a.html", "slot": "preview"})).unwrap();
    assert!(request.keeps.is_empty());
    assert!(serde_json::to_value(&request).unwrap().get("keeps").is_none());
    request.keeps = vec!["n1".into()];
    assert_eq!(serde_json::to_value(&request).unwrap()["keeps"], serde_json::json!(["n1"]));
    let old: DocsOpenRes = serde_json::from_value(serde_json::json!({"url": "http://127.0.0.1:1/n/a.html"})).unwrap();
    assert_eq!(old.stands, None);
    assert!(serde_json::to_value(&old).unwrap().get("stands").is_none());
}
