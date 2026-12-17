//! The model of the watched channels (docs/history/slack-client-plan.md, rule M5): what each watched channel holds, kept
//! true across the socket's events, a snapshot and the socket's gaps. A pure model with no task and no call: its caller
//! reads the socket and the API and tells it what happened. Registration (`watch`) precedes the snapshot (`begin`);
//! while a snapshot is pending, live changes go into a bounded overlay applied after it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

use sot_protocol::chat::{ChatRecord, Ts};

use crate::normalize::{ts_key, valid_id, Normalized};
use crate::service::{Service, ENDED, FREE, HELD};
use crate::socket::{Gap, Taken};

/// Channels watched at once.
pub const MAX_CHANNELS: usize = 32;
/// Messages kept per channel; the oldest leave first.
pub const MAX_KEPT: usize = 100;
/// Live changes kept per channel while its snapshot is pending; one more forces a resync.
pub const MAX_OVERLAY: usize = 128;

type Key = (u128, u32);

/// Why a channel could not be watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchError {
    /// `MAX_CHANNELS` are already watched.
    Full,
    /// Not a channel id.
    Invalid,
}

/// Where a watched channel stands. Only `Complete` says its messages are the channel's latest page and every change
/// since; `Needed` and `Pending` show what is held, which may be stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// A snapshot is owed: not yet begun, or lost.
    Needed,
    /// A snapshot was begun and not answered.
    Pending,
    Complete,
}

/// What a `wait` ended with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wake {
    /// Something was queued or latched: pump.
    Look,
    /// The bound passed with nothing to take.
    Idle,
    /// The service is no longer running, or this `Watches` is not its own: there is nothing more to wait for.
    Stopped,
}

/// What `loaded` did with a snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loaded {
    Complete,
    /// A gap or an overlay overflow made the snapshot unsafe: nothing was kept, and a new one is owed.
    Resync,
    /// Not the channel's pending snapshot (unwatched, or another one began since): ignored.
    Stale,
}

/// What one take of the socket gave the delivering and counted channels, with the gap number the model knew.
pub struct Arrived {
    /// Every new record taken of a delivering or a counted channel, root or reply, any origin, in take order (not `ts`
    /// order). A caller of one kind skips the other's channels.
    pub records: Vec<ChatRecord>,
    /// Each delete taken of a counted channel (channel and `ts`), in take order. No delete of a channel only delivering is
    /// handed over.
    pub gone: Vec<(String, Ts)>,
    /// The highest gap number seen; it only rises, and `reconcile` clearing the gap does not lower it.
    pub gap: u64,
}

enum Change {
    /// `replaces`: it came from a `message_changed`, so it replaces the held record and is never added (not Slack's
    /// `edited` flag, which `record.edited` carries).
    Put { record: ChatRecord, replaces: bool },
    Delete(Key),
}

enum Phase {
    Needed,
    /// `read`: the gap the model knew when the snapshot began.
    Pending { ticket: u64, read: Option<Gap>, overlay: Vec<Change>, overflow: bool },
    Complete,
}

struct Channel {
    phase: Phase,
    messages: BTreeMap<Key, ChatRecord>,
}

impl Channel {
    fn apply(&mut self, change: Change) {
        match change {
            Change::Delete(k) => {
                self.messages.remove(&k);
            }
            Change::Put { record, replaces } => {
                let k = ts_key(&record.ts);
                if replaces {
                    // An edit of a message not held is not added: it is older than the page, and a newer one
                    // missed would have been a gap.
                    if let Some(held) = self.messages.get_mut(&k) {
                        *held = record;
                    }
                    return;
                } else {
                    // A new message never replaces what is held: the snapshot may already carry a later edit.
                    self.messages.entry(k).or_insert(record);
                }
                self.trim();
            }
        }
    }

    fn trim(&mut self) {
        while self.messages.len() > MAX_KEPT {
            self.messages.pop_first();
        }
    }
}

