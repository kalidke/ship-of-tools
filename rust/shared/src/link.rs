//! The link: keeps one store in step with one server (specification sections 2 to 5). One read is held open and each
//! answer applied; the person's changes go out one at a time on a second connection; every failure the specification's
//! table names is met as it says. It owns no file: the store does, and the link calls it off the async loop.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use tokio::sync::{watch, Mutex, Notify};
use tokio::task::JoinHandle;
use tokio::time::{sleep, sleep_until, Instant};

use crate::{
    Change, Changed, Client, Code, Error, Key, Pin, Read, ReadAnswer, Refusal, Request, Set, Store,
    StoreError, Words,
};

/// The store a link and its caller share. The caller's other verbs (`view`, `dismiss`) lock it as the link does.
pub type SharedStore = Arc<Mutex<Store>>;

/// The wait after a failure, from one second doubling to thirty (section 5).
const MIN_WAIT: Duration = Duration::from_secs(1);
const MAX_WAIT: Duration = Duration::from_secs(30);
/// The copy is written at most this often (the store's contract).
const FLUSH_EVERY: Duration = Duration::from_secs(2);
/// How long the server may hold a read.
const READ_WAIT: u8 = 25;
/// A read answered with nothing new sooner than this after it was sent is not followed at once.
const MIN_READ: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    /// No answer from the server yet (`None`), or the last try failed or was told to wait (the words say how).
    Connecting(Option<String>),
    /// The server answered the last read or send.
    Connected,
    /// The link ended; the words are for the person. Changes stay queued.
    Stopped(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub state: LinkState,
    /// When the state last changed, seconds since 1970. The page's `connection_changed_at` is read from it.
    pub changed_at: i64,
    /// Why the copy on disk is behind what reads gave (the words of the failed write), while a write fails.
    pub copy: Option<String>,
}

/// A running link. Dropping it ends both connections at once; a change in flight is sent again at the next start.
pub struct Link {
    store: SharedStore,
    addresses: Arc<StdMutex<Addresses>>,
    status: watch::Receiver<Status>,
    revisions: watch::Receiver<u64>,
    queued: Arc<Notify>,
    task: JoinHandle<()>,
}

impl Link {
    /// Starts the link for the workspace `store` was opened with, to the server whose certificate is `pin`, trying
    /// `addresses`, the invitation's, in order; the addresses of the store's `server` record, when it holds a usable
    /// one, are tried before them (section 2).
    pub async fn start(
        pin: Pin,
        addresses: Vec<String>,
        key: Key,
        store: SharedStore,
    ) -> Result<Link, Error> {
        let client = Client::new(pin)?;
        let (workspace, known, revisions) = {
            let held = store.lock().await;
            (held.workspace().to_string(), held.addresses(), held.revisions())
        };
        let (status, watcher) = watch::channel(Status {
            state: LinkState::Connecting(None),
            changed_at: now(),
            copy: None,
        });
        let queued = Arc::new(Notify::new());
        let mut list = Addresses::new(addresses);
        list.use_record(known);
        let list = Arc::new(StdMutex::new(list));
        let inner = Inner {
            workspace,
            key,
            client,
            store: store.clone(),
            addresses: list.clone(),
            offset: AtomicI64::new(0),
            status,
            queued: queued.clone(),
            applied: Notify::new(),
        };
        let task = tokio::spawn(inner.run());
        Ok(Link {
            store,
            addresses: list,
            status: watcher,
            revisions,
            queued,
            task,
        })
    }

    /// Queues a change in the store and has the link send it at once; the answer is the change's id and the store's
    /// revision once it is in. Use this, not `Store::queue`, while a link runs. The wake is given on the blocking
    /// thread, once the outbox is written, so a caller that drops this future during the write cannot lose it.
    pub async fn queue(
        &self,
        sets: Vec<Set>,
        made_at: i64,
        via: &str,
    ) -> Result<(String, u64), StoreError> {
        let (via, wake) = (via.to_string(), self.queued.clone());
        with_store(&self.store, move |s| {
            let id = s.queue(sets, made_at, &via)?;
            wake.notify_one();
            Ok((id, s.revision()))
        })
        .await
        .map_err(StoreError::Refused)?
    }

