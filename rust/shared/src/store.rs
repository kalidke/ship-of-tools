//! What a person's hub keeps between connections, in one folder per workspace: the copy of what the person may see
//! (`cache.json`) with the conflicts the server reported, and the queue of their changes not yet answered
//! (`outbox.json`). No network: a later change connects it to the server.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use sot_platform::host::paths::ensure_private_dir;
use sot_platform::host::{read_regular, write_durable_private};

use crate::text::{new_id, Words};
use crate::{
    Change, Changed, Code, ReadAnswer, Record, Refusal, Request, Set, SetResult, Since, Value,
};

const CACHE: &str = "cache.json";
const OUTBOX: &str = "outbox.json";
/// Each file's own version, so a later release can read or refuse an older file.
const VERSION: u32 = 1;
const MAX_CACHE: u64 = 256 << 20;
/// The queue holds at most 256 changes and 1 MiB of file; a file a little past that is damaged, not read.
const MAX_CHANGES: usize = 256;
const MAX_QUEUE: usize = 1 << 20;
const MAX_OUTBOX: u64 = 2 << 20;

/// The fields a person's change may set, by kind (specification section 6, without the fields only the server sets).
const SETTABLE: [(&str, &[&str]); 8] = [
    ("node", &["type", "name", "state"]),
    ("pointer", &["node", "type", "address", "role"]),
    ("right", &["node", "holder", "level"]),
    ("member", &["name"]),
    ("key", &["label", "revoked"]),
    (
        "invitation",
        &["code_hash", "expires", "node", "level", "name", "member"],
    ),
    ("task", &["node", "title", "state", "assignee", "date"]),
    ("server", &["addresses"]),
];

/// Why the store could not be opened or written, or a change not queued.
#[derive(Debug)]
pub enum StoreError {
    /// A file or the folder could not be read or written.
    Io(PathBuf, io::Error),
    /// The queue file exists and cannot be read. It is left as it is: it holds the person's unsent work.
    Damaged(PathBuf),
    /// A change this store will not queue, or an answer that is not the next change's: words for a person.
    Refused(Words),
    /// The queue holds 256 changes or 1 MiB already.
    Full(Words),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(path, e) => write!(f, "the file {} cannot be used: {e}", path.display()),
            StoreError::Damaged(path) => write!(
                f,
                "the file {} holds this computer's unsent changes and cannot be read; it was left as it is, so \
                 restore it from a backup or move it away to start with an empty queue",
                path.display()
            ),
            StoreError::Refused(w) | StoreError::Full(w) => w.fmt(f),
        }
    }
}

impl std::error::Error for StoreError {}

/// A change not yet answered. `workspace` and `for` are added when it is sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiting {
    pub change_id: String,
    pub made_at: i64,
    pub via: String,
    pub sets: Vec<Set>,
}

/// A set of an answered change that the server refused because the field no longer held `expected`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Conflict {
    pub change_id: String,
    pub kind: String,
    pub id: String,
    pub field: String,
    pub mine: Value,
    pub stored: Value,
}

/// A change the server refused as a whole after it was queued, kept until the person dismisses it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Refused {
    pub change_id: String,
    pub made_at: i64,
    pub sets: Vec<Set>,
    pub code: Code,
    pub words: String,
}

#[derive(Deserialize)]
struct CacheFile {
    version: u32,
    #[serde(default)]
    since: Since,
    #[serde(default)]
    records: Vec<Record>,
    #[serde(default)]
    names: BTreeMap<String, String>,
    #[serde(default)]
    conflicts: Vec<Conflict>,
    #[serde(default)]
    refused: Vec<Refused>,
}

#[derive(Serialize)]
struct CacheOut<'a> {
    version: u32,
    since: &'a Since,
    records: Vec<&'a Record>,
    names: &'a BTreeMap<String, String>,
    conflicts: &'a [Conflict],
    refused: &'a [Refused],
}

