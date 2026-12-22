//! `sotd topology <plan|status|relay-endpoint|relay-sockets|sync|apply|refresh|pin|set>` — what a box
//! derives from the declared topology (`sot_topology`, the one
//! parser). A pure query arm of `main` (no startup side effects). Output is
//! line-oriented so a shell or PowerShell launcher reads it with `split`;
//! the `plan` line set is documented on `topology::plan` and nowhere else.

use super::relay_units::{apply, pin_daemon, refresh_cmd};
use sot_topology::{self as topology, Topology};

pub(crate) const USAGE: &str = "\
Usage: sotd topology <subcommand>

  plan [--self <host>] [--hub <alias>]
                        this box's derived facts, one per line: self, hub,
                        relay-endpoint, dial <host> <endpoint> (every daemon
                        host — unix:/pipe: for itself and, on the hub, for
                        any other host; ssh:<hub> or ssh:<hub>/<host>
                        everywhere else). --hub names the server of a pair, a
                        window's computer and its one server with no
                        hosts.toml: read only while there is no file here, it
                        gives the one line dial <alias> ssh:<alias>
  status                the declared table (HOST DECLARED), plus a
                        \"cache diverged\" line when this box's file hash
                        disagrees with the hub's (skipped ON the hub, and
                        best-effort — silent if the hub can't be reached)
  relay-endpoint        where this box's comm relay sends go
  relay-sockets         hub only: `<host> <path>` for each host the hub
                        serves a socket for (every daemon host but the hub
                        itself). A peer asks the hub for these over ssh —
                        they are the hub's own paths and cannot be derived
                        anywhere else — and forwards its own dial port to
                        one, exactly as it already does with the hub's own
                        session socket.
  sync [--hub <alias>]  fetch the hub's ~/.config/sot/hosts.toml into this
                        box's config dir. The local copy's own hub always
                        wins over --hub (a bootstrap-only fallback, used
                        when there is no local copy yet); re-point a box by
                        deleting its copy first. A no-op on the hub itself.
                        Refused if the fetched file does not parse or does
                        not list this box; nothing written when it equals
                        the local copy. A hub that holds no file is no
                        failure on a box that holds none (a pair). A first
                        copy is taken only where <alias> is the name the file
                        gives its hub.
  apply [--yes]         hub only: converge two systemd --user unit
                        families (enable/disable) plus each instance's
                        ConditionHost drop-in with the declared list —
                        sot-relay-tunnel@<host> (the comm relay's reverse
                        tunnels) and sot-host-relay-<host>.socket with its
                        per-connection sot-host-relay-<host>@.service (the
                        hub's own socket per dialable host, unit text and
                        all: apply WRITES those files, they are not shipped).
                        Default is a DRY RUN (prints what it would do);
                        --yes runs systemctl for real. --dry-run is
                        accepted too, as the explicit spelling of the
                        default. Refuses on a non-hub box, naming the hub.
  pin --dir <dir> [--claim]
                        write sotd.service's host pin, <dir>/sotd.service.d/
                        topology.conf: systemd starts the unit only on the
                        hosts hosts.toml runs sotd on (daemon or frontend),
                        so a home several hosts share starts it only there.
                        With no hosts.toml, --claim pins it to this host's
                        kernel name (the installer's run, on a box that runs
                        a daemon) and without it the pin is left as it is
                        (the update's); an invalid hosts.toml changes
                        nothing. Runs no systemctl: reload after it. The
                        installer and the update apply run it; on the hub,
                        apply and refresh keep it and the hub's own pins.
  refresh               hub only: rewrite each enabled host's relay unit files
                        and the drop-in that sets their command, when their
                        text differs from this sotd's; clear failed relay instances,
                        reload, and restart every enabled relay socket, every
                        run, so a step that failed is redone at the next. The
                        hub's daemon does this at each start as sotd.service's
                        main process; the verb is for a --no-service hub and
                        for hand recovery.
  set <edit>            send one edit to the hub daemon over this box's own
                        control dial (the dial itself is the authorisation —
                        no second credential). <edit> is one of:
                          add <host> [--daemon] [--frontend]
                          remove <host>
                          flag <host> daemon|frontend true|false
                          monitor-add <label> <target>
                          monitor-remove <label>

The file: $SOT_HOSTS, else <config dir>/hosts.toml (~/.config/sot).";

/// Exit status for `main`.
pub fn run(args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("");
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    match sub {
        "plan" => report(plan(flag("--self"), flag("--hub"))),
        "status" => with_topology(|t| {
            print!("{}", topology::status_table(t));
            report_cache_divergence(t);
            Ok(())
        }),
        // NOT `with_topology`: the rule (isolation-plan.md §3 C10's
        // Rust half) is that this one subcommand answers even with no
        // `hosts.toml` at all — a box that has never declared a topology
        // has no hub and no declared peers, so its own daemon is the only
        // daemon it could mean. The other five keep the wrapper and its
        // `no hosts.toml` error verbatim.
        "relay-endpoint" => report(relay_endpoint_cmd()),
        "relay-sockets" => with_topology(|t| {
            topology::relay_units::require_hub(t, &self_host()?, "relay-sockets")?;
            for h in topology::relay_units::relay_hosts(t) {
                println!("{h} {}", topology::relay_socket_path(h).display());
            }
            Ok(())
        }),
        "sync" => report(sync(flag("--hub"))),
        "apply" => with_topology(|t| apply(t, !args.iter().any(|a| a == "--yes"))),
        "refresh" => with_topology(|t| refresh_cmd(t)),
        "pin" => report(match flag("--dir") {
            Some(dir) => pin_daemon(std::path::Path::new(&dir), args.iter().any(|a| a == "--claim"), &mut |l| println!("{l}")),
            None => Err("pin needs --dir <the user's systemd folder>".to_string()),
        }),
        "set" => report(set(&args[1..])),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

pub(super) fn self_host() -> Result<String, String> {
    sot_platform::host::state_dir::host_name()
}

fn with_topology(f: impl FnOnce(&Topology) -> Result<(), String>) -> i32 {
    let loaded = match topology::load() {
        Ok(Some(x)) => x,
        Ok(None) => return report(Err(no_hosts_file())),
        Err(e) => return report(Err(e)),
    };
    report(f(&loaded.1))
}

/// What every reader of the file says where there is none; the installer and the update runbook know the case by how it
/// begins.
fn no_hosts_file() -> String {
    let looked = topology::locate().map(|p| p.display().to_string()).unwrap_or_default();
    format!("no hosts.toml at {looked} (run `sotd topology sync --hub <alias>`)")
}

/// What `plan` and `sotd status`, which ask [`topology::dial_topology`], say with neither a file nor a server named.
pub(super) fn nothing_to_dial() -> String {
    format!("{}; a window installed for one server that has none names it here: --hub <alias>", no_hosts_file())
}

fn plan(me: Option<String>, hub: Option<String>) -> Result<(), String> {
    let me = me.map_or_else(self_host, Ok)?;
    let topo = topology::dial_topology(hub.as_deref(), &me)?.ok_or_else(nothing_to_dial)?;
    topology::plan(&topo, &me).map(|s| print!("{s}"))
}

/// `relay-endpoint`'s own load, deliberately not [`with_topology`]: a file
/// that lists other hosts but not this one is still `relay_endpoint`'s own
/// `` `<host>` is not a listed host `` error (a different case — other
/// boxes provably exist, so answering "myself" there would be the silent
/// wrong-box failure this whole design deletes); no file at all is this
/// box's own endpoint, because nothing has ever told it of another box.
fn relay_endpoint_cmd() -> Result<(), String> {
    let me = self_host()?;
    match topology::load()? {
        Some((_, t)) => topology::relay_endpoint(&t, &me).map(|e| println!("{e}")),
        None => {
            println!("{}", topology::endpoint::local_endpoint());
            Ok(())
        }
    }
}

fn report(r: Result<(), String>) -> i32 {
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("sotd topology: {e}");
            2
        }
    }
}

/// The longest `topology set` waits on the hub's daemon, and its local running-rows check on this box's own.
const SET_BOUND: std::time::Duration = std::time::Duration::from_secs(30);
const LOCAL_CHECK_BOUND: std::time::Duration = std::time::Duration::from_secs(10);


/// What `sync` says of a hub whose file leaves this box out, and of one that holds no file; the installer reads both.
pub(crate) const NOT_LISTED: &str = "does not list this box";
pub(crate) const HOLDS_NONE: &str = "holds no hosts.toml";

/// `ssh <hub> cat ~/.config/sot/hosts.toml` into this box's own copy,
/// tmp + rename, only after the fetched text parses, and only when it
/// differs from the copy here: on a shared-home box the "copy" IS the
/// canonical file, and a rename over it could drop an owner edit made
/// between fetch and rename. The hub alias is [`resolve_hub`]'s call — the
/// local copy wins whenever one exists; `--hub` is a bootstrap value only.
fn sync(hub: Option<String>) -> Result<(), String> {
    let dest = topology::locate().ok_or("no config dir: set $HOME (or %LOCALAPPDATA%) or $SOT_HOSTS")?;
    let local = topology::load()?;
    let read = topology::read_hosts(&dest).ok();
    let hub = resolve_hub(local.as_ref().map(|(_, t)| t), hub.as_deref(), &dest)?;
    let me = self_host()?;
    if self_is_hub(&me, &hub) {
        println!("this box is the hub; nothing to sync");
        return Ok(());
    }
    let mut ssh = std::process::Command::new("ssh");
    let Some(out) = fetch_hosts(&mut ssh, &hub, topology::ssh_bridge::SSH_LOGIN_BOUND)? else {
        if local.is_some() {
            return Err(format!("`{hub}` {HOLDS_NONE}; keeping the copy here"));
        }
        println!("`{hub}` {HOLDS_NONE}, so there is nothing to sync");
        return Ok(());
    };
    let text = String::from_utf8(out).map_err(|_| format!("hub `{hub}`: hosts.toml is not UTF-8"))?;
    let fetched = topology::parse(&text).map_err(|e| format!("hub `{hub}`: fetched hosts.toml rejected, keeping the local copy: {}", shown(&e)))?;
    refuse_if_not_listed(&fetched, &hub, &me)?;
    // A first copy is taken only under the name the file gives its hub: every dial after it goes by that name, so the file
    // moves this computer onto no other than the one ssh reached here. A kept copy is read by its hub's name (`resolve_hub`).
    if local.is_none() && fetched.hub != hub {
        let named = &fetched.hub;
        return Err(format!(
            "the hosts.toml on `{hub}` names its hub `{named}`, and a first copy is taken only under that name; nothing was written. To take it, do this once: \
             see that ssh here reaches the hub as `{named}`, which a `Host {named}` entry in ~/.ssh/config with its HostName and User gives (those of `{hub}`, if `{hub}` is the hub); \
             then run  sotd topology sync --hub {named}  (the sotd of this install) or, where an install stopped here, run it again with --hub {named}"
        ));
    }
    if topology::read_hosts(&dest).ok().as_deref() == Some(text.as_str()) {
        println!("{} is current (same as {hub})", dest.display());
        return Ok(());
    }
    publish_synced(&dest, read.as_deref(), &text)?;
    println!("synced {} from {hub} ({} hosts, {} monitor targets)", dest.display(), fetched.hosts.len(), fetched.monitor.len());
    Ok(())
}

/// Words from the far side (ssh's or the login's, a daemon's answer, a line of its file) for a message here: one line, what
/// a terminal would act on spelled out, and the middle of a long one left out.
pub(crate) fn shown(words: &str) -> String {
    const HEAD: usize = 100;
    const TAIL: usize = 300;
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let spelled: Vec<char> = line.chars().flat_map(|c| if matches!(c, '\'' | '"' | '\\') { vec![c] } else { c.escape_debug().collect() }).collect();
    if spelled.len() <= HEAD + TAIL {
        return spelled.into_iter().collect();
    }
    spelled[..HEAD].iter().chain(" ... ".chars().collect::<Vec<_>>().iter()).chain(&spelled[spelled.len() - TAIL..]).collect()
}

/// The exit status of the remote command for a hub that holds no file: no shell, `cat` or ssh ends with it of itself.
const NO_FILE_STATUS: i32 = 44;

/// The hub's `hosts.toml` (`None` where it holds none), read over `ssh` (the program is the caller's, so a test names a stand-in). `SSH_OPTS` has
/// `BatchMode=yes`, so a login with no usable key, a password or passphrase to ask for, or an unknown host key ends
/// at once with ssh's own reason, which is returned ([`shown`]); no removal makes the wait that remains impossible
/// (a hub that accepts the connection and then never answers), so a run that reaches `bound` says what the person can
/// check, where the bare "did not exit within" said only that a bound passed.
fn fetch_hosts(ssh: &mut std::process::Command, hub: &str, bound: std::time::Duration) -> Result<Option<Vec<u8>>, String> {
    let read = format!("test -e ~/.config/sot/hosts.toml || exit {NO_FILE_STATUS}; cat ~/.config/sot/hosts.toml");
    ssh.args(topology::ssh_bridge::SSH_OPTS).args([hub, &read]);
    let check = format!("ssh -o BatchMode=yes {hub} true");
    let out = sot_containment::process().output(ssh, bound).map_err(|e| match e.kind() {
        std::io::ErrorKind::TimedOut => format!(
            "ssh {hub} did not finish within {}s. ssh runs here with no terminal, so it cannot be asked for a password, a passphrase or a host key answer; \
             this login may not be able to sign in to {hub} without being asked. To see why, run: {check}",
            bound.as_secs()
        ),
        _ => format!("ssh {hub}: {e}"),
    })?;
    if out.status.code() == Some(NO_FILE_STATUS) {
        return Ok(None);
    }
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.trim();
        return Err(match err.is_empty() {
            true => format!("ssh {hub} ended with {} and said nothing; to see why, run: {check}", out.status),
            false => format!("ssh {hub}: {}", shown(err)),
        });
    }
    Ok(Some(out.stdout))
}