    pub fn store(&self) -> &SharedStore {
        &self.store
    }

    /// The addresses the link tries, in order: the `server` record's usable ones, then the invitation's, each once. An
    /// invitation made for someone else carries this list.
    pub fn addresses(&self) -> Vec<String> {
        self.addresses.lock().unwrap().list.clone()
    }

    pub fn status(&self) -> Status {
        self.status.borrow().clone()
    }

    /// Changes whenever the state does.
    pub fn watch(&self) -> watch::Receiver<Status> {
        self.status.clone()
    }

    /// The store's revision, for a reader that waits for it to move (`Store::revisions`): with a read's records, a change of
    /// the person's own and a change of this link's state alike. What moved before this call is not told.
    pub fn revisions(&self) -> watch::Receiver<u64> {
        let mut revisions = self.revisions.clone();
        revisions.mark_unchanged();
        revisions
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// `f` on the store, on a thread of the blocking pool: the calls that write a file, and the work of applying a read.
async fn with_store<T: Send + 'static>(
    store: &SharedStore,
    f: impl FnOnce(&mut Store) -> T + Send + 'static,
) -> Result<T, Words> {
    let mut held = store.clone().lock_owned().await;
    tokio::task::spawn_blocking(move || f(&mut held))
        .await
        .map_err(|_| Words("the store's work did not finish".into()))
}

/// `with_store` for an operation that can fail: a failure ends the link, with the store's words.
async fn store_op<T: Send + 'static>(
    store: &SharedStore,
    f: impl FnOnce(&mut Store) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, Words> {
    with_store(store, f)
        .await?
        .map_err(|e| Words(e.to_string()))
}

/// What one request came to.
enum Done<T> {
    Answer(T),
    /// The server refused it with a code that is not the link's to handle: the caller decides.
    Refused(Refusal),
    Stop(Words),
}

/// `list` without a repeated address, in its order.
fn once_each(list: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut once = Vec::new();
    for address in list {
        if !once.contains(&address) {
            once.push(address);
        }
    }
    once
}

/// The addresses to try: the `server` record's first, then the invitation's (section 2), and where to start.
pub(crate) struct Addresses {
    invitation: Vec<String>,
    pub(crate) list: Vec<String>,
    /// The index of the address that last answered: each request starts there and goes on in order.
    first: usize,
}

impl Addresses {
    pub(crate) fn new(invitation: Vec<String>) -> Addresses {
        let invitation = once_each(invitation);
        Addresses {
            list: invitation.clone(),
            invitation,
            first: 0,
        }
    }

    /// The record's usable addresses first, then the invitation's, each address once.
    pub(crate) fn use_record(&mut self, record: Option<Vec<String>>) {
        let list = once_each(record.into_iter().flatten().chain(self.invitation.clone()));
        if list != self.list {
            (self.list, self.first) = (list, 0);
        }
    }

    fn answered(&mut self, list: &[String], at: usize) {
        if self.list == list {
            self.first = at;
        }
    }
}

struct Inner {
    workspace: String,
    key: Key,
    client: Client,
    store: SharedStore,
    addresses: Arc<StdMutex<Addresses>>,
    /// Added to every `created` after a `clock` refusal, never to `made_at`.
    offset: AtomicI64,
    status: watch::Sender<Status>,
    queued: Arc<Notify>,
    /// A read was applied: the copy is to be written.
    applied: Notify,
}

impl Inner {
    /// Runs the loops until one stops; the others are dropped with their connections.
    async fn run(self) {
        let words = tokio::select! {
            w = self.read_loop() => w,
            w = self.change_loop() => w,
            w = self.flush_loop() => w,
        };
        self.set(LinkState::Stopped(words.0)).await;
    }

