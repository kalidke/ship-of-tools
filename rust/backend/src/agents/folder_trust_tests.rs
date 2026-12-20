//! Scope, project-key spelling and JSON preservation controls.
use super::super::accounts::CLAUDE_ACCOUNTS_DIR;
use super::super::support_tests::touch_dir;
use super::*;

fn claude_trust_file(home: &Path, account: &str) -> PathBuf {
    if account.is_empty() || account == "default" {
        home.join(CLAUDE_TRUST_FILE)
    } else {
        super::super::accounts::claude_config_dir(home, account).join(CLAUDE_TRUST_FILE)
    }
}
fn ensure_folder_trusted(
    home: &Path,
    account: &str,
    root: &Path,
    prefix: Option<&Path>,
) -> Result<TrustOutcome, String> {
    super::ensure_folder_trusted(&claude_trust_file(home, account), root, prefix)
}

#[test]
fn claude_project_key_maps_backslashes_only_on_windows() {
    assert_eq!(
        claude_project_key(r"C:\Users\u\repo", true),
        "C:/Users/u/repo"
    );
    assert_eq!(
        claude_project_key(r"C:\Users\u\repo", false),
        r"C:\Users\u\repo"
    );
    assert_eq!(
        claude_project_key("C:/Users/u/repo", true),
        "C:/Users/u/repo"
    );
    assert_eq!(
        claude_project_key("C:/Users/u/repo", false),
        "C:/Users/u/repo"
    );
}

#[test]
#[cfg(windows)]
fn a_backslash_root_is_recorded_under_the_slash_key() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let root = parent.join("some-repo");
    touch_dir(&root);
    assert_eq!(
        ensure_folder_trusted(home, "", &root, Some(&parent)),
        Ok(TrustOutcome::Recorded)
    );
    let text = std::fs::read_to_string(claude_trust_file(home, "")).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let key = claude_project_key(&root.to_string_lossy(), true);
    assert!(!key.contains('\\'));
    assert_eq!(
        doc["projects"][&key][TRUST_ACCEPTED_KEY],
        serde_json::Value::Bool(true)
    );
}

// ---- declared-folder trust (the prompt the daemon pre-answers) ----

/// Stand-in for the parent directory the owner declares: made inside a
/// tempdir, so no real path from any machine appears in this repo.
fn declared_parent(home: &Path) -> PathBuf {
    let p = home.join("declared-parent");
    touch_dir(&p);
    p
}

/// What the trust file actually records for `root` -- `None` when the
/// file, the `projects` table, or the entry is absent.
fn recorded_trust(file: &Path, root: &Path) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    v.get("projects")?
        .get(claude_project_key(&root.to_string_lossy(), cfg!(windows)).as_str())?
        .get("hasTrustDialogAccepted")?
        .as_bool()
}

#[test]
fn a_root_under_the_declared_prefix_is_recorded_as_trusted() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let root = parent.join("some-repo");
    touch_dir(&root);

    assert_eq!(
        ensure_folder_trusted(home, "", &root, Some(&parent)),
        Ok(TrustOutcome::Recorded)
    );
    assert_eq!(
        recorded_trust(&claude_trust_file(home, ""), &root),
        Some(true)
    );
}

#[test]
fn a_root_outside_the_declared_prefix_leaves_the_file_byte_identical() {
    // The 2026-09-03 rule still standing where it applies: outside the
    // declared set the daemon adds no trust flag at all.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let outside = home.join("elsewhere").join("some-repo");
    touch_dir(&outside);
    let file = claude_trust_file(home, "");
    let before = br#"{"numStartups":3,"projects":{}}"#.to_vec();
    std::fs::write(&file, &before).unwrap();

    assert_eq!(
        ensure_folder_trusted(home, "", &outside, Some(&parent)),
        Ok(TrustOutcome::Outside)
    );
    assert_eq!(std::fs::read(&file).unwrap(), before, "byte-identical");
}

