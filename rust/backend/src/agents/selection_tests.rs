// The setter map is process-wide, so these tests take their serials from 9_00x_xxx and give each row an id of its own:
// a test that reused a real roster's serial or another test's row id would remove that test's files.
use super::*;
use crate::agents::selection_check::FileText;
use sot_protocol::ops::{Drawing, InkBase, TextPos};
use sot_protocol::selection_digest;

fn sel(node: &str, start: (u32, u32), end: (u32, u32), shown: &str) -> SelectedText {
    SelectedText {
        node_id: node.to_string(),
        start: TextPos { line: start.0, byte: start.1 },
        end: TextPos { line: end.0, byte: end.1 },
        len: shown.len() as u32,
        digest: selection_digest(shown),
    }
}

fn req(workspace: &str, selection: Option<SelectedText>) -> SelectionSetReq {
    SelectionSetReq { workspace_id: workspace.to_string(), selection, drawing: None, words: None }
}

#[test]
fn the_row_file_holds_the_last_shared_selection_or_nothing() {
    let state = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    let mut row = Workspace::from_label("sel", project.path().to_path_buf(), false, "claude".into(), String::new(), String::new());
    row.workspace_id = "ws-sel-1".to_string();
    let ws = workspaces.insert(row);
    workspaces.set_default(&ws.workspace_id);
    let root = ws.files_mode().unwrap().root_path().to_path_buf();
    let folder = state_dir_for(state.path(), &ws.workspace_id);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(FILE_NAME);
    let held = || std::fs::read_to_string(&file).ok();
    let set = |workspace: &str, s: Option<SelectedText>| set_selection(Some(state.path()), &workspaces, true, &Setter::new(9_001_001), &req(workspace, s));
    // the rendering of lines `first` to `last` of `name`: the absolute path and the project-relative path differ
    let expect = |name: &str, text: &str, first: usize, last: usize| {
        let absolute = root.join(name).to_string_lossy().into_owned();
        let f = FileText { text: text.to_string(), first_line: first, last_line: last };
        render_selection(&f, &absolute, name)
    };
    std::fs::write(project.path().join("a.txt"), "alpha\nbeta\ngamma\n").unwrap();
    std::fs::write(project.path().join("b.txt"), "one\ntwo\n").unwrap();
    std::fs::write(project.path().join("bin.dat"), b"ab\xffcd\n").unwrap();
    std::fs::write(outside.path().join("out.txt"), "secret\nlines\n").unwrap();

    // 1. an accepted selection publishes exactly the rendering of the file's own text
    assert_eq!(set(&ws.workspace_id, Some(sel("files:a.txt", (0, 2), (1, 2), "pha\nbe"))), Ok(SelectionState::Held));
    assert_eq!(held(), Some(expect("a.txt", "pha\nbe", 1, 2)), "row 1: an accepted selection publishes the file");
    // the file is JSON, so a Windows path's backslashes are escaped in it: compare the decoded text the agent reads
    let doc: serde_json::Value = serde_json::from_str(&held().unwrap()).unwrap();
    let context = doc["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(context.contains(&root.join("a.txt").to_string_lossy().into_owned()), "row 1: the absolute path");
    assert_eq!(doc["systemMessage"], "Selection: a.txt lines 1-2", "row 1: the relative path");

    // 2. a second accepted selection replaces the first
    assert_eq!(set(&ws.workspace_id, Some(sel("files:b.txt", (1, 0), (1, 3), "two"))), Ok(SelectionState::Held));
    assert_eq!(held(), Some(expect("b.txt", "two", 2, 2)), "row 2: a second selection replaces the first");

    // 3. a clear removes the file
    assert_eq!(set(&ws.workspace_id, None), Ok(SelectionState::Shared));
    assert_eq!(held(), None, "row 3: a clear removes the file");

    // 4. a refusal removes an earlier file, and the file outside the root is never read
    let refusals: Vec<(&str, SelectedText, &str)> = vec![
        ("not the file's text", sel("files:a.txt", (0, 0), (0, 5), "alphX"), selection_code::NOT_FILE_TEXT),
        ("not UTF-8", sel("files:bin.dat", (0, 0), (0, 5), "ab\u{fffd}cd"), selection_code::NOT_FILE_TEXT),
        ("a folder", sel("files:", (0, 0), (0, 1), "x"), selection_code::NOT_FILE_TEXT),
        ("a missing file", sel("files:none.txt", (0, 0), (0, 1), "x"), selection_code::NOT_FILE_TEXT),
        ("an empty id", sel("", (0, 0), (0, 5), "alpha"), selection_code::BAD_NODE_ID),
        ("no prefix", sel("a.txt", (0, 0), (0, 5), "alpha"), selection_code::BAD_NODE_ID),
        (
            "a parent segment out of the root",
            sel(&format!("files:../{}/out.txt", outside.path().file_name().unwrap().to_string_lossy()), (0, 0), (0, 6), "secret"),
            selection_code::BAD_NODE_ID,
        ),
        (
            "an absolute path",
            sel(&format!("files:{}/out.txt", outside.path().display()), (0, 0), (0, 6), "secret"),
            selection_code::BAD_NODE_ID,
        ),
    ];
    for (name, s, code) in refusals {
        assert!(set(&ws.workspace_id, Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"))).is_ok(), "setup for {name}");
        assert!(held().is_some(), "setup for {name}");
        assert_eq!(set(&ws.workspace_id, Some(s)), Err(code), "row 4: {name}");
        assert_eq!(held(), None, "row 4: {name} removes the earlier file");
    }

    // 4b. a link out of the root is followed as the preview follows it: the file's own text is shared
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.path().join("out.txt"), project.path().join("link.txt")).unwrap();
        assert_eq!(set(&ws.workspace_id, Some(sel("files:link.txt", (0, 0), (0, 6), "secret"))), Ok(SelectionState::Held), "row 4b: a link out of the root is shared");
        assert_eq!(held(), Some(expect("link.txt", "secret", 1, 1)), "row 4b: a link out of the root publishes the file's text");
    }

    // 5. a failed publish answers publish_failed and leaves no file (a folder where the temporary file goes)
    assert!(set(&ws.workspace_id, Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"))).is_ok());
    assert!(held().is_some());
    // a folder at the temporary name `write_durable` writes first makes its removal fail
    std::fs::create_dir(folder.join("selection.json.tmp")).unwrap();
    assert_eq!(
        set(&ws.workspace_id, Some(sel("files:b.txt", (0, 0), (0, 3), "one"))),
        Err(selection_code::PUBLISH_FAILED),
        "row 5: the answer"
    );
    assert_eq!(held(), None, "row 5: a failed publish removes the earlier file");
    std::fs::remove_dir(folder.join("selection.json.tmp")).unwrap();

    // 6. a workspace that is no row, an empty id among them, writes nothing (a default row exists)
    assert!(set(&ws.workspace_id, Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"))).is_ok());
    let before = held();
    for id in ["", "ws-nope-9"] {
        assert_eq!(set(id, Some(sel("files:b.txt", (0, 0), (0, 3), "one"))), Err(selection_code::UNKNOWN_WORKSPACE), "row 6: {id:?}");
        assert_eq!(set(id, None), Err(selection_code::UNKNOWN_WORKSPACE), "row 6: a clear for {id:?}");
        assert_eq!(held(), before, "row 6: {id:?} writes nothing");
    }

    // 7. the read is bounded: a range near the start of a file past 2 MiB is accepted, one ending past the cap is not
    let cap = PREVIEW_BYTE_CAP;
    let long = "x".repeat(cap);
    std::fs::write(project.path().join("big.txt"), format!("head\n{long}\ntail\n")).unwrap();
    assert_eq!(set(&ws.workspace_id, Some(sel("files:big.txt", (0, 0), (0, 4), "head"))), Ok(SelectionState::Held));
    assert_eq!(held(), Some(expect("big.txt", "head", 1, 1)), "row 7: a range near the start of a large file");
    let exact = &long[..cap - 5];
    assert_eq!(set(&ws.workspace_id, Some(sel("files:big.txt", (1, 0), (1, (cap - 5) as u32), exact))), Ok(SelectionState::Held));
    assert_eq!(held(), Some(expect("big.txt", exact, 2, 2)), "row 7: a range ending exactly at the cap");
    let shown = &long[..cap - 4];
    assert_eq!(
        set(&ws.workspace_id, Some(sel("files:big.txt", (1, 0), (1, (cap - 4) as u32), shown))),
        Err(selection_code::NOT_FILE_TEXT),
        "row 7: a range ending past the cap"
    );
    assert_eq!(held(), None, "row 7: the refusal removes the file");

    // 8. a removal that fails answers publish_failed, whatever the request, and the old file stays (a non-empty folder
    // where the file goes cannot be removed or replaced, on Unix or Windows)
    std::fs::create_dir(&file).unwrap();
    std::fs::write(file.join("kept"), "x").unwrap();
    assert_eq!(set(&ws.workspace_id, None), Err(selection_code::PUBLISH_FAILED), "row 8: a clear whose removal fails");
    assert_eq!(
        set(&ws.workspace_id, Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"))),
        Err(selection_code::PUBLISH_FAILED),
        "row 8: an accepted selection whose publish and removal fail"
    );
    assert_eq!(
        set(&ws.workspace_id, Some(sel("files:a.txt", (0, 0), (0, 5), "alphX"))),
        Err(selection_code::PUBLISH_FAILED),
        "row 8: a refusal whose removal fails answers publish_failed, not its own code"
    );
    assert!(file.join("kept").exists(), "row 8: the old record stays");
    std::fs::remove_dir_all(&file).unwrap();

    // 9. a link to a device is no file: its open may wait or never end, so it is refused and the old file goes
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/dev/zero", project.path().join("zero.txt")).unwrap();
        assert!(set(&ws.workspace_id, Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"))).is_ok());
        assert_eq!(
            set(&ws.workspace_id, Some(sel("files:zero.txt", (0, 0), (0, 1), "\0"))),
            Err(selection_code::NOT_FILE_TEXT),
            "row 9: a link to /dev/zero"
        );
        assert_eq!(held(), None, "row 9: the refusal removes the file");
    }
}

#[tokio::test]
async fn the_replies_are_the_wire_frames() {
    let state = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    let mut row = Workspace::from_label("rep", project.path().to_path_buf(), false, "claude".into(), String::new(), String::new());
    row.workspace_id = "ws-rep-1".to_string();
    workspaces.insert(row);
    std::fs::create_dir_all(state_dir_for(state.path(), "ws-rep-1")).unwrap();
    std::fs::write(project.path().join("a.txt"), "alpha\n").unwrap();
    let ask = |root: Option<&Path>, workspace: &str, s: Option<SelectedText>| {
        let payload = serde_json::to_value(req(workspace, s)).unwrap();
        let workspaces = workspaces.clone();
        let root = root.map(Path::to_path_buf);
        async move { handle_selection_set(7, payload, root.as_deref(), &workspaces, true, &Setter::new(9_001_002)).await.unwrap() }
    };
    let good = || Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"));
    let only = |out: HandlerOutput| {
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].0.id, out[0].0.op.as_str()), (7, op::SELECTION_SET));
        out[0].0.payload.clone()
    };
    let root = Some(state.path());
    assert_eq!(only(ask(root, "ws-rep-1", good()).await), serde_json::json!({"state": "held"}));
    assert_eq!(only(ask(root, "ws-rep-1", None).await), serde_json::json!({"state": "shared"}));
    let refused = Some(sel("files:a.txt", (0, 0), (0, 5), "alphX"));
    assert_eq!(
        only(ask(root, "ws-rep-1", refused).await),
        serde_json::json!({"error": "selection not shared: not_file_text", "code": "not_file_text"})
    );
    assert_eq!(only(ask(None, "ws-rep-1", good()).await)["code"], selection_code::PUBLISH_FAILED, "no state root");
    // a request the wire refuses at decode is a handler error and changes nothing
    let mut bad = serde_json::to_value(req("ws-rep-1", good())).unwrap();
    bad["selection"]["len"] = 0.into();
    assert_eq!(only(ask(root, "ws-rep-1", good()).await), serde_json::json!({"state": "held"}), "the file was published");
    assert!(handle_selection_set(7, bad, root, &workspaces, true, &Setter::new(9_001_002)).await.is_err());
    assert!(state_dir_for(state.path(), "ws-rep-1").join(FILE_NAME).exists(), "a decode refusal changes nothing");
}

#[test]
fn the_reply_says_who_will_hear() {
    let state = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    let insert = |id: &str, agent: &str| {
        let mut row = Workspace::from_label(id, project.path().to_path_buf(), false, agent.into(), String::new(), String::new());
        row.workspace_id = id.to_string();
        std::fs::create_dir_all(state_dir_for(state.path(), id)).unwrap();
        workspaces.insert(row);
    };
    std::fs::write(project.path().join("a.txt"), "alpha\n").unwrap();
    let good = || Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"));
    let ask = |window: bool, id: &str, s: Option<SelectedText>| set_selection(Some(state.path()), &workspaces, window, &Setter::new(9_001_003), &req(id, s));
    let file = |id: &str| state_dir_for(state.path(), id).join(FILE_NAME);

    // 1. a connection that is not a window's is refused before any row work, and a file a window set stays
    insert("ws-claude", "claude");
    assert!(ask(true, "ws-claude", good()).is_ok());
    for (name, s) in [("a set", good()), ("a clear", None)] {
        assert_eq!(ask(false, "ws-claude", s), Err(selection_code::NOT_A_WINDOW), "row 1: {name}");
        assert!(file("ws-claude").exists(), "row 1: {name} changes nothing");
    }
    assert_eq!(ask(false, "ws-nope", good()), Err(selection_code::NOT_A_WINDOW), "row 1: checked before the row");
    assert_eq!(set_selection(None, &workspaces, false, &Setter::new(9_001_003), &req("ws-claude", good())), Err(selection_code::NOT_A_WINDOW), "row 1: checked before the state root");

    // 2. a kind that takes none is refused and loses its file; a clear answers shared for any row
    insert("ws-claude-k", "claude");
    assert!(ask(true, "ws-claude-k", good()).is_ok(), "row 2: claude takes one");
    for kind in ["none", "gemini", ""] {
        let id = format!("ws-{kind}-k");
        insert(&id, kind);
        std::fs::write(file(&id), "old").unwrap();
        assert_eq!(ask(true, &id, good()), Err(selection_code::NO_AGENT), "row 2: {kind:?} takes none");
        assert!(!file(&id).exists(), "row 2: {kind:?} refusal removes the file");
        assert_eq!(ask(true, &id, None), Ok(SelectionState::Shared), "row 2: a clear for {kind:?}");
    }

    // 3. an accepted selection is shared when the marker exists and held when it does not
    insert("ws-codex", "codex");
    for id in ["ws-claude", "ws-codex"] {
        if cfg!(windows) && id == "ws-codex" {
            assert_eq!(ask(true, id, good()), Err(selection_code::NO_AGENT));
            continue;
        }
        let marker = state_dir_for(state.path(), id).join(MARKER_NAME);
        assert_eq!(
            ask(true, id, good()),
            Ok(SelectionState::Held),
            "{id}: no marker"
        );
        std::fs::write(&marker, "").unwrap();
        assert_eq!(
            ask(true, id, good()),
            Ok(SelectionState::Shared),
            "{id}: marker"
        );
        std::fs::remove_file(marker).unwrap();
        assert_eq!(
            ask(true, id, good()),
            Ok(SelectionState::Held),
            "{id}: marker removed"
        );
    }
}

/// The marker the launch writes, read by the handler: a leg answers `shared` only when it carries the variable and (Claude)
/// the hook in its argv, and the marker of an earlier leg does not outlive a leg that lacks them. The Codex launcher owns its
/// marker whichever process finishes first.
#[test]
fn the_marker_follows_the_leg_that_wrote_it() {
    let state = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    std::fs::write(project.path().join("a.txt"), "alpha\n").unwrap();
    let folder = |id: &str| state_dir_for(state.path(), id);
    let mut row = |id: &str, kind: &str| {
        let mut ws = Workspace::from_label(id, project.path().to_path_buf(), false, kind.into(), String::new(), String::new());
        ws.workspace_id = id.to_string();
        workspaces.insert(ws);
        std::fs::create_dir_all(folder(id)).unwrap();
    };
    let answer = |id: &str| {
        let s = Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"));
        set_selection(Some(state.path()), &workspaces, true, &Setter::new(9_001_004), &req(id, s))
    };
    let var = vec![("SOT_SELECTION_FILE".to_string(), "/state/selection.json".to_string())];
    let hooked = vec![
        "claude".to_string(),
        "--settings".to_string(),
        r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"'/c/bin/sot-selection-hook.sh'"}]}]}}"#.to_string(),
    ];
    let plain = vec!["claude".to_string(), "--permission-mode".to_string(), "auto".to_string()];
    let launch = |id: &str, kind: &str, env: &[(String, String)], argv: &[String]| write_marker(&folder(id), kind, env, argv).unwrap();
    row("ws-mk-claude", "claude");
    row("ws-mk-codex", "codex");

    // 1. a Claude leg with the variable and the hook is answered shared
    launch("ws-mk-claude", "claude", &var, &hooked);
    assert_eq!(answer("ws-mk-claude"), Ok(SelectionState::Shared), "row 1: both");
    // 2. a leg that lacks either is answered held, and a marker an earlier leg left is removed
    launch("ws-mk-claude", "claude", &var, &plain);
    assert_eq!(answer("ws-mk-claude"), Ok(SelectionState::Held), "row 2: no hook, the earlier marker removed");
    launch("ws-mk-claude", "claude", &var, &hooked);
    launch("ws-mk-claude", "claude", &[], &hooked);
    assert_eq!(answer("ws-mk-claude"), Ok(SelectionState::Held), "row 2: no variable, the earlier marker removed");
    // The daemon may finish spawning before or after ccx stamps the Codex leg.
    let marker = folder("ws-mk-codex").join(MARKER_NAME);
    launch("ws-mk-codex", "codex", &var, &hooked);
    let codex_answer = |state| if cfg!(windows) { Err(selection_code::NO_AGENT) } else { Ok(state) };
    assert_eq!(answer("ws-mk-codex"), codex_answer(SelectionState::Held));
    std::fs::write(&marker, "").unwrap();
    launch("ws-mk-codex", "codex", &[], &plain);
    assert_eq!(answer("ws-mk-codex"), codex_answer(SelectionState::Shared));
    // 4. a folder the supervisor has not made yet is made for the marker
    let fresh = folder("ws-mk-fresh").join("nested");
    write_marker(&fresh, "claude", &var, &hooked).unwrap();
    assert!(fresh.join(MARKER_NAME).is_file(), "row 4");
}

