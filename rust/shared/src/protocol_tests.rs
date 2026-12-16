//! The protocol's tests. `fixtures/vectors.json` is the specification's own worked examples; its private keys are
//! for tests only.

use serde::Serialize;
use serde_json::Value as Json;

use crate::sign::{digest, params, signature_base};
use crate::text::unhex;
use crate::{code_hash, right_id, Key, Pin, Request, Signed, Words};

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