#[derive(Deserialize)]
struct OutboxFile {
    version: u32,
    changes: Vec<Waiting>,
}

/// A workspace's copy, queue and conflicts, with the revision a page asks after.
pub struct Store {
    folder: PathBuf,
    records: BTreeMap<(String, String), Record>,
    names: BTreeMap<String, String>,
    since: Since,
    conflicts: Vec<Conflict>,
    refused: Vec<Refused>,
    queue: Vec<Waiting>,
    dirty: bool,
    revision: u64,
}

impl Store {
    /// The store in `folder`, made there on first use. A copy that does not parse is renamed beside itself with
    /// `.damaged-<n>` and the store starts without it; a queue that does not parse refuses the open.
    pub fn open(folder: &Path) -> Result<Store, StoreError> {
        ensure_private_dir(folder).map_err(|e| StoreError::Io(folder.to_path_buf(), e))?;
        let mut store = Store {
            folder: folder.to_path_buf(),
            records: BTreeMap::new(),
            names: BTreeMap::new(),
            since: Since::default(),
            conflicts: Vec::new(),
            refused: Vec::new(),
            queue: Vec::new(),
            dirty: false,
            revision: 1,
        };
        let path = folder.join(OUTBOX);
        match read_regular(&path, MAX_OUTBOX) {
            Ok(text) => match serde_json::from_str::<OutboxFile>(&text) {
                Ok(file) if file.version == VERSION => store.queue = file.changes,
                _ => return Err(StoreError::Damaged(path)),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                return Err(StoreError::Damaged(path))
            }
            Err(e) => return Err(StoreError::Io(path, e)),
        }
        let path = folder.join(CACHE);
        match read_regular(&path, MAX_CACHE) {
            Ok(text) => match serde_json::from_str::<CacheFile>(&text) {
                Ok(file) if file.version == VERSION => store.take_cache(file),
                _ => store.set_aside(&path)?,
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) if e.kind() == io::ErrorKind::InvalidData => store.set_aside(&path)?,
            Err(e) => return Err(StoreError::Io(path, e)),
        }
        Ok(store)
    }

    fn take_cache(&mut self, file: CacheFile) {
        self.since = file.since;
        self.names = file.names;
        self.conflicts = file.conflicts;
        self.refused = file.refused;
        for r in file.records {
            self.records.insert((r.kind.clone(), r.id.clone()), r);
        }
    }

    /// Never a delete: the copy that did not parse stays beside its name for a person to look at.
    fn set_aside(&self, path: &Path) -> Result<(), StoreError> {
        let aside = (1..)
            .map(|n| path.with_extension(format!("json.damaged-{n}")))
            .find(|p| std::fs::symlink_metadata(p).is_err())
            .expect("an unused name");
        std::fs::rename(path, aside).map_err(|e| StoreError::Io(path.to_path_buf(), e))
    }

