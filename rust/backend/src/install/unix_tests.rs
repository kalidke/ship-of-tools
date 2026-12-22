use super::*;

#[test]
fn linger_failures_are_steps_and_an_already_lingering_account_needs_none() {
    let dir = tempfile::tempdir().unwrap();
    let loginctl = dir.path().join("loginctl");
    let log = dir.path().join("calls");
    for (body, pending, already) in [
        ("exit 1", true, false),
        ("case \"$1\" in show-user) echo yes ;; *) exit 1 ;; esac", false, true),
        ("case \"$1\" in show-user) echo no ;; enable-linger) exit 0 ;; esac", false, false),
    ] {
        sot_platform::test_exec::write_executable(&loginctl, format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n{body}\n", log.display()));
        let mut found = Found::default();
        enable_linger(loginctl.to_str().unwrap(), "fixture-account", &mut found);
        let (line, code) = verdict::line(&found, "");
        assert_eq!(code, 0, "{line}");
        assert!(found.fail.is_none());
        assert_eq!(found.steps.len(), usize::from(pending), "{found:?}");
        if pending {
            assert!(line.starts_with("ONE STEP LEFT:") && line.contains("loginctl enable-linger 'fixture-account'"), "{line}");
        }
        let enables = std::fs::read_to_string(&log).unwrap().lines().filter(|line| line.starts_with("enable-linger")).count();
        assert_eq!(enables, usize::from(!already), "an already lingering account needs no enable call");
        std::fs::remove_file(&log).unwrap();
    }
    let mut found = Found::default();
    enable_linger(dir.path().join("missing").to_str().unwrap(), "fixture-account", &mut found);
    let (line, code) = verdict::line(&found, "");
    assert!(code == 0 && found.fail.is_none() && line.starts_with("ONE STEP LEFT:"), "{line}");
    assert!(line.contains("loginctl enable-linger 'fixture-account'"), "{line}");
}

#[test]
fn a_state_dropin_is_written_after_the_pin_before_reload_and_restarted_even_on_a_repair() {
    let f = Fixture::new("me");
    let mut written_at = 0;
    let changed = with_units(&f, |u| enable_local_service(u, &template(), "/s.sock", |_| {
        assert!(f.units().join("sotd.service.d/topology.conf").is_file());
        let path = f.units().join("sotd.service.d/state.conf");
        std::fs::write(path, "[Service]\nEnvironment=XDG_STATE_HOME=/local/state\n").unwrap();
        written_at = f.log().len();
        Ok(true)
    })).unwrap();
    assert!(changed);
    assert!(f.log()[written_at..].iter().any(|l| l == "systemctl --user daemon-reload"), "a reload after the drop-in: {:?}", f.log());
    assert!(with_units(&f, |u| restart_service(u, false, changed)), "a written drop-in restarts even a repair run");
    let reload = f.at("systemctl --user daemon-reload").unwrap();
    let restart = f.at("systemctl --user try-restart sotd.service").unwrap();
    assert!(reload < restart, "{:?}", f.log());
    let before = f.log();
    assert!(!with_units(&f, |u| restart_service(u, false, false)));
    assert_eq!(f.log(), before, "an unchanged state and version restart nothing");

    let f = Fixture::new("me");
    sot_platform::test_exec::write_executable(&f.path("prefix/bin/sotd"), "#!/bin/sh\nexit 2\n");
    let mut called = false;
    assert!(with_units(&f, |u| enable_local_service(u, &template(), "/s.sock", |_| { called = true; Ok(true) })).is_err());
    assert!(!called, "a failed pin never reaches the state-folder writer");
}

/// The state folder is judged where the daemon will keep it: the unit's XDG_STATE_HOME after a reload (a person's
/// drop-in on a network home), read by that one name and never from inside a quoted entry, unless this run exports the
/// variable, even empty, since the unit sources ~/.bashrc.
#[test]
fn the_state_folder_decision_reads_the_units_state_home() {
    let f = Fixture::new("me");
    let mut seen = Some("unset".to_string());
    with_units(&f, |u| enable_local_service(u, &template(), "/s.sock", |home| { seen = home; Ok(false) })).unwrap();
    assert_eq!(seen, None, "a unit that sets none gives none");
    let log = f.path("log");
    sot_platform::test_exec::write_executable(
        &f.path("stubs/systemctl"),
        format!("#!/bin/sh\nprintf 'systemctl %s\\n' \"$*\" >> '{}'\ncase \"$*\" in *show*) echo 'TOKEN=x XDG_STATE_HOME=/scratch/me/state' ;; esac\n", log.display()),
    );
    with_units(&f, |u| enable_local_service(u, &template(), "/s.sock", |home| { seen = home; Ok(false) })).unwrap();
    assert_eq!(seen.as_deref(), Some("/scratch/me/state"));
    let show = f.at("systemctl --user show sotd.service -p Environment --value").unwrap();
    assert!(f.at("systemctl --user daemon-reload").unwrap() < show, "read after a reload: {:?}", f.log());
    for (line, want) in [
        ("", None),
        ("A=b", None),
        ("XDG_STATE_HOME=", None),
        ("\"XDG_STATE_HOME=/a b\"", None),
        ("XDG_STATE_HOME=/a XDG_STATE_HOME=/b", Some("/b")),
        ("\"NOTE=use XDG_STATE_HOME=/x please\" A=b", None),
        ("\"NOTE=a \\\" XDG_STATE_HOME=/x\" XDG_STATE_HOME=/y", Some("/y")),
    ] {
        assert_eq!(unit_state_home(line).as_deref(), want, "{line}");
    }
    let shell = sot_platform::host::env::Env::empty().with("HOME", "/h");
    let unit = || Some("/scratch/me/state".to_string());
    assert_eq!(daemon_env(shell.clone(), unit()).get("XDG_STATE_HOME"), Some(std::ffi::OsStr::new("/scratch/me/state")));
    assert_eq!(daemon_env(shell.clone().with("XDG_STATE_HOME", ""), unit()).get("XDG_STATE_HOME"), Some(std::ffi::OsStr::new("")), "an empty export wins");
    assert_eq!(daemon_env(shell.clone().with("XDG_STATE_HOME", "/x"), unit()).get("XDG_STATE_HOME"), Some(std::ffi::OsStr::new("/x")));
    assert_eq!(daemon_env(shell, None).get("XDG_STATE_HOME"), None);
}

#[test]
fn claude_and_publish_checks_add_honest_items_and_keep_their_steps() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = Found::default();
    checks::check_claude(None, dir.path(), &mut f);
    assert!(f.items.is_empty(), "a missing Claude Code is a step, not an ok line: {:?}", f.items);
    assert!(f.steps[0].starts_with("install Claude Code on this computer"));
    let claude = dir.path().join(".local/bin/claude");
    std::fs::create_dir_all(claude.parent().unwrap()).unwrap();
    sot_platform::test_exec::write_executable(&claude, "#!/bin/sh\nexit 0\n");
    let mut f = Found::default();
    checks::check_claude(None, dir.path(), &mut f);
    assert_eq!(f.items, [(Mark::Ok, format!("Claude Code {}", claude.display()))]);

    // The guard's ready clones become ok lines; its other records stay the verdict's, untouched.
    f.checked("publish guard scope: installed base only");
    f.checked("publish guard checked base /fixture/base: ready");
    f.checked("publish guard checked caller /fixture/clone: preserved conflict");
    f.step("resolve the preserved publish hook conflict");
    checks::guard_items(&mut f);
    assert_eq!(f.items[1..], [(Mark::Ok, "publish guard checked base /fixture/base: ready".to_string())]);
    assert_eq!(f.checked.len(), 3);
    assert_eq!(f.steps, ["resolve the preserved publish hook conflict"]);
}

