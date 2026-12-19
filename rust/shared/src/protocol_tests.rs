//! The protocol's tests. `fixtures/vectors.json` is the specification's own worked examples; its private keys are
//! for tests only.

use serde::Serialize;
use serde_json::{json, Value as Json};

use crate::sign::{digest, params, signature_base};
use crate::text::unhex;
use crate::{
    code_hash, right_id, Change, Changed, Code, Here, Invitation, Key, Pin, Read, ReadAnswer,
    Refusal, Request, Set, SetResult, Signed, Value, Words,
};

const WS: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";

fn vectors() -> Json {
    serde_json::from_str(include_str!("fixtures/vectors.json")).unwrap()
}

fn text(v: &Json, name: &str) -> String {
    v[name].as_str().unwrap().to_string()
}

fn test_key(vectors: &Json, index: u64) -> Key {
    let entry = &vectors["keys"][index as usize];
    let key = Key::from_seed(&unhex(&text(entry, "private_key")).unwrap());
    assert_eq!(key.public_key_hex(), text(entry, "public_key"));
    assert_eq!(key.id_hex(), text(entry, "keyid"));
    key
}

fn change_of(sets: Vec<Set>) -> Change {
    Change {
        workspace: WS.into(),
        change_id: "4".repeat(32),
        made_at: 1,
        via: "page".into(),
        for_member: None,
        sets,
    }
}

fn a_set(value: Value) -> Set {
    Set {
        kind: "task".into(),
        id: "5".repeat(32),
        field: "title".into(),
        expected: Value::Null,
        value,
    }
}
/// `n` sets of different records, so that none repeats a field of a record.
fn sets_of(n: usize, value: Value) -> Vec<Set> {
    (0..n)
        .map(|i| Set {
            id: format!("{i:032x}"),
            ..a_set(value.clone())
        })
        .collect()
}

fn a_read(wait: Option<u8>) -> Read {
    Read {
        workspace: WS.into(),
        since: None,
        wait,
        here: None,
    }
}

/// A request of no particular message, to try the signing alone.
#[derive(Serialize)]
struct Probe(String);

impl Request for Probe {
    const PATH: &'static str = "/v1/read";
    fn check(&self) -> Result<(), Words> {
        Ok(())
    }
}

/// The copy of the specification's worked examples is of the revision this client implements.
#[test]
fn the_vectors_are_of_revision_10() {
    assert_eq!(vectors()["revision"], 10);
}

#[test]
fn the_specifications_requests_sign_byte_for_byte() {
    let v = vectors();
    for r in v["requests"].as_array().unwrap() {
        let key = test_key(&v, r["key"].as_u64().unwrap());
        let (body, nonce, created) = (
            text(r, "body"),
            text(r, "nonce"),
            r["created"].as_i64().unwrap(),
        );
        let digest = digest(body.as_bytes());
        let params = params(created, &nonce, &key.id_hex());
        assert_eq!(digest, text(r, "content_digest"), "{}", r["name"]);
        assert_eq!(
            signature_base(&text(r, "path"), &digest, &params),
            text(r, "signature_base"),
            "{}",
            r["name"]
        );
        let signed = key.sign_body(&text(r, "path"), body.clone().into_bytes(), created, &nonce);
        let [(t, ty), (d, dv), (si, siv), (s, sv)] = &signed.headers;
        assert_eq!((*t, ty.as_str()), ("Content-Type", "application/json"));
        assert_eq!((*d, dv), ("Content-Digest", &text(r, "content_digest")));
        assert_eq!(
            (*si, siv),
            ("Signature-Input", &text(r, "signature_input")),
            "{}",
            r["name"]
        );
        assert_eq!(
            (*s, sv),
            ("Signature", &text(r, "signature")),
            "{}",
            r["name"]
        );
        assert_eq!(signed.body, body.as_bytes());
    }
}

