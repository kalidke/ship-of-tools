//! The messages a hub needs to join a workspace, read it and change it (specification sections 4.1 to 4.4 and 5). A request carries exactly the members the
//! specification names, since the server refuses others; an answer is read leniently, since a later version of the
//! protocol adds members, kinds, fields, values and refusal codes inside version 1.

use std::collections::{BTreeMap, HashSet};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value as Json;

use crate::sign::Request;
use crate::text::Words;
use crate::Key;

const MAX_TEXT: usize = 4096;
const MAX_LIST: usize = 32;

/// A field value: null, a bool, an integer, a string of at most 4 KiB or a list of at most 32 such strings.
/// `Unknown` is what an answer held that this client does not know; it is never sent.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Text(String),
    List(Vec<String>),
    Unknown(Json),
}

/// Every integer of the protocol lies within plus or minus 2^53 - 1, which every JSON reader keeps exactly; times and
/// positions are not negative.
const MAX_SAFE: i64 = (1 << 53) - 1;

/// What a field value is made of: an integer past the bound, a number with a fraction, an object or a list of anything
/// but texts is `Unknown`, which reads and is never sent.
impl From<Json> for Value {
    fn from(json: Json) -> Value {
        let texts = |l: &[Json]| l.iter().map(|t| t.as_str().map(String::from)).collect();
        match json {
            Json::Null => Value::Null,
            Json::Bool(b) => Value::Bool(b),
            Json::String(s) => Value::Text(s),
            Json::Number(n) => match n.as_i64() {
                Some(i) if (-MAX_SAFE..=MAX_SAFE).contains(&i) => Value::Int(i),
                _ => Value::Unknown(Json::Number(n)),
            },
            Json::Array(l) => match texts(&l) {
                Some(texts) => Value::List(texts),
                None => Value::Unknown(Json::Array(l)),
            },
            other => Value::Unknown(other),
        }
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
        Json::deserialize(d).map(Value::from)
    }
}

/// A time or a position in an answer: within 0 and 2^53 - 1, or the answer is refused.
fn safe<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Copy + TryInto<i64>,
{
    let n = T::deserialize(d)?;
    match n.try_into() {
        Ok(i) if (0..=MAX_SAFE).contains(&i) => Ok(n),
        _ => Err(D::Error::custom(
            "a time or a position is within 0 and 2^53 - 1",
        )),
    }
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
            Value::Int(i) if !(-MAX_SAFE..=MAX_SAFE).contains(i) => Err(Words(
                "a whole number may be at most 2^53 - 1 either way".into(),
            )),
            Value::Unknown(_) => Err(Words(
                "a value must be null, true, false, a whole number, text or a list of texts".into(),
            )),
            _ => Ok(()),
        }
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
    /// `null` the first time, then the last answer's `since` unchanged: a string whose form is the server's own.
    pub since: Option<String>,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub workspace: String,
    pub change_id: String,
    pub made_at: i64,
    pub via: String,
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub for_member: Option<String>,
    pub sets: Vec<Set>,
}

/// The log (section 4.4): the changes from position `from` to `to`, newest first, optionally only those of records that
/// name `node`. A member left out is left out of the body.
#[derive(Clone, Debug, Serialize)]
pub struct Log {
    pub workspace: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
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

impl Request for Log {
    const PATH: &'static str = "/v1/log";
    fn check(&self) -> Result<(), Words> {
        match (self.from, self.to) {
            (Some(p), _) | (_, Some(p)) if p > MAX_SAFE as u64 => {
                Err(Words("a position is within 0 and 2^53 - 1".into()))
            }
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
        if !(0..=MAX_SAFE).contains(&self.made_at) {
            return Err(Words("a change's time is within 0 and 2^53 - 1".into()));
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
    #[serde(deserialize_with = "safe")]
    pub position: u64,
    pub by: Option<String>,
    pub key: Option<String>,
    #[serde(rename = "for")]
    pub for_member: Option<String>,
    /// Always there, and empty when the maker gave no words.
    pub via: String,
    #[serde(deserialize_with = "safe")]
    pub made_at: i64,
    #[serde(deserialize_with = "safe")]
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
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
    pub since: Option<String>,
    pub more: bool,
    /// The revision of the specification the server follows; none when the answer leaves it out or it is not a
    /// non-negative integer.
    #[serde(deserialize_with = "lenient_revision")]
    pub revision: Option<u64>,
}

fn lenient_revision<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    Ok(Json::deserialize(d)?.as_u64())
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
    #[serde(deserialize_with = "safe")]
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
            now: member("now")
                .as_i64()
                .filter(|t| (0..=MAX_SAFE).contains(t)),
            versions: serde_json::from_value(member("versions")).ok(),
        }
    }
}
