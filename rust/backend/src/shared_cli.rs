//! `sotd shared join`: reads one invitation from standard input and asks this computer's daemon to join the shared
//! workspace it names. The invitation never travels as an argument: every account on the computer can read a command's
//! arguments, and its code is a one-time secret.

use std::io::Read;
use std::time::Duration;

use serde_json::{json, Value};

pub(crate) const USAGE: &str = "usage: sotd shared join < invitation.txt
  join the shared workspace the invitation names. The invitation (sw1_...) is read from standard input, never from an
  argument: an argument is visible to every account on this computer, and the invitation's code works once.
  Paste it and end the input (Ctrl+D), or give it from a file.";

/// The invitation's text is at most 4,096 bytes; a little more is read so the decoder says why a longer one is refused.
const MAX_INPUT: u64 = 8192;
/// A join ends within 30 s in the daemon; this waits a little longer for its answer.
const WITHIN: Duration = Duration::from_secs(40);

/// Runs `sotd shared <args>`; the process's exit code.
pub(crate) fn run(args: &[String]) -> i32 {
    match join(args, std::io::stdin().lock(), ask_daemon) {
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

/// One `shared.join` to this computer's own daemon.
fn ask_daemon(text: &str) -> Result<Value, String> {
    let endpoint = sot_topology::endpoint::local_endpoint();
    let me = sot_platform::host::state_dir::host_name().unwrap_or_default();
    crate::topology::dial::dial_and_call(&endpoint, &me, sot_protocol::op::SHARED_JOIN, json!({ "invitation": text }), WITHIN)
}

#[cfg(test)]
#[path = "shared_cli_tests.rs"]
mod tests;
