//! The REPL host (`CLAUDE.md` beside this folder): one process per live REPL child, which it owns from spawn to reap
//! while it serves one lane. It ends after `host.end`, its child's end, its display's end or a stop: it retires the
//! child and writes `<dir>/ended`.

use std::collections::VecDeque;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sot_containment::{Contained, Signal};
use sot_protocol::child_lines::ChildLines;
use sot_sidecar_child::child::ChildTmp;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::{recipe, wire};

/// The child's last stderr lines `ended` keeps.
const TAIL: usize = 30;
/// The wait after the child's end for the rest of its stderr.
const TAIL_WAIT: Duration = Duration::from_secs(1);

/// What a host runs: its REPL folder, the row it serves, the child's julia, shim project and user project, whether it
/// outlives a daemon, and why the last child ended when nobody asked.
#[derive(Debug, Clone)]
pub struct Launch {
    pub dir: PathBuf,
    pub workspace: String,
    pub julia: PathBuf,
    pub shim: PathBuf,
    pub project: PathBuf,
    pub survives: bool,
    pub previous_end: Option<String>,
}

/// `<dir>/ended`: when, why (`asked`, `signal`, `died`, `display` or `spawn_failed`), the child's exit status as text,
/// and the child's last stderr lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ended {
    pub at_ms: u64,
    pub cause: String,
    pub status: String,
    pub stderr_tail: Vec<String>,
}

fn note(code: i32, what: std::fmt::Arguments) -> i32 {
    eprintln!("sotd repl-host: {what}");
    code
}

/// The host after its prologue: starts the child under `sig` and binds the lane, serves it until `stop`, `host.end`,
/// the child's end or its display's end, then retires the child and writes `ended`, which it returns.
pub async fn serve(launch: Launch, sig: &'static Signal, stop: impl Future<Output = ()>) -> Ended {
    let tail = Arc::new(Mutex::new(VecDeque::new()));
    let (cause, status) = match spawn(&launch, sig).await {
        Ok((tmp, child, listener)) => lane(&launch, tmp, child, listener, &tail, stop).await,
        Err(e) => {
            keep(&tail, format!("the REPL host did not start: {e}"));
            ("spawn_failed", String::new())
        }
    };
    let at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let stderr_tail = tail.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect();
    let ended = Ended { at_ms, cause: cause.into(), status, stderr_tail };
    if let Err(e) = sot_platform::host::write_durable(&launch.dir.join("ended"), &serde_json::to_vec(&ended).unwrap_or_default()) {
        note(0, format_args!("{}: ended not written: {e}", launch.workspace));
    }
    ended
}

/// The child from the recipe, with its own folder and display, then the lane's listener.
async fn spawn(launch: &Launch, sig: &'static Signal) -> std::io::Result<(ChildTmp, Contained, Listener)> {
    let load_path = recipe::load_path(&launch.shim).map_err(std::io::Error::other)?;
    let mut cmd = recipe::command(&launch.julia, &launch.project, &load_path, launch.previous_end.as_deref());
    let tmp = ChildTmp::for_user_code(sig).await?;
    tmp.apply(&mut cmd);
    let child = sig.spawn(&mut cmd)?;
    let endpoint = wire::endpoint(&launch.dir)?;
    // The runtime folder, made private here when no daemon made it first; of two hosts that race to make it, the one
    // whose make fails checks the other's.
    #[cfg(unix)]
    {
        let runtime = endpoint.parent().unwrap_or(&endpoint);
        let made = sot_platform::host::paths::secure_socket_dir(runtime);
        made.or_else(|_| sot_platform::host::paths::secure_socket_dir(runtime)).map_err(std::io::Error::other)?;
    }
    let listener = sot_platform::transport::listen_own::bind_tokio(&endpoint);
    Ok((tmp, child, listener.map_err(std::io::Error::other)?))
}

fn keep(tail: &Mutex<VecDeque<String>>, line: String) {
    let mut tail = tail.lock().unwrap_or_else(|e| e.into_inner());
    if tail.len() == TAIL {
        tail.pop_front();
    }
    tail.push_back(line);
}

