use super::*;

/// A probe is bounded as a whole by `PROBE_TIMEOUT`, its two dials together: a daemon that answers
/// `version.query` after 2 s and never answers `workspace.list` ends the probe within the one 3 s bound, an `Up`
/// row with no rows.
#[cfg(unix)]
#[test]
fn a_probe_ends_within_its_one_bound() {
    use std::io::{BufRead, Write};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.sock");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let _daemon = std::thread::spawn(move || {
        let mut held = Vec::new();
        for conn in listener.incoming().take(2) {
            let mut conn = conn.unwrap();
            let mut reader = std::io::BufReader::new(conn.try_clone().unwrap());
            let mut answer = |frame: sot_protocol::Frame| {
                let mut line = serde_json::to_vec(&frame).unwrap();
                line.push(b'\n');
                conn.write_all(&line).unwrap();
            };
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            answer(sot_protocol::Frame::res(0, sot_protocol::op::HELLO, serde_json::json!({})));
            line.clear();
            reader.read_line(&mut line).unwrap();
            if line.contains(sot_protocol::op::VERSION_QUERY) {
                std::thread::sleep(Duration::from_secs(2));
                let daemon = serde_json::json!({ "app_version": "probe", "protocol": 4, "lane_build": "probe", "host": "probe-host" });
                answer(sot_protocol::Frame::res(1, sot_protocol::op::VERSION_QUERY, serde_json::json!({ "daemon": daemon, "clients": [] })));
            }
            held.push(reader);
        }
        std::thread::sleep(Duration::from_secs(20));
    });
    let began = std::time::Instant::now();
    let probe = probe_blocking(&format!("unix:{}", path.display()), "probe-host");
    let took = began.elapsed();
    println!("probe-bound: {probe:?} after {took:?}");
    assert!(matches!(&probe, Probe::Up { rows, .. } if rows.is_empty()), "{probe:?}");
    assert!(took < Duration::from_millis(3500), "the probe took {took:?}, past its one {PROBE_TIMEOUT:?} bound");
}

fn host(name: &str, daemon: bool, frontend: bool) -> HostDecl {
    HostDecl { name: name.to_string(), daemon, frontend }
}

fn cv(role: &str, host: &str, active: bool) -> ClientVersion {
    ClientVersion {
        client_id: format!("{role}-{host}"),
        app_version: "0.6.0".to_string(),
        protocol: sot_protocol::PROTOCOL_VERSION,
        host: Some(host.to_string()),
        role: role.to_string(),
        instance: None,
        name: Some(format!("{role}@{host}")),
        active,
        sessions: None,
    }
}

fn ws(phase: Option<&str>, account: &str) -> WorkspaceListEntry {
    WorkspaceListEntry {
        workspace_id: "ws-1".to_string(),
        slug: "proj".to_string(),
        label: "proj".to_string(),
        project_root: "/tmp/proj".to_string(),
        canonical_root: None,
        session_name: "sot-be-proj".to_string(),
        kernel_running: false,
        is_default: true,
        autostart_claude: false,
        agent: "none".to_string(),
        codex_terminal_only: false,
        agent_name: String::new(),
        agent_handle: String::new(),
        task: String::new(),
        agent_state: String::new(),
        agent_summary: String::new(),
        agent_status_at: String::new(),
        active_at: "2026-01-01T00:00:00Z".to_string(),
        repl_state: String::new(),
        repl_survives: false,
        runtime: "tmux".to_string(),
        state_dir: None,
        phase: phase.map(str::to_string),
        activation_error: None,
        account: account.to_string(),
        not_woken_by_mail: false,
        mail_waits_for_prompt: false,
        mail_withheld_reason: String::new(),
        project: None,
        widget: None,
        widgets: Vec::new(),
        project_chat: false,
    }
}

