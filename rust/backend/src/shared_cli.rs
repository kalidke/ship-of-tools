//! `sotd shared join`: reads one invitation from standard input and asks this computer's daemon to join the shared
//! workspace it names. The invitation never travels as an argument: every account on the computer can read a command's
//! arguments, and its code is a one-time secret.

use std::io::{IsTerminal, Read};
use std::time::Duration;

use serde_json::{json, Value};

pub(crate) const USAGE: &str = "usage: sotd shared join
  join the shared workspace the invitation names. The invitation (sw1_...) is read from standard input, never from an
  argument: an argument is visible to every account on this computer, and the invitation's code works once.
  Paste it and end the input with Ctrl+D (on Windows, Ctrl+Z and then Enter). A terminal does not show what is pasted,
  except on Windows, where the pasted text stays on the screen.";

/// The invitation's text is at most 4,096 bytes; a little more is read so the decoder says why a longer one is refused.
const MAX_INPUT: u64 = 8192;
/// A join ends within 30 s in the daemon; this waits a little longer for its answer.
const WITHIN: Duration = Duration::from_secs(40);

/// Runs `sotd shared <args>`; the process's exit code.
pub(crate) fn run(args: &[String]) -> i32 {
    let stdin = std::io::stdin();
    // A terminal shows what is typed, and a session's screen file would keep the invitation; so echo is off while it is read.
    let _quiet = (args == ["join"] && stdin.is_terminal()).then(|| {
        let quiet = NoEcho::on(0);
        eprintln!("{}", if quiet.is_some() { "Paste the invitation (it is not shown), then press Enter and Ctrl+D." } else { "Paste the invitation, then end the input (Ctrl+D; on Windows Ctrl+Z, then Enter). It stays on the screen." });
        quiet
    });
    match join(args, stdin.lock(), ask_daemon) {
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
    let endpoint = sot_topology::endpoint::local_endpoint();
    let me = sot_platform::host::state_dir::host_name().unwrap_or_default();
    crate::topology::dial::dial_and_call(&endpoint, &me, sot_protocol::op::SHARED_JOIN, json!({ "invitation": text }), WITHIN)
}

#[cfg(test)]
#[path = "shared_cli_tests.rs"]
mod tests;
