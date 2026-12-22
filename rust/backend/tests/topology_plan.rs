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

/// A window's computer in a scratch home, and its server in another, with no `sotd` on it. Its `ssh` knows the server by
/// the names in the file `known`, at first `myserver` alone, adds each login's name to the file `logins`, and runs the remote command in the server's home.
struct Laptop {
    dir: tempfile::TempDir,
}

impl Laptop {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for d in ["bin", "run", "config/sot", "server/.config/sot"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        sot_platform::test_exec::write_executable(
            &dir.path().join("bin/ssh"),
            format!(
                "#!/bin/sh\nwhile :; do case \"$1\" in -o) shift 2 ;; -*) shift ;; *) break ;; esac; done\nhost=$1; shift\necho \"$host\" >> '{0}/logins'\ngrep -qx \"$host\" '{0}/known' || {{ echo \"ssh: Could not resolve hostname $host\" >&2; exit 255; }}\ncd '{0}/server' && HOME=$PWD exec sh -c \"$*\"\n",
                dir.path().display()
            ),
        );
        std::fs::write(dir.path().join("known"), "myserver\n").unwrap();
        Self { dir }
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }
    fn hosts(&self, text: &str) {
        std::fs::write(self.path("config/sot/hosts.toml"), text).unwrap();
    }
    fn has_hosts(&self) -> bool {
        self.path("config/sot/hosts.toml").exists()
    }
    /// The server's own file.
    fn server_hosts(&self, text: &str) {
        std::fs::write(self.path("server/.config/sot/hosts.toml"), text).unwrap();
    }
    /// The names ssh was given since [`Self::forget_logins`], a line each.
    fn logins(&self) -> String {
        std::fs::read_to_string(self.path("logins")).unwrap_or_default()
    }
    fn forget_logins(&self) {
        std::fs::write(self.path("logins"), "").unwrap();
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
    assert_eq!(ran.stdout.lines().last(), Some("window: --dial myserver=ssh:myserver"), "{ran}");
    // A pair has nothing to sync: a start of one that works says nothing failed.
    assert!(!format!("{ran}").contains("failed"), "{ran}");
}

/// A server that holds no file is no fault to a computer that holds none; one that lost it is, to a computer that keeps
/// a copy.
#[test]
fn a_sync_with_a_server_that_holds_no_file_is_no_failure_of_a_pair() {
    let laptop = Laptop::new();
    let sync = ["topology", "sync", "--hub", "myserver"];
    let (ok, out, err) = laptop.sotd(&sync);
    assert!(ok && out.contains("`myserver` holds no hosts.toml") && err.is_empty() && !laptop.has_hosts(), "{out}{err}");
    let copy = "hub = \"myserver\"\n[host.myserver]\ndaemon = true\n[host.mylaptop]\nfrontend = true\n";
    laptop.hosts(copy);
    let (ok, _, err) = laptop.sotd(&sync);
    assert!(!ok && err.contains("`myserver` holds no hosts.toml") && err.contains("keeping the copy here"), "{err}");
    assert_eq!(std::fs::read_to_string(laptop.path("config/sot/hosts.toml")).unwrap(), copy);
}

/// A server that gains a `hosts.toml`: the pair takes it only under the name the file gives its hub, so the file never
/// moves the window onto another computer. PAIR-TAKES-A-FILE-WHOSE-HUB-NAME-IS-ANOTHER-COMPUTER is the third case: ssh
/// here has another computer under that name. Refused, nothing is written, one login was made and the pair stands.
#[test]
fn a_pair_takes_its_servers_file_only_under_the_hubs_own_name() {
    let laptop = Laptop::new();
    let (sync, plan) = (["topology", "sync", "--hub", "myserver"], ["topology", "plan", "--hub", "myserver"]);
    laptop.server_hosts("hub = \"labbox\"\n[host.labbox]\ndaemon = true\n[host.third]\ndaemon = true\n");
    let (ok, _, err) = laptop.sotd(&sync);
    assert!(!ok && err.contains("does not list this box") && !laptop.has_hosts(), "{err}");
    assert_eq!(laptop.sotd(&plan).1, PAIR, "a file that leaves this computer out");

    // With and without the flag, since the plan dials for every computer the file lists.
    for (entry, known) in [("frontend = true\n", "myserver\n"), ("", "myserver\n"), ("frontend = true\n", "myserver\nlabbox\n")] {
        laptop.server_hosts(&format!("hub = \"labbox\"\n[host.labbox]\ndaemon = true\n[host.third]\ndaemon = true\n[host.mylaptop]\n{entry}"));
        std::fs::write(laptop.path("known"), known).unwrap();
        laptop.forget_logins();
        let (ok, _, err) = laptop.sotd(&sync);
        assert!(!ok && err.contains("names its hub `labbox`") && err.contains("Host labbox") && err.contains("sotd topology sync --hub labbox"), "{err}");
        assert_eq!((laptop.has_hosts(), laptop.logins().as_str()), (false, "myserver\n"), "{entry:?} {known:?}");
        assert_eq!(laptop.sotd(&plan).1, PAIR, "{entry:?} {known:?}");
    }

    // What the refusal says to do, done.
    laptop.forget_logins();
    let (ok, out, err) = laptop.sotd(&["topology", "sync", "--hub", "labbox"]);
    assert!(ok && laptop.has_hosts() && laptop.logins() == "labbox\n", "{out}{err}");
    let (_, out, err) = laptop.sotd(&plan);
    assert!(out.contains("dial labbox ssh:labbox\n") && out.contains("dial third ssh:labbox/third\n") && !out.contains("myserver"), "{out}{err}");

    // A kept copy follows its hub, by the hub's name and one login, whatever name the launcher still gives.
    let grown = "hub = \"labbox\"\n[host.labbox]\ndaemon = true\n[host.fourth]\ndaemon = true\n[host.mylaptop]\nfrontend = true\n";
    laptop.server_hosts(grown);
    laptop.forget_logins();
    let (ok, out, err) = laptop.sotd(&sync);
    assert!(ok && err.is_empty() && laptop.logins() == "labbox\n", "{out}{err}");
    assert_eq!(std::fs::read_to_string(laptop.path("config/sot/hosts.toml")).unwrap(), grown);
}

/// The rule is every computer's: one with a daemon and no window joins by the hub's own name too, and is told so.
#[test]
fn a_computer_with_no_window_joins_by_the_hubs_own_name() {
    let member = Laptop::new();
    let file = "hub = \"labbox\"\n[host.labbox]\ndaemon = true\n[host.mylaptop]\ndaemon = true\n";
    member.server_hosts(file);
    std::fs::write(member.path("known"), "myserver\nlabbox\n").unwrap();
    let (ok, _, err) = member.sotd(&["topology", "sync", "--hub", "myserver"]);
    assert!(!ok && err.contains("names its hub `labbox`") && !member.has_hosts() && member.logins() == "myserver\n", "{err}");
    let (ok, out, err) = member.sotd(&["topology", "sync", "--hub", "labbox"]);
    assert!(ok && err.is_empty(), "{out}{err}");
    assert_eq!(std::fs::read_to_string(member.path("config/sot/hosts.toml")).unwrap(), file);
    let (ok, out, err) = member.sotd(&["topology", "relay-endpoint"]);
    assert!(ok && out.starts_with("unix:") && out.contains("sot-relay"), "{out}{err}");
}

/// A line of the far file that does not parse is shown as text: a terminal here acts on nothing in it.
#[test]
fn a_far_files_bad_line_is_shown_as_text() {
    let laptop = Laptop::new();
    laptop.server_hosts("hub = \"lab\u{1b}[2Jbox\"\n[host.lab\u{1b}[2Jbox]\ndaemon = true\n");
    let (ok, _, err) = laptop.sotd(&["topology", "sync", "--hub", "myserver"]);
    assert!(!ok && err.contains("rejected") && err.contains("\\u{1b}[2J") && !err.contains('\u{1b}') && !laptop.has_hosts(), "{err:?}");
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
    assert!(ok && row.contains("unreachable") && row.contains("sotd"), "{out}{err}");
    let (ok, _, err) = laptop.sotd(&["status"]);
    assert!(!ok && err.contains("no hosts.toml at") && err.contains("--hub"), "{err}");
}