#[test]
fn the_declared_prefix_matches_whole_path_components_only() {
    // `<parent>-other` is NOT under `<parent>`: a plain string-prefix
    // test would trust it, which is precisely the over-grant to refuse.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let sibling = PathBuf::from(format!("{}-other", parent.display())).join("some-repo");
    touch_dir(&sibling);

    assert_eq!(
        ensure_folder_trusted(home, "", &sibling, Some(&parent)),
        Ok(TrustOutcome::Outside)
    );
    assert!(
        !claude_trust_file(home, "").exists(),
        "nothing may be written"
    );
}

#[test]
fn a_dot_dot_spelling_that_escapes_the_prefix_records_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let escaped = home.join("elsewhere").join("some-repo");
    touch_dir(&escaped);
    let spelled = parent.join("..").join("elsewhere").join("some-repo");
    assert_eq!(
        ensure_folder_trusted(home, "", &spelled, Some(&parent)),
        Ok(TrustOutcome::Outside)
    );
    assert!(!claude_trust_file(home, "").exists());
}

#[test]
fn recording_trust_preserves_every_other_key_and_other_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let root = parent.join("some-repo");
    touch_dir(&root);
    let other = "/not-under-the-prefix/another-project";
    let file = claude_trust_file(home, "");
    std::fs::write(
        &file,
        serde_json::to_vec_pretty(&serde_json::json!({
            "numStartups": 7,
            "installMethod": "native",
            "projects": {
                other: { "hasTrustDialogAccepted": false, "allowedTools": ["Bash"] },
            },
        }))
        .unwrap(),
    )
    .unwrap();

    assert_eq!(
        ensure_folder_trusted(home, "", &root, Some(&parent)),
        Ok(TrustOutcome::Recorded)
    );
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(v["numStartups"], 7);
    assert_eq!(v["installMethod"], "native");
    assert_eq!(
        v["projects"][other]["hasTrustDialogAccepted"], false,
        "another project's own answer stands"
    );
    assert_eq!(v["projects"][other]["allowedTools"][0], "Bash");
    assert_eq!(recorded_trust(&file, &root), Some(true));
}

#[test]
fn an_absent_trust_file_is_created_with_only_that_one_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let root = parent.join("some-repo");
    touch_dir(&root);
    let file = claude_trust_file(home, "");
    assert!(!file.exists());

    assert_eq!(
        ensure_folder_trusted(home, "", &root, Some(&parent)),
        Ok(TrustOutcome::Recorded)
    );
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(
        v.as_object().unwrap().len(),
        1,
        "no key invented beyond projects"
    );
    assert_eq!(v["projects"].as_object().unwrap().len(), 1);
    assert_eq!(recorded_trust(&file, &root), Some(true));
}

#[test]
fn no_declared_prefix_writes_nothing_at_all() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let root = declared_parent(home).join("some-repo");
    touch_dir(&root);

    assert_eq!(
        ensure_folder_trusted(home, "", &root, None),
        Ok(TrustOutcome::NotDeclared)
    );
    assert!(
        !claude_trust_file(home, "").exists(),
        "with nothing declared the dialog is answered by hand -- today's behaviour"
    );
}

#[test]
fn a_named_accounts_trust_file_is_the_one_inside_its_own_config_dir() {
    // The reauth case: another account's config dir has never trusted
    // this folder, which is why a resumed leg stops just like a first
    // spawn -- and why the same call covers both.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let root = parent.join("some-repo");
    touch_dir(&root);
    let dir = super::super::accounts::claude_config_dir(home, "second");
    touch_dir(&dir);

    assert_eq!(
        ensure_folder_trusted(home, "second", &root, Some(&parent)),
        Ok(TrustOutcome::Recorded)
    );
    assert_eq!(recorded_trust(&dir.join(".claude.json"), &root), Some(true));
    assert!(
        !home.join(".claude.json").exists(),
        "the default account's file is untouched"
    );
}

