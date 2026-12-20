#![cfg(windows)]
//! Exercise workspace.create and ConPTY on the Windows shard that installs Node.
//! Scratch daemons only. Neither producer needs an account or contacts a model.
#[allow(dead_code)]
mod support;

use serde_json::{json, Value};
use sot_protocol::op;
use std::{fs, path::Path, time::Duration};
use support::{call, connect_and_hello, find_row, poll_for_phase, poll_until, Env, BOUND};

static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const FOLDER: &str = "one's & %PATH% É";
const FLAGS: &[&str] = &[
    "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
    "--no-alt-screen", "--no-daemon", "-c", "plugins.sot-comm@sot-local.enabled=false",
    "-c", "plugins.sot-row@sot-local.enabled=false",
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
async fn missing_codex_unknown_layout_and_missing_node_create_no_session() {
    let _serial = SERIAL.lock().await;
    let env = Env::new("cxrefuse");
    let bin = env._tmp.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let project = &env.workspace_project_root;
    fs::write(project.join("codex.exe"), "decoy").unwrap();
    fs::write(project.join("node.exe"), "decoy").unwrap();
    let path = format!(".;{};{}", project.display(), bin.display());
    env.spawn_sotd_with_env(&[("PATH", &path)]);
    let (mut conn, mut id) = connect_and_hello(&env.socket_path).await;
    let before = call(&mut conn, id, op::WORKSPACE_LIST, json!({})).await.payload;
    let ids = |v: &Value| v["workspaces"].as_array().unwrap().iter().map(|r| r["workspace_id"].clone()).collect::<Vec<_>>();
    for why in ["Codex not found", "unknown Codex layout", "node.exe"] {
        if why == "unknown Codex layout" { fs::write(bin.join("codex.cmd"), "exit /b 1").unwrap(); }
        if why == "node.exe" { npm(&bin); }
        let refused = call(&mut conn, id + 1, op::WORKSPACE_CREATE, request(project)).await.payload;
        assert_eq!(refused["code"], "unsupported_agent_on_this_host", "{refused}");
        assert!(refused["error"].as_str().unwrap().contains(why), "{refused}");
        assert!(refused.get("workspace_id").is_none());
        let after = call(&mut conn, id + 2, op::WORKSPACE_LIST, json!({})).await.payload;
        assert_eq!(ids(&before), ids(&after));
        id += 2;
    }
    env.kill_daemon_bounded().await;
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
        let src = env._tmp.path().join("stub.rs");
        fs::write(&src, r#"
fn main() {
    let mut record = vec![std::env::current_dir().unwrap().into_os_string().into_string().unwrap()];
    record.extend(std::env::args());
    std::fs::write("received.tmp", record.join("\n")).unwrap();
    std::fs::rename("received.tmp", "received").unwrap();
    std::thread::sleep(std::time::Duration::from_secs(120));
}
"#).unwrap();
        let exe = bin.join("codex.exe");
        let mut compiler = std::process::Command::new("rustc");
        compiler.arg(&src).arg("-o").arg(&exe);
        sot_platform::test_wait::run_within(&mut compiler, Duration::from_secs(60)).ok();
        exe
    };
    let settings = env.state_root.join("sot/config");
    fs::create_dir_all(&settings).unwrap();
    let declaration = toml::to_string(&json!({"trust":{"root_prefix":env.workspace_project_root}})).unwrap();
    fs::write(settings.join("settings.toml"), declaration).unwrap();
    let home = env.home_root.join("codex home");
    fs::create_dir(&home).unwrap();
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
    assert!(entry.get("not_woken_by_mail").is_none());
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