    /// Edits the status; a change moves the store's revision, so a page sees it.
    async fn edit(&self, change: impl FnOnce(&mut Status)) {
        let changed = self.status.send_if_modified(|s| {
            let mut next = s.clone();
            change(&mut next);
            if next == *s {
                return false;
            }
            if next.state != s.state {
                next.changed_at = now();
            }
            *s = next;
            true
        });
        if changed {
            self.store.lock().await.moved();
        }
    }

    async fn set(&self, state: LinkState) {
        self.edit(|s| s.state = state).await;
    }

    /// Writes the copy after a read was applied, and at most every 2 s (the store's contract). A write that fails is
    /// tried again at the next flush and says so in the status; the person's own work is not in this file.
    async fn flush_loop(&self) -> Words {
        let mut failed = false;
        loop {
            if !failed {
                self.applied.notified().await;
            }
            failed = match store_op(&self.store, |s| s.flush()).await {
                Ok(()) => false,
                Err(words) => {
                    self.edit(|s| s.copy = Some(words.0)).await;
                    true
                }
            };
            if !failed {
                self.edit(|s| s.copy = None).await;
            }
            sleep(FLUSH_EVERY).await;
        }
    }

    /// One read at a time, each answer applied and the next read sent at once, unless the answer brought nothing new
    /// sooner than a second after the read was sent.
    async fn read_loop(&self) -> Words {
        // The number of answers the store had recorded before the first part of the read now under way was sent.
        let mut cut: Option<u64> = None;
        loop {
            let (since, noted) = {
                let held = self.store.lock().await;
                (held.since().map(String::from), cut.unwrap_or_else(|| held.recorded()))
            };
            let read = Read {
                workspace: self.workspace.clone(),
                since: since.clone(),
                // The server holds a read with nothing new for 25 s and the state turns `connected` only at an answer, so
                // until there has been one the read asks to be answered at once.
                wait: Some(match self.status.borrow().state {
                    LinkState::Connected => READ_WAIT,
                    _ => 0,
                }),
                here: None,
            };
            let sent = Instant::now();
            let answer = match self
                .exchange(&read, |a: &ReadAnswer| a.since.is_some())
                .await
            {
                Done::Answer(answer) => answer,
                Done::Stop(words) => return words,
                Done::Refused(r) => return fault("read", &r),
            };
            let (more, same_since) = (answer.more, answer.since == since);
            cut = more.then_some(noted);
            let applied = with_store(&self.store, move |s| {
                let changed = s.apply_read(&answer);
                // A complete answer to a read sent after a change's answer was recorded has that change in it.
                if !more {
                    s.reached(noted);
                }
                (changed, s.addresses())
            })
            .await;
            let (changed, record) = match applied {
                Ok(applied) => applied,
                Err(words) => return words,
            };
            self.addresses.lock().unwrap().use_record(record);
            self.applied.notify_one();
            if !(more || changed || !same_since) {
                sleep_until(sent + MIN_READ).await;
            }
        }
    }

    /// The oldest queued change, sent when it is queued and then, once the answer to it is recorded, the next.
    async fn change_loop(&self) -> Words {
        loop {
            let next = self.store.lock().await.next().cloned();
            let Some(change): Option<Change> = next else {
                self.queued.notified().await;
                continue;
            };
            let id = change.change_id.clone();
            let recorded = match self.exchange(&change, |_: &Changed| true).await {
                Done::Stop(words) => return words,
                Done::Answer(answer) if answer.sets.len() != change.sets.len() => {
                    return Words("the server's answer to a change did not match its sets".into())
                }
                Done::Answer(answer) => {
                    // A read that came first may already hold the change: the copy's write, which drops it from the
                    // outbox, is asked for now and not at the next read's answer.
                    let recorded = store_op(&self.store, move |s| s.answered(&answer)).await;
                    self.applied.notify_one();
                    recorded
                }
                Done::Refused(r) => {
                    let words = fault("change", &r);
                    let dropped = store_op(&self.store, move |s| s.refuse(&id, &r)).await;
                    dropped.and_then(|dropped| if dropped { Ok(()) } else { Err(words) })
                }
            };
            if let Err(words) = recorded {
                return words;
            }
        }
    }

