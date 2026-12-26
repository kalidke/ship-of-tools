// Wire tests for the session ops: hello, version.query, fe.presence and fe.command.

use super::*;

#[cfg(test)]
mod hello_version_tests {
    use super::{HelloReq, HelloRes};

    #[test]
    fn legacy_hello_req_defaults_to_preversioning() {
        // A pre-versioning frontend sends a HelloReq without the ADR 0030
        // `protocol` / `app_version` fields. `#[serde(default)]` must fill them
        // with the "pre-versioning peer" sentinels (0 / "") so the backend gate
        // can recognize the peer as legacy rather than failing the parse.
        let json = r#"{"client_id":"c1","last_seen_revision":7}"#;
        let req: HelloReq = serde_json::from_str(json).expect("legacy HelloReq deserializes");
        assert_eq!(req.client_id, "c1");
        assert_eq!(req.last_seen_revision, 7);
        assert_eq!(req.protocol, 0, "missing protocol → 0 (pre-versioning)");
        assert_eq!(req.app_version, "", "missing app_version → empty");
    }

    #[test]
    fn legacy_hello_res_defaults_to_preversioning() {
        // Symmetric guard for the response: a pre-versioning backend's HelloRes
        // lacks the two fields; the newer frontend must still deserialize it,
        // seeing protocol == 0 (which it warns about but tolerates).
        let json = r#"{"session_id":"s1","revision":3,"snapshot_pending":false}"#;
        let res: HelloRes = serde_json::from_str(json).expect("legacy HelloRes deserializes");
        assert_eq!(res.session_id, "s1");
        assert_eq!(res.protocol, 0, "missing protocol → 0 (legacy backend)");
        assert_eq!(res.app_version, "");
        // ADR 0035: a backend that predates the proxy omits the field — the
        // FE must read `false` (never arm proxy listeners), not fail.
        assert!(!res.proxy, "missing proxy → false (no proxy capability)");
    }

