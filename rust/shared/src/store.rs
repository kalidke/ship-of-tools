//! What a person's hub keeps between connections, in one folder per workspace: the copy of what reads gave
//! (`cache.json`), and the person's own work (`outbox.json`): their changes not yet answered, the conflicts the server
//! reported for them and the changes it refused. No network: a later change connects it to the server.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sot_platform::host::paths::ensure_private_dir;
use sot_platform::host::{read_regular, write_durable_private};
use tokio::sync::watch;

use crate::address::{is_folder_address, is_repo_path, repository_address};
use crate::sign::MAX_BODY;
use crate::text::{is_address, is_id, new_id, Words};
use crate::{Change, Changed, Code, ReadAnswer, Record, Refusal, Request, Set, SetResult, Value};

const CACHE: &str = "cache.json";
const OUTBOX: &str = "outbox.json";
/// Each file's own version, so a later release can read or refuse an older file.
const VERSION: u32 = 1;
const MAX_CACHE: u64 = 256 << 20;
/// A change is queued only while the queue holds fewer than 256 changes and the outbox file would stay within 1 MiB.
const MAX_CHANGES: usize = 256;
const MAX_QUEUE: usize = 1 << 20;
/// What the outbox file may hold to be read. Past `MAX_QUEUE` only through answers: a conflict or a refusal cannot be
/// refused, and one answer adds at most about 280 KiB, so this holds the answers of a full queue.
pub(crate) const MAX_OUTBOX: u64 = 64 << 20;

/// The fields a person's change may set, by kind (specification section 6, without the fields only the server sets).
pub(crate) const SETTABLE: [(&str, &[&str]); 11] = [
    ("node", &["type", "name", "state", "top_level"]),
    ("pointer", &["node", "type", "address", "path", "role", "state"]),
    ("right", &["node", "holder", "level"]),
    ("member", &["name"]),
    ("key", &["label", "revoked"]),
    (
        "invitation",
        &["code_hash", "expires", "node", "level", "name", "member"],
    ),
    ("goal", &["node", "title", "met_when", "order", "state"]),
    (
        "task",
        &[
            "node",
            "title",
            "done_when",
            "goal",
            "state",
            "assignee",
            "by_person",
            "result",
            "date",
        ],
    ),
    ("note", &["node", "on", "text"]),
    ("link", &["node", "to", "type", "state"]),
    ("server", &["addresses"]),
];

/// Each kind of record to the fields a change may set, written from `SETTABLE`, the one table `queue` checks against:
/// what a client reads to learn what this hub's check takes. With the server's revision known, a kind and a field that
/// `needs_revision` says a later revision added are left out, and a kind with no field left; unknown, the whole table.
pub fn settable(server: Option<u64>) -> serde_json::Value {
    let known = |kind: &str, field: &str| match (added_in(kind, field), server) {
        (Some(n), Some(revision)) => revision >= u64::from(n),
        _ => true,
    };
    SETTABLE
        .iter()
        .map(|(kind, fields)| (*kind, fields.iter().filter(|f| known(kind, f)).collect::<Vec<_>>()))
        .filter(|(_, fields)| !fields.is_empty())
        .map(|(kind, fields)| (kind.to_string(), serde_json::json!(fields)))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// The fields that revision 8 of the specification added to kinds revision 7 had.
const ADDED_IN_8: [(&str, &str); 6] = [
    ("task", "done_when"),
    ("task", "goal"),
    ("task", "by_person"),
    ("task", "result"),
    ("pointer", "path"),
    ("pointer", "state"),
];

/// The revision of the specification that added a kind or a field, 8, 9 or 11, or none when it is of revision 7 or earlier.
fn added_in(kind: &str, field: &str) -> Option<u8> {
    if kind == "link" {
        return Some(9);
    }
    // A member's own list of node ids in their order: the server alone checks whose node it is on, its length and that it is set whole.
    if (kind, field) == ("node", "top_level") {
        return Some(11);
    }
    (matches!(kind, "goal" | "note") || ADDED_IN_8.contains(&(kind, field))).then_some(8)
}

/// The revision of the specification that added what `set` names (a kind, a field or the task state `ready`), 8, 9 or 11, or
/// none when the set is of revision 7 or earlier. A server older than that revision refuses it as `bad_request`, as it
/// refuses everything it does not know.
pub fn needs_revision(set: &Set) -> Option<u8> {
    added_in(&set.kind, &set.field).or_else(|| {
        (set.kind == "task" && set.field == "state" && set.value == Value::Text("ready".into())).then_some(8)
    })
}

/// Why the store could not be opened or written, or a change not queued.
#[derive(Debug)]
pub enum StoreError {
    /// A file or the folder could not be read or written.
    Io(PathBuf, io::Error),
    /// The outbox file exists and cannot be read. It is left as it is: it holds the person's unsent work.
    Damaged(PathBuf),
    /// A change this store will not queue, or an answer that is not the next change's: words for a person.
    Refused(Words),
    /// The outbox holds 256 changes or 1 MiB already.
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
    since: Option<String>,
    records: Vec<Record>,
    names: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct CacheOut<'a> {
    version: u32,
    since: &'a Option<String>,
    records: Vec<&'a Record>,
    names: &'a BTreeMap<String, String>,
}

/// A change the server answered whose applied sets no read has brought yet: kept, off the queue and never sent again,
/// until the copy holds them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Answered {
    change_id: String,
    made_at: i64,
    /// The position the server gave the change.
    position: u64,
    /// The sets the server applied, not the ones it held back.
    sets: Vec<Set>,
    /// The place of this answer among those recorded by this open store, from 1; 0 for one read from the file, which
    /// counts as recorded before any read of this process. In memory only.
    #[serde(skip)]
    order: u64,
}

