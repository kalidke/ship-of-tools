//! The daemon as a client of one shared workspace (contract: `rust/shared/CLAUDE.md`, "The daemon's half"): a person
//! joins with an invitation, the link is kept running across restarts, and the page verbs read and change the records
//! through the link's store. At most one workspace; its folder is `<state>/shared/<workspace id>/`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sot_platform::host::{read_regular, write_durable_private};
use sot_protocol::reply::HandlerOutput;
use sot_protocol::{op, Frame};
use sot_shared::{is_id, Client, Code, Invitation, Joined, Key, Link, LinkState, Pin, Refusal, Set, SharedStore, Store, StoreError};
use tokio::runtime::Handle;
use tokio::sync::Mutex as AsyncMutex;
use tokio::time::timeout;

use crate::lifecycle::retire::Participant;
use crate::pages::site::verbs::{SharedAnswer, SharedCode, SharedOps, SharedRefusal};

/// The one small file of a joined workspace, beside its key and the store's two files.
const JOINED: &str = "joined.json";
const MAX_JOINED: u64 = 64 << 10;
/// A join, from the first address to the last, ends within this.
const JOIN_WITHIN: Duration = Duration::from_secs(30);
/// How long an operation waits for the store, a little past the page's own 5 s answer, so the page always answers first.
const STORE_WAIT: Duration = Duration::from_secs(6);
/// How long a join waits for the operations still holding the workspace it replaces: each holds it at most `STORE_WAIT`.
const LET_GO_WITHIN: Duration = Duration::from_secs(10);
const NOT_JOINED: &str = "this daemon has joined no shared workspace; join one with `sotd shared join`, giving the invitation on standard input";

/// What a joined workspace needs at the next start: the workspace, the person's member id there, the server's certificate
/// hash and the invitation's addresses, which the link tries after the server record's.
#[derive(Serialize, Deserialize)]
struct Membership {
    version: u32,
    workspace: String,
    member: String,
    pin: String,
    addresses: Vec<String>,
}

/// A started workspace: its link, which owns the store (and with it the member's id).
struct Running {
    workspace: String,
    link: Link,
}

pub(crate) struct SharedService {
    root: PathBuf,
    running: Mutex<Option<Arc<Running>>>,
    /// Why a workspace on disk is not running, in words; set at the start, never by a delete.
    trouble: Mutex<Option<String>>,
    /// One join at a time.
    joining: AsyncMutex<()>,
    closed: AtomicBool,
    /// The running workspace the end let go of, which is retired once nothing holds it.
    ended: Mutex<Weak<Running>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// A step of disk work on the blocking pool.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(|_| "the work did not finish".to_string())?
}

impl SharedService {
    pub(crate) fn new(root: PathBuf) -> Arc<Self> {
        Arc::new(SharedService {
            root,
            running: Mutex::new(None),
            trouble: Mutex::new(None),
            joining: AsyncMutex::new(()),
            closed: AtomicBool::new(false),
            ended: Mutex::new(Weak::new()),
        })
    }

    /// The service with the workspace its folder holds started, when there is one. A folder that cannot be used is
    /// logged and kept in `trouble`, and is never deleted.
    pub(crate) async fn boot(root: PathBuf) -> Arc<Self> {
        let service = Self::new(root);
        if let Err(words) = service.restore().await {
            tracing::warn!(%words, "shared workspace: not started");
        }
        service
    }

    /// Opens the joined folder again, when there is one, and sets or clears `trouble` from the result.
    async fn restore(&self) -> Result<(), String> {
        let opened = self.reopen().await;
        *lock(&self.trouble) = opened.clone().err();
        opened
    }

    async fn reopen(&self) -> Result<(), String> {
        let root = self.root.clone();
        let Some(m) = blocking(move || read_membership(&root)).await? else { return Ok(()) };
        let folder = self.root.join(&m.workspace);
        let (key, store) = {
            let (folder, m) = (folder.clone(), (m.workspace.clone(), m.member.clone()));
            blocking(move || {
                let key = folder.join("key");
                std::fs::symlink_metadata(&key).map_err(|e| format!("the key file {} cannot be used: {e}; a new key would end this computer's membership", key.display()))?;
                let key = Key::load_or_make(&folder).map_err(|e| e.to_string())?;
                Ok((key, Store::open(&folder, &m.0, &m.1).map_err(|e| e.to_string())?))
            })
            .await?
        };
        self.install(launch(&m, key, Arc::new(AsyncMutex::new(store))).await?)
    }

    fn current(&self) -> Option<Arc<Running>> {
        lock(&self.running).clone()
    }