#[test]
fn the_default_accounts_trust_file_sits_beside_its_config_dir_not_inside_it() {
    // Checked against a real installation: with CLAUDE_CONFIG_DIR unset
    // the trust record is `<home>/.claude.json`. `<home>/.claude/.claude.json`
    // also exists there but carries no `projects` table at all, so
    // joining the config dir would write a file claude never reads.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    assert_eq!(claude_trust_file(home, ""), home.join(".claude.json"));
    assert_eq!(
        claude_trust_file(home, "default"),
        home.join(".claude.json")
    );
    assert_eq!(
        claude_trust_file(home, "second"),
        home.join(CLAUDE_ACCOUNTS_DIR)
            .join("second")
            .join(".claude.json")
    );
}

#[test]
fn a_relative_declared_prefix_is_refused_and_trusts_nothing() {
    // A relative prefix cannot be reasoned about against an absolute
    // root: say so instead of silently trusting or silently skipping.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let root = declared_parent(home).join("some-repo");
    touch_dir(&root);

    let err =
        ensure_folder_trusted(home, "", &root, Some(Path::new("declared-parent"))).unwrap_err();
    assert!(err.contains("absolute"), "{err}");
    assert!(!claude_trust_file(home, "").exists());
}

#[test]
fn an_unreadable_trust_file_is_refused_rather_than_clobbered() {
    // Claude Code owns this file. A shape we cannot parse is left alone:
    // the caller logs and starts the agent anyway, so the worst outcome
    // is the prompt appearing.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let root = parent.join("some-repo");
    touch_dir(&root);
    let file = claude_trust_file(home, "");
    let before = b"not json at all".to_vec();
    std::fs::write(&file, &before).unwrap();

    assert!(ensure_folder_trusted(home, "", &root, Some(&parent)).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), before, "byte-identical");
}

#[test]
fn an_already_trusted_root_is_left_byte_identical() {
    // Every spawn calls this; a root claude already trusts must not mean
    // rewriting a file claude may be writing at the same moment.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let root = parent.join("some-repo");
    touch_dir(&root);
    let file = claude_trust_file(home, "");
    assert_eq!(
        ensure_folder_trusted(home, "", &root, Some(&parent)),
        Ok(TrustOutcome::Recorded)
    );
    let before = std::fs::read(&file).unwrap();

    assert_eq!(
        ensure_folder_trusted(home, "", &root, Some(&parent)),
        Ok(TrustOutcome::AlreadyTrusted)
    );
    assert_eq!(std::fs::read(&file).unwrap(), before, "byte-identical");
}

// ---- the layer folder a leg adds with --add-dir ----

#[test]
fn the_layer_is_recorded_wherever_it_lies_once_a_prefix_is_declared() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let layer = home.join("comm").join("claude-layer");
    touch_dir(&layer);
    let file = claude_trust_file(home, "");
    assert_eq!(
        super::ensure_folder_trusted(&file, &layer, Some(&parent)),
        Ok(TrustOutcome::Outside),
        "the row's rule leaves it out: it is outside the prefix"
    );
    assert!(!file.exists());

    assert_eq!(super::ensure_layer_trusted(&file, &layer, Some(&parent)), Ok(TrustOutcome::Recorded));
    assert_eq!(recorded_trust(&file, &layer), Some(true));
    let before = std::fs::read(&file).unwrap();
    assert_eq!(super::ensure_layer_trusted(&file, &layer, Some(&parent)), Ok(TrustOutcome::AlreadyTrusted));
    assert_eq!(std::fs::read(&file).unwrap(), before, "byte-identical");
}

#[test]
fn the_layer_is_recorded_beside_what_the_file_already_holds() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let parent = declared_parent(home);
    let layer = home.join("claude-layer");
    touch_dir(&layer);
    let file = claude_trust_file(home, "");
    std::fs::write(&file, br#"{"numStartups":3,"projects":{"/elsewhere":{"hasTrustDialogAccepted":true,"x":1}}}"#).unwrap();
    assert_eq!(super::ensure_layer_trusted(&file, &layer, Some(&parent)), Ok(TrustOutcome::Recorded));
    let doc: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(doc["numStartups"], 3);
    assert_eq!(doc["projects"]["/elsewhere"]["x"], 1);
    assert_eq!(recorded_trust(&file, &layer), Some(true));
}

