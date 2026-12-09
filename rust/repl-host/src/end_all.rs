//! `sotd repl-host --protocol` and `sotd repl-host end-all` (`CLAUDE.md` beside this folder, guarantee 9): the lane a
//! program speaks, and the end of every host of this account, for a move to a program that cannot reach them.

use std::path::PathBuf;
use std::time::Duration;

/// How long each host has to answer the attach's challenge.
const ATTACH_WAIT: Duration = Duration::from_secs(2);

/// How long a host has to end once asked, and again once terminated.
const END_WAIT: Duration = Duration::from_secs(4);

/// The bound of [`end_all`]: every host's attach and end, run together, with a second to spare.
pub const WITHIN: Duration = Duration::from_secs(11);

/// One lane's outcome: its endpoint, and the pid of the host that ended, `None` when no host answered there, or why the
/// host was not ended.
pub type Outcome = (PathBuf, Result<Option<u32>, String>);

/// `sotd repl-host --protocol`: prints the lane's integer, exit 0.
pub fn protocol() -> i32 {
    println!("{}", crate::wire::HOST);
    0
}

/// `sotd repl-host end-all`: ends every host of this account ([`lanes`]), one line for each; exit 0 when none is left
/// that answered, 1 otherwise or when the lanes cannot be listed.
pub fn run() -> i32 {
    let Ok(ended) = end_all().map_err(|why| eprintln!("sotd repl-host end-all: {why}")) else {
        return 1;
    };
    for (lane, outcome) in &ended {
        match outcome {
            Ok(Some(pid)) => println!("ended the REPL host {pid} of {}", lane.display()),
            Ok(None) => println!("no REPL host answers on {}", lane.display()),
            Err(why) => println!("did not end the REPL host of {}: {why}", lane.display()),
        }
    }
    i32::from(ended.iter().any(|(_, outcome)| outcome.is_err()))
}

/// The lanes a host of this account may answer on, sorted: on Unix each `repl-*.sock` of the runtime folder; on Windows
/// the pipe of each row's REPL folder in the state folder (`workspaces/<row>/repl`), since a pipe's name says nothing of
/// its owner. None when the folder is not there; an error when it cannot be read.
pub fn lanes() -> Result<Vec<PathBuf>, String> {
    #[cfg(unix)]
    {
        let runtime = sot_platform::host::state_dir::runtime_dir().map_err(|e| e.to_string())?;
        let named = |path: &PathBuf| path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("repl-") && n.ends_with(".sock"));
        Ok(listed(&runtime)?.into_iter().filter(named).collect())
    }
    #[cfg(windows)]
    {
        let rows = sot_platform::host::state_dir::sot_state_dir().ok_or("no state folder")?.join("workspaces");
        let folders = listed(&rows)?.into_iter().map(|row| row.join("repl")).filter(|folder| folder.is_dir());
        folders.map(|folder| crate::wire::endpoint(&folder).map_err(|e| e.to_string())).collect()
    }
}

/// The entries of `folder`, sorted; none when it is not there.
fn listed(folder: &std::path::Path) -> Result<Vec<PathBuf>, String> {
    let entries = match std::fs::read_dir(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        read => read.map_err(|e| format!("{}: {e}", folder.display()))?,
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    entries.sort();
    Ok(entries)
}

/// Ends every host of [`lanes`], all at once, within [`WITHIN`], on a thread and runtime of its own, so a caller with a
/// stalled runtime or none can call it. An error when the lanes cannot be listed.
pub fn end_all() -> Result<Vec<Outcome>, String> {
    let lanes = lanes()?;
    let (sent, done) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("repl-end-all".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
            let _ = sent.send(runtime.map_err(|e| e.to_string()).map(|rt| rt.block_on(end_each(lanes))));
        })
        .map_err(|e| e.to_string())?;
    done.recv_timeout(WITHIN).map_err(|_| format!("the hosts' ends took over {WITHIN:?}"))?
}

async fn end_each(lanes: Vec<PathBuf>) -> Vec<Outcome> {
    let end = |lane: PathBuf| async move {
        match crate::client::attach_at(lane, ATTACH_WAIT).await.map_err(|e| e.to_string())? {
            Some(attached) => attached.end_proven(END_WAIT).await.map(Some).map_err(|e| e.to_string()),
            None => Ok(None),
        }
    };
    let ends: Vec<_> = lanes.into_iter().map(|lane| (lane.clone(), tokio::spawn(end(lane)))).collect();
    let mut ended = Vec::new();
    for (lane, end) in ends {
        ended.push((lane, end.await.unwrap_or_else(|e| Err(e.to_string()))));
    }
    ended
}
