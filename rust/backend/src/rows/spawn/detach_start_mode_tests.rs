    use super::*;

#[test]
fn only_a_resume_by_id_is_first_run_only() {
    let ordinary: Vec<String> = ["claude", "--permission-mode", "auto", "/sot-session-start"].map(String::from).to_vec();
    assert!(first_run_only(&ordinary).is_empty());
    let reauth: Vec<String> =
        ["claude", "--permission-mode", "auto", "--resume", "abc", "/sot-session-start"].map(String::from).to_vec();
    assert_eq!(first_run_only(&reauth), ["--first-run-only", "--resume", "--first-run-only", "abc"]);
    let native_codex: Vec<String> = ["C:/codex.exe", "resume", "abc", "--no-daemon"].map(String::from).to_vec();
    assert_eq!(first_run_only(&native_codex), ["--first-run-only", "resume", "--first-run-only", "abc"]);
}

/// The shell before a leg's agent, run as the supervisor runs it: the agent gets its own argv, and the name of the last
/// conversation is gone when it starts unless it resumes one.
#[cfg(unix)]
#[test]
fn a_leg_that_starts_a_new_conversation_forgets_the_last_one_and_a_resumed_one_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    for (kind, name) in [("claude", "claude-session"), ("codex", "codex-thread")] {
        let (file, marker) = (dir.path().join(name), dir.path().join("selection-hook"));
        for (resume, kept) in [("", false), ("--resume an-id", true)] {
            std::fs::write(&file, "an-id").unwrap();
            std::fs::write(&marker, "").unwrap();
            let head = clear_and_exec(dir.path(), kind);
            let mut leg = std::process::Command::new(&head[0]);
            leg.args(&head[1..]).args(["/bin/echo", "a b"]).args(resume.split_whitespace());
            let ran = sot_platform::test_wait::run_within(&mut leg, std::time::Duration::from_secs(60));
            let marked = if kind == "codex" { format!(" --selection-marker {}", marker.display()) } else { String::new() };
            assert_eq!(ran.stdout.trim_end(), format!("a b {resume}").trim_end().to_string() + &marked, "{kind}: {ran}");
            assert_eq!(file.exists(), kept, "{kind} {resume:?}");
            assert_eq!(marker.exists(), kind != "codex", "{kind} {resume:?}");
        }
    }
    assert!(clear_and_exec(dir.path(), "none").is_empty(), "a bare shell runs as it is");
}

#[test]
fn mode_flag_matches_the_sot_capsule_cli() {
    assert_eq!(mode_flag(StartMode::Start), "--start");
    assert_eq!(mode_flag(StartMode::Resume), "--resume");
}

#[cfg(windows)]
#[test]
fn mixed_case_inherited_names_cannot_override_the_rows_binding_or_identity() {
    let inherited = ["SoT_CODEX_THREAD_FILE", "sot_workspace_id", "sot_selection_file", "ClaudeCode"]
        .map(|key| (key.into(), "outer".into())).into();
    let row = [("SOT_CODEX_THREAD_FILE".into(), "own".into()), ("SOT_WORKSPACE_ID".into(), "here".into())];
    assert_eq!(leg_env(inherited, &row, &[]), row.map(|(key, value)| (std::ffi::OsString::from(key), std::ffi::OsString::from(value))));
}

#[test]
fn the_scrub_comes_before_the_rows_pairs_so_the_row_keeps_its_selection_file() {
    let os = |s: &str| std::ffi::OsString::from(s);
    let inherited = [("SOT_SELECTION_FILE", "/outer/selection.json"), ("CLAUDECODE", "1"), ("KEEP", "x")]
        .map(|(k, v)| (os(k), os(v)))
        .into();
    let row = [("SOT_SELECTION_FILE".to_string(), "/row/selection.json".to_string())];
    let env: std::collections::BTreeMap<_, _> = leg_env(inherited, &row, &[]).into_iter().collect();
    assert_eq!(env[&os("SOT_SELECTION_FILE")], os("/row/selection.json"));
    assert!(!env.contains_key(&os("CLAUDECODE")));
    assert_eq!(env[&os("KEEP")], os("x"));
    // A daemon whose own environment had one, and a row that names none, leaves the leg with none.
    let inherited = [(os("SOT_SELECTION_FILE"), os("/outer/selection.json"))].into();
    assert!(leg_env(inherited, &[], &[]).is_empty());
}