#[test]
fn no_declaration_or_a_relative_one_records_no_layer() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let layer = home.join("claude-layer");
    touch_dir(&layer);
    let file = claude_trust_file(home, "");
    assert_eq!(super::ensure_layer_trusted(&file, &layer, None), Ok(TrustOutcome::NotDeclared));
    assert!(!file.exists(), "the owner's opt-in is the same for the layer as for a row's folder");
    assert!(super::ensure_layer_trusted(&file, &layer, Some(Path::new("relative"))).is_err());
    assert!(!file.exists());
}

/// A stand-in for what the installer writes into this box's own
/// settings file -- built in a tempdir, so no real path from any
/// machine appears in this repo.
fn declare_in_settings(config_dir: &Path, prefix: &Path) {
    touch_dir(config_dir);
    std::fs::write(
        config_dir.join(SETTINGS_FILE),
        toml::to_string(&serde_json::json!({"layout": {"preset": "auto"}, "trust": {"root_prefix": prefix.to_string_lossy()}})).unwrap(),
    )
    .unwrap();
}

#[test]
fn the_declared_prefix_is_read_from_this_boxs_own_settings_file() {
    let tmp = tempfile::tempdir().unwrap();
    let config = tmp.path().join("config");
    let parent = declared_parent(tmp.path());
    declare_in_settings(&config, &parent);
    assert_eq!(declared_root_prefix(&config), Some(parent));
}

#[test]
fn an_absent_or_silent_settings_file_declares_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let config = tmp.path().join("config");
    assert_eq!(
        declared_root_prefix(&config),
        None,
        "no file -- nothing is trusted unless declared"
    );
    touch_dir(&config);
    std::fs::write(config.join(SETTINGS_FILE), "[layout]\npreset = \"auto\"\n").unwrap();
    assert_eq!(
        declared_root_prefix(&config),
        None,
        "somebody else's keys declare nothing"
    );
    std::fs::write(config.join(SETTINGS_FILE), "[trust]\nroot_prefix = \"\"\n").unwrap();
    assert_eq!(
        declared_root_prefix(&config),
        None,
        "an empty declaration is not a blanket one"
    );
    std::fs::write(config.join(SETTINGS_FILE), "# root_prefix = \"/x\"\n").unwrap();
    assert_eq!(
        declared_root_prefix(&config),
        None,
        "a commented line is not a declaration"
    );
}

#[test]
fn the_same_key_outside_the_trust_table_is_not_a_declaration() {
    assert_eq!(
        parse_declared_root_prefix("[layout]\nroot_prefix = \"/somebody/elses/key\"\n"),
        None
    );
}

// TOML table whitespace does not change the declaration schema.
#[test]
fn a_spaced_trust_header_is_the_same_table() {
    assert_eq!(
        parse_declared_root_prefix("[ trust ]\nroot_prefix = \"/declared/here\"\n"),
        Some(PathBuf::from("/declared/here"))
    );
}

#[test]
fn resolution_failure_preserves_existing_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let prefix = declared_parent(home);
    let file = claude_trust_file(home, "");
    let before = b"{\"projects\":{},\"unrelated\":true}";
    std::fs::write(&file, before).unwrap();
    let error =
        ensure_folder_trusted(home, "", &prefix.join("missing"), Some(&prefix)).unwrap_err();
    assert!(error.contains("project root"));
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn resolved_aliases_keep_the_original_cwd_key() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let prefix = declared_parent(home);
    let root = prefix.join("repo");
    touch_dir(&root);
    let alias = home.join("alias");
    std::os::unix::fs::symlink(&prefix, &alias).unwrap();
    let cwd = alias.join("repo");
    assert_eq!(
        ensure_folder_trusted(home, "", &cwd, Some(&prefix)),
        Ok(TrustOutcome::Recorded)
    );
    let file = claude_trust_file(home, "");
    assert_eq!(recorded_trust(&file, &cwd), Some(true));
    assert_eq!(recorded_trust(&file, &root), None);
    println!("W1 C2 alias PASS: OS-resolved containment; original cwd key retained");
}