/// The plan's own worked example (§E): a hub answering directly, a
/// shell-only sampled host with no daemon at all (its CLIENTS borrowed
/// from the hub's bridge roster), and a `frontend`+`daemon` host this
/// box structurally can't dial (D8) whose CLIENTS instead show it
/// attached to the hub as an `fe`. No daemon involved — every input is
/// a hand-built fixture.
fn example_topology() -> Topology {
    Topology {
        hub: "hub-a".to_string(),
        hosts: vec![host("hub-a", true, false), host("server-a", false, false), host("laptop", true, true)],
        monitor: vec![("server-a".to_string(), String::new())],
        warnings: Vec::new(),
    }
}

#[test]
fn renders_the_plans_worked_example_declared_and_derived_columns() {
    let topo = example_topology();
    let mut probes = BTreeMap::new();
    probes.insert(
        "hub-a".to_string(),
        Probe::Up {
            build: "0.6.0-rc.29".to_string(),
            reported_host: "hub-a".to_string(),
            clients: vec![cv("fe", "desktop", true), cv("fe", "laptop", false), cv("bridge", "server-a", false), cv("bridge", "server-a", false)],
            rows: vec![ws(Some("READY"), ""); 3],
            update: None,
            hub_link: None,
        },
    );
    // `laptop` never gets a `Probe` at all — this fixture simply omits
    // one, as `gather` does for a declared-daemon host it has no
    // endpoint for (`frontend=true` is NOT such a case any more:
    // `dialable_hosts` is `daemon` alone). `report` must read
    // `NotDialable` purely from the declared flags plus that absence.
    let rep = report(&topo, &probes);
    let text = render_text(&rep);

    assert!(text.contains("hub-a hub,daemon 0.6.0-rc.29 up (host: hub-a) 3 (ready:3)"), "{text}");
    assert!(text.contains("server-a shell,sampled - -"), "{text}");
    assert!(text.contains("bridge@server-a \u{d7}2"), "server-a should show the hub's bridge count: {text}");
    assert!(text.contains("laptop daemon,frontend not dialable here - "), "{text}");
    assert!(text.contains("fe@laptop"), "laptop should show attached-to-hub-as-fe from the hub's own roster: {text}");
    assert!(text.contains("fe@desktop \u{d7}1 ACTIVE") || text.contains("fe@desktop ACTIVE"), "the active fe must be marked: {text}");
    assert!(text.ends_with("active frontend of the hub: fe@desktop\n"), "{text}");
}

/// Accounts brief (v0.6.0): the ROWS cell names a non-default
/// account, but a table with only default-account rows stays exactly
/// as compact as it always has (no trailing "accounts: " noise at
/// all — never an empty parenthetical).
#[test]
fn rows_cell_names_a_non_default_account_but_stays_compact_without_one() {
    let topo = Topology { hub: "hub-a".to_string(), hosts: vec![host("hub-a", true, false)], monitor: Vec::new(), warnings: Vec::new() };
    let mut probes = BTreeMap::new();
    probes.insert(
        "hub-a".to_string(),
        Probe::Up {
            build: "0.6.0-rc.29".to_string(),
            reported_host: "hub-a".to_string(),
            clients: Vec::new(),
            rows: vec![ws(Some("READY"), ""), ws(Some("READY"), "team"), ws(Some("READY"), "team")],
            update: None,
            hub_link: None,
        },
    );
    let text = render_text(&report(&topo, &probes));
    assert!(text.contains("3 (ready:3) accounts: team:2"), "{text}");

    let mut default_only_probes = BTreeMap::new();
    default_only_probes.insert(
        "hub-a".to_string(),
        Probe::Up { build: "0.6.0-rc.29".to_string(), reported_host: "hub-a".to_string(), clients: Vec::new(), rows: vec![ws(Some("READY"), ""); 2], update: None, hub_link: None },
    );
    let default_only_text = render_text(&report(&topo, &default_only_probes));
    assert!(default_only_text.contains("2 (ready:2) - not reported\n"), "{default_only_text}");
    assert!(!default_only_text.contains("accounts:"), "{default_only_text}");
}