/// The watched channels of one workspace and the socket gap they answer to. One per `Service`, made by
/// `Service::watches`.
pub struct Watches {
    /// The service's claim, released on drop; none for a model with no service (tests).
    claim: Option<Arc<AtomicU8>>,
    gap: Option<Gap>,
    /// The highest gap number seen. The gap moves forward only: a value read earlier, handed in later, is ignored.
    seen: u64,
    tickets: u64,
    channels: HashMap<String, Channel>,
    /// Channels whose every new record is handed over, apart from `channels`: none is a watch, so none keeps
    /// `reconcile` from clearing the gap.
    delivering: HashSet<String>,
    /// Channels whose every new and deleted record is handed over, as `delivering`'s new ones are, for the counts.
    counted: HashSet<String>,
}

impl Watches {
    pub(crate) fn claimed(claim: Arc<AtomicU8>) -> Watches {
        Watches { claim: Some(claim), gap: None, seen: 0, tickets: 0, channels: HashMap::new(), delivering: HashSet::new(), counted: HashSet::new() }
    }

    #[cfg(test)]
    pub(crate) fn new() -> Watches {
        Watches { claim: None, gap: None, seen: 0, tickets: 0, channels: HashMap::new(), delivering: HashSet::new(), counted: HashSet::new() }
    }

    pub(crate) fn claims(&self, claim: &Arc<AtomicU8>) -> bool {
        self.claim.as_ref().is_some_and(|c| Arc::ptr_eq(c, claim))
    }

    /// Register a channel, before its snapshot. Watching one already watched changes nothing.
    pub fn watch(&mut self, channel: &str) -> Result<(), WatchError> {
        if !valid_id(channel) {
            return Err(WatchError::Invalid);
        }
        if !self.channels.contains_key(channel) {
            if self.channels.len() >= MAX_CHANNELS {
                return Err(WatchError::Full);
            }
            let ch = Channel { phase: Phase::Needed, messages: BTreeMap::new() };
            self.channels.insert(channel.into(), ch);
        }
        Ok(())
    }

    /// Hand over every new record of a channel from here on, through the `Arrived` of each `pump` and `begin`. Its
    /// bound (`MAX_CHANNELS`) is the configuration's refusal alone (`config::MAX_DELIVERING`); an id that is no
    /// channel's is refused as `watch` does. The channel is no watch: it never keeps `reconcile` from clearing the gap.
    pub fn deliver(&mut self, channel: &str) -> Result<(), WatchError> {
        if !valid_id(channel) {
            return Err(WatchError::Invalid);
        }
        self.delivering.insert(channel.into());
        Ok(())
    }

    /// Hand over every new and deleted record of a channel from here on, as `deliver` does for the new ones: the counts'
    /// feed, whether or not anything watches or delivers the channel. It is refused as `deliver` refuses; its bound is the
    /// configuration's.
    pub fn count(&mut self, channel: &str) -> Result<(), WatchError> {
        if !valid_id(channel) {
            return Err(WatchError::Invalid);
        }
        self.counted.insert(channel.into());
        Ok(())
    }

    /// Forget a channel, whatever it was doing; an answer to its pending snapshot is `Stale`.
    pub fn unwatch(&mut self, channel: &str) {
        self.channels.remove(channel);
    }

    /// Whether the service that made this `Watches` has stopped: nothing held is current, and nothing more comes.
    fn ended(&self) -> bool {
        self.claim.as_ref().is_some_and(|c| c.load(Ordering::SeqCst) == ENDED)
    }

    /// Once the service has stopped every channel reads `Needed`, whatever this `Watches` is called against.
    pub fn state(&self, channel: &str) -> Option<State> {
        let ended = self.ended();
        self.channels.get(channel).map(|c| match c.phase {
            _ if ended => State::Needed,
            Phase::Needed => State::Needed,
            Phase::Pending { .. } => State::Pending,
            Phase::Complete => State::Complete,
        })
    }

    /// The held messages, oldest first.
    pub fn messages(&self, channel: &str) -> Vec<&ChatRecord> {
        self.channels.get(channel).map(|c| c.messages.values().collect()).unwrap_or_default()
    }