    /// Puts a started workspace in service, unless the daemon's end has begun.
    fn install(&self, running: Arc<Running>) -> Result<(), String> {
        let mut slot = lock(&self.running);
        if self.closed.load(Ordering::SeqCst) {
            return Err("the daemon is ending".into());
        }
        tracing::info!(workspace = %running.workspace, "shared workspace: started");
        *slot = Some(running);
        Ok(())
    }

    /// `sotd shared join`'s work: the workspace and the member joined, or words. The store of the same workspace joined
    /// again is kept (one opener of its folder) and its link replaced; another workspace is refused. A joined folder
    /// that is not running is opened again first, so a folder put right since the start joins without a restart.
    pub(crate) async fn join(&self, text: &str) -> Result<(String, String), String> {
        let invitation = Invitation::decode(text).map_err(|w| w.0)?;
        if self.closed.load(Ordering::SeqCst) {
            return Err("the daemon is ending".into());
        }
        let _one = self.joining.lock().await;
        if self.current().is_none() {
            self.restore().await.map_err(|why| format!("this daemon has joined a shared workspace that is not running: {why}"))?;
        }
        let again = match self.current() {
            Some(r) if r.workspace == invitation.workspace => Some(r.link.store().clone()),
            Some(r) => return Err(format!("this daemon has joined the shared workspace {} and joins one workspace only", r.workspace)),
            None => None,
        };
        let folder = self.root.join(&invitation.workspace);
        // The key is made before the server is asked, and kept if it refuses: a lost answer is joined again with it.
        let key = { let folder = folder.clone(); blocking(move || Key::load_or_make(&folder).map_err(|e| e.to_string())).await? };
        let joined = timeout(JOIN_WITHIN, ask(&key, &invitation))
            .await
            .map_err(|_| format!("no server answered within {} seconds", JOIN_WITHIN.as_secs()))??;
        if let Some(store) = &again {
            let mine = timeout(STORE_WAIT, store.lock()).await.map_err(|_| "the store did not answer in time".to_string())?.member().to_string();
            if joined.member != mine {
                return Err(format!("the server answered the join with member {}, and this computer is member {mine} of the workspace; nothing was changed", joined.member));
            }
        }
        let m = Membership {
            version: 1,
            workspace: invitation.workspace.clone(),
            member: joined.member,
            pin: invitation.certificate.to_hex(),
            addresses: invitation.addresses.clone(),
        };
        let store = match again {
            Some(store) => store,
            None => {
                let (folder, m) = (folder.clone(), (m.workspace.clone(), m.member.clone()));
                Arc::new(AsyncMutex::new(blocking(move || Store::open(&folder, &m.0, &m.1).map_err(|e| e.to_string())).await?))
            }
        };
        let file = folder.join(JOINED);
        let bytes = serde_json::to_vec(&m).map_err(|e| e.to_string())?;
        blocking(move || write_durable_private(&file, &bytes).map_err(|e| format!("the file {} cannot be written: {e}", file.display()))).await?;
        // The new link starts only when nothing holds the old one: two links over one outbox would each send its first change.
        let old = lock(&self.running).take();
        if let Some(old) = old {
            if !let_go(old).await {
                let why = format!("the link of the workspace {} was still held by an operation after {} seconds and is stopped; join again to start it", m.workspace, LET_GO_WITHIN.as_secs());
                *lock(&self.trouble) = Some(why.clone());
                return Err(why);
            }
        }
        let started = launch(&m, key, store).await?;
        self.install(started).map_err(|_| format!("the shared workspace {} is joined, and the daemon is ending, so it starts with the daemon's next start", m.workspace))?;
        Ok((m.workspace, m.member))
    }

    /// One line for `sotd status`: not joined, or the workspace with its link's state and words.
    pub(crate) fn line(&self) -> String {
        let line = match self.current() {
            Some(r) => {
                let s = r.link.status();
                let state = match s.state {
                    LinkState::Connecting(None) => "connecting".to_string(),
                    LinkState::Connecting(Some(why)) => format!("connecting ({why})"),
                    LinkState::Connected => "connected".to_string(),
                    LinkState::Stopped(why) => format!("stopped ({why})"),
                };
                let copy = s.copy.map(|c| format!("; its copy on disk is behind ({c})")).unwrap_or_default();
                format!("shared workspace {}: {state}{copy}", r.workspace)
            }
            None => match lock(&self.trouble).as_ref() {
                Some(why) => format!("shared workspace: not running ({why})"),
                None => "shared workspace: not joined".to_string(),
            },
        };
        line.replace(char::is_control, " ")
    }

