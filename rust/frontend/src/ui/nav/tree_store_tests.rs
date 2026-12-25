use super::*;

#[test]
fn initial_mode_resumes_the_persisted_mode_unless_the_cli_names_one() {
    assert_eq!(initial_mode(None, Some("sessions"), false), Mode::Sessions);
    assert_eq!(initial_mode(None, Some("projects"), false), Mode::Projects);
    assert_eq!(initial_mode(Some("projects"), Some("files"), false), Mode::Projects);
    assert_eq!(initial_mode(Some("hosts"), Some("modules"), false), Mode::Hosts);
    assert_eq!(initial_mode(Some("files"), Some("sessions"), false), Mode::Files);
    assert_eq!(initial_mode(None, None, false), Mode::Files);
    assert_eq!(initial_mode(None, Some("bogus"), false), Mode::Files);
    assert_eq!(initial_mode(None, Some("sessions"), true), Mode::Files);
    assert_eq!(initial_mode(Some("hosts"), Some("modules"), true), Mode::Hosts);
}

/// The mode names the window persists and `--start-mode` reads: each
/// `label()` round-trips through `initial_mode`.
#[test]
fn mode_label_names_each_mode() {
    for (m, name) in [
        (Mode::Files, "files"),
        (Mode::Modules, "modules"),
        (Mode::Sessions, "sessions"),
        (Mode::Hosts, "hosts"),
        (Mode::Projects, "projects"),
    ] {
        assert_eq!(m.label(), name);
        assert_eq!(initial_mode(Some(m.label()), None, false), m);
    }
    // Names are matched exactly: case and aliases are not folded.
    assert_eq!(initial_mode(Some("Hosts"), None, false), Mode::Files);
    assert_eq!(initial_mode(Some("SESSIONS"), None, false), Mode::Files);
    assert_eq!(initial_mode(Some("module"), None, false), Mode::Files);
}

/// Pins the workspace-identity equivalences the deleted
/// `tree_matches_active_ws` test pinned, now expressed as tree-KEY
/// equality — the comparison every install route makes. Same semantics:
/// same named ws → same slot; both daemon-default → same slot;
/// default-vs-named (either direction) and named-vs-other-named →
/// different slots.
#[test]
fn tree_key_normalization_covers_default_and_mismatch() {
    // No default slug known (boot): only None means the default ws.
    // ADR 0042 L2a: mode_scope takes a WsKey now -- pin a fixed host so
    // this test still isolates the slug-collapse behavior it's for.
    let k = |ws: Option<&str>| -> TreeKey {
        let wk: WsKey = ("h".to_string(), ws_key_of(ws, None));
        (Mode::Files, mode_scope(Mode::Files, &wk))
    };
    assert_eq!(k(Some("demo-a")), k(Some("demo-a")));
    assert_eq!(k(None), k(None));
    // The original desync: demo-b reply while demo-a is active
    // → different key → parks in its own slot, can't clobber.
    assert_ne!(k(Some("demo-b")), k(Some("demo-a")));
    assert_ne!(k(None), k(Some("demo-a")));
    assert_ne!(k(Some("demo-a")), k(None));
    // The wire's None must normalize to the SAME literal
    // `current_workspace_key` uses for the default workspace.
    assert_eq!(ws_key_of(None, None), "<default>");
    // DEFAULT-SLUG ALIASING: the daemon default is addressable two ways
    // — `None` (startup) and `Some(default_slug)` (cycling /
    // Sessions-Enter). Both MUST collapse to the same key, or one
    // physical workspace splits into two slots (cursor reset +
    // duplicate root on every cycle to the default).
    assert_eq!(ws_key_of(None, Some("mypkg")), "<default>");
    assert_eq!(ws_key_of(Some("mypkg"), Some("mypkg")), "<default>");
    assert_eq!(
        ws_key_of(Some("mypkg"), Some("mypkg")),
        ws_key_of(None, Some("mypkg"))
    );
    // A NON-default slug is untouched by the collapse.
    assert_eq!(ws_key_of(Some("mypkg"), Some("other")), "mypkg");
    // Mode is half the key: same ws, different mode → different slot
    // (the set_flat hole — a Modules scan can never key to a Files view).
    let wk_a: WsKey = ("h".to_string(), "a".to_string());
    assert_ne!(
        (Mode::Files, mode_scope(Mode::Files, &wk_a)),
        (Mode::Modules, mode_scope(Mode::Modules, &wk_a))
    );
    // Sessions/Hosts are machine-level: Global, workspace-independent
    // (and host-independent — the tree isn't per-host in scope).
    let wk_ws_a: WsKey = ("h".to_string(), "wsA".to_string());
    let wk_ws_b: WsKey = ("h".to_string(), "wsB".to_string());
    assert_eq!(
        mode_scope(Mode::Sessions, &wk_ws_a),
        mode_scope(Mode::Sessions, &wk_ws_b)
    );
    let wk_any: WsKey = ("h".to_string(), "anything".to_string());
    assert_eq!(mode_scope(Mode::Hosts, &wk_any), TreeScope::Global);
}

