//! `sotd topology apply`, `refresh` and `pin`: the systemd --user files sotd writes into the user's systemd folder,
//! converged with hosts.toml (the hub's relay units and drop-ins, and the host pins); their text comes from
//! `sot_topology`.

use super::cli::self_host;
use sot_topology::{self as topology, Topology};
use std::path::{Path, PathBuf};

/// `sotd topology apply` (plan §C, §F step 5): on the hub, converge the
/// host pins (`converge_hub_pins`) and both systemd --user unit families
/// with the declared list —
/// `sot-relay-tunnel@<host>` for the comm relay's reverse tunnels, and
/// `sot-host-relay-<host>.socket` (plus the per-connection
/// `sot-host-relay-<host>@.service`) for the hub's own socket per dialable
/// host — files apply WRITES from `topology::relay_units::relay_files`, since their text is per host.
/// Refuses off the hub (`topology::relay_units::require_hub`). `dry_run` prints every
/// action without touching systemd or the filesystem — the default (ADR
/// 0028 units forward a live relay port; this box silently flipping which
/// remotes it tunnels to is not something `apply` does on its own say-so).
/// Pass `--yes` to actually run it.
pub(super) fn apply(topo: &Topology, dry_run: bool) -> Result<(), String> {
    let me = self_host()?;
    topology::relay_units::require_hub(topo, &me, "apply")?;
    let plan = topology::relay_units::apply_plan(topo, &enabled_tunnels()?, &enabled_hosts(RELAY_TEMPLATE)?);
    let mut failures: Vec<String> = Vec::new();
    // The pins first, on every run: a unit enabled below never starts without its pin, so a pin that cannot be
    // written stops the run before any enable; a run whose plan is empty still heals a pin that differs.
    let pins_changed = converge_hub_pins(topo, &systemd_user_dir()?, &topology::relay_units::relay_hosts(topo), dry_run, &mut |l| println!("{l}"))
        .map_err(|e| format!("the host pins could not be written, so nothing was enabled: {e}"))?;
    if pins_changed && !dry_run {
        if let Err(e) = run_systemctl(&["--user", "daemon-reload"]) {
            failures.push(e);
        }
    }
    if plan.is_empty() && failures.is_empty() {
        if pins_changed && dry_run {
            println!("(dry run — pass --yes to apply)");
            return Ok(());
        }
        println!(
            "up to date: {} tunnel instance(s), {} relay instance(s)",
            topology::relay_units::tunnel_hosts(topo).len(),
            topology::relay_units::relay_hosts(topo).len()
        );
        return Ok(());
    }
    let verb = if dry_run { "would " } else { "" };
    // `generated` is the difference between the two families: the reverse
    // tunnel rides ONE hand-installed `sot-relay-tunnel@.service` template,
    // while the relay's unit text is per host (`topology::relay_units::relay_unit` says
    // why systemd leaves no choice), so apply writes the pair before
    // enabling it and takes it away again on disable.
    // BEST EFFORT, not all-or-nothing: one host that is powered off or
    // refusing ssh must not stop every other host being converged. A `?`
    // here aborted the whole fleet on the first failing unit -- including
    // work for hosts that were fine -- and left the operator to guess how
    // far it got. Each unit's failure is reported as it happens, the rest
    // still run, and the aggregate is returned at the end so the exit
    // status is still honest.
    for (diff, unit, generated) in [
        (&plan.tunnels, topology::relay_units::tunnel_unit as fn(&str) -> String, false),
        (&plan.relays, topology::relay_units::relay_unit as fn(&str) -> String, true),
    ] {
        for h in &diff.enable {
            println!("{verb}enable {}", unit(h));
            if !dry_run {
                let step = || -> Result<(), String> {
                    if generated {
                        write_relay_units(h)?;
                    }
                    run_systemctl(&["--user", "daemon-reload"])?;
                    run_systemctl(&["--user", "enable", "--now", &unit(h)])
                };
                if let Err(e) = step() {
                    eprintln!("  FAILED {}: {e}", unit(h));
                    failures.push(format!("{}: {e}", unit(h)));
                }
            }
        }
        for h in &diff.disable {
            println!("{verb}disable {}", unit(h));
            if !dry_run {
                let step = || -> Result<(), String> {
                    run_systemctl(&["--user", "disable", "--now", &unit(h)])?;
                    if generated {
                        remove_relay_units(h)?;
                    }
                    Ok(())
                };
                if let Err(e) = step() {
                    eprintln!("  FAILED {}: {e}", unit(h));
                    failures.push(format!("{}: {e}", unit(h)));
                }
            }
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "{} unit(s) failed; every other unit in the plan was applied:\n  {}",
            failures.len(),
            failures.join("\n  ")
        ));
    }
    if dry_run {
        println!("(dry run — pass --yes to apply)");
    }
    Ok(())
}

