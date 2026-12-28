use super::*;
use crate::clients::{ClientGuard, Clients};
use crate::rows::{Workspace, Workspaces};
use serde_json::{json, Value};
use sot_protocol::ops::shown_code;
use std::time::{Duration, Instant};

fn window(clients: &Clients, host: &str, role: &str) -> ClientGuard {
    clients.register(
        "c",
        "0.7.0",
        4,
        role.into(),
        Some(host.into()),
        Some("i".into()),
        Some(format!("fe@{host}")),
    )
}

fn png_report(row: &str) -> Value {
    json!({"row": {"workspace_id": row, "covered": false, "preview": {
        "kind": "file", "node_id": "files:a/b.png", "pinned": false,
        "view": {"kind": "image", "zoom": 2.0, "region": {"width": 40, "height": 30, "x": 1, "y": 2, "w": 10, "h": 5}}}}})
}

fn payload(out: HandlerOutput) -> Value {
    assert_eq!(out.len(), 1);
    out.into_iter().next().unwrap().0.payload
}

fn report(clients: &Clients, guard: &ClientGuard, is_window: bool, body: Value) -> Value {
    payload(handle_fe_shown(7, clients, guard.serial(), is_window, body).expect("a reply"))
}

fn read(clients: &Clients, workspaces: &Workspaces) -> Value {
    payload(handle_fe_shown_read(8, clients, workspaces).expect("a reply"))
}

/// The report the roster holds for `guard`'s connection.
fn held(clients: &Clients, guard: &ClientGuard) -> Option<FeShownReq> {
    let snap = clients.snapshot_with_active();
    let info = snap.clients.iter().find(|c| c.serial == guard.serial())?;
    info.shown.as_ref().map(|s| s.0.clone())
}

fn code(v: &Value) -> Option<&str> {
    v.get("code").and_then(Value::as_str)
}

/// A report is stored only from a window's connection, replaces that connection's earlier one, and ends with its
/// connection (wire guarantee 18, server guarantee 17).
#[test]
fn a_report_is_a_windows_own_and_ends_with_its_connection() {
    let clients = Clients::new();
    let win = window(&clients, "desk", "fe");
    let shell = window(&clients, "shell", "cli");

    // a connection that is no window's is answered and stores nothing
    let refused = report(&clients, &shell, false, png_report("ws-1"));
    assert_eq!(code(&refused), Some(shown_code::NOT_A_WINDOW), "{refused}");
    assert!(
        refused["error"].as_str().is_some_and(|w| w.contains("only a window")),
        "{refused}"
    );
    assert_eq!(held(&clients, &shell), None);
    // a payload the decoder refuses is an error and stores nothing
    let bad = handle_fe_shown(
        7,
        &clients,
        win.serial(),
        true,
        json!({"row": {"workspace_id": "w", "covered": 1, "preview": {"kind": "empty"}}}),
    );
    assert!(bad.is_err());
    assert_eq!(held(&clients, &win), None);

    // a window's report is stored and acked, and a later one replaces it
    assert_eq!(report(&clients, &win, true, png_report("ws-1")), json!({"ok": true}));
    let first = held(&clients, &win).expect("held");
    assert_eq!(first.row.as_ref().map(|r| r.workspace_id.as_str()), Some("ws-1"));
    assert_eq!(report(&clients, &win, true, json!({})), json!({"ok": true}));
    assert_eq!(
        held(&clients, &win),
        Some(FeShownReq { row: None }),
        "the later report replaced it, one with no row too"
    );

    // another connection's report is its own, and the connection's end takes it
    let other = window(&clients, "desk2", "fe");
    assert_eq!(held(&clients, &other), None);
    report(&clients, &other, true, png_report("ws-2"));
    let serial = other.serial();
    drop(other);
    assert!(
        clients
            .snapshot_with_active()
            .clients
            .iter()
            .all(|c| c.serial != serial),
        "the roster entry, and its report, are gone"
    );
    assert_eq!(
        held(&clients, &win),
        Some(FeShownReq { row: None }),
        "the other's end touched no one else's report"
    );
}

/// The read answers for the window in use alone (guarantee 13's rule), or says `no_window`, `away` with its computer or
/// `no_report`, even when another window has reported.
#[test]
fn the_read_answers_for_the_window_in_use_or_says_why_not() {
    let workspaces = Workspaces::new();
    let clients = Clients::new();
    let r = read(&clients, &workspaces);
    assert_eq!(code(&r), Some(shown_code::NO_WINDOW), "no window attached: {r}");
    assert!(
        r["error"]
            .as_str()
            .is_some_and(|w| w.contains("no window is connected")),
        "{r}"
    );

    let t0 = Instant::now();
    let desk = window(&clients, "desk", "fe");
    let laptop = window(&clients, "laptop", "fe");
    report(&clients, &desk, true, png_report("ws-1"));
    // the window in use (the laptop, used last) has reported nothing: no_report, though the desk has
    clients.inner.lock().unwrap().report(desk.serial(), t0);
    clients
        .inner
        .lock()
        .unwrap()
        .report(laptop.serial(), t0 + Duration::from_secs(60));
    let r = read(&clients, &workspaces);
    assert_eq!(code(&r), Some(shown_code::NO_REPORT), "{r}");
    assert!(
        r["error"]
            .as_str()
            .is_some_and(|w| w.contains("fe@laptop") && w.contains("has not said what it shows")),
        "{r}"
    );

    // once it reports it answers, and not with the desk's report
    report(&clients, &laptop, true, json!({}));
    let r = read(&clients, &workspaces);
    assert!(r.get("error").is_none(), "{r}");
    assert_eq!(
        (r["window"].as_str(), r["why"].as_str()),
        (Some("fe@laptop"), Some("last-used"))
    );
    assert!(r.get("row").is_none(), "it reported no row");

    // the window used last is away: the read names its computer and answers for no other window
    drop(laptop);
    let r = read(&clients, &workspaces);
    assert_eq!(code(&r), Some(shown_code::AWAY), "{r}");
    assert!(
        r["error"]
            .as_str()
            .is_some_and(|w| w.contains("laptop") && w.contains("not connected")),
        "{r}"
    );
}

