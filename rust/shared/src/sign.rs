//! The signature on a request (specification section 3): RFC 9421 and RFC 9530 with every choice made.

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::text::{random, Words};
use crate::Key;

/// A body is at most 64 KiB.
pub(crate) const MAX_BODY: usize = 65_536;

/// A message a client sends: its path, and the check that holds it to the specification's bounds before it is signed.
pub trait Request: Serialize {
    const PATH: &'static str;
    fn check(&self) -> Result<(), Words>;
}

/// A request ready to send: `body` to `path` with `headers`, in the order the specification lists them. Only
/// `Client::send` takes it apart, and by value, so the bytes sent are the bytes signed and a resend is signed again.
#[derive(Debug)]
pub struct Signed {
    pub(crate) path: String,
    pub(crate) body: Vec<u8>,
    pub(crate) headers: [(&'static str, String); 4],
}

pub(crate) fn digest(body: &[u8]) -> String {
    format!("sha-256=:{}:", STANDARD.encode(Sha256::digest(body)))
}

pub(crate) fn params(created: i64, nonce: &str, keyid: &str) -> String {
    format!(
        "(\"@method\" \"@path\" \"content-digest\");created={created};nonce=\"{nonce}\";keyid=\"{keyid}\";alg=\"ed25519\""
    )
}

pub(crate) fn signature_base(path: &str, digest: &str, params: &str) -> String {
    format!("\"@method\": POST\n\"@path\": {path}\n\"content-digest\": {digest}\n\"@signature-params\": {params}")
}

impl Key {
    /// Sign `request` at `created`, the hub's clock plus the correction a `clock` refusal gave. The nonce is new for
    /// every call, so a resend is signed again.
    pub fn sign_request<R: Request>(&self, request: &R, created: i64) -> Result<Signed, Words> {
        request.check()?;
        if !(0..=(1 << 53) - 1).contains(&created) {
            return Err(Words("a time is within 0 and 2^53 - 1".into()));
        }
        let body = serde_json::to_vec(request)
            .map_err(|e| Words(format!("the request cannot be written: {e}")))?;
        if body.len() > MAX_BODY {
            return Err(Words(format!(
                "the request is {} bytes; a body may hold at most {MAX_BODY}",
                body.len()
            )));
        }
        let nonce = URL_SAFE_NO_PAD.encode(random::<16>()?);
        Ok(self.sign_body(R::PATH, body, created, &nonce))
    }

    pub(crate) fn sign_body(&self, path: &str, body: Vec<u8>, created: i64, nonce: &str) -> Signed {
        let digest = digest(&body);
        let params = params(created, nonce, &self.id_hex());
        let base = signature_base(path, &digest, &params);
        let signature = format!("sig1=:{}:", STANDARD.encode(self.sign(base.as_bytes())));
        Signed {
            path: path.to_string(),
            body,
            headers: [
                ("Content-Type", "application/json".to_string()),
                ("Content-Digest", digest),
                ("Signature-Input", format!("sig1={params}")),
                ("Signature", signature),
            ],
        }
    }
}