/// `(prefix, suffix)` around the host name in each family's unit names —
/// `sot-relay-tunnel@<host>.service` and `sot-host-relay-<host>.socket`.
/// Both halves are needed because only one family is an `@` template
/// (`topology::relay_units::relay_unit`).
const TUNNEL_TEMPLATE: (&str, &str) = ("sot-relay-tunnel@", ".service");
const RELAY_TEMPLATE: (&str, &str) = ("sot-host-relay-", ".socket");

/// The longest one `systemctl` call may run: systemd's own D-Bus timeout is the only other bound on one.
const SYSTEMCTL_BOUND: std::time::Duration = std::time::Duration::from_secs(30);

/// A `systemctl` command. A test names its own program in `tests::STUB_SYSTEMCTL`, so none changes the process `PATH`.
fn systemctl() -> std::process::Command {
    #[cfg(test)]
    if let Some(program) = tests::STUB_SYSTEMCTL.lock().unwrap().clone() {
        return std::process::Command::new(program);
    }
    std::process::Command::new("systemctl")
}

/// Host names of every unit in one family systemd --user currently
/// reports `enabled`. The only I/O `apply` does to read state;
/// `topology::relay_units::apply_plan` is the pure decision made from its result.
fn enabled_hosts((prefix, suffix): (&str, &str)) -> Result<Vec<String>, String> {
    let pattern = format!("{prefix}*{suffix}");
    let mut cmd = systemctl();
    cmd.args(["--user", "list-unit-files", &pattern, "--no-legend", "--no-pager"]);
    let out = sot_containment::process()
        .output(&mut cmd, SYSTEMCTL_BOUND)
        .map_err(|e| format!("systemctl --user list-unit-files: {e}"))?;
    if !out.status.success() {
        // systemd exits 1 when a PATTERN matched no unit files, with
        // nothing on stderr -- which is the ordinary state of a family
        // before its first host is enrolled, not a failure. Treating it
        // as one made `apply` refuse on exactly the bootstrap it exists
        // to perform, and report it as an error naming nothing.
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.trim();
        if err.is_empty() {
            return Ok(Vec::new());
        }
        return Err(format!("systemctl --user list-unit-files: {err}"));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let unit = w.next()?;
            if w.next()? != "enabled" {
                return None;
            }
            unit.strip_prefix(prefix)?.strip_suffix(suffix).filter(|h| !h.is_empty()).map(str::to_string)
        })
        .collect())
}

/// Host names of every tunnel instance enabled. `list-unit-files` cannot say: systemd 249 lists there only the
/// template (as `indirect`), never an enabled instance, so the family read as none enabled and a dry run named
/// changes it would not make. An enabled instance is a `Wants` link under the template's `WantedBy` target
/// (`default.target`), which `list-dependencies` lists on every systemd version.
fn enabled_tunnels() -> Result<Vec<String>, String> {
    let (prefix, suffix) = TUNNEL_TEMPLATE;
    let mut cmd = systemctl();
    cmd.args(["--user", "list-dependencies", "--plain", "--no-legend", "--no-pager", "default.target"]);
    let out = sot_containment::process()
        .output(&mut cmd, SYSTEMCTL_BOUND)
        .map_err(|e| format!("systemctl --user list-dependencies: {e}"))?;
    if !out.status.success() {
        return Err(format!("systemctl --user list-dependencies: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut hosts: Vec<String> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix(prefix)?.strip_suffix(suffix).filter(|h| !h.is_empty()).map(str::to_string))
        .collect();
    hosts.sort();
    hosts.dedup();
    Ok(hosts)
}

/// Writes every file `topology::relay_units::relay_files` names for one host, overwriting
/// whatever was there: they are apply's, and the header in each says so.
fn write_relay_units(host: &str) -> Result<(), String> {
    let dir = systemd_user_dir()?;
    for (name, text) in topology::relay_units::relay_files(host) {
        write_atomic(&dir.join(name), &text)?;
    }
    Ok(())
}

/// Temp file in the same directory, then rename: a reader (systemd) never
/// sees half a unit file. Creates the directory first (a drop-in's `.d/`).
fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| io(d, e))?;
    }
    let tmp = PathBuf::from(format!("{}.tmp.{}", path.display(), std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        io(path, e)
    })
}

