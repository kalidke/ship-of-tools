//! What an install, on every system, says of the server it was given (`--backend`, `-Hub`) once it asked that server for
//! its `hosts.toml`. Where neither computer ends with one the two are a pair: the window dials the server it was
//! installed with, and the server's daemon is asked once, over the login the window will use.

use super::cmd::Ran;
use super::verdict::Found;
use crate::topology::cli::NOT_LISTED;

/// `sync` is the run of `sotd topology sync --hub <hub>`, and `server` the name the launcher gives the plan. The daemon's
/// answer is the line returned; what a person has to do is a step, since the part of the install on this computer is
/// whole and it may be the first of the two installed; a file that leaves this computer out is the group's refusal.
/// `None` with neither a step nor a failure: a `hosts.toml` here says what this computer dials.
pub(super) fn enroll(hub: &str, server: &str, me: &str, sync: &Ran, found: &mut Found) -> Option<String> {
    let dialed = dialed(server, me);
    if !sync.ok() && format!("{}{}", sync.out, sync.err).contains(NOT_LISTED) {
        found.fail("enroll", not_listed(hub, me, dialed.is_some().then_some(server)));
        return None;
    }
    let answer = crate::topology::dial::dial_and_call(&dialed?, me, sot_protocol::op::VERSION_QUERY, serde_json::json!({}), sot_topology::ssh_bridge::SSH_LOGIN_BOUND);
    let refused = (!sync.ok()).then(|| sync.last_said());
    judge(server, answer, refused.as_deref()).map_err(|step| found.step(step)).ok()
}

/// The endpoint a window here dials with no `hosts.toml` here, from the one place that says (`dial_topology`).
fn dialed(server: &str, me: &str) -> Option<String> {
    if !matches!(sot_topology::load(), Ok(None)) {
        return None;
    }
    let topo = sot_topology::dial_topology(Some(server), me).ok()??;
    sot_topology::dial_endpoints(&topo, me).into_iter().next().map(|(_, endpoint)| endpoint)
}

/// `dials` is the server the window dials all the same: a file that leaves this computer out is not taken, so a pair goes
/// on as it was.
fn not_listed(hub: &str, me: &str, dials: Option<&str>) -> String {
    let so = match dials {
        Some(server) => format!("dials '{server}' and none of that group's other computers"),
        None => "shows none of that group's computers".to_string(),
    };
    format!("the hosts.toml on '{hub}' does not list this computer ('{me}'), so the window here {so}: on '{hub}' run  sotd topology set add {me} --frontend  (the sotd of its install), then run this installer again")
}

/// `answer` is what asking the server's daemon gave; `refused` why this computer did not take the server's
/// `hosts.toml`, where it holds one or could not be asked. The line that says the daemon answered, or the step left.
fn judge(server: &str, answer: Result<serde_json::Value, String>, refused: Option<&str>) -> Result<String, String> {
    let version = answer.and_then(|v| {
        serde_json::from_value::<sot_protocol::ops::VersionQueryRes>(v).map(|r| r.daemon.app_version).map_err(|e| format!("its answer could not be read: {e}"))
    });
    match (version, refused) {
        (Ok(version), None) => Ok(format!("the daemon on '{server}' answers this computer (it runs {version})")),
        (Ok(_), Some(why)) => Err(format!("see to the hosts.toml on '{server}', which this computer could not take ({why}), then start Ship of Tools here: until then its window dials '{server}' and no other server")),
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
        let line = judge("srv", up(), None).unwrap();
        assert!(line.contains("'srv'") && line.contains("1.2.3"), "{line}");
        let step = judge("srv", Err("ssh:srv: hello reply: closed: sh: sotd: not found".into()), None).unwrap_err();
        assert!(step.starts_with("on 'srv', install Ship of Tools with --be-only") && step.contains("sotd: not found"), "{step}");
        let step = judge("srv", Ok(serde_json::json!({"error": "unknown op"})), None).unwrap_err();
        assert!(step.starts_with("on 'srv'"), "an answer that is none: {step}");
        // The daemon answers, and the server has a file this computer did not take: said, with why.
        let step = judge("srv", up(), Some("its hub is `labbox`")).unwrap_err();
        assert!(step.starts_with("see to the hosts.toml on 'srv'") && step.contains("`labbox`") && step.contains("dials 'srv'"), "{step}");
    }

    /// A server's file that leaves this computer out says what the window shows all the same: its server where it is a
    /// pair, nothing of the group where a file here names other computers.
    #[test]
    fn a_file_that_leaves_this_computer_out_is_a_failure_that_says_what_the_window_dials() {
        let judged = |dials| {
            let mut found = Found::default();
            found.fail("enroll", not_listed("srv", "laptop", dials));
            verdict::line(&found, "")
        };
        let (line, code) = judged(Some("srv"));
        assert!(code == 1 && line.contains("dials 'srv' and none of that group's other computers") && line.contains("sotd topology set add laptop --frontend"), "{line}");
        let (line, _) = judged(None);
        assert!(line.contains("shows none of that group's computers") && !line.contains("dials"), "{line}");
    }
}
