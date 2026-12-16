//! The protocol's tests. `fixtures/vectors.json` is the specification's own worked examples; its private keys are
//! for tests only.

use serde::Serialize;
use serde_json::{json, Value as Json};

use crate::sign::{digest, params, signature_base};
use crate::text::unhex;
use crate::{
    code_hash, right_id, Change, Code, Here, Invitation, Join, Key, Pin, Read, ReadAnswer, Refusal,
    Request, Set, SetResult, Signed, Value, Words,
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
/// A request of no particular message, to try the signing alone.
#[derive(Serialize)]
struct Probe(String);

impl Request for Probe {
    const PATH: &'static str = "/v1/read";
    fn check(&self) -> Result<(), Words> {
        Ok(())
    }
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

#[test]
fn the_messages_write_the_bodies_the_specification_shows() {
    let r = &vectors()["requests"];
    let body = |i: usize| r[i]["body"].as_str().unwrap().to_string();
    let read = Read {
        workspace: WS.into(),
        since: Json::Null,
        wait: None,
        here: None,
    };
    assert_eq!(serde_json::to_string(&read).unwrap(), body(0));
    let task = |field: &str, value: Value| Set {
        field: field.into(),
        ..a_set(value)
    };
    let sets = vec![
        Set {
            id: "5".repeat(32),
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
        change_id: "4".repeat(32),
        ..change_of(sets)
    };
    assert_eq!(serde_json::to_string(&change).unwrap(), body(1));
    let join = Join {
        workspace: WS.into(),
        code: "3".repeat(32),
        public_key: text(&vectors()["keys"][1], "public_key"),
        label: Some("laptop".into()),
    };
    assert_eq!(serde_json::to_string(&join).unwrap(), body(3));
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
    let answer: ReadAnswer = serde_json::from_value(json!({
        "whole": true, "since": "s-1", "a_new_member": [1, 2],
        "records": [{"kind": "a_new_kind", "id": WS, "fields": {"title": "x", "ratio": 1.5, "nested": {"a": 1}, "tags": ["a", "b"], "n": null, "done": true},
                     "made": {"position": 12, "by": null, "key": null, "for": null, "via": "page", "made_at": 1, "at": 2, "extra": 3},
                     "changed": {"position": 15, "by": "m", "key": "k", "for": "m", "via": "page", "made_at": 1, "at": 2}, "more": 1}],
        "removed": [{"kind": "other", "id": WS}], "names": {"m": "A"}, "present": [{"member": "m", "node": "n", "kind": "later"}]
    }))
    .unwrap();
    let fields = &answer.records[0].fields;
    assert_eq!(fields["ratio"], Value::Unknown(json!(1.5)));
    assert_eq!(fields["tags"], Value::List(vec!["a".into(), "b".into()]));
    assert_eq!(answer.records[0].made.by, None);
    assert_eq!(answer.records[0].changed.position, 15);
    let refusal: Refusal =
        serde_json::from_value(json!({"refused": "a_code_from_later", "words": "w", "extra": 1}))
            .unwrap();
    assert!(
        refusal.refused == Code::Other
            && refusal.refused.is_unavailable()
            && Code::Unavailable.is_unavailable()
            && !Code::Replay.is_unavailable()
    );
    let clock: Refusal =
        serde_json::from_value(json!({"refused": "clock", "words": "w", "now": 7})).unwrap();
    assert_eq!((clock.refused, clock.now), (Code::Clock, Some(7)));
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
    assert!(refused(change_of(vec![a_set(Value::Text("x".repeat(4097)))])).contains("4096"));
    assert!(refused(change_of(vec![a_set(Value::List(vec!["x".into(); 33]))])).contains("32"));
    assert!(refused(change_of(vec![a_set(Value::Unknown(json!(1.5)))])).contains("null"));
    assert!(refused(change_of(vec![])).contains("1 to 32"));
    assert!(refused(change_of(vec![a_set(Value::Null); 33])).contains("1 to 32"));
    assert!(refused(Change {
        via: "v".repeat(129),
        ..change_of(vec![a_set(Value::Null)])
    })
    .contains("128"));
    let sets = vec![a_set(Value::Text("x".repeat(4096))); 32];
    assert!(refused(change_of(sets)).contains("65536"));
    let read = Read {
        workspace: WS.into(),
        since: Json::Null,
        wait: Some(26),
        here: None,
    };
    assert!(key.sign_request(&read, 1).unwrap_err().0.contains("25"));
    let here = |n: usize| Read {
        wait: None,
        here: Some(vec![
            Here {
                node: WS.into(),
                kind: "shown".into()
            };
            n
        ]),
        ..read.clone()
    };
    assert!(key.sign_request(&here(33), 1).unwrap_err().0.contains("32"));
    assert!(key.sign_request(&here(32), 1).is_ok());
    assert!(key
        .sign_request(
            &Read {
                wait: Some(25),
                ..read
            },
            1
        )
        .is_ok());
    assert!(key
        .sign_request(&change_of(vec![a_set(Value::Text("x".repeat(4096)))]), 1)
        .is_ok());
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
        assert_eq!(invitation.encode(), text(e, "string"));
        assert_eq!(
            Invitation::decode(&invitation.encode()).unwrap(),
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
        assert_eq!(again.encode(), good);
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