/// The hub keeps its generated relay units equal to this binary's text. For
/// every host that is both a relay host and enabled: rewrite each of
/// `topology::relay_units::relay_files` whose text differs (the command drop-in comes last,
/// so no other drop-in is read),
/// `reset-failed` every host before any reload (accumulated failed
/// instances are what wedges `daemon-reload`), then always reload and
/// restart every enabled relay socket: the files on disk are no record of
/// what systemd applied, so a run after a failed reload or restart redoes it,
/// and a socket restart leaves running bridges alone and revives one stopped
/// by `trigger-limit-hit`. `say` hears each
/// rewrite the moment it is done, so a later failure cannot
/// hide a change already on disk. Only the reload is fatal; other failures are collected and returned at the end, like
/// `apply`.
fn refresh(
    topo: &Topology,
    me: &str,
    dir: &Path,
    enabled: &[String],
    systemctl: &mut dyn FnMut(&[&str]) -> Result<String, String>,
    say: &mut dyn FnMut(String),
) -> Result<(), String> {
    topology::relay_units::require_hub(topo, me, "refresh")?;
    let hosts: Vec<&str> = topology::relay_units::relay_hosts(topo).into_iter().filter(|h| enabled.iter().any(|e| e == h)).collect();
    let mut failures: Vec<String> = Vec::new();
    let pinned = converge_hub_pins(topo, dir, &hosts, false, say).unwrap_or_else(|e| {
        failures.push(e);
        false
    });
    if hosts.is_empty() {
        if pinned {
            systemctl(&["--user", "daemon-reload"]).map_err(|e| format!("daemon-reload failed: {e}"))?;
        }
        return match failures.is_empty() {
            true => Ok(()),
            false => Err(format!("{} relay refresh step(s) failed:\n  {}", failures.len(), failures.join("\n  "))),
        };
    }
    for &h in &hosts {
        for (name, text) in topology::relay_units::relay_files(h) {
            let path = dir.join(&name);
            if std::fs::read_to_string(&path).is_ok_and(|now| now == text) {
                continue;
            }
            match write_atomic(&path, &text) {
                Ok(()) => say(format!("rewrote {}", path.display())),
                Err(e) => failures.push(e),
            }
        }
    }
    for &h in &hosts {
        let dd = dir.join(format!("{}.d", topology::relay_units::relay_service_unit_file(h)));
        let Ok(entries) = std::fs::read_dir(&dd) else { continue };
        let mut late: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter(|e| e.file_name().to_str().is_some_and(|n| n.ends_with(".conf") && n > topology::relay_units::RELAY_COMMAND_DROPIN))
            .map(|e| e.path())
            .collect();
        late.sort();
        for path in late {
            let mut retired = path.clone().into_os_string();
            retired.push(".retired");
            match std::fs::rename(&path, &retired) {
                Ok(()) => say(format!("retired {}: it sorts after the hub's command drop-in, so it would override the relay command", path.display())),
                Err(e) => failures.push(format!("retire {}: {e}", path.display())),
            }
        }
    }
    for &h in &hosts {
        let (socket, instances) = (topology::relay_units::relay_unit(h), format!("sot-host-relay-{h}@*.service"));
        if let Err(e) = systemctl(&["--user", "reset-failed", &socket, &instances]) {
            failures.push(e);
        }
    }
    systemctl(&["--user", "daemon-reload"]).map_err(|e| format!("daemon-reload failed: {e}"))?;
    for &h in &hosts {
        let unit = format!("sot-host-relay-{h}@refresh-check.service");
        match systemctl(&["--user", "show", "-p", "ExecStart", "-p", "LoadState", &unit]) {
            Ok(out) if runs_generated_command(&out) => {}
            Ok(out) => failures.push(format!(
                "relay command for {h} is overridden outside the hub's directory, or the unit does not load; systemd reports: {}; check `systemctl --user show -p DropInPaths {unit}`",
                out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect::<String>()
            )),
            Err(e) => failures.push(e),
        }
    }
    for &h in &hosts {
        if let Err(e) = systemctl(&["--user", "restart", &topology::relay_units::relay_unit(h)]) {
            failures.push(e);
        }
    }
    if !failures.is_empty() {
        return Err(format!("{} relay refresh step(s) failed:\n  {}", failures.len(), failures.join("\n  ")));
    }
    Ok(())
}

/// Whether `systemctl show -p ExecStart -p LoadState` says systemd will run exactly the hub's command: one
/// `ExecStart=` record, its argv field the generated line, and the unit loaded. systemd 249 (measured on a scratch
/// unit) prints each command as `ExecStart={ path=… ; argv[]=<as written, variables unexpanded> ; … }` on a line of
/// its own, and a second command that a drop-in appends leaves a second record and `LoadState=bad-setting`.
fn runs_generated_command(show: &str) -> bool {
    let want = format!("argv[]={} ;", topology::relay_units::relay_command_line());
    let execs: Vec<&str> = show.lines().filter(|l| l.starts_with("ExecStart=")).collect();
    execs.len() == 1 && execs[0].contains(&want) && show.lines().any(|l| l.trim_end() == "LoadState=loaded")
}

