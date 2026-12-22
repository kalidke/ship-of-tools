//! What an install, on every system, says of the server it was given (`--backend`, `-Hub`) once it asked that server for
//! its `hosts.toml`. Where neither computer ends with one the two are a pair: the window dials the server it was
//! installed with, and the server's daemon is asked once, over the login the window will use.

use super::cmd::Ran;
use super::verdict::Found;
use crate::topology::cli::{shown, NOT_LISTED};

/// Whether a window here can dial `server`, a name an install recorded or a person typed; else why not and what to do.
/// The server may have no other name yet, so the words say how ssh gives it one. `option` is this system's.
pub(super) fn usable(server: &str, me: &str, option: &str) -> Result<(), String> {
    sot_topology::pair(server, me).map(drop).map_err(|why| {
        format!("the window here can dial no server by that name: {why}. Give ssh here another name for the server, with a `Host` entry in ~/.ssh/config that has its HostName and User, and run this installer again with {option} and that name")
    })
}

/// [`usable`] of the hub a Windows record names, asked before a run changes anything. A `hosts.toml` here is what the
/// sync and the window go by, whatever the record says ([`enroll`] judges it); and a hub that is this computer is
/// dialed as its own daemon.
#[cfg(any(windows, test))]
pub(super) fn recorded(hub: &str, me: &str) -> Result<(), String> {
    if hub == me || !matches!(sot_topology::load(), Ok(None)) {
        return Ok(());
    }
    usable(hub, me, "-Hub")
}

/// `sync` is the run of `sotd topology sync --hub <hub>`, and `server` the name the launcher gives the plan. The daemon's
/// answer is the line returned; what a person has to do is a step, since the part of the install on this computer is
/// whole and it may be the first of the two installed; a file that leaves this computer out is the group's refusal, and
/// a window left with no computer to dial is a failure too. `None` with neither a step nor a failure: a `hosts.toml`
/// here says what this computer dials, or the hub is this computer.
pub(super) fn enroll(hub: &str, server: &str, me: &str, sync: &Ran, found: &mut Found) -> Option<String> {
    let file = !matches!(sot_topology::load(), Ok(None));
    let planned = sot_topology::dial_topology(Some(server), me).and_then(|topo| topo.map(|t| sot_topology::plan(&t, me).map(|_| t)).transpose());
    if !sync.ok() && format!("{}{}", sync.out, sync.err).contains(NOT_LISTED) {
        // With a file here the sync went by the hub that file names, which need not be the one this install was given.
        found.fail("enroll", if file { sync.last_said() } else { not_listed(hub, me, server) });
        return None;
    }
    if file {
        if !sync.ok() && planned.is_err() {
            found.fail("enroll", format!("could not read the hosts.toml on '{hub}': {}", sync.last_said()));
        }
        return None;
    }
    if server == me {
        return None;
    }
    let Ok(Some(topo)) = planned else {
        found.fail("enroll", usable(server, me, if cfg!(windows) { "-Hub" } else { "--backend" }).err().unwrap_or_default());
        return None;
    };
    let (_, endpoint) = sot_topology::dial_endpoints(&topo, me).into_iter().next()?;
    let answer = crate::topology::dial::dial_and_call(&endpoint, me, sot_protocol::op::VERSION_QUERY, serde_json::json!({}), sot_topology::ssh_bridge::SSH_LOGIN_BOUND);
    let refused = (!sync.ok()).then(|| sync.last_said());
    judge(hub, server, answer, refused.as_deref()).map_err(|step| found.step(step)).ok()
}

/// `server` is what the window dials all the same: a file that leaves this computer out is not taken, so a pair goes on
/// as it was.
fn not_listed(hub: &str, me: &str, server: &str) -> String {
    format!("the hosts.toml on '{hub}' does not list this computer ('{me}'), so the window here dials '{server}' and none of that group's other computers: on '{hub}' run  sotd topology set add {me} --frontend  (the sotd of its install), then run this installer again")
}

