use std::cell::{Cell, RefCell};

use super::*;

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

/// A command run on `input`, with the daemon answering `answer`; whether the daemon was asked comes back with the result.
fn run_with(args: &[&str], input: &str, answer: Result<Value, String>) -> (Result<String, (i32, String)>, Option<String>) {
    let asked = Cell::new(None);
    let result = join(&words(args), input.as_bytes(), |text| {
        asked.set(Some(text.to_string()));
        answer
    });
    (result, asked.take())
}

#[test]
fn an_invitation_given_as_an_argument_is_refused_and_nothing_is_sent() {
    let secret = "sw1_secretsecretsecret";
    let (result, asked) = run_with(&["join", secret], "", Ok(json!({})));
    let Err((code, said)) = result else { panic!("an argument was accepted") };
    assert_eq!((code, asked), (2, None));
    assert!(said.contains("standard input") && !said.contains(secret), "{said}");
    // The same with input on standard input: the argument still decides.
    assert_eq!(run_with(&["join", secret], secret, Ok(json!({}))).1, None);
    assert_eq!(run_with(&[], secret, Ok(json!({}))).1, None);
    assert_eq!(run_with(&["leave"], secret, Ok(json!({}))).1, None);
}

#[test]
fn the_invitation_is_read_from_standard_input_and_the_daemons_answer_is_printed() {
    let (result, asked) = run_with(&["join"], "sw1_abc\n", Ok(json!({ "ok": true, "workspace": "w", "member": "m" })));
    assert_eq!((result, asked.as_deref()), (Ok("joined the shared workspace w as member m".to_string()), Some("sw1_abc\n")));
    let (result, _) = run_with(&["join"], "sw1_abc", Ok(json!({ "error": "this daemon has joined the shared workspace x" })));
    assert_eq!(result, Err((1, "sotd shared join: this daemon has joined the shared workspace x".to_string())));
    let (result, _) = run_with(&["join"], "sw1_abc", Err("no daemon".into()));
    assert_eq!(result, Err((1, "sotd shared join: the daemon did not answer: no daemon".to_string())));
    let (result, asked) = run_with(&["join"], "  \n", Ok(json!({})));
    assert!(matches!(result, Err((2, _))) && asked.is_none(), "an empty input asks nothing");
}

#[cfg(unix)]
#[test]
fn echo_is_off_while_a_terminal_is_read_and_restored_after() {
    use std::os::fd::AsRawFd;
    let size = libc::winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 };
    let (_master, slave) = sot_platform::host::fd::openpty_cloexec(&size).unwrap();
    let echo = |fd: i32| {
        // SAFETY: `tcgetattr` fills the zeroed `termios` for a terminal this test holds open.
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        assert_eq!(unsafe { libc::tcgetattr(fd, &mut t) }, 0);
        t.c_lflag & libc::ECHO != 0
    };
    let fd = slave.as_raw_fd();
    assert!(echo(fd), "a new terminal echoes");
    let quiet = NoEcho::on(fd).expect("a terminal");
    assert!(!echo(fd), "echo is off");
    drop(quiet);
    assert!(echo(fd), "echo is back");
    let (read, _write) = sot_platform::host::fd::pipe_cloexec(["test read", "test write"], false).unwrap();
    assert!(NoEcho::on(read.as_raw_fd()).is_none(), "a pipe is no terminal");
}

#[test]
fn the_usage_keeps_the_invitation_out_of_files_and_names_the_end_of_input_on_both_systems() {
    assert!(!USAGE.contains("invitation.txt") && !USAGE.contains("from a file"), "{USAGE}");
    assert!(USAGE.contains("Ctrl+D") && USAGE.contains("Ctrl+Z"), "{USAGE}");
}

/// A `node` or `invite` command with the daemon answering `answer`; the op and payload it asked come back.
fn made(args: &[&str], answer: Result<Value, String>) -> (Result<String, (i32, String)>, Option<(String, Value)>) {
    let asked = RefCell::new(None);
    let result = make(&words(args), |verb, payload| {
        *asked.borrow_mut() = Some((verb.to_string(), payload));
        answer
    });
    (result, asked.take())
}

#[test]
fn node_and_invite_ask_the_daemon_and_print_the_id_or_the_string_alone() {
    let (result, asked) = made(&["node", "project", "Drift study"], Ok(json!({ "ok": true, "node": "n1" })));
    assert_eq!((result, asked), (Ok("n1".to_string()), Some(("shared.node".to_string(), json!({ "type": "project", "name": "Drift study" })))));
    let reply = Ok(json!({ "ok": true, "invitation": "sw1_abc" }));
    let (result, asked) = made(&["invite", "Drift", "change", "Ben"], reply.clone());
    assert_eq!((result, asked), (Ok("sw1_abc".to_string()), Some(("shared.invite".to_string(), json!({ "node": "Drift", "level": "change", "name": "Ben" })))));
    let (_, asked) = made(&["invite", "Drift", "see", "Ben", "14"], reply);
    assert_eq!(asked, Some(("shared.invite".to_string(), json!({ "node": "Drift", "level": "see", "name": "Ben", "days": 14 }))));
}

#[test]
fn a_command_that_is_not_one_asks_nothing_and_a_refusal_is_the_daemons_words() {
    for args in [&["node", "project"][..], &["node", "a", "b", "c"], &["invite", "a", "b"], &["invite", "a", "b", "c", "1", "2"], &["invite", "a", "b", "c", "x"], &["invite", "a", "b", "c", "-1"]] {
        let (result, asked) = made(args, Ok(json!({})));
        assert!(matches!(result, Err((2, _))) && asked.is_none(), "{args:?}");
    }
    let (result, _) = made(&["invite", "a", "see", "Ben"], Ok(json!({ "error": "the server refused it: not yours" })));
    assert_eq!(result, Err((1, "sotd shared invite: the server refused it: not yours".to_string())));
    // A daemon that did not answer may have queued the change: the words say what that means.
    let (result, _) = made(&["node", "project", "x"], Err("no daemon".into()));
    let Err((1, said)) = result else { panic!("an answer that did not come is an error") };
    assert!(said.starts_with("sotd shared node: the daemon did not answer: no daemon; ") && said.contains("may still be made") && said.contains("before making it again"), "{said}");
    let (result, _) = made(&["invite", "a", "see", "Ben"], Err("eof".into()));
    let Err((1, said)) = result else { panic!("an answer that did not come is an error") };
    assert!(said.contains("may still be made") && said.contains("nobody can use it") && said.contains("make another"), "{said}");
    let (result, _) = made(&["node", "project", "x"], Ok(json!({ "ok": true })));
    assert!(matches!(result, Err((1, _))), "an answer with no node is no success");
}