/// Replaces this box's copy with the fetched `text`, only when the copy is still the version `sync` read before it
/// fetched (`read`, `None` for no file).
fn publish_synced(dest: &std::path::Path, read: Option<&str>, text: &str) -> Result<(), String> {
    let _lock = crate::topology::store::lock_file(dest)?;
    if topology::read_hosts(dest).ok().as_deref() != read {
        return Err(format!("{} changed while it was fetched; nothing replaced, run sync again", dest.display()));
    }
    crate::topology::store::write_atomic(dest, text)
}

/// Which hub `sync` fetches from: the LOCAL copy's
/// `hub` always wins when a copy already exists — re-pointing a box to a
/// different hub means deleting its copy and running `sync --hub <new>`
/// again, not overriding a live copy in place. `--hub` is read only when
/// there is no local copy at all (bootstrap: the first sync on a box that
/// has never had one). Both present and disagreeing is not an error — the
/// copy still wins — but it is said out loud rather than silently ignored.
fn resolve_hub(local: Option<&Topology>, cli_hub: Option<&str>, dest: &std::path::Path) -> Result<String, String> {
    match local {
        Some(t) => {
            if let Some(cli) = cli_hub {
                if cli != t.hub {
                    println!("local copy already names hub `{}`; ignoring --hub `{cli}` (delete the local copy to re-point this box)", t.hub);
                }
            }
            Ok(t.hub.clone())
        }
        None => {
            let hub = cli_hub.ok_or_else(|| format!("no hosts.toml at {} yet: pass --hub <alias>", dest.display()))?;
            // It becomes an argument of ssh, which reads one that begins with `-` as an option.
            if !topology::endpoint::is_plain_host_name(hub) {
                return Err(format!("`{hub}` is not a plain host name"));
            }
            Ok(hub.to_string())
        }
    }
}

