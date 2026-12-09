//! The daemon's end of a host's lane (`CLAUDE.md` beside this folder, guarantee 8): the attach, the host's end, and why
//! a lane ended.

use std::path::Path;
use std::time::Duration;

use sot_capsule::endpoint::{Endpoint, PlatformEndpoint};
use sot_platform::identity::challenge::ChallengeOutcome;
use sot_platform::identity::peer::{PeerIdentity, PeerProcess};
use sot_protocol::child_lines::ChildLines;
use tokio::io::{AsyncWriteExt, ReadHalf};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::host::Ended;
use crate::wire::{self, Hello, HostExchange};

#[cfg(unix)]
type Stream = tokio::net::UnixStream;
#[cfg(windows)]
type Stream = tokio::net::windows::named_pipe::NamedPipeClient;

/// The host's serving process, as the attach's challenge proved it.
pub type Host = <PlatformEndpoint as Endpoint>::Process;

/// How often a wait for a folder's fence looks again.
const FENCE_POLL: Duration = Duration::from_millis(20);

/// An attached lane: the host's lines, its hello, the proven host, and the writer of the daemon's lines, which writes
/// them in order on a task of its own.
pub struct Lane {
    pub lines: ChildLines<ReadHalf<Stream>>,
    pub hello: Hello,
    pub host: Host,
    writer: UnboundedSender<String>,
}

/// Why a lane ended, read from its folder once its fence is free, or not.
#[derive(Debug)]
pub enum LaneEnd {
    /// The host ended and wrote its record.
    Ended(Ended),
    /// The host ended with no record: it was killed.
    NoRecord,
    /// The fence is still held: the host lives, and another connection took its lane.
    Taken,
}

/// Dials the host of the canonical REPL folder `dir` and attaches, the challenge answered within `wait`, then `host.go`:
/// `None` when nothing listens there or nothing answers within `wait` (a host that is ending); an error when what
/// answers is not this account's host, or speaks another lane.
pub async fn attach(dir: &Path, wait: Duration) -> std::io::Result<Option<Lane>> {
    attach_at(wire::endpoint(dir)?, wait).await
}

