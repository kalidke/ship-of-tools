//! The log message and an invitation made by a member (specification sections 4.4, 6 and 8).

use serde_json::json;

use crate::{
    code_hash, Invitation, Key, Log, Offer, Pin, ReadAnswer, Record, Removed, Request, Store,
    Terms, Value,
};

const WS: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
const NOW: i64 = 1_800_000_000;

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
        NOW,
    )
}

/// A store whose copy holds what a read of these records gave, as a read after the change is sent gives it.
fn store_holding(folder: &std::path::Path, records: Vec<Record>) -> Store {
    let mut store = Store::open(folder, WS, &"1".repeat(32)).unwrap();
    store.apply_read(&ReadAnswer {
        records,
        since: Some("1".into()),
        ..ReadAnswer::default()
    });
    store
}

/// The invitation record the server holds after it applies the offer's change (with the given hash).
fn invitation_record(offer: &Offer, hash: Option<&str>) -> Record {
    let sets = offer.sets();
    let mut fields: std::collections::BTreeMap<String, Value> = sets
        .iter()
        .map(|s| (s.field.clone(), s.value.clone()))
        .collect();
    if let Some(hash) = hash {
        fields.insert("code_hash".into(), Value::Text(hash.into()));
    }
    Record {
        kind: "invitation".into(),
        id: sets[0].id.clone(),
        fields,
        ..Record::default()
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
    let words = key
        .sign_request(&log(Some(1 << 53), None, None), 1)
        .unwrap_err();
    assert!(words.0.contains("2^53"), "{words}");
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
    assert_eq!(sets[4].value, Value::Int(NOW + 7 * 86_400));
    assert_ne!(
        sets[0].id,
        offer(7).unwrap().sets()[0].id,
        "a new id each time"
    );

    // The store takes the sets as a change, so a link would send them.
    let folder = tempfile::tempdir().unwrap();
    let mut store = Store::open(folder.path(), WS, &"1".repeat(32)).unwrap();
    store.queue(made.sets(), NOW, "script").unwrap();

    let held = tempfile::tempdir().unwrap();
    let store = store_holding(held.path(), vec![invitation_record(&made, None)]);
    let decoded = Invitation::decode(&made.finish(&store).unwrap()).unwrap();
    assert_eq!(decoded.workspace, WS);
    assert_eq!(decoded.certificate, Pin([9; 32]));
    assert_eq!(decoded.addresses, ["127.0.0.1:7000"]);
    assert_eq!(sets[3].value, Value::Text(code_hash(&decoded.code)));
    assert_eq!(decoded.code.len(), 32);
    let other = offer(7).unwrap();
    let held = tempfile::tempdir().unwrap();
    let store = store_holding(held.path(), vec![invitation_record(&other, None)]);
    assert_ne!(
        decoded.code,
        Invitation::decode(&other.finish(&store).unwrap())
            .unwrap()
            .code,
        "a new code each time"
    );
}

#[test]
fn an_invitation_is_given_only_when_the_copy_holds_its_record_with_the_hash_of_its_code() {
    let made = offer(7).unwrap();
    let other = offer(7).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let refused = |records: Vec<Record>| {
        let dir = tempfile::tempdir_in(folder.path()).unwrap();
        made.finish(&store_holding(dir.path(), records)).is_err()
    };
    // Nothing read yet, or the answer of another change: no record of this offer's id.
    assert!(refused(vec![]));
    assert!(refused(vec![invitation_record(&other, None)]));
    // The id of this offer but another code's hash, a hash with no `code_hash` field, and another kind of record.
    assert!(refused(vec![invitation_record(
        &made,
        Some(&"0".repeat(64))
    )]));
    let mut bare = invitation_record(&made, None);
    bare.fields.remove("code_hash");
    assert!(refused(vec![bare]));
    let mut task = invitation_record(&made, None);
    task.kind = "task".into();
    assert!(refused(vec![task]));
    assert!(!refused(vec![invitation_record(&made, None)]));

    // A record the server then removes from the member's sight is no longer held.
    let dir = tempfile::tempdir_in(folder.path()).unwrap();
    let mut store = store_holding(dir.path(), vec![invitation_record(&made, None)]);
    store.apply_read(&ReadAnswer {
        removed: vec![Removed {
            kind: "invitation".into(),
            id: made.sets()[0].id.clone(),
        }],
        since: Some("2".into()),
        ..ReadAnswer::default()
    });
    assert!(made.finish(&store).is_err());
}

#[test]
fn an_invitation_is_not_made_past_its_bounds() {
    assert!(offer(0).is_err());
    assert!(offer(31).is_err());
    assert!(offer(1).is_ok() && offer(30).is_ok());
    let make = |t: Terms, now: i64| Offer::make(WS, Pin([9; 32]), vec!["a:1".into()], t, now);
    let bad = |t: Terms| make(t, 1).is_err();
    assert!(bad(Terms {
        node: "x".into(),
        ..terms(7)
    }));
    assert!(bad(Terms {
        level: "owner".into(),
        ..terms(7)
    }));
    for name in ["", " ", " \t\n", &"x".repeat(4097)] {
        assert!(
            bad(Terms {
                name: name.into(),
                ..terms(7)
            }),
            "{name:?}"
        );
    }
    assert!(!bad(Terms {
        name: "x".repeat(4096),
        ..terms(7)
    }));
    assert!(Offer::make(WS, Pin([9; 32]), vec![], terms(7), 1).is_err());
    assert!(Offer::make("not-an-id", Pin([9; 32]), vec!["a:1".into()], terms(7), 1).is_err());

    // The time is within 0 and 2^53 - 1 less 30 days, so the expiry stays a whole number the protocol holds.
    let top = (1i64 << 53) - 1 - 30 * 86_400;
    assert!(make(terms(7), top).is_ok() && make(terms(7), 0).is_ok());
    assert!(make(terms(7), top + 1).is_err() && make(terms(7), -5).is_err());
    assert!(make(terms(7), i64::MAX).is_err());
}

#[test]
fn an_invitation_of_30_days_is_made_300_seconds_short_and_the_others_exactly() {
    let expires = |days| match offer(days).unwrap().sets()[4].value {
        Value::Int(t) => t,
        ref other => panic!("{other:?}"),
    };
    assert_eq!(expires(30), NOW + 30 * 86_400 - 300);
    assert_eq!(expires(29), NOW + 29 * 86_400);
    assert_eq!(expires(1), NOW + 86_400);
}

#[test]
fn an_encoded_invitation_names_a_workspace_that_is_an_id() {
    let mut invitation = Invitation {
        workspace: WS.into(),
        certificate: Pin([9; 32]),
        addresses: vec!["a:1".into()],
        code: "c".repeat(32),
    };
    assert!(Invitation::decode(&invitation.encode().unwrap()).is_ok());
    invitation.workspace = "not-an-id".into();
    assert!(invitation.encode().is_err());
}

#[test]
fn the_code_is_in_no_debug_output_and_no_error_words() {
    let made = offer(7).unwrap();
    let held = tempfile::tempdir().unwrap();
    let store = store_holding(held.path(), vec![invitation_record(&made, None)]);
    let code = Invitation::decode(&made.finish(&store).unwrap())
        .unwrap()
        .code;
    let empty = tempfile::tempdir().unwrap();
    let nothing = store_holding(empty.path(), vec![]);
    let shown = [
        format!("{made:?}"),
        format!("{:?}", made.sets()),
        format!("{:?}", made.finish(&nothing)),
        made.finish(&nothing).unwrap_err().to_string(),
    ];
    for text in shown {
        assert!(!text.contains(&code), "{text}");
    }
    assert!(format!("{made:?}").contains("<withheld>"));
}
