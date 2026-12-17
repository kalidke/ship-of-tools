use std::cell::Cell;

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
