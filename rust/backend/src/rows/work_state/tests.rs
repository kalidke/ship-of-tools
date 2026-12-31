//! Tests of work-state: the reduction, who may write what, the one write through the registry lock, the read-clear and
//! the one read.

use super::*;
use serde_json::json;
use std::path::PathBuf;

const NOW: &str = "2026-10-21T00:00:00Z";

fn entry(v: Value) -> Map<String, Value> {
    v.as_object().expect("an object").clone()
}

/// `event` applied to `facts`; the entry after it, and whether it was to be written.
fn after(facts: Value, event: Event) -> (Map<String, Value>, bool) {
    let mut e = entry(facts);
    let write = apply_event(&mut e, &event, NOW).expect("not refused");
    (e, write)
}

fn shows(e: &Map<String, Value>) -> (&str, &str) {
    (e["state"].as_str().unwrap_or("?"), e["summary"].as_str().unwrap_or("?"))
}

fn declare(d: Declaration, text: &str) -> Event {
    Event::Declare(d, Some(text.to_string()))
}

/// The precedence: a dialog, then a question while no turn runs, then a turn, a wait, done, idle; each with its summary.
#[test]
fn the_reduction_follows_the_precedence() {
    let cases = [
        (json!({"dialog": "d", "question": "q", "floor": "user", "waiting": "w", "done": true, "note": "n"}), ("blocked", "d")),
        (json!({"question": "q", "waiting": "w", "done": true, "note": "n"}), ("blocked", "q")),
        (json!({"question": "q", "floor": "user", "note": "n"}), ("working", "n")),
        (json!({"floor": "machine", "waiting": "w", "note": "n"}), ("working", "n")),
        (json!({"waiting": "w", "done": true, "note": "n"}), ("waiting", "w")),
        (json!({"done": true, "note": "n"}), ("done", "n")),
        (json!({"note": "n"}), ("idle", "n")),
        (json!({}), ("idle", "")),
    ];
    for (facts, want) in cases {
        let mut e = entry(facts.clone());
        reduce(&mut e);
        assert_eq!(shows(&e), want, "{facts}");
    }
}

/// `blocked` keeps a wait, `waiting` clears a question, `working`, `idle` and `done` clear both; a question's or a
/// wait's text supersedes the older line.
#[test]
fn declarations_set_and_clear_their_facts() {
    let (e, _) = after(json!({"waiting": "job", "note": "old"}), declare(Declaration::Blocked, "which?"));
    assert_eq!((e["question"].as_str(), e["waiting"].as_str(), e.get("note")), (Some("which?"), Some("job"), None));
    assert_eq!(shows(&e), ("blocked", "which?"));
    let (e, _) = after(json!({"question": "which?"}), declare(Declaration::Waiting, "job"));
    assert!(e.get("question").is_none());
    assert_eq!(shows(&e), ("waiting", "job"));
    for d in [Declaration::Working, Declaration::Idle, Declaration::Done] {
        let (e, _) = after(json!({"question": "q", "waiting": "w"}), declare(d, "line"));
        assert!(e.get("question").is_none() && e.get("waiting").is_none(), "{d:?}");
        assert_eq!(e["note"].as_str(), Some("line"));
    }
    let (e, _) = after(json!({"done": true, "note": "kept"}), Event::Declare(Declaration::Working, None));
    assert!(e.get("done").is_none());
    assert_eq!(shows(&e), ("idle", "kept"), "no text keeps the last line");
    let (e, _) = after(json!({"note": "gone"}), declare(Declaration::Idle, ""));
    assert_eq!(shows(&e), ("idle", ""), "an empty text clears it");
}

/// A question or a wait with no text of its own is refused, and so is a dialog with no text; with its own text kept,
/// a textless `blocked` is accepted.
#[test]
fn a_textless_question_wait_or_dialog_is_refused() {
    for d in [Declaration::Blocked, Declaration::Waiting] {
        for text in [None, Some(String::new())] {
            let mut e = entry(json!({"floor": "user", "question": "\n"}));
            if d == Declaration::Waiting {
                e.insert("waiting".into(), json!(""));
            }
            let before = e.clone();
            assert_eq!(apply_event(&mut e, &Event::Declare(d, text), NOW), Err(Refused), "{d:?}");
            assert_eq!(e, before, "a refusal changes nothing");
        }
    }
    assert_eq!(apply_event(&mut entry(json!({})), &Event::Dialog(String::new()), NOW), Err(Refused));
    let (e, _) = after(json!({"question": "still open"}), Event::Declare(Declaration::Blocked, None));
    assert_eq!(shows(&e), ("blocked", "still open"));
}

/// A person's prompt reads a result and leaves a standing question; a machine's clears nothing; either ends a dialog.
#[test]
fn a_prompt_sets_the_floor_and_a_persons_reads() {
    let facts = json!({"question": "q", "done": true, "dialog": "d"});
    let (e, _) = after(facts.clone(), Event::Prompt(Origin::User));
    assert_eq!((e["floor"].as_str(), e["question"].as_str(), e.get("done"), e.get("dialog")), (Some("user"), Some("q"), None, None));
    let (e, _) = after(facts, Event::Prompt(Origin::Machine));
    assert_eq!((e["floor"].as_str(), e["question"].as_str(), e.get("dialog")), (Some("machine"), Some("q"), None));
    assert_eq!(shows(&e).0, "working");
}