/// `sotd topology refresh`: [`refresh`] on the real directory, each action
/// printed as it is done.
pub(super) fn refresh_cmd(topo: &Topology) -> Result<(), String> {
    let me = self_host()?;
    refresh(topo, &me, &systemd_user_dir()?, &enabled_hosts(RELAY_TEMPLATE)?, &mut |a| systemctl_stdout(a), &mut |l| println!("{l}"))
}

/// The daemon's own call at start (`server::run`, once it holds the daemon lock). Gates, cheapest first: hosts.toml
/// loads, this box is the hub, and this process is `sotd.service`'s MainPID.
/// The first two return silently, the third logs one line. The daemon never
/// waits on this.
#[cfg(target_os = "linux")]
pub fn refresh_at_start() {
    let Ok(Some((_, topo))) = topology::load() else { return };
    let Ok(me) = self_host() else { return };
    if !super::cli::self_is_hub(&me, &topo.hub) {
        return;
    }
    match supervised_by_systemd() {
        Ok(true) => {}
        Ok(false) => return tracing::info!("relay refresh skipped: this sotd is not {DAEMON_UNIT}'s main process; `sotd topology refresh` does it by hand"),
        Err(e) => return tracing::warn!(error = %e, "relay refresh skipped"),
    }
    let dir = match systemd_user_dir() {
        Ok(d) => d,
        Err(e) => return tracing::warn!(error = %e, "relay refresh skipped"),
    };
    let enabled = match enabled_hosts(RELAY_TEMPLATE) {
        Ok(v) => v,
        Err(e) => return tracing::warn!(error = %e, "relay refresh skipped"),
    };
    if let Err(e) = refresh(&topo, &me, &dir, &enabled, &mut |a| systemctl_stdout(a), &mut |l| tracing::warn!("{l}")) {
        tracing::warn!(error = %e, "relay refresh failed");
    }
}

/// The unit deploy/sotd.service installs. Its ExecStart `exec`s sotd, so
/// its MainPID is the launched process: the daemon's lifetime guard.
#[cfg(target_os = "linux")]
const DAEMON_UNIT: &str = "sotd.service";

/// True when `systemctl --user show -p MainPID --value` printed `me`: the
/// one test that this process is the daemon systemd supervises. An
/// inherited INVOCATION_ID is no such test: every child of the unit has
/// it, each session's shell included. A stopped or missing unit prints 0.
#[cfg(target_os = "linux")]
fn is_main_pid(show: &str, me: u32) -> bool {
    show.trim().parse::<u32>() == Ok(me)
}

