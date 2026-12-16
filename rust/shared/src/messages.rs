//! The messages a hub needs to join a workspace, read it and change it (specification sections 4.1 to 4.3 and 5). A request carries exactly the members the
//! specification names, since the server refuses others; an answer is read leniently, since a later version of the
//! protocol adds members, kinds, fields, values and refusal codes inside version 1.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::Value as Json;

use crate::sign::Request;
use crate::text::Words;
use crate::Key;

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

/// A read's position token: held as the exact JSON text the server sent, whatever its form, and sent back byte for byte.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Since(Box<RawValue>);

impl Since {
    /// A token from JSON text, kept as written; `None` when the text is not JSON.
    pub fn parse(text: &str) -> Option<Since> {
        RawValue::from_string(text.to_string()).ok().map(Since)
    }

    pub fn as_str(&self) -> &str {
        self.0.get()
    }
}

/// `null`: the first read's, which asks for the whole view.
impl Default for Since {
    fn default() -> Since {
        Since::parse("null").expect("null is JSON")
    }
}

impl PartialEq for Since {
    fn eq(&self, other: &Since) -> bool {
        self.as_str() == other.as_str()
    }
}

/// A join, made by `Key::join` so that its `public_key` is the key that signs it.
#[derive(Clone, Debug, Serialize)]
pub struct Join {
    workspace: String,
    code: String,
    public_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

impl Key {
    pub fn join(&self, workspace: &str, code: &str, label: Option<&str>) -> Join {
        Join {
            workspace: workspace.into(),
            code: code.into(),
            public_key: self.public_key_hex(),
            label: label.map(Into::into),
        }
    }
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
    pub since: Since,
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
        match &self.label {
            Some(label) if label.len() > MAX_TEXT => Err(Words(format!(
                "a key's label may hold at most {MAX_TEXT} bytes"
            ))),
            _ => Ok(()),
        }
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
        let mut seen = HashSet::new();
        self.sets.iter().try_for_each(|s| {
            if !seen.insert((&s.kind, &s.id, &s.field)) {
                return Err(Words(format!(
                    "a change sets the field {} of the {} {} more than once",
                    s.field, s.kind, s.id
                )));
            }
            s.expected.check().and_then(|_| s.value.check())
        })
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
    pub since: Since,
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
    /// Whether a client waits and sends the same again: `unavailable`, `too_many_reads` (section 5 says to wait as for
    /// `unavailable`) and a code this client does not know.
    pub fn is_unavailable(self) -> bool {
        matches!(self, Code::Unavailable | Code::TooManyReads | Code::Other)
    }
}

/// A refusal: a 4xx or 5xx answer's body. `now` comes with `clock`, `versions` with `unsupported_version`.
#[derive(Clone, Debug)]
pub struct Refusal {
    pub refused: Code,
    pub words: String,
    pub now: Option<i64>,
    pub versions: Option<Vec<String>>,
}

impl Refusal {
    /// The refusal in the body of an answer whose status was not 200. It never fails: a body that is not JSON, or
    /// whose `refused` is missing or is not text, is `Code::Other` (handled as `unavailable`, so it never drops a
    /// person's change), with words naming the status; a member that is not of its form reads as absent.
    pub fn read(status: u16, body: &[u8]) -> Refusal {
        let json: Json = serde_json::from_slice(body).unwrap_or(Json::Null);
        let member = |name: &str| json.get(name).cloned().unwrap_or(Json::Null);
        let words = match member("words") {
            Json::String(w) if !w.is_empty() => w,
            _ => format!("the server refused the request (status {status}) and gave no reason that can be read"),
        };
        Refusal {
            refused: serde_json::from_value(member("refused")).unwrap_or(Code::Other),
            words,
            now: member("now").as_i64(),
            versions: serde_json::from_value(member("versions")).ok(),
        }
    }
}
