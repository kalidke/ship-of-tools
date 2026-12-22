use super::*;

#[test]
fn dry_run_is_default_yes_flips_it() {
    let dry = |args: &[&str]| !args.iter().any(|a| *a == "--yes");
    assert!(dry(&[]));
    assert!(dry(&["--dry-run"]));
    assert!(!dry(&["--yes"]));
}

fn w(words: &[&str]) -> Vec<String> {
    words.iter().map(|s| s.to_string()).collect()
}

#[test]
fn parse_edit_covers_every_shape() {
    assert_eq!(
        parse_edit(&w(&["add", "gamma", "--daemon"])).unwrap(),
        topology::TopologyEdit::AddHost { name: "gamma".into(), daemon: true, frontend: false }
    );
    assert_eq!(parse_edit(&w(&["remove", "gamma"])).unwrap(), topology::TopologyEdit::RemoveHost { name: "gamma".into() });
    assert_eq!(
        parse_edit(&w(&["flag", "gamma", "daemon", "true"])).unwrap(),
        topology::TopologyEdit::SetFlag { name: "gamma".into(), key: "daemon".into(), value: true }
    );
    assert_eq!(
        parse_edit(&w(&["monitor-add", "gpu", "box"])).unwrap(),
        topology::TopologyEdit::MonitorAdd { label: "gpu".into(), target: "box".into() }
    );
    assert_eq!(parse_edit(&w(&["monitor-remove", "gpu"])).unwrap(), topology::TopologyEdit::MonitorRemove { label: "gpu".into() });
    assert!(parse_edit(&w(&["flag", "gamma", "daemon", "maybe"])).is_err());
    assert!(parse_edit(&w(&[])).is_err());
}

#[test]
fn hub_endpoint_is_local_on_the_hub_else_an_ssh_child_into_it() {
    let t = topology::parse("hub = \"alpha\"\n[host.alpha]\ndaemon = true\n").unwrap();
    assert_eq!(hub_endpoint(&t, "alpha"), topology::endpoint::local_endpoint());
    assert_eq!(hub_endpoint(&t, "beta"), "ssh:alpha");
}

#[test]
fn sync_refuses_a_fetched_file_that_does_not_list_self() {
    let fetched = topology::parse("hub = \"hub\"\n[host.hub]\ndaemon = true\n").unwrap();
    let e = refuse_if_not_listed(&fetched, "srv", "frontend-box").unwrap_err();
    assert!(e.contains("`srv` does not list this box") && e.contains("sotd topology set add frontend-box --frontend"), "{e}");
    assert!(refuse_if_not_listed(&fetched, "srv", "hub").is_ok());
}

#[test]
fn self_is_hub_predicate() {
    assert!(self_is_hub("hub-box", "hub-box"));
    assert!(!self_is_hub("frontend-box", "hub-box"));
}

#[test]
fn self_is_hub_is_exact_byte_equality() {
    assert!(!self_is_hub("Hub-Box", "hub-box"));
    assert!(!self_is_hub("hub-box ", "hub-box"));
    assert!(self_is_hub("", ""));
}

#[test]
fn resolve_hub_prefers_the_local_copy_over_a_disagreeing_flag() {
    let t = topology::parse("hub = \"hub-a\"\n[host.hub-a]\ndaemon = true\n").unwrap();
    let dest = std::path::Path::new("/nowhere/hosts.toml");
    assert_eq!(resolve_hub(Some(&t), None, dest).unwrap(), "hub-a", "no flag: the copy's hub");
    assert_eq!(resolve_hub(Some(&t), Some("hub-a"), dest).unwrap(), "hub-a", "agreeing flag: no complaint, same answer");
    assert_eq!(resolve_hub(Some(&t), Some("hub-b"), dest).unwrap(), "hub-a", "disagreeing flag: the copy still wins");
}

#[test]
fn resolve_hub_falls_back_to_the_flag_only_with_no_local_copy() {
    let dest = std::path::Path::new("/nowhere/hosts.toml");
    assert_eq!(resolve_hub(None, Some("hub-a"), dest).unwrap(), "hub-a");
    let e = resolve_hub(None, None, dest).unwrap_err();
    assert!(e.contains("/nowhere/hosts.toml") && e.contains("pass --hub <alias>"), "{e}");
}

#[test]
fn sync_refuses_a_hub_that_is_not_a_plain_host_name() {
    // `--hub` becomes an argument of ssh, which reads a leading `-` as an option.
    let dest = std::path::Path::new("/nowhere/hosts.toml");
    let e = resolve_hub(None, Some("-oProxyCommand=touch-x"), dest).unwrap_err();
    assert!(e.contains("not a plain host name"), "{e}");
    assert_eq!(resolve_hub(None, Some("hub-box.example"), dest).unwrap(), "hub-box.example");
}