    /// The socket's gap as a caller read it. A gap newer than any seen makes every complete channel owe a snapshot,
    /// and one pending is refused when it is answered; an older value, read before a newer one was seen, changes nothing.
    pub(crate) fn sync(&mut self, current: Option<Gap>) {
        if let Some(g) = current.filter(|g| g.seq > self.seen) {
            self.seen = g.seq;
            self.gap = Some(g);
            for c in self.channels.values_mut() {
                if matches!(c.phase, Phase::Complete) {
                    c.phase = Phase::Needed;
                }
            }
        }
    }

    /// Begin a channel's snapshot, after the channel was registered. The service's pending events and gap are taken
    /// here and applied before the channel goes pending, so an event queued before the snapshot never wins over it and
    /// no order is left to the caller. The ticket goes back with the answer; `None` when the channel is
    /// unwatched or its snapshot is already pending or done (the events are applied either way). The delivering
    /// channels' new records among the events come back in the same call, so the handover never outgrows one take.
    #[must_use]
    pub fn begin(&mut self, channel: &str, service: &Service) -> (Option<u64>, Arrived) {
        if self.ended() {
            return (None, Arrived { records: Vec::new(), gone: Vec::new(), gap: self.seen });
        }
        let arrived = self.apply_taken(service.take(self));
        (self.start(channel), arrived)
    }

    /// The events pending in the socket, applied and the gap synced: what a caller does whenever `wait` says look,
    /// a snapshot pending or not. The take happens under this exclusive borrow, so no caller holds a taken event across a lock or an await while another
    /// applies newer ones. The delivering channels' new records among them are handed back, each once, in take order
    /// (not `ts` order); a stopped service takes nothing, so hands nothing over.
    #[must_use]
    pub fn pump(&mut self, service: &Service) -> Arrived {
        self.apply_taken(service.take(self))
    }

    /// Wait at most `within` for something to take: an event queued or a gap latched, or anything still queued.
    /// `Look` means pump (and may be spurious), `Idle` a bound reached with nothing to take, `Stopped` the service
    /// is no longer running, a wait in flight included, and every call after says so at once: a loop ends there.
    /// Taking `&mut self` is what makes one wait in flight the only wait: a second waiter would take the wake the
    /// pump needs.
    pub async fn wait(&mut self, service: &Service, within: Duration) -> Wake {
        let Some(w) = service.waiter(self) else { return Wake::Stopped };
        let woke = w.wait(within).await;
        if !service.running() {
            Wake::Stopped
        } else if woke {
            Wake::Look
        } else {
            Wake::Idle
        }
    }

    pub(crate) fn apply_taken(&mut self, taken: Taken) -> Arrived {
        self.sync(taken.gap);
        let mut records = Vec::new();
        let mut gone = Vec::new();
        for event in &taken.events {
            // Before `apply`'s top-level filter: a reply, a broadcast and a row's post are handed over too.
            match event {
                Normalized::New(r) if self.delivering.contains(&r.channel) || self.counted.contains(&r.channel) => records.push(r.clone()),
                Normalized::Deleted { channel, ts, .. } if self.counted.contains(channel) => gone.push((channel.clone(), ts.clone())),
                _ => {}
            }
            self.apply(event);
        }
        Arrived { records, gone, gap: self.seen }
    }

    #[cfg(test)]
    pub(crate) fn begin_taken(&mut self, channel: &str, taken: Taken) -> Option<u64> {
        let _ = self.apply_taken(taken);
        self.start(channel)
    }

    fn start(&mut self, channel: &str) -> Option<u64> {
        let read = self.gap;
        let c = self.channels.get_mut(channel).filter(|c| matches!(c.phase, Phase::Needed))?;
        self.tickets += 1;
        c.phase = Phase::Pending { ticket: self.tickets, read, overlay: Vec::new(), overflow: false };
        Some(self.tickets)
    }

