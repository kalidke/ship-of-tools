//! `sotd repl-host --protocol` and `sotd repl-host end-all` (`CLAUDE.md` beside this folder, guarantee 9): the lane a
//! program speaks, and the end of every host of this account's runtime folder, for a move to a program that cannot reach
//! them.

#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

/// How long each host has to answer the attach's challenge.
#[cfg(unix)]
const ATTACH_WAIT: Duration = Duration::from_secs(2);

/// How long a host has to end once asked, and again once terminated.
#[cfg(unix)]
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

/// `sotd repl-host end-all`: ends every host whose lane is in this account's runtime folder, one line for each; exit 0
/// when none is left that answered, 1 otherwise or when the folder cannot be read.
pub fn run() -> i32 {
    #[cfg(unix)]
    {
        let outcome = sot_platform::host::state_dir::runtime_dir().map_err(|e| e.to_string()).and_then(|dir| end_all(&dir));
        let Ok(ended) = outcome.map_err(|why| eprintln!("sotd repl-host end-all: {why}")) else {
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
    #[cfg(not(unix))]
    {
        eprintln!("sotd repl-host end-all: a REPL host on Windows ends with its daemon");
        1
    }
}

/// Ends every host whose lane (`repl-*.sock`) is in `runtime`, all at once, within [`WITHIN`], on a thread and runtime of
/// its own, so a caller with a stalled runtime or none can call it. An error when the folder cannot be read.
#[cfg(unix)]
pub fn end_all(runtime: &Path) -> Result<Vec<Outcome>, String> {
    let lanes = match std::fs::read_dir(runtime) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        read => read.map_err(|e| format!("{}: {e}", runtime.display()))?,
    };
    let mut lanes: Vec<PathBuf> = lanes
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("repl-") && n.ends_with(".sock")))
        .collect();
    lanes.sort();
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

#[cfg(unix)]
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