/// A question stands through a typed prompt and the turn it starts: the row shows working while the turn runs, and when
/// the turn ends with neither a marker nor a stamp the question is as it was, red again, for a plain reply, for two
/// prompts in a row, and for an interrupt. Only the session's own act, a stamp or a marker (which stamps), ends it.
#[test]
fn a_question_stands_through_a_typed_prompt_and_its_turn() {
    let asked = "Merge? Options: (a) yes; (b) no. Recommend (a). Page: /p/q.html";
    let blocked = json!({"question": asked, "state": "blocked"});
    let (e, _) = after(blocked.clone(), Event::Prompt(Origin::User));
    assert_eq!(shows(&e).0, "working", "while the turn runs");
    let (e, _) = after(Value::Object(e), Event::Stop);
    assert_eq!((shows(&e), e.get("done")), (("blocked", asked), None), "a plain reply: no marker, no stamp");
    let (e, _) = after(Value::Object(e), Event::Prompt(Origin::User));
    let (e, _) = after(Value::Object(e), Event::Stop);
    assert_eq!(shows(&e), ("blocked", asked), "two typed prompts in a row");
    let (e, _) = after(Value::Object(e), Event::Prompt(Origin::User));
    let (e, _) = after(Value::Object(e), Event::Interrupt);
    assert_eq!(shows(&e), ("blocked", asked), "an interrupted turn");
    // The session's own acts end it: a stamp during the turn, a closing SITREP (a done stamp) or a new question line.
    let newer = "New? Options: (a) x; (b) y. Recommend (a).";
    for (act, want) in [
        (declare(Declaration::Working, "on it"), ("done", "on it")),
        (declare(Declaration::Done, "closed"), ("done", "closed")),
        (declare(Declaration::Blocked, newer), ("blocked", newer)),
    ] {
        let (e, _) = after(blocked.clone(), Event::Prompt(Origin::User));
        let (e, _) = after(Value::Object(e), act);
        let (e, _) = after(Value::Object(e), Event::Stop);
        assert_eq!(shows(&e), want);
    }
}

/// A question's end by the answer that proves it is one (the daemon typed a card's answer, or Claude Code's question dialog
/// was answered): gone when it still is the question that was answered, left alone when the session replaced it, when
/// none stands, or when the answer names no text; a machine's or a person's prompt after it changes nothing of that.
#[test]
fn an_answered_question_goes_only_if_it_still_stands() {
    let (e, write) = after(json!({"question": "q", "state": "blocked"}), Event::Answered("q".into()));
    assert!(write);
    assert_eq!((e.get("question"), shows(&e).0), (None, "idle"));
    let (e, write) = after(json!({"question": "q", "floor": "user"}), Event::Answered("q".into()));
    assert!(write);
    assert_eq!((e.get("question"), shows(&e).0), (None, "working"), "the turn the answer started goes on");
    let (e, write) = after(json!({"question": "newer", "state": "blocked"}), Event::Answered("q".into()));
    assert_eq!((write, e["question"].as_str()), (false, Some("newer")), "a replaced question stands");
    let again = "q Options: (a) yes; (b) no. Recommend (b). Page: /project/other.html";
    let (e, write) = after(json!({"question": again, "state": "blocked"}), Event::Answered("q Options: (a) yes; (b) no. Recommend (a).".into()));
    assert_eq!((write, e.get("question")), (true, None), "the same question asked again, with another recommendation and page, is ended");
    let (_, write) = after(json!({"note": "n"}), Event::Answered("q".into()));
    assert!(!write, "no question stands");
    // A dialog's answer carries the dialog's own question: it never ends a card the session stamped, whether the dialog's
    // question was refused, empty or a second dialog's.
    let (e, write) = after(json!({"question": "the card", "floor": "user"}), Event::Answered("the dialog".into()));
    assert_eq!((write, e["question"].as_str()), (false, Some("the card")));
    let (e, write) = after(json!({"question": "the card", "floor": "user"}), Event::Answered(String::new()));
    assert_eq!((write, e["question"].as_str()), (false, Some("the card")), "an answer with no text ends nothing");
    // The waiting and the done facts are the session's and the person's looks, not the answer's.
    let (e, _) = after(json!({"question": "q", "waiting": "w", "note": "n"}), Event::Answered("q".into()));
    assert_eq!(e["waiting"].as_str(), Some("w"));
}