/// The request `message` signed with the vector's key, time and nonce is the vector's request: its path, body and all
/// four headers.
fn signs_as_the_vector<R: Request>(v: &Json, i: usize, message: &R) {
    let r = &v["requests"][i];
    let key = test_key(v, r["key"].as_u64().unwrap());
    let body = serde_json::to_vec(message).unwrap();
    let nonce = text(r, "nonce");
    let signed = key.sign_body(R::PATH, body, r["created"].as_i64().unwrap(), &nonce);
    assert_eq!(signed.path, text(r, "path"), "{}", r["name"]);
    assert_eq!(signed.body, text(r, "body").as_bytes(), "{}", r["name"]);
    for (header, name) in [
        (1, "content_digest"),
        (2, "signature_input"),
        (3, "signature"),
    ] {
        assert_eq!(signed.headers[header].1, text(r, name), "{}", r["name"]);
    }
}

#[test]
fn the_messages_sign_to_the_specifications_requests() {
    let v = vectors();
    signs_as_the_vector(&v, 0, &a_read(None));
    let task = |field: &str, value: Value| Set {
        field: field.into(),
        ..a_set(value)
    };
    let sets = vec![
        Set {
            value: Value::Text("1".repeat(32)),
            ..task("node", Value::Null)
        },
        task(
            "title",
            Value::Text("Measure 5 µm beads \"twice\" / größer 測定".into()),
        ),
        task("state", Value::Text("open".into())),
    ];
    let change = Change {
        made_at: 1_800_000_001,
        ..change_of(sets)
    };
    signs_as_the_vector(&v, 1, &change);
    let join = test_key(&v, 1).join(WS, &"3".repeat(32), Some("laptop"));
    signs_as_the_vector(&v, 3, &join);
}

#[test]
fn the_specifications_hashes_and_ids_match() {
    let v = vectors();
    for e in v["right_ids"].as_array().unwrap() {
        assert_eq!(
            right_id(&text(e, "node"), &text(e, "holder")),
            text(e, "id")
        );
    }
    for e in v["code_hashes"].as_array().unwrap() {
        assert_eq!(code_hash(&text(e, "code")), text(e, "code_hash"));
    }
    for e in v["certificate_hashes"].as_array().unwrap() {
        use base64::Engine;
        let der = base64::engine::general_purpose::STANDARD
            .decode(text(e, "der_base64"))
            .unwrap();
        assert_eq!(Pin::of_certificate(&der).to_hex(), text(e, "hash"));
    }
}

