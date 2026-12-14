use super::*;

/// A hello line as the host writes it, without its newline.
fn hello_line(pid: u32, created: u64) -> String {
    line("res", HELLO, serde_json::json!({ "host": HOST, "pid": pid, "created": created, "next_id": 7 }))
}

/// What the exchange decides after `chunks` are fed in turn: `Some((pid, created))` for the identity, `None` for
/// foreign, and the text `incomplete` when it still waits.
fn decide(chunks: &[&[u8]]) -> Result<Option<(u32, u64)>, &'static str> {
    let mut exchange = HostExchange::default();
    let mut last = ExchangeDecode::Incomplete;
    for chunk in chunks {
        last = exchange.feed(chunk);
    }
    match last {
        ExchangeDecode::Identity { pid, created } => Ok(Some((pid, created))),
        ExchangeDecode::Foreign => Ok(None),
        ExchangeDecode::Incomplete => Err("incomplete"),
    }
}

/// The hello is the one reply of the host exchange: one complete `host.hello` line naming `pid` and `created` is the
/// identity, whole or in pieces; trailing bytes, two hellos, another op, bad JSON, a hello with no identity and a line
/// over the cap are foreign; a partial line waits.
#[test]
fn the_hello_is_the_one_reply_of_the_host_exchange() {
    let one = format!("{}\n", hello_line(41, 9));
    let (head, tail) = one.as_bytes().split_at(10);
    let two = format!("{one}{one}");
    let trailing = format!("{one}{{");
    let other_op = format!("{}\n", line("res", STDERR, serde_json::json!({ "pid": 41, "created": 9 })));
    let no_identity = format!("{}\n", line("res", HELLO, serde_json::json!({ "host": HOST })));
    let padded = format!("{}\n", line("res", HELLO, serde_json::json!({ "pid": 41, "created": 9, "version": "x".repeat(MAX_HELLO) })));
    let unended = "x".repeat(MAX_HELLO + 1);
    let cases: [(&str, &[&[u8]], Result<Option<(u32, u64)>, &str>); 10] = [
        ("one hello", &[one.as_bytes()], Ok(Some((41, 9)))),
        ("one hello in two pieces", &[head, tail], Ok(Some((41, 9)))),
        ("a partial line", &[head], Err("incomplete")),
        ("two hellos", &[two.as_bytes()], Ok(None)),
        ("trailing bytes", &[trailing.as_bytes()], Ok(None)),
        ("another op", &[other_op.as_bytes()], Ok(None)),
        ("bad JSON", &[b"{not json\n"], Ok(None)),
        ("a hello with no identity", &[no_identity.as_bytes()], Ok(None)),
        ("a line over the cap", &[padded.as_bytes()], Ok(None)),
        ("an unended line over the cap", &[unended.as_bytes()], Ok(None)),
    ];
    for (what, chunks, want) in cases {
        assert_eq!(decide(chunks), want, "{what}");
    }
    let mut exchange = HostExchange::default();
    exchange.feed(one.as_bytes());
    assert_eq!(exchange.hello().map(|h| (h.host, h.next_id)), Some((HOST, 7)), "the hello is kept for its caller");
    assert!(matches!(exchange.feed(b"x"), ExchangeDecode::Foreign), "bytes after the reply are foreign");
}