/// The daemon's own write names the computer whose entry it is: a same-named entry of another host is untouched.
#[test]
fn the_daemons_answered_write_touches_only_an_entry_of_its_host() {
    let home = Home::with(json!({
        "h": {"host": "host-4", "state": "blocked", "question": "q", "summary": "q"},
        "g": {"host": "hostB", "state": "blocked", "question": "q", "summary": "q"},
    }));
    let ended = Event::Answered("q".into());
    assert_eq!(write_event_on_host("g", "host-4", &ended, Duration::from_secs(1)), Ok(Stamped::NoEntry));
    assert_eq!(home.agent("g")["question"].as_str(), Some("q"), "another host's entry stands");
    assert_eq!(write_event_on_host("h", "host-4", &ended, Duration::from_secs(1)), Ok(Stamped::Written));
    assert_eq!(home.agent("h").get("question"), None);
}

/// The floor names who started the running turn: a machine's prompt while it is `user` (a notification Claude Code queued
/// into a person's running turn) keeps it, and clears no fact; with no floor it sets `machine`; a person's prompt takes
/// a machine's turn.
#[test]
fn a_machine_prompt_leaves_a_persons_turn_a_persons() {
    let facts = json!({"floor": "user", "question": "q", "waiting": "w", "done": true, "dialog": "d"});
    let (e, write) = after(facts, Event::Prompt(Origin::Machine));
    assert!(write, "the prompt still restamps the row");
    assert_eq!(
        (e["floor"].as_str(), e["question"].as_str(), e["waiting"].as_str(), e.get("done"), e.get("dialog")),
        (Some("user"), Some("q"), Some("w"), Some(&json!(true)), None),
    );
    assert_eq!(e["status_at"].as_str(), Some(NOW));
    let (e, _) = after(json!({"waiting": "w"}), Event::Prompt(Origin::Machine));
    assert_eq!(e["floor"].as_str(), Some("machine"), "no floor: a machine's prompt starts a machine's turn");
    let (e, _) = after(json!({"floor": "machine"}), Event::Prompt(Origin::User));
    assert_eq!(e["floor"].as_str(), Some("user"), "a person's prompt takes over a machine's turn");
    let (e, _) = after(json!({"floor": "machine"}), Event::Prompt(Origin::Machine));
    assert_eq!(e["floor"].as_str(), Some("machine"));
}

/// The correction of the running turn's origin sets `machine` over a `user` floor and clears nothing but a dialog.
#[test]
fn a_machine_turn_takes_the_floor_from_a_persons() {
    let (e, _) = after(json!({"floor": "user", "question": "q", "done": true, "dialog": "d"}), Event::MachineTurn);
    assert_eq!((e["floor"].as_str(), e["question"].as_str(), e.get("done"), e.get("dialog")), (Some("machine"), Some("q"), Some(&json!(true)), None));
    let (e, _) = after(json!({}), Event::MachineTurn);
    assert_eq!(e["floor"].as_str(), Some("machine"));
}

/// A stop leaves `done` only after a person's turn with nothing pending, and takes the floor, the wake's mark and any
/// dialog with it.
#[test]
fn a_stop_ends_the_turn() {
    let (e, _) = after(json!({"floor": "user", "stop_at": "t", "dialog": "d"}), Event::Stop);
    assert_eq!((e.get("floor"), e.get("stop_at"), e.get("dialog"), e.get("done")), (None, None, None, Some(&json!(true))));
    for pending in [json!({"floor": "user", "question": "q"}), json!({"floor": "user", "waiting": "w"}), json!({"floor": "machine"})] {
        let (e, _) = after(pending.clone(), Event::Stop);
        assert!(e.get("done").is_none(), "{pending}");
    }
}

/// Every write but a tick and a read restamps the row's time and drops the legacy keys.
#[test]
fn a_write_restamps_and_drops_legacy_keys() {
    let (e, write) = after(json!({"turn_origin": "x", "sticky": true, "sticky_at": "t"}), Event::Resumed);
    assert!(write);
    assert_eq!((e["status_at"].as_str(), e["last_seen"].as_str()), (Some(NOW), Some(NOW)));
    assert!(e.get("turn_origin").is_none() && e.get("sticky").is_none() && e.get("sticky_at").is_none());
}

/// The heartbeat restamps a running turn's time and sets no fact; with no turn it writes nothing.
#[test]
fn a_tick_restamps_only_a_running_turn() {
    let (e, write) = after(json!({"floor": "user", "state": "working", "status_at": "old"}), Event::Tick);
    assert!(write);
    assert_eq!((e["status_at"].as_str(), e["state"].as_str()), (Some(NOW), Some("working")));
    assert_eq!(e["last_seen"].as_str(), Some(NOW), "a running turn's tick keeps its handle live");
    let (e, write) = after(json!({"state": "idle", "status_at": "old", "last_seen": "old"}), Event::Tick);
    assert!(!write);
    assert_eq!((e["status_at"].as_str(), e["last_seen"].as_str()), (Some("old"), Some("old")));
}