/// On a shared home the hub's daemon writes the same file `sync` replaces. A copy that changed while `sync` fetched is a
/// newer version than the one fetched, and it survives.
#[test]
fn sync_replaces_only_the_version_it_read() {
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("hosts.toml");
    let read = "hub = \"a\"\n[host.a]\ndaemon = true\n";
    let newer = "hub = \"a\"\n[host.a]\ndaemon = true\n[host.b]\n";
    let fetched = "hub = \"a\"\n[host.a]\ndaemon = true\n[host.c]\n";
    std::fs::write(&dest, read).unwrap();
    std::fs::write(&dest, newer).unwrap();
    let e = publish_synced(&dest, Some(read), fetched).unwrap_err();
    assert!(e.contains("changed while"), "{e}");
    assert_eq!(std::fs::read_to_string(&dest).unwrap(), newer, "the newer edit survives");
    // A file that appeared after a read of no file is just as new.
    let e = publish_synced(&dest, None, fetched).unwrap_err();
    assert!(e.contains("changed while"), "{e}");
    // The version that was read is replaced.
    publish_synced(&dest, Some(newer), fetched).unwrap();
    assert_eq!(std::fs::read_to_string(&dest).unwrap(), fetched);
}

#[cfg(unix)]
fn stand_in_ssh(dir: &std::path::Path, body: &str) -> std::process::Command {
    let stub = dir.join("ssh");
    sot_platform::test_exec::write_executable(&stub, format!("#!/bin/sh\n{body}\n"));
    std::process::Command::new(stub)
}

/// An ssh that never answers ends at the bound, and the failure names what the person can check and the command that
/// shows it, not only that a bound passed.
#[cfg(unix)]
#[test]
fn a_sync_ssh_that_waits_forever_says_what_to_check() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut ssh = stand_in_ssh(dir.path(), "exec sleep 60");
    let started = std::time::Instant::now();
    let e = fetch_hosts(&mut ssh, "hub-box", std::time::Duration::from_secs(1)).unwrap_err();
    assert!(started.elapsed() < std::time::Duration::from_secs(20), "{:?}", started.elapsed());
    assert!(e.contains("did not finish within 1s"), "{e}");
    assert!(e.contains("without being asked") && e.contains("password") && e.contains("host key"), "{e}");
    assert!(e.contains("ssh -o BatchMode=yes hub-box true"), "{e}");
}

/// An ssh that refuses at once (no usable key) fails with ssh's own words, and one that says nothing names the check.
#[cfg(unix)]
#[test]
fn a_sync_ssh_that_refuses_at_once_carries_its_own_reason() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut ssh = stand_in_ssh(dir.path(), "echo 'hub-box: Permission denied (publickey).' >&2\nexit 255");
    let e = fetch_hosts(&mut ssh, "hub-box", std::time::Duration::from_secs(20)).unwrap_err();
    assert_eq!(e, "ssh hub-box: hub-box: Permission denied (publickey).");
    // The far side can write there too: what a terminal would act on is shown as text, in one line of a bounded length.
    let mut ssh = stand_in_ssh(dir.path(), "printf 'a\\033[2J banner\\nof two lines %06000d\\nPermission denied' 0 >&2\nexit 255");
    let e = fetch_hosts(&mut ssh, "hub-box", std::time::Duration::from_secs(20)).unwrap_err();
    assert!(e.ends_with("Permission denied") && !e.contains(['\u{1b}', '\n']) && e.len() < 600, "{e}");
    assert_eq!(shown("it's \"a\" \u{1b}[2J \u{202e}b\tc"), "it's \"a\" \\u{1b}[2J \\u{202e}b c");
    let mut ssh = stand_in_ssh(dir.path(), "exit 255");
    let e = fetch_hosts(&mut ssh, "hub-box", std::time::Duration::from_secs(20)).unwrap_err();
    assert!(e.contains("said nothing") && e.contains("ssh -o BatchMode=yes hub-box true"), "{e}");
    let mut ssh = stand_in_ssh(dir.path(), "echo 'a = 1'");
    assert_eq!(fetch_hosts(&mut ssh, "hub-box", std::time::Duration::from_secs(20)).unwrap().unwrap(), b"a = 1\n");
    // The remote command's own status for a hub that holds no file, whatever words the far side has for it.
    let mut ssh = stand_in_ssh(dir.path(), &format!("exit {NO_FILE_STATUS}"));
    assert!(fetch_hosts(&mut ssh, "hub-box", std::time::Duration::from_secs(20)).unwrap().is_none());
}
