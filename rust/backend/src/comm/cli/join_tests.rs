use super::*;
use crate::comm::test_home::TestHome;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn tier1(t: &TestHome) -> String {
    tier(1, &t.root(), "box1", Default::default()).1
}

fn manual_join(t: &TestHome) -> Out {
    let mut ctx = context(&t.env, true, &mut Vec::new()).unwrap();
    ctx.row_id = "test-row".into();
    joined(&t.env, Out::default(), &ctx, Ask::default(), command_lock_wait(&t.env), true)
}

#[test]
fn a_failed_manual_declaration_leaves_no_new_identity_and_restores_an_old_one() {
    let t = TestHome::new();
    let h = tier1(&t);
    let inbox = t.home.join("inbox").join(format!("{h}.jsonl"));
    for pinned in [false, true] {
        if pinned {
            t.put(&h, old_entry("box1", &t.root()));
            self_file::write(&t.nopane(), &h, &t.repo(), &t.root()).unwrap();
        }
        let before = t.agents();
        let slot = std::fs::read(t.nopane()).ok();
        let o = manual_join(&t);
        assert_eq!(o.code, 1, "{}", o.stderr);
        assert!(o.stderr.contains("daemon") && !o.stdout.contains("Joined"), "{}", o.stderr);
        assert_eq!(t.agents(), before);
        assert_eq!(std::fs::read(t.nopane()).ok(), slot);
        assert!(!inbox.exists());
    }
}

#[test]
fn a_live_bare_handle_refuses_a_manual_join_before_declaration() {
    let t = TestHome::new();
    t.put(&tier1(&t), json!({"root":"/other/root", "last_seen":iso8601_utc_now()}));
    let before = t.agents();
    let o = manual_join(&t);
    assert_eq!(o.code, MISMATCH, "{}", o.stderr);
    assert!(o.stderr.contains("still being heartbeated") && !o.stderr.contains("daemon"), "{}", o.stderr);
    assert_eq!(t.agents(), before);
    assert!(!t.nopane().exists());
}

/// A plain join derives `<folder>-<host>`, writes the entry, the self file and the inbox, and says so.
#[test]
fn a_plain_join_takes_the_derived_handle_and_writes_entry_self_file_and_inbox() {
    let t = TestHome::new();
    let o = join(&t.env, &[]);
    let h = tier1(&t);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.starts_with(&format!("Joined sot-comm as @{h}  ({} on box1).\n", t.repo())), "{}", o.stdout);
    let e = &t.agents()[&h];
    assert_eq!((e["host"].as_str(), e["root"].as_str(), e["workspace_id"].as_str()), (Some("box1"), Some(t.root().as_str()), Some("")));
    assert_eq!(std::fs::read_to_string(t.nopane()).unwrap(), format!("{h}\nrepo={}\nroot={}\n", t.repo(), t.root()));
    assert!(t.home.join("inbox").join(format!("{h}.jsonl")).is_file());
    // A second join keeps it: the self file names it for this root.
    assert!(join(&t.env, &[]).stdout.starts_with(&format!("Joined sot-comm as @{h} ")));
}

/// Handles are derived, never chosen (decision 0031): `--name`, a bare name and `SOT_COMM_NAME` choose nothing.
#[test]
fn no_argument_or_variable_chooses_a_handle() {
    let mut t = TestHome::new();
    for a in [&["--name", "named-box1"][..], &["--name=named-box1"], &["named-box1"]] {
        let o = join(&t.env, &args(a));
        assert_eq!(o.code, 2, "{a:?}");
        assert!(o.stderr.contains("handles are derived, never chosen"), "{}", o.stderr);
    }
    assert_eq!(join(&t.env, &args(&["--bogus"])).code, 2);
    assert!(t.agents().as_object().unwrap().is_empty(), "a refusal writes nothing");
    t.set("SOT_COMM_NAME", "pinned-box1");
    let o = join(&t.env, &[]);
    assert!(o.stdout.starts_with(&format!("Joined sot-comm as @{} ", tier1(&t))), "{}", o.stdout);
    assert!(t.agents().get("pinned-box1").is_none());
}

