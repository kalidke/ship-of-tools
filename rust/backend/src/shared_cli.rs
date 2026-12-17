//! `sotd shared join`: reads one invitation from standard input and asks this computer's daemon to join the shared
//! workspace it names. The invitation never travels as an argument: every account on the computer can read a command's
//! arguments, and its code is a one-time secret. `sotd shared node` and `sotd shared invite` ask the same daemon to make
//! a node, and to make an invitation and print its string, which is the one thing they print besides a node's id.

use std::io::{IsTerminal, Read};
use std::time::Duration;

use serde_json::{json, Value};
use sot_protocol::op;

pub(crate) const USAGE: &str = "usage: sotd shared join
  join the shared workspace the invitation names. The invitation (sw1_...) is read from standard input, never from an
  argument: an argument is visible to every account on this computer, and the invitation's code works once.
  Paste it and end the input with Ctrl+D (on Windows, Ctrl+Z and then Enter). A terminal does not show what is pasted,
  except on Windows, where the pasted text stays on the screen.
usage: sotd shared node <type> <name>
  make a node (a project, a paper, an instrument) in the joined workspace and print its id. Making one needs the right
  to change the workspace itself; a right on a project is not that.
usage: sotd shared invite <node> <level> <name> [<days>]
  make an invitation to a node and print its string, which you give to the person. <node> is a node's id, or its name when
  exactly one active node you see has it; <level> is see, change or manage; <name> is the person's name; <days> is 1 to 30,
  7 when left out. The string works once and is shown only here: make another if it is lost.";

/// The invitation's text is at most 4,096 bytes; a little more is read so the decoder says why a longer one is refused.
const MAX_INPUT: u64 = 8192;
/// A join ends within 30 s in the daemon, and a node or an invitation within the name's lookup, the queue and the wait
/// (42 s); this waits 6 s longer, so the daemon's own words are not lost.
const WITHIN: Duration = Duration::from_secs(crate::shared_service::MAKE_WITHIN.as_secs() + 3 * crate::shared_service::STORE_WAIT.as_secs());

/// Runs `sotd shared <args>`; the process's exit code.
pub(crate) fn run(args: &[String]) -> i32 {
    let stdin = std::io::stdin();
    // A terminal shows what is typed, and a session's screen file would keep the invitation; so echo is off while it is read.
    let _quiet = (args == ["join"] && stdin.is_terminal()).then(|| {
        let quiet = NoEcho::on(0);
        eprintln!("{}", if quiet.is_some() { "Paste the invitation (it is not shown), then press Enter and Ctrl+D." } else { "Paste the invitation, then end the input (Ctrl+D; on Windows Ctrl+Z, then Enter). It stays on the screen." });
        quiet
    });
    let done = match args.first().map(String::as_str) {
        Some("node" | "invite") => make(args, ask_make),
        _ => join(args, stdin.lock(), ask_daemon),
    };
    match done {
        Ok(said) => {
            println!("{said}");
            0
        }
        Err((code, words)) => {
            eprintln!("{words}");
            code
        }
    }
}

/// The command with its input and its way of asking the daemon given: the line it prints, or the exit code and words.
fn join(args: &[String], input: impl Read, ask: impl FnOnce(&str) -> Result<Value, String>) -> Result<String, (i32, String)> {
    match args {
        [verb] if verb == "join" => {}
        [verb, _, ..] if verb == "join" => {
            return Err((2, "sotd shared join takes no arguments: give the invitation on standard input, since an argument is visible to every account on this computer and the invitation's code works once".into()));
        }
        _ => return Err((2, USAGE.into())),
    }
    let mut text = String::new();
    input.take(MAX_INPUT).read_to_string(&mut text).map_err(|e| (1, format!("sotd shared join: the invitation could not be read from standard input: {e}")))?;
    if text.trim().is_empty() {
        return Err((2, format!("sotd shared join: no invitation on standard input\n{USAGE}")));
    }
    let answer = ask(&text).map_err(|e| (1, format!("sotd shared join: the daemon did not answer: {e}")))?;
    match (answer.get("workspace").and_then(Value::as_str), answer.get("member").and_then(Value::as_str)) {
        (Some(workspace), Some(member)) => Ok(format!("joined the shared workspace {workspace} as member {member}")),
        _ => Err((1, format!("sotd shared join: {}", answer.get("error").and_then(Value::as_str).unwrap_or("the daemon's answer holds neither a workspace nor a refusal")))),
    }
}