#[cfg(windows)]
#[test]
fn windows_case_and_drive_alias_keep_the_cwd_key() {
    let temp = tempfile::tempdir().unwrap();
    let home = crate::agents::support_tests::platform_spelling(temp.path());
    // The real case: a drive-alias NOT CHECKED here is a missing facility. The unavailable control below makes it on
    // purpose and keeps it.
    run_windows_alias_receipts(&home, &mut |receipt| {
        if receipt.contains("NOT CHECKED") {
            not_checked(receipt);
        } else {
            println!("{receipt}");
        }
    });
}

/// A real case whose facility is missing. On CI, which GitHub marks with `CI` and whose hosted runner must supply the
/// facility, that fails naming what was missing; elsewhere it prints its named NOT CHECKED line.
#[cfg(windows)]
#[track_caller]
fn not_checked(line: &str) {
    assert!(
        std::env::var_os("CI").is_none(),
        "on CI a missing facility is not a pass: {line}"
    );
    println!("{line}");
}

#[cfg(windows)]
fn run_windows_alias_receipts(home: &Path, emit: &mut impl FnMut(&str)) {
    let case_home = home.join("case-control");
    touch_dir(&case_home);
    let prefix = declared_parent(&case_home);
    let root = prefix.join("mixed-case");
    touch_dir(&root);
    let alias = prefix.join("MIXED-CASE");
    assert_ne!(alias.as_os_str(), root.as_os_str());
    assert_eq!(
        crate::agents::support_tests::platform_spelling(&alias),
        crate::agents::support_tests::platform_spelling(&root),
        "W1 P4 STOP: directory-case alias does not converge"
    );
    assert_eq!(
        ensure_folder_trusted(&case_home, "", &alias, Some(&prefix)),
        Ok(TrustOutcome::Recorded)
    );
    assert_eq!(
        recorded_trust(&claude_trust_file(&case_home, ""), &alias),
        Some(true)
    );
    emit("W1 P4 case spelling PASS: OS comparison converges; original cwd key retained");

    let drive_home = home.join("drive-control");
    touch_dir(&drive_home);
    let prefix = declared_parent(&drive_home);
    let root = prefix.join("mixed-case");
    touch_dir(&root);
    let mut spelling = root.to_str().unwrap().to_owned();
    if spelling.as_bytes().get(1) != Some(&b':') || !spelling.as_bytes()[0].is_ascii_alphabetic() {
        emit("W1 P4 drive-alias NOT CHECKED: fixture has no drive-letter spelling");
        return;
    }
    let drive = spelling.as_bytes()[0];
    let opposite = if drive.is_ascii_uppercase() {
        drive.to_ascii_lowercase()
    } else {
        drive.to_ascii_uppercase()
    };
    spelling.replace_range(..1, &(opposite as char).to_string());
    let alias = PathBuf::from(spelling);
    if alias.as_os_str() == root.as_os_str() {
        emit("W1 P4 drive-alias NOT CHECKED: fixture supplies no distinct drive spelling");
        return;
    }
    assert_eq!(
        crate::agents::support_tests::platform_spelling(&alias),
        crate::agents::support_tests::platform_spelling(&root),
        "W1 P4 STOP: distinct drive alias does not converge"
    );
    assert_eq!(
        ensure_folder_trusted(&drive_home, "", &alias, Some(&prefix)),
        Ok(TrustOutcome::Recorded)
    );
    assert_eq!(
        recorded_trust(&claude_trust_file(&drive_home, ""), &alias),
        Some(true)
    );
    emit("W1 P4 drive spelling PASS: distinct drive spelling exercised; OS comparison converges; original cwd key retained");
}

