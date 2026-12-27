//! `sotd work-state <verb> --handle <h> [--origin user|machine] [--text] [--lock-wait <secs>]`: one work-state write
//! for a session, the way `comm-status.sh` reaches [`super::write_event`]. The text, when `--text` is given, is read from
//! standard input, never from an argument: free text may start with `/`, which Git Bash rewrites in a native program's
//! argv. Exit 0 when written or when there is nothing to write (no entry, a tick with no turn); 1 when the registry
//! could not be locked, read or written, with one FAILED line on stderr; 2 for a refused stamp (a question or a wait
//! with no text, a question that owes a decision page and names none, `question::page_owed`, or a wait whose line
//! addresses the session's person, `question::addresses_person`, each with its reason on stderr) or a bad argument.
//! `answered` ends the question whose text `--text` gives and no other; without a text it ends nothing. `--page-nudged` lets that question or wait through: the Stop hook passes it once it has nudged the session, and on a turn a
//! person typed that ends with a visible reply, which it may not nudge, so a closing line is never left unstamped. `--machine-turn` with a machine `prompt` says the running turn is a machine's
//! whatever the floor read ([`super::Event::MachineTurn`]); a plain machine `prompt` leaves a person's floor. `comm-status.sh` keeps its own identity, gate and markers.
//! Exit 3 tells the hook to leave the dialog marker alone when the turn check declined its write.
//!
//! `sotd work-state question` writes nothing: it prints as JSON what the card makes of the question line on standard input.

use std::io::Read;
use std::time::Duration;

use super::{codex_turn, write_hook_event, Declaration, Event, Origin, StampError, Stamped};
use crate::comm::registry::registry::EditError;

pub(crate) const USAGE: &str = "usage: sotd work-state <prompt|answered|stop|interrupt|dialog|resumed|tick|working|idle|blocked|waiting|done> \
--handle <h> [--origin user|machine] [--text] [--lock-wait <secs>] [--page-nudged] [--machine-turn]\n       sotd work-state question < <line>";

/// The registry lock's wait when `--lock-wait` is not given: `comm-lib.sh`'s `SOT_LOCK_WAIT_SECS`.
const LOCK_WAIT: Duration = Duration::from_secs(10);

/// The event `verb` names, with `text` (`None`: the verb was given no text).
fn event_for(verb: &str, origin: Origin, text: Option<String>) -> Option<Event> {
    let declare = |d| Some(Event::Declare(d, text.clone()));
    match verb {
        "prompt" => Some(Event::Prompt(origin)),
        "answered" => Some(Event::Answered(text.clone().unwrap_or_default())),
        "stop" => Some(Event::Stop),
        "interrupt" => Some(Event::Interrupt),
        "dialog" => Some(Event::Dialog(text.clone().unwrap_or_default())),
        "resumed" => Some(Event::Resumed),
        "tick" => Some(Event::Tick),
        "working" => declare(Declaration::Working),
        "idle" => declare(Declaration::Idle),
        "blocked" => declare(Declaration::Blocked),
        "waiting" => declare(Declaration::Waiting),
        "done" => declare(Declaration::Done),
        _ => None,
    }
}