    /// The page verbs' three operations, which answer `not_joined` while nothing is joined.
    pub(crate) fn ops(self: &Arc<Self>) -> SharedOps {
        let (a, b, c) = (self.clone(), self.clone(), self.clone());
        SharedOps {
            read: Arc::new(move |after| a.read(after)),
            change: Arc::new(move |sets| b.change(sets)),
            dismiss: Arc::new(move |id| c.dismiss(&id)),
        }
    }

    /// The running workspace, or `not_joined`: with the command to join when nothing is on disk, and with why it is not
    /// running when a joined folder is there that could not be started.
    fn joined(&self) -> Result<Arc<Running>, SharedRefusal> {
        self.current().ok_or_else(|| match lock(&self.trouble).as_ref() {
            Some(why) => refusal(SharedCode::NotJoined, &format!("the shared workspace on this computer is not running: {why}").replace(char::is_control, " ")),
            None => refusal(SharedCode::NotJoined, NOT_JOINED),
        })
    }

    fn read(&self, after: Option<u64>) -> SharedAnswer {
        let running = self.joined()?;
        let store = hold(running.link.store())?;
        let status = running.link.status();
        let connected = status.state == LinkState::Connected;
        let revision = store.revision();
        if after == Some(revision) {
            return Ok(json!({ "ok": true, "revision": revision, "unchanged": true, "connected": connected }));
        }
        let Ok(Value::Object(mut answer)) = serde_json::to_value(store.view()) else {
            return Err(refusal(SharedCode::Fault, "the records could not be written as an answer"));
        };
        let member = store.member().to_string();
        let name = answer.get("names").and_then(|n| n.get(&member)).cloned().unwrap_or_else(|| json!(""));
        answer.extend([
            ("ok".to_string(), json!(true)),
            ("revision".to_string(), json!(revision)),
            ("connected".to_string(), json!(connected)),
            ("connection_changed_at".to_string(), json!(status.changed_at)),
            ("workspace".to_string(), json!(running.workspace)),
            ("me".to_string(), json!({ "member": member, "name": name })),
        ]);
        Ok(Value::Object(answer))
    }

    fn change(&self, sets: Vec<Value>) -> SharedAnswer {
        let running = self.joined()?;
        let bad = |words: String| refusal(SharedCode::BadChange, &words);
        let sets = (sets.into_iter().enumerate())
            .map(|(n, set)| serde_json::from_value::<Set>(set).map_err(|_| bad(format!("set {} is not an object with kind, id, field, expected and value", n + 1))))
            .collect::<Result<Vec<_>, _>>()?;
        let queued = Handle::current().block_on(timeout(STORE_WAIT, running.link.queue(sets, now(), "page")));
        let (change_id, revision) = match queued {
            Err(_) => return Err(fault("the store did not answer in time")),
            Ok(Ok(queued)) => queued,
            Ok(Err(StoreError::Refused(w))) => return Err(bad(w.0)),
            Ok(Err(StoreError::Full(w))) => return Err(refusal(SharedCode::OutboxFull, &w.0)),
            Ok(Err(e)) => return Err(fault(&e.to_string())),
        };
        Ok(json!({ "ok": true, "change_id": change_id, "revision": revision }))
    }

    fn dismiss(&self, change_id: &str) -> SharedAnswer {
        let running = self.joined()?;
        let mut store = hold(running.link.store())?;
        store.dismiss(change_id).map_err(|e| fault(&e.to_string()))?;
        Ok(json!({ "ok": true, "revision": store.revision() }))
    }
}

fn refusal(code: SharedCode, words: &str) -> SharedRefusal {
    SharedRefusal { code, words: words.to_string() }
}

fn fault(words: &str) -> SharedRefusal {
    refusal(SharedCode::Fault, words)
}

/// The store's lock, waited for at most `STORE_WAIT`; the caller is on a blocking thread.
fn hold(store: &SharedStore) -> Result<tokio::sync::OwnedMutexGuard<Store>, SharedRefusal> {
    Handle::current().block_on(timeout(STORE_WAIT, store.clone().lock_owned())).map_err(|_| fault("the store did not answer in time"))
}

