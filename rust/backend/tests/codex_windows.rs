#![cfg(windows)]
//! Exercise workspace.create and ConPTY on the Windows shard that installs Node.
//! Scratch daemons only. Neither producer needs an account or contacts a model.
#[allow(dead_code)]
mod support;
#[path = "support/window_selection.rs"]
mod window_selection;

use serde_json::{json, Value};
use sot_protocol::op;
use std::{fs, path::Path, time::Duration};
use support::{call, connect_and_hello, find_row, poll_for_phase, poll_until, Env, BOUND};

static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const FOLDER: &str = "one's & %PATH% É";
const FLAGS: &[&str] = &[
    "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
    "--no-alt-screen", "--no-daemon", "-c", "plugins.sot-comm@sot-local.enabled=false",
    "-c", "plugins.sot-row@sot-local.enabled=true",
    "[sot-comm] Run the sot-session-start skill now using its Windows PowerShell instructions. Take this row's identity only from a successful BOOTSTRAP-ARM line with identity=ok. On failure or mismatch, report the problem in this pane and stop without claiming a handle. Read the HANDOFF file if given before other work, then run comm-poll.sh exactly once and handle the mail.",
];

fn request(project: &Path) -> Value {
    json!({"label":"cxproject", "agent":"codex", "runtime":"capsule",
           "project_root":format!("{}\\", project.display())})
}