/// A person's read clears `done`, shows what the other facts say, and restamps nothing; with no `done`, nothing.
#[test]
fn a_read_clears_done_and_restamps_nothing() {
    let (e, write) = after(json!({"state": "done", "done": true, "summary": "s", "status_at": "old", "last_seen": "old"}), Event::Read);
    assert!(write);
    assert_eq!((e["state"].as_str(), e["summary"].as_str(), e["status_at"].as_str()), (Some("idle"), Some("s"), Some("old")));
    assert_eq!(e["last_seen"].as_str(), Some("old"), "a person's look is not the session's liveness");
    let (e, _) = after(json!({"state": "waiting", "waiting": "job", "done": true}), Event::Read);
    assert_eq!((e["state"].as_str(), e.get("done")), (Some("waiting"), None), "a wait still outranks");
    let (_, write) = after(json!({"state": "idle"}), Event::Read);
    assert!(!write);
}

/// A registry under a temporary comm home, named by `SOT_COMM_HOME` while the guards live; the host is `host-4`. Fields
/// drop in the order written, so the variables are put back and the folder removed before the lock is let go.
struct Home {
    _env: [crate::paths::EnvGuard; 2],
    dir: tempfile::TempDir,
    _serial: std::sync::MutexGuard<'static, ()>,
    /// The registry turn alone: these writes wait 1 s (`comm::registry::lock::TURN_TESTS`).
    _turn: std::sync::RwLockWriteGuard<'static, ()>,
}

impl Home {
    fn with(agents: Value) -> Home {
        let serial = crate::paths::ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let turn = crate::comm::registry::lock::TURN_TESTS.write().unwrap_or_else(|e| e.into_inner());
        let env = ["SOT_COMM_HOME", "SOT_SELF_HOST"].map(crate::paths::EnvGuard::capture);
        let dir = tempfile::tempdir().expect("tempdir");
        std::env::set_var("SOT_COMM_HOME", dir.path());
        std::env::set_var("SOT_SELF_HOST", "host-4");
        std::fs::write(dir.path().join("registry.json"), json!({ "agents": agents }).to_string()).expect("registry");
        Home { _serial: serial, _turn: turn, _env: env, dir }
    }

    fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.dir.path().join("registry.json")).expect("registry")
    }

    fn agent(&self, h: &str) -> Value {
        serde_json::from_slice::<Value>(&self.bytes()).expect("json")["agents"][h].clone()
    }
}

/// The one write: a missing entry is nothing to stamp, a stamp lands under the lock, a refusal writes nothing.
#[test]
fn a_stamp_writes_one_entry_under_the_lock() {
    let home = Home::with(json!({"h": {"host": "host-4", "state": "idle"}}));
    assert_eq!(write_event("absent", &Event::Stop, Duration::from_secs(1)), Ok(Stamped::NoEntry));
    assert_eq!(write_event("h", &Event::Prompt(Origin::User), Duration::from_secs(1)), Ok(Stamped::Written));
    assert_eq!(home.agent("h")["state"], "working");
    let before = home.bytes();
    assert_eq!(write_event("h", &Event::Declare(Declaration::Waiting, None), Duration::from_secs(1)), Err(StampError::Refused));
    assert_eq!(home.bytes(), before);
}

/// The question is a fact of the registry file and nothing the daemon holds: a typed prompt over it, then a turn's end
/// through writes that each read the file afresh (a daemon restarted between them reads the same file), leaves it standing.
#[test]
fn a_standing_question_survives_a_prompt_and_a_stop_written_by_separate_processes() {
    let home = Home::with(json!({"h": {"host": "host-4", "state": "blocked", "question": "q?", "summary": "q?"}}));
    assert_eq!(write_event("h", &Event::Prompt(Origin::User), Duration::from_secs(1)), Ok(Stamped::Written));
    assert_eq!((home.agent("h")["state"].as_str(), home.agent("h")["question"].as_str()), (Some("working"), Some("q?")));
    assert_eq!(write_event("h", &Event::Stop, Duration::from_secs(1)), Ok(Stamped::Written));
    let e = home.agent("h");
    assert_eq!((e["state"].as_str(), e["summary"].as_str(), e["question"].as_str()), (Some("blocked"), Some("q?"), Some("q?")));
}

/// A held lock fails closed: nothing written, and the reason names the lock.
#[test]
fn a_held_lock_writes_nothing() {
    let home = Home::with(json!({"h": {"host": "host-4", "state": "idle"}}));
    std::fs::write(home.dir.path().join(".registry.lock"), "someone:-:-:-:1:-\n").expect("lock");
    let before = home.bytes();
    assert!(matches!(write_event("h", &Event::Stop, Duration::from_millis(100)), Err(StampError::Registry(EditError::Locked(_)))));
    assert_eq!(home.bytes(), before);
}