/// True when this box IS the hub named by `hub` (the same bytes); the "am I
/// the hub" comparisons in cli.rs, relay_units.rs and set.rs ask this. The
/// calls of sot-protocol's `topology::relay_units::require_hub` are its own
/// check and stay. Syncing on the hub would fetch its
/// own file over ssh to itself, which is nonsense (the hub's copy is
/// already canonical). Checked BEFORE any ssh call, so this is a cheap
/// no-op on the hub rather than a wasted (and often permission-denied)
/// self-ssh round trip on every launch.
pub(super) fn self_is_hub(me: &str, hub: &str) -> bool {
    me == hub
}

/// A stale file that doesn't list this box is the root cause of the
/// old-vs-new install confusion (a v1 file never listed the frontend box):
/// caught here, at fetch time, rather than left for `plan` to fail on
/// silently later. Factored out so it's testable without ssh or a real
/// `self_host()`.
fn refuse_if_not_listed(fetched: &Topology, hub: &str, me: &str) -> Result<(), String> {
    if fetched.host(me).is_none() {
        return Err(format!("the hosts.toml on `{hub}` {NOT_LISTED}; on the hub, run  sotd topology set add {me} --frontend  (--daemon in its place for a computer that runs no window)"));
    }
    Ok(())
}

/// `sotd topology set <edit>`. Sends one edit to the hub over this box's
/// own control dial — the SAME endpoint `plan`'s `dial <hub>` line already
/// gives out (`hub_endpoint`, below: this box's own socket when it IS the
/// hub, else `ssh:<hub>`, the ssh child every non-hub box already spawns
/// for everything else). No separate "find the hub" step: authorisation is
/// the dial itself (`op::TOPOLOGY_SET`'s own doc).
fn set(words: &[String]) -> Result<(), String> {
    let edit = parse_edit(words)?;
    let (_, topo) = topology::load()?.ok_or_else(|| "no hosts.toml yet (run `sotd topology sync --hub <alias>`)".to_string())?;
    let me = self_host()?;

    // "removing or clearing `daemon` on a host with running rows" — the
    // HUB only ever checks its OWN rows (plan §B: a star, it cannot see
    // another daemon's). When THIS edit touches THIS box's own daemon
    // flag, this box's own CLI does the equivalent check against its own
    // local daemon before ever dialing the hub, so the gap the hub can't
    // cover is covered here instead.
    let touches_own_daemon = match &edit {
        topology::TopologyEdit::RemoveHost { name } => *name == me,
        topology::TopologyEdit::SetFlag { name, key, value } => *name == me && key == "daemon" && !*value,
        _ => false,
    };
    if touches_own_daemon && local_has_running_rows(&me) {
        return Err(format!("`{me}` has running capsule rows on this box's own daemon; stop them before removing or un-daemoning this host"));
    }

    let endpoint = hub_endpoint(&topo, &me);
    let payload = serde_json::json!({ "edit": edit });
    let res = crate::topology::dial::dial_and_call(&endpoint, &me, sot_protocol::op::TOPOLOGY_SET, payload, SET_BOUND)?;
    if let Some(err) = res.get("error").and_then(|v| v.as_str()) {
        let code = res.get("code").and_then(|v| v.as_str()).unwrap_or("refused");
        return Err(format!("{err} ({code})"));
    }
    let hash = res.get("hash").and_then(|v| v.as_str()).unwrap_or("?");
    println!("topology.set ok, hash {hash}");
    Ok(())
}