    /// The snapshot is the channel's latest page; the service's gap is read as it arrives, so a
    /// loss since `begin` refuses it. Only its top-level messages of this channel are kept. The overlay is
    /// applied after it, so a live edit or delete wins over the snapshot's older content.
    pub fn loaded(&mut self, channel: &str, ticket: u64, records: Vec<ChatRecord>, service: &Service) -> Loaded {
        if !service.owns(self) || self.ended() {
            return Loaded::Stale;
        }
        self.loaded_at(channel, ticket, records, service.gap())
    }

    pub(crate) fn loaded_at(&mut self, channel: &str, ticket: u64, records: Vec<ChatRecord>, now: Option<Gap>) -> Loaded {
        self.sync(now);
        let gap = self.gap;
        let Some(c) = self.channels.get_mut(channel) else { return Loaded::Stale };
        let Phase::Pending { ticket: t, read, overlay, overflow } = &mut c.phase else { return Loaded::Stale };
        if *t != ticket {
            return Loaded::Stale;
        }
        if *overflow || *read != gap {
            c.phase = Phase::Needed;
            return Loaded::Resync;
        }
        let overlay = std::mem::take(overlay);
        let top = |r: &ChatRecord| r.channel == channel && ts_key(&r.thread_ts) == ts_key(&r.ts);
        c.messages = records.into_iter().filter(top).map(|r| (ts_key(&r.ts), r)).collect();
        c.trim();
        for change in overlay {
            c.apply(change);
        }
        c.phase = Phase::Complete;
        Loaded::Complete
    }

    /// The snapshot could not be had (an error, a stopped service, a dropped call): a new one is owed.
    pub fn failed(&mut self, channel: &str, ticket: u64) {
        if let Some(c) = self.channels.get_mut(channel) {
            if matches!(c.phase, Phase::Pending { ticket: t, .. } if t == ticket) {
                c.phase = Phase::Needed;
            }
        }
    }

    /// One socket event. True when a watch took it; an event for a channel nobody watches, a thread reply (replies
    /// belong to the thread, and a parent's count is not tracked) and a non-message are not kept.
    pub(crate) fn apply(&mut self, event: &Normalized) -> bool {
        let (channel, change) = match event {
            Normalized::New(r) | Normalized::Edited(r) => {
                if ts_key(&r.thread_ts) != ts_key(&r.ts) {
                    return false;
                }
                let replaces = matches!(event, Normalized::Edited(_));
                (&r.channel, Change::Put { record: r.clone(), replaces })
            }
            Normalized::Deleted { channel, ts, .. } => (channel, Change::Delete(ts_key(ts))),
            _ => return false,
        };
        let Some(c) = self.channels.get_mut(channel) else { return false };
        match &mut c.phase {
            Phase::Pending { overlay, overflow, .. } => {
                if overlay.len() >= MAX_OVERLAY {
                    *overflow = true;
                    overlay.clear();
                } else if !*overflow {
                    overlay.push(change);
                }
            }
            _ => c.apply(change),
        }
        true
    }

    /// Clear the socket's gap, through the service (`Socket::reconciled`), when every watch has resynced from a snapshot
    /// begun after that gap was read. `clear` refuses when something was lost since, and the gap stays.
    pub fn reconcile(&mut self, service: &Service) -> bool {
        self.reconcile_with(|g| service.reconciled(g))
    }

    pub(crate) fn reconcile_with(&mut self, clear: impl FnOnce(Gap) -> bool) -> bool {
        let Some(gap) = self.gap else { return false };
        if self.channels.values().all(|c| matches!(c.phase, Phase::Complete)) && clear(gap) {
            self.gap = None;
            return true;
        }
        false
    }
}

impl Drop for Watches {
    fn drop(&mut self) {
        if let Some(c) = &self.claim {
            // A stop's end stays: only a `Watches` of a running service frees the claim.
            let _ = c.compare_exchange(HELD, FREE, Ordering::SeqCst, Ordering::SeqCst);
        }
    }
}