/// A home is undone before its lock is let go: whoever takes the lock next finds the variables put back and the folder
/// gone, so nothing it sets is overwritten and no folder it is handed is removed under it. The next holder spins on the
/// lock from before the drop, so it holds the lock the moment the home lets it go.
#[test]
fn a_home_is_undone_before_its_lock_is_let_go() {
    let home = Home::with(json!({}));
    let folder = home.dir.path().to_path_buf();
    let spinning = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let next = std::thread::spawn({
        let (spinning, folder) = (spinning.clone(), folder.clone());
        move || {
            spinning.store(true, std::sync::atomic::Ordering::SeqCst);
            let _serial = loop {
                match crate::paths::ENV_TEST_LOCK.try_lock() {
                    Ok(serial) => break serial,
                    Err(std::sync::TryLockError::Poisoned(p)) => break p.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) => std::hint::spin_loop(),
                }
            };
            (folder.exists(), std::env::var_os("SOT_COMM_HOME"))
        }
    });
    while !spinning.load(std::sync::atomic::Ordering::SeqCst) {
        std::hint::spin_loop();
    }
    drop(home);
    let (there, named) = next.join().expect("the next holder");
    assert!(!there, "the next holder found the dropped home's folder still there: {}", folder.display());
    assert_ne!(named.as_deref(), Some(folder.as_os_str()), "the next holder found the dropped home's folder named");
}

fn row(label: &str, name: &str, declared: &str) -> Arc<Workspace> {
    let mut ws = Workspace::from_label(label, PathBuf::from("/p"), false, "claude".into(), name.into(), String::new());
    ws.agent_handle = crate::rows::handle::Declared::new(declared);
    Arc::new(ws)
}

#[test]
fn page_states_and_lookup_share_the_windows_handle_and_host_rule() {
    let named = row("old", "moved", "");
    let declared = row("new", "stored", "moved");
    let rows = [named.clone(), declared.clone()];
    let agents = json!({
        "moved": {"host": "HOST-A", "question": "Which? Options: (a) yes. Page: /p/context.html", "state": "blocked"},
        "outside": {"host": "host-a", "state": "waiting"},
        "foreign": {"host": "host-b", "workspace_id": declared.workspace_id},
        "unknown": {"state": "idle"}
    });
    let view = states(&rows, agents.as_object().unwrap(), "host-a", &[]);
    assert_eq!(view.iter().map(|r| r.handle.as_str()).collect::<Vec<_>>(), ["moved", "outside"]);
    assert_eq!(view[0].row, declared.workspace_id);
    assert_eq!(view[1].row, "");
    assert_eq!(shown_of(&named, &rows, Some(&agents), "host-a"), Shown::default());
    assert_eq!(shown_of(&declared, &rows, Some(&agents), "host-a").state, view[0].state);
    let found = crate::rows::handle::row_of_handle(&rows, "moved", Some(&agents), "host-a").unwrap();
    assert_eq!(found.workspace_id, declared.workspace_id);
    assert_eq!(found.page, "/p/context.html");
    assert!(crate::rows::handle::row_of_handle(&rows, "foreign", Some(&agents), "host-a").err().unwrap().contains("host-b"));
    assert!(crate::rows::handle::row_of_handle(&rows, "outside", Some(&agents), "host-a").is_err());
    assert!(states(&rows, &serde_json::Map::new(), "host-a", &[]).is_empty());
}

/// A session blocked on another computer has a card on this daemon's page, naming where it waits and offering nothing
/// this daemon could not deliver (seen in use: blocked 20 hours on a laptop, listed by `comm-list.sh`, with no card).
#[test]
fn a_session_another_computer_declared_reaches_states_with_no_row() {
    let declared = |handle: &str, state: &str, summary: &str| ("host-b".to_string(), sot_protocol::DeclaredSession {
        handle: handle.into(), state: state.into(), summary: summary.into(), status_at: "2026-11-02T00:00:00Z".into(),
        project: None, widget: None, widgets: Vec::new(),
    });
    let agents = json!({"held": {"host": "host-a", "state": "idle", "summary": "the registry's own"}});
    let view = states(&[], agents.as_object().unwrap(), "host-a", &[
        declared("far", "blocked", "Run it? Options: (a) yes; (b) no. Recommend (a). Page: /far/q.html"),
        declared("held", "blocked", "a window's copy of a session this daemon holds"),
        declared("busy", "working", "training"),
    ]);
    assert_eq!(view.iter().map(|r| r.handle.as_str()).collect::<Vec<_>>(), ["busy", "far", "held"]);
    let by = |h: &str| view.iter().find(|r| r.handle == h).expect("its row");
    let far = by("far");
    assert_eq!((far.host.as_str(), far.state.as_str(), far.row.as_str()), ("host-b", "blocked", ""));
    assert_eq!(far.question, "Run it?");
    assert!(far.summary.contains("Run it?") && !far.summary.contains("/far/q.html"), "{}", far.summary);
    assert!(far.options.is_empty() && far.recommend.is_empty() && far.page.is_empty());
    assert_eq!(far.status_at, "2026-11-02T00:00:00Z");
    assert_eq!((by("held").host.as_str(), by("held").state.as_str()), ("host-a", "idle"), "the registry's entry wins");
    assert_eq!(by("busy").question, "", "only a blocked session asks");
}