    /// Sends `request`, signed afresh for each try, and returns when the server has answered it with an answer that is
    /// `usable`. Addresses are tried in order from the one that last answered; when none answers, or the server says it
    /// is not ready, wait and start again. Each round may correct `clock` once and sign `replay` again once.
    async fn exchange<R: Request, T: DeserializeOwned>(
        &self,
        request: &R,
        usable: fn(&T) -> bool,
    ) -> Done<T> {
        let (mut wait, mut corrected, mut resigned) = (MIN_WAIT, false, false);
        'round: loop {
            let (list, first) = {
                let held = self.addresses.lock().unwrap();
                (held.list.clone(), held.first)
            };
            let mut why = "no server address is known".to_string();
            for step in 0..list.len() {
                let at = (first + step) % list.len();
                let created = now() + self.offset.load(Ordering::Relaxed);
                let signed = match self.key.sign_request(request, created) {
                    Ok(signed) => signed,
                    Err(words) => return Done::Stop(words),
                };
                let (status, _, body) = match self.client.send(&list[at], signed).await {
                    Ok(answer) => answer,
                    Err(error) => {
                        why = error.to_string();
                        continue;
                    }
                };
                self.addresses.lock().unwrap().answered(&list, at);
                if status == 200 {
                    let Some(answer) = serde_json::from_slice(&body).ok().filter(|a| usable(a))
                    else {
                        why = "the server's answer could not be used".into();
                        continue;
                    };
                    self.set(LinkState::Connected).await;
                    return Done::Answer(answer);
                }
                let refusal = Refusal::read(status, &body);
                match refusal.refused {
                    Code::Clock if !corrected && refusal.now.is_some() => {
                        corrected = true;
                        let server = refusal.now.unwrap_or_default();
                        self.offset.store(server - now(), Ordering::Relaxed);
                        continue 'round;
                    }
                    Code::Replay if !resigned => {
                        resigned = true;
                        continue 'round;
                    }
                    Code::UnknownKey
                    | Code::Revoked
                    | Code::WrongWorkspace
                    | Code::UnsupportedVersion => return Done::Stop(stops(&refusal)),
                    code if code.is_unavailable() || matches!(code, Code::Clock | Code::Replay) => {
                        why = format!("the server asked this computer to wait ({})", refusal.words);
                        break;
                    }
                    _ => {
                        self.set(LinkState::Connected).await;
                        return Done::Refused(refusal);
                    }
                }
            }
            // The wait is counted from the failure: setting the state takes the store's lock, which a page or the
            // copy's write may hold, and that time is part of the wait, not added to it.
            let until = Instant::now() + wait;
            self.set(LinkState::Connecting(Some(why))).await;
            sleep_until(until).await;
            wait = (wait * 2).min(MAX_WAIT);
            corrected = false;
        }
    }
}

/// A refusal the link cannot go on after, in words for the person.
fn stops(r: &Refusal) -> Words {
    Words(match r.refused {
        Code::UnknownKey => format!(
            "the server does not know this computer's key; join the workspace again with a new invitation ({})",
            r.words
        ),
        Code::Revoked => format!(
            "this computer's key was revoked, so it can no longer use the workspace ({})",
            r.words
        ),
        Code::WrongWorkspace => format!("the server does not hold this workspace ({})", r.words),
        _ => format!(
            "this program speaks version v1 of the protocol; the server serves {} ({})",
            r.versions.as_ref().map_or("none it names".into(), |v| v.join(", ")),
            r.words
        ),
    })
}

/// A refusal of a request that only a fault of this client explains (specification section 5).
fn fault(what: &str, r: &Refusal) -> Words {
    Words(format!(
        "the server refused this computer's {what} as a fault of the request, which a retry would not mend ({})",
        r.words
    ))
}