/// TreeStore slot isolation + round-trip: an install into one key's slot
/// can't touch another key's; stash/take round-trips rows, cursor, and
/// scroll (per-mode cursor persistence rides on exactly this); a missing
/// key takes as None (a first visit gets an empty view, never another
/// slot's rows — the Modules→Files restore-validity hole).
#[test]
fn tree_store_isolates_slots_and_round_trips() {
    let mut store = TreeStore::new();
    let key_files_a: TreeKey = (
        Mode::Files,
        TreeScope::Workspace(("h".to_string(), "wsA".to_string())),
    );
    let key_files_b: TreeKey = (
        Mode::Files,
        TreeScope::Workspace(("h".to_string(), "wsB".to_string())),
    );
    let key_mods_a: TreeKey = (
        Mode::Modules,
        TreeScope::Workspace(("h".to_string(), "wsA".to_string())),
    );
    let key_sessions: TreeKey = (Mode::Sessions, TreeScope::Global);

    // Install into (Files, wsA) — as the routed non-active branch does.
    store.slot_mut(key_files_a.clone()).view.set_root(
        node("files:", "a", true),
        vec![node("files:x.jl", "x.jl", false)],
    );
    // (a) another workspace's Files slot is untouched…
    assert!(store.take(&key_files_b).is_none());
    // (b) …and so is the SAME workspace's Modules slot (mode is in the key).
    store
        .slot_mut(key_mods_a.clone())
        .view
        .set_flat(vec![TreeRow {
            node: node("modules:M", "M", false),
            depth: 0,
            expanded: false,
        }]);
    // (e) the Global Sessions slot is independent of any workspace slot.
    store
        .slot_mut(key_sessions.clone())
        .view
        .set_root(node("sessions:", "s", true), Vec::new());

    // Round-trip preserves rows + cursor + scroll (per-mode cursor
    // persistence is exactly this).
    let mut slot = store.take(&key_files_a).expect("wsA Files slot present");
    assert_eq!(slot.view.rows().len(), 2);
    slot.view.select(1);
    slot.scroll = 7;
    store.stash(key_files_a.clone(), slot);
    let again = store.take(&key_files_a).expect("round-trip");
    assert_eq!(again.view.rows()[1].node.id, "files:x.jl");
    assert_eq!(again.view.selected(), 1);
    assert_eq!(again.scroll, 7);

    // The Modules slot still holds ONLY modules rows; taking the (now
    // consumed) Files key yields None — a Files visit after this can
    // never be handed modules: rows.
    assert!(store.take(&key_files_a).is_none());
    let mods = store.take(&key_mods_a).expect("wsA Modules slot present");
    assert!(mods
        .view
        .rows()
        .iter()
        .all(|r| r.node.id.starts_with("modules:")));
    assert!(store.take(&key_sessions).is_some());
}