/// A scratch home and prefix whose `sotd`, `systemctl` and `loginctl` stand-ins append their argv to one log, in call
/// order; the checkout is this tree, whose library renders the unit. The pin a `--claim` writes names `claim_host`.
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new(claim_host: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let log = d.join("log");
        std::fs::create_dir_all(d.join("home/.config/systemd/user")).unwrap();
        std::fs::create_dir_all(d.join("prefix/bin")).unwrap();
        std::fs::create_dir_all(d.join("stubs")).unwrap();
        let pin = d.join("home/.config/systemd/user/sotd.service.d");
        sot_platform::test_exec::write_executable(
            &d.join("prefix/bin/sotd"),
            format!(
                "#!/bin/sh\nprintf 'sotd %s\\n' \"$*\" >> '{}'\ncase \"$*\" in *--claim*) mkdir -p '{}'; printf '[Unit]\\nConditionHost=|{claim_host}\\nConditionHost=|{claim_host}.*\\n' > '{}/topology.conf' ;; esac\n",
                log.display(),
                pin.display(),
                pin.display()
            ),
        );
        for name in ["systemctl", "loginctl"] {
            sot_platform::test_exec::write_executable(&d.join("stubs").join(name), format!("#!/bin/sh\nprintf '{name} %s\\n' \"$*\" >> '{}'\n", log.display()));
        }
        Self { dir }
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }
    fn stub(&self, name: &str) -> String {
        self.path("stubs").join(name).to_string_lossy().into_owned()
    }
    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.path("log")).unwrap_or_default().lines().map(String::from).collect()
    }
    fn at(&self, line: &str) -> Option<usize> {
        self.log().iter().position(|l| l == line)
    }
    fn units(&self) -> PathBuf {
        self.path("home/.config/systemd/user")
    }
    fn wiring(&self) -> String {
        let u = self.units();
        let dropin = if u.join("default.target.d/sotd.conf").is_file() { "dropin" } else { "none" };
        let link = if std::fs::symlink_metadata(u.join("default.target.wants/sotd.service")).is_ok_and(|m| m.file_type().is_symlink()) { "link" } else { "none" };
        format!("{dropin} {link}")
    }
}

fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn with_units<T>(f: &Fixture, run: impl FnOnce(&Units) -> T) -> T {
    let (home, prefix, checkout) = (f.path("home"), f.path("prefix"), tree());
    let (systemctl, loginctl) = (f.stub("systemctl"), f.stub("loginctl"));
    run(&Units { home: &home, prefix: &prefix, checkout: &checkout, systemctl: &systemctl, loginctl: &loginctl })
}

fn template() -> PathBuf {
    tree().join("deploy/sotd.service")
}

/// The unit is pinned to its hosts before any reload: the pin (claimed for this host with no hosts.toml) comes before a
/// manager reloads the unit, then it starts; a unit that cannot be pinned is never written, loaded or started, since on
/// a shared home every host would start it. Boot start is the drop-in, never an `enable` (on a shared home an enable
/// links the unit for every host): wired for a unit this run finds new, and over an existing one only where an old link
/// or the drop-in is, so a person's turn-off survives. A retire never disables the shared unit or removes its file:
/// under a declared topology it pins the unit, stops this host's run and reloads; with no hosts.toml, a retire on a
/// host the pin does not name alone keeps the boot drop-in, and on the host the pin names alone removes it; the claimed
/// pin names this host alone, and a claim names the host it moved the daemon from.
#[test]
fn the_unit_is_pinned_before_any_reload() {
    {
        let f = Fixture::new("me");
        with_units(&f, |u| enable_local_service(u, &template(), "/s.sock", |_| Ok(false))).unwrap();
        let d = f.units().display().to_string();
        let pin = f.at(&format!("sotd topology pin --dir {d} --claim")).expect("a claimed pin");
        let reload = f.at("systemctl --user daemon-reload").expect("a reload");
        let start = f.at("systemctl --user start sotd.service").expect("a start");
        assert!(pin < reload && reload < start, "{:?}", f.log());
        assert!(f.units().join("sotd.service").is_file());
        assert_eq!(f.wiring(), "dropin none");
        assert!(!f.log().iter().any(|l| l.contains(" enable") && l.starts_with("systemctl")), "{:?}", f.log());

        let f = Fixture::new("me");
        sot_platform::test_exec::write_executable(&f.path("prefix/bin/sotd"), format!("#!/bin/sh\nprintf 'sotd %s\\n' \"$*\" >> '{}'\necho 'sotd topology: hosts.toml line 2: expected key = value' >&2\nexit 2\n", f.path("log").display()));
        let stop = with_units(&f, |u| enable_local_service(u, &template(), "/s.sock", |_| Ok(false))).unwrap_err();
        assert!(stop.detail.contains("could not pin sotd.service") && stop.detail.contains("hosts.toml line 2"), "{stop:?}");
        assert!(!f.log().iter().any(|l| l.starts_with("systemctl --user daemon-reload") || l.starts_with("systemctl --user start")), "{:?}", f.log());
        assert!(!f.units().join("sotd.service").exists(), "no unpinned unit is written");
    }

    {
        for (state, want) in [("link", "dropin none"), ("dropin", "dropin none"), ("none", "none none")] {
            let f = Fixture::new("me");
            let u = f.units();
            std::fs::write(u.join("sotd.service"), format!("[Service]\nExecStart={}/bin/sotd --x\n", f.path("prefix").display())).unwrap();
            match state {
                "link" => {
                    std::fs::create_dir_all(u.join("default.target.wants")).unwrap();
                    std::os::unix::fs::symlink("../sotd.service", u.join("default.target.wants/sotd.service")).unwrap();
                }
                "dropin" => {
                    std::fs::create_dir_all(u.join("default.target.d")).unwrap();
                    std::fs::write(u.join("default.target.d/sotd.conf"), "[Unit]\nWants=sotd.service\n").unwrap();
                }
                _ => {}
            }
            with_units(&f, |u| enable_local_service(u, &template(), "/s.sock", |_| Ok(false))).unwrap();
            assert_eq!(f.wiring(), want, "{state}");
        }
    }

    {
        let f = Fixture::new("me");
        std::fs::write(f.units().join("sotd.service"), "[Service]\nExecStart=/x/bin/sotd\n").unwrap();
        with_units(&f, |u| retire_local_service(u, true, "me")).unwrap();
        let d = f.units().display().to_string();
        let pin = f.at(&format!("sotd topology pin --dir {d}")).expect("a pin");
        let stop = f.at("systemctl --user stop sotd.service").expect("a stop");
        let reload = f.at("systemctl --user daemon-reload").expect("a reload");
        assert!(pin < stop && stop < reload, "{:?}", f.log());
        assert!(!f.log().iter().any(|l| l.contains("disable")), "{:?}", f.log());
        assert!(f.units().join("sotd.service").is_file());
        let f = Fixture::new("me");
        with_units(&f, |u| retire_local_service(u, true, "me")).unwrap();
        assert!(f.log().is_empty(), "with no unit file nothing runs: {:?}", f.log());
        let f = Fixture::new("me");
        std::fs::write(f.units().join("sotd.service"), "[Service]\nExecStart=/x/bin/sotd\n").unwrap();
        sot_platform::test_exec::write_executable(&f.path("prefix/bin/sotd"), format!("#!/bin/sh\nprintf 'sotd %s\\n' \"$*\" >> '{}'\necho 'sotd topology: hosts.toml line 2: expected key = value' >&2\nexit 2\n", f.path("log").display()));
        let stop = with_units(&f, |u| retire_local_service(u, true, "me")).unwrap_err();
        assert!(stop.detail.contains("hosts.toml line 2"), "{stop:?}");
        assert!(!f.log().iter().any(|l| l.starts_with("systemctl --user daemon-reload")), "a retire whose pin failed reloaded: {:?}", f.log());
    }

    {
        let f = Fixture::new("unithost-a");
        with_units(&f, |u| enable_local_service(u, &template(), "/s.sock", |_| Ok(false))).unwrap();
        assert_eq!(f.wiring(), "dropin none");
        with_units(&f, |u| retire_local_service(u, false, "unithost-b")).unwrap();
        assert!(!f.log().iter().any(|l| l.contains("disable")), "{:?}", f.log());
        assert_eq!(f.wiring(), "dropin none", "host B's retire keeps host A's boot start");
        with_units(&f, |u| retire_local_service(u, false, "unithost-a")).unwrap();
        assert_eq!(f.wiring(), "none none", "host A's own retire removes the drop-in its pin serves alone");
        let g = Fixture::new("unithost-b");
        let pin = g.units().join("sotd.service.d");
        std::fs::create_dir_all(&pin).unwrap();
        std::fs::write(pin.join("topology.conf"), "[Unit]\nConditionHost=|unithost-a\nConditionHost=|unithost-a.*\n").unwrap();
        assert_eq!(role::pin_hosts(&g.units()), ["unithost-a"]);
        with_units(&g, |u| enable_local_service(u, &template(), "/s.sock", |_| Ok(false))).unwrap();
        assert_eq!(role::pin_hosts(&g.units()), ["unithost-b"], "the claim moved the daemon to host B");
    }

    {
        use sot_topology::relay_units::{host_pin, install_pin};
        let dir = tempfile::tempdir().unwrap();
        let (rel, text) = install_pin("me");
        let pin = dir.path().join(rel);
        std::fs::create_dir_all(pin.parent().unwrap()).unwrap();
        std::fs::write(&pin, text).unwrap();
        assert!(role::pin_names_only(dir.path(), "me") && !role::pin_names_only(dir.path(), "other") && !role::pin_names_only(dir.path(), ""));
        assert_eq!(role::pin_hosts(dir.path()), ["me"]);
        std::fs::write(&pin, host_pin(&["me", "you"])).unwrap();
        assert!(!role::pin_names_only(dir.path(), "me"));
        assert_eq!(role::pin_hosts(dir.path()), ["me", "you"]);
    }
}

