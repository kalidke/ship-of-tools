// ancestors.rs — `sotd ancestors [--from <pid>]`: the ancestors of process
// <pid> (default: this one), parent first, one line each:
// `<pid>\t<exe file name>\t<full command line>`. Windows only. The agent-layer
// check (`comm::identity::layers`) walks the same snapshot in process, joined to
// the Git Bash process table its wrapper passes; this subcommand shows the
// native walk alone, from a process a person or a test names. The command line is what tells
// `node <agent script>` from any other node; one that cannot be read is
// printed empty. A TAB inside a command line is printed raw (the pid and the
// exe end at the first two TABs); a newline and a return are printed as \x1c
// and \x1b, never a space.
//
// One Toolhelp snapshot, then a walk upward from
// the start process's parent. The snapshot keeps a parent pid after the parent has exited, and Windows reuses
// pids, so the walk stops where the chain stops being one, and that place is the
// top: a pid missing from the snapshot, pid 0 or 4 (System), a process whose
// record cannot be opened, one created after its child (a reused pid: the real
// parent has exited, the twin of reparenting to pid 1). Only a chain that goes on past 64
// lines is cut short: it ends with the line `!truncated` and exit 3, and the
// caller must not take what it has read for the whole chain.

/// The usage line, printed on a bad argument and for `--help`.
pub(crate) const USAGE: &str = "usage: sotd ancestors [--from <pid>]";
/// The most lines a walk prints.
const MAX_LINES: usize = 64;

/// What the walk does at one candidate parent.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Step {
    /// The candidate is not part of the chain: the walk is complete.
    Top,
    /// Print the candidate and go on from its parent; its creation time is the
    /// bound for the next one.
    Next(u64),
    /// The chain goes on past the cap.
    Truncated,
}

/// The walk's decision at candidate `pid`, after `printed` lines: `in_snapshot`
/// is whether the snapshot lists it, `created` its creation time (`None` when
/// its record cannot be opened or read), `child_created` its child's.
#[cfg_attr(not(windows), allow(dead_code))]
fn step(pid: u32, printed: usize, in_snapshot: bool, created: Option<u64>, child_created: u64) -> Step {
    if pid == 0 || pid == 4 || !in_snapshot {
        return Step::Top;
    }
    match created {
        Some(c) if c <= child_created => {
            if printed >= MAX_LINES {
                Step::Truncated
            } else {
                Step::Next(c)
            }
        }
        _ => Step::Top,
    }
}

/// A command line as it is printed on one `<exe>\t<command line>` line. A TAB
/// stays raw: the exe ends at the first TAB and the reader takes the rest, an
/// unquoted TAB being an argument separator. A newline would end the line and a
/// space would make two command lines that differ only by one equal, so a
/// newline and a return each have their own byte: \x1c and \x1b.
#[cfg_attr(not(windows), allow(dead_code))]
fn encode_command_line(text: &str) -> String {
    text.replace('\n', "\u{1c}").replace('\r', "\u{1b}")
}

/// `--from <pid>`, the process whose ancestors are printed, or `None` for this
/// one; any other arguments are a usage error.
fn parse_from(args: &[String]) -> Result<Option<u32>, String> {
    match args {
        [] => Ok(None),
        [flag, pid] if flag == "--from" => pid
            .parse()
            .map(Some)
            .map_err(|_| format!("--from takes a process id, not {pid:?}")),
        _ => Err(USAGE.to_string()),
    }
}

/// One printed line: the pid, the exe, then the command line, which alone may
/// hold a TAB.
#[cfg_attr(not(windows), allow(dead_code))]
fn line(pid: u32, exe: &str, cl: &str) -> String {
    format!("{pid}\t{exe}\t{cl}")
}

/// Runs the subcommand with the arguments after `ancestors` and returns its
/// exit status: 0 when the walk reached the top (no line at all when the start
/// process's parent is already the top), 3 when it was truncated, 1 when the
/// snapshot or the start process's record cannot be read, 2 for any other
/// arguments or off Windows.
pub fn run(args: &[String]) -> i32 {
    let from = match parse_from(args) {
        Ok(from) => from,
        Err(e) => {
            eprintln!("sotd ancestors: {e}");
            return 2;
        }
    };
    #[cfg(windows)]
    {
        win::run(from)
    }
    #[cfg(not(windows))]
    {
        let _ = from;
        eprintln!("sotd ancestors: Windows only");
        2
    }
}

/// The native snapshot and one process's creation time and command line, for the agent-layer walk.
#[cfg(windows)]
pub(crate) use win::{info, snapshot};

#[cfg(windows)]
mod win {
    use super::{encode_command_line, line, step, Step};
    pub(crate) use sot_platform::host::process_table::snapshot;
    use sot_platform::host::process_table::details;

    /// A process's creation time and full command line, from one handle, or `None` when its record cannot be opened or
    /// its creation time read (the caller then treats it as the top). The command line is `None` when it cannot be
    /// read.
    pub(crate) fn info(pid: u32) -> Option<(u64, Option<String>)> {
        let read = details(pid)?;
        Some((read.created, read.command_line.map(|text| encode_command_line(&text))))
    }

    pub fn run(from: Option<u32>) -> i32 {
        let Some(procs) = snapshot() else { return 1 };
        let start = from.unwrap_or_else(std::process::id);
        let Some((mut child_created, _)) = info(start) else { return 1 };
        let Some(mut pid) = procs.get(&start).map(|p| p.0) else { return 1 };
        let mut printed = 0;
        let mut truncated = false;
        loop {
            let entry = procs.get(&pid);
            let found = info(pid);
            let created = found.as_ref().map(|f| f.0);
            match step(pid, printed, entry.is_some(), created, child_created) {
                Step::Top => break,
                Step::Truncated => {
                    truncated = true;
                    break;
                }
                Step::Next(c) => {
                    child_created = c;
                    let Some((parent, exe)) = entry else { break };
                    let cl = found.and_then(|f| f.1).unwrap_or_default();
                    println!("{}", line(pid, exe, &cl));
                    printed += 1;
                    pid = *parent;
                }
            }
        }
        if truncated {
            println!("!truncated");
            3
        } else {
            0
        }
    }
}

#[cfg(test)]
#[path = "ancestors_tests.rs"]
mod tests;