/// `answer` is what asking the server's daemon gave; `refused` why the sync with `hub` took no `hosts.toml`, where it
/// failed. The line that says the daemon answered, or the step left.
fn judge(hub: &str, server: &str, answer: Result<serde_json::Value, String>, refused: Option<&str>) -> Result<String, String> {
    let version = answer.and_then(|v| {
        serde_json::from_value::<sot_protocol::ops::VersionQueryRes>(v).map(|r| r.daemon.app_version).map_err(|e| format!("its answer could not be read: {e}"))
    });
    // Both are the far computer's words, or ssh's.
    match (version.map(|v| shown(&v)).map_err(|why| shown(&why)), refused) {
        (Ok(version), None) => Ok(format!("the daemon on '{server}' answers this computer (it runs {version})")),
        (Ok(_), Some(why)) => Err(format!("mend what kept this computer from asking '{hub}' for its hosts.toml or taking it ({why}), then start Ship of Tools here: until then its window dials '{server}' and no other server")),
        (Err(why), _) => Err(format!("on '{server}', install Ship of Tools with --be-only (or, where it is installed, update it or start its daemon), then start Ship of Tools here: its window dials '{server}', whose daemon did not answer this computer ({why}). ssh -o BatchMode=yes {server} true must work here, asking nothing")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::verdict;

    /// PASS only when the server's daemon answers this computer; else one step that names the server, why it did not
    /// answer and what to do, never a FAIL.
    #[test]
    fn a_pair_is_judged_by_its_servers_answer() {
        let up = || Ok(serde_json::json!({"daemon": {"app_version": "1.2.3", "protocol": 4}}));
        let line = judge("srv", "srv", up(), None).unwrap();
        assert!(line.contains("'srv'") && line.contains("1.2.3"), "{line}");
        let step = judge("srv", "srv", Err("ssh:srv: hello reply: closed: sh: sotd: not found".into()), None).unwrap_err();
        assert!(step.starts_with("on 'srv', install Ship of Tools with --be-only") && step.contains("sotd: not found"), "{step}");
        let step = judge("srv", "srv", Ok(serde_json::json!({"error": "unknown op"})), None).unwrap_err();
        assert!(step.starts_with("on 'srv'"), "an answer that is none: {step}");
        // The daemon answers, and the server has a file this computer did not take: said, with why.
        let step = judge("group", "srv", up(), Some("its hub is `labbox`")).unwrap_err();
        assert!(step.contains("asking 'group' for its hosts.toml") && step.contains("`labbox`") && step.contains("dials 'srv'"), "{step}");
    }

    /// No install passes on a window that dials nothing it was asked to: a recorded name no window dials by, and a
    /// `hosts.toml` here that gives no dial where the sync could not mend it, are failures on every system.
    #[test]
    fn an_install_whose_window_dials_no_server_never_passes() {
        let _env = crate::paths::ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _hosts = crate::paths::EnvGuard::capture("SOT_HOSTS");
        let dir = tempfile::tempdir().unwrap();
        let hosts = dir.path().join("hosts.toml");
        std::env::set_var("SOT_HOSTS", &hosts);
        let judged = |server: &str, sync_ok: bool| {
            let sync = Ran { code: Some(if sync_ok { 0 } else { 2 }), out: String::new(), err: "sotd topology: no reason but this".into() };
            let mut found = Found::default();
            let said = enroll(server, server, "laptop", &sync, &mut found);
            (said, verdict::line(&found, "").0)
        };
        for name in ["MyServer", "me@srv"] {
            let (said, line) = judged(name, false);
            assert!(said.is_none() && line.starts_with("FAIL: enroll: ") && line.contains(name) && line.contains("Host"), "{name}: {line}");
            // Windows asks this of the recorded name before the run changes anything.
            let why = recorded(name, "laptop").unwrap_err();
            assert!(why.contains(name) && why.contains("`Host` entry in ~/.ssh/config") && why.contains("-Hub"), "{why}");
        }
        assert_eq!((recorded("srv", "laptop"), recorded("laptop", "laptop")), (Ok(()), Ok(())));
        for text in ["hub = labbox\n", "hub = \"labbox\"\n[host.labbox]\ndaemon = true\n"] {
            std::fs::write(&hosts, text).unwrap();
            let (said, line) = judged("srv", false);
            assert!(said.is_none() && line.starts_with("FAIL: enroll: ") && line.contains("no reason but this"), "{text}: {line}");
        }
        // A file here that gives this computer its dials is enough, whatever the sync said: the copy stands.
        std::fs::write(&hosts, "hub = \"labbox\"\n[host.labbox]\ndaemon = true\n[host.laptop]\nfrontend = true\n").unwrap();
        let (said, line) = judged("MyServer", false);
        assert!(said.is_none() && line.starts_with("PASS"), "{line}");
        assert_eq!(recorded("MyServer", "laptop"), Ok(()));
    }

    /// A server's file that leaves this computer out says what the window dials all the same. With a copy here the sync
    /// went by the copy's hub, so the sync's own words stand, not advice to change the computer the install was given.
    #[test]
    fn a_file_that_leaves_this_computer_out_is_a_failure_that_says_what_the_window_dials() {
        let _env = crate::paths::ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _hosts = crate::paths::EnvGuard::capture("SOT_HOSTS");
        let dir = tempfile::tempdir().unwrap();
        let hosts = dir.path().join("hosts.toml");
        std::env::set_var("SOT_HOSTS", &hosts);
        let judged = || {
            let sync = Ran { code: Some(2), out: String::new(), err: format!("sotd topology: the file of the copy's hub {NOT_LISTED}") };
            let mut found = Found::default();
            assert!(enroll("srv", "srv", "laptop", &sync, &mut found).is_none());
            verdict::line(&found, "")
        };
        let (line, code) = judged();
        assert!(code == 1 && line.contains("dials 'srv' and none of that group's other computers") && line.contains("on 'srv' run  sotd topology set add laptop --frontend"), "{line}");
        std::fs::write(&hosts, "hub = \"labbox\"\n[host.labbox]\ndaemon = true\n[host.laptop]\nfrontend = true\n").unwrap();
        let (line, code) = judged();
        assert!(code == 1 && line.starts_with("FAIL: enroll: ") && line.contains("the file of the copy's hub") && !line.contains("set add"), "{line}");
    }
}