/// Nothing is written before every gate: the front gate refuses a prefix or home a unit, launcher or shell line would
/// read as syntax, naming the character; the direction gate's advice to a build of the line fetches nothing into the
/// install's base clone, and says it could not tell.
#[test]
fn nothing_is_written_before_every_gate() {
    assert_eq!(path_refused("prefix", "/home/me/.local/share/sot"), None);
    for (path, ch) in [("/a b", "space"), ("/a%b", "%"), ("/a'b", "'"), ("/a\nb", "newline"), ("/a$b", "$"), ("/a;b", ";")] {
        let line = path_refused("prefix", path).unwrap();
        assert!(line.contains(&format!(" holds {ch}, ")), "{path}: {line}");
    }

    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let ran = sot_platform::test_wait::run_within(
            std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]).args(args),
            std::time::Duration::from_secs(30),
        );
        assert_eq!(ran.status.code(), Some(0), "git {args:?}: {ran}");
        ran.stdout.trim().to_string()
    };
    let origin = dir.path().join("origin");
    let o = origin.to_string_lossy().into_owned();
    git(&["init", "-q", &o]);
    git(&["-C", &o, "config", "uploadpack.allowFilter", "true"]);
    std::fs::write(origin.join("f"), "built\n").unwrap();
    git(&["-C", &o, "add", "f"]);
    git(&["-C", &o, "commit", "-q", "-m", "built"]);
    let built = git(&["-C", &o, "rev-parse", "HEAD"]);
    let prefix = dir.path().join("prefix");
    let base = prefix.join("repo/base");
    // An install's base clone is blobless: a commit it lacks is one its promisor remote could be asked for.
    git(&["clone", "-q", "--filter=blob:none", "--no-checkout", &format!("file://{o}"), &base.to_string_lossy()]);
    std::fs::write(origin.join("f"), "released\n").unwrap();
    git(&["-C", &o, "commit", "-q", "-am", "released"]);
    let release = git(&["-C", &o, "rev-parse", "HEAD"]);
    let objects = |p: &std::path::Path| git(&["-C", &p.to_string_lossy(), "count-objects", "-v"]);
    let before = objects(&base);
    let way = super::super::build_direction(&prefix, &format!("0.6.7-dev+{}", &built[..9]), &release);
    assert!(way.starts_with("unknown: "), "{way}");
    assert_eq!(objects(&base), before, "the advice fetched into the install's base clone");
    git(&["-C", &base.to_string_lossy(), "fetch", "-q", "origin"]);
    assert_eq!(super::super::build_direction(&prefix, &format!("0.6.7-dev+{}", &built[..9]), &release), "forward");
}