/// `sotd shared node` and `sotd shared invite`, with the way of asking the daemon given: what they print (a node's id, or an
/// invitation's string), or the exit code and words.
fn make(args: &[String], ask: impl FnOnce(&str, Value) -> Result<Value, String>) -> Result<String, (i32, String)> {
    let (verb, payload, field) = match args {
        [verb, kind, name] if verb == "node" => (op::SHARED_NODE, json!({ "type": kind, "name": name }), "node"),
        [verb, node, level, name] if verb == "invite" => (op::SHARED_INVITE, json!({ "node": node, "level": level, "name": name }), "invitation"),
        [verb, node, level, name, days] if verb == "invite" => {
            let days = days.parse::<u32>().map_err(|_| (2, format!("sotd shared invite: the days are a whole number, not {days:?}\n{USAGE}")))?;
            (op::SHARED_INVITE, json!({ "node": node, "level": level, "name": name, "days": days }), "invitation")
        }
        _ => return Err((2, USAGE.into())),
    };
    let command = format!("sotd shared {}", args[0]);
    // A change that was queued is sent whether or not the command hears of it: say so, with the daemon's own sentence.
    let may = match field {
        "node" => "the node may still be made, so look at `sotd status` before making it again",
        _ => crate::shared_service::UNCONFIRMED_INVITATION,
    };
    let answer = ask(verb, payload).map_err(|e| (1, format!("{command}: the daemon did not answer: {e}; {may}")))?;
    match answer.get(field).and_then(Value::as_str) {
        Some(made) => Ok(made.to_string()),
        None => Err((1, format!("{command}: {}", answer.get("error").and_then(Value::as_str).unwrap_or("the daemon's answer holds neither the result nor a refusal")))),
    }
}

/// A terminal with its echo off for as long as this lives: the invitation's code works once, and what a terminal shows
/// is kept by the screen, and by a session's bounded screen file. Unix only; a Windows console shows what is pasted.
#[cfg(unix)]
struct NoEcho {
    fd: i32,
    saved: libc::termios,
}

#[cfg(unix)]
impl NoEcho {
    /// `fd`'s terminal without echo, or `None` when `fd` is no terminal or refuses the change.
    fn on(fd: i32) -> Option<NoEcho> {
        // SAFETY: `tcgetattr` fills the zeroed `termios` it is given for the descriptor `fd`, and `tcsetattr` only reads
        // the one it is given; neither keeps a pointer.
        unsafe {
            let mut now: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(fd, &mut now) != 0 {
                return None;
            }
            let saved = now;
            now.c_lflag &= !libc::ECHO;
            (libc::tcsetattr(fd, libc::TCSANOW, &now) == 0).then_some(NoEcho { fd, saved })
        }
    }
}

#[cfg(unix)]
impl Drop for NoEcho {
    fn drop(&mut self) {
        // SAFETY: `tcsetattr` reads the `termios` it is given and keeps no pointer.
        unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &self.saved) };
    }
}

/// Windows: the console shows what is pasted; the limit is told on the screen and in the contract.
#[cfg(not(unix))]
struct NoEcho;

#[cfg(not(unix))]
impl NoEcho {
    fn on(_fd: i32) -> Option<NoEcho> {
        None
    }
}

/// One `shared.join` to this computer's own daemon.
fn ask_daemon(text: &str) -> Result<Value, String> {
    ask_make(op::SHARED_JOIN, json!({ "invitation": text }))
}

/// One request to this computer's own daemon.
fn ask_make(verb: &str, payload: Value) -> Result<Value, String> {
    let endpoint = sot_topology::endpoint::local_endpoint();
    let me = sot_platform::host::state_dir::host_name().unwrap_or_default();
    crate::topology::dial::dial_and_call(&endpoint, &me, verb, payload, WITHIN)
}

#[cfg(test)]
#[path = "shared_cli_tests.rs"]
mod tests;
