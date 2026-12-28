//! Unit tests for the client roster (clients.rs).
    use super::*;

    #[test]
    fn register_and_drop_track_count() {
        let clients = Clients::new();
        assert_eq!(clients.count(), 0);

        let g1 = clients.register("client-a", "0.6.0", 1, String::new(), None, None, None);
        assert_eq!(clients.count(), 1);

        let g2 = clients.register("client-b", "0.6.0", 1, String::new(), None, None, None);
        assert_eq!(clients.count(), 2);
        assert_eq!(clients.snapshot_with_active().clients.len(), 2);

        drop(g1);
        assert_eq!(clients.count(), 1);
        drop(g2);
        assert_eq!(clients.count(), 0);
    }

    #[test]
    fn same_client_id_two_connections_are_distinct() {
        let clients = Clients::new();
        let g1 = clients.register("client-a", "0.6.0", 1, String::new(), None, None, None);
        let g2 = clients.register("client-a", "0.6.0", 1, String::new(), None, None, None);
        // Two live connections, one distinct client.
        assert_eq!(clients.count(), 2);
        assert_eq!(distinct_client_ids(&clients.inner.lock().unwrap().by_conn), "client-a");
        drop(g1);
        assert_eq!(clients.count(), 1);
        drop(g2);
        assert_eq!(clients.count(), 0);
    }

    #[test]
    fn snapshot_carries_app_version_protocol_and_own_serial() {
        // Decision 31b: this is exactly what `version.query`'s `clients[]`
        // roster reads — sourced from registration, not a new probe.
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0-dev+abc1234", 1, String::new(), None, None, None);
        let snap = clients.snapshot_with_active();
        assert_eq!(snap.clients.len(), 1);
        assert_eq!(snap.clients[0].app_version, "0.6.0-dev+abc1234");
        assert_eq!(snap.clients[0].protocol, 1);
        assert_eq!(snap.clients[0].serial, g.serial());
    }

    #[test]
    fn touch_person_input_stamps_only_the_named_serial() {
        let clients = Clients::new();
        let g1 = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        let _g2 = clients.register("client-b", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-b".into()));

        assert!(clients
            .snapshot_with_active()
            .clients
            .iter()
            .all(|c| c.last_person_input_at.is_none()));

        clients.touch_person_input(g1.serial());
        let snap = clients.snapshot_with_active();
        let a = snap.clients.iter().find(|c| c.client_id == "client-a").unwrap();
        let b = snap.clients.iter().find(|c| c.client_id == "client-b").unwrap();
        assert!(a.last_person_input_at.is_some(), "the touched connection is stamped");
        assert!(b.last_person_input_at.is_none(), "an untouched connection stays unstamped");
    }

    #[test]
    fn touch_person_input_on_a_departed_serial_is_a_harmless_noop() {
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        let serial = g.serial();
        drop(g);
        // Must not panic on a serial that no longer has an entry.
        clients.touch_person_input(serial);
        assert_eq!(clients.count(), 0);
    }

    fn declared_session(handle: &str, state: &str) -> sot_protocol::DeclaredSession {
        sot_protocol::DeclaredSession {
            handle: handle.to_string(),
            state: state.to_string(),
            summary: String::new(),
            status_at: String::new(),
            project: None,
            widget: None,
            widgets: Vec::new(),
        }
    }

    #[test]
    fn declare_sessions_lands_on_its_serial_and_dies_with_the_connection() {
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        assert!(
            clients.snapshot_with_active().clients[0].sessions.is_none(),
            "never-declared reads as None before the first fe.sessions"
        );

        clients.declare_sessions(g.serial(), vec![declared_session("agent@host-a", "working")]);
        let snap = clients.snapshot_with_active();
        let sessions = snap.clients[0].sessions.as_ref().expect("declared once, so Some");
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].handle, "agent@host-a");
        assert_eq!(sessions[0].state, "working");

        drop(g);
        assert_eq!(clients.count(), 0, "the declaration is gone the moment the connection is");
    }

    #[test]
    fn declared_sessions_name_their_computer_and_end_with_their_connection() {
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0", 1, "fe".to_string(), Some("host-a".into()), None, Some("fe@host-a".into()));
        let unnamed = clients.register("client-b", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-b".into()));
        clients.declare_sessions(g.serial(), vec![declared_session("far", "blocked")]);
        clients.declare_sessions(unnamed.serial(), vec![declared_session("nowhere", "blocked")]);

        let declared = clients.declared_sessions();
        assert_eq!(declared.len(), 1, "a declarer with no computer cannot be attributed");
        assert_eq!((declared[0].0.as_str(), declared[0].1.handle.as_str()), ("host-a", "far"));

        drop(g);
        assert!(clients.declared_sessions().is_empty(), "a dropped connection takes its sessions with it");
    }

    #[test]
    fn declare_sessions_on_a_departed_serial_is_a_harmless_noop() {
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        let serial = g.serial();
        drop(g);
        // Must not panic on a serial that no longer has an entry.
        clients.declare_sessions(serial, vec![declared_session("agent@host-a", "working")]);
        assert_eq!(clients.count(), 0);
    }

    #[test]
    fn closing_one_session_removes_only_that_handle_others_keep_their_state() {
        // Amendment 1: the acceptance check is closing ONE session, not
        // dropping a connection. Declaration is edge-driven — the box
        // re-declares its whole row list whenever it changes — so closing
        // one row on a box with several must drop only that handle from
        // the NEXT declaration, leaving the others' state untouched.
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.declare_sessions(
            g.serial(),
            vec![
                declared_session("agent-1@host-a", "working"),
                declared_session("agent-2@host-a", "idle"),
                declared_session("agent-3@host-a", "blocked"),
            ],
        );

        // agent-2's row closes; the box re-declares its now-shorter list.
        clients.declare_sessions(
            g.serial(),
            vec![
                declared_session("agent-1@host-a", "working"),
                declared_session("agent-3@host-a", "blocked"),
            ],
        );

        let snap = clients.snapshot_with_active();
        let sessions = snap.clients[0].sessions.as_ref().expect("still declared");
        let handles: Vec<&str> = sessions.iter().map(|s| s.handle.as_str()).collect();
        assert_eq!(
            handles,
            vec!["agent-1@host-a", "agent-3@host-a"],
            "only the closed handle leaves the list"
        );
        assert_eq!(sessions[0].state, "working", "agent-1's state survives untouched");
        assert_eq!(sessions[1].state, "blocked", "agent-3's state survives untouched");
    }

    #[test]
    fn a_box_that_had_declared_appears_disconnected_once_its_connection_drops() {
        // Session-listing brief, amendment 2's final (no-heartbeat) form:
        // the sessions leave with the connection, but the BOX is retained
        // as one "not connected since" entry — never silently absent.
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.declare_sessions(g.serial(), vec![declared_session("agent@host-a", "working")]);
        drop(g);

        let disconnected = clients.disconnected_since(Instant::now());
        assert_eq!(disconnected.len(), 1);
        assert_eq!(disconnected[0].0, "fe@host-a");
    }

    #[test]
    fn a_connection_that_never_declared_leaves_no_disconnected_entry() {
        // A bridge/cli/agent connection (or an old frontend) that never
        // sent fe.sessions has nothing to be missed FOR — dropping it
        // must not manufacture a "not connected" line for a box that
        // never claimed to have sessions in the first place.
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        drop(g);

        assert_eq!(
            clients.disconnected_since(Instant::now()),
            Vec::new(),
            "no fe.sessions was ever sent, so no box should be retained as disconnected"
        );
    }

    #[test]
    fn a_later_declaration_from_the_same_identity_clears_its_disconnected_entry() {
        // A box that just declared again is, by definition, not missing:
        // a FRESH connection under the same name clears the entry the
        // PREVIOUS connection's drop left behind.
        let clients = Clients::new();
        let g1 = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.declare_sessions(g1.serial(), vec![declared_session("agent@host-a", "working")]);
        drop(g1);
        assert_eq!(clients.disconnected_since(Instant::now()).len(), 1, "disconnected after the first drop");

        let g2 = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.declare_sessions(g2.serial(), vec![declared_session("agent@host-a", "working")]);
        assert_eq!(
            clients.disconnected_since(Instant::now()),
            Vec::new(),
            "re-declaring clears the earlier disconnected entry"
        );
    }

    #[test]
    fn a_second_declaration_replaces_the_first_rather_than_accumulating() {
        let clients = Clients::new();
        let g = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.declare_sessions(g.serial(), vec![declared_session("agent-1@host-a", "working")]);
        clients.declare_sessions(g.serial(), vec![declared_session("agent-2@host-a", "idle")]);

        let snap = clients.snapshot_with_active();
        let sessions = snap.clients[0].sessions.as_ref().expect("declared");
        assert_eq!(sessions.len(), 1, "the second call replaces the list, it does not append to it");
        assert_eq!(sessions[0].handle, "agent-2@host-a");
    }

    #[test]
    fn active_frontend_requires_both_a_handle_and_a_fresh_stamp() {
        let clients = Clients::new();
        // No handle at all: never active, even though it's touched.
        let no_handle = clients.register("client-a", "0.6.0", 1, String::new(), None, None, None);
        clients.touch_person_input(no_handle.serial());
        assert_eq!(
            clients.snapshot_with_active().active(),
            None,
            "a client with no name is never active"
        );

        // A handle but never touched: not active either.
        let untouched = clients.register("client-b", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-b".into()));
        let _ = &untouched;
        assert_eq!(clients.snapshot_with_active().active(), None);
    }

    #[test]
    fn active_excludes_a_named_connection_whose_role_is_not_fe() {
        // `name` alone never makes a connection a frontend: a cli/agent/
        // bridge's declared handle is not an address a command lands on.
        let clients = Clients::new();
        let g = clients.register(
            "client-a",
            "0.6.0",
            1,
            "cli".to_string(),
            None,
            None,
            Some("not-really-a-frontend".into()),
        );
        clients.touch_person_input(g.serial());
        assert_eq!(
            clients.snapshot_with_active().active(),
            None,
            "a non-fe role is never active even with a name and a fresh touch"
        );
    }

    #[test]
    fn active_requires_the_fe_role_even_when_named_and_touched() {
        // An agent's declared `name` must never make its connection
        // selectable as the active frontend, touched or not.
        let clients = Clients::new();
        let g = clients.register(
            "client-a",
            "0.6.0",
            1,
            "agent".to_string(),
            None,
            None,
            Some("test-host-agent".into()),
        );
        clients.touch_person_input(g.serial());
        assert_eq!(
            clients.snapshot_with_active().active(),
            None,
            "a declared `name` on a non-fe role is never active"
        );
    }

    /// A directly-constructed `ClientInfo` for `Clients::resolve_active`'s
    /// pure-function tests below — bypasses the registry lock and real
    /// `Instant::now()` entirely, so `now` and every stamp are exactly the
    /// values the test chose (2026-09-08 review, finding 8: "inject the
    /// clock; no sleeps").
    fn ci(serial: u64, handle: &str, last_person_input_at: Option<Instant>) -> ClientInfo {
        ClientInfo {
            serial,
            client_id: format!("client-{serial}"),
            app_version: "0.6.0".into(),
            protocol: 1,
            role: "fe".to_string(),
            host: None,
            instance: None,
            name: Some(handle.to_string()),
            last_person_input_at,
            sessions: None,
            shown: None,
            widgets: Vec::new(),
        }
    }

    #[test]
    fn active_frontend_prefers_the_more_recent_stamp_no_sleeps() {
        // Deterministic ordering, one fixed `now`, no real waiting
        // (2026-09-08 review, finding 8: the prior version of this test
        // slept 1.1s to dodge a same-second tie).
        let now = Instant::now();
        let clients = vec![
            ci(1, "fe@host-a", Some(now - Duration::from_secs(10))),
            ci(2, "fe@host-b", Some(now - Duration::from_secs(1))),
        ];
        let active = Clients::resolve_active(&clients, now);
        assert_eq!(
            active,
            Some(ActiveFrontend { serial: 2, handle: "fe@host-b".to_string() }),
            "the more recently touched frontend wins, identified by its serial"
        );
    }

    #[test]
    fn active_frontend_equal_stamp_ties_go_to_the_later_registered_connection() {
        // "on equal stamps, the later-registered connection wins" —
        // registration order is `serial`, which `resolve_active`'s
        // `(instant, serial)` ordering uses as its tie-break.
        let tie = Instant::now();
        let clients = vec![ci(1, "fe@host-a", Some(tie)), ci(2, "fe@host-b", Some(tie))];
        let active = Clients::resolve_active(&clients, tie);
        assert_eq!(
            active,
            Some(ActiveFrontend { serial: 2, handle: "fe@host-b".to_string() }),
            "an exact tie goes to the later-registered (higher-serial) connection"
        );
    }

    #[test]
    fn active_frontend_window_boundary_exactly_in_then_one_past() {
        let now = Instant::now();
        let exactly_at_window = vec![ci(1, "fe@host-a", Some(now - ACTIVE_WINDOW))];
        assert!(
            Clients::resolve_active(&exactly_at_window, now).is_some(),
            "a stamp exactly ACTIVE_WINDOW old is still active (inclusive boundary)"
        );

        let one_past_window = vec![ci(1, "fe@host-a", Some(now - ACTIVE_WINDOW - Duration::from_millis(1)))];
        assert!(
            Clients::resolve_active(&one_past_window, now).is_none(),
            "one millisecond past the window no longer counts as \"a person is here\""
        );
    }

    #[test]
    fn duplicate_handle_active_resolves_to_one_serial_not_both_rows() {
        // Two connections sharing a handle (a stale reconnect, or a genuine
        // hostname collision) must resolve to exactly one winner BY SERIAL
        // — `is_active_serial` must be true for that one and false for the
        // other, never both (2026-09-08 review, finding 5).
        let clients = Clients::new();
        let a = clients.register("client-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-dup".into()));
        let b = clients.register("client-b", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-dup".into()));
        clients.touch_person_input(a.serial());

        let snap = clients.snapshot_with_active();
        assert_eq!(snap.active().map(|x| x.serial), Some(a.serial()));
        assert!(snap.is_active_serial(a.serial()));
        assert!(!snap.is_active_serial(b.serial()), "the untouched duplicate is never active");
    }

#[cfg(test)]
mod fe_sessions_tests {
    use super::{handle_fe_sessions, handle_version_query};
    use crate::clients::Clients;

    fn sessions_json() -> serde_json::Value {
        serde_json::json!({
            "sessions": [
                {"handle": "agent@host-a", "state": "working", "summary": "", "status_at": ""}
            ]
        })
    }

    #[tokio::test]
    async fn a_named_connection_declares_and_is_stored() {
        let clients = Clients::new();
        let g = clients.register("c-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        let out = handle_fe_sessions(1, sessions_json(), &clients, Some(g.serial()))
            .await
            .expect("handler ok");
        assert_eq!(out[0].0.payload.get("ok").and_then(|v| v.as_bool()), Some(true));
        let snap = clients.snapshot_with_active();
        assert_eq!(snap.clients[0].sessions.as_ref().map(|s| s.len()), Some(1));
    }

    /// Session-listing brief: an unnamed declarer cannot be attributed
    /// to a box (the `disconnected` map keys on the declared `name`), so
    /// it is refused rather than stored.
    #[tokio::test]
    async fn an_unnamed_connection_is_refused_not_stored() {
        let clients = Clients::new();
        let g = clients.register("c-a", "0.6.0", 1, "fe".to_string(), None, None, None);
        let out = handle_fe_sessions(1, sessions_json(), &clients, Some(g.serial()))
            .await
            .expect("handler ok");
        assert_eq!(
            out[0].0.payload.get("code").and_then(|v| v.as_str()),
            Some("unnamed_connection")
        );
        let snap = clients.snapshot_with_active();
        assert_eq!(snap.clients[0].sessions, None, "refused, not stored");
    }

    /// Review blocker 1 (cut for rc9.8): `name` identifies a BOX, not a
    /// process — a SECOND frontend on the same box (same declared name,
    /// `instance` is what tells them apart, rust/frontend/src/net/identity.rs) can exit and leave a
    /// stale `disconnected` entry for an identity a still-live connection
    /// ALSO holds right now. That identity must list as attached, never
    /// both attached and gone.
    #[tokio::test]
    async fn an_attached_box_with_a_stale_disconnected_entry_lists_sessions_never_not_connected() {
        let _env = crate::paths::EnvPinned::fresh();
        let clients = Clients::new();
        let g1 = clients.register("c-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.declare_sessions(
            g1.serial(),
            vec![sot_protocol::DeclaredSession {
                handle: "agent-1@host-a".into(),
                state: "working".into(),
                summary: String::new(),
                status_at: String::new(),
                project: None,
                widget: None,
                widgets: Vec::new(),
            }],
        );

        // A second process on the SAME box, also declared, then gone —
        // this is what leaves the stale `disconnected` entry behind.
        let g2 = clients.register("c-b", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.declare_sessions(
            g2.serial(),
            vec![sot_protocol::DeclaredSession {
                handle: "agent-2@host-a".into(),
                state: "idle".into(),
                summary: String::new(),
                status_at: String::new(),
                project: None,
                widget: None,
                widgets: Vec::new(),
            }],
        );
        drop(g2);

        let (topo_tx, _rx) = tokio::sync::broadcast::channel(1);
        let topology = crate::topology::store::TopologyStore::new(
            std::env::temp_dir().join(format!("sot-fe-sessions-blocker1-test-{}", std::process::id())),
        );
        let update = crate::update::Status::new(crate::update::Chase::Unchecked, false, || None);
        let out = handle_version_query(1, &clients, &topology, &topo_tx, &update, &crate::comm::mail::links::Links::default())
            .await
            .expect("handler ok");
        let payload = &out[0].0.payload;

        let disconnected = payload.get("disconnected").and_then(|v| v.as_array());
        assert!(
            disconnected.map(|a| a.is_empty()).unwrap_or(true),
            "fe@host-a still has a live connection (g1), so it must not be reported disconnected: {payload}"
        );
        let clients_arr = payload.get("clients").and_then(|v| v.as_array()).expect("clients array");
        assert!(
            clients_arr.iter().any(|c| c.get("sessions").is_some_and(|s| !s.is_null())),
            "the still-attached connection must keep listing its own sessions: {payload}"
        );
    }
}

#[cfg(test)]
mod update_state_tests {
    use super::handle_version_query;
    use crate::clients::Clients;
    use crate::update::{Chase, Disk, Status};

    /// `version.query` reads the armed update from disk again before it answers, so its `update` is what the disk holds
    /// at that call: nothing armed, a pointer that would apply, a pointer the apply would refuse, and nothing again.
    #[tokio::test]
    async fn a_version_answer_carries_the_update_state_as_the_disk_has_it() {
        let _env = crate::paths::EnvPinned::fresh();
        let dir = tempfile::tempdir().unwrap();
        let updates = dir.path().join("updates");
        std::fs::create_dir(&updates).unwrap();
        let target = "linux-x86_64";
        let pointer = updates.join(format!("pending-{target}.json"));
        let status = Status::new(Chase::Unchecked, false, {
            let updates = updates.clone();
            move || Some(Disk { updates: updates.clone(), target: target.into(), unit: true })
        });
        let clients = Clients::new();
        let (topo_tx, _rx) = tokio::sync::broadcast::channel(1);
        let topology = crate::topology::store::TopologyStore::new(dir.path().join("hosts.toml"));
        let (clients, topology, topo_tx, status) = (&clients, &topology, &topo_tx, &status);
        let ask = || async move {
            let out = handle_version_query(1, clients, topology, topo_tx, status, &crate::comm::mail::links::Links::default()).await.expect("handler ok");
            out[0].0.payload["daemon"]["update"].clone()
        };
        assert_eq!(ask().await, serde_json::json!({"phase": "unchecked"}), "nothing armed, no check yet");

        std::fs::write(
            &pointer,
            format!(
                r#"{{"schema":1,"repo":"kalidke/ship-of-tools","tag":"v9.9.9","version":"9.9.9","target":"{target}",
                    "asset":"sot-9.9.9-{target}.tar.gz","asset_sha256":"{}","checkout":"/x","commit":"cc","armed_at":1}}"#,
                "ab".repeat(32)
            ),
        )
        .unwrap();
        assert_eq!(
            ask().await,
            serde_json::json!({"phase": "ready", "version": "9.9.9", "detail": "applies when that computer's sotd.service next starts (a start of Ship of Tools there, or a restart of the service)"}),
            "a pointer armed since the last answer"
        );
        // The daemon's own line beside the state, for a reader that cannot word one.
        let out = handle_version_query(1, clients, topology, topo_tx, status, &crate::comm::mail::links::Links::default()).await.expect("handler ok");
        assert_eq!(
            out[0].0.payload["daemon"]["update_line"],
            "9.9.9 ready: applies when that computer's sotd.service next starts (a start of Ship of Tools there, or a restart of the service)"
        );

        // An install appears whose stage folder records no prepare: the apply would drop this pointer.
        std::fs::write(dir.path().join("install.json"), r#"{"schema":1,"prefix":"/p","version":"9.9.8","commit":"c0"}"#).unwrap();
        let refused = ask().await;
        assert_eq!((&refused["phase"], &refused["version"]), (&serde_json::json!("not_applied"), &serde_json::json!("9.9.9")), "{refused}");
        assert!(refused["detail"].as_str().unwrap().starts_with("no record of a prepare for this stage"), "{refused}");

        std::fs::remove_file(&pointer).unwrap();
        assert_eq!(ask().await, serde_json::json!({"phase": "unchecked"}), "the pointer went, applied or dropped by another process");
    }
}

#[cfg(test)]
mod update_state_bound_tests {
    use super::handle_version_query;
    use crate::clients::Clients;
    use crate::update::{Chase, Disk, Status};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// Ends a read that hangs on the FIFO at `0` when the test ends, however it ends: a held writer lets the reader's
    /// open return, and its drop is the reader's end of file. The FIFO's name is removed while the writer is held, so
    /// the reading owed behind the hung one, which begins only after that end of file, finds no file at `0` and cannot
    /// open the FIFO again with no writer left. A runtime waits for its blocking threads when it drops.
    struct Release(std::path::PathBuf);
    impl Drop for Release {
        fn drop(&mut self) {
            let writer = std::fs::OpenOptions::new().read(true).write(true).open(&self.0);
            let _ = std::fs::remove_file(&self.0);
            drop(writer);
        }
    }

    /// A read of the install record that hangs (a FIFO nobody writes to stands for a disk that does not answer) holds
    /// one reading and nothing else. Every `version.query` meanwhile is answered within the shortest wait of its
    /// callers (3 s, `sotd status`) with the state last read, marked unread, three at once no later than one; no second
    /// reading is begun beside the hung one; and when the read ends the next answer is read again.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_version_answer_never_waits_on_a_disk_that_hangs() {
        let _env = crate::paths::EnvPinned::fresh();
        let dir = tempfile::tempdir().unwrap();
        let updates = dir.path().join("updates");
        std::fs::create_dir(&updates).unwrap();
        let record = dir.path().join("install.json");
        sot_platform::test_wait::run_within(std::process::Command::new("mkfifo").arg(&record), Duration::from_secs(10)).ok();
        let release = Release(record.clone());

        let readings = Arc::new(AtomicUsize::new(0));
        let status = Status::new(Chase::Unchecked, false, {
            let (updates, readings) = (updates.clone(), readings.clone());
            move || {
                readings.fetch_add(1, Ordering::SeqCst);
                Some(Disk { updates: updates.clone(), target: "linux-x86_64".into(), unit: false })
            }
        });
        let clients = Clients::new();
        let (topo_tx, _rx) = tokio::sync::broadcast::channel(1);
        let topology = Arc::new(crate::topology::store::TopologyStore::new(dir.path().join("hosts.toml")));
        let ask = |id: u64| {
            let (clients, topology, topo_tx, status) = (clients.clone(), topology.clone(), topo_tx.clone(), status.clone());
            tokio::spawn(async move {
                let out = handle_version_query(id, &clients, &topology, &topo_tx, &status, &crate::comm::mail::links::Links::default()).await.expect("handler ok");
                out[0].0.payload["daemon"].clone()
            })
        };

        let began = Instant::now();
        for answer in [ask(1), ask(2), ask(3)] {
            let left = Duration::from_secs(3).saturating_sub(began.elapsed());
            let daemon = tokio::time::timeout(left, answer).await.expect("an answer within the 3 s `sotd status` waits").unwrap();
            assert_eq!(daemon["update"], serde_json::json!({"phase": "unchecked", "unread": true}), "the last state, marked");
            assert_eq!(daemon["update_line"], "not checked yet; as last read, the disk did not answer in time");
        }
        assert_eq!(readings.load(Ordering::SeqCst), 1, "a second reading was begun beside the one that hangs");

        drop(release);
        let read_again = Instant::now();
        loop {
            let daemon = tokio::time::timeout(Duration::from_secs(3), ask(4)).await.expect("an answer").unwrap();
            if daemon["update"] == serde_json::json!({"phase": "unchecked"}) {
                break;
            }
            assert!(read_again.elapsed() < Duration::from_secs(10), "the disk answers again and the state stays unread: {daemon}");
        }
        assert!(readings.load(Ordering::SeqCst) >= 2, "the answer after the hang was not read again");
    }
}

#[cfg(test)]
mod fe_command_send_tests {
    use super::handle_fe_command_send;
    use crate::clients::Clients;
    use sot_protocol::FeCommandEvt;
    use tokio::sync::broadcast;

    fn req_json(cmd: &str, target: Option<&str>) -> serde_json::Value {
        serde_json::json!({
            "cmd": cmd,
            "args": {"text": "hi"},
            "target": target,
        })
    }

    fn resolved_target_of(out: &super::HandlerOutput) -> Option<String> {
        out[0]
            .0
            .payload
            .get("resolved_target")
            .and_then(|v| v.as_str())
            .map(str::to_string)
    }

    fn delivered_to_of(out: &super::HandlerOutput) -> Option<usize> {
        out[0]
            .0
            .payload
            .get("delivered_to")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
    }

    #[tokio::test]
    async fn a_scoped_open_requires_recent_person_input_unless_a_window_is_named() {
        use std::time::{Duration, Instant};

        // A shared open is scoped too: the page it opens can change records in the person's name.
        for (scope, shared) in [(serde_json::json!({"scope": "row", "workspace_id": "w"}), false),
            (serde_json::json!({"scope": "all"}), false), (serde_json::json!({"scope": "none"}), true)] {
            let open = |scope: serde_json::Value, target: Option<&str>| serde_json::json!({
                "cmd": "docs", "args": {"workspace": "w", "path": "/site/index.html", "direct": scope, "shared": shared},
                "target": target,
            });
            let clients = Clients::new();
            let window = |host: &str| clients.register(
                "c", "0.7.0", 4, "fe".into(), Some(host.into()), Some(host.into()), Some(format!("fe@{host}")),
            );
            let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
            let out = handle_fe_command_send(1, open(scope.clone(), None), &tx, &clients).await.unwrap();
            assert!(out[0].0.payload["error"].as_str().unwrap().contains("--fe"), "no window is refused too");
            assert!(rx.try_recv().is_err());
            let desk = window("desk");
            for age in [None, Some(Duration::from_secs(30 * 60 + 1))] {
                if let Some(age) = age {
                    clients.inner.lock().unwrap().report(desk.serial(), Instant::now() - age);
                }
                let out = handle_fe_command_send(1, open(scope.clone(), None), &tx, &clients).await.unwrap();
                let error = out[0].0.payload["error"].as_str().expect("refused");
                assert!(error.contains("30 minutes") && error.contains("--fe"), "{error}");
                assert!(rx.try_recv().is_err(), "a scoped open must publish nothing");
            }
            let out = handle_fe_command_send(1, open(scope.clone(), Some("fe@desk")), &tx, &clients).await.unwrap();
            assert_eq!(delivered_to_of(&out), Some(1), "an explicit window needs no recent input");
            assert_eq!(rx.try_recv().unwrap().target_serial, None);

            clients.inner.lock().unwrap().report(desk.serial(), Instant::now() - Duration::from_secs(29 * 60));
            let out = handle_fe_command_send(1, open(scope.clone(), None), &tx, &clients).await.unwrap();
            assert_eq!(delivered_to_of(&out), Some(1));
            assert_eq!(rx.try_recv().unwrap().target_serial, Some(desk.serial()));

            clients.inner.lock().unwrap().report(desk.serial(), Instant::now() - Duration::from_secs(3600));
            let ordinary = serde_json::json!({"cmd": "docs", "args": {"workspace": "w", "path": "/site/index.html",
                "direct": {"scope": "none"}, "shared": false}, "target": null});
            let out = handle_fe_command_send(1, ordinary, &tx, &clients).await.unwrap();
            assert_eq!(delivered_to_of(&out), Some(1), "an ordinary open keeps its routing");
            assert_eq!(rx.try_recv().unwrap().target_serial, Some(desk.serial()));

            clients.touch_person_input(desk.serial());
            let laptop = window("laptop");
            clients.touch_person_input(laptop.serial());
            drop(laptop);
            let out = handle_fe_command_send(1, open(scope, None), &tx, &clients).await.unwrap();
            assert_eq!(delivered_to_of(&out), Some(0));
            assert_eq!(out[0].0.payload["away"], "laptop");
            assert!(rx.try_recv().is_err(), "never fall back from an away window");
        }
    }

    /// Two connections share one handle (a relaunched frontend whose
    /// predecessor has not been reaped yet) and one of them is active.
    /// Delivery is by SERIAL, so exactly one connection acts — and
    /// `delivered_to` must say 1, not the handle's population. Counting
    /// handles here would over-report an exclusive delivery.
    #[tokio::test]
    async fn untargeted_send_counts_the_exclusive_connection_not_the_shared_handle() {
        let clients = Clients::new();
        let stale = clients.register("c-stale", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        let active = clients.register("c-active", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.touch_person_input(active.serial());

        let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
        let out = handle_fe_command_send(1, req_json("notify", None), &tx, &clients)
            .await
            .expect("handler ok");
        assert_eq!(resolved_target_of(&out).as_deref(), Some("fe@host-a"));
        assert_eq!(
            delivered_to_of(&out),
            Some(1),
            "delivery is by serial: one connection acts even though two share the handle"
        );

        let evt = rx.try_recv().expect("exactly one evt published");
        assert_eq!(
            evt.target_serial,
            Some(active.serial()),
            "the ACTIVE connection's serial, not the stale one sharing its handle"
        );
        assert_ne!(active.serial(), stale.serial(), "two distinct connections");
    }

    /// A preview goes to every window: a window holding an old connection beside its redial is one window, so
    /// `delivered_to` says 2 for two windows, not 3 for three connections.
    #[tokio::test]
    async fn a_broadcast_counts_windows_not_connections() {
        let clients = Clients::new();
        let fe = |id: &str, host: &str, instance: &str, name: &str| {
            clients.register(id, "0.6.0", 1, "fe".to_string(), Some(host.into()), Some(instance.into()), Some(name.into()))
        };
        let _old = fe("c-old", "host-a", "inst-a", "fe@host-a");
        let _redial = fe("c-redial", "host-a", "inst-a", "fe@host-a");
        let _other = fe("c-other", "host-b", "inst-b", "fe@host-b");
        let _bare = clients.register("c-bare", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-c".into()));

        let (tx, _rx) = broadcast::channel::<FeCommandEvt>(8);
        let out = handle_fe_command_send(1, req_json("preview", None), &tx, &clients).await.expect("handler ok");
        assert_eq!(delivered_to_of(&out), Some(3), "two named windows and one connection of no window");
    }

    /// No `target` on the wire + an active client registered → the daemon
    /// resolves delivery to that client's CONNECTION EXCLUSIVELY
    /// (`target_serial`, design point B) — not merely its handle, which a
    /// second connection could share.
    #[tokio::test]
    async fn untargeted_send_with_an_active_client_delivers_to_it_only() {
        let clients = Clients::new();
        let active = clients.register("c-active", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        let _idle = clients.register("c-idle", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-b".into()));
        clients.touch_person_input(active.serial());

        let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
        let out = handle_fe_command_send(1, req_json("notify", None), &tx, &clients)
            .await
            .expect("handler ok");
        assert_eq!(resolved_target_of(&out).as_deref(), Some("fe@host-a"));
        assert_eq!(
            delivered_to_of(&out),
            Some(1),
            "exclusive delivery to the resolved handle -> exactly one attached frontend"
        );

        let evt = rx.try_recv().expect("exactly one evt published");
        assert_eq!(
            evt.target.as_deref(),
            Some("fe@host-a"),
            "resolves to the active frontend, not a broadcast"
        );
        assert_eq!(
            evt.target_serial,
            Some(active.serial()),
            "exclusive delivery is by SERIAL, not merely the handle string"
        );
        assert!(rx.try_recv().is_err(), "only one evt published");
    }

    /// With no window used since it connected, an untargeted send still reaches exactly one frontend, the one that
    /// connected last: nothing broadcasts to every window.
    #[tokio::test]
    async fn untargeted_send_with_no_window_used_goes_to_the_one_that_connected_last() {
        let clients = Clients::new();
        // Registered but never touched by a person -> no active frontend.
        let _idle_a = clients.register("c-idle-a", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        let idle_b = clients.register("c-idle-b", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-b".into()));

        let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
        let out = handle_fe_command_send(1, req_json("notify", None), &tx, &clients)
            .await
            .expect("handler ok");
        assert_eq!(resolved_target_of(&out).as_deref(), Some("fe@host-b"));
        assert_eq!(delivered_to_of(&out), Some(1), "one window, never every window");

        let evt = rx.try_recv().expect("exactly one evt published");
        assert_eq!(evt.target.as_deref(), Some("fe@host-b"));
        assert_eq!(evt.target_serial, Some(idle_b.serial()));
    }

    /// An explicit `--fe <handle>` target is never overridden by the
    /// active-frontend resolution, even when a different client is active,
    /// and stays a handle-matched broadcast (`target_serial` unset).
    ///
    /// This is the exact shape of the 2026-09-09 field incident: no
    /// attached connection has the handle "fe@host-explicit" (only
    /// "fe@host-a" is registered), yet the ack was `ok:true` regardless —
    /// `delivered_to == Some(0)` is the fix, the ground truth the old ack
    /// could not report.
    #[tokio::test]
    async fn explicit_target_is_never_overridden_by_active_resolution() {
        let clients = Clients::new();
        let active = clients.register("c-active", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.touch_person_input(active.serial());

        let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
        let out = handle_fe_command_send(1, req_json("notify", Some("fe@host-explicit")), &tx, &clients)
            .await
            .expect("handler ok");
        assert_eq!(resolved_target_of(&out).as_deref(), Some("fe@host-explicit"));
        assert_eq!(
            delivered_to_of(&out),
            Some(0),
            "ok:true but delivered to nobody -- the bug this field fixes"
        );

        let evt = rx.try_recv().expect("exactly one evt published");
        assert_eq!(evt.target.as_deref(), Some("fe@host-explicit"));
        assert!(evt.target_serial.is_none(), "explicit --fe stays a handle-matched broadcast");
    }

    /// The happy-path mirror of the case above: an explicit `--fe <handle>`
    /// that IS attached counts as delivered.
    #[tokio::test]
    async fn explicit_target_that_is_attached_delivers_to_it() {
        let clients = Clients::new();
        let _target = clients.register("c-target", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-target".into()));

        let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
        let out = handle_fe_command_send(1, req_json("notify", Some("fe@host-target")), &tx, &clients)
            .await
            .expect("handler ok");
        assert_eq!(resolved_target_of(&out).as_deref(), Some("fe@host-target"));
        assert_eq!(delivered_to_of(&out), Some(1));

        let evt = rx.try_recv().expect("exactly one evt published");
        assert_eq!(evt.target.as_deref(), Some("fe@host-target"));
    }

    /// Design point E: an untargeted `relaunch` with NO active frontend
    /// publishes NOTHING — a command nobody could safely act on anyway
    /// (every FE refuses an undirected relaunch) — and the ack's
    /// `resolved_target` is `None` so `sot-fe` can fail visibly instead of
    /// reporting success for a no-op. `delivered_to` says the same thing
    /// numerically: `Some(0)`, since nothing was published.
    #[tokio::test]
    async fn untargeted_relaunch_with_no_active_frontend_publishes_nothing() {
        let clients = Clients::new();
        let _idle = clients.register("c-idle", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));

        let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
        let out = handle_fe_command_send(1, req_json("relaunch", None), &tx, &clients)
            .await
            .expect("handler ok");
        assert_eq!(resolved_target_of(&out), None);
        assert_eq!(delivered_to_of(&out), Some(0), "nothing was published, so nothing was delivered");
        assert!(
            rx.try_recv().is_err(),
            "an unresolved relaunch must not publish ANYTHING, not even an untargeted broadcast"
        );
    }

    /// A browser open while the window a person used last is away publishes NOTHING, though another window is live
    /// and was used before it, and the ack names the away window's computer (the maintainer, 2026-10-31: pages piled
    /// up on a computer he had left).
    #[tokio::test]
    async fn a_browser_open_while_the_window_used_last_is_away_publishes_nothing() {
        let clients = Clients::new();
        let fe = |host: &str| {
            let name = Some(format!("fe@{host}"));
            clients.register("c", "0.7.0", 4, "fe".to_string(), Some(host.into()), Some(format!("i-{host}")), name)
        };
        let left = fe("host-left");
        clients.touch_person_input(left.serial());
        let laptop = fe("host-laptop");
        clients.touch_person_input(laptop.serial());
        drop(laptop);

        let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
        let docs = serde_json::json!({"cmd": "docs", "args": {"workspace": "w", "path": "/x/index.html"}});
        let out = handle_fe_command_send(1, docs, &tx, &clients).await.expect("handler ok");
        assert_eq!(resolved_target_of(&out), None);
        assert_eq!(delivered_to_of(&out), Some(0), "nothing was published");
        assert_eq!(out[0].0.payload.get("away").and_then(|v| v.as_str()), Some("host-laptop"), "names the computer");
        assert!(rx.try_recv().is_err(), "no window opens it, the one left earlier included");
    }

    /// A relaunch WITH an active frontend behaves like any other verb:
    /// exclusive delivery by serial, `resolved_target` names the winner.
    #[tokio::test]
    async fn untargeted_relaunch_with_an_active_frontend_delivers_to_it_only() {
        let clients = Clients::new();
        let active = clients.register("c-active", "0.6.0", 1, "fe".to_string(), None, None, Some("fe@host-a".into()));
        clients.touch_person_input(active.serial());

        let (tx, mut rx) = broadcast::channel::<FeCommandEvt>(8);
        let out = handle_fe_command_send(1, req_json("relaunch", None), &tx, &clients)
            .await
            .expect("handler ok");
        assert_eq!(resolved_target_of(&out).as_deref(), Some("fe@host-a"));
        assert_eq!(delivered_to_of(&out), Some(1));

        let evt = rx.try_recv().expect("exactly one evt published");
        assert_eq!(evt.target_serial, Some(active.serial()));
    }
}

/// ADR 0049 `## User isolation`, the detector per declared host: the state a hello finds, what
/// `admit_account` answers and the state after; the first account is still served after another account was refused
/// and after its own connection is gone, a refusal changes no record, and connections already registered for the host
/// stay registered.
#[test]
fn host_account_table() {
    let clients = Clients::new();
    let state = |host: &str| clients.inner.lock().unwrap().hosts.get(host).cloned();
    let conflict = |host: &str| Some(OsUserConflict { host: host.into() });
    // Absent: the first account is served and remembered.
    let live = clients.register("client", "0.6.0", 3, "cli".to_string(), Some("X".into()), None, None);
    clients.admit_account("X", "a").expect("absent -> served");
    assert_eq!(state("X").as_deref(), Some("a"));
    // The same account is served again; another host's account is that host's own first.
    clients.admit_account("X", "a").expect("same account");
    clients.admit_account("Y", "b").expect("another host");
    assert_eq!((state("X").as_deref(), state("Y").as_deref()), (Some("a"), Some("b")));
    // Another account: refused, the record unchanged, the live connection still registered.
    assert_eq!(clients.admit_account("X", "b").err(), conflict("X"));
    assert_eq!(state("X").as_deref(), Some("a"));
    assert_eq!(clients.count(), 1, "a refused hello leaves the roster alone");
    drop(live);
    // After the refusal and with nobody connected: the first account is served, every other refused.
    clients.admit_account("X", "a").expect("one stray hello never locks out the first account");
    for user in ["b", "c"] {
        assert_eq!(clients.admit_account("X", user).err(), conflict("X"), "{user}");
    }
    // Y's first account still counts with nobody connected: alternating logins are caught.
    assert_eq!(clients.admit_account("Y", "a").err(), conflict("Y"));
    assert_eq!(state("Y").as_deref(), Some("b"));
}