/// A session another computer declared with a project and widgets carries them on its `states` entry, copied from its
/// declaration; every other entry has none of the keys, and neither has a session of this daemon with no widget (wire
/// guarantee 20).
#[test]
fn a_declared_sessions_project_and_widgets_are_on_its_states_entry_and_the_keys_are_absent_when_none() {
    let project = sot_protocol::ProjectRef { workspace: "ws-1".into(), node: "Atlas".into() };
    let widget = sot_protocol::Widget {
        label: "epoch".into(), ..sot_protocol::Widget::new("", 1_767_225_600, sot_protocol::WidgetForm::Progress { value: 3.0, of: 10.0 })
    };
    let session = |handle: &str, project: Option<sot_protocol::ProjectRef>, widget: Option<sot_protocol::Widget>| {
        ("host-b".to_string(), sot_protocol::DeclaredSession {
            handle: handle.into(), state: "working".into(), summary: String::new(), status_at: String::new(), project,
            widgets: widget.iter().cloned().collect(), widget,
        })
    };
    let agents = json!({"own": {"host": "host-a", "state": "idle", "summary": "the registry's own"}});
    let view = states(&[], agents.as_object().unwrap(), "host-a", &[
        session("placed", Some(project), Some(widget)),
        session("plain", None, None),
    ]);
    let entry = |h: &str| serde_json::to_value(view.iter().find(|r| r.handle == h).expect("its row")).unwrap();
    let placed = entry("placed");
    assert_eq!(placed["project"], json!({"workspace": "ws-1", "node": "Atlas"}));
    assert_eq!(placed["widget"], json!({"form": "progress", "label": "epoch", "at": 1_767_225_600u64, "value": 3.0, "of": 10.0}));
    assert_eq!(placed["widgets"], json!([placed["widget"]]));
    for handle in ["plain", "own"] {
        let none = entry(handle);
        assert!(["project", "widget", "widgets"].iter().all(|key| none.get(key).is_none()), "{handle}: {none}");
    }
}

/// A session of this daemon has the project its row keeps, on its `states` entry and from `project_of`, and none where
/// its row has none or it has no row (wire guarantee 20, rows' contract, Identity).
#[test]
fn a_session_of_this_daemon_has_the_project_its_row_keeps() {
    let project = sot_protocol::ProjectRef { workspace: "ws-1".into(), node: "Atlas".into() };
    let placed = row("placed-row", "placed", "");
    let plain = row("plain-row", "plain", "");
    let rows = [placed.clone(), plain.clone()];
    assert!(placed.project().is_none() && project_of(Some(&plain)).is_none() && project_of(None).is_none());
    *placed.project.lock().unwrap() = Some(project.clone());
    assert_eq!(project_of(Some(&placed)), Some(project));
    let agents = json!({"placed": {"host": "host-a", "state": "idle"}, "plain": {"host": "host-a", "state": "idle"}, "rowless": {"host": "host-a", "state": "idle"}});
    let view = states(&rows, agents.as_object().unwrap(), "host-a", &[]);
    let entry = |h: &str| serde_json::to_value(view.iter().find(|r| r.handle == h).expect("its row")).unwrap();
    assert_eq!(entry("placed")["project"], json!({"workspace": "ws-1", "node": "Atlas"}));
    for handle in ["plain", "rowless"] {
        assert!(entry(handle).get("project").is_none(), "{handle}: {}", entry(handle));
    }
}

/// Only a question's `Page:` reaches the page channel: a clause on a done or waiting stamp's summary is left out of the
/// summary and offers nothing, in the states and in the open verb's lookup (the maintainer, 2026-12-01: the Queue is for
/// decisions).
#[test]
fn a_page_on_a_done_or_waiting_stamp_offers_nothing_and_a_questions_still_does() {
    let done = row("done", "landed", "");
    let waiting = row("wait", "gating", "");
    let asked_row = row("ask", "asked", "");
    let rows = [done.clone(), waiting.clone(), asked_row.clone()];
    let agents = json!({
        "landed": {"host": "host-a", "state": "done", "summary": "The fix landed. Page: /p/report.html."},
        "gating": {"host": "host-a", "state": "waiting", "summary": "gate running Page: /p/gate.html"},
        "plain": {"host": "host-a", "state": "idle", "summary": "nothing offered"},
        "asked": {"host": "host-a", "state": "blocked", "question": "Merge? Options: (a) yes; (b) no. Page: /p/q.html",
                  "summary": "Merge? Options: (a) yes; (b) no. Page: /p/q.html"}
    });
    let view = states(&rows, agents.as_object().unwrap(), "host-a", &[]);
    let by = |h: &str| view.iter().find(|r| r.handle == h).expect("its row");
    assert_eq!((by("landed").page.as_str(), by("landed").summary.as_str()), ("", "The fix landed."));
    assert_eq!((by("gating").page.as_str(), by("gating").summary.as_str()), ("", "gate running"));
    assert_eq!((by("plain").page.as_str(), by("plain").summary.as_str()), ("", "nothing offered"));
    assert_eq!(by("asked").page, "/p/q.html");
    for handle in ["landed", "gating"] {
        let found = crate::rows::handle::row_of_handle(&rows, handle, Some(&agents), "host-a").unwrap();
        assert_eq!(found.page, "", "{handle}: the open verb serves no page");
    }
    let found = crate::rows::handle::row_of_handle(&rows, "asked", Some(&agents), "host-a").unwrap();
    assert_eq!(found.page, "/p/q.html");
}