/// The person's own work, the whole of `outbox.json`: written whole by every operation on it, in memory only after the
/// write has returned.
#[derive(Clone, Serialize, Deserialize)]
struct Outbox {
    version: u32,
    /// Each as it is sent, `workspace` and `for` included, oldest first.
    changes: Vec<Change>,
    /// Oldest first; a file written before this member existed has none.
    #[serde(default)]
    answered: Vec<Answered>,
    conflicts: Vec<Conflict>,
    refused: Vec<Refused>,
}

/// What a page is shown of the store, as the specification's read answer and the page verbs give it.
#[derive(Serialize)]
pub struct View<'a> {
    records: Vec<&'a Record>,
    names: &'a BTreeMap<String, String>,
    #[serde(flatten)]
    own: OwnWork<'a>,
}

/// The person's own work as a page is shown it: the changes waiting, the conflicts and the refused changes.
#[derive(Serialize)]
pub struct OwnWork<'a> {
    /// The answered changes the copy does not hold yet, then the queue.
    waiting: Vec<Pending<'a>>,
    conflicts: &'a [Conflict],
    refused: &'a [Refused],
}

#[derive(Serialize)]
struct Pending<'a> {
    change_id: &'a str,
    made_at: i64,
    sets: &'a [Set],
    /// True for a change the server has answered and no read has brought into the copy; left out otherwise.
    #[serde(skip_serializing_if = "is_false")]
    answered: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A workspace's copy and the person's own work, with the revision a page asks after.
pub struct Store {
    folder: PathBuf,
    workspace: String,
    member: String,
    records: BTreeMap<(String, String), Record>,
    names: BTreeMap<String, String>,
    since: Option<String>,
    mine: Outbox,
    dirty: bool,
    /// The answered changes the copy now holds, released from the outbox by the next `flush`, once the copy is written.
    settled: Vec<String>,
    /// Records a read removed and none has given back since, in memory only: an answered change on one is held by the
    /// copy as far as it ever will be.
    gone: BTreeSet<(String, String)>,
    /// How many answers this open store has recorded: what `recorded` gives.
    recorded: u64,
    /// The one count of everything a page or a window shows of this store. It is held in the channel it is told on, so it
    /// cannot move without telling (`revisions`).
    revision: watch::Sender<u64>,
    /// The revision of the specification the last read said the server follows, in memory only: the next read, which
    /// a link makes at once, gives it again, and a copy written by an older hub has no place for it.
    server: Option<u64>,
}