/// The joined workspace in the folder `root` holds, read and checked, or none; words when a file cannot be used.
fn read_membership(root: &Path) -> Result<Option<Membership>, String> {
    let folders = match std::fs::read_dir(root) {
        Ok(folders) => folders,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("the folder {} cannot be read: {e}", root.display())),
    };
    for folder in folders.flatten() {
        // Only a folder named as a workspace is one: a file put beside them (`.DS_Store`, a moved outbox) is not.
        if !folder.file_name().to_str().is_some_and(is_id) || !folder.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let file = folder.path().join(JOINED);
        let text = match read_regular(&file, MAX_JOINED) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("the file {} cannot be read: {e}", file.display())),
        };
        let m: Membership = serde_json::from_str(&text).ok().filter(|m: &Membership| {
            m.version == 1 && is_id(&m.workspace) && is_id(&m.member) && Pin::from_hex(&m.pin).is_some() && !m.addresses.is_empty()
                && folder.file_name().to_str() == Some(m.workspace.as_str())
        }).ok_or_else(|| format!("the file {} is not a joined workspace's record; it was left as it is", file.display()))?;
        return Ok(Some(m));
    }
    Ok(None)
}

async fn launch(m: &Membership, key: Key, store: SharedStore) -> Result<Arc<Running>, String> {
    let pin = Pin::from_hex(&m.pin).ok_or("the certificate hash is not one")?;
    let link = Link::start(pin, m.addresses.clone(), key, store).await.map_err(|e| e.to_string())?;
    Ok(Arc::new(Running { workspace: m.workspace.clone(), link }))
}

/// Lets go of `old` and waits, within `LET_GO_WITHIN`, until no operation holds it, so its link is dropped.
async fn let_go(old: Arc<Running>) -> bool {
    let gone = Arc::downgrade(&old);
    drop(old);
    let end = tokio::time::Instant::now() + LET_GO_WITHIN;
    while gone.strong_count() > 0 {
        if tokio::time::Instant::now() >= end {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    true
}

/// The join message to the invitation's addresses in order, each signed afresh; a `clock` refusal corrects the time once.
async fn ask(key: &Key, invitation: &Invitation) -> Result<Joined, String> {
    let client = Client::new(invitation.certificate).map_err(|e| e.to_string())?;
    let join = key.join(&invitation.workspace, &invitation.code, None);
    let (mut offset, mut last) = (0, "the invitation names no address".to_string());
    for address in &invitation.addresses {
        for round in 0..2 {
            let signed = key.sign_request(&join, now() + offset).map_err(|w| w.0)?;
            let (status, _, body) = match client.send(address, signed).await {
                Ok(answer) => answer,
                Err(e) => { last = format!("{address}: {e}"); break }
            };
            if status == 200 {
                return serde_json::from_slice::<Joined>(&body).ok().filter(|j| is_id(&j.member))
                    .ok_or_else(|| format!("{address}: the server's answer to the join holds no member"));
            }
            let refused = Refusal::read(status, &body);
            last = format!("the server refused the join: {}", refused.words);
            match (refused.refused, refused.now) {
                (Code::Clock, Some(server)) if round == 0 => offset = server - now(),
                (code, _) if code.is_unavailable() => break,
                _ => return Err(last),
            }
        }
    }
    Err(last)
}

/// `shared.join`: the payload is `{"invitation": <text>}`; the invitation is never logged or echoed.
pub(crate) async fn join_op(req_id: u64, payload: Value, service: &SharedService) -> Result<HandlerOutput> {
    let answer = match payload.get("invitation").and_then(Value::as_str) {
        None => Err("shared.join takes the invitation as its `invitation` text".to_string()),
        Some(text) => service.join(text).await,
    };
    let payload = match answer {
        Ok((workspace, member)) => json!({ "ok": true, "workspace": workspace, "member": member }),
        Err(words) => { tracing::warn!(%words, "shared workspace: join refused"); json!({ "error": words }) }
    };
    Ok(vec![(Frame::res(req_id, op::SHARED_JOIN, payload), None)])
}

/// `shared.status`: `{"line": <one line>}`.
pub(crate) fn status_op(req_id: u64, service: &SharedService) -> Result<HandlerOutput> {
    Ok(vec![(Frame::res(req_id, op::SHARED_STATUS, json!({ "line": service.line() })), None)])
}

/// The daemon's end stops the link: admission closes, the running workspace is let go (its link ends with it) and the end
/// waits until nothing holds it, as long as the terminal allows.
impl Participant for SharedService {
    fn name(&self) -> &'static str {
        "shared workspace"
    }

    fn close_admission(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    fn request_stop(&self) {
        let running = lock(&self.running).take();
        *lock(&self.ended) = running.as_ref().map_or_else(Weak::new, Arc::downgrade);
    }

    fn wait_retired(&self, within: Duration) -> bool {
        let end = std::time::Instant::now() + within;
        while lock(&self.ended).upgrade().is_some() {
            if std::time::Instant::now() >= end {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }
}

#[cfg(test)]
#[path = "shared_service_tests.rs"]
mod tests;