/// A person's read clears the row's own entry through its bound handle, keeps its summary and time, and never touches
/// another host's same-named entry.
#[test]
fn a_read_clears_the_rows_own_entry_on_this_host() {
    let home = Home::with(json!({
        "declared": {"host": "host-4", "state": "done", "done": true, "summary": "s", "status_at": "t"},
        "named": {"host": "hostB", "state": "done", "done": true},
    }));
    let declared = row("a", "", "declared");
    read_clear(&declared, &[declared.clone()], "host-4");
    let e = home.agent("declared");
    assert_eq!((e["state"].as_str(), e.get("done"), e["summary"].as_str(), e["status_at"].as_str()), (Some("idle"), None, Some("s"), Some("t")));
    let before = home.bytes();
    let named = row("b", "named", "");
    read_clear(&named, &[named.clone()], "host-4");
    assert_eq!(home.bytes(), before, "another host's entry is not this row's");
}

/// The one read: through the bound handle, from this host's entry only; a stored name another row declares binds
/// nothing.
#[test]
fn shown_reads_the_bound_handle_on_this_host() {
    let agents = json!({
        "mine": {"host": "host-4", "state": "working", "summary": "s", "status_at": "t"},
        "theirs": {"host": "hostB", "state": "blocked"},
    });
    let mine = row("a", "mine", "");
    let shown_mine = shown_of(&mine, &[mine.clone()], Some(&agents), "host-4");
    assert_eq!(shown_mine, Shown { state: "working".into(), summary: "s".into(), status_at: "t".into(), ..Shown::default() });
    let theirs = row("b", "theirs", "");
    assert_eq!(shown_of(&theirs, &[theirs.clone()], Some(&agents), "host-4"), Shown::default());
    let other = row("c", "", "mine");
    assert_eq!(shown_of(&mine, &[mine.clone(), other], Some(&agents), "host-4"), Shown::default(), "another row declares it");
}

/// The read-decide-write is one critical section: a stamp waiting on the lock decides against the row as it is once it
/// holds the lock, never against what it might have read before. A `done` committed while a `stop` waits is kept, and a
/// machine start committed while it waits ends the turn gray, not blue. The holder lets the stamp start before it
/// writes: if the stamp has not reached the lock by then, the case cannot fail, only pass trivially.
#[test]
fn a_stamp_decides_against_the_row_under_the_lock() {
    for (seed, competing, want) in [
        (json!({"host": "host-4"}), ("done", json!(true)), "done"),
        (json!({"host": "host-4", "floor": "user"}), ("floor", json!("machine")), "idle"),
    ] {
        let home = Home::with(json!({ "h": seed }));
        let lock = home.dir.path().join(".registry.lock");
        let held = crate::comm::registry::lock::acquire_in(&crate::comm::Env::empty(), &lock, Duration::from_secs(1)).expect("the holder takes the lock");
        let stop = std::thread::spawn(|| write_event("h", &Event::Stop, Duration::from_secs(10)));
        std::thread::sleep(Duration::from_millis(200));
        let path = home.dir.path().join("registry.json");
        let mut root: Value = serde_json::from_slice(&std::fs::read(&path).expect("registry")).expect("json");
        root["agents"]["h"][competing.0] = competing.1.clone();
        std::fs::write(&path, root.to_string()).expect("the competing write");
        drop(held);
        assert_eq!(stop.join().expect("the stamp"), Ok(Stamped::Written));
        assert_eq!(home.agent("h")["state"], want, "{}", competing.0);
    }
}

/// Exercise the installed command boundary on an on-disk entry. The shell tests supply the hook envelopes.
fn codex_command(verb: &str, turn: Option<[&str; 2]>) -> i32 {
    let _turn = crate::paths::EnvGuard::capture("SOT_CODEX_TURN");
    let _prompt = crate::paths::EnvGuard::capture("SOT_CODEX_PROMPT");
    match turn {
        Some(ids) => std::env::set_var("SOT_CODEX_TURN", json!(ids).to_string()),
        None => std::env::remove_var("SOT_CODEX_TURN"),
    }
    std::env::set_var("SOT_CODEX_PROMPT", if verb == "prompt" { "1" } else { "" });
    cli::run(&[verb, "--handle", "h", "--origin", "user"].map(String::from))
}

#[test]
fn codex_interrupt_preserves_each_declaration() {
    for (fact, value, state) in [("waiting", json!("build"), "waiting"), ("question", json!("which?"), "blocked"), ("done", json!(true), "done")] {
        let home = Home::with(json!({"h": {"codex_turn":["s","one"], "floor":"user", "dialog":"permission", "stop_at":"old", fact:value}}));
        let before = home.bytes();
        for turn in [None, Some(["s", ""]), Some(["s", "two"]), Some(["other", "one"])] {
            codex_command("interrupt", turn);
            assert_eq!(home.bytes(), before);
        }
        assert_eq!(codex_command("interrupt", Some(["s", "one"])), 0);
        let e = home.agent("h");
        assert_eq!(e[fact], value);
        assert_eq!(e["state"], state);
        assert_eq!(e["codex_interrupted"], "s");
        for key in ["codex_turn", "floor", "dialog", "stop_at"] { assert!(e.get(key).is_none(), "{key}"); }
    }
}