#[cfg(windows)]
#[test]
fn windows_alias_receipts_unavailable_drive_has_no_pass() {
    let temp = tempfile::tempdir().unwrap();
    let home = crate::agents::support_tests::platform_spelling(temp.path());
    let verbatim = home.canonicalize().unwrap();
    assert_eq!(
        crate::agents::support_tests::platform_spelling(&verbatim),
        home,
        "W1 C5 unavailable control is not the same reachable directory"
    );
    assert_ne!(
        verbatim.to_str().unwrap().as_bytes().get(1),
        Some(&b':'),
        "W1 C5 unavailable control still supplies a drive-letter spelling"
    );
    let mut receipts = Vec::new();
    run_windows_alias_receipts(&verbatim, &mut |receipt| receipts.push(receipt.to_owned()));
    for receipt in &receipts {
        println!("{receipt}");
    }
    assert!(receipts
        .iter()
        .any(|receipt| receipt
            == "W1 P4 drive-alias NOT CHECKED: fixture has no drive-letter spelling"));
    assert!(
        receipts
            .iter()
            .all(|receipt| !receipt.contains("drive spelling PASS")
                && !receipt.contains("case/drive spelling PASS")),
        "W1 C5 unavailable drive received false PASS credit"
    );
    assert!(receipts.iter().any(|receipt| receipt
        == "W1 P4 case spelling PASS: OS comparison converges; original cwd key retained"));
    println!("W1 C5 unavailable control PASS: reachable non-drive spelling; NOT CHECKED; no drive or combined PASS");
}

#[cfg(windows)]
#[test]
fn windows_alias_receipts_available_drive_has_separate_passes() {
    let temp = tempfile::tempdir().unwrap();
    let home = crate::agents::support_tests::platform_spelling(temp.path());
    let mut receipts = Vec::new();
    run_windows_alias_receipts(&home, &mut |receipt| receipts.push(receipt.to_owned()));
    for receipt in &receipts {
        println!("{receipt}");
    }
    let case_pass = receipts.iter().position(|receipt| {
        receipt == "W1 P4 case spelling PASS: OS comparison converges; original cwd key retained"
    });
    if let Some(missing) = receipts
        .iter()
        .find(|receipt| receipt.contains("drive-alias NOT CHECKED"))
    {
        assert!(case_pass.is_some());
        assert!(receipts
            .iter()
            .all(|receipt| !receipt.contains("drive spelling PASS")
                && !receipt.contains("case/drive spelling PASS")));
        not_checked(&format!(
            "W1 C5 available control NOT CHECKED: fixture supplies no distinct drive witness ({missing})"
        ));
        return;
    }
    let drive_pass = receipts.iter().position(|receipt| receipt
        == "W1 P4 drive spelling PASS: distinct drive spelling exercised; OS comparison converges; original cwd key retained");
    assert!(
        matches!((case_pass, drive_pass), (Some(case), Some(drive)) if case < drive),
        "W1 C5 available witnesses lack separate case and drive receipts"
    );
    assert!(receipts
        .iter()
        .all(|receipt| !receipt.contains("case/drive spelling PASS")));
    println!("W1 C5 available control PASS: separate witnessed case and drive receipts");
}