#[test]
fn a_setters_end_or_the_start_up_walk_withdraws_only_stale_selections() {
    let state = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    for (id, kind) in [
        ("ws-wd-1", if cfg!(windows) { "claude" } else { "codex" }),
        ("ws-wd-2", "claude"),
        ("ws-wd-3", if cfg!(windows) { "claude" } else { "codex" }),
    ] {
        let mut row = Workspace::from_label(
            id,
            project.path().to_path_buf(),
            false,
            kind.into(),
            String::new(),
            String::new(),
        );
        row.workspace_id = id.to_string();
        std::fs::create_dir_all(state_dir_for(state.path(), id)).unwrap();
        workspaces.insert(row);
    }
    std::fs::write(project.path().join("a.txt"), "alpha\n").unwrap();
    let good = || Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"));
    let file = |id: &str| state_dir_for(state.path(), id).join(FILE_NAME);
    let ask = |window: bool, serial: u64, id: &str, s: Option<SelectedText>| {
        set_selection(Some(state.path()), &workspaces, window, &Setter::new(serial), &req(id, s))
    };
    let (a, b) = (9_002_001, 9_002_002);

    // 1. a publish replaces the setter; a clear, a refusal and a failed publish drop it; not_a_window changes nothing
    assert!(ask(true, a, "ws-wd-1", good()).is_ok());
    assert!(ask(true, b, "ws-wd-1", good()).is_ok());
    forget(a);
    assert!(file("ws-wd-1").exists(), "row 1: a publish replaces the setter, so the first connection's end leaves the file");
    assert!(ask(false, a, "ws-wd-1", good()).is_err());
    forget(a);
    assert!(file("ws-wd-1").exists(), "row 1: not_a_window records no setter");
    for (name, s) in [("a clear", None), ("a refusal", Some(sel("files:a.txt", (0, 0), (0, 5), "alphX")))] {
        assert!(ask(true, a, "ws-wd-1", good()).is_ok());
        let _ = ask(true, b, "ws-wd-1", s);
        std::fs::write(file("ws-wd-1"), "later").unwrap();
        forget(a);
        assert!(file("ws-wd-1").exists(), "row 1: {name} drops the entry, so a later end removes nothing");
        forget(b);
    }
    assert!(ask(true, a, "ws-wd-1", good()).is_ok());
    std::fs::create_dir(folder_tmp(&file("ws-wd-1"))).unwrap();
    assert!(ask(true, b, "ws-wd-1", good()).is_err());
    std::fs::remove_dir(folder_tmp(&file("ws-wd-1"))).unwrap();
    std::fs::write(file("ws-wd-1"), "later").unwrap();
    forget(a);
    assert!(file("ws-wd-1").exists(), "row 1: a failed publish drops the entry");
    forget(b);

    // a removal that fails keeps the setter's entry, so its end retries
    assert!(ask(true, a, "ws-wd-1", good()).is_ok());
    std::fs::remove_file(file("ws-wd-1")).unwrap();
    std::fs::create_dir(file("ws-wd-1")).unwrap();
    std::fs::write(file("ws-wd-1").join("kept"), "x").unwrap();
    assert_eq!(ask(true, b, "ws-wd-1", None), Err(selection_code::PUBLISH_FAILED));
    std::fs::remove_dir_all(file("ws-wd-1")).unwrap();
    std::fs::write(file("ws-wd-1"), "later").unwrap();
    forget(a);
    assert!(!file("ws-wd-1").exists(), "row 1: a failed removal keeps the entry, so its setter's end removes the file");

    // 2. an end removes every file its serial set and nothing another serial set
    assert!(ask(true, a, "ws-wd-2", good()).is_ok());
    assert!(ask(true, a, "ws-wd-3", good()).is_ok());
    assert!(ask(true, b, "ws-wd-3", good()).is_ok());
    forget(a);
    assert!(!file("ws-wd-2").exists(), "row 2: the end removes the file its serial set");
    assert!(file("ws-wd-3").exists(), "row 2: the end leaves a file another serial set");
    forget(b);
    assert!(!file("ws-wd-3").exists(), "row 2: the other serial's end removes it");

    // 3. the roster's guard ends the connection: dropping it removes what its serial set
    let clients = crate::clients::Clients::new();
    let guard = clients.register("c", "0.6.6", 1, "fe".into(), Some("host-a".into()), Some("w".into()), Some("fe@host-a".to_string()));
    assert!(ask(true, guard.serial(), "ws-wd-2", good()).is_ok());
    assert!(file("ws-wd-2").exists());
    let other = crate::clients::Clients::new().register("c", "0.6.6", 1, "fe".into(), None, None, None);
    assert_ne!(other.serial(), guard.serial(), "row 3: two rosters never hand out one serial");
    drop(guard);
    assert!(!file("ws-wd-2").exists(), "row 3: a guard's end removes the file its connection set");

    // 4. the walk removes a file no live connection of this process set, and keeps one a connection set
    std::fs::write(file("ws-wd-1"), "from an earlier process").unwrap();
    assert!(clear_unowned(state.path(), "ws-wd-1"));
    assert!(!file("ws-wd-1").exists(), "row 4: a file from an earlier process is removed");
    assert!(!clear_unowned(state.path(), "ws-wd-1"), "row 4: a row with no file does no removal");
    assert!(ask(true, a, "ws-wd-2", good()).is_ok());
    clear_unowned(state.path(), "ws-wd-2");
    assert!(file("ws-wd-2").exists(), "row 4: a share made before the walk survives it");
    forget(a);
}