#[test]
fn a_host_with_no_daemon_flag_at_all_is_never_probed_and_renders_a_dash() {
    let topo = Topology { hub: "hub-a".to_string(), hosts: vec![host("hub-a", true, false), host("shell-only", false, false)], monitor: Vec::new(), warnings: Vec::new() };
    let mut probes = BTreeMap::new();
    probes.insert("hub-a".to_string(), Probe::Up { build: "0.6.0".to_string(), reported_host: "hub-a".to_string(), clients: Vec::new(), rows: Vec::new(), update: None, hub_link: None });
    let rep = report(&topo, &probes);
    let row = rep.rows.iter().find(|r| r.host == "shell-only").expect("row present");
    assert_eq!(row.daemon, DaemonCell::NotDeclared);
    assert_eq!(row.rows, None);
    assert!(row.clients.is_empty());
}

#[test]
fn an_unreachable_daemon_host_is_printed_never_omitted() {
    let topo = Topology { hub: "hub-a".to_string(), hosts: vec![host("hub-a", true, false), host("dead-box", true, false)], monitor: Vec::new(), warnings: Vec::new() };
    let mut probes = BTreeMap::new();
    probes.insert("hub-a".to_string(), Probe::Up { build: "0.6.0".to_string(), reported_host: "hub-a".to_string(), clients: Vec::new(), rows: Vec::new(), update: None, hub_link: None });
    probes.insert("dead-box".to_string(), Probe::Unreachable("connection refused".to_string()));
    let rep = report(&topo, &probes);
    let text = render_text(&rep);
    assert!(text.contains("dead-box daemon unreachable: connection refused"), "{text}");
}

#[test]
fn hub_unreachable_makes_active_frontend_honestly_unknown_not_none() {
    let topo = example_topology();
    let probes: BTreeMap<String, Probe> = BTreeMap::new(); // nothing answered
    let rep = report(&topo, &probes);
    assert!(!rep.hub_reachable);
    assert_eq!(rep.active_frontend_of_hub, None);
    assert!(render_text(&rep).ends_with("active frontend of the hub: unknown (hub not reachable from here)\n"));
}

#[test]
fn json_round_trips_the_same_facts_as_the_text_table() {
    let topo = example_topology();
    let mut probes = BTreeMap::new();
    probes.insert("hub-a".to_string(), Probe::Up { build: "0.6.0-rc.29".to_string(), reported_host: "hub-a".to_string(), clients: vec![cv("fe", "desktop", true)], rows: vec![ws(None, "")], update: None, hub_link: None });
    let rep = report(&topo, &probes);
    let json = render_json(&rep);
    let v: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    assert_eq!(v["active_frontend_of_hub"], "fe@desktop");
    assert_eq!(v["hub_reachable"], true);
    let hub_row = v["rows"].as_array().unwrap().iter().find(|r| r["host"] == "hub-a").unwrap();
    assert_eq!(hub_row["daemon_state"], "up");
    assert_eq!(hub_row["rows_total"], 1);
}