#[cfg(windows)]
#[test]
fn windows_junction_escape_records_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let home = crate::agents::support_tests::platform_spelling(temp.path());
    let prefix = declared_parent(&home);
    let outside = home.join("outside");
    touch_dir(&outside);
    let link = prefix.join("escape");
    let mut command = std::process::Command::new("cmd.exe");
    command
        .args(["/D", "/C", "mklink", "/J"])
        .arg(&link)
        .arg(&outside)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[allow(
        clippy::disallowed_methods,
        reason = "test-only junction facility; retained child is drained within its bound"
    )]
    let child = command.spawn().unwrap();
    let (status, out, err) =
        sot_platform::test_isolated::drain(child).wait_within(std::time::Duration::from_secs(20));
    if !status.success() {
        not_checked(&format!(
            "W1 P4 junction NOT CHECKED: runner cannot create the fixture junction: mklink {status}; stdout {out:?}; stderr {err:?}"
        ));
        return;
    }
    if std::fs::metadata(&link).is_err() {
        not_checked("W1 P4 junction NOT CHECKED: this token cannot cross the fixture junction it made (redirection trust)");
        let _ = std::fs::remove_dir(&link);
        return;
    }
    assert_eq!(
        crate::agents::support_tests::platform_spelling(&link),
        crate::agents::support_tests::platform_spelling(&outside),
        "W1 P4 STOP: junction identity does not converge"
    );
    assert_eq!(
        ensure_folder_trusted(&home, "", &link, Some(&prefix)),
        Ok(TrustOutcome::Outside)
    );
    assert!(
        !claude_trust_file(&home, "").exists(),
        "W1 scope violation: junction escape wrote a trust file"
    );
    std::fs::remove_dir(&link).unwrap();
    println!("W1 P4 junction PASS: OS comparison converges; escape records nothing");
}

#[cfg(windows)]
#[test]
fn windows_short_name_keeps_the_cwd_key_when_available() {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let temp = tempfile::tempdir().unwrap();
    let home = crate::agents::support_tests::platform_spelling(temp.path());
    let prefix = declared_parent(&home);
    let root = prefix.join("long directory spelling for short alias");
    touch_dir(&root);
    let input: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut buffer = vec![0u16; 32768];
    let length = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetShortPathNameW(
            input.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
        )
    } as usize;
    let error = std::io::Error::last_os_error();
    if length == 0 || length >= buffer.len() {
        not_checked(&format!(
            "W1 P4 short-name NOT CHECKED: runner exposes no short spelling (GetShortPathNameW returned {length}: {error})"
        ));
        return;
    }
    let alias = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length]));
    if alias == root {
        not_checked(&format!(
            "W1 P4 short-name NOT CHECKED: filesystem supplies no distinct short spelling ({})",
            root.display()
        ));
        return;
    }
    assert_eq!(
        crate::agents::support_tests::platform_spelling(&alias),
        crate::agents::support_tests::platform_spelling(&root),
        "W1 P4 STOP: short-name identity does not converge"
    );
    assert_eq!(
        ensure_folder_trusted(&home, "", &alias, Some(&prefix)),
        Ok(TrustOutcome::Recorded)
    );
    assert_eq!(
        recorded_trust(&claude_trust_file(&home, ""), &alias),
        Some(true)
    );
    println!("W1 P4 short-name PASS: OS comparison converges; original cwd key retained");
}

#[test]
fn two_preparations_never_share_a_temporary_name() {
    assert_ne!(trust_temp_name(".claude.json"), trust_temp_name(".claude.json"));
}

// ---- the trust restart's question ----

