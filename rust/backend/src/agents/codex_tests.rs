use super::argv;
use std::{fs, path::Path};

const FLAGS: &[&str] = &[
    "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
    "--no-alt-screen", "--no-daemon", "-c", "plugins.sot-comm@sot-local.enabled=false",
    "-c", "plugins.sot-row@sot-local.enabled=true",
    "[sot-comm] Run the sot-session-start skill now using its Windows PowerShell instructions. Take this row's identity only from a successful BOOTSTRAP-ARM line with identity=ok. On failure or mismatch, report the problem in this pane and stop without claiming a handle. Read the HANDOFF file if given before other work, then run comm-poll.sh exactly once and handle the mail.",
];

fn launch(dirs: &[&Path]) -> Result<Vec<String>, String> {
    argv(Some(&std::env::join_paths(dirs).unwrap()))
}

#[test]
fn codex_uses_only_absolute_path_entries_even_in_the_project() {
    const CHILD: &str = "SOT_TEST_CODEX_CWD";
    if std::env::var_os(CHILD).is_none() {
        // Changing the parent test process's cwd would race every other test.
        let tmp = tempfile::tempdir().unwrap();
        let project = tmp.path().join("a b's & %PATH% é");
        fs::create_dir(&project).unwrap();
        fs::write(project.join("codex.exe"), "decoy").unwrap();
        fs::create_dir(project.join("bin")).unwrap();
        for exe in ["git.exe", "bash.exe"] { fs::write(project.join("bin").join(exe), "decoy").unwrap(); }
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.current_dir(project).env(CHILD, "1").args(["--exact", "agents::codex::tests::codex_uses_only_absolute_path_entries_even_in_the_project"]);
        let result = sot_platform::test_wait::run_within(&mut child, std::time::Duration::from_secs(30)).ok();
        assert!(result.stdout.contains("test result: ok. 1 passed"), "{result}");
        return;
    }
    let cwd = std::env::current_dir().unwrap();
    assert!(Path::new("codex.exe").is_file());
    // A relative entry cannot select the project's shell, even with both Git executables.
    let bash = sot_platform::host::paths::git_bash(std::ffi::OsStr::new("bin"));
    assert_ne!(bash, Some(cwd.join("bin/bash.exe")));
    assert!(launch(&[Path::new("."), Path::new("")]).unwrap_err().contains("Codex not found"));
    let got = launch(&[&cwd]).unwrap();
    assert_eq!(Path::new(&got[0]), cwd.join("codex.exe"));
    assert_eq!(&got[1..], FLAGS);
}

#[test]
fn a_resumed_conversation_stands_between_the_program_and_its_flags() {
    for program in [&["C:/codex.exe"][..], &["C:/node.exe", "C:/codex.js"][..]] {
        let argv: Vec<String> = program.iter().chain(FLAGS).map(|a| a.to_string()).collect();
        let want: Vec<&str> = program.iter().copied().chain(["resume", "an-id"]).chain(FLAGS.iter().copied()).collect();
        assert_eq!(super::resumed(argv, "an-id"), want);
    }
}

#[test]
fn npm_requires_the_package_and_node_and_runs_neither_shim() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("Codex & Co.'s %bin% é");
    let package = bin.join("node_modules/@openai/codex");
    fs::create_dir_all(package.join("bin")).unwrap();
    for shim in ["codex.cmd", "codex.ps1"] { fs::write(bin.join(shim), "exit 1").unwrap(); }
    let other = tempfile::tempdir().unwrap();
    let run = || launch(&[other.path(), &bin]);
    assert!(run().unwrap_err().contains("node_modules/@openai/codex"));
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