/// Each row of the table ends with what its daemon says of its own update, in the wire's one text; a daemon that
/// answered without one (a daemon built before it told one) reads `not reported`, and a row whose daemon was not asked or did not
/// answer has a dash. The five columns before it and the last line stay where they were, and `--json` carries the
/// same state as this sotd read it. A state its daemon could not read from disk just now says so, and a reason that
/// holds a newline or an escape sequence adds no row and moves no cursor.
#[test]
fn each_row_ends_with_its_update_state_and_an_older_daemon_reads_not_reported() {
    use sot_protocol::ops::UpdatePhase;
    let topo = Topology {
        hub: "hub-a".to_string(),
        hosts: vec![host("hub-a", true, false), host("old-box", true, false), host("dead-box", true, false), host("server-a", false, false), host("laptop", true, true)],
        monitor: vec![("gpu".to_string(), "other@gpu-box".to_string())],
        warnings: Vec::new(),
    };
    let ready = UpdateState {
        version: "0.7.4".to_string(),
        detail: "applies when that computer's sotd.service next starts (a start of Ship of Tools there, or a restart of the service)".to_string(),
        checked_s: Some(3 * 3600),
        ..UpdateState::of(UpdatePhase::Ready)
    };
    let up = |host: &str, update: Option<UpdateState>| Probe::Up { build: "0.7.3".to_string(), reported_host: host.to_string(), clients: Vec::new(), rows: Vec::new(), update, hub_link: None };
    let mut probes = BTreeMap::new();
    probes.insert("hub-a".to_string(), up("hub-a", Some(ready.clone())));
    probes.insert("old-box".to_string(), up("old-box", None));
    probes.insert("dead-box".to_string(), Probe::Unreachable("connection refused".to_string()));
    let rep = report(&topo, &probes);

    let text = render_text(&rep);
    let lines: Vec<&str> = text.lines().collect();
    let want = [
        "HOST DECLARED DAEMON ROWS CLIENTS UPDATE",
        "hub-a hub,daemon 0.7.3 up (host: hub-a) 0 - 0.7.4 ready: applies when that computer's sotd.service next starts (a start of Ship of Tools there, or a restart of the service)",
        "old-box daemon 0.7.3 up (host: old-box) 0 - not reported",
        "dead-box daemon unreachable: connection refused - - -",
        "server-a shell - - - -",
        "laptop daemon,frontend not dialable here - - -",
        "gpu monitor-only other@gpu-box - - - -",
        "active frontend of the hub: none",
    ];
    assert_eq!(lines, want, "{text}");

    // An up-to-date daemon says when it was checked, and one with checks off says why.
    let cell = |state: UpdateState| {
        let mut probes = BTreeMap::new();
        probes.insert("hub-a".to_string(), up("hub-a", Some(state)));
        render_text(&report(&topo, &probes)).lines().nth(1).unwrap().to_string()
    };
    assert!(cell(UpdateState { checked_s: Some(3 * 3600), ..UpdateState::of(UpdatePhase::None) }).ends_with(" - up to date (checked 3 h ago)"));
    assert!(cell(UpdateState { detail: "dev build".to_string(), ..UpdateState::of(UpdatePhase::Off) }).ends_with(" - off: dev build"));
    assert!(cell(UpdateState { unread: true, ..UpdateState::of(UpdatePhase::Unchecked) }).ends_with(" - not checked yet; as last read, the disk did not answer in time"));

    // A reason as a file or a child's output can hold it, read from the wire as a probe reads it: one row, no control byte.
    let hostile: UpdateState = serde_json::from_value(serde_json::json!({
        "phase": "not_applied", "version": "9.9.9",
        "detail": "armed over 9.9.7\nforged-host hub,daemon 9.9.9 up (host: forged) 0 - up to date \u{1b}[2K\u{1b}[31mRED; it no longer fits",
    }))
    .unwrap();
    let mut probes = BTreeMap::new();
    probes.insert("hub-a".to_string(), up("hub-a", Some(hostile)));
    let table = render_text(&report(&topo, &probes));
    assert_eq!(table.lines().count(), want.len(), "a reason added a row: {table}");
    assert!(!table.chars().any(|c| c.is_control() && c != '\n'), "a control character reached the table: {table:?}");
    assert!(table.lines().nth(1).unwrap().ends_with("9.9.9 not applied: armed over 9.9.7 forged-host hub,daemon 9.9.9 up (host: forged) 0 - up to date  [2K [31mRED; it no longer fits"), "{table}");

    let v: serde_json::Value = serde_json::from_str(&render_json(&rep)).expect("valid json");
    let row = |host: &str| v["rows"].as_array().unwrap().iter().find(|r| r["host"] == host).unwrap().clone();
    assert_eq!(row("hub-a")["daemon_update"], serde_json::to_value(&ready).unwrap(), "the state as this sotd read it");
    assert_eq!(row("hub-a")["daemon_update"]["phase"], "ready");
    for none in ["old-box", "dead-box", "server-a", "laptop", "gpu"] {
        assert!(row(none)["daemon_update"].is_null(), "{none}: {}", row(none));
    }
}