    /// A hello reply names the window's REPL runs still running (`repl_running`), and the field is additive both
    /// ways: a daemon that predates it is read as naming none, a reply naming none leaves it out, and a reply naming
    /// runs parses where the field is unknown (an older window's `HelloRes`, as this test's second parse is at a
    /// commit that predates the field) and carries the runs where it is known.
    #[test]
    fn a_hello_reply_names_the_windows_runs_still_running_and_stays_additive() {
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert_eq!(serde_json::to_value(&res).unwrap().get("repl_running"), None, "naming none, it is not written");
        let named = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"repl_running":[1,3]}"#;
        let res: HelloRes = serde_json::from_str(named).expect("a reply naming runs parses");
        assert_eq!(serde_json::to_value(&res).unwrap()["repl_running"], serde_json::json!([1, 3]), "the runs it names");
    }

    /// A hello reply carries what a run a REPL's host carried over a restart printed since the attach (`repl_text`),
    /// additive both ways: the last release's whole reply reads as carrying none, none is not written, and a reply that
    /// carries text keeps it; a record's row is too: a record without it reads as none and none is not written.
    #[test]
    fn repl_text_is_additive() {
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"host":"h","project_root":"/p","clients_connected":1,"protocol":4,"app_version":"0.7.6","proxy":true,"repl_running":[2],"takes_drawing":true,"draws_pages":true,"posts_plain_text":true,"posts_as_person":true,"serves_page_words":true}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert_eq!(serde_json::to_value(&res).unwrap().get("repl_text"), None, "carrying none, it is not written");
        let text = serde_json::json!([{ "eval_id": 2, "text": "printed while the daemon was away\n" }]);
        let mut carries: serde_json::Value = serde_json::from_str(old).unwrap();
        carries["repl_text"] = text.clone();
        let res: HelloRes = serde_json::from_value(carries).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["repl_text"], text, "the text it carries");
        assert_eq!(res.repl_text[0].workspace_id, None, "a record without its row");
        let row = serde_json::json!({ "eval_id": 2, "text": "", "workspace_id": "row-a" });
        let record: super::ReplText = serde_json::from_value(row.clone()).expect("a record with its row");
        assert_eq!(serde_json::to_value(&record).unwrap(), row, "the row it carries");
    }

    /// A hello reply says whether the daemon reads a drawing (`takes_drawing`), additive both ways: an older daemon's
    /// reply reads as false, and false is not written.
    #[test]
    fn a_hello_reply_says_whether_the_daemon_takes_a_drawing_and_stays_additive() {
        // The last release's whole reply (a v0.7.0 daemon's), as it writes one.
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"host":"h","project_root":"/p","clients_connected":1,"protocol":4,"app_version":"0.7.0","proxy":true,"repl_running":[2]}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert!(!res.takes_drawing, "an older daemon reads as not taking one");
        assert_eq!(serde_json::to_value(&res).unwrap().get("takes_drawing"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"takes_drawing":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["takes_drawing"], serde_json::json!(true));
    }

    /// A hello reply says whether the daemon draws a drawing over a page (`draws_pages`), additive both ways: the last
    /// release's reply, which reads drawings, reads as drawing no pages, and false is not written.
    #[test]
    fn a_hello_reply_says_whether_the_daemon_draws_pages_and_stays_additive() {
        // The last release's whole reply (a v0.7.3 daemon's), as it writes one.
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"host":"h","project_root":"/p","clients_connected":1,"protocol":4,"app_version":"0.7.3","proxy":true,"repl_running":[2],"takes_drawing":true,"posts_plain_text":true,"posts_as_person":true}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert!(res.takes_drawing && !res.draws_pages, "an older daemon reads drawings and draws no pages");
        assert_eq!(serde_json::to_value(&res).unwrap().get("draws_pages"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"draws_pages":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["draws_pages"], serde_json::json!(true));
    }

    /// A hello reply says whether the daemon's chat door escapes a post's text (`posts_plain_text`), additive both
    /// ways: the last release's reply reads as false, and false is not written.
    #[test]
    fn a_hello_reply_says_whether_the_daemon_posts_plain_text_and_stays_additive() {
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"host":"h","project_root":"/p","clients_connected":1,"protocol":4,"app_version":"0.7.0","proxy":true,"repl_running":[2]}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert!(!res.posts_plain_text, "an older daemon reads as not escaping");
        assert_eq!(serde_json::to_value(&res).unwrap().get("posts_plain_text"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"posts_plain_text":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["posts_plain_text"], serde_json::json!(true));
    }

    /// A hello reply says whether the daemon posts a person's chat post under the person's own token (`posts_as_person`),
    /// additive both ways, so a window can say which a post will be.
    #[test]
    fn a_hello_reply_says_whether_the_daemon_posts_as_the_person_and_stays_additive() {
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"posts_plain_text":true}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert!(!res.posts_as_person, "an older daemon reads as posting as the app");
        assert_eq!(serde_json::to_value(&res).unwrap().get("posts_as_person"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"posts_as_person":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["posts_as_person"], serde_json::json!(true));
    }

    /// A hello reply says whether the daemon answers a words request with a page's words (`serves_page_words`), additive
    /// both ways: the last release's whole reply, which a window must send no words request to, reads as false, and
    /// false is not written.
    #[test]
    fn a_hello_says_it_serves_page_words_and_stays_additive() {
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"host":"h","project_root":"/p","clients_connected":1,"protocol":4,"app_version":"0.7.3","proxy":true,"repl_running":[2],"takes_drawing":true,"posts_plain_text":true,"posts_as_person":true}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert!(!res.serves_page_words, "an older daemon reads as not serving them");
        assert_eq!(serde_json::to_value(&res).unwrap().get("serves_page_words"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"serves_page_words":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["serves_page_words"], serde_json::json!(true));
    }

    /// A hello reply says whether the daemon reads a PDF page's selected words in `selection.set` (`takes_page_words`),
    /// additive both ways: the last release's whole reply, which serves a page's words and would read a words selection
    /// as a clear, reads as false, and false is not written.
    #[test]
    fn a_hello_says_it_takes_page_words_and_stays_additive() {
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"host":"h","project_root":"/p","clients_connected":1,"protocol":4,"app_version":"0.7.6","proxy":true,"repl_running":[2],"takes_drawing":true,"draws_pages":true,"posts_plain_text":true,"posts_as_person":true,"serves_page_words":true}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert!(res.serves_page_words && !res.takes_page_words, "an older daemon serves words and takes no selection of them");
        assert_eq!(serde_json::to_value(&res).unwrap().get("takes_page_words"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"takes_page_words":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["takes_page_words"], serde_json::json!(true));
    }

    /// A hello reply says whether the daemon reads `fe.shown` reports (`takes_shown`), additive both ways: the last
    /// release's whole reply reads as false, and false is not written.
    #[test]
    fn a_hello_reply_without_takes_shown_reads_false() {
        let old = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"host":"h","project_root":"/p","clients_connected":1,"protocol":4,"app_version":"0.7.6","proxy":true,"repl_running":[2],"takes_drawing":true,"draws_pages":true,"posts_plain_text":true,"posts_as_person":true,"serves_page_words":true,"takes_page_words":true}"#;
        let res: HelloRes = serde_json::from_str(old).expect("a reply without the field");
        assert!(!res.takes_shown, "an older daemon reads as taking no report of what the window shows");
        assert_eq!(serde_json::to_value(&res).unwrap().get("takes_shown"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"takes_shown":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["takes_shown"], serde_json::json!(true));
    }

    /// A hello reply says whether the daemon keeps a window's page place (`keeps_page_slots`), a word of its own: a reply
    /// with `takes_shown` and no `keeps_page_slots` (the candidate before the places) reads as keeping none.
    #[test]
    fn a_hello_reply_without_keeps_page_slots_reads_false() {
        let before = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"takes_shown":true}"#;
        let res: HelloRes = serde_json::from_str(before).expect("a reply without the field");
        assert!(res.takes_shown && !res.keeps_page_slots);
        assert_eq!(serde_json::to_value(&res).unwrap().get("keeps_page_slots"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"takes_shown":true,"keeps_page_slots":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["keeps_page_slots"], serde_json::json!(true));
    }

    /// A hello reply says whether the daemon keeps a session's project (`keeps_projects`), a word of its own: a reply
    /// from before the project reads as keeping none, and false is not written.
    #[test]
    fn a_hello_reply_without_keeps_projects_reads_false() {
        let before = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"keeps_page_slots":true}"#;
        let res: HelloRes = serde_json::from_str(before).expect("a reply without the field");
        assert!(res.keeps_page_slots && !res.keeps_projects);
        assert_eq!(serde_json::to_value(&res).unwrap().get("keeps_projects"), None, "false is not written");
        let says = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"keeps_projects":true}"#;
        let res: HelloRes = serde_json::from_str(says).expect("a reply with the field");
        assert_eq!(serde_json::to_value(&res).unwrap()["keeps_projects"], serde_json::json!(true));
    }

    #[test]
    fn proxy_connect_req_round_trips_and_token_is_optional() {
        // ADR 0035 handshake shapes. `token` absent on the wire must parse
        // (Unix-socket transport never sends one).
        let req: super::ProxyConnectReq =
            serde_json::from_str(r#"{"port":1241}"#).expect("tokenless req parses");
        assert_eq!(req.port, 1241);
        assert!(req.token.is_none());
        let back: super::ProxyConnectReq = serde_json::from_str(
            &serde_json::to_string(&super::ProxyConnectReq {
                port: 1236,
                token: Some("t".into()),
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(back.port, 1236);
        assert_eq!(back.token.as_deref(), Some("t"));
    }

    #[test]
    fn lane_connect_req_round_trips_and_optionals_are_optional() {
        // ADR 0045 §2 handshake shapes (protocol 4: `{target, token}`). `token` absent on the wire must parse (a
        // tokenless Unix-socket transport never sends one).
        let req: super::LaneConnectReq = serde_json::from_str(r#"{"target":"ws-a"}"#).expect("minimal req parses");
        assert_eq!(req.target, "ws-a");
        assert!(req.token.is_none());
        let back: super::LaneConnectReq = serde_json::from_str(
            &serde_json::to_string(&super::LaneConnectReq { target: "ws-b".into(), token: Some("t".into()) }).unwrap(),
        )
        .unwrap();
        assert_eq!(back.target, "ws-b");
        assert_eq!(back.token.as_deref(), Some("t"));
    }

    #[test]
    fn lane_connect_res_round_trips() {
        let res = super::LaneConnectRes { ok: true, pid: 4242, created: 99 };
        let back: super::LaneConnectRes =
            serde_json::from_str(&serde_json::to_string(&res).unwrap()).unwrap();
        assert!(back.ok);
        assert_eq!(back.pid, 4242);
        assert_eq!(back.created, 99);
    }

    #[test]
    fn versioned_hello_req_round_trips() {
        let req = HelloReq {
            client_id: "c2".into(),
            session_id: None,
            last_seen_revision: 0,
            token: None,
            protocol: 2,
            app_version: "0.2.0-dev+abc".into(),
            host: None,
            role: String::new(),
            instance: None,
            name: None,
            os_user: None,
            reads_terminal_color: false,
            reads_chat_counts: false,
        };
        let json = serde_json::to_string(&req).unwrap();
        let back: HelloReq = serde_json::from_str(&json).unwrap();
        assert_eq!(back.protocol, 2);
        assert_eq!(back.app_version, "0.2.0-dev+abc");
    }

    #[test]
    fn a_hello_request_says_it_reads_chat_counts_and_stays_additive() {
        // The last release's request has no such field: it reads false, and a request that is false leaves it out, so
        // an older daemon is sent the shape it knows.
        let old: HelloReq = serde_json::from_str(r#"{"client_id":"c","protocol":4,"role":"fe"}"#).unwrap();
        assert!(!old.reads_chat_counts);
        assert!(!serde_json::to_string(&old).unwrap().contains("reads_chat_counts"));
        let says = HelloReq { reads_chat_counts: true, ..old };
        let json = serde_json::to_string(&says).unwrap();
        assert!(json.contains(r#""reads_chat_counts":true"#), "{json}");
        assert!(serde_json::from_str::<HelloReq>(&json).unwrap().reads_chat_counts);
        // A process's own hello says nothing of it until its caller does.
        assert!(!HelloReq::this_process("c", "fe", None).unwrap().reads_chat_counts);
    }

    #[test]
    fn minimal_hello_req_defaults_identity_to_absent() {
        // A hello that declares no identity at all still deserializes:
        // `protocol` reads 0 and the hello gate refuses it by version,
        // never by a missing field.
        let json = r#"{"client_id":"c3","last_seen_revision":0}"#;
        let req: HelloReq = serde_json::from_str(json).expect("minimal HelloReq deserializes");
        assert_eq!(req.protocol, 0);
        assert_eq!(req.name, None);
        assert_eq!(req.host, None);
        assert_eq!(req.role, "");
    }

    #[test]
    fn hello_req_frontend_name_round_trips() {
        // Protocol 2: a frontend declares its address as `name`
        // (`fe@<host>`) — the one field every role uses; `fe_handle` is
        // gone from the wire.
        let req = HelloReq {
            client_id: "c4".into(),
            session_id: None,
            last_seen_revision: 0,
            token: None,
            protocol: 2,
            app_version: "0.2.0-dev+abc".into(),
            host: None,
            role: String::new(),
            instance: None,
            name: Some("fe@host-a".into()),
            os_user: None,
            reads_terminal_color: false,
            reads_chat_counts: false,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(!json.contains("fe_handle"));
        let back: HelloReq = serde_json::from_str(&json).unwrap();
        assert_eq!(back.name.as_deref(), Some("fe@host-a"));
    }

    #[test]
    fn hello_req_declared_identity_round_trips() {
        // ADR 0046 decision 1: host/role/instance/name travel on every hello.
        let req = HelloReq {
            client_id: "c5".into(),
            session_id: None,
            last_seen_revision: 0,
            token: None,
            protocol: 2,
            app_version: "0.2.0-dev+abc".into(),
            host: Some("test-host".into()),
            role: "agent".into(),
            instance: Some("i1".into()),
            name: Some("test-host-agent".into()),
            os_user: None,
            reads_terminal_color: false,
            reads_chat_counts: false,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"name\":\"test-host-agent\""));
        let back: HelloReq = serde_json::from_str(&json).unwrap();
        assert_eq!(back.name.as_deref(), Some("test-host-agent"));
        assert_eq!(back.host.as_deref(), Some("test-host"));
        assert_eq!(back.role, "agent");
        assert_eq!(back.instance.as_deref(), Some("i1"));
    }

    #[test]
    fn hello_os_user_is_absent_when_none_and_read_when_present() {
        let mut req: HelloReq = serde_json::from_str(r#"{"client_id":"c"}"#).unwrap();
        assert_eq!(req.os_user, None);
        assert!(!serde_json::to_string(&req).unwrap().contains("os_user"));
        let with: HelloReq = serde_json::from_str(r#"{"client_id":"c","os_user":"uid:7"}"#).unwrap();
        assert_eq!(with.os_user.as_deref(), Some("uid:7"));
        req.os_user = Some("uid:7".into());
        assert!(serde_json::to_string(&req).unwrap().contains(r#""os_user":"uid:7""#));
    }

    #[test]
    fn this_process_declares_the_protocol_the_version_and_the_os_account() {
        let hello = HelloReq::this_process("c6", super::HANDOFF_ROLE, Some("host-a".into())).expect("the OS account is readable");
        assert_eq!(hello.client_id, "c6");
        assert_eq!(hello.protocol, crate::PROTOCOL_VERSION);
        assert_eq!(hello.app_version, crate::app_version());
        assert_eq!(hello.role, "handoff");
        assert_eq!(hello.host.as_deref(), Some("host-a"));
        assert_eq!(hello.os_user, sot_platform::identity::os_account::own_account_id());
        assert!(hello.session_id.is_none() && hello.instance.is_none() && hello.name.is_none() && hello.token.is_none());
    }

    #[test]
    fn agent_join_req_round_trips() {
        let req = super::AgentJoinReq {
            workspace_id: "ws-1".into(),
            handle: "test-host-agent".into(),
        };
        let json = serde_json::to_string(&req).unwrap();
        let back: super::AgentJoinReq = serde_json::from_str(&json).unwrap();
        assert_eq!(back.workspace_id, "ws-1");
        assert_eq!(back.handle, "test-host-agent");
    }
}

#[cfg(test)]
mod version_query_tests {
    use super::{ClientVersion, DaemonVersion, DisconnectedBox, VersionQueryRes};

    #[test]
    fn version_query_res_round_trips() {
        let res = VersionQueryRes {
            daemon: DaemonVersion {
                app_version: "0.6.0-dev+abc1234".into(),
                protocol: 1,
                lane_build: String::new(),
                host: "test-host".into(),
                hosts_toml_hash: "deadbeefcafef00d".into(),
                uptime_s: 10_800,
                update: None,
                update_line: String::new(),
                hub_link: None,
            },
            clients: vec![ClientVersion {
                client_id: "fe-1".into(),
                app_version: "0.6.0-dev+abc1234".into(),
                protocol: 1,
                host: Some("test-host".into()),
                role: "fe".into(),
                instance: Some("i1".into()),
                name: Some("fe@host-a".into()),
                active: true,
                sessions: None,
            }],
            disconnected: vec![DisconnectedBox {
                identity: "fe@host-b".into(),
                since_s: 720,
            }],
        };
        let json = serde_json::to_string(&res).unwrap();
        let back: VersionQueryRes = serde_json::from_str(&json).unwrap();
        assert_eq!(back.daemon.lane_build, "");
        assert_eq!(back.daemon.host, "test-host");
        assert_eq!(back.daemon.hosts_toml_hash, "deadbeefcafef00d");
        assert_eq!(back.daemon.uptime_s, 10_800);
        assert_eq!(back.clients.len(), 1);
        assert_eq!(back.clients[0].client_id, "fe-1");
        assert_eq!(back.clients[0].name.as_deref(), Some("fe@host-a"));
        assert_eq!(back.clients[0].host.as_deref(), Some("test-host"));
        assert_eq!(back.clients[0].role, "fe");
        assert!(back.clients[0].active);
        assert_eq!(back.disconnected.len(), 1);
        assert_eq!(back.disconnected[0].identity, "fe@host-b");
        assert_eq!(back.disconnected[0].since_s, 720);
    }

    /// The 0.6.6 reader's `DaemonVersion`, frozen: `lane_build` is required, the rest default. A new daemon's answer must
    /// still parse in it (a window of the last release asking a daemon of this one).
    #[derive(Debug, serde::Deserialize)]
    #[allow(dead_code, reason = "parsed to prove the answer reads, never read")]
    struct DaemonVersion066 {
        app_version: String,
        protocol: u32,
        lane_build: String,
        #[serde(default)]
        lane_proto: u32,
        #[serde(default)]
        host: String,
        #[serde(default)]
        hosts_toml_hash: String,
        #[serde(default)]
        uptime_s: u64,
    }

    #[test]
    fn an_older_readers_daemon_version_parses_a_new_answer() {
        let new = DaemonVersion {
            app_version: "0.7.0-dev".into(),
            protocol: crate::PROTOCOL_VERSION,
            lane_build: String::new(),
            host: "test-host".into(),
            hosts_toml_hash: String::new(),
            uptime_s: 5,
            update: None,
            update_line: String::new(),
            hub_link: None,
        };
        let json = serde_json::to_value(&new).unwrap();
        let old: DaemonVersion066 = serde_json::from_value(json).expect("an older reader parses the new answer");
        assert_eq!(old.protocol, crate::PROTOCOL_VERSION);
        assert_eq!(old.lane_build, "", "the retired field is always empty");
    }

    #[test]
    fn version_query_res_missing_disconnected_and_uptime_deserializes_to_defaults() {
        // A daemon that predates this feature omits `uptime_s` and
        // `disconnected` entirely — must still parse, reading 0 / empty
        // rather than failing the whole response.
        let json = serde_json::json!({
            "daemon": {
                "app_version": "0.6.0",
                "protocol": 1,
                "lane_build": "xyz",
            },
            "clients": [],
        });
        let back: VersionQueryRes = serde_json::from_value(json).expect("legacy peer parses");
        assert_eq!(back.daemon.uptime_s, 0);
        assert_eq!(back.disconnected, Vec::new());
    }

    #[test]
    fn client_version_without_active_frontend_fields_defaults_absent() {
        // A daemon that predates name/active omits them entirely —
        // must still deserialize, reading None/false rather than failing
        // the whole roster entry.
        let json = serde_json::json!({
            "client_id": "fe-1",
            "app_version": "0.6.0",
            "protocol": 1,
        });
        let cv: ClientVersion =
            serde_json::from_value(json).expect("legacy ClientVersion deserializes");
        assert_eq!(cv.name, None);
        assert_eq!(cv.host, None);
        assert_eq!(cv.role, "");
        assert!(!cv.active);
    }

    #[test]
    fn version_query_res_missing_clients_deserializes_to_empty() {
        // Mirrors `legacy_hello_res_defaults_to_preversioning`: a peer that
        // answers this op but omits the roster must still deserialize
        // rather than failing the whole response. Also omits `host` (topology plan §F step
        // 1), and `hosts_toml_hash` (topology plan §B, this lane) --
        // `#[serde(default)]` must supply 0 / "" rather than failing the
        // whole payload.
        let json = serde_json::json!({
            "daemon": { "app_version": "0.6.0", "protocol": 1, "lane_build": "abc" },
        });
        let res: VersionQueryRes = serde_json::from_value(json).expect("legacy payload deserializes");
        assert!(res.clients.is_empty());
        assert_eq!(res.daemon.app_version, "0.6.0");
        assert_eq!(res.daemon.lane_build, "abc");
        assert_eq!(res.daemon.host, "");
        assert_eq!(res.daemon.hosts_toml_hash, "");
    }
}

#[cfg(test)]
mod update_state_tests {
    use super::{DaemonVersion, HelloRes, UpdatePhase, UpdateState};

    /// The 0.7.3 reader's `HelloRes`, frozen: a window of the last release reading a reply of this one.
    #[derive(Debug, serde::Deserialize)]
    #[allow(dead_code, reason = "parsed to prove the reply reads, never read")]
    struct HelloRes073 {
        session_id: String,
        revision: u64,
        snapshot_pending: bool,
        #[serde(default)]
        host: Option<String>,
        #[serde(default)]
        project_root: Option<String>,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        clients_connected: usize,
        #[serde(default)]
        protocol: u32,
        #[serde(default)]
        app_version: String,
        #[serde(default)]
        proxy: bool,
        #[serde(default)]
        repl_running: Vec<u64>,
        #[serde(default)]
        takes_drawing: bool,
        #[serde(default)]
        posts_plain_text: bool,
        #[serde(default)]
        posts_as_person: bool,
    }

    /// The 0.7.3 reader's `DaemonVersion`, frozen.
    #[derive(Debug, serde::Deserialize)]
    #[allow(dead_code, reason = "parsed to prove the answer reads, never read")]
    struct DaemonVersion073 {
        app_version: String,
        protocol: u32,
        #[serde(default)]
        lane_build: String,
        #[serde(default)]
        host: String,
        #[serde(default)]
        hosts_toml_hash: String,
        #[serde(default)]
        uptime_s: u64,
    }

    /// The hello reply and the version answer each grow by one defaulted field, `update`: the last release's whole
    /// shapes read as carrying none, none is not written, a state round-trips, and the last release's readers parse
    /// the grown shapes.
    #[test]
    fn a_hello_and_a_version_answer_carry_the_update_state_and_stay_additive() {
        // The last release's whole reply and answer (a v0.7.3 daemon's), as it writes them.
        let old_hello = r#"{"session_id":"s1","revision":3,"snapshot_pending":false,"host":"h","project_root":"/p","clients_connected":1,"protocol":4,"app_version":"0.7.3","proxy":true,"repl_running":[2],"takes_drawing":true,"posts_plain_text":true,"posts_as_person":true}"#;
        let old_daemon = r#"{"app_version":"0.7.3","protocol":4,"lane_build":"","host":"h","hosts_toml_hash":"","uptime_s":9}"#;
        let mut hello: HelloRes = serde_json::from_str(old_hello).expect("the last release's reply");
        let mut daemon: DaemonVersion = serde_json::from_str(old_daemon).expect("the last release's answer");
        assert_eq!((&hello.update, &daemon.update), (&None, &None), "an older daemon tells no state");
        assert_eq!(serde_json::to_value(&hello).unwrap().get("update"), None, "none is not written");
        assert_eq!(serde_json::to_value(&daemon).unwrap().get("update"), None, "none is not written");

        let state = UpdateState { version: "0.7.4".into(), detail: "applies when Ship of Tools is next started on this computer".into(), ..UpdateState::of(UpdatePhase::Ready) };
        hello.update = Some(state.clone());
        daemon.update = Some(UpdateState { checked_s: Some(60), ..UpdateState::of(UpdatePhase::None) });
        let (hello_json, daemon_json) = (serde_json::to_value(&hello).unwrap(), serde_json::to_value(&daemon).unwrap());
        assert_eq!(
            hello_json["update"],
            serde_json::json!({"phase": "ready", "version": "0.7.4", "detail": "applies when Ship of Tools is next started on this computer"})
        );
        assert_eq!(daemon_json["update"], serde_json::json!({"phase": "none", "checked_s": 60}));
        let back: HelloRes = serde_json::from_value(hello_json.clone()).unwrap();
        assert_eq!(back.update, Some(state));
        let back: DaemonVersion = serde_json::from_value(daemon_json.clone()).unwrap();
        assert_eq!(back.update.map(|u| (u.phase, u.checked_s)), Some((UpdatePhase::None, Some(60))));

        let old: HelloRes073 = serde_json::from_value(hello_json).expect("the last release's window reads the grown reply");
        assert_eq!((old.protocol, old.posts_as_person), (4, true));
        let old: DaemonVersion073 = serde_json::from_value(daemon_json.clone()).expect("the last release's reader reads the grown answer");
        assert_eq!(old.uptime_s, 9);

        // The daemon's own line beside the state, for a reader that cannot word one: written when there is one, and
        // never read by this type, so no value of it refuses the answer.
        assert_eq!(daemon_json.get("update_line"), None, "no line is not written");
        daemon.update_line = "up to date (checked 1 min ago)".into();
        let mut with_line = serde_json::to_value(&daemon).unwrap();
        assert_eq!(with_line["update_line"], "up to date (checked 1 min ago)");
        let _: DaemonVersion073 = serde_json::from_value(with_line.clone()).expect("the last release's reader reads past the line");
        with_line["update_line"] = serde_json::json!(7);
        let back: DaemonVersion = serde_json::from_value(with_line).expect("a line that is no string refuses nothing");
        assert_eq!((back.update_line.as_str(), back.uptime_s), ("", 9));
    }
}

#[cfg(test)]
mod fe_presence_and_command_tests {
    use super::{
        ClientVersion, DeclaredSession, FeCommandEvt, FeCommandSendRes, FePresenceReq, FePresenceRes,
        FeSessionsReq, FeSessionsRes, PingReq, PingRes,
    };

    #[test]
    fn fe_presence_req_and_res_round_trip_empty() {
        let req = FePresenceReq {};
        assert_eq!(serde_json::to_value(&req).unwrap(), serde_json::json!({}));
        let _: FePresenceReq = serde_json::from_value(serde_json::json!({})).expect("empty req parses");

        let res = FePresenceRes { ok: true };
        let json = serde_json::to_string(&res).unwrap();
        let back: FePresenceRes = serde_json::from_str(&json).unwrap();
        assert!(back.ok);
    }

    #[test]
    fn ping_req_and_res_round_trip_empty() {
        // topology plan §F step 2: `ping` is an empty request, same wire
        // shape convention as `fe.presence` (a distinct op, never merged
        // with it — presence means "a person", ping means "the read half
        // is alive").
        let req = PingReq {};
        assert_eq!(serde_json::to_value(&req).unwrap(), serde_json::json!({}));
        let _: PingReq = serde_json::from_value(serde_json::json!({})).expect("empty req parses");

        let res = PingRes { ok: true };
        let json = serde_json::to_string(&res).unwrap();
        let back: PingRes = serde_json::from_str(&json).unwrap();
        assert!(back.ok);
    }

    #[test]
    fn fe_command_send_res_resolved_target_round_trips_and_defaults_absent() {
        // Design point E: a daemon that predates `resolved_target` omits it
        // — `sot-fe` must read `None`, the same value it reads for "no
        // active frontend", not fail the whole ack.
        let legacy: FeCommandSendRes =
            serde_json::from_value(serde_json::json!({ "ok": true })).expect("legacy ack parses");
        assert_eq!(legacy.resolved_target, None);
        assert_eq!(legacy.delivered_to, None, "a pre-field daemon says 'cannot say', not zero");

        let res = FeCommandSendRes {
            ok: true,
            resolved_target: Some("fe@host-a".into()),
            delivered_to: Some(1),
            away: None,
        };
        let json = serde_json::to_string(&res).unwrap();
        let back: FeCommandSendRes = serde_json::from_str(&json).unwrap();
        assert_eq!(back.resolved_target.as_deref(), Some("fe@host-a"));
        assert_eq!(back.delivered_to, Some(1));
    }

    #[test]
    fn fe_command_evt_target_serial_never_reaches_the_wire() {
        // Design point B: `target_serial` is a daemon-internal routing hint
        // riding in the SAME struct as the wire-serialized `FeCommandEvt`
        // (so `write_fe_command` can filter before writing) — it must never
        // actually appear in the JSON, in either direction.
        let evt = FeCommandEvt {
            v: 1,
            cmd: "notify".into(),
            args: serde_json::json!({"text": "hi"}),
            target: Some("fe@host-a".into()),
            target_serial: Some(42),
        };
        let json = serde_json::to_value(&evt).unwrap();
        assert!(
            json.get("target_serial").is_none(),
            "target_serial must never be serialized: {json}"
        );
        // And an incoming wire payload that somehow named it is ignored,
        // deserializing to None regardless.
        let mut with_stray_field = json.clone();
        with_stray_field["target_serial"] = serde_json::json!(99);
        let back: FeCommandEvt = serde_json::from_value(with_stray_field).unwrap();
        assert_eq!(back.target_serial, None);
    }

    #[test]
    fn fe_sessions_req_and_res_round_trip() {
        // Session-listing brief decision 2: the sending box's whole row
        // list rides in one field, and the bare ack mirrors `fe.presence`.
        let req = FeSessionsReq {
            sessions: vec![DeclaredSession {
                handle: "agent@host-a".into(),
                state: "working".into(),
                summary: "reading a brief".into(),
                status_at: "2026-09-28T00:00:00Z".into(),
                project: None,
                widget: None,
                widgets: Vec::new(),
            }],
        };
        let json = serde_json::to_value(&req).unwrap();
        let back: FeSessionsReq = serde_json::from_value(json).unwrap();
        assert_eq!(back.sessions.len(), 1);
        assert_eq!(back.sessions[0].handle, "agent@host-a");

        let res = FeSessionsRes { ok: true };
        let json = serde_json::to_string(&res).unwrap();
        let back: FeSessionsRes = serde_json::from_str(&json).unwrap();
        assert!(back.ok);
    }

    #[test]
    fn client_version_sessions_distinguishes_never_declared_from_declared_empty() {
        // An absent `sessions` key (a peer that predates the field, or one
        // that has never sent `fe.sessions`) must read as `None` —
        // "declares no sessions" — and stay distinguishable from a box
        // that HAS declared and currently has nothing to report
        // (`Some(vec![])`, "no sessions"). Collapsing the two into one
        // value is the exact confident-but-wrong failure this field
        // exists to close.
        let legacy_json = serde_json::json!({
            "client_id": "c1",
            "app_version": "0.6.0",
            "protocol": 1,
            "role": "fe",
        });
        let legacy: ClientVersion = serde_json::from_value(legacy_json).expect("legacy peer parses");
        assert_eq!(legacy.sessions, None, "no key on the wire means never-declared");

        let declared_empty = ClientVersion {
            client_id: "c2".into(),
            app_version: "0.6.0".into(),
            protocol: 1,
            host: None,
            role: "fe".into(),
            instance: None,
            name: Some("fe@host-a".into()),
            active: false,
            sessions: Some(vec![]),
        };
        let json = serde_json::to_value(&declared_empty).unwrap();
        assert_eq!(
            json.get("sessions"),
            Some(&serde_json::json!([])),
            "an empty declaration still serializes the key, unlike a never-declared peer"
        );
        let back: ClientVersion = serde_json::from_value(json).unwrap();
        assert_eq!(back.sessions, Some(vec![]), "declared-empty round-trips as Some([]), never None");
    }
}