fn npm(bin: &Path) -> std::path::PathBuf {
    let package = bin.join("node_modules/@openai/codex");
    fs::create_dir_all(package.join("bin")).unwrap();
    fs::write(package.join("package.json"), r#"{"name":"@openai/codex","bin":{"codex":"bin/codex.js"}}"#).unwrap();
    fs::write(bin.join("codex.cmd"), "exit /b 1").unwrap();
    fs::write(bin.join("codex.ps1"), "exit 1").unwrap();
    let js = package.join("bin/codex.js");
    fs::write(&js, r#"
const fs = require("node:fs");
fs.writeFileSync("received.tmp", [process.cwd(), ...process.argv.slice(1)].join("\n"));
fs.renameSync("received.tmp", "received");
setTimeout(() => {}, 120000);
"#).unwrap();
    js
}

#[tokio::test]
async fn missing_codex_unknown_layout_or_missing_node_create_no_session() {
    let _serial = SERIAL.lock().await;
    let env = Env::new("cxrefuse");
    let bin = env._tmp.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let project = &env.workspace_project_root;
    fs::write(project.join("codex.exe"), "decoy").unwrap();
    fs::write(project.join("node.exe"), "decoy").unwrap();
    let path = format!(".;{}", bin.display());
    // Git can be found outside PATH. Exercise absence in the platform fixture with both roots supplied.
    env.spawn_sotd_with_env(&[("PATH", &path)]);
    let (mut conn, mut id) = connect_and_hello(&env.socket_path).await;
    let before = call(&mut conn, id, op::WORKSPACE_LIST, json!({})).await.payload;
    let ids = |v: &Value| v["workspaces"].as_array().unwrap().iter().map(|r| r["workspace_id"].clone()).collect::<Vec<_>>();
    for why in ["Codex not found", "unknown Codex layout", "node.exe"] {
        if why == "unknown Codex layout" { fs::write(bin.join("codex.cmd"), "exit /b 1").unwrap(); }
        if why == "node.exe" { npm(&bin); }
        let refused = call(&mut conn, id + 1, op::WORKSPACE_CREATE, request(project)).await.payload;
        assert_eq!(refused["code"], "unsupported_agent_on_this_host", "expected {why} with PATH={path}: {refused}");
        assert!(refused["error"].as_str().unwrap().contains(why), "expected {why}: {refused}");
        assert!(refused.get("workspace_id").is_none());
        let after = call(&mut conn, id + 2, op::WORKSPACE_LIST, json!({})).await.payload;
        assert_eq!(ids(&before), ids(&after));
        id += 2;
    }
    env.kill_daemon_bounded().await;
}

fn native(env: &Env, bin: &Path) -> std::path::PathBuf {
    let src = env._tmp.path().join("stub.rs");
    fs::write(&src, r#"
fn main() {
    if std::env::current_exe().unwrap().ends_with("bash.exe") {
        std::fs::write("decoy-used", "").unwrap();
        std::process::exit(55);
    }
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().map(String::as_str) == Some("child") {
        std::thread::sleep(std::time::Duration::from_secs(120));
        return;
    }
    if args.first().map(String::as_str) == Some("queue") {
        use std::{env, fs, process};
        for (key, _) in env::vars_os() {
            let name = key.to_string_lossy().to_ascii_uppercase();
            assert!(!name.starts_with("SOT_") && !matches!(name.as_str(), "CLAUDECODE" | "CODEX_THREAD_ID" | "SOTD_BIN"), "{}", name);
        }
        assert!(env::var_os("CODEX_HOME").is_some());
        let mode = fs::read_to_string("mode").unwrap_or_default();
        if args == ["queue", "--help"] {
            if mode == "refuse" {
                fs::write("refused", "").unwrap();
                println!("--thread");
            } else { println!("--thread <id> --message <text>"); }
            return;
        }
        let thread = &args[2];
        assert_eq!(args, ["queue", "--thread", thread, "--message", "[sot-comm] you have mail: run comm-poll.sh"]);
        fs::File::create_new(format!("asked-{thread}")).unwrap();
        match mode.as_str() {
            "hang" => {
                let mut child = process::Command::new(env::current_exe().unwrap()).arg("child").spawn().unwrap();
                fs::write("tree.tmp", format!("{} {}", process::id(), child.id())).unwrap();
                fs::rename("tree.tmp", "tree").unwrap();
                child.wait().unwrap();
            }
            "unclear" => { eprintln!("ccx: no queue: not a launcher"); process::exit(69); }
            _ => {
                let named = if mode == "wrong" { "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee" } else { thread };
                println!("Queued message 12345678-1234-4321-8123-123456789abc for thread {named}.");
            }
        }
        return;
    }
    let mut record = vec![std::env::current_dir().unwrap().into_os_string().into_string().unwrap()];
    record.extend(std::env::args());
    std::fs::write("received.tmp", record.join("\n")).unwrap();
    std::fs::rename("received.tmp", "received").unwrap();
    if std::path::Path::new("exercise.ps1").exists() {
        let result = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", "exercise.ps1"])
            .output().unwrap();
        let report = format!("{}\n{}\n{}", result.status.success(), String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
        std::fs::write("result.tmp", report).unwrap();
        std::fs::rename("result.tmp", "result").unwrap();
    }
    std::thread::sleep(std::time::Duration::from_secs(120));
}
"#).unwrap();
    let exe = bin.join("codex.exe");
    let mut compiler = std::process::Command::new("rustc");
    compiler.arg(&src).arg("-o").arg(&exe);
    sot_platform::test_wait::run_within(&mut compiler, Duration::from_secs(60)).ok();
    exe
}

async fn launch(from_npm: bool) {
    let _serial = SERIAL.lock().await;
    let env = Env::new(if from_npm { "cxnpm" } else { "cxexe" });
    let bin = env._tmp.path().join("bin").join(FOLDER);
    let project = env.workspace_project_root.join(FOLDER);
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&project).unwrap();
    let mut path = vec![bin.clone()];
    let program = if from_npm {
        let node = std::env::split_paths(&std::env::var_os("PATH").unwrap()).filter(|d| d.is_absolute())
            .map(|d| d.join("node.exe")).find(|p| p.is_file()).expect("Node on the Windows test shard");
        path.push(node.parent().unwrap().to_owned());
        npm(&bin)
    } else {
        native(&env, &bin)
    };
    let settings = env.state_root.join("sot/config");
    fs::create_dir_all(&settings).unwrap();
    let declaration = toml::to_string(&json!({"trust":{"root_prefix":env.workspace_project_root}})).unwrap();
    fs::write(settings.join("settings.toml"), declaration).unwrap();
    let home = env.home_root.join("codex home");
    fs::create_dir(&home).unwrap();
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let path = std::env::join_paths(path).unwrap();
    env.spawn_sotd_with_env(&[("PATH", path.to_str().unwrap()), ("CODEX_HOME", home.to_str().unwrap())]);
    let (mut conn, mut id) = connect_and_hello(&env.socket_path).await;
    let reply = call(&mut conn, id, op::WORKSPACE_CREATE, request(&project)).await.payload;
    let row = reply["workspace_id"].as_str().unwrap_or_else(|| panic!("create failed: {reply}"));
    id += 1;
    poll_for_phase(&mut conn, &mut id, row, "ready", BOUND).await;
    let record = poll_until(|| async { fs::read_to_string(project.join("received")).ok() }, BOUND, "ConPTY producer argv").await;
    let mut lines = record.lines();
    assert_eq!(Path::new(lines.next().unwrap()).canonicalize().unwrap(), project.canonicalize().unwrap());
    assert_eq!(Path::new(lines.next().unwrap()).canonicalize().unwrap(), program.canonicalize().unwrap());
    assert_eq!(lines.collect::<Vec<_>>(), FLAGS);
    let key = sot_platform::host::paths::simplify_verbatim(project.canonicalize().unwrap());
    let text = fs::read_to_string(home.join("config.toml")).unwrap();
    let table = toml::from_str::<toml::Table>(&text).unwrap();
    let key = key.to_str().unwrap().to_ascii_lowercase();
    assert_eq!(table["projects"][key.as_str()]["trust_level"].as_str(), Some("trusted"));
    let list = call(&mut conn, id, op::WORKSPACE_LIST, json!({})).await.payload;
    let entry = find_row(&list, row).unwrap();
    assert_eq!(entry["codex_terminal_only"], true);
    assert_eq!(entry["not_woken_by_mail"], true);
    assert_eq!(entry["agent_handle"], "");
    assert_eq!(entry["agent_state"], "");
    let restart = call(&mut conn, id + 1, op::WORKSPACE_RESTART, json!({"session":row})).await.payload;
    assert_eq!(restart["code"], "not_needed", "{restart}");
    let removed = call(&mut conn, id + 2, op::WORKSPACE_DESTROY, json!({"workspace_id":row})).await.payload;
    assert!(removed.get("error").is_none(), "{removed}");
    env.kill_daemon_bounded().await;
}

#[tokio::test]
async fn native_codex_receives_the_exact_arguments_in_conpty() { launch(false).await; }

#[tokio::test]
async fn npm_codex_receives_the_exact_arguments_in_conpty() { launch(true).await; }

// This producer follows the installed instructions without a model. Only the row under test runs its
// commands, so the real ancestry check must reach the correct capsule through PowerShell and Git Bash.
const START: &str = r#"
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
if (!$env:SOT_GIT_BASH) { throw 'Git for Windows Bash is missing' }
if ($env:Path.Split(';')[0] -ne $env:DECOY) { throw 'agent PATH changed' }
if ($env:SOT_SOCKET -ne $env:TEST_PIPE) { throw 'wrong daemon pipe' }
if ($env:SOT_COMM_SELF_FILE -notlike ("*__" + $env:SOT_WORKSPACE_ID + ".txt")) { throw 'wrong slot' }
$boot = & $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-session-start.sh
$boot
"exit=$LASTEXITCODE"
if ($LASTEXITCODE -ne 0 -or !($boot -cmatch '^BOOTSTRAP-ARM handle=[A-Za-z0-9._-]+ identity=ok WAKE: daemon$')) {
    'No handle. Stopping here.'
    exit 0
}
foreach ($line in $boot) {
    if ($line -cmatch '^HANDOFF: read (.*) before other work;') { Get-Content -LiteralPath $Matches[1] -Raw -Encoding UTF8 -ErrorAction Stop }
}
'first poll'
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-poll.sh
if ($LASTEXITCODE) { throw 'poll failed' }
'second poll'
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-poll.sh
if ($LASTEXITCODE) { throw 'second poll failed' }
"#;

fn mail_daemon(tag: &str) -> Env {
    let mut env = Env::new(tag);
    if tag == "cxselect" {
        env.state_root.push(FOLDER);
        fs::create_dir_all(&env.state_root).unwrap();
    }
    env.comm_root = env.home_root.join("comm with spaces");
    let bin = env.comm_root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for dir in include_str!("../../../comm/bin-folders.txt").lines() {
        for entry in fs::read_dir(repo.join(dir)).unwrap() {
            let file = entry.unwrap().path();
            if file.is_file() && file.file_name().unwrap() != "CLAUDE.md" {
                let text = fs::read_to_string(&file).unwrap();
                fs::write(bin.join(file.file_name().unwrap()), text.replace("\r\n", "\n")).unwrap();
            }
        }
    }
    let local = env.home_root.join(".local/bin");
    fs::create_dir_all(&local).unwrap();
    fs::write(local.join("show-result"), include_str!("../../../agents/claude/bin/show-result").replace("\r\n", "\n")).unwrap();
    let decoy = env._tmp.path().join("decoy");
    fs::create_dir(&decoy).unwrap();
    let exe = native(&env, &decoy);
    fs::hard_link(exe, decoy.join("bash.exe")).unwrap();
    let outer = env.home_root.join("outer__other.txt");
    fs::write(&outer, "outer\nrepo=outer\nroot=C:/outer\n").unwrap();
    let mut dirs = vec![decoy.clone()];
    dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let path = std::env::join_paths(dirs).unwrap();
    let home = env.home_root.join("codex");
    fs::create_dir(&home).unwrap();
    env.spawn_sotd_with_env(&[
        ("PATH", path.to_str().unwrap()), ("DECOY", decoy.to_str().unwrap()),
        ("SOT_SOCKET", r"\\.\pipe\unused-outer"), ("TEST_PIPE", env.socket_path.to_str().unwrap()),
        ("SOT_WORKSPACE_ID", "other"), ("SOT_COMM_SELF_FILE", outer.to_str().unwrap()),
        ("SoT_Selection_File", "outer"), ("SOT_Codex_Thread_File", "outer"), ("ClAuDeCode", "yes"), ("Codex_Thread_Id", "other"),
        ("SOT_FE_ENDPOINT", "outer"), ("SOT_SPAWN_ENDPOINT", "outer"),
        ("SOT_COMM_NAME", "outer"), ("SOT_GIT_BASH", "bash.exe"), ("CODEX_HOME", home.to_str().unwrap()),
    ]);
    env
}

async fn exercise(env: &Env, handle: &str, script: &str) -> (String, std::path::PathBuf) {
    let project = env.workspace_project_root.join(format!("folder {handle} & Co"));
    (exercise_in(env, handle, script, &project).await, project)
}

async fn exercise_in(env: &Env, handle: &str, script: &str, project: &Path) -> String {
    fs::create_dir_all(project.join("dev/output")).unwrap();
    fs::write(project.join("exercise.ps1"), script).unwrap();
    let mut req = request(project);
    req["label"] = json!(handle);
    req["agent_name"] = json!(handle);
    let (mut conn, id) = connect_and_hello(&env.socket_path).await;
    let response = call(&mut conn, id, op::WORKSPACE_CREATE, req).await.payload;
    let row = response["workspace_id"].as_str().unwrap_or_else(|| panic!("{response}"));
    row.into()
}

async fn transcript(project: &Path) -> String {
    let result = poll_until(|| async { fs::read_to_string(project.join("result")).ok() },
        Duration::from_secs(90), "the Windows PowerShell transcript").await;
    let args = fs::read_to_string(project.join("received")).unwrap();
    assert_eq!(args.lines().skip(2).collect::<Vec<_>>(), FLAGS);
    assert!(!project.join("decoy-used").exists(), "{result}");
    assert!(result.starts_with("true\n"), "{result}");
    result.replace("\r\n", "\n")
}

async fn entry(env: &Env, row: &str) -> Value {
    let (mut conn, id) = connect_and_hello(&env.socket_path).await;
    let list = call(&mut conn, id, op::WORKSPACE_LIST, json!({})).await.payload;
    find_row(&list, row).unwrap()
}

#[tokio::test]
async fn pinned_mail_and_handoff_in_two_projects_survive_reset_with_an_outer_identity() {
    let _serial = SERIAL.lock().await;
    let env = mail_daemon("cxpin");
    let mut rows = Vec::new();
    for name in ["first", "second"] {
        let inbox = env.comm_root.join("inbox");
        fs::create_dir_all(&inbox).unwrap();
        let letter = json!({"ts":"now","from":"peer","repo":"repo","msg":name});
        fs::write(inbox.join(format!("{name}.jsonl")), format!("{letter}\n")).unwrap();
        let project = env.workspace_project_root.join(format!("folder {name} & Co"));
        fs::create_dir_all(project.join("dev/output")).unwrap();
        fs::write(project.join(format!("dev/output/handoff-{name}.md")), format!("recover café µ × → {name}")).unwrap();
        let (row, project) = exercise(&env, name, START).await;
        let result = transcript(&project).await;
        assert!(result.contains(&format!("BOOTSTRAP-ARM handle={name} identity=ok WAKE: daemon\nHANDOFF:")), "{result}");
        assert!(result.contains(&format!("recover café µ × → {name}\nfirst poll\n[now] [peer:repo] {name}\nsecond poll\nNo new messages.")), "{result}");
        assert!(result.contains("Work-state ("), "{result}");
        assert_eq!(entry(&env, &row).await["agent_handle"], name);
        rows.push((row, project));
    }
    let (row, project) = &rows[0];
    let state = entry(&env, row).await;
    let hash = sot_platform::host::state_dir::state_dir_hash(Path::new(state["state_dir"].as_str().unwrap()));
    let socket = sot_capsule::row::row_socket_path(&hash).unwrap();
    let mut lane = sot_capsule::row::RowClient::connect(&socket, "reset-test", BOUND).unwrap();
    let run = lane.call("row.status", json!({}), BOUND).unwrap().payload["run"].clone();
    assert_eq!(lane.call("row.end_run", json!({"run":run,"reason":"test"}), BOUND).unwrap().payload["outcome"], "ended");
    for file in ["received", "result"] { fs::remove_file(project.join(file)).unwrap(); }
    assert_eq!(lane.call("row.reset", json!({}), BOUND).unwrap().payload["outcome"], "reset");
    let again = transcript(project).await;
    assert!(again.contains("handle=first identity=ok") && again.contains("recover café µ × → first\nfirst poll\nNo new messages."), "{again}");
    assert_eq!(entry(&env, &rows[1].0).await["agent_handle"], "second");
    drop(lane);
    env.kill_daemon_bounded().await;
}

#[tokio::test]
async fn wrong_project_reports_refusal_even_on_exit_zero_and_does_not_poll() {
    let _serial = SERIAL.lock().await;
    let env = mail_daemon("cxfail");
    let break_pin = r#"[IO.File]::WriteAllLines($env:SOT_COMM_SELF_FILE, @('other','repo=other','root=C:/other'))
"#;
    let (row, project) = exercise(&env, "wrong", &format!("{break_pin}{START}")).await;
    let result = transcript(&project).await;
    assert!(result.contains("REFUSED:") && result.contains("handle=none identity=FAIL") && result.contains("exit=0\nNo handle."), "{result}");
    assert!(!result.contains("first poll") && !result.contains("Joined sot-comm"), "{result}");
    assert_eq!(entry(&env, &row).await["agent_handle"], "");

    // A cold slot gets as far as declaration. A missing pipe must leave no routable address.
    let missing = r#"Remove-Item -LiteralPath $env:SOT_COMM_SELF_FILE -ErrorAction Stop
$env:SOT_SOCKET = '\\.\pipe\' + [guid]::NewGuid().ToString()
$env:TEST_PIPE = $env:SOT_SOCKET
"#;
    let (row, project) = exercise(&env, "cold", &format!("{missing}{START}")).await;
    let result = transcript(&project).await;
    assert!(result.contains("daemon") && result.contains("handle=none identity=FAIL"), "{result}");
    assert!(!result.contains("first poll") && !result.contains("Joined sot-comm"), "{result}");
    let registry: Value = serde_json::from_slice(&fs::read(env.comm_root.join("registry.json")).unwrap()).unwrap();
    assert!(!registry["agents"].as_object().unwrap().values().any(|v| v["workspace_id"] == row), "{registry}");
    assert_eq!(entry(&env, &row).await["agent_handle"], "");
    env.kill_daemon_bounded().await;
}

#[tokio::test]
async fn installed_commands_run_from_windows_powershell_with_a_decoy_bash_and_spaces() {
    let _serial = SERIAL.lock().await;
    let env = mail_daemon("cxcommands");
    let (_, peer) = exercise(&env, "recipient", START).await;
    let joined = transcript(&peer).await;
    assert!(joined.contains("handle=recipient identity=ok"), "{joined}");
    let folder = env.workspace_project_root.join("folder sender & Co");
    fs::create_dir_all(&folder).unwrap();
    let message = r#"one & two, it's “quoted” and it’s "literal" $(no command) ` µ"#;
    fs::write(folder.join("letter with spaces"), message).unwrap();
    fs::write(folder.join("summary"), "check spaces").unwrap();
    let commands = r#"
$file = Join-Path $PWD 'letter with spaces'
$summary = Join-Path $PWD 'summary'
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-context.sh
if ($LASTEXITCODE) { throw 'context failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-list.sh
if ($LASTEXITCODE) { throw 'list failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" --text-file $summary comm-status.sh working
if ($LASTEXITCODE) { throw 'status failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-send.sh '@sender' --file $file
if ($LASTEXITCODE) { throw 'send failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" --text-file $file comm-relay.sh send '@sender'
if ($LASTEXITCODE) { throw 'relay failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-send.sh '@recipient' --file $file
if ($LASTEXITCODE) { throw 'file send failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-send.sh --broadcast --file $file
if ($LASTEXITCODE) { throw 'broadcast failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-poll.sh
if ($LASTEXITCODE) { throw 'readback failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe --help
if ($LASTEXITCODE) { throw 'frontend help failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" show-result --help
if ($LASTEXITCODE) { throw 'preview help failed' }
$folder = Join-Path $env:USERPROFILE 'terminal folder'
[void][IO.Directory]::CreateDirectory($folder)
$created = & $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-spawn.sh $folder --agent none
$created
if ($LASTEXITCODE -or !(($created -join ' ') -match 'Created workspace .*?id=([^)]+)')) { throw 'spawn failed' }
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-despawn.sh $Matches[1]
if ($LASTEXITCODE) { throw 'despawn failed' }
"#;
    let (row, project) = exercise(&env, "sender", &format!("{START}{commands}")).await;
    let output = transcript(&project).await;
    assert!(output.contains("NAME=sender") && output.contains("<- me"), "{output}");
    assert_eq!(output.matches("filed -> @sender").count(), 2, "{output}");
    assert_eq!(output.matches(&format!("] {message}\n")).count(), 2, "{output}");
    assert!(output.contains("Destroyed workspace:"), "{output}");
    let letters = fs::read_to_string(env.comm_root.join("inbox/recipient.jsonl")).unwrap();
    let quoted = serde_json::to_string(message).unwrap();
    assert_eq!(letters.matches(&quoted).count(), 2, "{letters}");
    let state = entry(&env, &row).await;
    assert_eq!(state["agent_handle"], "sender");
    assert_eq!(state["agent_state"], "idle");
    assert_eq!(state["agent_summary"], "check spaces");
    env.kill_daemon_bounded().await;
}

#[tokio::test]
#[ignore = "the manual discovery job supplies the locked Codex prompt renderer"]
async fn the_row_overrides_alone_expose_the_row_skills_to_the_codex_prompt_renderer() {
    let _serial = SERIAL.lock().await;
    let env = mail_daemon("cxrender");
    install_hooks(&env);
    let (_, project) = exercise(&env, "render", "exit 0").await;
    transcript(&project).await;
    let received = fs::read_to_string(project.join("received")).unwrap();
    let args = received.lines().skip(2).collect::<Vec<_>>();
    let home = env.home_root.join("codex");
    // Use the real CLI's offline prompt renderer and the -c pairs received through ConPTY.
    let cli = std::env::var_os("CODEX_TEST_RENDERER").expect("set CODEX_TEST_RENDERER to the locked codex.js");
    for row in [false, true, false] {
        let mut render = std::process::Command::new("node");
        render.arg(&cli).current_dir(&project).env("CODEX_HOME", &home)
            .env("HOME", &env.home_root).env("USERPROFILE", &env.home_root);
        if row {
            for pair in args.windows(2).filter(|p| p[0] == "-c") {
                render.args(pair);
            }
        }
        render.args(["debug", "prompt-input", "example"]);
        let result = sot_platform::test_wait::run_within(&mut render, BOUND).ok();
        let prompt: Value = serde_json::from_str(&result.stdout).unwrap_or_else(|e| panic!("{e}: {result}"));
        assert!(prompt.is_array(), "{result}");
        let mut found = result.stdout.split("sot-row:").skip(1)
            .map(|tail| tail.split(':').next().unwrap()).collect::<Vec<_>>();
        found.sort_unstable();
        let expected: &[&str] = if row {
            &["decision-page", "julia-repl", "project-log", "show-result", "sitrep", "sot-shared", "sot-status"]
        } else { &[] };
        assert_eq!(found, expected, "row={row}: {result}");
    }
    env.kill_daemon_bounded().await;
}

#[tokio::test]
async fn installed_skill_commands_through_windows_powershell_and_git_bash() {
    let _serial = SERIAL.lock().await;
    let result = skill_commands("cxskills", "shared").await;
    for marker in ["collected", "fresh-run accepted", "eval interrupted", "broadcast to 1",
                   "applied 1 of 1", "decision page: OK", "test-build", "fresh Julia", "https://example.invalid/sample",
                   "verified skill commands"] {
        assert!(result.contains(marker), "missing {marker} in {result}");
    }
    assert!(result.lines().any(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())), "{result}");
}

#[tokio::test]
async fn installed_result_skill_through_windows_powershell_and_git_bash() {
    let _serial = SERIAL.lock().await;
    let result = skill_commands("cxresult", "result").await;
    for marker in ["opened nothing", "this session", "verified result commands"] {
        assert!(result.contains(marker), "missing {marker} in {result}");
    }
}

async fn skill_commands(tag: &str, suite: &str) -> String {
    let env = mail_daemon(tag);
    install_hooks(&env);
    let project = env.workspace_project_root.join(FOLDER);
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("answers.cjs"), include_str!("support/codex_answers.cjs")).unwrap();
    fs::write(project.join("skills.cjs"), include_str!("support/codex_skills.cjs")).unwrap();
    let script = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
if (![IO.Path]::IsPathRooted($env:SOT_GIT_BASH)) { throw 'no absolute Bash' }
node skills.cjs prepare SUITE
if ($LASTEXITCODE) { throw 'skill setup failed' }
. .\calls.ps1
node skills.cjs verify SUITE
if ($LASTEXITCODE) { throw 'skill check failed' }
"#;
    exercise_in(&env, "skills", &script.replace("SUITE", suite), &project).await;
    let result = transcript(&project).await;
    env.kill_daemon_bounded().await;
    result
}

fn install_hooks(env: &Env) {
    let home = env.home_root.join("codex");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ShipTools.jl");
    let mut julia = std::process::Command::new("julia");
    julia.args(["--startup-file=no", "-e", "include(ARGS[1]); ShipTools._install_row_plugin(ARGS[2])"]).arg(src).arg(&home);
    sot_platform::test_wait::run_within(&mut julia, Duration::from_secs(90)).ok();
}

#[tokio::test]
async fn installed_hooks_through_powershell_preserve_bytes_ownership_permission_mail_and_interrupt() {
    let _serial = SERIAL.lock().await;
    let env = mail_daemon("cxhooks");
    install_hooks(&env);
    let home = env.home_root.join("codex");
    let old = home.join("plugins/cache/sot-local/sot-comm/0.1.0");
    fs::create_dir_all(old.join(".codex-plugin")).unwrap();
    fs::create_dir(old.join("hooks")).unwrap();
    fs::write(old.join(".codex-plugin/plugin.json"), r#"{"name":"sot-comm","version":"0.1.0","hooks":"./hooks/hooks.json"}"#).unwrap();
    fs::write(old.join("hooks/hooks.json"), include_str!("../../../comm/adapters/codex/hooks.json")).unwrap();
    fs::write(home.join("config.toml"), "[plugins.\"sot-comm@sot-local\"]\nenabled=true\n").unwrap();
    let bin = env.comm_root.join("bin");
    // Record in the staged scripts themselves. A recorder that execs another bash changes
    // the very parent chain under test (see ancestors::the_probe_start_line_keeps_the_chain_a_lone_dash_c_loses_it).
    for script in ["comm-status-working.sh", "comm-status-heartbeat.sh", "comm-status-idle.sh",
                   "codex-status-interrupted.sh", "codex-status-blocked.sh", "comm-status.sh"] {
        let path = bin.join(script);
        let original = fs::read_to_string(&path).unwrap();
        let (shebang, body) = original.split_once('\n').unwrap();
        let recorder = if script == "comm-status.sh" {
            r#"printf '%s\n' "$1" >> writes
printf 'script=%s verb=%s home=%s bin=%s slot=%s\n' "$0" "$1" "$SOT_COMM_HOME" "$SOT_COMM_BIN" "$SOT_COMM_SELF_FILE" >> status-trace
exec 2>> status-trace
trace_status_exit() {
    local rc=$?
    printf 'exit=%s verb=%s name=%s self=%s mark=%s owner=%s turn=%s\n' \
        "$rc" "${VERB-}" "${NAME-}" "${SELF_FILE-}" "${TURN_MARK-}" "${MARK_SESSION-}" "${SOT_CODEX_TURN-}" >> status-trace
}
trap trace_status_exit EXIT
"#
        } else {
            r#"printf '%s\n' "${0##*/}" >> calls
cat > input
if [ "$BYTE_PROBE" = yes ]; then printf 'café 王\n'; exit 23; fi
exec < input
"#
        };
        fs::write(path, format!("{shebang}\n{recorder}{body}").replace("\r\n", "\n")).unwrap();
    }
    let project = env.workspace_project_root.join("folder hooks & Co");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("hooks.cjs"), include_str!("support/codex_hooks.cjs")).unwrap();
    let script = format!("node.exe hooks.cjs before\nif ($LASTEXITCODE) {{ throw 'bootstrap hook failed' }}\n{START}\nnode.exe hooks.cjs after\nexit $LASTEXITCODE");
    let (row, project) = exercise(&env, "hooks", &script).await;
    for (signal, marked) in [("interrupted", true), ("prompted", false)] {
        wait_file(&project, signal).await;
        poll_until(|| async {
            let snap = entry(&env, &row).await;
            (snap["phase"] == "ready" && snap["not_woken_by_mail"] != true && (snap["mail_waits_for_prompt"] == true) == marked).then_some(())
        }, BOUND, "the matching Interrupt or next prompt in workspace.list").await;
        fs::write(project.join(format!("{signal}.seen")), "").unwrap();
    }
    let result = transcript(&project).await;
    assert!(result.contains("checks finished"), "{result}");
    let state = entry(&env, &row).await;
    assert_eq!(state["agent_state"], "waiting");
    assert_eq!(state["agent_summary"], "build");
    env.kill_daemon_bounded().await;
}

async fn wait_file(project: &Path, file: &str) {
    poll_until(|| async {
        if project.join(file).is_file() { return Some(()); }
        if let Ok(result) = fs::read_to_string(project.join("result")) {
            assert!(result.starts_with("true\n"), "{file}: {result}");
        }
        None
    }, Duration::from_secs(90), file).await;
}

fn mail(env: &Env, handle: &str) {
    let letter = json!({"from":"peer", "to":handle, "ts":"now", "repo":"repo", "msg":"wake me"});
    fs::write(env.comm_root.join(format!("inbox/{handle}.jsonl")), format!("{letter}\n")).unwrap();
}

async fn ready_dir(env: &Env, row: &str) -> std::path::PathBuf {
    let (mut conn, mut id) = connect_and_hello(&env.socket_path).await;
    poll_for_phase(&mut conn, &mut id, row, "ready", BOUND).await;
    entry(env, row).await["state_dir"].as_str().unwrap().into()
}

#[tokio::test]
async fn installed_hooks_bind_start_prompt_clear_and_resume_without_input_or_cursor_motion() {
    use std::os::windows::fs::OpenOptionsExt;
    let _serial = SERIAL.lock().await;
    let env = mail_daemon("cxwake");
    install_hooks(&env);
    let project = env.workspace_project_root.join("folder wake & Co");
    fs::create_dir_all(project.join("dev/output")).unwrap();
    fs::write(project.join("dev/output/handoff-wake.md"), "previous work").unwrap();
    fs::write(project.join("hooks.cjs"), include_str!("support/codex_hooks.cjs")).unwrap();
    let looked = env.holds.arm("comm.wake.looked").key("wake").hold(0);
    let (row, project) = exercise(&env, "wake", &format!("{START}\nnode.exe hooks.cjs wake\nexit $LASTEXITCODE")).await;
    wait_file(&project, "joined").await;
    let dir = ready_dir(&env, &row).await;
    let file = dir.join("codex-thread");
    assert!(!dir.join("selection-hook").exists());
    let registry = env.comm_root.join("registry.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&registry).unwrap()).unwrap();
    doc["agents"]["wake"]["question"] = json!("Which draft should be kept?");
    fs::write(registry, serde_json::to_vec(&doc).unwrap()).unwrap();
    let stale = "cccccccc-1111-4222-8333-444444444444";
    fs::write(&file, format!("{stale}\r\n")).unwrap();
    fs::File::options().write(true).open(&file).unwrap().set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000)).unwrap();
    assert_eq!(entry(&env, &row).await["not_woken_by_mail"], true);
    mail(&env, "wake");
    looked.reached_async(looked.arrivals() + 1).await;
    assert!(!project.join(format!("asked-{stale}")).exists());
    // Refile only after the fresh file is held, so the queue cannot get there first.
    fs::write(env.comm_root.join("inbox/wake.jsonl"), "").unwrap();
    looked.reached_async(looked.arrivals() + 1).await;
    fs::write(project.join("joined.seen"), "").unwrap();
    wait_file(&project, "bound").await;
    let held = fs::File::options().read(true).share_mode(0).open(&file).unwrap();
    mail(&env, "wake");
    assert_eq!(entry(&env, &row).await["not_woken_by_mail"], true);
    looked.reached_async(looked.arrivals() + 1).await;
    assert!(!project.join("asked-01990000-0003-7000-8000-000000000001").exists());
    drop(held);
    fs::write(project.join("bound.seen"), "").unwrap();
    let result = transcript(&project).await;
    assert!(result.contains("wake checked"), "{result}");
    assert_ne!(entry(&env, &row).await["not_woken_by_mail"], true);
    let hash = sot_platform::host::state_dir::state_dir_hash(&dir);
    let socket = sot_capsule::row::row_socket_path(&hash).unwrap();
    let mut lane = sot_capsule::row::RowClient::connect(&socket, "wake-test", BOUND).unwrap();
    let status = lane.call("row.status", json!({}), BOUND).unwrap().payload;
    assert!(status["input_at"].is_null(), "{status}");
    assert_eq!(lane.call("row.end_run", json!({"run":status["run"],"reason":"test"}), BOUND).unwrap().payload["outcome"], "ended");
    fs::write(&file, format!("{stale}\n")).unwrap();
    fs::write(env.comm_root.join("read/wake.cursor"), "0\n").unwrap();
    looked.reached_async(looked.arrivals() + 1).await;
    assert!(!project.join(format!("asked-{stale}")).exists());
    for name in ["received", "result"] { fs::remove_file(project.join(name)).unwrap(); }
    fs::write(project.join("exercise.ps1"), START).unwrap();
    assert_eq!(lane.call("row.reset", json!({}), BOUND).unwrap().payload["outcome"], "reset");
    assert!(transcript(&project).await.contains("handle=wake identity=ok"));
    ready_dir(&env, &row).await;
    assert_eq!(entry(&env, &row).await["not_woken_by_mail"], true);
    assert!(!project.join(format!("asked-{stale}")).exists());
    drop(lane);
    env.kill_daemon_bounded().await;
}

/// A real window connection owns the share across both legs. Only the Codex producer is a stand-in.
#[tokio::test]
async fn installed_prompt_reads_the_standing_selection_across_reset_and_resume() {
    use sot_protocol::ops::{Drawing, InkBase, SelectionSetReq};
    use window_selection::{connect_as_window, set};

    let _serial = SERIAL.lock().await;
    let env = mail_daemon("cxselect");
    install_hooks(&env);
    let project = env.workspace_project_root.join(FOLDER);
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("hooks.cjs"), include_str!("support/codex_hooks.cjs")).unwrap();
    fs::write(project.join("a.txt"), "rosemary\nsaffron É\n").unwrap();
    let script = format!("{START}\nnode.exe hooks.cjs selection\nexit $LASTEXITCODE");
    let row = exercise_in(&env, "selection", &script, &project).await;
    let (mut window, id) = connect_as_window(&env).await;
    let release = |name: &str| fs::write(project.join(format!("{name}.seen")), "").unwrap();
    let old = Some((0, "rosemary"));
    let new = Some((1, "saffron É"));

    wait_file(&project, "unbound").await;
    let dir = ready_dir(&env, &row).await;
    let marker = dir.join("selection-hook");
    fs::write(&marker, "").unwrap();
    assert_eq!(set(&mut window, id, &row, old).await, json!({"state":"held"}));
    fs::remove_file(&marker).unwrap();
    release("unbound");
    wait_file(&project, "selected").await;
    let drawing = Drawing { base: InkBase::Canvas, strokes: vec![vec![[10000, 20000], [30000, 40000]]] };
    let req = SelectionSetReq { workspace_id: row.clone(), selection: None, drawing: Some(drawing), words: None };
    let reply = call(&mut window, id + 1, op::SELECTION_SET, serde_json::to_value(req).unwrap()).await.payload;
    assert_eq!(reply, json!({"state":"shared"}));
    release("selected");
    assert!(transcript(&project).await.contains("drawing checked"));

    let hash = sot_platform::host::state_dir::state_dir_hash(&dir);
    let socket = sot_capsule::row::row_socket_path(&hash).unwrap();
    let mut lane = sot_capsule::row::RowClient::connect(&socket, "selection-test", BOUND).unwrap();
    let status = lane.call("row.status", json!({}), BOUND).unwrap().payload;
    assert_eq!(lane.call("row.end_run", json!({"run":status["run"],"reason":"test"}), BOUND).unwrap().payload["outcome"], "ended");
    // Hold a new selection while the session is down. Leave the old binding in place for the next leg.
    let binding = dir.join("codex-thread");
    let first = fs::read(&binding).unwrap();
    fs::File::options().write(true).open(&binding).unwrap().set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000)).unwrap();
    assert_eq!(set(&mut window, id + 2, &row, new).await, json!({"state":"held"}));
    for name in ["received", "result"] { fs::remove_file(project.join(name)).unwrap(); }
    assert_eq!(lane.call("row.reset", json!({}), BOUND).unwrap().payload["outcome"], "reset");
    wait_file(&project, "reset").await;
    ready_dir(&env, &row).await;
    assert_eq!(fs::read(&binding).unwrap(), first);
    assert_eq!(entry(&env, &row).await["not_woken_by_mail"], true);
    assert_eq!(set(&mut window, id + 3, &row, new).await, json!({"state":"held"}));
    release("reset");

    wait_file(&project, "resumed").await;
    assert_eq!(set(&mut window, id + 4, &row, old).await, json!({"state":"shared"}));
    assert_eq!(set(&mut window, id + 5, &row, new).await, json!({"state":"shared"}));
    release("resumed");
    wait_file(&project, "replaced").await;
    assert_eq!(set(&mut window, id + 6, &row, None).await, json!({"state":"shared"}));
    release("replaced");
    assert!(transcript(&project).await.contains("withdrawal checked"));
    drop(lane);
    env.kill_daemon_bounded().await;
}

async fn tree(project: &Path) -> Vec<u32> {
    wait_file(project, "tree").await;
    let pids: Vec<u32> = fs::read_to_string(project.join("tree")).unwrap().split_whitespace().map(|s| s.parse().unwrap()).collect();
    let table = sot_platform::host::process_table::snapshot().unwrap();
    assert_eq!(table[&pids[1]].0, pids[0]);
    pids
}

async fn gone(pids: &[u32]) {
    poll_until(|| async {
        let table = sot_platform::host::process_table::snapshot().unwrap();
        pids.iter().all(|pid| !table.contains_key(pid)).then_some(())
    }, BOUND, "the queue process and its child to end").await;
}

#[tokio::test]
async fn queue_outcomes_second_row_and_whole_tree_at_timeout_and_daemon_exit() {
    let _serial = SERIAL.lock().await;
    let env = mail_daemon("cxtree");
    let mut sessions = Vec::new();
    for name in ["slow", "fast"] {
        let (row, project) = exercise(&env, name, START).await;
        assert!(transcript(&project).await.contains(&format!("handle={name} identity=ok")));
        let dir = ready_dir(&env, &row).await;
        sessions.push((project, dir.join("codex-thread")));
    }
    let [(slow, first), (fast, second)] = sessions.as_slice() else { unreachable!() };
    let id = |n| format!("12345678-1234-4567-8123-123456789ab{n}");
    let bind = |path: &Path, n| fs::write(path, format!("{}\r\n", id(n))).unwrap();
    fs::write(slow.join("mode"), "hang").unwrap();
    bind(first, 1);
    mail(&env, "slow");
    let pids = tree(slow).await;
    bind(second, 2);
    mail(&env, "fast");
    wait_file(fast, &format!("asked-{}", id(2))).await;
    assert!(sot_platform::host::process_table::snapshot().unwrap().contains_key(&pids[1]));
    gone(&pids).await;
    let outcomes = |text: &str| env.daemon_log_since(0).matches(text).count();
    assert!(outcomes("the request is queued") > 0);
    poll_until(|| async { (outcomes("outcome is unclear") > 0).then_some(()) }, BOUND, "the timeout").await;
    for (n, mode) in [(3,"wrong"), (4,"unclear"), (5,"refuse")] {
        let line = if n == 5 { "refused before it stored anything" } else { "outcome is unclear" };
        let before = outcomes(line);
        fs::write(fast.join("mode"), mode).unwrap();
        bind(second, n);
        poll_until(|| async { (outcomes(line) > before).then_some(()) }, BOUND, mode).await;
        assert_eq!(fast.join(format!("asked-{}", id(n))).exists(), n != 5);
    }
    assert!(fast.join("refused").exists());
    fs::remove_file(slow.join("tree")).unwrap();
    bind(first, 6);
    let pids = tree(slow).await;
    env.kill_daemon_bounded().await;
    gone(&pids).await;
}
