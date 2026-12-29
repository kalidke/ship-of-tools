//! The daemon as a client of one shared workspace (contract: `rust/shared/CLAUDE.md`, "The daemon's half"): a person
//! joins with an invitation, the link is kept running across restarts, and the page verbs read and change the records
//! through the link's store. At most one workspace; its folder is `<state>/shared/<workspace id>/`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sot_platform::host::{read_regular, write_durable_private};
use sot_protocol::reply::HandlerOutput;
use sot_protocol::{codec, op, Frame, ProjectRef, SessionWidgets, WidgetGroup};
use sot_shared::{is_folder_address, is_id, is_repo_path, needs_revision, new_id, owner, project_tree, settable, Owner, Place, Client, Code, Invitation, Joined, Key, Link, LinkState, Offer, Pin, Record, Refusal, Refused, Set, SharedStore, Store, StoreError, Terms};
use sot_shared::Value as Field;
use tokio::runtime::Handle;
use tokio::sync::{watch, Mutex as AsyncMutex};
use tokio::time::timeout;

use crate::lifecycle::retire::Participant;
use crate::rows::handle::bound_handle;
use crate::rows::Workspaces;
use crate::pages::site::verbs::{SharedAnswer, SharedCode, SharedOps, SharedRefusal};
use crate::rows::ops::project_chat::running_chat;
use crate::shared_place::{listed, opened, Shown, Stop, FOLDER_BOUND};
use crate::shared_suggest::{Found, Suggest};

/// The one small file of a joined workspace, beside its key and the store's two files.
const JOINED: &str = "joined.json";
const MAX_JOINED: u64 = 64 << 10;
/// A join, from the first address to the last, ends within this.
const JOIN_WITHIN: Duration = Duration::from_secs(30);
/// How long an operation waits for the store, a little past the page's own 5 s answer, so the page always answers first.
pub(crate) const STORE_WAIT: Duration = Duration::from_secs(6);
/// How long one list of the Widgets page, which is asked for every 2 s and has 5, waits for `git` and for the store to group its sessions.
const GROUPS_GIT: Duration = Duration::from_millis(500);
const GROUPS_STORE: Duration = Duration::from_secs(2);
/// How long a join waits for the operations still holding the workspace it replaces: each holds it at most `STORE_WAIT`.
const LET_GO_WITHIN: Duration = Duration::from_secs(10);
/// A node or an invitation made from the command line, once queued, is settled or given up on within this. With the
/// 6 s each of the name's lookup and the queue before it, the daemon answers within 42 s; the command waits for 48 (it
/// derives its bound from these two).
pub(crate) const MAKE_WITHIN: Duration = Duration::from_secs(30);
/// How often the copy is looked at while a change made from the command line waits to come back in a read.
const POLL: Duration = Duration::from_millis(50);
/// A change a session makes is settled or given up on within this once queued. With the 6 s of the queue before it and
/// the 6 s of the store after it, the daemon answers within 27 s; the command waits for 40.
pub(crate) const ROW_WITHIN: Duration = Duration::from_secs(15);
/// An invitation lasts this many days when the command names none.
const DAYS: u64 = 7;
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
    pin: Pin,
    link: Link,
}

pub(crate) struct SharedService {
    root: PathBuf,
    running: Mutex<Option<Arc<Running>>>,
    /// Why a workspace on disk is not running, in words; set at the start, never by a delete.
    trouble: Mutex<Option<String>>,
    /// Touched when a workspace has come into service, or was found not to run: with the copy's revision, all that changes
    /// what `shared.projects` answers (`Reader`). Not when a join takes the old workspace out, whose outcome is told a
    /// moment later, nor at the daemon's end: a window told then would read `not_joined` and drop the tree it holds.
    settled: watch::Sender<()>,
    /// One join at a time.
    joining: AsyncMutex<()>,
    closed: AtomicBool,
    /// The running workspace the end let go of, which is retired once nothing holds it.
    ended: Mutex<Weak<Running>>,
    /// What `git` said of each row's folder, for `shared.projects`' `suggested` and `shared.open_place` (`shared_suggest.rs`).
    suggest: Suggest,
}

/// Tells one connection of each change of what `shared.projects` answers. It holds no running workspace, so it keeps none
/// from being let go.
pub(crate) struct Reader {
    service: Arc<SharedService>,
    settled: watch::Receiver<()>,
    /// The running copy's revision; none while nothing runs.
    copy: Option<watch::Receiver<u64>>,
}