/// [`attach`] to the lane at `endpoint`, whatever folder its host serves.
pub async fn attach_at(endpoint: std::path::PathBuf, wait: Duration) -> std::io::Result<Option<Lane>> {
    let proven = tokio::task::spawn_blocking(move || {
        let client = match sot_platform::transport::connect_own::connect_own(&endpoint) {
            Err(e) if e.is_endpoint_absent() => return Ok(None),
            connected => connected.map_err(std::io::Error::other)?,
        };
        let mut exchange = HostExchange::default();
        match PlatformEndpoint::default().challenge(&client, &mut exchange, std::time::Instant::now() + wait) {
            ChallengeOutcome::Proven(host) => Ok(exchange.hello().cloned().map(|hello| (client, hello, host))),
            ChallengeOutcome::Undetermined => Ok(None),
            ChallengeOutcome::Foreign => Err(std::io::Error::other("what answers on the REPL's lane is not proven its host")),
        }
    });
    let Some((client, hello, host)) = proven.await.map_err(std::io::Error::other)?? else {
        return Ok(None);
    };
    if hello.host != wire::HOST {
        return Err(std::io::Error::other(format!("the REPL's host speaks lane {}, which this daemon does not", hello.host)));
    }
    let (read, mut write) = tokio::io::split(stream(client)?);
    let (writer, mut queued) = unbounded_channel::<String>();
    tokio::spawn(async move {
        while let Some(line) = queued.recv().await {
            if write.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
    });
    let lane = Lane { lines: ChildLines::new(read), hello, host, writer };
    lane.send(wire::line("req", wire::GO, serde_json::json!({})));
    Ok(Some(lane))
}

#[cfg(unix)]
fn stream(client: sot_platform::transport::socket_unix::SocketClient) -> std::io::Result<Stream> {
    let socket = client.into_stream();
    socket.set_nonblocking(true)?;
    Stream::from_std(socket)
}

#[cfg(windows)]
fn stream(client: sot_platform::transport::pipe_win::PipeClient) -> std::io::Result<Stream> {
    use std::os::windows::io::IntoRawHandle;
    // SAFETY: `connect_own` opened the handle for overlapped I/O, as this constructor needs, and gives it up here.
    unsafe { Stream::from_raw_handle(client.into_handle().into_raw_handle()) }
}

impl Lane {
    /// Writes `line` to the host after every line before it; false once the lane is gone.
    pub fn send(&self, line: String) -> bool {
        self.writer.send(line + "\n").is_ok()
    }

    /// Ends the host of `dir`: `host.end`, then its fence free within `wait`; past it the proven host, re-verified, is
    /// terminated and the fence waited for `wait` more. An error while the fence is still held. A host that is this
    /// process (a test's) is never terminated.
    pub async fn end(&self, dir: &Path, wait: Duration) -> std::io::Result<()> {
        self.send(wire::line("req", wire::END, serde_json::json!({})));
        if fence_free(dir, wait).await {
            return Ok(());
        }
        if PeerIdentity::pid(&self.host) != std::process::id() && PeerProcess::reverify(&self.host)? {
            PeerProcess::terminate(&self.host)?;
        }
        match fence_free(dir, wait).await {
            true => Ok(()),
            false => Err(std::io::Error::other(format!("the REPL host still holds {} after {:?}", dir.display(), wait * 2))),
        }
    }

    /// Ends the host by its proven process, with no folder: `host.end`, then the process's death within `wait`; past it
    /// the process, re-verified, is terminated and waited for `wait` more. Its pid once it has ended; an error while it
    /// lives. The host's lines are read and dropped meanwhile. A host that is this process is never terminated.
    pub async fn end_proven(self, wait: Duration) -> std::io::Result<u32> {
        self.send(wire::line("req", wire::END, serde_json::json!({})));
        let Lane { mut lines, host, .. } = self;
        tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
        tokio::task::spawn_blocking(move || {
            let pid = PeerIdentity::pid(&host);
            if PeerProcess::wait(&host, wait)? {
                return Ok(pid);
            }
            if pid != std::process::id() && PeerProcess::reverify(&host)? {
                PeerProcess::terminate(&host)?;
            }
            match PeerProcess::wait(&host, wait)? {
                true => Ok(pid),
                false => Err(std::io::Error::other(format!("the REPL host {pid} lives {:?} after its end was asked", wait * 2))),
            }
        })
        .await
        .map_err(std::io::Error::other)?
    }
}

/// Whether the fence of `dir` is free within `wait`. Each look takes it and drops it at once, so a host that starts
/// meanwhile and meets it held exits 70; a folder whose fence cannot be opened at all is held by nobody.
pub async fn fence_free(dir: &Path, wait: Duration) -> bool {
    let (dir, deadline) = (dir.to_path_buf(), std::time::Instant::now() + wait);
    let free = tokio::task::spawn_blocking(move || {
        while let Err(sot_capsule::Error::State(_)) = sot_capsule::supervisor::fence::lock_supervisor(&dir) {
            if std::time::Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(FENCE_POLL);
        }
        true
    });
    free.await.unwrap_or(false)
}

/// The host's record in `dir`, read and removed; `None` when there is none or it cannot be read.
pub fn take_ended(dir: &Path) -> Option<Ended> {
    let path = dir.join("ended");
    let read = std::fs::read(&path).ok();
    let _ = std::fs::remove_file(&path);
    serde_json::from_slice(&read?).ok()
}

/// Why the lane of `dir`'s host ended: with the fence free within `wait`, the host's record or none; else taken.
pub async fn lane_end(dir: &Path, wait: Duration) -> LaneEnd {
    if !fence_free(dir, wait).await {
        return LaneEnd::Taken;
    }
    take_ended(dir).map_or(LaneEnd::NoRecord, LaneEnd::Ended)
}

#[cfg(all(test, unix))]
#[path = "client_tests.rs"]
mod tests;