/// The temporary file `write_durable` creates first, so a folder there makes a publish fail.
fn folder_tmp(file: &Path) -> PathBuf {
    file.with_extension("json.tmp")
}

fn drawing(base: InkBase, x: u16) -> Drawing {
    Drawing { base, strokes: vec![vec![[x, 20_000], [x, 40_000]]] }
}

/// A row of kind `kind` in a fresh project and state folder; the project holds `fig.png`.
fn drawing_row(kind: &str, id: &str) -> (tempfile::TempDir, tempfile::TempDir, Workspaces, PathBuf) {
    let state = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    let mut row = Workspace::from_label(id, project.path().to_path_buf(), false, kind.into(), String::new(), String::new());
    row.workspace_id = id.to_string();
    workspaces.insert(row);
    let folder = state_dir_for(state.path(), id);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbImage::from_pixel(64, 48, image::Rgb([10, 200, 30])).save(project.path().join("fig.png")).unwrap();
    (state, project, workspaces, folder)
}

/// The picture path and the digest a published file names, read the way the agent reads the context.
fn named_by(file: &Path) -> (PathBuf, String) {
    let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let ctx = doc["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string();
    let (head, tail) = ctx.split_once(" (drawing ").unwrap();
    let picture = head.rsplit_once(" is ").or_else(|| head.rsplit_once("image ")).unwrap().1;
    (PathBuf::from(picture), tail[..16].to_string())
}

fn digest_of(d: &Drawing) -> String {
    format!("{:016x}", selection_digest(&serde_json::to_string(d).unwrap()))
}

#[tokio::test]
async fn a_drawing_is_the_rows_selection_until_it_is_withdrawn() {
    check_drawing_lifetime("claude").await;
    #[cfg(unix)]
    check_drawing_lifetime("codex").await;

    let d = drawing(InkBase::Canvas, 30_000);
    let refused: &[&str] = if cfg!(unix) { &["none", ""] } else { &["codex", "none", ""] };
    for &kind in refused {
        let (state, project, workspaces, folder) = drawing_row(kind, "ws-dr-k");
        std::fs::write(folder.join(FILE_NAME), "old").unwrap();
        let got = set_drawing(Some(state.path()), &workspaces, true, &Setter::new(9_003_005), "ws-dr-k", &d).await;
        assert_eq!(got, Err(selection_code::NO_AGENT), "row 5: {kind:?}");
        assert!(!folder.join(FILE_NAME).exists(), "row 5: {kind:?} refusal removes the file");
        assert!(!project.path().join(".sot").exists(), "row 5: {kind:?} composes nothing");
    }
}

async fn check_drawing_lifetime(kind: &str) {
    let (state, project, workspaces, folder) = drawing_row(kind, "ws-dr-1");
    let file = folder.join(FILE_NAME);
    let figure = || InkBase::Figure { node_id: "files:fig.png".to_string(), page: None };
    let draw = |serial: u64, id: &str, d: Drawing| {
        let (workspaces, root) = (workspaces.clone(), state.path().to_path_buf());
        let id = id.to_string();
        async move { set_drawing(Some(&root), &workspaces, true, &Setter::new(serial), &id, &d).await }
    };
    let picture = project.path().join(".sot/captures/ink-ws-dr-1.png");

    // 1. a shared drawing publishes the file, which names a picture that exists and the drawing's digest
    let d = drawing(figure(), 30_000);
    assert_eq!(draw(9_003_001, "ws-dr-1", d.clone()).await, Ok(SelectionState::Held), "row 1: {kind} without marker");
    let (named, digest) = named_by(&file);
    assert_eq!(std::fs::canonicalize(&named).unwrap(), std::fs::canonicalize(&picture).unwrap(), "row 1: the picture");
    assert_eq!(digest, digest_of(&d), "row 1: the digest");
    let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(doc["systemMessage"], "Drawing: fig.png (1 stroke)", "row 1: the message");
    std::fs::write(folder.join(MARKER_NAME), "").unwrap();
    assert_eq!(draw(9_003_001, "ws-dr-1", d.clone()).await, Ok(SelectionState::Shared), "row 1: marker");
    let canvas = drawing(InkBase::Canvas, 10_000);
    assert!(draw(9_003_001, "ws-dr-1", canvas.clone()).await.is_ok());
    assert_eq!(named_by(&file).1, digest_of(&canvas), "row 1: a canvas replaces it");

    // 2. a clear removes the file and never the picture
    assert_eq!(set_selection(Some(state.path()), &workspaces, true, &Setter::new(9_003_001), &req("ws-dr-1", None)), Ok(SelectionState::Shared));
    assert!(!file.exists() && picture.exists(), "row 2: the file goes, the picture stays");

    // 3. a refusal and a failed composite leave no file
    assert!(draw(9_003_001, "ws-dr-1", d.clone()).await.is_ok());
    std::fs::write(project.path().join("junk.png"), b"not a png").unwrap();
    let junk = drawing(InkBase::Figure { node_id: "files:junk.png".into(), page: None }, 30_000);
    assert_eq!(draw(9_003_001, "ws-dr-1", junk).await, Err(selection_code::NOT_AN_IMAGE), "row 3: not an image");
    assert!(!file.exists(), "row 3: the refusal removes the file");
    assert!(draw(9_003_001, "ws-dr-1", d.clone()).await.is_ok());
    let gone = drawing(InkBase::Figure { node_id: "files:nope.png".into(), page: None }, 30_000);
    assert_eq!(draw(9_003_001, "ws-dr-1", gone).await, Err(selection_code::NOT_AN_IMAGE), "row 3: a missing figure");
    assert!(!file.exists(), "row 3: a failed composite removes the file");
    assert!(picture.exists(), "row 3: the old picture stays, named by nothing");
    assert!(draw(9_003_001, "ws-dr-1", d.clone()).await.is_ok());
    assert_eq!(draw(9_003_001, "ws-nope", d.clone()).await, Err(selection_code::UNKNOWN_WORKSPACE), "row 3: no such row");
    assert_eq!(
        set_drawing(Some(state.path()), &workspaces, false, &Setter::new(9_003_001), "ws-dr-1", &d).await,
        Err(selection_code::NOT_A_WINDOW),
        "row 3: not a window"
    );
    assert!(file.exists(), "row 3: a row that is none, or not a window, changes nothing");

    // 4. a text selection and a drawing replace each other, and a setter's end withdraws either
    std::fs::write(project.path().join("a.txt"), "alpha\n").unwrap();
    let text = || Some(sel("files:a.txt", (0, 0), (0, 5), "alpha"));
    assert!(set_selection(Some(state.path()), &workspaces, true, &Setter::new(9_003_002), &req("ws-dr-1", text())).is_ok());
    assert!(std::fs::read_to_string(&file).unwrap().contains("alpha"), "row 4: the text replaced the drawing");
    assert!(draw(9_003_003, "ws-dr-1", d.clone()).await.is_ok());
    assert_eq!(named_by(&file).1, digest_of(&d), "row 4: the drawing replaced the text");
    forget(9_003_002);
    assert!(file.exists(), "row 4: the text's setter no longer owns the file");
    forget(9_003_003);
    assert!(!file.exists() && picture.exists(), "row 4: the drawing's setter's end removes the file, not the picture");
    assert!(draw(9_003_004, "ws-dr-1", d.clone()).await.is_ok());
    assert!(!clear_unowned(state.path(), "ws-dr-1"), "row 4: a live connection's drawing survives the walk");
    forget(9_003_004);
    std::fs::write(&file, "from an earlier process").unwrap();
    assert!(clear_unowned(state.path(), "ws-dr-1") && !file.exists(), "row 4: the walk removes an unowned file");
}

/// A drawing on a page of a paged file is composed over the page the row's kernel draws and published naming the
/// file and the page; a page the kernel did not draw is refused and withdraws the row's file; and a row whose agent
/// takes no drawing asks its kernel nothing.
#[cfg(unix)]
#[tokio::test]
async fn a_page_drawing_is_composed_over_the_kernels_page() {
    use crate::files::preview::ink_tests::{drawn_page, row_with_kernel};
    let (state, project, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(project.path().join("doc.pdf"), b"%PDF-1.4").unwrap();
    let workspaces = Workspaces::new();
    workspaces.insert(row_with_kernel(dir.path(), project.path(), "ws-pg-1", "claude", drawn_page(2)));
    let folder = state_dir_for(state.path(), "ws-pg-1");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(FILE_NAME);
    let page = |page: u32| drawing(InkBase::Figure { node_id: "files:doc.pdf".into(), page: Some(page) }, 30_000);

    let d = page(2);
    assert_eq!(set_drawing(Some(state.path()), &workspaces, true, &Setter::new(9_005_001), "ws-pg-1", &d).await, Ok(SelectionState::Held));
    let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(doc["systemMessage"], "Drawing: doc.pdf page 2 (1 stroke)");
    let context = doc["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(context.starts_with("The user drew over page 2 of ") && context.contains("doc.pdf in the Ship of Tools window"), "{context}");
    assert_eq!(named_by(&file).1, digest_of(&d), "the digest is the page drawing's");
    // the picture is the kernel's page (30 by 40, one color) with the ink on it
    let picture = image::open(project.path().join(".sot/captures/ink-ws-pg-1.png")).unwrap().to_rgb8();
    assert_eq!(picture.dimensions(), (30, 40));
    assert_eq!(picture.get_pixel(2, 2).0, [20, 40, 220]);
    assert_eq!(picture.get_pixel(13, 18).0, sot_protocol::ink::INK_RGB);

    // the kernel says it drew page 2, so a drawing on page 7 is refused and the file goes
    assert_eq!(set_drawing(Some(state.path()), &workspaces, true, &Setter::new(9_005_001), "ws-pg-1", &page(7)).await, Err(selection_code::NOT_AN_IMAGE));
    assert!(!file.exists(), "the refusal removes the file");
    forget(9_005_001);

    // an agent that takes no drawing is refused before its kernel is asked anything
    let quiet = tempfile::tempdir().unwrap();
    workspaces.insert(row_with_kernel(quiet.path(), project.path(), "ws-pg-2", "none", drawn_page(2)));
    assert_eq!(set_drawing(Some(state.path()), &workspaces, true, &Setter::new(9_005_002), "ws-pg-2", &page(2)).await, Err(selection_code::NO_AGENT));
    assert!(!quiet.path().join("asked").exists(), "no kernel request for a row that takes no drawing");
}

/// A share whose connection has ended asks its row's kernel nothing, for a page's words or for a drawing on a page:
/// nobody reads its answer.
#[cfg(unix)]
#[tokio::test]
async fn an_ended_setters_share_asks_its_rows_kernel_nothing() {
    use crate::files::preview::ink_tests::{drawn_page, row_with_kernel};
    let (state, project, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(project.path().join("doc.pdf"), b"%PDF-1.4").unwrap();
    let workspaces = Workspaces::new();
    workspaces.insert(row_with_kernel(dir.path(), project.path(), "ws-gk-1", "claude", drawn_page(2)));
    std::fs::create_dir_all(state_dir_for(state.path(), "ws-gk-1")).unwrap();
    let gone = Setter::new(9_008_001);
    gone.end();

    let text = "alpha beta";
    let words = sot_protocol::ops::SelectedWords {
        node_id: "files:doc.pdf".into(), page: 2, first: 0, last: 1, len: text.len() as u32, digest: selection_digest(text),
    };
    assert_eq!(set_words(Some(state.path()), &workspaces, true, &gone, "ws-gk-1", &words).await, Err(selection_code::PUBLISH_FAILED));
    let d = drawing(InkBase::Figure { node_id: "files:doc.pdf".into(), page: Some(2) }, 30_000);
    assert_eq!(set_drawing(Some(state.path()), &workspaces, true, &gone, "ws-gk-1", &d).await, Err(selection_code::PUBLISH_FAILED));
    assert!(!dir.path().join("asked").exists(), "no kernel request for a share whose connection has ended");
}

/// A PDF page's selected words are published from the page's words as the row's kernel reads them now, through the
/// request a window's words request is, and the file names the page, the file and the text. Words the kernel reads
/// otherwise (another text, another page, a note in place of words) are refused `not_file_text` and withdraw the row's
/// file; a row whose agent takes no text is refused before its kernel is asked anything; the setter's end withdraws it.
#[cfg(unix)]
#[tokio::test]
async fn a_words_selection_is_published_from_the_rows_kernel_or_refused() {
    use crate::files::preview::ink_tests::row_with_kernel;
    use base64::Engine as _;
    use sot_protocol::ops::{SelectedWords, PAGE_WORDS_MIME};
    let answer = |mime: &str, blob: &[u8]| {
        serde_json::json!({"matched": true, "mime": mime, "blob_base64": base64::engine::general_purpose::STANDARD.encode(blob)})
    };
    let words = answer(PAGE_WORDS_MIME, br#"{"page":2,"cut":false,"lines":[[[0,0,1000,1000,"alpha"],[2000,0,3000,1000,"beta"]]]}"#);
    let (state, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dirs = [(); 3].map(|()| tempfile::tempdir().unwrap());
    std::fs::write(project.path().join("doc.pdf"), b"%PDF-1.4").unwrap();
    let workspaces = Workspaces::new();
    workspaces.insert(row_with_kernel(dirs[0].path(), project.path(), "ws-pw-1", "claude", words.clone()));
    workspaces.insert(row_with_kernel(dirs[1].path(), project.path(), "ws-pw-2", "codex", answer("text/markdown", b"# a note")));
    workspaces.insert(row_with_kernel(dirs[2].path(), project.path(), "ws-pw-3", "none", words));
    let file = |id: &str| {
        let folder = state_dir_for(state.path(), id);
        std::fs::create_dir_all(&folder).unwrap();
        folder.join(FILE_NAME)
    };
    let sel = |page: u32, text: &str| SelectedWords {
        node_id: "files:doc.pdf".into(), page, first: 0, last: 1, len: text.len() as u32, digest: selection_digest(text),
    };

    let shared = file("ws-pw-1");
    assert_eq!(set_words(Some(state.path()), &workspaces, true, &Setter::new(9_006_001), "ws-pw-1", &sel(2, "alpha beta")).await, Ok(SelectionState::Held));
    let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&shared).unwrap()).unwrap();
    assert_eq!(doc["systemMessage"], "Selection: doc.pdf page 2");
    let context = doc["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(context.starts_with("The user selected text on page 2 of ") && context.contains("doc.pdf in the Ship of Tools window:\nalpha beta\n"), "{context}");
    let asked = std::fs::read_to_string(dirs[0].path().join("asked")).unwrap();
    let asked: serde_json::Value = serde_json::from_str(asked.lines().next().unwrap()).unwrap();
    assert_eq!(asked["payload"]["params"], serde_json::json!({"page": 2, "words": true}), "the window's own request");

    for (name, bad) in [("another text", sel(2, "alpha beat")), ("another page", sel(3, "alpha beta"))] {
        assert!(set_words(Some(state.path()), &workspaces, true, &Setter::new(9_006_001), "ws-pw-1", &sel(2, "alpha beta")).await.is_ok());
        let got = set_words(Some(state.path()), &workspaces, true, &Setter::new(9_006_001), "ws-pw-1", &bad).await;
        assert_eq!(got, Err(selection_code::NOT_FILE_TEXT), "{name}");
        assert!(!shared.exists(), "{name}: the refusal removes the file");
    }
    assert!(set_words(Some(state.path()), &workspaces, true, &Setter::new(9_006_001), "ws-pw-1", &sel(2, "alpha beta")).await.is_ok());
    forget(9_006_001);
    assert!(!shared.exists(), "the setter's end withdraws it");

    let noted = file("ws-pw-2");
    std::fs::write(&noted, "old").unwrap();
    let got = set_words(Some(state.path()), &workspaces, true, &Setter::new(9_006_002), "ws-pw-2", &sel(2, "alpha beta")).await;
    assert_eq!(got, Err(selection_code::NOT_FILE_TEXT), "a note in place of words");
    assert!(!noted.exists(), "the refusal removes the file");
    let got = set_words(Some(state.path()), &workspaces, true, &Setter::new(9_006_003), "ws-pw-3", &sel(2, "alpha beta")).await;
    assert_eq!(got, Err(selection_code::NO_AGENT));
    assert!(!dirs[2].path().join("asked").exists(), "no kernel request for a row that takes no text");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_drawings_at_once_leave_the_file_naming_the_picture_it_holds() {
    use sot_platform::test_hold::Holds;
    let (state, project, workspaces, folder) = drawing_row("claude", "ws-dr-2");
    let file = folder.join(FILE_NAME);
    let picture = project.path().join(".sot/captures/ink-ws-dr-2.png");
    let (a, b) = (drawing(InkBase::Canvas, 8_000), drawing(InkBase::Canvas, 50_000));
    let draw = |serial: u64, d: Drawing| {
        let (workspaces, root) = (workspaces.clone(), state.path().to_path_buf());
        tokio::spawn(async move { set_drawing(Some(&root), &workspaces, true, &Setter::new(serial), "ws-dr-2", &d).await })
    };

    // The first drawing is held after its picture is written beside the row's, before its rename: the second drawing
    // is composed, renamed and published meanwhile, and the first replaces it once released.
    let arm = Holds::here().arm("agents.selection.publish").key("ws-dr-2").hold(1);
    let first = draw(9_004_001, a.clone());
    arm.reached_async(0).await;
    assert!(draw(9_004_002, b.clone()).await.unwrap().is_ok());
    assert_eq!(named_by(&file).1, digest_of(&b), "the second drawing is published while the first is held");
    arm.release(0);
    assert!(first.await.unwrap().is_ok());

    // The first drawing's picture is the one on disk, and the file names it.
    let apart = tempfile::tempdir().unwrap();
    let files = crate::files::tree::FilesMode::new(apart.path().to_path_buf()).unwrap();
    let alone = crate::files::preview::ink::compose(&files, "alone", &a, None, || Ok(())).unwrap();
    assert_eq!(std::fs::read(&picture).unwrap(), std::fs::read(alone).unwrap(), "the picture holds the first drawing");
    assert_eq!(named_by(&file).1, digest_of(&a), "the file names the picture it holds");
    forget(9_004_001);
    forget(9_004_002);
}

/// A share whose connection has ended changes nothing: a text selection, a clear and a drawing alike leave the file
/// another connection set, and the drawing writes no picture over the one that file names.
#[tokio::test]
async fn a_share_after_its_connections_end_changes_nothing() {
    let (state, project, workspaces, folder) = drawing_row("claude", "ws-dr-3");
    let (file, picture) = (folder.join(FILE_NAME), project.path().join(".sot/captures/ink-ws-dr-3.png"));
    std::fs::write(project.path().join("a.txt"), "alpha\n").unwrap();
    let live = Setter::new(9_007_001);
    let d = drawing(InkBase::Canvas, 30_000);
    assert!(set_drawing(Some(state.path()), &workspaces, true, &live, "ws-dr-3", &d).await.is_ok());
    let (held, drawn) = (std::fs::read(&file).unwrap(), std::fs::read(&picture).unwrap());

    let gone = Setter::new(9_007_002);
    gone.end();
    let text = req("ws-dr-3", Some(sel("files:a.txt", (0, 0), (0, 5), "alpha")));
    assert_eq!(set_selection(Some(state.path()), &workspaces, true, &gone, &text), Err(selection_code::PUBLISH_FAILED));
    assert_eq!(set_selection(Some(state.path()), &workspaces, true, &gone, &req("ws-dr-3", None)), Err(selection_code::PUBLISH_FAILED));
    let other = drawing(InkBase::Canvas, 50_000);
    assert_eq!(set_drawing(Some(state.path()), &workspaces, true, &gone, "ws-dr-3", &other).await, Err(selection_code::PUBLISH_FAILED));
    assert!(std::fs::read(&file).unwrap() == held, "the live connection's file stays");
    assert!(std::fs::read(&picture).unwrap() == drawn, "the picture it names stays");
    live.end();
    assert!(!file.exists(), "the live connection's own end withdraws it");
}