/// The hub's answer takes the cursor's row away: the cursor stays in the innermost project it was in that is still listed, at its
/// place there or on that project's last row, whatever else came or went in the list. Where that project is gone too, and on a row
/// in no project, it keeps its place in the list; beneath a project's place it goes to the nearest row above it there; and on an
/// ended chat that is gone to the ended chat after it, else to the nearest row before it in its project. A chat that ends or runs
/// again is the same row, and keeps the cursor.
#[test]
fn a_cursor_whose_row_is_gone_stays_in_its_project() {
    // Each row its depth, its kind's first letters and its name, which is its identity.
    let rows = |list: &str| -> Vec<TreeRow> {
        let row = |spec: &str| {
            let (kind, id) = spec.trim_start().split_once(' ').expect("a kind and a name");
            let kind = match kind {
                "p" => "project",
                "g" => "project_group",
                "t" => "project_task",
                "l" => "place",
                "e" => "place_entry",
                "s" => "session",
                "c" => "chat_ended",
                _ => "other",
            };
            let depth = (spec.len() - spec.trim_start().len()) / 2;
            TreeRow { node: TreeNode { kind: kind.into(), ..node(id, id, false) }, depth, expanded: false }
        };
        list.split('\n').filter(|spec| !spec.trim().is_empty()).map(row).collect()
    };
    let atlas = "p atlas\n  g goals\n    t t1\n    t t2\n    t t3\n    t t4\n  g chats\n  g last\n";
    let short = "p atlas\n  g goals\n  g chats\n  g last\n";
    let twice = "p atlas\n  g goals\n  g last\np beacon\n  p beacon/atlas\n    g b-goals\n      t b1\n      t b2\n    g b-last\n  g beacon-last\np delta\n";
    let twice_short = "p atlas\n  g goals\n  g last\np beacon\n  p beacon/atlas\n    g b-goals\n    g b-last\n  g beacon-last\np delta\n";
    let table = [
        ("its place, still in the project", format!("{atlas}p beacon\no sandbox"), "t1", format!("{short}p beacon\no sandbox"), "chats"),
        ("past the project's end", format!("{atlas}p beacon\no sandbox"), "t2", format!("{short}p beacon\no sandbox"), "last"),
        ("far past it", format!("{atlas}p beacon\no sandbox"), "t4", format!("{short}p beacon\no sandbox"), "last"),
        ("rows came above the project", format!("p ahead\n{atlas}o sandbox"), "t1", format!("p ahead\n  g a1\n  g a2\n  g a3\n  g a4\n{short}o sandbox"), "chats"),
        ("rows went above the project", format!("p ahead\n  g a1\n  g a2\n{atlas}o sandbox"), "t4", format!("p ahead\n{short}p beacon\no sandbox"), "last"),
        ("the project is closed", format!("{atlas}p beacon"), "t2", "p atlas\np beacon".into(), "atlas"),
        ("a project listed twice, in its second place", twice.into(), "b2", twice_short.into(), "b-last"),
        ("a part taken out of its project", twice.into(), "b1", "p atlas\n  g goals\n  g last\np beacon\n  g beacon-last\np delta".into(), "beacon-last"),
        ("the project is gone too", format!("{atlas}p beacon\n  g b1\n  g b2\no sandbox"), "t1", "p beacon\n  g b1\n  g b2\no sandbox".into(), "b2"),
        ("gone with everything beneath", format!("{atlas}o sandbox"), "t4", "o sandbox".into(), "sandbox"),
        ("in no project", "o others\no one\no two\no three".into(), "one", "o others\no two\no three".into(), "two"),
        ("beneath a place", "p atlas\n  g data\n    l run\n      e run/a\n        e run/a/b\n  g last\np beacon".into(), "run/a/b", "p atlas\n  g data\n    l run\n  g last\np beacon".into(), "run"),
        ("beneath a place that is gone", "p atlas\n  g data\n    l run\n      e run/a\n  g last\np beacon".into(), "run/a", "p atlas\n  g data\n  g last\np beacon".into(), "last"),
        ("a chat that ends, a goal dropped above it", "p atlas\n  g goals\n    t t1\n    t t2\n  g chats\n    s one\n    s two\np beacon".into(), "one", "p atlas\n  g goals\n  g chats\n    s two\n    c one\np beacon".into(), "one"),
        ("an ended chat gone, one after it", "p atlas\n  g chats\n    s run\n    c one\n    c two\n  g last\np beacon".into(), "one", "p atlas\n  g chats\n    s run\n    c two\n  g last\np beacon".into(), "two"),
        ("the last ended chat gone", "p atlas\n  g chats\n    s run\n    c one\n  g last\np beacon".into(), "one", "p atlas\n  g chats\n    s run\n  g last\np beacon".into(), "run"),
        ("an ended chat gone with its project", "p ahead\n  g a1\np atlas\n  g chats\n    c one\np beacon\n  g b1\n  g b2\n  g b3".into(), "one", "p ahead\n  g a1\np beacon\n  g b1\n  g b2\n  g b3".into(), "b2"),
        ("an ended chat gone with a part", "p atlas\n  g parts\n    p part\n      g chats\n        c one\n  g last\np beacon".into(), "one", "p atlas\n  g parts\n  g last\np beacon".into(), "parts"),
    ];
    for (what, before, cursor, after, want) in table {
        let mut nav = Navigation::new(Mode::Projects);
        nav.install_projects(rows(&before));
        let at = nav.tree().rows().iter().position(|r| r.node.id == cursor).unwrap_or_else(|| panic!("{what}: no row {cursor}"));
        nav.select(at);
        nav.install_projects(rows(&after));
        assert_eq!(nav.tree().rows()[nav.tree().selected()].node.id, want, "{what}");
    }
}
