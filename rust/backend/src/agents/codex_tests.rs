use super::argv;
use std::{fs, path::Path};

const FLAGS: &[&str] = &[
    "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
    "--no-alt-screen", "--no-daemon", "-c", "plugins.sot-comm@sot-local.enabled=false",
    "-c", "plugins.sot-row@sot-local.enabled=true",
    "[sot-comm] Run the sot-session-start skill now using its Windows PowerShell instructions. Take this row's identity only from a successful BOOTSTRAP-ARM line with identity=ok. On failure or mismatch, report the problem in this pane and stop without claiming a handle. Read the HANDOFF file if given before other work, then run comm-poll.sh exactly once and handle the mail.",
];

fn launch(dirs: &[&Path], cwd: &Path) -> Result<Vec<String>, String> {
    argv(Some(&std::env::join_paths(dirs).unwrap()), Some(cwd))
}

#[test]
fn native_codex_is_absolute_and_never_selected_from_the_project() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("a b's & %PATH% é");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("codex.exe"), "decoy").unwrap();
    let dirs = [Path::new("."), Path::new(""), &project, tmp.path()];
    assert!(launch(&dirs, &project).unwrap_err().contains("Codex not found"));
    let program = tmp.path().join("codex.exe");
    fs::write(&program, "").unwrap();
    let got = launch(&dirs, &project).unwrap();
    assert_eq!(Path::new(&got[0]), program);
    assert_eq!(&got[1..], FLAGS);
}

#[test]
fn npm_requires_the_package_and_node_and_runs_neither_shim() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("Codex & Co.'s %bin% é");
    let package = bin.join("node_modules/@openai/codex");
    fs::create_dir_all(package.join("bin")).unwrap();
    for shim in ["codex.cmd", "codex.ps1"] { fs::write(bin.join(shim), "exit 1").unwrap(); }
    let other = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let run = || launch(&[other.path(), &bin], project.path());
    assert!(run().unwrap_err().contains("unknown Codex layout"));
    let js = package.join("bin/codex.js");
    fs::write(&js, "").unwrap();
    let manifest = package.join("package.json");
    fs::write(&manifest, r#"{"name":"other","bin":{"codex":"bin/codex.js"}}"#).unwrap();
    assert!(run().unwrap_err().contains("unknown Codex layout"));
    fs::write(&manifest, r#"{"name":"@openai/codex","bin":{"codex":"bin/codex.js"}}"#).unwrap();
    assert!(run().unwrap_err().contains("node.exe"));
    for dir in [other.path(), &bin] {
        let node = dir.join("node.exe");
        fs::write(&node, "").unwrap();
        let got = run().unwrap();
        assert_eq!(Path::new(&got[0]), node);
        assert_eq!(Path::new(&got[1]), js);
        assert_eq!(&got[2..], FLAGS);
    }
}
