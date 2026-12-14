use super::*;

/// A `repl.frame` line whose frame is `kind`, with `text` bytes of text.
fn frame(kind: &str, text: usize) -> String {
    let frame = serde_json::json!({ "kind": kind, "text": "x".repeat(text) });
    wire::line("evt", "repl.frame", serde_json::json!({ "eval_id": 3, "frame": frame }))
}

fn base() -> Hello {
    serde_json::from_value(serde_json::json!({ "pid": 1, "created": 2 })).expect("a hello")
}

/// Past the bound the oldest droppable lines go, a droppable line over the bound goes whole, each is counted once per
/// attach, and `repl.ready`, a `done` frame and a `res` stay; a `res` written to a daemon takes its request out of flight.
#[test]
fn the_queue_drops_the_oldest_droppable_lines_and_keeps_every_runs_end() {
    const MIB: usize = 1 << 20;
    let mut relay = Relay::default();
    relay.to_child(r#"{"v":1,"id":7,"kind":"req","op":"repl.eval","payload":{"eval_id":3,"code":"1"},"owner":{"host":"h","instance":"i","own":2}}"#);
    relay.to_child(r#"{"v":1,"id":8,"kind":"req","op":"repl.status","payload":{}}"#);
    relay.from_child(r#"{"v":1,"id":0,"kind":"evt","op":"repl.ready","payload":{"julia":"1.13"}}"#.into());
    relay.from_child(frame("stdout", MIB));
    relay.from_child(frame("done", 0));
    relay.from_child(r#"{"v":1,"id":7,"kind":"res","op":"repl.eval","payload":{}}"#.into());
    relay.from_child(frame("stdout", 9 * MIB));
    for _ in 0..8 {
        relay.from_child(frame("stdout", MIB));
    }
    relay.stderr("a warning");
    let hello = relay.hello(base());
    assert_eq!((hello.dropped, hello.next_id), (3, 9), "the 9 MiB line and the two oldest frames");
    assert_eq!(hello.ready, Some(serde_json::json!({ "julia": "1.13" })));
    let ids: Vec<(u64, Option<u64>)> = hello.in_flight.iter().map(|request| (request.id, request.eval_id)).collect();
    assert_eq!(ids, [(7, Some(3)), (8, None)]);
    let owner = Owner { host: "h".into(), instance: "i".into(), own: 2 };
    assert_eq!((&hello.in_flight[0].owner, &hello.in_flight[1].owner), (&Some(owner), &None), "the window a request named");
    assert_eq!(relay.hello(base()).dropped, 0, "counted once");
    let mut lines = Vec::new();
    while let Some((seq, line)) = relay.next() {
        lines.push(head(&line));
        relay.written(seq);
    }
    let ops: Vec<&str> = lines.iter().map(|line| line.op.as_str()).collect();
    assert_eq!(ops[..3], ["repl.ready", "repl.frame", "repl.eval"], "the ready, the done and the res, in order");
    assert_eq!(ops[3..], [["repl.frame"; 7].as_slice(), &["host.stderr"]].concat(), "the newest seven frames");
    assert_eq!(relay.hello(base()).in_flight.iter().map(|request| request.id).collect::<Vec<_>>(), [8]);
}