#[test]
fn an_answer_with_what_it_does_not_know_reads_without_error() {
    let answer: ReadAnswer = serde_json::from_str(&json!({
        "whole": true, "since": "s-1", "a_new_member": [1, 2],
        "records": [{"kind": "a_new_kind", "id": WS, "fields": {"title": "x", "ratio": 1.5, "nested": {"a": 1}, "tags": ["a", "b"], "n": null, "done": true},
                     "made": {"position": 12, "by": null, "key": null, "for": null, "via": "page", "made_at": 1, "at": 2, "extra": 3},
                     "changed": {"position": 15, "by": "m", "key": "k", "for": "m", "via": "page", "made_at": 1, "at": 2}, "more": 1}],
        "removed": [{"kind": "other", "id": WS}], "names": {"m": "A"}, "present": [{"member": "m", "node": "n", "kind": "later"}]
    }).to_string())
    .unwrap();
    let fields = &answer.records[0].fields;
    assert_eq!(fields["ratio"], Value::Unknown(json!(1.5)));
    assert_eq!(fields["tags"], Value::List(vec!["a".into(), "b".into()]));
    assert_eq!(answer.records[0].made.by, None);
    assert_eq!(answer.records[0].changed.position, 15);
    let refusal = Refusal::read(
        400,
        br#"{"refused": "a_code_from_later", "words": "w", "extra": 1}"#,
    );
    assert!(refusal.refused == Code::Other && refusal.words == "w");
    let clock = Refusal::read(401, br#"{"refused": "clock", "words": "w", "now": 7}"#);
    assert_eq!((clock.refused, clock.now), (Code::Clock, Some(7)));
    let versions = br#"{"refused": "unsupported_version", "versions": ["v1", "v2"]}"#;
    assert_eq!(
        Refusal::read(404, versions).versions,
        Some(vec!["v1".to_string(), "v2".to_string()])
    );
    let sets: Vec<SetResult> = serde_json::from_value(
        json!([{"result": "applied"}, {"result": "conflict", "stored": "s"}, {"result": "later"}]),
    )
    .unwrap();
    assert_eq!(
        sets,
        [
            SetResult::Applied,
            SetResult::Conflict {
                stored: Value::Text("s".into())
            },
            SetResult::Other
        ]
    );
}

#[test]
fn a_request_past_its_bound_is_refused_before_it_is_signed() {
    let key = Key::from_seed(&[7; 32]);
    let refused = |c: Change| key.sign_request(&c, 1).unwrap_err().0;
    let one = |set: Set| change_of(vec![set]);
    assert!(refused(one(a_set(Value::Text("x".repeat(4097))))).contains("4096"));
    assert!(refused(one(a_set(Value::List(vec!["x".into(); 33])))).contains("32"));
    // Each text of a list, and `expected` as much as `value`, is held to 4 KiB.
    assert!(refused(one(a_set(Value::List(vec!["x".repeat(4097)])))).contains("4096"));
    let long = Value::Text("x".repeat(4097));
    assert!(refused(one(Set {
        expected: long,
        ..a_set(Value::Null)
    }))
    .contains("4096"));
    assert!(refused(one(a_set(Value::Unknown(json!(1.5))))).contains("null"));
    assert!(refused(change_of(vec![])).contains("1 to 32"));
    assert!(refused(change_of(sets_of(33, Value::Null))).contains("1 to 32"));
    assert!(refused(Change {
        via: "v".repeat(129),
        ..one(a_set(Value::Null))
    })
    .contains("128"));
    assert!(refused(change_of(sets_of(32, Value::Text("x".repeat(4096))))).contains("65536"));
    let join =
        |label: usize| test_key(&vectors(), 0).join(WS, &"3".repeat(32), Some(&"l".repeat(label)));
    assert!(key
        .sign_request(&join(4097), 1)
        .unwrap_err()
        .0
        .contains("4096"));
    let read = |n: usize| Read {
        here: Some(vec![
            Here {
                node: WS.into(),
                kind: "shown".into()
            };
            n
        ]),
        ..a_read(None)
    };
    assert!(key
        .sign_request(&a_read(Some(26)), 1)
        .unwrap_err()
        .0
        .contains("25"));
    assert!(key.sign_request(&read(33), 1).unwrap_err().0.contains("32"));
    // The limits themselves are accepted.
    let at = |c: Change| key.sign_request(&c, 1).map(|_| ());
    assert_eq!(key.sign_request(&join(4096), 1).map(|_| ()), Ok(()));
    assert_eq!(key.sign_request(&read(32), 1).map(|_| ()), Ok(()));
    assert_eq!(key.sign_request(&a_read(Some(25)), 1).map(|_| ()), Ok(()));
    assert_eq!(at(change_of(sets_of(32, Value::Null))), Ok(()));
    assert_eq!(
        at(Change {
            via: "v".repeat(128),
            ..one(a_set(Value::Null))
        }),
        Ok(())
    );
    assert_eq!(at(one(a_set(Value::List(vec!["x".into(); 32])))), Ok(()));
    assert_eq!(at(one(a_set(Value::List(vec!["x".repeat(4096)])))), Ok(()));
    assert_eq!(
        at(one(Set {
            expected: Value::Text("x".repeat(4096)),
            ..a_set(Value::Null)
        })),
        Ok(())
    );
}

#[test]
fn a_change_sets_a_field_of_a_record_at_most_once() {
    let key = Key::from_seed(&[7; 32]);
    let words = |sets: Vec<Set>| key.sign_request(&change_of(sets), 1).map(|_| ());
    let again = vec![a_set(Value::Null), a_set(Value::Text("b".into()))];
    let refused = words(again).unwrap_err().0;
    assert!(
        refused.contains("title of the task") && refused.contains("more than once"),
        "{refused}"
    );
    let other_field = Set {
        field: "state".into(),
        ..a_set(Value::Null)
    };
    assert_eq!(words(vec![a_set(Value::Null), other_field]), Ok(()));
    assert_eq!(words(sets_of(2, Value::Null)), Ok(()));
}

#[test]
fn a_since_goes_back_exactly_as_the_server_gave_it() {
    let key = Key::from_seed(&[7; 32]);
    for since in [
        "p:12|e:abc",
        "größer 測定 \\ \" / \n",
        "18446744073709551616",
        "",
        "null",
    ] {
        let answer = json!({ "since": since }).to_string();
        let answer: ReadAnswer = serde_json::from_str(&answer).unwrap();
        let read = Read {
            since: answer.since,
            ..a_read(None)
        };
        let signed = key.sign_request(&read, 1).unwrap();
        let sent: Json = serde_json::from_slice(&signed.body).unwrap();
        assert_eq!(sent["since"], json!(since));
    }
    // The first read's is `null`.
    let first = key.sign_request(&a_read(None), 1).unwrap();
    assert_eq!(
        String::from_utf8(first.body).unwrap(),
        format!(r#"{{"workspace":"{WS}","since":null}}"#)
    );
}

#[test]
fn an_integer_past_2_to_the_53_and_a_time_or_position_below_0_are_refused() {
    let key = Key::from_seed(&[7; 32]);
    let safe = (1i64 << 53) - 1;
    let value = |n: i64| change_of(vec![a_set(Value::Int(n))]);
    for ok in [safe, -safe, 0] {
        assert_eq!(key.sign_request(&value(ok), 1).map(|_| ()), Ok(()));
    }
    for bad in [safe + 1, -safe - 1, i64::MIN] {
        let words = key.sign_request(&value(bad), 1).unwrap_err().0;
        assert!(words.contains("2^53 - 1"), "{words}");
    }
    // Times in a request: the change's own and the signature's.
    for made_at in [-1, safe + 1] {
        let at = Change {
            made_at,
            ..value(0)
        };
        assert!(key.sign_request(&at, 1).unwrap_err().0.contains("time"));
    }
    assert!(key
        .sign_request(&value(0), -1)
        .unwrap_err()
        .0
        .contains("time"));
    assert!(key.sign_request(&value(0), safe + 1).is_err());
    assert!(key.sign_request(&value(0), safe).is_ok());
    // In an answer a value past the bound reads as one this client does not know; a time or position refuses the answer.
    let read = |provenance: Json| {
        let record = json!({"kind": "task", "id": WS, "fields": {"n": 9007199254740992i64, "m": -9007199254740991i64},
                            "made": provenance, "changed": provenance});
        serde_json::from_str::<ReadAnswer>(&json!({"records": [record]}).to_string())
    };
    let fine = json!({"position": 9007199254740991i64, "via": "", "made_at": 0, "at": 9007199254740991i64});
    let answer = read(fine.clone()).unwrap();
    let fields = &answer.records[0].fields;
    assert_eq!(fields["n"], Value::Unknown(json!(9007199254740992i64)));
    assert_eq!(fields["m"], Value::Int(-9007199254740991));
    assert_eq!(answer.records[0].made.via, "");
    for (member, bad) in [
        ("position", json!(9007199254740992i64)),
        ("position", json!(-1)),
        ("made_at", json!(-1)),
        ("at", json!(9007199254740992i64)),
    ] {
        let mut stamp = fine.clone();
        stamp[member] = bad;
        assert!(read(stamp).is_err(), "{member}");
    }
    let changed = |position: i64| {
        serde_json::from_str::<Changed>(
            &json!({"change_id": WS, "position": position, "sets": []}).to_string(),
        )
    };
    assert!(changed(safe).is_ok() && changed(safe + 1).is_err() && changed(-1).is_err());
    // A refusal's `now` is a time: outside the bound it reads as absent.
    for (now, read_as) in [
        (json!(7), Some(7)),
        (json!(-1), None),
        (json!(9007199254740992i64), None),
    ] {
        let body = json!({"refused": "clock", "now": now}).to_string();
        assert_eq!(Refusal::read(401, body.as_bytes()).now, read_as);
    }
}

#[test]
fn a_refusal_is_read_whatever_the_body_and_a_code_that_cannot_be_read_is_retried() {
    let read = |status, body: &str| Refusal::read(status, body.as_bytes());
    for (status, body) in [
        (502, "<html>bad gateway</html>"),
        (503, ""),
        (400, r#"{"words": "no code"}"#),
        (400, r#"{"refused": null, "words": "w"}"#),
        (400, r#"{"refused": 7}"#),
        (400, r#"{"refused": {"a": 1}}"#),
        (400, "[1]"),
    ] {
        let refusal = read(status, body);
        assert_eq!(refusal.refused, Code::Other, "{body}");
        assert!(refusal.refused.is_unavailable());
        assert!(!refusal.words.is_empty(), "{body}");
    }
    assert!(read(502, "<html>").words.contains("502"));
    // A member of the wrong type reads as absent and does not turn a real code into another.
    let odd = read(
        403,
        r#"{"refused": "not_allowed", "words": null, "now": 1.5, "versions": 3}"#,
    );
    assert_eq!(
        (odd.refused, odd.now, odd.versions),
        (Code::NotAllowed, None, None)
    );
    assert!(odd.words.contains("403"));
    assert_eq!(
        read(429, r#"{"refused": "too_many_reads"}"#).refused,
        Code::TooManyReads
    );
    for code in [Code::Unavailable, Code::TooManyReads, Code::Other] {
        assert!(code.is_unavailable());
    }
    for code in [
        Code::Replay,
        Code::Clock,
        Code::BadRequest,
        Code::NotAllowed,
    ] {
        assert!(!code.is_unavailable());
    }
}

#[test]
fn every_signature_of_one_request_has_a_new_nonce() {
    let key = Key::from_seed(&[7; 32]);
    let nonce = |s: &Signed| {
        s.headers[2]
            .1
            .split("nonce=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap()
            .to_string()
    };
    let (a, b) = (
        key.sign_request(&Probe("x".into()), 5).unwrap(),
        key.sign_request(&Probe("x".into()), 5).unwrap(),
    );
    assert_eq!((nonce(&a).len(), nonce(&b).len()), (22, 22));
    assert!(nonce(&a)
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'));
    assert_ne!(nonce(&a), nonce(&b));
    assert_ne!(a.headers[3].1, b.headers[3].1);
}

#[test]
fn a_body_past_64_kib_is_refused_before_it_is_signed() {
    let key = Key::from_seed(&[7; 32]);
    let words = key.sign_request(&Probe("x".repeat(65_535)), 1).unwrap_err();
    assert!(words.0.contains("65537"), "{words}");
    assert!(key.sign_request(&Probe("x".repeat(65_534)), 1).is_ok());
}

#[test]
fn the_specifications_invitation_decodes_and_encodes_its_contents() {
    let v = vectors();
    for e in v["invitations"].as_array().unwrap() {
        let invitation = Invitation::decode(&text(e, "string")).unwrap();
        let c = &e["contents"];
        assert_eq!(invitation.workspace, text(c, "workspace"));
        assert_eq!(invitation.certificate.to_hex(), text(c, "certificate"));
        assert_eq!(
            invitation.addresses,
            ["server.example:7443", "192.0.2.7:7443"]
        );
        assert_eq!(invitation.code, text(c, "code"));
        assert_eq!(invitation.encode().unwrap(), text(e, "string"));
        assert_eq!(
            Invitation::decode(&invitation.encode().unwrap()).unwrap(),
            invitation
        );
    }
}

fn invitation_text(body: Json) -> String {
    format!(
        "sw1_{}",
        base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            body.to_string()
        )
    )
}

#[test]
fn an_invitation_written_another_way_has_the_same_contents() {
    let good = text(&vectors()["invitations"][0], "string");
    let held = Invitation::decode(&good).unwrap();
    let c = vectors()["invitations"][0]["contents"].clone();
    // The members sorted, as the reference server writes them.
    let sorted = format!(
        "sw1_{}",
        base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            format!(
                r#"{{"addresses":{},"certificate":{},"code":{},"workspace":{}}}"#,
                c["addresses"], c["certificate"], c["code"], c["workspace"]
            )
        )
    );
    // A member a later version adds is ignored.
    let mut more = c.clone();
    more["expires"] = json!(1_800_000_000);
    for other in [sorted, invitation_text(more), format!("  {good}\n")] {
        let again = Invitation::decode(&other).unwrap();
        assert_eq!(again, held, "{other}");
        assert_eq!(again.encode().unwrap(), good);
    }
    assert_eq!(held.code, "33".repeat(16));
    assert!(!format!("{held:?}").contains(&held.code));
    assert!(format!("{held:?}").contains(&held.workspace));
}

#[test]
fn a_wrong_invitation_is_refused_with_words() {
    let good = text(&vectors()["invitations"][0], "string");
    let c = vectors()["invitations"][0]["contents"].clone();
    let contents = |change: (&str, Json)| {
        let mut c = c.clone();
        c[change.0] = change.1;
        invitation_text(c)
    };
    let members = "its contents are not a JSON object with the four members";
    let cases = [
        (
            good.replacen("sw1_", "sw2_", 1),
            "it does not start with sw1_",
        ),
        (format!("{good}="), "the text after sw1_ is not base64"),
        ("sw1_!!!".into(), "the text after sw1_ is not base64"),
        (invitation_text(json!({"workspace": WS})), members),
        (
            invitation_text(json!([
                c["workspace"],
                c["certificate"],
                c["addresses"],
                c["code"]
            ])),
            members,
        ),
        (
            contents(("certificate", json!("11".repeat(31)))),
            "the certificate hash is not 64 hex digits",
        ),
        (
            contents(("certificate", json!("AB".repeat(32)))),
            "the certificate hash is not 64 hex digits",
        ),
        (
            contents(("code", json!("33".repeat(7)))),
            "the code is not 32 hex digits",
        ),
        (
            contents(("workspace", json!("abc"))),
            "the workspace id is not 32 hex digits",
        ),
        (
            contents(("addresses", json!([]))),
            "it names no address, or more than 32",
        ),
        (
            contents(("addresses", json!(vec!["a:1"; 33]))),
            "it names no address, or more than 32",
        ),
        (
            format!("sw1_{}", "A".repeat(4096)),
            "it is longer than 4096 bytes",
        ),
    ];
    for (case, words) in cases {
        let got = Invitation::decode(&case).unwrap_err().0;
        assert_eq!(got, format!("this is not an invitation: {words}"), "{case}");
    }
    assert!(Invitation::decode(&contents(("addresses", json!(vec!["a:1"; 32])))).is_ok());
}

#[test]
fn an_invitation_past_the_specifications_size_is_not_written() {
    let good = Invitation::decode(&text(&vectors()["invitations"][0], "string")).unwrap();
    let with = |addresses: Vec<String>| Invitation {
        addresses,
        ..good.clone()
    };
    assert!(with(vec!["a:1".into(); 32]).encode().is_ok());
    for addresses in [
        vec![],
        vec!["a:1".into(); 33],
        vec!["h".repeat(3000) + ":1"],
    ] {
        let words = with(addresses).encode().unwrap_err().0;
        assert!(
            words.contains("1 to 32 addresses") && words.contains("4096"),
            "{words}"
        );
    }
}