impl Reader {
    /// Waits until the answer may have changed since the last call returned; changes that came together are one. Dropping
    /// the wait loses none.
    pub(crate) async fn changed(&mut self) {
        let copy = async {
            let moved = match &mut self.copy {
                Some(copy) => copy.changed().await.is_ok(),
                None => false,
            };
            // Nothing runs, or this copy is let go: what comes next into service is told by `settled`.
            if !moved {
                std::future::pending::<()>().await;
            }
        };
        tokio::select! {
            // The service this reader holds keeps the channel open.
            _ = self.settled.changed() => self.copy = self.service.revisions(),
            () = copy => {}
        }
    }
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
            settled: watch::Sender::new(()),
            joining: AsyncMutex::new(()),
            closed: AtomicBool::new(false),
            ended: Mutex::new(Weak::new()),
            suggest: Suggest::new(),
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
        let was = std::mem::replace(&mut *lock(&self.trouble), opened.clone().err());
        if was != opened.clone().err() {
            self.settled.send_replace(());
        }
        opened
    }

    /// What tells one connection that `shared.projects`' answer may have changed, from now on.
    pub(crate) fn reader(self: &Arc<Self>) -> Reader {
        let settled = self.settled.subscribe();
        Reader { copy: self.revisions(), settled, service: self.clone() }
    }

    fn revisions(&self) -> Option<watch::Receiver<u64>> {
        self.current().map(|running| running.link.revisions())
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
        drop(slot);
        self.settled.send_replace(());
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
        let gone = match old {
            Some(old) => let_go(old).await,
            None => true,
        };
        let started = if gone {
            launch(&m, key, store).await
        } else {
            Err(format!("the link of the workspace {} was still held by an operation after {} seconds and is stopped; join again to start it", m.workspace, LET_GO_WITHIN.as_secs()))
        };
        let started = started.inspect_err(|why| {
            *lock(&self.trouble) = Some(why.clone());
            self.settled.send_replace(());
        })?;
        self.install(started).map_err(|_| format!("the shared workspace {} is joined, and the daemon is ending, so it starts with the daemon's next start", m.workspace))?;
        Ok((m.workspace, m.member))
    }

    /// `sotd shared node`'s work: a node of this type and name, once the copy holds it, and its id; or words.
    pub(crate) async fn node(&self, kind: &str, name: &str, within: Duration) -> Result<String, String> {
        let running = self.joined().map_err(|r| r.words)?;
        if [kind, name].iter().any(|t| t.trim().is_empty()) {
            return Err("a node needs a type, such as project, and a name, each with a visible character".into());
        }
        let id = new_id().map_err(|w| w.0)?;
        let set = |field: &str, value: &str| Set { kind: "node".into(), id: id.clone(), field: field.into(), expected: Field::Null, value: Field::Text(value.into()) };
        let unconfirmed = format!("the server has not confirmed the node yet; it may still be made, with the id {id}, so look at `sotd status` before making it again");
        settle(running, vec![set("type", kind), set("name", name)], "command line", within, &unconfirmed, |store, _| store.record("node", &id).map(|_| ())).await?;
        Ok(id)
    }

    /// `sotd shared invite`'s work: the invitation's string, given only once the copy holds its record, or words. `node`
    /// is an id or the name of one active node of the copy.
    pub(crate) async fn invite(&self, node: &str, level: &str, name: &str, days: u32, within: Duration) -> Result<String, String> {
        let running = self.joined().map_err(|r| r.words)?;
        let node = {
            let store = timeout(STORE_WAIT, running.link.store().lock()).await.map_err(|_| "the store did not answer in time".to_string())?;
            resolve(&store, node, "give a node's id, or make one with `sotd shared node`")?
        };
        let terms = Terms { node, level: level.into(), name: name.into(), days };
        // An invitation holds at most 32 addresses; a list past 4 KiB is refused with the invitation's own words.
        let addresses = running.link.addresses().into_iter().take(32).collect();
        let offer = Offer::make(&running.workspace, running.pin, addresses, terms, now()).map_err(|w| w.0)?;
        settle(running, offer.sets(), "command line", within, UNCONFIRMED_INVITATION, |store, _| offer.finish(store).ok()).await
    }

    /// One line for `sotd status`: not joined, or the workspace with its link's state and words.
    pub(crate) fn line(&self) -> String {
        let line = match self.current() {
            Some(r) => {
                let s = r.link.status();
                let state = state_words(&s.state);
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

    /// The page verbs' four operations, which answer `not_joined` while nothing is joined. `shared.projects` is the window's
    /// op itself, waited for on the verb's blocking thread, with this daemon's `rows` for its suggestions.
    pub(crate) fn ops(self: &Arc<Self>, rows: Workspaces) -> SharedOps {
        let (a, b, c, d) = (self.clone(), self.clone(), self.clone(), self.clone());
        SharedOps {
            read: Arc::new(move |after| a.read(after)),
            change: Arc::new(move |sets| b.change(sets)),
            dismiss: Arc::new(move |id| c.dismiss(&id)),
            projects: Arc::new(move |after| Handle::current().block_on(d.projects(after, &rows))),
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
            ("settable".to_string(), settable(store.server_revision())),
            ("server_revision".to_string(), json!(store.server_revision())),
        ]);
        Ok(Value::Object(answer))
    }

    /// `shared.projects`'s work, for a window and for the page verb: the project tree of the copy for this person (`project_tree`, the crate's one
    /// decision of it) with the copy's revision, the revision the server follows (none until a read has told it) and
    /// whether the link is up, or `unchanged` when the window already holds this revision. Both carry `suggested`, one
    /// `{workspace_id, node}` for each of this daemon's rows with no project whose folder the pointers of exactly one
    /// project hold (`shared_suggest.rs`): it follows the pointers and the rows, which change without the revision, so
    /// `unchanged` carries it and the revision does not say it. Words, with the page verbs' codes, while nothing is joined
    /// or running.
    pub(crate) async fn projects(&self, after: Option<u64>, rows: &Workspaces) -> SharedAnswer {
        let running = self.joined()?;
        // `git` is asked before the store is held, so a slow checkout never holds the store.
        let found = self.suggest.found(rows).await;
        let store = timeout(STORE_WAIT, running.link.store().lock()).await.map_err(|_| fault("the store did not answer in time"))?;
        projects_reply(&store, after, running.link.status().state == LinkState::Connected, &running.workspace, &found)
    }

    /// Says of each of `sessions` which node it stands under on the Widgets page, by the name the copy has for it: the one it was placed
    /// in, of whatever kind, else, for a row of this daemon's, whose computer is `host`, the one it is suggested, as `shared.projects`
    /// suggests it. None where nothing is joined and where the copy has no such node that is not retired. A folder `git` has not
    /// answered for yet is asked on, and a later call says its node.
    pub(crate) async fn group_widgets(self: &Arc<Self>, sessions: &mut [SessionWidgets], host: &str, rows: &Workspaces) {
        let Ok(running) = self.joined() else { return };
        let (service, of) = (self.clone(), rows.clone());
        let found = timeout(GROUPS_GIT, tokio::spawn(async move { service.suggest.found(&of).await })).await.ok().and_then(Result::ok).unwrap_or_default();
        let Ok(store) = timeout(GROUPS_STORE, running.link.store().lock()).await else { return };
        let suggested: HashMap<&str, String> = found.iter().filter_map(|(row, found)| Some((row.as_str(), suggestion(&store, found)?))).collect();
        for session in sessions {
            let placed = session.project.as_ref().filter(|project| project.workspace == running.workspace).map(|project| project.node.clone());
            let suggested = suggested.get(session.row.as_str()).filter(|_| session.host == host && session.project.is_none()).cloned();
            let (guess, node) = (suggested.is_some(), placed.or(suggested));
            session.group = node.and_then(|node| {
                let fields = &store.record("node", &node).filter(|record| record.fields.get("state") != Some(&Field::Text("retired".into())))?.fields;
                let name = match fields.get("name") { Some(Field::Text(name)) if !name.is_empty() => name.replace(char::is_control, " "), _ => node.clone() };
                Some(WidgetGroup { node, name, suggested: guess })
            });
        }
    }

    /// `shared.open_place`'s work: the place `shown`, one the project tree lists at the address its row showed, opened as files
    /// of its own project's chat among `rows`, the one whose session is `chat` where that is one (`running_chat`,
    /// `shared_place.rs`), its folder looked at within `bound`; or why it does not open
    /// on this computer. It reads the copy and writes one link in the chat's folder: nothing is queued for the server.
    pub(crate) async fn open_place(&self, shown: Shown, chat: Option<&str>, rows: &Workspaces, bound: Duration) -> SharedAnswer {
        let (workspace, asked) = {
            let running = self.joined()?;
            let store = timeout(STORE_WAIT, running.link.store().lock()).await.map_err(|_| fault("the store did not answer in time"))?;
            (running.workspace.clone(), listed(&store, shown))
        };
        let asked = match asked {
            Ok(asked) => asked,
            Err(stop) => return stop.answer(),
        };
        let project = ProjectRef { workspace, node: asked.node.clone() };
        let Some(chat) = running_chat(rows, &project, chat) else { return Stop::Shut("no_chat").answer() };
        // `git` is asked with nothing of the store held, and only where a checkout is looked for.
        let checkouts = if asked.kind == "repository" { self.suggest.checkouts(rows).await } else { Vec::new() };
        opened(asked, chat, checkouts, bound).await.or_else(Stop::answer)
    }

    fn change(&self, sets: Vec<Value>) -> SharedAnswer {
        let running = self.joined()?;
        let bad = |words: String| refusal(SharedCode::BadChange, &words);
        let sets = parse_sets(sets)?;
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

    /// `sot-fe shared read`'s work: with no `project`, the active nodes of the copy; with a node's id or name, that node
    /// and every goal, task, note and pointer that names it, and every link that starts or ends at it. Either way, who the person is, whether the link is up, the
    /// names of the members the records name, and the person's own waiting, conflicting and refused changes (a refused one
    /// in the words of `refusal_words`), so a session sees what became of what it changed.
    pub(crate) async fn row_read(&self, which: Which<'_>) -> Result<Value, String> {
        let running = self.joined().map_err(|r| r.words)?;
        let store = timeout(STORE_WAIT, running.link.store().lock()).await.map_err(|_| "the store did not answer in time".to_string())?;
        let records: Vec<&Record> = match which {
            Which::All => store.records_of("node").filter(|r| r.fields.get("state") != Some(&Field::Text("retired".into()))).collect(),
            Which::Named(_) | Which::Here(_) => {
                let id = match which {
                    Which::Here(here) => owning(&store, &here)?,
                    Which::Named(project) => resolve(&store, project, "run `sot-fe shared read` with no project to list them")?,
                    Which::All => unreachable!("matched above"),
                };
                let node = store.record("node", &id).ok_or_else(|| format!("no node {id} is in this computer's copy of the workspace; run `sot-fe shared read` with no project to list them"))?;
                let is_id = |r: &Record, field: &str| r.fields.get(field) == Some(&Field::Text(id.clone()));
                // A link is the project's whether it starts at the project or ends at it, so a read shows a project's parts.
                let held = |r: &&Record| is_id(r, "node") || (r.kind == "link" && is_id(r, "to"));
                std::iter::once(node).chain(PROJECT_KINDS.iter().flat_map(|kind| store.records_of(kind)).filter(held)).collect()
            }
        };
        let member = store.member().to_string();
        let name = store.names().get(&member).cloned().unwrap_or_default();
        let mut answer = json!({
            "ok": true,
            "workspace": running.workspace,
            "me": { "member": member, "name": name },
            "connected": running.link.status().state == LinkState::Connected,
            "settable": settable(store.server_revision()),
            "server_revision": store.server_revision(),
            "records": records,
            "names": store.names(),
        });
        let (Some(answer_map), Ok(Value::Object(own))) = (answer.as_object_mut(), serde_json::to_value(store.own_work())) else {
            return Err("the records could not be written as an answer".into());
        };
        answer_map.extend(own);
        if let Some(Value::Array(refused)) = answer_map.get_mut("refused") {
            for entry in refused {
                if let Ok(r) = serde_json::from_value::<Refused>(entry.clone()) {
                    entry["words"] = json!(refusal_words(&r, store.server_revision()));
                }
            }
        }
        Ok(answer)
    }

    /// `sot-fe shared change`'s work: `sets` as one change made `via` `session <handle>`, the handle being the asking row's,
    /// and its outcome once the server has answered it: how many sets it applied and the conflicts the others met. Or
    /// words: the server's refusal, the daemon's, or that the change is queued and not yet answered.
    pub(crate) async fn row_change(&self, handle: &str, sets: Vec<Set>, within: Duration) -> Result<Value, String> {
        let running = self.joined().map_err(|r| r.words)?;
        let all = sets.len();
        settle(running, sets, &format!("session {handle}"), within, UNCONFIRMED_CHANGE, |store, change| {
            if store.is_waiting(change) || store.refused(change).is_some() {
                return None;
            }
            let conflicts: Vec<Value> = store.conflicts_of(change).filter_map(|c| serde_json::to_value(c).ok()).collect();
            Some(json!({ "ok": true, "change_id": change, "sets": all, "applied": all - conflicts.len(), "conflicts": conflicts }))
        })
        .await
    }

    fn dismiss(&self, change_id: &str) -> SharedAnswer {
        let running = self.joined()?;
        let mut store = hold(running.link.store())?;
        store.dismiss(change_id).map_err(|e| fault(&e.to_string()))?;
        Ok(json!({ "ok": true, "revision": store.revision() }))
    }
}

/// A change's sets as the page's `shared.change` and a session's `shared.row_change` both take them: each an object with
/// `kind`, `id`, `field`, `expected` and `value`, or `bad_change` naming the set. The one owner of that form.
fn parse_sets(sets: Vec<Value>) -> Result<Vec<Set>, SharedRefusal> {
    (sets.into_iter().enumerate())
        .map(|(n, set)| serde_json::from_value::<Set>(set).map_err(|_| refusal(SharedCode::BadChange, &format!("set {} is not an object with kind, id, field, expected and value", n + 1))))
        .collect()
}

fn refusal(code: SharedCode, words: &str) -> SharedRefusal {
    SharedRefusal { code, words: words.to_string() }
}

fn fault(words: &str) -> SharedRefusal {
    refusal(SharedCode::Fault, words)
}

/// The id of the node `node` names: itself when it is an id, else the one active node of the copy with that name. `then`
/// ends the words for a name that no active node has.
fn resolve(store: &Store, node: &str, then: &str) -> Result<String, String> {
    if is_id(node) {
        return Ok(node.to_string());
    }
    let text = |r: &Record, field: &str| match r.fields.get(field) {
        Some(Field::Text(t)) => t.clone(),
        _ => String::new(),
    };
    let found: Vec<&Record> = store.records_of("node").filter(|r| text(r, "name") == node && text(r, "state") != "retired").collect();
    match found.as_slice() {
        [one] => Ok(one.id.clone()),
        [] => Err(format!("no active node named {node:?} is in this computer's copy of the workspace; {then}")),
        many => {
            let each: Vec<String> = many.iter().map(|r| format!("{} ({})", r.id, text(r, "type"))).collect();
            Err(format!("{} nodes are named {node:?}: {}; give the id of the one meant", many.len(), each.join(", ")))
        }
    }
}

/// An invitation not confirmed yet may still be made, and its string is never shown then. Another is advised only once the
/// server answers: each one asked for while it does not is made when it comes back, and none of them can be used.
pub(crate) const UNCONFIRMED_INVITATION: &str = "the server has not confirmed the invitation yet; it may still be made, but its code was never shown, so nobody can use it; when `sotd status` says connected, make another";

/// What a session reads: every node it sees, one node by name or id, or the node whose pointers hold the session's folder.
pub(crate) enum Which<'a> {
    All,
    Named(&'a str),
    Here(Here),
}

/// Where the asking session is, as the command found it with git: its folder (absolute, links resolved), the folder's path from
/// the top of its checkout (empty at the top and outside a checkout) and every remote's url of that checkout.
pub(crate) struct Here {
    folder: String,
    path: String,
    remotes: Vec<String>,
}

impl Here {
    /// `{folder, path, remotes}` as the command sends it, or the words for what is wrong with it. Bounded: a folder and a path
    /// of at most 4096 bytes, at most 32 remotes of 2048.
    fn parse(value: &Value) -> Result<Here, String> {
        let text = |name: &str| match value.get(name) {
            Some(Value::String(t)) if t.len() <= 4096 => Ok(t.clone()),
            _ => Err(format!("`here` needs `{name}` as text of at most 4096 bytes")),
        };
        let (folder, path) = (text("folder")?, text("path")?);
        let remotes = match value.get("remotes") {
            Some(Value::Array(list)) if list.len() <= 32 => list.iter().map(|r| r.as_str().filter(|r| r.len() <= 2048).map(String::from)).collect::<Option<Vec<_>>>(),
            _ => None,
        };
        let remotes = remotes.ok_or("`here` needs `remotes` as a list of at most 32 texts of at most 2048 bytes")?;
        if !is_folder_address(folder.trim_end_matches('/')) || !(path.is_empty() || is_repo_path(&path)) {
            return Err("`here` names a folder that is not an absolute folder, or a path that is not a path in a checkout".into());
        }
        Ok(Here { folder: folder.trim_end_matches('/').to_string(), path, remotes })
    }
}

/// The id of the node whose pointers hold `here`'s folder most closely, or words: none holds it, or several hold it equally.
fn owning(store: &Store, here: &Here) -> Result<String, String> {
    let name = |id: &str| match store.record("node", id).and_then(|r| r.fields.get("name")) {
        Some(Field::Text(t)) => t.replace(char::is_control, " "),
        _ => String::new(),
    };
    match owner(store, &Place { folder: &here.folder, path: &here.path, remotes: &here.remotes }) {
        Owner::Node(id) => Ok(id),
        Owner::None => Err(format!("no project in the shared workspace points at this folder ({}) or at a repository it is a checkout of; name a project, or run `sot-fe shared read` with no project to list them", here.folder)),
        Owner::Several(ids) => {
            let each: Vec<String> = ids.iter().map(|id| format!("{id} ({})", name(id))).collect();
            Err(format!("{} projects point at this folder equally closely: {}; name the one meant", ids.len(), each.join(", ")))
        }
    }
}

/// The kinds whose records name a node in their `node` field and are read with it.
const PROJECT_KINDS: [&str; 5] = ["goal", "task", "note", "pointer", "link"];

/// A change a session made that is not confirmed yet is queued, and is sent whether or not the command hears of it.
pub(crate) const UNCONFIRMED_CHANGE: &str = "the server has not confirmed the change yet; it is queued and is sent when the server answers, so do not send it again; read the project later to see whether it was applied";

/// The link's state in the words `sotd status` uses.
fn state_words(state: &LinkState) -> String {
    match state {
        LinkState::Connecting(None) => "connecting".to_string(),
        LinkState::Connecting(Some(why)) => format!("connecting ({why})"),
        LinkState::Connected => "connected".to_string(),
        LinkState::Stopped(why) => format!("stopped ({why})"),
    }
}

/// Queues `sets` as one change made `via` those words and waits, within `within`, until `done` has its answer from the copy
/// (it is given the change's id), the server has refused the change (its words), or the change is not confirmed (the queue's
/// bound or the wait's passed): then `unconfirmed`, the command's sentence on what may exist and what to do, with the link's
/// state added. It is refused, unqueued, when the link has stopped already. Only the store is held while waiting, so a join
/// again, which waits for the workspace to be let go (`LET_GO_WITHIN`), is not kept by it.
async fn settle<T>(running: Arc<Running>, sets: Vec<Set>, via: &str, within: Duration, unconfirmed: &str, done: impl Fn(&Store, &str) -> Option<T>) -> Result<T, String> {
    let link = running.link.watch();
    if let LinkState::Stopped(why) = &link.borrow().state {
        return Err(format!("the link to the server has stopped, so nothing was queued: {why}"));
    }
    let queued = timeout(STORE_WAIT, running.link.queue(sets, now(), via)).await;
    let not_confirmed = || format!("{unconfirmed} (the link is {})", state_words(&link.borrow().state));
    let Ok(queued) = queued else { return Err(not_confirmed()) };
    let (change, _) = queued.map_err(|e| e.to_string())?;
    let store = running.link.store().clone();
    drop(running);
    let wait = async {
        loop {
            {
                let held = store.lock().await;
                if let Some(answer) = done(&held, &change) {
                    return Ok(answer);
                }
                if let Some(refused) = held.refused(&change) {
                    return Err(format!("the server refused it: {}", refusal_words(refused, held.server_revision())));
                }
            }
            tokio::time::sleep(POLL).await;
        }
    };
    timeout(within, wait).await.unwrap_or_else(|_| Err(not_confirmed()))
}

/// What each revision of the protocol added that a change can name, in words for a person.
const REVISION_ADDED: [(u8, &str); 3] = [(8, "goals, notes and more fields of a task and of a pointer"), (9, "the link record"), (11, "a person's own top level on their node")];

/// What a refused change is told as, control characters replaced since the sentence is the server's: its own words, and
/// for a `bad_request` to a change that names what a later revision of the protocol added, while the server's revision
/// is unknown, that the server may be older than that revision. A server of any revision refuses a value it dislikes the
/// same way, so the server's words, where they name another cause, are the cause; with the revision known they are all.
fn refusal_words(refused: &Refused, server: Option<u64>) -> String {
    let words = refused.words.replace(char::is_control, " ");
    if refused.code != Code::BadRequest || server.is_some() {
        return words;
    }
    let Some(revision) = refused.sets.iter().filter_map(needs_revision).max() else { return words };
    let added = REVISION_ADDED.iter().find(|(n, _)| *n == revision).map_or("kinds and fields it lists", |(_, what)| what);
    format!("the server may be older than revision {revision} of the protocol, which added {added}, and refuses what it does not know; if its own words name another cause, that is the cause, and if not, ask whoever runs the server to update it. Its own words: {words}")
}

/// The node a row is suggested whose folder is `found`: the one whose pointers hold it, and none where several do.
fn suggestion(store: &Store, found: &Found) -> Option<String> {
    match owner(store, &Place { folder: &found.folder, path: &found.path, remotes: &found.remotes }) {
        Owner::Node(node) => Some(node),
        Owner::Several(_) | Owner::None => None,
    }
}

/// The most bytes the tree of a `shared.projects` answer takes, so that the answer goes in one message. The rest of it is held
/// by the 64 KiB kept back: the frame's own members, the workspace's name (at most 4,096 bytes) and the suggestions (about 80
/// bytes each).
const TREE_ROOM: usize = codec::MAX_ENVELOPE_BYTES - 64 * 1024;

/// The answer of `shared.projects`, for the window's op and for the page verb alike: the project tree of the held store with
/// the copy's revision, the revision the server follows (none until a read has told it), whether the link is up and the
/// workspace's id, or `unchanged` when `after` is the copy's revision; either way with `suggested`, the project whose
/// pointers hold each folder of `found`.
///
/// The tree is given `TREE_ROOM`: a longer one loses its finished goals and tasks, and then all of them, and says so.
fn projects_reply(store: &Store, after: Option<u64>, connected: bool, workspace: &str, found: &[(String, Found)]) -> SharedAnswer {
    let revision = store.revision();
    let suggested: Vec<Value> = found
        .iter()
        .filter_map(|(row, f)| Some(json!({ "workspace_id": row, "node": suggestion(store, f)? })))
        .collect();
    if after == Some(revision) {
        return Ok(json!({ "ok": true, "revision": revision, "unchanged": true, "connected": connected, "suggested": suggested }));
    }
    let Ok(Value::Object(mut answer)) = serde_json::to_value(project_tree(store, store.server_keeps_links()).within(TREE_ROOM)) else {
        return Err(fault("the project tree could not be written as an answer"));
    };
    answer.extend([
        ("ok".to_string(), json!(true)),
        ("revision".to_string(), json!(revision)),
        ("server_revision".to_string(), json!(store.server_revision())),
        ("connected".to_string(), json!(connected)),
        ("workspace".to_string(), json!(workspace)),
        ("suggested".to_string(), json!(suggested)),
    ]);
    // The name the copy gives the workspace's own node, for the window's root row; left out where the person's copy holds no such node.
    if let Some(Field::Text(name)) = store.records_of("node").find(|n| n.id == store.workspace()).and_then(|n| n.fields.get("name")) {
        answer.insert("workspace_name".to_string(), json!(name));
    }
    Ok(Value::Object(answer))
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
    Ok(Arc::new(Running { workspace: m.workspace.clone(), pin, link }))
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

/// An op's answer: what was made, or `{"error": <words>}`, the words with control characters replaced, since some come
/// from the server and from other members' records and go to a terminal. Nothing is logged: an argument of the command
/// may be an invitation given by mistake.
fn answered(answer: Result<Value, String>) -> Value {
    answer.unwrap_or_else(|words| json!({ "error": words.replace(char::is_control, " ") }))
}

/// `shared.node`: `{"type", "name"}`; the reply is `{"ok", "node"}` or `{"error"}`.
pub(crate) async fn node_op(req_id: u64, payload: Value, service: &SharedService) -> Result<HandlerOutput> {
    let text = |key: &str| payload.get(key).and_then(Value::as_str);
    let made = match (text("type"), text("name")) {
        (Some(kind), Some(name)) => service.node(kind, name, MAKE_WITHIN).await.map(|id| json!({ "ok": true, "node": id })),
        _ => Err("shared.node takes a `type` and a `name`, each text".to_string()),
    };
    Ok(vec![(Frame::res(req_id, op::SHARED_NODE, answered(made)), None)])
}

/// `shared.invite`: `{"node", "level", "name", "days"?}`; the reply is `{"ok", "invitation"}` or `{"error"}`. The string
/// is the one thing in the reply that is secret: it goes to the command and is not logged.
pub(crate) async fn invite_op(req_id: u64, payload: Value, service: &SharedService) -> Result<HandlerOutput> {
    let text = |key: &str| payload.get(key).and_then(Value::as_str);
    let days = match payload.get("days") {
        None | Some(Value::Null) => Some(DAYS),
        Some(days) => days.as_u64(),
    };
    let made = match (text("node"), text("level"), text("name"), days.and_then(|d| u32::try_from(d).ok())) {
        (Some(node), Some(level), Some(name), Some(days)) => service.invite(node, level, name, days, MAKE_WITHIN).await.map(|string| json!({ "ok": true, "invitation": string })),
        _ => Err("shared.invite takes a `node`, a `level` and a `name`, each text, and `days`, a whole number".to_string()),
    };
    Ok(vec![(Frame::res(req_id, op::SHARED_INVITE, answered(made)), None)])
}

/// Who asks, for the two ops a session makes: `{"by": {"row"}}`, a row of this daemon (attribution among one account's
/// programs, not a security boundary, as a chat post's). The handle is the row's own, `bound_handle`, never one the request
/// names: a session works in any folder, and a handle named from a folder is known only at the row's root. Words when the
/// row is not this daemon's or has no handle.
fn asked_by(payload: &Value, rows: &Workspaces) -> Result<String, String> {
    let handle = payload.get("by").and_then(|b| b.get("row")).and_then(Value::as_str).and_then(|row| rows.resolve(Some(row))).map(|ws| bound_handle(&ws, &rows.list()));
    match handle {
        Some(handle) if !handle.is_empty() => Ok(handle),
        _ => Err("only a session of this computer's daemon, a row with a comm handle, can read or change the shared workspace this way".into()),
    }
}

/// `shared.row_read`: `{"by": {"row"}, "project"?, "here"?}`; the reply is `service.row_read`'s or `{"error"}`.
pub(crate) async fn row_read_op(req_id: u64, payload: Value, service: &SharedService, rows: &Workspaces) -> Result<HandlerOutput> {
    let which = match (payload.get("project"), payload.get("here")) {
        (None | Some(Value::Null), None | Some(Value::Null)) => Ok(Which::All),
        (Some(Value::String(project)), None | Some(Value::Null)) => Ok(Which::Named(project)),
        (None | Some(Value::Null), Some(here)) => Here::parse(here).map(Which::Here),
        (Some(Value::String(_)), Some(_)) => Err("shared.row_read takes a `project` or a `here`, not both".to_string()),
        (Some(_), _) => Err("shared.row_read takes a `project` as text".to_string()),
    };
    let made = match (asked_by(&payload, rows), which) {
        (Err(words), _) => Err(words),
        (Ok(_), Err(words)) => Err(words),
        (Ok(_), Ok(which)) => service.row_read(which).await,
    };
    Ok(vec![(Frame::res(req_id, op::SHARED_ROW_READ, answered(made)), None)])
}

/// `shared.row_change`: `{"by": {"row"}, "sets": [...]}`, the sets as the page's `shared.change` takes them. The
/// change's `via` is made here from the asking row's handle and is taken from no member of the payload.
pub(crate) async fn row_change_op(req_id: u64, payload: Value, service: &SharedService, rows: &Workspaces) -> Result<HandlerOutput> {
    let made = match (asked_by(&payload, rows), payload.get("sets")) {
        (Err(words), _) => Err(words),
        (Ok(handle), Some(Value::Array(sets))) => match parse_sets(sets.clone()) {
            Ok(sets) => service.row_change(&handle, sets, ROW_WITHIN).await,
            Err(refused) => Err(refused.words),
        },
        (Ok(_), _) => Err("shared.row_change takes `sets`, a list".to_string()),
    };
    // A change queued and not yet answered is the one refusal that is not "nothing was changed": the reply says so.
    let queued = made.as_ref().is_err_and(|words| words.starts_with(UNCONFIRMED_CHANGE));
    let mut reply = answered(made);
    if queued {
        reply["queued"] = json!(true);
    }
    Ok(vec![(Frame::res(req_id, op::SHARED_ROW_CHANGE, reply), None)])
}

/// A window's op's reply: the answer, or `{"error", "code"}` with the page verbs' code, the words with control characters
/// replaced.
fn told(answer: SharedAnswer) -> Value {
    answer.unwrap_or_else(|refused| json!({ "error": refused.words.replace(char::is_control, " "), "code": refused.code.code() }))
}

/// `shared.projects`: `{"after"?}`, the revision the window holds; the reply is `service.projects`'s, or `{"error", "code"}` with
/// the page verbs' code for the refusal (`not_joined` while nothing is joined or running), the words with control
/// characters replaced, since some come from the server.
pub(crate) async fn projects_op(req_id: u64, payload: Value, service: &SharedService, rows: &Workspaces) -> Result<HandlerOutput> {
    let after = match payload.get("after") {
        None | Some(Value::Null) => Ok(None),
        Some(after) => after.as_u64().map(Some).ok_or_else(|| refusal(SharedCode::BadRequest, "shared.projects takes `after` as a whole number")),
    };
    let reply = match after {
        Ok(after) => service.projects(after, rows).await,
        Err(refused) => Err(refused),
    };
    Ok(vec![(Frame::res(req_id, op::SHARED_PROJECTS, told(reply)), None)])
}

/// `shared.open_place`: `{"place": {"pointer", "address", "path"?}, "chat"?}`, a listed place's id with the address and path its
/// row showed and the session of the chat to open it in, and no other member is read; the reply is `service.open_place`'s, or `{"error", "code"}` as `shared.projects`
/// answers a refusal.
pub(crate) async fn open_place_op(req_id: u64, payload: Value, service: &SharedService, rows: &Workspaces) -> Result<HandlerOutput> {
    let reply = match Shown::of(&payload) {
        Some(shown) => service.open_place(shown, payload.get("chat").and_then(Value::as_str), rows, FOLDER_BOUND).await,
        None => Err(refusal(SharedCode::BadRequest, "shared.open_place takes a `place` with its `pointer` and the `address` its row showed, as text")),
    };
    Ok(vec![(Frame::res(req_id, op::SHARED_OPEN_PLACE, told(reply)), None)])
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
pub(crate) mod tests;
