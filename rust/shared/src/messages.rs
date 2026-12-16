//! The messages of stage 2 (specification sections 4.1 to 4.3 and 5). A request carries exactly the members the
//! specification names, since the server refuses others; an answer is read leniently, since a later version of the
//! protocol adds members, kinds, fields, values and refusal codes inside version 1.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::sign::Request;
use crate::text::Words;

const MAX_TEXT: usize = 4096;
const MAX_LIST: usize = 32;

/// A field value: null, a bool, an integer, a string of at most 4 KiB or a list of at most 32 such strings.
/// `Unknown` is what an answer held that this client does not know; it is never sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Text(String),
    List(Vec<String>),
    Unknown(Json),
}

impl Value {
    fn check(&self) -> Result<(), Words> {
        let long = |s: &String| s.len() > MAX_TEXT;
        match self {
            Value::Text(s) if long(s) => Err(Words(format!(
                "a text value may hold at most {MAX_TEXT} bytes"
            ))),
            Value::List(l) if l.len() > MAX_LIST || l.iter().any(long) => Err(Words(format!(
                "a list value may hold at most {MAX_LIST} texts of at most {MAX_TEXT} bytes each"
            ))),
            Value::Unknown(_) => Err(Words(
                "a value must be null, true, false, a whole number, text or a list of texts".into(),
            )),
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Join {
    pub workspace: String,
    pub code: String,
    pub public_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A node this client has open.
#[derive(Clone, Debug, Serialize)]
pub struct Here {
    pub node: String,
    pub kind: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Read {
    pub workspace: String,
    /// `null` the first time, then the last answer's `since` unchanged: its form is the server's own.
    pub since: Json,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub here: Option<Vec<Here>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Set {
    pub kind: String,
    pub id: String,
    pub field: String,
    pub expected: Value,
    pub value: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub workspace: String,
    pub change_id: String,
    pub made_at: i64,
    pub via: String,
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub for_member: Option<String>,
    pub sets: Vec<Set>,
}

impl Request for Join {
    const PATH: &'static str = "/v1/join";
    fn check(&self) -> Result<(), Words> {
        Ok(())
    }
}

impl Request for Read {
    const PATH: &'static str = "/v1/read";
    fn check(&self) -> Result<(), Words> {
        match (self.wait, &self.here) {
            (Some(w), _) if w > 25 => Err(Words("a read may wait at most 25 seconds".into())),
            (_, Some(h)) if h.len() > MAX_LIST => Err(Words(format!(
                "a read may name at most {MAX_LIST} open nodes"
            ))),
            _ => Ok(()),
        }
    }
}

impl Request for Change {
    const PATH: &'static str = "/v1/change";
    fn check(&self) -> Result<(), Words> {
        if self.via.len() > 128 {
            return Err(Words("a change's via may hold at most 128 bytes".into()));
        }
        if !(1..=MAX_LIST).contains(&self.sets.len()) {
            return Err(Words(format!("a change holds 1 to {MAX_LIST} sets")));
        }
        self.sets
            .iter()
            .try_for_each(|s| s.expected.check().and_then(|_| s.value.check()))
    }
}

/// What a join answers.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Joined {
    pub member: String,
    pub key: String,
}

/// Who made a record or last changed it, and when. `by`, `key` and `for` are null in the records the server makes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Provenance {
    pub position: u64,
    pub by: Option<String>,
    pub key: Option<String>,
    #[serde(rename = "for")]
    pub for_member: Option<String>,
    pub via: Option<String>,
    pub made_at: i64,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub kind: String,
    pub id: String,
    pub fields: BTreeMap<String, Value>,
    pub made: Provenance,
    pub changed: Provenance,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Removed {
    pub kind: String,
    pub id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Present {
    pub member: String,
    pub node: String,
    pub kind: String,
}

/// What a read answers.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ReadAnswer {
    pub whole: bool,
    pub records: Vec<Record>,
    pub removed: Vec<Removed>,
    pub names: BTreeMap<String, String>,
    pub present: Vec<Present>,
    pub since: Json,
    pub more: bool,
}

/// What the server did with one set.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum SetResult {
    Applied,
    Conflict {
        stored: Value,
    },
    #[serde(other)]
    Other,
}

/// What a change answers: one entry in `sets` for each set sent, in order.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Changed {
    pub change_id: String,
    pub position: u64,
    pub sets: Vec<SetResult>,
}

/// The code of a refusal (section 5). A code added later reads as `Other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    BadRequest,
    BadSignature,
    Clock,
    Replay,
    UnknownKey,
    Revoked,
    BadCode,
    NotAllowed,
    WrongWorkspace,
    UnsupportedVersion,
    TooLarge,
    TooManyReads,
    Unavailable,
    #[serde(other)]
    Other,
}

impl Code {
    /// Whether a client waits and sends the same again: `unavailable`, and a code this client does not know.
    pub fn is_unavailable(self) -> bool {
        matches!(self, Code::Unavailable | Code::Other)
    }
}

/// A refusal: a 4xx or 5xx answer's body. `now` comes with `clock`, `versions` with `unsupported_version`.
#[derive(Clone, Debug, Deserialize)]
pub struct Refusal {
    pub refused: Code,
    #[serde(default)]
    pub words: String,
    #[serde(default)]
    pub now: Option<i64>,
    #[serde(default)]
    pub versions: Option<Vec<String>>,
}