/// This box's own dial to the hub: its own socket when it IS the hub, else
/// the SAME `ssh:<hub>` endpoint `plan`'s `dial <hub>` line already uses —
/// an ssh child into the hub, running `sotd stdio-bridge` there with no
/// argument (its own daemon, which IS the hub's).
fn hub_endpoint(topo: &Topology, me: &str) -> String {
    if self_is_hub(me, &topo.hub) {
        topology::endpoint::local_endpoint()
    } else {
        format!("ssh:{}", topo.hub)
    }
}

/// Best-effort: dial THIS box's own local daemon and ask `workspace.list`
/// for any row whose phase is `starting`/`ready`. A daemon that can't be
/// reached here means nothing is running here either (`false`), same as
/// no daemon at all — this is a local safety pre-check, not a source of
/// truth the hub relies on.
fn local_has_running_rows(me: &str) -> bool {
    let endpoint = topology::endpoint::local_endpoint();
    let res = match crate::topology::dial::dial_and_call(&endpoint, me, sot_protocol::op::WORKSPACE_LIST, serde_json::json!({}), LOCAL_CHECK_BOUND) {
        Ok(v) => v,
        Err(_) => return false,
    };
    res.get("workspaces")
        .and_then(|v| v.as_array())
        .map(|rows| {
            rows.iter().any(|r| {
                r.get("phase")
                    .and_then(|p| p.as_str())
                    .is_some_and(|p| p.eq_ignore_ascii_case("starting") || p.eq_ignore_ascii_case("ready"))
            })
        })
        .unwrap_or(false)
}

