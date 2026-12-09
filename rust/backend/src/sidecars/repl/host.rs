//! How the daemon reaches a REPL's host (`../CLAUDE.md`, "The REPL host"): the birth its owner gives, and the reach.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use sot_repl_host::client::{self, Lane};
use sot_repl_host::host::{Ended, Launch, EXIT_CONTENDED};
use tokio::sync::oneshot::{self, error::TryRecvError};

/// How long a new host has to answer, from its birth: its child's display alone may take 10 s to start.
pub(crate) const HOST_START_WAIT: Duration = Duration::from_secs(15);
/// How long a live host has to answer an attach.
pub(crate) const HOST_ATTACH_WAIT: Duration = Duration::from_secs(2);

/// A host started for a launch, which the REPL's owner gives (rows: `sotd repl-host`, on Unix born by the durable
/// parent, so it outlives the daemon). It may block, so the reach calls it on a thread of its own.
pub(crate) type HostBirth = Arc<dyn Fn(&Launch) -> std::io::Result<Born> + Send + Sync>;

/// What a birth did.
pub(crate) enum Born {
    /// It started a host; the receiver has its exit code once it has exited.
    Started(oneshot::Receiver<Option<i32>>),
    /// Another host holds the folder.
    Contended,
}

/// The lane of the host serving `folder`: a live one's, else one `birth` starts for `launch`, attached within
/// `HOST_START_WAIT`. `None` when the new host ended with its child before an attach: its record says why
/// (`client::lane_end`). A host that could not start its child, or ended with no record, is an error.
pub(super) async fn reach(folder: &Path, birth: &HostBirth, launch: &Launch) -> Result<Option<Lane>> {
    std::fs::create_dir_all(folder).with_context(|| format!("the REPL's folder {}", folder.display()))?;
    if let Some(lane) = client::attach(folder, HOST_ATTACH_WAIT).await? {
        return Ok(Some(lane));
    }
    // A record left by a host that ended while no daemon was attached is said at the new child's first eval.
    let previous_end = away(client::take_ended(folder)).or_else(|| launch.previous_end.clone());
    let (start, of) = (Arc::clone(birth), Launch { previous_end, ..launch.clone() });
    let born = tokio::task::spawn_blocking(move || start(&of)).await.map_err(|e| anyhow!("the REPL host's birth: {e}"))?;
    let mut born = born.with_context(|| format!("the REPL host for {} did not start", launch.julia.display()))?;
    let deadline = tokio::time::Instant::now() + HOST_START_WAIT;
    loop {
        if let Some(lane) = client::attach(folder, HOST_ATTACH_WAIT).await? {
            return Ok(Some(lane));
        }
        if let Born::Started(exited) = &mut born {
            match exited.try_recv() {
                Err(TryRecvError::Empty) => {}
                // Another host took the folder first: its lane is dialed until the deadline.
                Ok(Some(EXIT_CONTENDED)) => born = Born::Contended,
                code => {
                    let ended: Option<Ended> = std::fs::read(folder.join("ended")).ok().and_then(|b| serde_json::from_slice(&b).ok());
                    return match ended {
                        Some(ended) if ended.cause != "spawn_failed" => Ok(None),
                        Some(ended) => Err(anyhow!("{}", ended.stderr_tail.join(" / "))),
                        None => Err(anyhow!("the REPL host ended before it answered ({:?}); the daemon's log has why", code.ok().flatten())),
                    };
                }
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(anyhow!("the REPL host did not answer within {HOST_START_WAIT:?}"));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// What the next REPL's first eval says of a host whose record no daemon read (`ended`: it ended while no daemon was
/// attached): its cause and status, and how long before this daemon read the record; nothing for an end that was asked
/// for or a start that failed, whose asker was told.
pub(super) fn away(ended: Option<Ended>) -> Option<String> {
    let ended = ended.filter(|ended| ended.cause != "asked" && ended.cause != "spawn_failed")?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let minutes = now.saturating_sub(ended.at_ms) / 60_000;
    Some(format!(
        "the REPL before this one ended while the daemon was away ({}, {}), {minutes} min before this daemon found it; \
         this is a new REPL, and nothing the old one defined or loaded is here",
        ended.cause, ended.status
    ))
}

/// Ends the host serving `folder` (`client::Lane::end`), one no handle of this daemon attached included. With nothing
/// answering, the folder's fence must be free within `REPL_RESTART_WAIT`, since a host being born holds it before it
/// answers. An error while the host is not proven ended.
pub(crate) async fn end_host(folder: &Path) -> Result<()> {
    match client::attach(folder, HOST_ATTACH_WAIT).await? {
        Some(lane) => Ok(lane.end(folder, super::REPL_RESTART_WAIT).await?),
        None if client::fence_free(folder, super::REPL_RESTART_WAIT).await => Ok(()),
        None => Err(anyhow!("the REPL host holds {} and does not answer", folder.display())),
    }
}

/// Set once this process holds the daemon lock (`server::run`): only the serving daemon's end asks whether the program at
/// its path still reaches the REPL hosts.
static SERVES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Marks this process the serving daemon, whose end asks [`program_reaches_hosts`].
pub(crate) fn mark_serving() {
    SERVES.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// How long the program at the daemon's path has to say which lane it speaks.
const PROTOCOL_WAIT: Duration = Duration::from_secs(2);

/// Asked at the serving daemon's end before its fire, while a child may still start: false when the program now at the
/// daemon's path is gone, fails `repl-host --protocol` or names another lane than this one's, as a release older than
/// the REPL hosts does, which could not reach them. True for any other process, on Windows (a host ends with its daemon
/// there), once the fire has run, and with no answer within `PROTOCOL_WAIT` or no way to ask, which is logged. The
/// question runs on a thread of its own, so a child creation stalled in the OS, which holds the spawn, costs the bound.
pub(crate) fn program_reaches_hosts() -> bool {
    if cfg!(windows) || !SERVES.load(std::sync::atomic::Ordering::SeqCst) || sot_containment::process().is_fired() {
        return true;
    }
    let (sent, answered) = std::sync::mpsc::channel();
    let asking = std::thread::Builder::new().name("sotd-protocol".into()).spawn(move || {
        let asked = crate::rows::workspace::own_sotd().and_then(|program| {
            let mut cmd = std::process::Command::new(program);
            sot_containment::process().output(cmd.args(["repl-host", "--protocol"]), PROTOCOL_WAIT)
        });
        let _ = sent.send(asked);
    });
    match asking.map(|_| answered.recv_timeout(PROTOCOL_WAIT)) {
        Ok(Ok(Ok(out))) => out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == sot_repl_host::wire::HOST.to_string(),
        Ok(Ok(Err(e))) if e.kind() == std::io::ErrorKind::NotFound => false,
        other => {
            tracing::warn!(?other, "the daemon's program did not say which REPL lane it speaks; its REPL hosts are left running");
            true
        }
    }
}

/// Ends every REPL host of this account's runtime folder (`end_all`, within its bound) and logs each, at a daemon end
/// whose program cannot reach them (Unix).
pub(crate) fn end_all_hosts() {
    #[cfg(unix)]
    {
        tracing::warn!("the daemon's program speaks no REPL lane of this daemon's: ending the REPL hosts");
        let runtime = sot_platform::host::state_dir::runtime_dir().map_err(|e| e.to_string());
        match runtime.and_then(|dir| sot_repl_host::end_all::end_all(&dir)) {
            Ok(ended) => ended.iter().for_each(|(lane, outcome)| tracing::info!(lane = %lane.display(), ?outcome, "REPL host ended")),
            Err(why) => tracing::error!(%why, "the REPL hosts were not ended"),
        }
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
pub(crate) mod tests;