#[cfg(target_os = "linux")]
fn supervised_by_systemd() -> Result<bool, String> {
    let what = format!("systemctl --user show -p MainPID --value {DAEMON_UNIT}");
    let mut cmd = systemctl();
    cmd.args(["--user", "show", "-p", "MainPID", "--value", DAEMON_UNIT]);
    let out = sot_containment::process().output(&mut cmd, SYSTEMCTL_BOUND).map_err(|e| format!("{what}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{what}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    // The unit's main process is the lifetime guard that supervises this daemon, else the daemon itself.
    let me = sot_containment::guard::guard_pid().unwrap_or_else(std::process::id);
    Ok(is_main_pid(&String::from_utf8_lossy(&out.stdout), me))
}

/// Removes every generated file for a host, then the service's `.d/` if that
/// left it empty (a hand-made drop-in keeps it). A missing file is not an error
/// — the disable that precedes this is the operation that mattered.
fn remove_relay_units(host: &str) -> Result<(), String> {
    let dir = systemd_user_dir()?;
    for (name, _) in topology::relay_units::relay_files(host) {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let _ = std::fs::remove_dir(dir.join(format!("{}.d", topology::relay_units::relay_service_unit_file(host))));
    remove_pin(&dir, &format!("{}.d/{}", topology::relay_units::relay_unit(host), topology::relay_units::PIN_FILE))?;
    Ok(())
}

/// `$XDG_CONFIG_HOME/systemd/user`, else `~/.config/systemd/user`: the folder a user manager reads with that
/// environment. `scripts/install.sh` writes `sotd.service` under `$HOME/.config/systemd/user` whatever
/// `$XDG_CONFIG_HOME` says, so it names that folder to `sotd topology pin --dir` rather than leave this rule to
/// choose.
fn systemd_user_dir() -> Result<PathBuf, String> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|d| d.join("systemd").join("user"))
        .ok_or_else(|| "no $XDG_CONFIG_HOME or $HOME: can't find ~/.config/systemd/user".to_string())
}

fn run_systemctl(args: &[&str]) -> Result<(), String> {
    systemctl_stdout(args).map(|_| ())
}

/// `systemctl args`: its stdout on success.
fn systemctl_stdout(args: &[&str]) -> Result<String, String> {
    systemctl_stdout_within(args, SYSTEMCTL_BOUND)
}

/// [`systemctl_stdout`] with its bound given: a user manager that does not answer (no user bus in the environment, a
/// wedged manager) ends the call at `bound` with the error naming it, and the tree it started ends with it.
fn systemctl_stdout_within(args: &[&str], bound: std::time::Duration) -> Result<String, String> {
    let mut cmd = systemctl();
    cmd.args(args);
    let out = sot_containment::process()
        .output(&mut cmd, bound)
        .map_err(|e| format!("systemctl {}: {e}", args.join(" ")))?;
    if !out.status.success() {
        return Err(format!("systemctl {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Writes each pin in `pins` (path under `dir`, text) whose text differs, through a temp file and a rename, and says
/// each; `dry_run` only says what it would write. True when a pin changed, so the caller reloads once.
fn converge_pins(dir: &Path, pins: &[(String, String)], dry_run: bool, say: &mut dyn FnMut(String)) -> Result<bool, String> {
    let mut changed = false;
    for (name, text) in pins {
        let path = dir.join(name);
        if std::fs::read_to_string(&path).is_ok_and(|now| now == *text) {
            continue;
        }
        changed = true;
        if dry_run {
            say(format!("would write {}", path.display()));
            continue;
        }
        write_atomic(&path, text)?;
        say(format!("wrote {}", path.display()));
    }
    Ok(changed)
}

/// Removes the pin at `name` under `dir`, then its folder when that left it empty (a hand-made drop-in beside it
/// keeps the folder).
fn remove_pin(dir: &Path, name: &str) -> Result<(), String> {
    let path = dir.join(name);
    if std::fs::symlink_metadata(&path).is_err() {
        return Ok(());
    }
    std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(folder) = path.parent() {
        let _ = std::fs::remove_dir(folder);
    }
    Ok(())
}

/// The hub's pins under `dir`: sotd.service's, the reverse tunnels' template pin (always: a tunnel instance still
/// enabled after the topology stopped wanting it must not start on another host) and each relay socket's in `relays`,
/// written when their text differs. True when anything changed.
fn converge_hub_pins(topo: &Topology, dir: &Path, relays: &[&str], dry_run: bool, say: &mut dyn FnMut(String)) -> Result<bool, String> {
    let mut pins = vec![topology::relay_units::daemon_pin(topo)];
    pins.extend(topology::relay_units::hub_pins(topo, relays));
    converge_pins(dir, &pins, dry_run, say)
}

/// `sotd topology pin --dir <dir> [--claim]`: sotd.service's pin under `dir`, written when its text differs. From this
/// box's hosts.toml when there is one. With none, `claim` (the installer, on a box that runs a daemon) pins the unit to
/// this host by its kernel name, the name systemd compares, so a home several hosts share starts it only on the host
/// that installed it; without `claim` (the update's re-render) the pin stays as the install wrote it. An invalid
/// hosts.toml is an error and changes nothing. Runs no systemctl: the installer and the update apply reload after it.
pub(super) fn pin_daemon(dir: &Path, claim: bool, say: &mut dyn FnMut(String)) -> Result<(), String> {
    let pin = match topology::load()? {
        Some((_, topo)) => topology::relay_units::daemon_pin(&topo),
        None if claim => topology::relay_units::install_pin(&sot_platform::host::state_dir::kernel_host_name()?),
        None => return Ok(()),
    };
    converge_pins(dir, &[pin], false, say).map(|_| ())
}

#[cfg(test)]
#[path = "relay_units_tests.rs"]
mod tests;

/// The hub keeps its generated relay units equal to this binary's text.
/// refresh_at_start acts only in sotd.service's main process, never in a
/// hand-started daemon, and only once that process holds the daemon lock;
/// the daemon never waits on it, so a wedged user manager cannot keep it down.
#[cfg(target_os = "linux")]
pub(crate) fn spawn_refresh_at_start() {
    let _ = std::thread::Builder::new().name("relay-refresh".into()).spawn(refresh_at_start);
}