#[test]
fn the_restart_asks_the_scope_the_record_uses() {
    use super::super::support_tests::{platform_spelling, self_file_env_guarded};
    if !sot_platform::test_isolated::run_isolated(
        "agents::folder_trust::tests::the_restart_asks_the_scope_the_record_uses",
    ) {
        return;
    }
    let _guard = self_file_env_guarded();
    let temp = tempfile::tempdir().unwrap();
    let home = platform_spelling(temp.path());
    std::env::set_var("HOME", &home);
    std::env::set_var("USERPROFILE", &home);
    std::env::set_var("XDG_CONFIG_HOME", home.join("config"));
    std::env::set_var("LOCALAPPDATA", home.join("local"));
    let prefix = home.join("projects");
    let inside = prefix.join("repo");
    let outside = home.join("outside");
    touch_dir(&inside);
    touch_dir(&outside);
    let file = crate::rows::store::app_config_dir().join(SETTINGS_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let declare = |prefix: &str| {
        let text = toml::to_string(&serde_json::json!({"trust": {"root_prefix": prefix}})).unwrap();
        std::fs::write(&file, text).unwrap();
    };

    assert_eq!(under_declared_prefix(&inside), Ok(false), "no declaration");
    declare(prefix.to_str().unwrap());
    assert_eq!(under_declared_prefix(&inside), Ok(true));
    assert_eq!(under_declared_prefix(&outside), Ok(false));
    let sibling = home.join("projects2").join("repo");
    touch_dir(&sibling);
    assert_eq!(under_declared_prefix(&sibling), Ok(false), "a sibling sharing the name prefix");
    #[cfg(unix)]
    {
        let link = prefix.join("escape");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert_eq!(under_declared_prefix(&link), Ok(false), "a symlink out of the prefix");
    }
    assert!(under_declared_prefix(Path::new("relative/root")).is_err());
    declare("relative/prefix");
    assert!(under_declared_prefix(&inside).is_err(), "a relative prefix");
    // The record answers the same: what it records is what the restart may restart.
    declare(prefix.to_str().unwrap());
    assert_eq!(ensure_folder_trusted(&home, "", &inside, Some(&prefix)), Ok(TrustOutcome::Recorded));
    assert_eq!(ensure_folder_trusted(&home, "", &outside, Some(&prefix)), Ok(TrustOutcome::Outside));
}

#[test]
fn windows_codex_trust_matches_the_observed_literal_toml_key() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("config.toml");
    // Codex 0.179.0 wrote a literal lowercase key on Windows for this ASCII folder shape.
    let observed = r#"[projects.'c:\users\example\proj mixed\sub dir']
trust_level = "trusted"
"#;
    let project = Path::new(r"C:\Users\Example\Proj Mixed\Sub Dir");
    assert_eq!(record_codex_trust(&file, project), Ok(TrustOutcome::Recorded));
    let written = std::fs::read_to_string(file).unwrap();
    assert_eq!(toml::from_str::<toml::Table>(&written).unwrap(), toml::from_str::<toml::Table>(observed).unwrap());
}

#[test]
fn codex_trust_is_scoped_preserves_the_file_and_serializes_two_starts() {
    use super::{ensure_codex_trusted, TrustOutcome::*};
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("config.toml");
    let prefix = tmp.path().join("projects");
    let first = prefix.join("A.b's & %Home% É");
    let second = prefix.join("other");
    for root in [&first, &second] { std::fs::create_dir_all(root).unwrap(); }
    assert_eq!(ensure_codex_trusted(&file, &first, None), Ok(NotDeclared));
    assert_eq!(ensure_codex_trusted(&file, tmp.path(), Some(&prefix)), Ok(Outside));
    assert!(!file.exists());
    let original = "# preserve\r\nmodel = 'mine'\r\n[projects.other]\r\ntrust_level = 'untrusted' # keep";
    std::fs::write(&file, original).unwrap();
    std::thread::scope(|scope| {
        for root in [&first, &second] {
            scope.spawn(|| assert_eq!(ensure_codex_trusted(&file, root, Some(&prefix)), Ok(Recorded)));
        }
    });
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(after.starts_with(original));
    let doc = toml::from_str::<toml::Table>(&after).unwrap();
    assert_eq!(doc["projects"].as_table().unwrap().len(), 3);
    for root in [&first, &second] {
        let key = sot_platform::host::paths::simplify_verbatim(root.canonicalize().unwrap());
        let key = key.to_str().unwrap().to_ascii_lowercase();
        assert_eq!(doc["projects"][key.as_str()]["trust_level"].as_str(), Some("trusted"));
        assert_eq!(ensure_codex_trusted(&file, root, Some(&prefix)), Ok(AlreadyTrusted));
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), after);
    for text in [after.replace("= \"trusted\"", "= \"untrusted\""), "projects = { }".into(), "[bad".into()] {
        std::fs::write(&file, &text).unwrap();
        assert!(ensure_codex_trusted(&file, &first, Some(&prefix)).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }
}