/// The read names the row by rows' resolution, the file by files' read resolver (the path, and the path in the project,
/// none for a node the resolver refuses), the report's age and the window's last use.
#[test]
fn the_read_names_the_row_the_file_and_the_ages() {
    let project = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new();
    let mut row = Workspace::from_label(
        "shown",
        project.path().to_path_buf(),
        false,
        "claude".into(),
        String::new(),
        String::new(),
    );
    row.workspace_id = "ws-shown-1".to_string();
    let ws = workspaces.insert(row);
    let root = ws.files_mode().unwrap().root_path().to_path_buf();

    let clients = Clients::new();
    let win = window(&clients, "desk", "fe");
    let now = Instant::now();
    // the window's last use 40 s ago, a report 7 s old
    clients
        .inner
        .lock()
        .unwrap()
        .report(win.serial(), now - Duration::from_secs(40));
    report(&clients, &win, true, png_report(&ws.slug));
    {
        let mut g = clients.inner.lock().unwrap();
        let info = g.by_conn.get_mut(&win.serial()).unwrap();
        let (req, _) = &**info.shown.as_ref().unwrap();
        info.shown = Some(std::sync::Arc::new((req.clone(), now - Duration::from_secs(7))));
    }
    let r = read(&clients, &workspaces);
    assert!(r.get("error").is_none(), "{r}");
    assert_eq!(
        (r["window"].as_str(), r["why"].as_str()),
        (Some("fe@desk"), Some("last-used"))
    );
    assert!(r["used_s"].as_u64().is_some_and(|s| (40..=41).contains(&s)), "{r}");
    assert!(r["report_s"].as_u64().is_some_and(|s| (7..=8).contains(&s)), "{r}");
    // the row, named by the slug it was reported under, is answered by its id and slug; the file by the resolver
    assert_eq!(r["row"]["workspace_id"], ws.workspace_id.as_str());
    assert_eq!(r["row"]["slug"], ws.slug.as_str());
    assert_eq!(r["row"]["covered"], false);
    assert_eq!(r["row"]["preview"]["view"]["kind"], "image");
    // the path is the computer's own spelling: `\` between its parts on Windows
    assert_eq!(r["row"]["path"], root.join("a").join("b.png").to_string_lossy().as_ref());
    assert_eq!(r["row"]["in_project"], "a/b.png");

    // a row the daemon does not know is answered by the id reported, with no slug and no path
    report(&clients, &win, true, png_report("ws-unknown"));
    let r = read(&clients, &workspaces);
    assert_eq!(r["row"]["workspace_id"], "ws-unknown");
    assert!(
        r["row"].get("slug").is_none() && r["row"].get("path").is_none() && r["row"].get("in_project").is_none(),
        "{r}"
    );

    // a node the resolver refuses has no path, and a preview with no file has none either
    let mut body = png_report(&ws.workspace_id);
    body["row"]["preview"]["node_id"] = json!("files:../outside.png");
    report(&clients, &win, true, body);
    let r = read(&clients, &workspaces);
    assert_eq!(r["row"]["workspace_id"], ws.workspace_id.as_str());
    assert!(
        r["row"].get("path").is_none() && r["row"].get("in_project").is_none(),
        "{r}"
    );
    let mut body = png_report(&ws.workspace_id);
    body["row"]["preview"] = json!({"kind": "canvas"});
    report(&clients, &win, true, body);
    let r = read(&clients, &workspaces);
    assert_eq!(r["row"]["preview"]["kind"], "canvas");
    assert!(r["row"].get("path").is_none(), "{r}");
}

/// The other computers' widgets that a window tells are kept on its connection in place of its last and given to its own page alone; a
/// connection that is no window's tells none, and they end with the connection, so a window that comes back tells them again.
#[test]
fn a_windows_page_is_given_what_that_window_told_of_other_computers_widgets() {
    let clients = Clients::new();
    let (win, other, shell) = (window(&clients, "desk", "fe"), window(&clients, "lap", "fe"), window(&clients, "shell", "cli"));
    let tell = |guard: &ClientGuard, is_window: bool, rows: &[&str]| {
        let sessions: Vec<Value> = rows.iter().map(|row| json!({"host": "host-b", "row": row, "widgets": []})).collect();
        payload(handle_fe_widgets(7, &clients, guard.serial(), is_window, json!({"sessions": sessions})).expect("a reply"))
    };
    let given = |guard: &ClientGuard| clients.declared_widgets(guard.site_owner()).into_iter().map(|s| s.row).collect::<Vec<_>>();
    assert_eq!(code(&tell(&shell, false, &["ws-1"])), Some(shown_code::NOT_A_WINDOW));
    assert_eq!(given(&shell), Vec::<String>::new());
    assert_eq!(tell(&win, true, &["ws-1", "ws-2"])["ok"], true);
    assert_eq!((given(&win), given(&other)), (vec!["ws-1".to_string(), "ws-2".to_string()], Vec::new()));
    tell(&win, true, &["ws-3"]);
    assert_eq!(given(&win), ["ws-3"]);
    let owner = win.site_owner();
    drop(win);
    let back = window(&clients, "desk", "fe");
    assert_eq!((back.site_owner(), given(&back)), (owner, Vec::new()), "the page is the window's still, and nothing is told yet");
}
