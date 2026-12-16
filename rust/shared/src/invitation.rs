//! The invitation (specification section 4.1): `sw1_` and the base64url form, without padding, of one JSON object.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::text::{is_id, Words};
use crate::Pin;

const PREFIX: &str = "sw1_";

/// What an invitation holds, the certificate and the code checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    pub workspace: String,
    pub certificate: Pin,
    pub addresses: Vec<String>,
    pub code: String,
}

/// The JSON object, its members in the specification's order.
#[derive(Serialize, Deserialize)]
struct Body {
    workspace: String,
    certificate: String,
    addresses: Vec<String>,
    code: String,
}

impl Invitation {
    pub fn decode(text: &str) -> Result<Invitation, Words> {
        let bad = |what: &str| Words(format!("this is not an invitation: {what}"));
        let rest = text
            .trim()
            .strip_prefix(PREFIX)
            .ok_or_else(|| bad("it does not start with sw1_"))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(rest)
            .map_err(|_| bad("the text after sw1_ is not base64"))?;
        let body: Body = serde_json::from_slice(&bytes)
            .map_err(|_| bad("its contents are not the four members"))?;
        let certificate = Pin::from_hex(&body.certificate)
            .ok_or_else(|| bad("the certificate hash is not 64 hex digits"))?;
        match (
            is_id(&body.workspace),
            is_id(&body.code),
            body.addresses.is_empty(),
        ) {
            (false, ..) => Err(bad("the workspace id is not 32 hex digits")),
            (_, false, _) => Err(bad("the code is not 32 hex digits")),
            (.., true) => Err(bad("it names no address")),
            _ => Ok(Invitation {
                workspace: body.workspace,
                certificate,
                addresses: body.addresses,
                code: body.code,
            }),
        }
    }

    pub fn encode(&self) -> String {
        let body = Body {
            workspace: self.workspace.clone(),
            certificate: self.certificate.to_hex(),
            addresses: self.addresses.clone(),
            code: self.code.clone(),
        };
        let json = serde_json::to_vec(&body).expect("four strings write as JSON");
        format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(json))
    }
}