/// Serves the lane until the host ends, then retires the child: the cause, and the child's status.
async fn lane(
    launch: &Launch,
    mut tmp: ChildTmp,
    mut child: Contained,
    listener: Listener,
    tail: &Arc<Mutex<VecDeque<String>>>,
    stop: impl Future<Output = ()>,
) -> (&'static str, String) {
    let (control, mut asked) = unbounded_channel::<String>();
    let to_child = to_child(child.stdin.take());
    let (err, out, tail_in) = (child.stderr.take(), child.stdout.take(), Arc::clone(tail));
    let stderr = tokio::spawn(async move {
        let mut lines = ChildLines::new(err?);
        while let Ok(Some(line)) = lines.next_line().await {
            keep(&tail_in, line);
        }
        Some(())
    });
    tokio::spawn(async move {
        let mut lines = ChildLines::new(out?);
        while let Ok(Some(_)) = lines.next_line().await {}
        Some(())
    });
    let mut connection: Option<tokio::task::JoinHandle<()>> = None;
    tokio::pin!(stop);
    let cause = loop {
        tokio::select! {
            () = &mut stop => break "signal",
            Some(op) = asked.recv() => match op.as_str() {
                wire::END => break "asked",
                _ => if let Err(e) = child.interrupt() {
                    note(0, format_args!("{}: interrupt not sent: {e}", launch.workspace));
                },
            },
            stream = accept(&listener) => match stream {
                // One connection at a time: a new one closes the old.
                Ok(stream) => if let Some(old) = connection.replace(tokio::spawn(read_lane(stream, control.clone(), to_child.clone()))) {
                    old.abort();
                },
                Err(_) => tokio::time::sleep(sot_platform::transport::accept_policy::ACCEPT_SLEEP).await,
            },
            () = tmp.display_ended() => break "display",
            _ = child.wait_until_exited() => break "died",
        }
    };
    connection.inspect(tokio::task::JoinHandle::abort);
    let status = tmp.retire(&mut child).await.map_or_else(|e| format!("not confirmed ended: {e}"), |s| s.to_string());
    let _ = tokio::time::timeout(TAIL_WAIT, stderr).await;
    (cause, status)
}

/// The child's stdin, written in order by a task of its own, so reading the lane never waits behind the child.
fn to_child(stdin: Option<tokio::process::ChildStdin>) -> UnboundedSender<String> {
    let (tx, mut rx) = unbounded_channel::<String>();
    if let Some(mut stdin) = stdin {
        tokio::spawn(async move {
            while let Some(line) = rx.recv().await {
                if stdin.write_all(format!("{line}\n").as_bytes()).await.is_err() {
                    break;
                }
            }
        });
    }
    tx
}

/// One connection's lines: `host.end` and `host.interrupt` go to the host, another `host.` line is ignored, and every
/// other line goes to the child as it is.
async fn read_lane(stream: impl AsyncRead + AsyncWrite + Send, host: UnboundedSender<String>, child: UnboundedSender<String>) {
    #[derive(Deserialize)]
    struct Head {
        #[serde(default)]
        op: String,
    }
    let mut lines = ChildLines::new(tokio::io::split(stream).0);
    while let Ok(Some(line)) = lines.next_line().await {
        let op = serde_json::from_str::<Head>(&line).map(|head| head.op).unwrap_or_default();
        let _ = match op.as_str() {
            wire::END | wire::INTERRUPT => host.send(op),
            op if op.starts_with("host.") => Ok(()),
            _ => child.send(line),
        };
    }
}

#[cfg(unix)]
type Listener = tokio::net::UnixListener;
#[cfg(windows)]
type Listener = sot_platform::transport::listen_own::TokioPipeListener;

/// One connection of this account (on Unix the peer is checked before a byte is read).
#[cfg(unix)]
async fn accept(listener: &Listener) -> std::io::Result<tokio::net::UnixStream> {
    #[allow(clippy::disallowed_methods, reason = "listener: REPL host lane: the peer's account is checked at accept")]
    let (stream, _) = listener.accept().await?;
    sot_platform::transport::listen_own::admit(&stream, sot_platform::host::state_dir::current_uid()).map_err(std::io::Error::other)?;
    Ok(stream)
}

#[cfg(windows)]
async fn accept(listener: &Listener) -> std::io::Result<impl AsyncRead + AsyncWrite + Send + 'static> {
    listener.accept().await
}

#[cfg(all(test, unix))]
#[path = "host_tests.rs"]
mod tests;