/// A daemon that lists Codex sessions as not woken by mail gets one line each, after the table and before the last line:
/// the host, the session and the command that starts its agent again. A host with none, a daemon that listed none and a
/// host nobody answered add nothing, and the table is as it was. A slug is data from another computer's daemon: a newline or an
/// escape in it becomes a space, so it adds no line and moves no cursor. `--json` carries the slugs for each host, an empty
/// list where there are none.
#[test]
fn a_daemon_that_lists_a_codex_session_not_woken_by_mail_gets_a_line_naming_the_restart() {
    let topo = example_topology();
    let marked = |slug: &str| WorkspaceListEntry { slug: slug.to_string(), not_woken_by_mail: true, ..ws(Some("ready"), "") };
    let mut probes = BTreeMap::new();
    probes.insert(
        "hub-a".to_string(),
        Probe::Up {
            build: "0.7.4".to_string(),
            reported_host: "hub-a".to_string(),
            clients: vec![cv("fe", "desktop", true)],
            rows: vec![marked("alpha"), ws(Some("ready"), ""), marked("be\nta\u{1b}[31m")],
            update: None,
            hub_link: None,
        },
    );
    let plain = {
        let mut other = probes.clone();
        other.insert("hub-a".to_string(), Probe::Up { build: "0.7.4".to_string(), reported_host: "hub-a".to_string(), clients: vec![cv("fe", "desktop", true)], rows: vec![ws(Some("ready"), "")], update: None, hub_link: None });
        render_text(&report(&topo, &other))
    };
    let text = render_text(&report(&topo, &probes));
    let line = |slug: &str| format!("hub-a: {slug} is not woken by mail: its Codex agent started without Ship of Tools' Codex hooks, so mail waits for its next turn; sot-fe restart {slug} on hub-a starts it again in a new conversation\n");
    let want = format!("{}{}", line("alpha"), line("be ta [31m"));
    let (table, last) = text.split_at(text.rfind("active frontend of the hub:").expect("the last line"));
    assert_eq!(last, "active frontend of the hub: fe@desktop\n", "{text}");
    assert!(table.ends_with(&want), "two lines, in the listed order, after the table: {text}");
    assert_eq!(table.len() - want.len(), plain.rfind("active frontend of the hub:").unwrap(), "the table itself is as it was");
    assert_eq!(text.lines().count(), plain.lines().count() + 2, "a newline in a slug added a line: {text}");
    let v: serde_json::Value = serde_json::from_str(&render_json(&report(&topo, &probes))).expect("valid json");
    let slugs = |host: &str| v["rows"].as_array().unwrap().iter().find(|r| r["host"] == host).unwrap()["not_woken_by_mail"].clone();
    assert_eq!(slugs("hub-a"), serde_json::json!(["alpha", "be\nta\u{1b}[31m"]));
    assert_eq!(slugs("server-a"), serde_json::json!([]), "a host with no daemon answer");
}

#[test]
fn an_unbound_windows_session_gets_no_restart_advice_even_on_a_unix_reader() {
    let row = WorkspaceListEntry { slug: "alpha".into(), not_woken_by_mail: true, codex_terminal_only: true, ..ws(Some("ready"), "") };
    let probes = BTreeMap::from([("hub-a".into(), Probe::Up {
        build: "dev".into(), reported_host: "hub-a".into(), clients: vec![], update: None, hub_link: None, rows: vec![row],
    })]);
    let text = render_text(&report(&example_topology(), &probes));
    assert!(text.contains("alpha is not woken by mail") && text.contains("/hooks") && !text.contains("restart"), "{text}");
}