/// The parsed command line: the event (`--machine-turn` turns a machine prompt into [`Event::MachineTurn`]), the handle, the
/// lock's wait and `--page-nudged`; `Err` is the line to print.
fn parse(args: &[String], read_text: impl FnOnce() -> std::io::Result<String>) -> Result<(Event, String, Duration, bool), String> {
    let mut it = args.iter();
    let verb = it.next().ok_or("no verb")?.clone();
    let (mut handle, mut origin, mut want_text, mut lock_wait, mut nudged) = (None, Origin::Machine, false, LOCK_WAIT, false);
    let mut machine_turn = false;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--page-nudged" => nudged = true,
            "--machine-turn" => machine_turn = true,
            "--handle" => handle = Some(it.next().ok_or("--handle needs a value")?.clone()),
            "--origin" => {
                origin = match it.next().map(String::as_str) {
                    Some("user") => Origin::User,
                    Some("machine") => Origin::Machine,
                    _ => return Err("--origin is user or machine".into()),
                }
            }
            "--text" => want_text = true,
            "--lock-wait" => {
                let secs: u64 = it.next().and_then(|v| v.parse().ok()).ok_or("--lock-wait needs whole seconds")?;
                lock_wait = Duration::from_secs(secs);
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    let handle = handle.filter(|h| !h.is_empty()).ok_or("--handle is required")?;
    let text = if want_text { Some(read_text().map_err(|e| format!("the text could not be read: {e}"))?) } else { None };
    let mut event = event_for(&verb, origin, text).ok_or_else(|| format!("unknown verb {verb:?}"))?;
    if machine_turn {
        if !matches!(event, Event::Prompt(Origin::Machine)) {
            return Err("--machine-turn goes with a machine prompt".into());
        }
        event = Event::MachineTurn;
    }
    Ok((event, handle, lock_wait, nudged))
}

/// Why this stamp is refused for a decision page it owes, as the line to print, or `None`.
fn page_refusal(event: &Event, nudged: bool) -> Option<String> {
    let Event::Declare(Declaration::Blocked, Some(text)) = event else { return None };
    let why = (!nudged).then(|| super::question::page_owed(text)).flatten()?;
    Some(format!("comm-status.sh: blocked refused: {why}. Make the page with /decision-page first, then stamp again \
        with Page: <its absolute path> on the line -- stamp discarded"))
}

/// Why this wait is refused, as the line to print, or `None`: a wait whose line addresses the session's person is not a
/// wait on a job or a session; the words say what a wait names and that a decision that parks work is raised by ending the turn with a
/// question line, never to stamp blocked from the wait.
fn wait_refusal(event: &Event, nudged: bool) -> Option<String> {
    let Event::Declare(Declaration::Waiting, Some(text)) = event else { return None };
    let word = (!nudged).then(|| super::question::addresses_person(text)).flatten()?;
    Some(format!("comm-status.sh: waiting refused: the line addresses its person (\"{word}\"). A wait names the job or the \
        session you wait on; a decision that parks work is raised by ending the turn with a question line that has Options: and Recommend \
        -- stamp discarded"))
}

/// What the card makes of a question line: its question, answers, recommendation and page, and what the person ticks first.
fn question_json(line: &str) -> serde_json::Value {
    let p = super::question::parts(line);
    serde_json::json!({"irreversible": super::question::caution(&p.question), "question": p.question, "options": p.options,
        "recommend": p.recommend, "page": p.page})
}

/// Runs the command; the process's exit code.
pub(crate) fn run(args: &[String]) -> i32 {
    if args == ["question"] {
        let mut line = String::new();
        return match std::io::stdin().read_to_string(&mut line) {
            Ok(_) => { println!("{}", question_json(&line)); 0 }
            Err(e) => { eprintln!("sotd work-state: the line could not be read: {e}"); 1 }
        };
    }
    let (event, handle, lock_wait, nudged) = match parse(args, || {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map(|_| s)
    }) {
        Ok(p) => p,
        Err(why) => {
            eprintln!("sotd work-state: {why}\n{USAGE}");
            return 2;
        }
    };
    if let Some(line) = page_refusal(&event, nudged).or_else(|| wait_refusal(&event, nudged)) {
        eprintln!("{line}");
        return 2;
    }
    let turn = std::env::var("SOT_CODEX_TURN").ok().and_then(|s| codex_turn(&s));
    let root_prompt = matches!(event, Event::Prompt(_)) && std::env::var("SOT_CODEX_PROMPT").as_deref() == Ok("1");
    match write_hook_event(&handle, &event, lock_wait, turn.as_ref(), root_prompt) {
        Ok(Stamped::OtherTurn) => 3,
        Ok(Stamped::NoEntry) if event == Event::Interrupt => 3,
        Ok(_) => 0,
        Err(StampError::Refused) => 2,
        Err(StampError::Registry(e)) => {
            eprintln!(
                "{}",
                match e {
                    EditError::Locked(line) => line,
                    EditError::NoHome => "FAILED: no comm home (SOT_COMM_HOME, HOME); stamp discarded".to_string(),
                    EditError::Unreadable(_) => "FAILED: the registry could not be read; stamp discarded".to_string(),
                    EditError::Unwritten => "FAILED: the registry could not be written; stamp discarded".to_string(),
                }
            );
            1
        }
    }
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
