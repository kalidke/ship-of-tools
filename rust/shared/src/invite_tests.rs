//! The log message and an invitation made by a member (specification sections 4.4, 6 and 8).

use serde_json::json;

use crate::{
    code_hash, Changed, Invitation, Key, Log, Logged, Offer, Pin, Request, SetResult, Store, Terms,
    Value,
};

const WS: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";

fn terms(days: u32) -> Terms {
    Terms {
        node: "7".repeat(32),
        level: "change".into(),
        name: "B".into(),
        days,
    }
}

fn offer(days: u32) -> Result<Offer, crate::Words> {
    Offer::make(
        WS,
        Pin([9; 32]),
        vec!["127.0.0.1:7000".into()],
        terms(days),
        1_800_000_000,
    )
}

fn answer(results: Vec<SetResult>) -> Changed {
    Changed {
        sets: results,
        ..Changed::default()
    }
}

#[test]
fn the_log_request_carries_exactly_the_specifications_members() {
    let log = |from, to, node: Option<&str>| Log {
        workspace: WS.into(),
        from,
        to,
        node: node.map(Into::into),
    };
    let body = |l: &Log| serde_json::to_value(l).unwrap();
    assert_eq!(body(&log(None, None, None)), json!({ "workspace": WS }));
    assert_eq!(
        body(&log(Some(3), Some(9), Some("5"))),
        json!({ "workspace": WS, "from": 3, "to": 9, "node": "5" })
    );
    assert_eq!(
        body(&log(None, Some(9), None)),
        json!({ "workspace": WS, "to": 9 })
    );
    assert_eq!(Log::PATH, "/v1/log");

    let key = Key::load_or_make(tempfile::tempdir().unwrap().path()).unwrap();
    assert!(key
        .sign_request(&log(Some(0), Some((1 << 53) - 1), None), 1)
        .is_ok());
    let words = key
        .sign_request(&log(None, Some(1 << 53), None), 1)
        .unwrap_err();
    assert!(words.0.contains("2^53"), "{words}");

    // The answer is kept as the server sent it, members this client does not know included.
    let sent = json!({ "changes": [], "names": {}, "keys": {}, "more": false, "later": [1] });
    let logged: Logged = serde_json::from_value(sent.clone()).unwrap();
    assert_eq!(logged.0, sent);
}

#[test]
fn an_invitation_made_by_a_member_has_five_sets_and_its_string_round_trips() {
    let made = offer(7).unwrap();
    let sets = made.sets();
    let fields: Vec<&str> = sets.iter().map(|s| s.field.as_str()).collect();
    assert_eq!(fields, ["node", "level", "name", "code_hash", "expires"]);
    assert!(sets
        .iter()
        .all(|s| s.kind == "invitation" && s.expected == Value::Null));
    assert!(sets
        .iter()
        .all(|s| s.id == sets[0].id && crate::is_id(&s.id)));
    assert_eq!(sets[0].value, Value::Text("7".repeat(32)));
    assert_eq!(sets[1].value, Value::Text("change".into()));
    assert_eq!(sets[2].value, Value::Text("B".into()));
    assert_eq!(sets[4].value, Value::Int(1_800_000_000 + 7 * 86_400));
    assert_ne!(
        sets[0].id,
        offer(7).unwrap().sets()[0].id,
        "a new id each time"
    );

    // The store takes the sets as a change, so a link would send them.
    let folder = tempfile::tempdir().unwrap();
    let mut store = Store::open(folder.path(), WS, &"1".repeat(32)).unwrap();
    store.queue(made.sets(), 1_800_000_000, "script").unwrap();

    let text = made.finish(&answer(vec![SetResult::Applied; 5])).unwrap();
    let decoded = Invitation::decode(&text).unwrap();
    assert_eq!(decoded.workspace, WS);
    assert_eq!(decoded.certificate, Pin([9; 32]));
    assert_eq!(decoded.addresses, ["127.0.0.1:7000"]);
    assert_eq!(sets[3].value, Value::Text(code_hash(&decoded.code)));
    assert_eq!(decoded.code.len(), 32);
    let another = offer(7)
        .unwrap()
        .finish(&answer(vec![SetResult::Applied; 5]))
        .unwrap();
    assert_ne!(
        decoded.code,
        Invitation::decode(&another).unwrap().code,
        "a new code each time"
    );
}

#[test]
fn an_invitation_is_not_given_unless_the_server_applied_every_set_and_is_not_made_past_its_bounds()
{
    let made = offer(7).unwrap();
    let applied = || SetResult::Applied;
    let conflict = SetResult::Conflict {
        stored: Value::Null,
    };
    let refused = |results: Vec<SetResult>| made.finish(&answer(results)).is_err();
    assert!(refused(vec![]));
    assert!(refused(vec![applied(); 4]));
    assert!(refused(vec![
        applied(),
        applied(),
        applied(),
        applied(),
        conflict
    ]));
    assert!(refused(vec![
        applied(),
        applied(),
        applied(),
        applied(),
        SetResult::Other
    ]));

    assert!(offer(0).is_err());
    assert!(offer(31).is_err());
    assert!(offer(1).is_ok() && offer(30).is_ok());
    let bad = |t: Terms| Offer::make(WS, Pin([9; 32]), vec!["a:1".into()], t, 1).is_err();
    assert!(bad(Terms {
        node: "x".into(),
        ..terms(7)
    }));
    assert!(bad(Terms {
        level: "owner".into(),
        ..terms(7)
    }));
    assert!(bad(Terms {
        name: String::new(),
        ..terms(7)
    }));
    assert!(Offer::make(WS, Pin([9; 32]), vec![], terms(7), 1).is_err());
}

#[test]
fn the_code_is_in_no_debug_output_and_no_error_words() {
    let made = offer(7).unwrap();
    let ok = answer(vec![SetResult::Applied; 5]);
    let code = Invitation::decode(&made.finish(&ok).unwrap()).unwrap().code;
    let shown = [
        format!("{made:?}"),
        format!("{:?}", made.sets()),
        format!("{:?}", made.finish(&answer(vec![]))),
        made.finish(&answer(vec![])).unwrap_err().to_string(),
    ];
    for text in shown {
        assert!(!text.contains(&code), "{text}");
    }
    assert!(format!("{made:?}").contains("<withheld>"));
}
