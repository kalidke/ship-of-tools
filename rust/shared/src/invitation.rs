//! The invitation (specification section 4.1): `sw1_` and the base64url form, without padding, of one JSON object.

use std::fmt;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::text::{code_hash, is_id, new_id, Words};
use crate::{Changed, Pin, Set, SetResult, Value};

const PREFIX: &str = "sw1_";
/// An invitation is one short line: the whole string is at most this many bytes, and it holds 1 to 32 addresses (the
/// `server` record that replaces them holds the same).
const MAX_TEXT: usize = 4096;
const MAX_ADDRESSES: usize = 32;
/// An invitation's `expires` is at most 30 days ahead (section 6).
const MAX_DAYS: u32 = 30;

/// What an invitation holds, the certificate and the code checked. Two invitations are the same when their contents
/// are; the string is not canonical. The code is a one-time secret, so `Debug` does not show it.
#[derive(Clone, PartialEq, Eq)]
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
        let text = text.trim();
        if text.len() > MAX_TEXT {
            return Err(bad(&format!("it is longer than {MAX_TEXT} bytes")));
        }
        let rest = text
            .strip_prefix(PREFIX)
            .ok_or_else(|| bad("it does not start with sw1_"))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(rest)
            .map_err(|_| bad("the text after sw1_ is not base64"))?;
        // A member this client does not know is ignored, as in an answer; but a JSON array of the four values would
        // read as the four members, so the contents must be an object.
        let body: Body = serde_json::from_slice::<Json>(&bytes)
            .ok()
            .filter(Json::is_object)
            .and_then(|json| serde_json::from_value(json).ok())
            .ok_or_else(|| bad("its contents are not a JSON object with the four members"))?;
        let certificate = Pin::from_hex(&body.certificate)
            .ok_or_else(|| bad("the certificate hash is not 64 hex digits"))?;
        match (
            is_id(&body.workspace),
            is_id(&body.code),
            (1..=MAX_ADDRESSES).contains(&body.addresses.len()),
        ) {
            (false, ..) => Err(bad("the workspace id is not 32 hex digits")),
            (_, false, _) => Err(bad("the code is not 32 hex digits")),
            (.., false) => Err(bad("it names no address, or more than 32")),
            _ => Ok(Invitation {
                workspace: body.workspace,
                certificate,
                addresses: body.addresses,
                code: body.code,
            }),
        }
    }

    /// The string for these contents, written in the specification's order; another string may carry the same contents.
    /// Refused, with words, when the contents are not one an invitation may hold (1 to 32 addresses, 4 KiB in all).
    pub fn encode(&self) -> Result<String, Words> {
        let body = Body {
            workspace: self.workspace.clone(),
            certificate: self.certificate.to_hex(),
            addresses: self.addresses.clone(),
            code: self.code.clone(),
        };
        let json = serde_json::to_vec(&body).expect("four strings write as JSON");
        let text = format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(json));
        match (1..=MAX_ADDRESSES).contains(&self.addresses.len()) && text.len() <= MAX_TEXT {
            true => Ok(text),
            false => Err(Words(format!(
                "an invitation holds 1 to {MAX_ADDRESSES} addresses and at most {MAX_TEXT} bytes in all"
            ))),
        }
    }
}

impl fmt::Debug for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invitation")
            .field("workspace", &self.workspace)
            .field("certificate", &self.certificate)
            .field("addresses", &self.addresses)
            .field("code", &"<withheld>")
            .finish()
    }
}

/// What an invitation made by a member gives the person: the node, the level of the right they get on it and their name,
/// and how many days (1 to 30) it lasts.
#[derive(Clone, Debug)]
pub struct Terms {
    pub node: String,
    pub level: String,
    pub name: String,
    pub days: u32,
}

/// An invitation made by a member (section 6, `invitation`; section 8, step 5): a new code, the change that records its
/// hash, and the string for the person, which is given only once the server has applied that change. The code is a
/// one-time secret, so it is in the string and in nothing else this type shows.
#[derive(Clone, Debug)]
pub struct Offer {
    sets: Vec<Set>,
    invitation: Invitation,
}

impl Offer {
    /// A new code and the change's five sets on a new id, in the specification's order, each expecting `null`, for the
    /// inviting member's own `workspace`, certificate `pin` and `addresses`, at the time `now` (seconds since 1970).
    /// Refused, with words, for a node that is not an id, a level other than `see`, `change` and `manage`, no name, days
    /// outside 1 to 30, or addresses an invitation cannot hold.
    pub fn make(
        workspace: &str,
        pin: Pin,
        addresses: Vec<String>,
        terms: Terms,
        now: i64,
    ) -> Result<Offer, Words> {
        if !is_id(&terms.node) {
            return Err(Words(
                "an invitation's node is an id of 32 hex digits".into(),
            ));
        }
        if !["see", "change", "manage"].contains(&terms.level.as_str()) {
            return Err(Words(
                "an invitation's level is see, change or manage".into(),
            ));
        }
        if terms.name.is_empty() {
            return Err(Words("an invitation needs the name of the person".into()));
        }
        if !(1..=MAX_DAYS).contains(&terms.days) {
            return Err(Words(format!("an invitation lasts 1 to {MAX_DAYS} days")));
        }
        let invitation = Invitation {
            workspace: workspace.into(),
            certificate: pin,
            addresses,
            code: new_id()?,
        };
        invitation.encode()?;
        let id = new_id()?;
        let set = |field: &str, value: Value| Set {
            kind: "invitation".into(),
            id: id.clone(),
            field: field.into(),
            expected: Value::Null,
            value,
        };
        let sets = vec![
            set("node", Value::Text(terms.node)),
            set("level", Value::Text(terms.level)),
            set("name", Value::Text(terms.name)),
            set("code_hash", Value::Text(code_hash(&invitation.code))),
            set("expires", Value::Int(now + i64::from(terms.days) * 86_400)),
        ];
        Ok(Offer { sets, invitation })
    }

    /// The sets of the change that makes the invitation, for a store's `queue`.
    pub fn sets(&self) -> Vec<Set> {
        self.sets.clone()
    }

    /// The invitation string, once the server's `answer` to that change shows every set applied; otherwise refused with
    /// words, since a string for an invitation the server does not hold is of no use to the person.
    pub fn finish(&self, answer: &Changed) -> Result<String, Words> {
        let applied = answer.sets.len() == self.sets.len()
            && answer.sets.iter().all(|r| matches!(r, SetResult::Applied));
        match applied {
            true => self.invitation.encode(),
            false => Err(Words(
                "the server did not apply the invitation, so there is none to give".into(),
            )),
        }
    }
}