#[test]
fn codex_late_writes_preserve_the_registry_bytes() {
    let home = Home::with(json!({"h":{"floor":"user","dialog":"approval","codex_turn":["s","01990000-0020-7000-8000-000000000000"]}}));
    let before = home.bytes();
    for event in ["stop", "resumed", "tick", "done", "interrupt"] {
        codex_command(event, Some(["s", "01990000-0010-7000-8000-000000000000"]));
        assert_eq!(home.bytes(), before, "{event}");
    }
}

#[test]
fn only_a_root_prompt_clears_the_interrupt_even_when_its_ids_are_missing() {
    let home = Home::with(json!({"h":{"codex_interrupted":"s"}}));
    assert_eq!(write_event("h", &Event::Prompt(Origin::Machine), Duration::from_secs(1)), Ok(Stamped::Written));
    assert_eq!(home.agent("h")["codex_interrupted"], "s");
    assert_eq!(codex_command("prompt", None), 0);
    assert!(home.agent("h").get("codex_interrupted").is_none());
    assert_eq!(codex_command("interrupt", Some(["s", "old"])), 3);
    assert!(home.agent("h").get("codex_interrupted").is_none());
}

#[test]
fn codex_root_prompt_claims_and_its_stop_releases() {
    let home = Home::with(json!({"h":{}}));
    let turn = Some(["s", "one"]);
    assert_eq!(codex_command("prompt", turn), 0);
    assert_eq!(home.agent("h")["codex_turn"], json!(["s","one"]));
    assert_eq!(write_event("h", &Event::Prompt(Origin::User), Duration::from_secs(1)), Ok(Stamped::Written)); // unkeyed child
    assert_eq!(home.agent("h")["codex_turn"], json!(["s","one"]));
    assert_eq!(codex_command("stop", turn), 0);
    assert_eq!(home.agent("h")["state"], "done");
    assert!(home.agent("h").get("codex_turn").is_none());
    assert!(home.agent("h").get("codex_interrupted").is_none(), "a matching Stop is the end of an ordinary turn");
}

#[test]
fn codex_incomplete_pairs_allow_the_ordinary_write() {
    for (owner, turn) in [(Value::Null, Some(["s", "new"])), (json!(["s","old"]), None),
                          (json!(["s",""]), Some(["s", "new"])), (json!(["s","old"]), Some(["", "new"]))] {
        let home = Home::with(json!({"h":{"floor":"user","dialog":"approval","codex_turn":owner}}));
        assert_eq!(codex_command("resumed", turn), 0);
        assert!(home.agent("h").get("dialog").is_none());
    }
}

#[test]
fn turn_order_uses_only_complete_pairs_and_the_uuid_v7_millisecond() {
    let owner = json!(["a", "01990000-0020-7fff-bfff-ffffffffffff"]);
    let entry = json!({"codex_turn":owner}).as_object().unwrap().clone();
    let early = "01990000-0010-7000-8000-000000000000";
    assert!(older_turn(&entry, Some(&json!(["b", early]))));
    for event in [json!(["", early]), json!(["b","01990000-0020-7000-8000-000000000000"]),
                  json!(["b","01990000-0030-7000-8000-000000000000"]), json!(["b","opaque"]),
                  json!(["b",early.replace('-', "")]), json!(["b",early.replace("-7000", "-4000")]),
                  json!(["b",early.replace("-8000", "-c000")]), json!(["b",early.replace("0010-", "0x10-")])] {
        assert!(!older_turn(&entry, Some(&event)), "{event}");
    }
    for malformed in [json!(["", early]), json!(["a","opaque"]), json!(["a","01990000-0020-4000-8000-000000000000"])] {
        let entry = json!({"codex_turn":malformed}).as_object().unwrap().clone();
        assert!(!older_turn(&entry, Some(&json!(["b",early]))));
    }
}

/// A turn runs in a row exactly while its bound handle's entry of this host carries the `floor` fact; no entry, another
/// host's entry, and an entry without the fact are at rest.
#[test]
fn a_floor_fact_on_the_rows_own_entry_is_a_running_turn() {
    let ws = row("turn", "h", "");
    let rows = [ws.clone()];
    let running = json!({"h": {"host": "here", "floor": "user"}});
    assert!(turn_runs(&ws, &rows, Some(&running), "here"));
    for agents in [None, Some(json!({"h": {"host": "there", "floor": "user"}})), Some(json!({"h": {"host": "here"}})), Some(json!({"other": {"host": "here", "floor": "user"}}))] {
        assert!(!turn_runs(&ws, &rows, agents.as_ref(), "here"), "{agents:?}");
    }
}