#[test]
fn interrupted_sessions_get_prompt_advice_without_a_restart() {
    let interrupted = |slug: &str| WorkspaceListEntry { slug: slug.into(), mail_waits_for_prompt: true, ..ws(Some("ready"), "") };
    let probes = BTreeMap::from([("hub-a".into(), Probe::Up {
        build: "dev".into(), reported_host: "hub-a".into(), clients: vec![], update: None, hub_link: None,
        rows: vec![interrupted("alpha"), ws(Some("ready"), ""), interrupted("be\nta")],
    })]);
    let report = report(&example_topology(), &probes);
    let text = render_text(&report);
    assert!(!text.contains("restart"), "{text}");
    for slug in ["alpha", "be ta"] {
        assert!(text.contains(&format!("hub-a: {slug} was interrupted. Mail waits for a prompt. Type a prompt in the session.\n")), "{text}");
    }
    let v: serde_json::Value = serde_json::from_str(&render_json(&report)).unwrap();
    for row in v["rows"].as_array().unwrap() {
        let want = if row["host"] == "hub-a" { vec!["alpha", "be\nta"] } else { vec![] };
        assert_eq!(row["mail_waits_for_prompt"], serde_json::json!(want));
        assert_eq!(row["not_woken_by_mail"], serde_json::json!([]));
    }
}

/// A session whose wake was withheld is named with the wake's own reason in a person's words, from the one table; a Codex
/// session beside it keeps its words; the JSON lists the withheld ones with the reason.
#[test]
fn a_session_whose_wake_was_withheld_is_named_with_the_wakes_reason() {
    let withheld = |slug: &str, why: &str| WorkspaceListEntry { slug: slug.into(), mail_waits_for_prompt: true, mail_withheld_reason: why.into(), ..ws(Some("ready"), "") };
    let interrupted = WorkspaceListEntry { slug: "gamma".into(), mail_waits_for_prompt: true, ..ws(Some("ready"), "") };
    let probes = BTreeMap::from([("hub-a".into(), Probe::Up {
        build: "dev".into(), reported_host: "hub-a".into(), clients: vec![], update: None, hub_link: None,
        rows: vec![withheld("alpha", "cursor not at the prompt"), withheld("be\nta", "not in an input box"), interrupted, withheld("delta", "no prompt glyph"), ws(Some("ready"), "")],
    })]);
    let report = report(&example_topology(), &probes);
    let text = render_text(&report);
    let line = |slug: &str, words: &str| format!("hub-a: {slug} has unread mail and no wake was typed for it in two minutes: {words}\n");
    assert!(text.contains(&line("alpha", "text is waiting unsent in its input box. Send or clear it.")), "{text}");
    assert!(text.contains(&line("be ta", "a dialog or a menu is open in it, or text of more than one row is waiting unsent in its input box. Look at the session: answer the dialog, or send or clear the text.")), "{text}");
    assert!(text.contains(&line("delta", "its screen shows no prompt. Look at the session.")), "{text}");
    assert!(text.contains("hub-a: gamma was interrupted. Mail waits for a prompt. Type a prompt in the session.\n"), "{text}");
    assert!(!text.contains("gamma has unread") && !text.contains("alpha was interrupted") && !text.contains("restart"), "{text}");
    let v: serde_json::Value = serde_json::from_str(&render_json(&report)).unwrap();
    let row = v["rows"].as_array().unwrap().iter().find(|r| r["host"] == "hub-a").unwrap();
    assert_eq!(row["mail_withheld"][0], serde_json::json!({"slug": "alpha", "reason": "cursor not at the prompt", "words": "text is waiting unsent in its input box. Send or clear it."}));
    assert_eq!(row["mail_withheld"].as_array().unwrap().len(), 3);
    assert_eq!(row["mail_waits_for_prompt"], serde_json::json!(["gamma"]));
}

