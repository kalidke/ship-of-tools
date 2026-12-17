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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    /// No answer from the server yet, or the last try failed.
    Connecting,
    /// The server answered the last read or send.
    Connected,
    /// The link ended; the words are for the person. Changes stay queued.
    Stopped(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub state: LinkState,
    /// When the state last changed, seconds since 1970.
    pub changed_at: i64,
}

/// A running link. Dropping it ends both connections at once; a change in flight is sent again at the next start.
pub struct Link {
    store: SharedStore,
    status: watch::Receiver<Status>,
    queued: Arc<Notify>,
    task: JoinHandle<()>,
}

impl Link {
    /// Starts the link for the workspace `store` was opened with, to the server whose certificate is `pin`, trying
    /// `addresses` in order (the store's `server` record replaces them when it holds one).
    pub async fn start(
        pin: Pin,
        addresses: Vec<String>,
        key: Key,
        store: SharedStore,
    ) -> Result<Link, Error> {
        let client = Client::new(pin)?;
        let (workspace, known) = {
            let held = store.lock().await;
            (held.workspace().to_string(), held.addresses())
        };
        let (status, watcher) = watch::channel(Status {
            state: LinkState::Connecting,
            changed_at: now(),
        });
        let queued = Arc::new(Notify::new());
        let inner = Inner {
            workspace,
            key,
            client,
            store: store.clone(),
            addresses: StdMutex::new(known.unwrap_or(addresses)),
            offset: AtomicI64::new(0),
            status,
            queued: queued.clone(),
        };
        let task = tokio::spawn(inner.run());
        Ok(Link {
            store,
            status: watcher,
            queued,
            task,
        })
    }

    /// Queues a change in the store and has the link send it at once. Use this, not `Store::queue`, while a link runs.
    pub async fn queue(
        &self,
        sets: Vec<Set>,
        made_at: i64,
        via: &str,
    ) -> Result<String, StoreError> {
        let via = via.to_string();
        let id = with_store(&self.store, move |s| s.queue(sets, made_at, &via))
            .await
            .map_err(StoreError::Refused)??;
        self.queued.notify_one();
        Ok(id)
    }

    pub fn store(&self) -> &SharedStore {
        &self.store
    }

    pub fn status(&self) -> Status {
        self.status.borrow().clone()
    }

    /// Changes whenever the state does.
    pub fn watch(&self) -> watch::Receiver<Status> {
        self.status.clone()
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

/// `f` on the store, on a thread of the blocking pool: the store writes files.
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

struct Inner {
    workspace: String,
    key: Key,
    client: Client,
    store: SharedStore,
    addresses: StdMutex<Vec<String>>,
    /// Added to every `created` after a `clock` refusal, never to `made_at`.
    offset: AtomicI64,
    status: watch::Sender<Status>,
    queued: Arc<Notify>,
}

impl Inner {
    /// Runs both loops until one stops; the other is dropped with its connection.
    async fn run(self) {
        let words = tokio::select! {
            w = self.read_loop() => w,
            w = self.change_loop() => w,
        };
        self.set(LinkState::Stopped(words.0)).await;
    }

    async fn set(&self, state: LinkState) {
        let changed = self.status.send_if_modified(|s| {
            let differs = s.state != state;
            if differs {
                *s = Status {
                    state: state.clone(),
                    changed_at: now(),
                };
            }
            differs
        });
        if changed {
            self.store.lock().await.moved();
        }
    }

    async fn flush(&self) -> Result<(), Words> {
        store_op(&self.store, |s| s.flush()).await
    }

    /// One read at a time, each answer applied at once and the next read sent at once. The copy is written at most
    /// every 2 s: an answer that comes sooner after a write is written when the 2 s are out, while the next read waits.
    async fn read_loop(&self) -> Words {
        let (mut flushed, mut due): (Option<Instant>, Option<Instant>) = (None, None);
        loop {
            let since = self.store.lock().await.since().map(String::from);
            let read = Read {
                workspace: self.workspace.clone(),
                since,
                wait: Some(READ_WAIT),
                here: None,
            };
            let exchange = self.exchange::<_, ReadAnswer>(&read);
            tokio::pin!(exchange);
            let done = loop {
                tokio::select! {
                    done = &mut exchange => break done,
                    () = sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
                        due = None;
                        flushed = Some(Instant::now());
                        if let Err(words) = self.flush().await {
                            return words;
                        }
                    }
                }
            };
            let answer = match done {
                Done::Answer(answer) => answer,
                Done::Stop(words) => return words,
                Done::Refused(r) => return fault("read", &r),
            };
            let applied = with_store(&self.store, move |s| {
                s.apply_read(&answer);
                s.addresses()
            })
            .await;
            match applied {
                Ok(Some(addresses)) => *self.addresses.lock().unwrap() = addresses,
                Ok(None) => {}
                Err(words) => return words,
            }
            match flushed {
                Some(at) if at.elapsed() < FLUSH_EVERY => due = Some(at + FLUSH_EVERY),
                _ => {
                    flushed = Some(Instant::now());
                    if let Err(words) = self.flush().await {
                        return words;
                    }
                }
            }
        }
    }

    /// The oldest queued change, sent when it is queued and then, once the answer to it is recorded, the next.
    async fn change_loop(&self) -> Words {
        loop {
            let next = with_store(&self.store, |s| s.next().cloned()).await;
            let change: Change = match next {
                Ok(Some(change)) => change,
                Ok(None) => {
                    self.queued.notified().await;
                    continue;
                }
                Err(words) => return words,
            };
            let id = change.change_id.clone();
            let recorded = match self.exchange::<_, Changed>(&change).await {
                Done::Stop(words) => return words,
                Done::Answer(answer) if answer.sets.len() != change.sets.len() => {
                    return Words("the server's answer to a change did not match its sets".into())
                }
                Done::Answer(answer) => store_op(&self.store, move |s| s.answered(&answer)).await,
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

    /// Sends `request`, signed afresh for each try, and returns when the server has answered it. Addresses are tried in
    /// order; when none answers, or the server says it is not ready, wait and start again; `clock` and `replay` are
    /// corrected once.
    async fn exchange<R: Request, T: DeserializeOwned>(&self, request: &R) -> Done<T> {
        let (mut wait, mut corrected, mut resigned) = (MIN_WAIT, false, false);
        'round: loop {
            let addresses = self.addresses.lock().unwrap().clone();
            for address in &addresses {
                let created = now() + self.offset.load(Ordering::Relaxed);
                let signed = match self.key.sign_request(request, created) {
                    Ok(signed) => signed,
                    Err(words) => return Done::Stop(words),
                };
                let Ok((status, _, body)) = self.client.send(address, signed).await else {
                    continue;
                };
                if status == 200 {
                    let Ok(answer) = serde_json::from_slice(&body) else {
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
                        break
                    }
                    _ => {
                        self.set(LinkState::Connected).await;
                        return Done::Refused(refusal);
                    }
                }
            }
            self.set(LinkState::Connecting).await;
            sleep(wait).await;
            wait = (wait * 2).min(MAX_WAIT);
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
