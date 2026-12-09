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
    let _ = std::fs::remove_file(folder.join("ended"));
    let (start, of) = (Arc::clone(birth), launch.clone());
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

#[cfg(test)]
#[path = "host_tests.rs"]
pub(crate) mod tests;