/// One line for the shared workspace sits above the active-frontend line, the daemon's own words with control characters
/// made spaces, and a daemon that cannot say is told as such; the JSON carries the same line.
#[test]
fn the_shared_workspace_has_one_line_from_this_computers_daemon() {
    let mut rep = report(&example_topology(), &BTreeMap::new());
    assert!(!render_text(&rep).contains("shared workspace"), "a report nobody asked says nothing");
    let shared = |answer| shared_words(answer);
    rep.shared = Some(shared(Ok(serde_json::json!({ "line": "shared workspace 0f1e: connecting (the server\nis down)" }))));
    let text = render_text(&rep);
    assert!(text.contains("shared workspace 0f1e: connecting (the server is down)\nactive frontend of the hub: "), "{text}");
    assert!(render_json(&rep).contains("shared workspace 0f1e: connecting"), "{}", render_json(&rep));
    assert!(shared(Err("no reply".into())).starts_with("shared workspace: this computer's daemon did not say (no reply"));
    assert!(shared(Ok(serde_json::json!({ "error": "unknown op: shared.status" }))).contains("does not report one"));
}

/// What the dial prints for a connection that ended before any byte of a hello, rebuilt from the codec's own error so
/// a change of its words fails here.
fn dial_eof_error(hint: Option<&str>) -> String {
    let codec = sot_protocol::codec::read_frame_blocking(&mut std::io::BufReader::new(std::io::empty())).unwrap_err();
    let base = format!("unix:/run/relay.sock: hello reply: {codec}");
    hint.map_or(base.clone(), |h| format!("{base}: {h}"))
}

#[test]
fn a_connection_that_ends_before_any_hello_byte_says_nothing_answered_and_where_the_reason_is() {
    let topo = Topology { hub: "hub-a".to_string(), hosts: vec![host("hub-a", true, false), host("far-box", true, false)], monitor: Vec::new(), warnings: Vec::new() };
    let row = |error: String| {
        let mut probes = BTreeMap::new();
        probes.insert("far-box".to_string(), Probe::Unreachable(error));
        render_text(&report(&topo, &probes))
    };
    // The hub's relay path: no line is held, so the words name every cause that closes this way and the journal.
    let text = row(dial_eof_error(None));
    assert!(text.contains("far-box daemon unreachable: no daemon answered on that computer (the connection closed before any reply)"), "{text}");
    assert!(text.contains("usually no daemon is running there") && text.contains("refused login") && text.contains("changed host key"), "{text}");
    assert!(text.contains("sot-host-relay-far-box@*"), "{text}");
    assert!(!text.contains("eof after") && !text.contains("the bridge's reason"), "{text}");
    // A line this process read, the bridge's or ssh's, is shown as it came.
    for line in ["sotd stdio-bridge: no daemon socket".to_string(), "Permission denied (publickey)".to_string()] {
        let text = row(dial_eof_error(Some(&line)));
        assert!(text.contains(&format!("no daemon answered on that computer (the connection closed before any reply): {line}")), "{text}");
    }
    // A hello that ended partway keeps its own words.
    let partway = "unix:/x: hello reply: eof after 12 byte(s) with no terminating newline".to_string();
    assert!(row(partway.clone()).contains(&partway));
}

fn unlinked(host: &str, since: u64, daemon_start: bool) -> sot_protocol::Unlinked {
    sot_protocol::Unlinked { host: host.to_string(), since, daemon_start }
}