    /// The `since` the next read sends, unchanged from the last answer; `null` asks for the whole view.
    pub fn since(&self) -> &Since {
        &self.since
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Moves the revision for something the store cannot see: a connect or a disconnect.
    pub fn moved(&mut self) {
        self.revision += 1;
    }

    /// Applies a read's answer in memory. Returns whether anything a page shows changed. The caller calls `flush`.
    pub fn apply_read(&mut self, answer: &ReadAnswer) -> bool {
        let before = answer.whole.then(|| {
            (
                std::mem::take(&mut self.records),
                std::mem::take(&mut self.names),
            )
        });
        let mut changed = false;
        for r in &answer.records {
            let old = self
                .records
                .insert((r.kind.clone(), r.id.clone()), r.clone());
            changed |= old.as_ref() != Some(r);
        }
        for gone in &answer.removed {
            changed |= self
                .records
                .remove(&(gone.kind.clone(), gone.id.clone()))
                .is_some();
        }
        for (member, name) in &answer.names {
            changed |= self.names.insert(member.clone(), name.clone()).as_ref() != Some(name);
        }
        // A whole answer begins the view again: what was held, records and names, is dropped first.
        if let Some((records, names)) = before {
            changed = records != self.records || names != self.names;
        }
        self.dirty |= changed || self.since != answer.since;
        self.since = answer.since.clone();
        self.revision += u64::from(changed);
        changed
    }

    /// Writes the copy if a read changed it since the last write. The caller writes at most once every 2 s.
    pub fn flush(&mut self) -> Result<(), StoreError> {
        if !self.dirty {
            return Ok(());
        }
        // Written from typed values, not a JSON tree, so `since` keeps the server's own bytes.
        let file = CacheOut {
            version: VERSION,
            since: &self.since,
            records: self.records.values().collect(),
            names: &self.names,
            conflicts: &self.conflicts,
            refused: &self.refused,
        };
        self.write(CACHE, &serde_json::to_vec(&file).expect("the copy writes"))?;
        self.dirty = false;
        Ok(())
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), StoreError> {
        let path = self.folder.join(name);
        write_durable_private(&path, bytes).map_err(|e| StoreError::Io(path, e))
    }

    /// Queues a change: its sets are checked, a new id made, and the queue file written before this returns. The
    /// conflicts of the fields it sets are cleared. Returns the change's id.
    pub fn queue(&mut self, sets: Vec<Set>, made_at: i64, via: &str) -> Result<String, StoreError> {
        let change = Change {
            workspace: String::new(),
            change_id: new_id().map_err(StoreError::Refused)?,
            made_at,
            via: via.to_string(),
            for_member: None,
            sets,
        };
        change.check().map_err(StoreError::Refused)?;
        change.sets.iter().try_for_each(settable)?;
        let waiting = Waiting {
            change_id: change.change_id,
            made_at,
            via: change.via,
            sets: change.sets,
        };
        let bytes = self.outbox_bytes(self.queue.iter().chain([&waiting]));
        if self.queue.len() >= MAX_CHANGES || bytes.len() > MAX_QUEUE {
            return Err(StoreError::Full(Words(format!(
                "{MAX_CHANGES} changes or 1 MiB of changes are already waiting to be sent; try again when the \
                 server has answered some"
            ))));
        }
        let path = self.folder.join(OUTBOX);
        write_durable_private(&path, &bytes).map_err(|e| StoreError::Io(path, e))?;
        let cleared = self.conflicts.len();
        self.conflicts
            .retain(|c| !waiting.sets.iter().any(|s| is_of(c, s)));
        self.dirty |= self.conflicts.len() != cleared;
        let id = waiting.change_id.clone();
        self.queue.push(waiting);
        self.revision += 1;
        // A cleared conflict is written now when it can be; a failure leaves it for the next flush.
        let _ = self.flush();
        Ok(id)
    }

    fn outbox_bytes<'a>(&self, changes: impl Iterator<Item = &'a Waiting>) -> Vec<u8> {
        let changes: Vec<_> = changes.collect();
        serde_json::to_vec(&json!({"version": VERSION, "changes": changes}))
            .expect("a JSON value writes")
    }

    /// The oldest change not yet answered: the next to send, with the same id each time until it is answered.
    pub fn next(&self) -> Option<&Waiting> {
        self.queue.first()
    }

    /// The server's answer to the next change: each conflicting set is kept, the change leaves the queue, and both
    /// files are written (the copy first, so a crash between sends the change again and its answer is the same).
    pub fn answered(&mut self, answer: &Changed) -> Result<(), StoreError> {
        let Some(change) = self.queue.first() else {
            return Err(not_next());
        };
        if change.change_id != answer.change_id {
            return Err(not_next());
        }
        let mut kept = self.conflicts.clone();
        for (set, result) in change.sets.iter().zip(&answer.sets) {
            if let SetResult::Conflict { stored } = result {
                kept.retain(|c| !is_of(c, set));
                kept.push(Conflict {
                    change_id: change.change_id.clone(),
                    kind: set.kind.clone(),
                    id: set.id.clone(),
                    field: set.field.clone(),
                    mine: set.value.clone(),
                    stored: stored.clone(),
                });
            }
        }
        if kept != self.conflicts {
            self.conflicts = kept;
            self.dirty = true;
        }
        self.leave_queue()
    }