/// `sotd topology status`'s cache line: skipped on the hub itself (its
/// file IS the canonical copy, trivially current); best-effort elsewhere —
/// a hub that can't be reached prints nothing rather than an error, since
/// `status` is meant to work offline too.
fn report_cache_divergence(topo: &Topology) {
    let Ok(me) = self_host() else { return };
    if self_is_hub(&me, &topo.hub) {
        return;
    }
    let Some(path) = topology::locate() else { return };
    let Ok(local_text) = topology::read_hosts(&path) else { return };
    let local_hash = topology::hash_text(&local_text);
    let endpoint = hub_endpoint(topo, &me);
    let Ok(res) = crate::topology::dial::dial_and_call(&endpoint, &me, sot_protocol::op::VERSION_QUERY, serde_json::json!({}), super::status::PROBE_TIMEOUT) else {
        return;
    };
    let Some(hub_hash) = res.get("daemon").and_then(|d| d.get("hosts_toml_hash")).and_then(|v| v.as_str()) else {
        return;
    };
    if !hub_hash.is_empty() && hub_hash != local_hash {
        println!("cache diverged: this box's hosts.toml ({local_hash}) != the hub's ({hub_hash}); run `sotd topology sync`");
    }
}

/// Parse `sotd topology set <words...>` into one [`topology::TopologyEdit`]
/// — the shapes documented in [`USAGE`].
fn parse_edit(words: &[String]) -> Result<topology::TopologyEdit, String> {
    const USAGE: &str = "usage: sotd topology set <add|remove|flag|monitor-add|monitor-remove> ...";
    match words.first().map(String::as_str) {
        Some("add") => {
            let name = words.get(1).cloned().ok_or(USAGE)?;
            let daemon = words.iter().any(|w| w == "--daemon");
            let frontend = words.iter().any(|w| w == "--frontend");
            Ok(topology::TopologyEdit::AddHost { name, daemon, frontend })
        }
        Some("remove") => Ok(topology::TopologyEdit::RemoveHost { name: words.get(1).cloned().ok_or(USAGE)? }),
        Some("flag") => {
            let name = words.get(1).cloned().ok_or(USAGE)?;
            let key = words.get(2).cloned().ok_or(USAGE)?;
            let value = match words.get(3).map(String::as_str) {
                Some("true") => true,
                Some("false") => false,
                _ => return Err(USAGE.to_string()),
            };
            Ok(topology::TopologyEdit::SetFlag { name, key, value })
        }
        Some("monitor-add") => Ok(topology::TopologyEdit::MonitorAdd {
            label: words.get(1).cloned().ok_or(USAGE)?,
            target: words.get(2).cloned().ok_or(USAGE)?,
        }),
        Some("monitor-remove") => Ok(topology::TopologyEdit::MonitorRemove { label: words.get(1).cloned().ok_or(USAGE)? }),
        _ => Err(USAGE.to_string()),
    }
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