/// A row's slot never comes to name another project's session.
#[test]
fn a_slot_claimed_for_another_project_is_refused_unless_repinned() {
    let mut t = TestHome::new();
    // A private slot that names no row, so the gate passes outside any capsule.
    let slot = t.home.join("self").join("private-a.txt");
    t.set("SOT_COMM_SELF_FILE", &slot);
    crate::comm::identity::self_file::write(&slot, "other-box1", "other", "/other/project").unwrap();
    let o = join(&t.env, &[]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    assert!(o.stderr.contains("REFUSING to put"), "{}", o.stderr);
    assert!(t.agents().as_object().unwrap().is_empty(), "a refusal costs no registry entry");
    assert_eq!(join(&t.env, &args(&["--repin"])).code, 0);
}

/// A session outside any row never takes a handle a row on another computer holds.
#[test]
fn outside_any_row_a_handle_bound_to_a_row_elsewhere_is_refused() {
    let t = TestHome::new();
    t.put("taken-box1", serde_json::json!({"host": "box2", "workspace_id": "ws-z"}));
    crate::comm::identity::self_file::write(&t.nopane(), "taken-box1", &t.repo(), &t.root()).unwrap();
    let o = join(&t.env, &[]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains("@taken-box1 belongs to row ws-z; this process carries no row id"), "{}", o.stderr);
    assert!(o.stdout.starts_with(&format!("Joined sot-comm as @{} ", tier1(&t))), "{}", o.stdout);
    assert_eq!(t.agents()["taken-box1"]["workspace_id"].as_str(), Some("ws-z"), "untouched");
    // A derived join steps past it to the session's own.
    t.put(&tier1(&t), serde_json::json!({"host": "box2", "workspace_id": "ws-z"}));
    let o = join(&t.env, &[]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains("is held by a row; a session outside any row joins as"), "{}", o.stderr);
}

/// An entry a row's earlier session left: its address-book fields and work-state facts.
fn old_entry(host: &str, root: &str) -> serde_json::Value {
    serde_json::json!({
        "host": host, "workspace_id": "", "root": root, "repo": "old",
        "question": "which one?", "floor": 5, "note": "n", "waiting": "w", "done": true, "codex_interrupted": "old",
        "state": "working", "summary": "s", "status_at": "2026-11-05T01:02:03Z",
    })
}

/// A join writes the whole entry, except that the same row's open question outlives its session.
#[test]
fn a_join_of_the_same_row_keeps_its_open_question_and_nothing_else() {
    let t = TestHome::new();
    let h = tier1(&t);
    t.put(&h, old_entry("box1", &t.root()));
    let o = join(&t.env, &[]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let e = &t.agents()[&h];
    assert_eq!(e["question"].as_str(), Some("which one?"), "{e}");
    assert_eq!(e["state"].as_str(), Some("blocked"), "{e}");
    assert_eq!(e["summary"].as_str(), Some("which one?"), "{e}");
    assert_eq!(e["status_at"].as_str(), Some("2026-11-05T01:02:03Z"), "{e}");
    for k in ["floor", "note", "waiting", "done", "codex_interrupted"] {
        assert!(e.get(k).is_none(), "{k} is not kept: {e}");
    }
}

/// An entry of another computer is replaced whole.
#[test]
fn a_join_over_another_computers_entry_keeps_nothing() {
    let t = TestHome::new();
    t.put("taken-box1", old_entry("box2", &t.root()));
    crate::comm::identity::self_file::write(&t.nopane(), "taken-box1", &t.repo(), &t.root()).unwrap();
    let o = join(&t.env, &[]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let e = &t.agents()["taken-box1"];
    assert_eq!(e["host"].as_str(), Some("box1"), "{e}");
    assert!(e.get("question").is_none() && e.get("state").is_none(), "{e}");
}