    /// The server refused the next change as a whole. A refusal that drops a change (`not_allowed`, `bad_request`,
    /// `bad_signature`, `too_large`) removes it from the queue and keeps it as refused until `dismiss`; returns whether
    /// it did. Any other refusal leaves the change first in the queue.
    pub fn refuse(&mut self, change_id: &str, refusal: &Refusal) -> Result<bool, StoreError> {
        let Some(change) = self.queue.first().filter(|c| c.change_id == change_id) else {
            return Err(not_next());
        };
        if !matches!(
            refusal.refused,
            Code::NotAllowed | Code::BadRequest | Code::BadSignature | Code::TooLarge
        ) {
            return Ok(false);
        }
        self.refused.push(Refused {
            change_id: change.change_id.clone(),
            made_at: change.made_at,
            sets: change.sets.clone(),
            code: refusal.refused,
            words: refusal.words.clone(),
        });
        self.dirty = true;
        self.leave_queue().map(|()| true)
    }

    /// Writes the copy, then the queue without its first change, as `answered` and `refuse` both leave it.
    fn leave_queue(&mut self) -> Result<(), StoreError> {
        self.flush()?;
        let bytes = self.outbox_bytes(self.queue.iter().skip(1));
        let path = self.folder.join(OUTBOX);
        write_durable_private(&path, &bytes).map_err(|e| StoreError::Io(path, e))?;
        self.queue.remove(0);
        self.revision += 1;
        Ok(())
    }

    /// Removes a change's refused entry and its conflicts, once the person has seen them. A change with nothing left
    /// is not an error and moves nothing.
    pub fn dismiss(&mut self, change_id: &str) -> Result<(), StoreError> {
        let held = self.refused.len() + self.conflicts.len();
        self.refused.retain(|r| r.change_id != change_id);
        self.conflicts.retain(|c| c.change_id != change_id);
        if self.refused.len() + self.conflicts.len() != held {
            self.dirty = true;
            self.flush()?;
            self.revision += 1;
        }
        Ok(())
    }

    /// What a page is shown of the store: the records, the names, the changes waiting, the conflicts and the refused changes.
    pub fn view(&self) -> Json {
        json!({
            "records": self.records.values().collect::<Vec<_>>(),
            "names": self.names,
            "waiting": self.queue.iter().map(|w| json!({
                "change_id": w.change_id, "made_at": w.made_at, "sets": w.sets,
            })).collect::<Vec<_>>(),
            "conflicts": self.conflicts,
            "refused": self.refused,
        })
    }
}

fn not_next() -> StoreError {
    StoreError::Refused(Words(
        "this answer is not for the next change in the queue".into(),
    ))
}

fn is_of(conflict: &Conflict, set: &Set) -> bool {
    (&conflict.kind, &conflict.id, &conflict.field) == (&set.kind, &set.id, &set.field)
}

/// A set naming a kind or field the specification does not know, or only the server sets, would be refused by the
/// server as `bad_request` after the person's change was queued; it is refused here instead.
fn settable(set: &Set) -> Result<(), StoreError> {
    let fields = SETTABLE.iter().find(|(kind, _)| *kind == set.kind);
    let refuse = |what: String| Err(StoreError::Refused(Words(what)));
    match fields {
        None => refuse(format!(
            "a set names the kind {:?}, which is not one a change may set",
            set.kind
        )),
        Some((_, fields)) if !fields.contains(&set.field.as_str()) => refuse(format!(
            "a set names the field {:?} of a {}, which is not one a change may set",
            set.field, set.kind
        )),
        Some(_) => Ok(()),
    }
}
