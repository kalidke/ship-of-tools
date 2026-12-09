//! The REPL host (`CLAUDE.md` beside this folder): one process per live REPL child, which it owns from spawn to reap.
//! It ends after its child's end, its display's end or a stop: it retires the child and writes `<dir>/ended`.

use std::collections::VecDeque;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sot_containment::{Contained, Signal};
use sot_protocol::child_lines::ChildLines;
use sot_sidecar_child::child::ChildTmp;

use crate::recipe;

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

/// The host after its prologue: starts the child under `sig`, runs until `stop`, the child's end or its display's end,
/// then retires the child and writes `ended`, which it returns.
pub async fn serve(launch: Launch, sig: &'static Signal, stop: impl Future<Output = ()>) -> Ended {
    let tail = Arc::new(Mutex::new(VecDeque::new()));
    let (cause, status) = match spawn(&launch, sig).await {
        Ok((tmp, child)) => lane(tmp, child, &tail, stop).await,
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

/// The child from the recipe, with its own folder and display.
async fn spawn(launch: &Launch, sig: &'static Signal) -> std::io::Result<(ChildTmp, Contained)> {
    let load_path = recipe::load_path(&launch.shim).map_err(std::io::Error::other)?;
    let mut cmd = recipe::command(&launch.julia, &launch.project, &load_path, launch.previous_end.as_deref());
    let tmp = ChildTmp::for_user_code(sig).await?;
    tmp.apply(&mut cmd);
    let child = sig.spawn(&mut cmd)?;
    Ok((tmp, child))
}

fn keep(tail: &Mutex<VecDeque<String>>, line: String) {
    let mut tail = tail.lock().unwrap_or_else(|e| e.into_inner());
    if tail.len() == TAIL {
        tail.pop_front();
    }
    tail.push_back(line);
}

/// Runs until the host ends, then retires the child: the cause, and the child's status.
async fn lane(
    mut tmp: ChildTmp,
    mut child: Contained,
    tail: &Arc<Mutex<VecDeque<String>>>,
    stop: impl Future<Output = ()>,
) -> (&'static str, String) {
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
    let cause = tokio::select! {
        () = stop => "signal",
        () = tmp.display_ended() => "display",
        _ = child.wait_until_exited() => "died",
    };
    let status = tmp.retire(&mut child).await.map_or_else(|e| format!("not confirmed ended: {e}"), |s| s.to_string());
    let _ = tokio::time::timeout(TAIL_WAIT, stderr).await;
    (cause, status)
}

#[cfg(all(test, unix))]
#[path = "host_tests.rs"]
mod tests;