/// Folder trust is the agents' command's: what it did is said, and a failure (an older sotd, none at all, an outcome it
/// does not know) is never described as a declaration.
#[test]
fn folder_trust_is_said_as_the_command_reports_it() {
    let dir = tempfile::tempdir().unwrap();
    let said = |body: &str| {
        let sotd = dir.path().join(format!("sotd-{}", body.len()));
        sot_platform::test_exec::write_executable(&sotd, format!("#!/bin/sh\n{body}\n"));
        trust_report(&sotd, dir.path())
    };
    assert_eq!(said("echo Declared"), ["folder trust declared"]);
    assert_eq!(said("echo Kept"), ["folder trust kept"]);
    assert_eq!(said("echo Maybe"), ["WARN: folder trust not declared - unexpected command outcome"]);
    assert_eq!(said("echo 'unknown subcommand trust' >&2; exit 64"), ["WARN: folder trust not declared (exit 64)", "unknown subcommand trust"]);
    assert_eq!(trust_report(&dir.path().join("missing"), dir.path())[0], "WARN: folder trust not declared (exit none)");
}

/// Cleanup may remove only a named, available version worktree. An unavailable registration can belong to another
/// computer sharing this repository, and a locked/dirty checkout must remain intact when Git refuses its removal.
#[test]
fn version_cleanup_keeps_unavailable_registrations_and_refused_worktrees() {
    // The actual cleanup runs in a child test with a scratch HOME; no process-wide environment is changed.
    if let Some(root) = std::env::var_os("SOT_TEST_VERSION_CLEANUP_ROOT") {
        let root = PathBuf::from(root);
        prune_versions(&root.join("repo"), &root.join("base"), "current", Some("previous"));
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let base = root.join("base");
    let repo = root.join("repo");
    let versions = repo.join("versions");
    std::fs::create_dir_all(&versions).unwrap();
    let git = |args: &[&str]| {
        let mut command = std::process::Command::new("git");
        for (key, _) in std::env::vars_os().filter(|(k, _)| k.to_string_lossy().starts_with("GIT_")) {
            command.env_remove(key);
        }
        let ran = sot_platform::test_wait::run_within(
            command.env("HOME", &root)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false"])
                .args(args),
            std::time::Duration::from_secs(30),
        );
        assert_eq!(ran.status.code(), Some(0), "git {args:?}: {ran}");
        ran.stdout
    };
    let b = base.to_string_lossy().into_owned();
    git(&["init", "-q", &b]);
    git(&["-C", &b, "config", "gc.worktreePruneExpire", "now"]);
    std::fs::write(base.join("data"), "clean\n").unwrap();
    git(&["-C", &b, "add", "data"]);
    git(&["-C", &b, "commit", "-qm", "fixture"]);
    for name in ["old", "locked", "dirty"] {
        git(&["-C", &b, "worktree", "add", "--detach", &versions.join(name).to_string_lossy(), "HEAD"]);
    }
    let unavailable = root.join("unavailable");
    git(&["-C", &b, "worktree", "add", "--detach", &unavailable.to_string_lossy(), "HEAD"]);
    std::fs::remove_dir_all(&unavailable).unwrap();
    git(&["-C", &b, "worktree", "lock", &versions.join("locked").to_string_lossy()]);
    std::fs::write(versions.join("dirty/data"), "local change\n").unwrap();
    let mut cleanup = std::process::Command::new(std::env::current_exe().unwrap());
    for (key, _) in std::env::vars_os().filter(|(k, _)| k.to_string_lossy().starts_with("GIT_")) {
        cleanup.env_remove(key);
    }
    let ran = sot_platform::test_wait::run_within(
        cleanup.args(["--exact", "install::unix::tests::version_cleanup_keeps_unavailable_registrations_and_refused_worktrees", "--nocapture"])
            .env("SOT_TEST_VERSION_CLEANUP_ROOT", &root)
            .env("HOME", &root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1"),
        std::time::Duration::from_secs(30),
    );
    assert_eq!(ran.status.code(), Some(0), "{ran}");
    assert!(ran.stdout.contains("1 passed"), "cleanup body did not execute: {ran}");
    assert!(!versions.join("old").exists(), "an available clean version is removed");
    assert!(versions.join("locked/data").is_file(), "a refused worktree is kept intact");
    assert_eq!(std::fs::read_to_string(versions.join("dirty/data")).unwrap(), "local change\n");
    let registrations = git(&["-C", &b, "worktree", "list", "--porcelain"]);
    assert!(registrations.contains(&format!("worktree {}\n", unavailable.display())), "{registrations}");
}

/// A listing that gave no answer stops decide before any write (decide writes nothing; its stop is FAIL, exit 1,
/// naming why), and in the final check it is FAIL with its reason, never "none runs".
#[test]
fn a_listing_with_no_answer_stops_decide_and_fails_the_check() {
    let why = "`ps` gave no answer: ps did not finish within 60000 ms";
    let stop = listed_before(Err(why.into())).unwrap_err();
    let (line, code) = verdict::stop_line(&stop, "");
    assert!(code == 1 && line.contains(why) && line.contains("nothing was changed"), "exit {code}: {line}");
    let mut found = Found::default();
    assert!(procs::checked(Err(why.into()), &mut found, "daemon", "what runs under the install").is_none());
    let (line, code) = verdict::line(&found, "");
    assert!(code == 1 && line.starts_with("FAIL: daemon: could not list this account's processes") && line.contains(why), "exit {code}: {line}");
}

/// A pair with no hosts.toml: PASS when the server's daemon answers this computer; else one step that names the server,
/// why it did not answer and what to do, never a FAIL, since the window's computer may be the first one installed.
#[test]
fn a_pair_is_judged_by_its_servers_answer() {
    let judged = |answer| {
        let mut found = Found { pass: "the install".into(), ..Found::default() };
        checks::judge_pair("srv", answer, &mut found);
        (verdict::line(&found, ""), found)
    };
    let ((line, code), found) = judged(Ok(Ok(serde_json::json!({"daemon": {"app_version": "1.2.3", "protocol": 4}}))));
    assert!(code == 0 && line == "PASS: the install" && found.items[0].1.contains("'srv'") && found.items[0].1.contains("1.2.3"), "{line} {found:?}");
    let ((line, code), _) = judged(Ok(Err("ssh:srv: hello reply: closed: sh: sotd: not found".into())));
    assert!(code == 0 && line.starts_with("ONE STEP LEFT: on 'srv', install Ship of Tools with --be-only") && line.contains("sotd: not found"), "{line}");
    let ((line, code), _) = judged(Ok(Ok(serde_json::json!({"error": "unknown op"}))));
    assert!(code == 0 && line.starts_with("ONE STEP LEFT: on 'srv'"), "an answer that is none: {line}");
    let ((line, code), _) = judged(Err("`me@srv` is not a plain host name".into()));
    assert!(code == 0 && line.starts_with("ONE STEP LEFT: run this installer again with --backend") && line.contains("me@srv"), "{line}");
}

/// The app's identifier has one owner, the library's `sot_bundle_id`: the plist the installer writes carries what the
/// library answers, and the answer is a reverse-domain name, never empty.
#[test]
fn the_apps_bundle_identifier_is_the_librarys() {
    let id = lib(&tree(), "sot_bundle_id", &[]);
    assert!(id.ok(), "{}", id.err);
    let id = id.first_line();
    assert!(id.contains('.') && !id.contains(char::is_whitespace), "{id}");
    assert!(bundle_plist(&id).contains(&format!("<key>CFBundleIdentifier</key><string>{id}</string>")));
}

/// A bundle in a temporary folder made from `app_bundle`'s own texts (its Info.plist and its program), whose program
/// starts a stand-in `sot-launch`: that sets the account's folder to the test's own and runs the rendered wrapper over
/// a stand-in window and a stand-in `sotd` that names a state folder of the test's own and a socket it listens on.
/// Returns the state folder and the bundle; the listener must be kept alive by the caller.
#[cfg(target_os = "macos")]
fn icon_bundle(root: &Path) -> (PathBuf, PathBuf, std::os::unix::net::UnixListener) {
    let (home, prefix, state, sock) = (root.join("h"), root.join("p"), root.join("st"), root.join("s"));
    let library = prefix.join("repo/current/scripts/lib");
    for d in [home.join(".sot-comm/bin"), prefix.join("bin"), prefix.join("updates"), library.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    sot_platform::test_exec::write_executable(&library.join("sot-daemon.sh"), std::fs::read(tree().join("scripts/lib/sot-daemon.sh")).unwrap());
    sot_platform::test_exec::write_executable(
        &prefix.join("bin/sotd"),
        format!("#!/bin/sh\ncase \"$1\" in log-path) echo '{}' ;; session-socket-path) echo '{}' ;; esac\nexit 0\n", state.join("sotd.log").display(), sock.display()),
    );
    sot_platform::test_exec::write_executable(&prefix.join("bin/sot"), "#!/bin/sh\necho \"window out\"\necho \"window err\" >&2\nexit 0\n");
    let inner = root.join("inner");
    let rendered = sot_platform::test_wait::run_within(
        Command::new("bash")
            .args(["-c", ". \"$1\" && render_sot_launch \"$2\" testtarget \"$3\""])
            .arg("sot")
            .arg(library.join("sot-daemon.sh"))
            .arg(&prefix)
            .arg(&inner)
            .env("HOME", &home),
        std::time::Duration::from_secs(30),
    );
    rendered.ok();
    // The stand-in wrapper path: the account's folder and its comm home (which exists, so the comm refresh does nothing and
    // says nothing) are the test's own, whatever this process's environment holds, then the rendered wrapper takes this process over.
    let outer = root.join("sot-launch");
    sot_platform::test_exec::write_executable(&outer, format!("#!/bin/sh\nHOME='{0}'\nSOT_COMM_HOME='{0}/.sot-comm'\nexport HOME SOT_COMM_HOME\nexec '{1}'\n", home.display(), inner.display()));
    let contents = root.join("Ship of Tools.app/Contents");
    std::fs::create_dir_all(contents.join("MacOS")).unwrap();
    let id = lib(&tree(), "sot_bundle_id", &[]).first_line();
    std::fs::write(contents.join("Info.plist"), bundle_plist(&id)).unwrap();
    sot_platform::test_exec::write_executable(&contents.join("MacOS/sot-launch"), icon_program(outer.to_str().unwrap()));
    (state, root.join("Ship of Tools.app"), listener)
}

#[cfg(target_os = "macos")]
fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

/// The icon, as macOS runs it, and the trigger itself (no forcing): `open -n` on a bundle that holds `app_bundle`'s own
/// program and Info.plist starts the real rendered wrapper from LaunchServices, which gives it the app's identifier
/// in `__CFBundleIdentifier` and launchd as its parent (`exec` keeps both through the stand-in `sot-launch`), and the
/// window's output ends in the log file beside the daemon's log. The same wrapper started directly by this test has
/// no identifier and this process as its parent: it writes no log file and its lines arrive on this test's pipes, and a
/// start detached from a shell that ends, which has the identifier and parent launchd but a file for its output, is left
/// alone. `open -n` is given the bundle's path, so an app registered under the same identifier elsewhere is not the one
/// started.
/// Runs only on macOS (the hosted macOS 26 and 27 jobs); a later macOS that stopped setting the variable would fail here.
#[cfg(target_os = "macos")]
#[test]
fn an_icon_started_by_macos_leaves_the_windows_output_in_the_log_file() {
    // A short path: a socket's name is held to 104 bytes on macOS.
    let dir = tempfile::Builder::new().prefix("sw").tempdir_in("/tmp").unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (state, app, _listener) = icon_bundle(&root);
    let direct = sot_platform::test_wait::run_within(
        Command::new(root.join("sot-launch")).env_remove("__CFBundleIdentifier"),
        std::time::Duration::from_secs(60),
    )
    .ok();
    assert_eq!((direct.stdout.as_str(), direct.stderr.as_str()), ("window out\n", "window err\n"), "a direct start leaves its streams alone");
    assert!(!state.join("frontend.log").exists(), "and writes no log file");
    // A start detached from inside the app: the variable, and parent launchd once its shell has ended, but a file for its
    // output, which is the caller's: the caller's file has the lines and there is no log file.
    let caller = root.join("caller");
    sot_platform::test_wait::run_within(
        Command::new("/bin/sh")
            .arg("-c")
            .arg("( \"$0\" > \"$1\" 2>&1 & ); n=0; while [ \"$n\" -lt 300 ] && ! grep -q '^window err' \"$1\" 2>/dev/null; do sleep 0.1; n=$((n + 1)); done")
            .arg(root.join("sot-launch"))
            .arg(&caller)
            .env("__CFBundleIdentifier", lib(&tree(), "sot_bundle_id", &[]).first_line()),
        std::time::Duration::from_secs(60),
    )
    .ok();
    assert_eq!(read(&caller), "window out\nwindow err\n", "a detached start keeps its output in the caller's file");
    assert!(!state.join("frontend.log").exists(), "and leaves no log file");
    // `-n`: a new instance of this bundle, whatever else is registered under its identifier.
    // Not `open -W`: the app ends at once, and `-W` fails when it registers its wait on a process that has already ended.
    // The log file's last line is the event waited on.
    sot_platform::test_wait::run_within(Command::new("open").arg("-n").arg(&app), std::time::Duration::from_secs(90)).ok();
    let log = state.join("frontend.log");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(90);
    while !read(&log).contains("window err\n") && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(read(&log), "window out\nwindow err\n", "an icon start leaves its log beside the daemon's");
}

/// The web view helper is in a Linux pack only: a pack that has it puts it beside `sot` (and keeps the one it replaces as
/// `.prev`), and a pack without it installs the rest and leaves no helper.
#[test]
fn a_pack_with_sot_webview_installs_it_beside_sot_and_one_without_still_installs() {
    let dir = tempfile::tempdir().unwrap();
    let write = |folder: &Path, names: &[&str], body: &str| {
        std::fs::create_dir_all(folder).unwrap();
        for n in names {
            std::fs::write(folder.join(n), format!("{n} {body}")).unwrap();
        }
    };
    let pack = |name: &str, names: &[&str], body: &str| {
        let bin = dir.path().join(name);
        write(&bin, names, body);
        Pack { dir: dir.path().to_path_buf(), version: "9.9.9".into(), commit: "c".repeat(40), bin, libc: None }
    };
    let bin = dir.path().join("prefix-bin");
    std::fs::create_dir_all(&bin).unwrap();

    place_binaries(&pack("without", &["sot", "sotd", "sot-capsule"], "one"), &bin, false).unwrap();
    assert!(!bin.join("sot-webview").exists(), "a helper from nowhere");
    assert_eq!(std::fs::read_to_string(bin.join("sot")).unwrap(), "sot one");

    place_binaries(&pack("with", &["sot", "sotd", "sot-capsule", "sot-webview"], "two"), &bin, false).unwrap();
    assert_eq!(std::fs::read_to_string(bin.join("sot-webview")).unwrap(), "sot-webview two");
    assert!(!bin.join("sot-webview.prev").exists(), "nothing before it to roll back to");

    place_binaries(&pack("again", &["sot", "sotd", "sot-capsule", "sot-webview"], "three"), &bin, false).unwrap();
    assert_eq!(std::fs::read_to_string(bin.join("sot-webview.prev")).unwrap(), "sot-webview two");
    assert_eq!(std::fs::read_to_string(bin.join("sot-webview")).unwrap(), "sot-webview three");
}