/// The hub's row for a computer that should hold a link and holds none says since when, in that computer's own row:
/// since its link ended, or since the hub's daemon started where it held none.
#[test]
fn the_hubs_row_for_a_computer_with_no_link_says_since_when() {
    let topo = Topology {
        hub: "hub-a".to_string(),
        hosts: vec![host("hub-a", true, false), host("ended-box", true, true), host("never-box", true, true), host("linked-box", true, true)],
        monitor: Vec::new(),
        warnings: Vec::new(),
    };
    let mut probes = BTreeMap::new();
    let link = sot_protocol::HubLink { down: None, unlinked: vec![unlinked("ended-box", 1_766_243_040, false), unlinked("never-box", 1_766_239_380, true)] };
    probes.insert(
        "hub-a".to_string(),
        Probe::Up { build: "0.7.7".to_string(), reported_host: "hub-a".to_string(), clients: Vec::new(), rows: Vec::new(), update: None, hub_link: Some(link) },
    );
    let rep = report(&topo, &probes);
    let text = render_text(&rep);
    let row = |h: &str| text.lines().find(|l| l.starts_with(&format!("{h} "))).unwrap_or_else(|| panic!("{text}")).to_string();
    assert!(row("ended-box").contains("; hub link: no link since 2025-12-20 15:04 UTC"), "{text}");
    assert!(row("never-box").contains("; hub link: no link since the hub's daemon started, 2025-12-20 14:03 UTC"), "{text}");
    assert!(!row("linked-box").contains("hub link"), "{text}");
    assert!(!row("hub-a").contains("hub link"), "{text}");
    let json: serde_json::Value = serde_json::from_str(&render_json(&rep)).unwrap();
    let words = |h: &str| json["rows"].as_array().unwrap().iter().find(|r| r["host"] == h).unwrap()["hub_unlinked"].clone();
    assert_eq!(words("ended-box"), "no link since 2025-12-20 15:04 UTC");
    assert_eq!(words("linked-box"), serde_json::Value::Null);
}

/// A computer's own `sotd status` prints its link's state from its own daemon whatever it is declared, so a computer
/// declared a window's computer alone, which no probe covers, still says it; an older daemon or an up link says nothing.
#[test]
fn a_computers_own_status_prints_its_own_down_link_whatever_it_is_declared() {
    let answer = |hub_link: serde_json::Value| {
        let mut daemon = serde_json::json!({"app_version": "0.7.7", "protocol": 4, "host": "win-b"});
        if !hub_link.is_null() {
            daemon["hub_link"] = hub_link;
        }
        serde_json::json!({"daemon": daemon, "clients": []})
    };
    let down = answer(serde_json::json!({"down": {"since": 1_766_239_380u64, "tries": 2}}));
    let line = own_link_line(Ok(down)).expect("a down link is printed");
    assert!(line.starts_with("hub link: down since 2025-12-20 14:03 UTC; 2 tries have failed;"), "{line}");
    assert!(line.contains("the reason is in this computer's daemon log"), "{line}");
    assert_eq!(own_link_line(Ok(answer(serde_json::Value::Null))), None, "an older daemon or an up link says nothing");
    assert_eq!(own_link_line(Err("no daemon".to_string())), None);
    // The line is printed with no row for this computer at all (a window's computer alone is not probed).
    let topo = Topology { hub: "hub-a".to_string(), hosts: vec![host("hub-a", true, false)], monitor: Vec::new(), warnings: Vec::new() };
    let mut rep = report(&topo, &BTreeMap::new());
    rep.own_hub_link = Some(line.clone());
    assert!(render_text(&rep).contains(&format!("{line}\n")));
    let json: serde_json::Value = serde_json::from_str(&render_json(&rep)).unwrap();
    assert_eq!(json["own_hub_link"], line.as_str());
}

/// A computer's own daemon is asked once: its probe settles the link line when it was probed, an unreachable daemon is
/// not asked again, and only a computer no probe covers is asked on its own.
#[test]
fn a_computers_own_daemon_is_asked_once() {
    let up = |hub_link| Probe::Up { build: "0.7.7".to_string(), reported_host: "me".to_string(), clients: Vec::new(), rows: Vec::new(), update: None, hub_link };
    let down = sot_protocol::HubLink { down: Some(sot_protocol::LinkDown { since: 1_766_239_380, tries: 1 }), unlinked: Vec::new() };
    assert!(own_link_from(Some(&up(Some(down)))).unwrap().unwrap().starts_with("hub link: down since 2025-12-20 14:03 UTC"));
    assert_eq!(own_link_from(Some(&up(None))), Some(None));
    assert_eq!(own_link_from(Some(&Probe::Unreachable("no reply".to_string()))), Some(None), "no second wait on a silent daemon");
    assert_eq!(own_link_from(None), None, "a computer no probe covers is asked");
}