impl Store {
    /// The store in `folder` for `workspace` and the person's `member` id, made there on first use. A copy that does
    /// not parse is renamed beside itself with `.damaged-<n>` and the store starts without it; an outbox that does not
    /// parse refuses the open. The revision starts at the clock in milliseconds, so no open repeats a number an
    /// earlier one gave.
    pub fn open(folder: &Path, workspace: &str, member: &str) -> Result<Store, StoreError> {
        ensure_private_dir(folder).map_err(|e| StoreError::Io(folder.to_path_buf(), e))?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let mut store = Store {
            folder: folder.to_path_buf(),
            workspace: workspace.into(),
            member: member.into(),
            records: BTreeMap::new(),
            names: BTreeMap::new(),
            since: None,
            mine: Outbox {
                version: VERSION,
                changes: Vec::new(),
                answered: Vec::new(),
                conflicts: Vec::new(),
                refused: Vec::new(),
            },
            dirty: false,
            settled: Vec::new(),
            gone: BTreeSet::new(),
            recorded: 0,
            revision: watch::Sender::new(now.map_or(1, |d| d.as_millis() as u64)),
            server: None,
        };
        let path = folder.join(OUTBOX);
        match read_regular(&path, MAX_OUTBOX) {
            Ok(text) => match serde_json::from_str::<Outbox>(&text) {
                Ok(file) if file.version == VERSION => store.mine = file,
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

    /// The workspace's id, as the store was opened with it.
    pub fn workspace(&self) -> &str {
        &self.workspace
    }

    /// The person's member id, as the store was opened with it: the one every change is queued `for`.
    pub fn member(&self) -> &str {
        &self.member
    }

    /// The usable addresses (`is_address`) of the workspace's `server` record when the copy holds it, in its order; none
    /// when it holds none (specification section 6).
    pub fn addresses(&self) -> Option<Vec<String>> {
        let key = ("server".to_string(), self.workspace.clone());
        let Value::List(list) = self.records.get(&key)?.fields.get("addresses")? else {
            return None;
        };
        let usable: Vec<String> = list.iter().filter(|a| is_address(a)).cloned().collect();
        (!usable.is_empty()).then_some(usable)
    }

    /// The record of this kind and id in the copy, as the last read gave it.
    pub fn record(&self, kind: &str, id: &str) -> Option<&Record> {
        self.records.get(&(kind.to_string(), id.to_string()))
    }

    /// The records of one kind in the copy, in id order.
    pub fn records_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Record> {
        self.records.values().filter(move |r| r.kind == kind)
    }

    /// The server's refusal of the change with this id, while the person has not dismissed it.
    pub fn refused(&self, change_id: &str) -> Option<&Refused> {
        self.mine.refused.iter().find(|r| r.change_id == change_id)
    }

    /// Whether the change with this id is still in the queue: queued and not yet answered or refused by the server. An
    /// answered change the copy does not hold yet is not.
    pub fn is_waiting(&self, change_id: &str) -> bool {
        self.mine.changes.iter().any(|c| c.change_id == change_id)
    }

    /// The conflicts the server's answer to the change with this id left, until the person dismisses them or sets the
    /// field again.
    pub fn conflicts_of<'a>(&'a self, change_id: &'a str) -> impl Iterator<Item = &'a Conflict> {
        self.mine.conflicts.iter().filter(move |c| c.change_id == change_id)
    }

    /// The `since` the next read sends, unchanged from the last answer; `None` asks for the whole view.
    pub fn since(&self) -> Option<&str> {
        self.since.as_deref()
    }

    pub fn revision(&self) -> u64 {
        *self.revision.borrow()
    }

    /// Wakes whenever the revision moves, whatever moved it; several moves before a look are one. It holds nothing of the
    /// store, and ends with it.
    pub fn revisions(&self) -> watch::Receiver<u64> {
        self.revision.subscribe()
    }

    /// The revision of the specification the server's last read said it follows; none while unknown.
    pub fn server_revision(&self) -> Option<u64> {
        self.server
    }

    /// Whether the server keeps links, which the project tree's starting set rests on: its revision is known and is at
    /// least the one that added the record `link`. Unknown is no: a server of revision 9 or earlier does not say its
    /// revision, and the copy of one that keeps links shows no link to a person with no right on the workspace's node, so
    /// neither the unknown revision nor the copy's records can say that links are kept. Not `settable`'s question, which an
    /// unknown revision answers with the whole table.
    pub fn server_keeps_links(&self) -> bool {
        let added = added_in("link", "node").map(u64::from);
        matches!((self.server, added), (Some(server), Some(added)) if server >= added)
    }

    /// Moves the revision for something the store cannot see: a connect or a disconnect.
    pub fn moved(&mut self) {
        self.revision.send_modify(|r| *r += 1);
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
        if answer.whole {
            self.gone.clear();
        }
        for r in &answer.records {
            self.gone.remove(&(r.kind.clone(), r.id.clone()));
            let old = self
                .records
                .insert((r.kind.clone(), r.id.clone()), r.clone());
            changed |= old.as_ref() != Some(r);
        }
        for gone in &answer.removed {
            self.gone.insert((gone.kind.clone(), gone.id.clone()));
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
        self.settle();
        self.dirty |= changed || self.since != answer.since;
        self.since = answer.since.clone();
        // The server's revision is whatever the last answer said, an absent one included. It is not in the copy's file,
        // so it moves the page's count and writes nothing.
        changed |= std::mem::replace(&mut self.server, answer.revision) != answer.revision;
        if changed {
            self.moved();
        }
        changed
    }

    /// How many answers this open store has recorded. A caller notes it before it sends a read and gives it to
    /// `reached` when that read's answer is complete.
    pub fn recorded(&self) -> u64 {
        self.recorded
    }

    /// A read noted `noted` (`recorded`) before it was sent, and its answer is complete and applied: every answered
    /// change recorded at or before that note is marked held, whether or not any record shows it. The server applies a
    /// change before it answers it, and a read sent after that answer is recorded answers from the server's state at
    /// or after it received the read, so the answer reflects the change or whatever replaced it, also for a record the
    /// member cannot see. A read cut with more to come is complete only at its last part, and the note that counts is
    /// the one made before its first part was sent. Marks leave the outbox at `flush`, as `apply_read`'s do.
    pub fn reached(&mut self, noted: u64) {
        for a in self.mine.answered.iter().filter(|a| a.order <= noted) {
            if !self.settled.contains(&a.change_id) {
                self.settled.push(a.change_id.clone());
            }
        }
    }

    /// Marks the answered changes the copy holds now. A set is held when its record in the copy carries the change's
    /// position or a later one, or holds the set's value already (a set that changed nothing leaves its record's
    /// position where it was), or the record was removed by a read; a change is held when all its sets are, and no
    /// earlier answered change that is not held sets the same field, since the copy's value could be that one's. The
    /// marks are added to, never replaced, and the changes leave the outbox only at `flush`, after the copy is on disk.
    /// The protocol tells a read's position nowhere (a read's `since` is the server's own form), so this is judged
    /// from the records.
    fn settle(&mut self) {
        let mut open: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
        for a in &self.mine.answered {
            let key = |s: &'_ Set| -> (String, String) { (s.kind.clone(), s.id.clone()) };
            let arrived = self.settled.contains(&a.change_id)
                || a.sets.iter().all(|set| {
                    let field = (set.kind.as_str(), set.id.as_str(), set.field.as_str());
                    let record = self.records.get(&key(set));
                    !open.contains(&field)
                        && match record {
                            Some(r) => {
                                r.changed.position >= a.position
                                    || r.fields.get(&set.field).unwrap_or(&Value::Null) == &set.value
                            }
                            None => set.value == Value::Null || self.gone.contains(&key(set)),
                        }
                });
            if arrived {
                if !self.settled.contains(&a.change_id) {
                    self.settled.push(a.change_id.clone());
                }
            } else {
                open.extend(a.sets.iter().map(|s| (s.kind.as_str(), s.id.as_str(), s.field.as_str())));
            }
        }
    }

    /// Writes the copy if a read changed it since the last write, and then drops from the outbox the answered changes
    /// the copy holds; only this writes the copy. The caller writes at most once every 2 s.
    pub fn flush(&mut self) -> Result<(), StoreError> {
        if self.dirty {
            self.write_copy()?;
        }
        if self.settled.is_empty() {
            return Ok(());
        }
        let mut next = self.mine.clone();
        next.answered.retain(|a| !self.settled.contains(&a.change_id));
        self.commit_now(next)?;
        self.settled.clear();
        Ok(())
    }

    fn write_copy(&mut self) -> Result<(), StoreError> {
        let file = CacheOut {
            version: VERSION,
            since: &self.since,
            records: self.records.values().collect(),
            names: &self.names,
        };
        let path = self.folder.join(CACHE);
        let bytes = serde_json::to_vec(&file).expect("the copy writes");
        write_durable_private(&path, &bytes).map_err(|e| StoreError::Io(path, e))?;
        self.dirty = false;
        Ok(())
    }

    /// Writes `next` as the whole outbox and only then holds it in memory and moves the revision, so a failed write
    /// changes nothing a page sees.
    fn commit(&mut self, next: Outbox, bytes: Vec<u8>) -> Result<(), StoreError> {
        let path = self.folder.join(OUTBOX);
        write_durable_private(&path, &bytes).map_err(|e| StoreError::Io(path, e))?;
        self.mine = next;
        self.moved();
        Ok(())
    }

    fn commit_now(&mut self, next: Outbox) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec(&next).expect("the outbox writes");
        self.commit(next, bytes)
    }

    /// Queues a change as it will be sent: `workspace` and `for` included, its sets checked, its id new, its body within
    /// what can be signed. The outbox is written before this returns; the conflicts of the fields it sets are cleared
    /// in the same write. Returns the change's id.
    pub fn queue(&mut self, mut sets: Vec<Set>, made_at: i64, via: &str) -> Result<String, StoreError> {
        self.pointer_forms(&mut sets)?;
        let change = Change {
            workspace: self.workspace.clone(),
            change_id: new_id().map_err(StoreError::Refused)?,
            made_at,
            via: via.to_string(),
            for_member: Some(self.member.clone()),
            sets,
        };
        change.check().map_err(StoreError::Refused)?;
        change.sets.iter().try_for_each(check_settable)?;
        self.check_revision(&change.sets)?;
        self.check_links(&change.sets)?;
        let size = serde_json::to_vec(&change).expect("a change writes").len();
        if size > MAX_BODY {
            return Err(StoreError::Refused(Words(format!(
                "this change is {size} bytes and a change may hold at most {MAX_BODY}; make it in smaller changes"
            ))));
        }
        let id = change.change_id.clone();
        let mut next = self.mine.clone();
        next.conflicts
            .retain(|c| !change.sets.iter().any(|s| is_of(c, s)));
        next.changes.push(change);
        let bytes = serde_json::to_vec(&next).expect("the outbox writes");
        if self.mine.changes.len() >= MAX_CHANGES || bytes.len() > MAX_QUEUE {
            return Err(StoreError::Full(Words(format!(
                "{MAX_CHANGES} changes or 1 MiB of waiting, refused and conflicting changes are already kept; dismiss \
                 the refused changes and conflicts you have seen, or try again when the server has answered some"
            ))));
        }
        self.commit(next, bytes)?;
        Ok(id)
    }

    /// A set naming what the server's revision lacks is refused here, with words naming both revisions: the server would
    /// refuse it as `bad_request`. Unknown, nothing is refused. A change queued before the revision was known stays in
    /// the queue and the server's own refusal reaches the person.
    fn check_revision(&self, sets: &[Set]) -> Result<(), StoreError> {
        let Some(server) = self.server else { return Ok(()) };
        for set in sets {
            let Some(needs) = needs_revision(set).filter(|n| u64::from(*n) > server) else { continue };
            return Err(StoreError::Refused(Words(format!(
                "this change sets {}, which came with revision {needs} of the protocol; the server follows revision {server}, so it would refuse it. Ask whoever runs the server to update it",
                what_came(set)
            ))));
        }
        Ok(())
    }

    /// The forms a pointer's address and `path` are written in, the one place a change's sets are made to have them (the page's
    /// verb and a session's both queue through here): a repository pointer's `address` is made from the git remote it is
    /// given, a folder pointer's must be an absolute folder address, a repository pointer's `path` a folder from the
    /// repository's top. The pointer's type is the one a set of the same change gives it, else the stored record's; a pointer
    /// of another or an unknown type is left as given, since the server checks no form and only these two are matched.
    fn pointer_forms(&self, sets: &mut [Set]) -> Result<(), StoreError> {
        let typed = |sets: &[Set], id: &str| -> Option<String> {
            let given = sets.iter().find(|s| s.kind == "pointer" && s.id == id && s.field == "type");
            match given.map(|s| &s.value) {
                Some(Value::Text(t)) => Some(t.clone()),
                Some(_) => None,
                None => match self.record("pointer", id)?.fields.get("type") {
                    Some(Value::Text(t)) => Some(t.clone()),
                    _ => None,
                },
            }
        };
        let refuse = |what: String| Err(StoreError::Refused(Words(what)));
        for n in 0..sets.len() {
            let set = &sets[n];
            let (true, Value::Text(text)) = (set.kind == "pointer" && (set.field == "address" || set.field == "path"), &set.value) else { continue };
            let (text, id, field) = (text.clone(), set.id.clone(), set.field.clone());
            let kind = typed(sets, &id);
            match (kind.as_deref(), field.as_str()) {
                (Some("repository"), "address") => match repository_address(&text) {
                    Some(address) => sets[n].value = Value::Text(address),
                    None => return refuse(format!("{text:?} is not a repository's address or a git remote; use the remote's url, such as the one `git remote get-url origin` prints")),
                },
                (Some("folder"), "address") if !is_folder_address(&text) => {
                    return refuse(format!("{text:?} is not a folder's address: it must be absolute, with no `.`, `..` or empty part and no trailing `/`"));
                }
                (Some("repository"), "path") if !is_repo_path(&text) => {
                    return refuse(format!("{text:?} is not a path in a repository: it must name a folder from the repository's top, with no leading or trailing `/`, no `.`, `..` or empty part"));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The forms of a link's fields: `node` and `to` are ids, `type` is one word of 1 to 32 lowercase letters, digits and
    /// `_` that starts with a letter, and `state` is `active`, `ended` or null. A change that gives any of `node`, `to`
    /// and `type` for a link gives all three, as a link's make does; the server refuses a later change to one of them, as
    /// it does for any fixed field, and whether `to` is a node the maker may see only it knows.
    fn check_links(&self, sets: &[Set]) -> Result<(), StoreError> {
        let refuse = |what: String| Err(StoreError::Refused(Words(what)));
        let mut seen: Vec<&str> = Vec::new();
        for set in sets.iter().filter(|s| s.kind == "link") {
            let ok = match (set.field.as_str(), &set.value) {
                ("node" | "to", Value::Text(t)) => is_id(t),
                ("type", Value::Text(t)) => is_link_type(t),
                ("state", Value::Null) => true,
                ("state", Value::Text(t)) => t == "active" || t == "ended",
                _ => false,
            };
            if !ok {
                return refuse(match set.field.as_str() {
                    "node" | "to" => format!("a link's {} is the id of a node (32 lowercase hex digits)", set.field),
                    "type" => "a link's type is a single lowercase word of 1 to 32 characters (letters, digits, `_`) that begins with a letter, such as part_of or depends_on".to_string(),
                    _ => "a link's state is active or ended".to_string(),
                });
            }
            let fixed = |s: &Set| matches!(s.field.as_str(), "node" | "to" | "type");
            if !fixed(set) || seen.contains(&set.id.as_str()) {
                continue;
            }
            seen.push(&set.id);
            for field in ["node", "to", "type"] {
                if !sets.iter().any(|s| s.kind == "link" && s.id == set.id && s.field == field) {
                    return refuse(format!("a change that sets a link's node, to or type sets all three; it gives no {field} for the link {}", set.id));
                }
            }
        }
        Ok(())
    }

    /// The oldest change not yet answered, exactly as it is signed and sent: the same bytes each time until the
    /// server answers it, so a resend is the first send again.
    pub fn next(&self) -> Option<&Change> {
        self.mine.changes.first()
    }

    /// The first change of `next`, or the refusal of a caller that answers another.
    fn first_is(&self, change_id: &str) -> Result<&Change, StoreError> {
        self.mine
            .changes
            .first()
            .filter(|c| c.change_id == change_id)
            .ok_or_else(not_next)
    }

    /// The server's answer to the next change: each conflicting set is kept, any refused entry of the change is
    /// dropped (a resend judged again), and the change leaves the queue, in one write. The sets the server applied stay,
    /// as an answered change, until a read has brought them into the copy (`flush` drops it then), so no answer the hub
    /// gives holds the change nowhere; the hub writes no record itself, since the server alone gives a record's position,
    /// time and the effects the change had.
    pub fn answered(&mut self, answer: &Changed) -> Result<(), StoreError> {
        let change = self.first_is(&answer.change_id)?;
        let mut next = self.mine.clone();
        let mut applied = Vec::new();
        for (set, result) in change.sets.iter().zip(&answer.sets) {
            if !matches!(result, SetResult::Conflict { .. }) {
                applied.push(set.clone());
            }
            if let SetResult::Conflict { stored } = result {
                next.conflicts.retain(|c| !is_of(c, set));
                next.conflicts.push(Conflict {
                    change_id: change.change_id.clone(),
                    kind: set.kind.clone(),
                    id: set.id.clone(),
                    field: set.field.clone(),
                    mine: set.value.clone(),
                    stored: stored.clone(),
                });
            }
        }
        next.refused.retain(|r| r.change_id != answer.change_id);
        if !applied.is_empty() {
            next.answered.push(Answered {
                change_id: change.change_id.clone(),
                made_at: change.made_at,
                position: answer.position,
                sets: applied,
                order: self.recorded + 1,
            });
        }
        next.changes.remove(0);
        self.commit_now(next)?;
        self.recorded += 1;
        self.settle();
        Ok(())
    }

    /// The server refused the next change as a whole. A refusal that drops a change (`not_allowed`, `bad_request`,
    /// `bad_signature`, `too_large`) removes it from the queue and keeps it as refused until `dismiss`, in one write,
    /// replacing any refused entry of the same change; returns whether it did. Any other refusal leaves the change
    /// first in the queue.
    pub fn refuse(&mut self, change_id: &str, refusal: &Refusal) -> Result<bool, StoreError> {
        let change = self.first_is(change_id)?;
        if !matches!(
            refusal.refused,
            Code::NotAllowed | Code::BadRequest | Code::BadSignature | Code::TooLarge
        ) {
            return Ok(false);
        }
        let mut next = self.mine.clone();
        next.refused.retain(|r| r.change_id != change_id);
        next.refused.push(Refused {
            change_id: change.change_id.clone(),
            made_at: change.made_at,
            sets: change.sets.clone(),
            code: refusal.refused,
            words: refusal.words.clone(),
        });
        next.changes.remove(0);
        self.commit_now(next).map(|()| true)
    }

    /// Removes a change's refused entry and its conflicts, once the person has seen them. A change with nothing left
    /// is not an error and moves nothing.
    pub fn dismiss(&mut self, change_id: &str) -> Result<(), StoreError> {
        let mut next = self.mine.clone();
        next.refused.retain(|r| r.change_id != change_id);
        next.conflicts.retain(|c| c.change_id != change_id);
        if next.refused.len() + next.conflicts.len()
            == self.mine.refused.len() + self.mine.conflicts.len()
        {
            return Ok(());
        }
        self.commit_now(next)
    }

    /// What a page is shown of the store: the records, the names, the changes waiting, the conflicts and the refused
    /// changes. It borrows the store, so a caller serializes it without a copy.
    pub fn view(&self) -> View<'_> {
        View {
            records: self.records.values().collect(),
            names: &self.names,
            own: self.own_work(),
        }
    }

    /// The person's own work alone: the changes waiting, the conflicts and the refused changes.
    pub fn own_work(&self) -> OwnWork<'_> {
        OwnWork {
            waiting: (self.mine.answered.iter())
                .map(|a| Pending {
                    change_id: &a.change_id,
                    made_at: a.made_at,
                    sets: &a.sets,
                    answered: true,
                })
                .chain((self.mine.changes.iter()).map(|c| Pending {
                    change_id: &c.change_id,
                    made_at: c.made_at,
                    sets: &c.sets,
                    answered: false,
                }))
                .collect(),
            conflicts: &self.mine.conflicts,
            refused: &self.mine.refused,
        }
    }

    /// The names of the members the copy's records name, by member id.
    pub fn names(&self) -> &BTreeMap<String, String> {
        &self.names
    }
}

/// What a set names that a later revision added, in words: the kind, the value `ready`, or the field.
fn what_came(set: &Set) -> String {
    match (set.kind.as_str(), set.field.as_str()) {
        ("link" | "goal" | "note", _) => format!("a {} record", set.kind),
        ("task", "state") => "the task state ready".to_string(),
        _ => format!("the field {} of a {}", set.field, set.kind),
    }
}

/// A link's `type`: a single word, 1 to 32 characters, of lowercase letters, digits and `_`, beginning with a letter.
fn is_link_type(text: &str) -> bool {
    (1..=32).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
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
fn check_settable(set: &Set) -> Result<(), StoreError> {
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
