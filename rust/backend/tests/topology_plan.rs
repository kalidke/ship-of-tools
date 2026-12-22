#![cfg(unix)]
//! Which computers a computer dials, asked of the real program: `sotd topology plan` and `sotd status` with and without
//! a `hosts.toml`, and the real launcher over them. A pair is two computers installed by the manual's two commands
//! (docs/src/start/remote.md): neither holds a `hosts.toml`, and the window's computer knows its server's ssh alias alone.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

#[path = "support/sotd.rs"]
mod sotd;

const BOUND: Duration = Duration::from_secs(60);
const PAIR: &str = "self mylaptop\nhub myserver\nrelay-endpoint ssh:myserver\ndial myserver ssh:myserver\n";

/// A window's computer in a scratch home. Its `ssh` knows `myserver` alone, which holds no `hosts.toml` and refuses
/// every other command.
struct Laptop {
    dir: tempfile::TempDir,
}

impl Laptop {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for d in ["bin", "run", "config/sot"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        sot_platform::test_exec::write_executable(
            &dir.path().join("bin/ssh"),
            "#!/bin/sh\ncase \"$*\" in\n    *' myserver cat ~/.config/sot/hosts.toml') echo 'cat: hosts.toml: No such file or directory' >&2; exit 1 ;;\nesac\necho 'ssh: connect to host myserver port 22: Connection refused' >&2\nexit 255\n",
        );
        Self { dir }
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }
    fn hosts(&self, text: &str) {
        std::fs::write(self.path("config/sot/hosts.toml"), text).unwrap();
    }
    /// `cmd` in this computer's environment and nothing of the runner's.
    fn env<'a>(&self, cmd: &'a mut Command) -> &'a mut Command {
        cmd.env_clear()
            .env("HOME", self.dir.path())
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("XDG_RUNTIME_DIR", self.path("run"))
            // This computer runs no daemon, and no client here may find the runner's own.
            .env("SOT_SOCKET", self.path("run/none.sock"))
            .env("SOT_SELF_HOST", "mylaptop")
            .env("PATH", format!("{}:/usr/bin:/bin", self.path("bin").display()))
            .stdin(Stdio::null())
    }
    /// `sotd <args>`: whether it succeeded, its output, its error.
    fn sotd(&self, args: &[&str]) -> (bool, String, String) {
        let mut cmd = sotd::sotd_command();
        let ran = sot_platform::test_wait::run_within(self.env(&mut cmd).args(args), BOUND);
        (ran.status.success(), ran.stdout, ran.stderr)
    }
}

/// The reproduction of BACKEND-PAIR-NEEDS-HUB-HOSTS-TOML: the installed window's computer of a new pair, started. The
/// launcher is the checkout's, over the built `sotd`, as the wrapper of `--backend myserver` runs it.
#[test]
fn a_new_pairs_launcher_opens_the_window_on_its_server() {
    let laptop = Laptop::new();
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
    for (dir, files) in [("", &["launch-sot.sh"][..]), ("lib", &["sot-hosts.sh", "sot-daemon.sh"][..])] {
        std::fs::create_dir_all(laptop.path("repo/scripts").join(dir)).unwrap();
        for f in files {
            let text = std::fs::read(scripts.join(dir).join(f)).unwrap();
            sot_platform::test_exec::write_executable(&laptop.path("repo/scripts").join(dir).join(f), text);
        }
    }
    std::fs::create_dir_all(laptop.path("prefix/bin")).unwrap();
    std::os::unix::fs::symlink(sotd::sotd_program(), laptop.path("prefix/bin/sotd")).unwrap();
    sot_platform::test_exec::write_executable(&laptop.path("prefix/bin/sot"), "#!/bin/sh\necho \"window: $*\"\n");
    let mut cmd = Command::new("bash");
    laptop
        .env(&mut cmd)
        .arg(laptop.path("repo/scripts/launch-sot.sh"))
        .env("SOT_HOST", "myserver")
        .env("SOT_PREFIX", laptop.path("prefix"))
        .env("SOT_FRONTEND_BIN", laptop.path("prefix/bin/sot"))
        .env("SOT_NO_UPDATE", "1");
    let ran = sot_platform::test_wait::run_within(&mut cmd, BOUND);
    assert_eq!(ran.stdout.trim_end(), "window: --dial myserver=ssh:myserver", "{ran}");
}

#[test]
fn plan_hub_answers_only_where_there_is_no_file() {
    let laptop = Laptop::new();
    let plan = ["topology", "plan", "--hub", "myserver"];
    let (ok, out, err) = laptop.sotd(&plan);
    assert!(ok && out == PAIR, "no file: {out}{err}");
    // With no name to go by there is no pair, and the words name both ways on.
    let (ok, out, err) = laptop.sotd(&["topology", "plan"]);
    assert!(!ok && out.is_empty() && err.contains("no hosts.toml at") && err.contains("--hub"), "{out}{err}");
    // A name ssh or the window cannot take, or this computer's own, is no server.
    for bad in ["me@myserver", "MyServer", "-oProxyCommand=x", "mylaptop"] {
        let (ok, out, err) = laptop.sotd(&["topology", "plan", "--hub", bad]);
        assert!(!ok && out.is_empty() && err.contains(bad), "{bad}: {out}{err}");
    }

    laptop.hosts("hub = \"group\"\n[host.group]\ndaemon = true\n[host.mylaptop]\nfrontend = true\n");
    let (ok, out, err) = laptop.sotd(&plan);
    assert!(ok && out.contains("dial group ssh:group\n") && !out.contains("myserver"), "a file that lists this computer: {out}{err}");
    laptop.hosts("hub = \"group\"\n[host.group]\ndaemon = true\n");
    let (ok, out, err) = laptop.sotd(&plan);
    assert!(!ok && out.is_empty() && err.contains("`mylaptop` is not a listed host"), "a file that leaves it out: {out}{err}");
    laptop.hosts("hub = group\n");
    let (ok, out, err) = laptop.sotd(&plan);
    assert!(!ok && out.is_empty() && err.contains("hosts.toml: line 1"), "a file that does not parse: {out}{err}");
}

#[test]
fn status_hub_asks_the_computers_the_plan_dials() {
    let laptop = Laptop::new();
    let (ok, out, err) = laptop.sotd(&["status", "--hub", "myserver"]);
    let row = out.lines().find(|l| l.starts_with("myserver ")).unwrap_or_default();
    assert!(ok && row.contains("unreachable") && row.contains("Connection refused"), "{out}{err}");
    let (ok, _, err) = laptop.sotd(&["status"]);
    assert!(!ok && err.contains("no hosts.toml at") && err.contains("--hub"), "{err}");
}
