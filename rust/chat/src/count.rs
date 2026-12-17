//! The count of new posts in each counted channel of one workspace: the posts other people made that the person has not
//! yet read. A pure model with no task, no clock and no call: its caller feeds it each record and delete the socket and
//! a delivering channel's pass hand over, and the window's record of what a drawer showed (`seen`), and reads the counts
//! back. Nothing here is kept past the workspace's service.

use std::collections::{BTreeMap, HashMap};

use sot_protocol::chat::{ChatRecord, Origin, Ts};

use crate::mail::by_owner;
use crate::normalize::{ts_key, Normalized};

/// Counted posts kept per channel; the oldest leave first, and the count says there are more. The wire's bound, so a
/// window never refuses what this holds.
pub const MAX_POSTS: usize = sot_protocol::ops::MAX_COUNT_POSTS as usize;

type Key = (u128, u32);

/// A channel's count: the posts after its mark, at most `MAX_POSTS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Count {
    pub posts: usize,
    /// Older posts after the mark than the `posts` held were dropped at the bound.
    pub more: bool,
}

/// What the channel knows of a `ts` after its mark, whichever order the events about it came in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Post {
    /// Another member's post that counts.
    Live,
    /// A post that was deleted: handed over again, or only after its delete, it never counts.
    Gone,
    /// A `seen` named it before the hub received it: the record, when it arrives, reads to it.
    Read,
}

#[derive(Default)]
struct Chan {
    /// A post at or before this is read: the later of the person's own newest top-level post and the newest `seen`.
    mark: Key,
    /// The newest record received in the channel, whatever its origin and whether or not it is a reply: what a `seen`
    /// is held to, so a window cannot clear a post not yet made.
    newest: Key,
    /// What is known of each `ts` after the mark, at most `MAX_POSTS` of them, the oldest leaving first.
    posts: BTreeMap<Key, Post>,
    /// The newest counted post dropped at the bound; it is still unread while it is after the mark.
    dropped: Key,
}

impl Chan {
    /// The mark only moves forward, and takes what it covers with it.
    fn read_to(&mut self, to: Key) {
        if to > self.mark {
            self.mark = to;
            self.posts = self.posts.split_off(&(to.0, to.1.saturating_add(1)));
        }
    }

    fn put(&mut self, at: Key, kind: Post) {
        self.posts.insert(at, kind);
        while self.posts.len() > MAX_POSTS {
            if let Some((oldest, Post::Live)) = self.posts.pop_first() {
                self.dropped = self.dropped.max(oldest);
            }
        }
    }
}

/// The counted channels of one workspace and its person.
pub struct Counter {
    /// The Slack id of the workspace's person; none when it is not known, and then nothing counts, since the person's
    /// own posts cannot be told from another's.
    person: Option<String>,
    channels: HashMap<String, Chan>,
}

impl Counter {
    pub fn new(person: Option<&str>) -> Counter {
        Counter { person: person.filter(|p| !p.is_empty()).map(String::from), channels: HashMap::new() }
    }

    /// Count a channel from here on. Counting one already counted changes nothing.
    pub fn track(&mut self, channel: &str) {
        self.channels.entry(channel.into()).or_default();
    }

    /// One record received. Idempotent by `ts`: a record handed over twice (the socket's, then a pass's) counts once, and
    /// one at or before the mark or deleted never counts. Only another member's top-level post counts. The person's own
    /// top-level post reads what came before it; a row's, a bot's or the drawer's counts nothing and reads nothing. A
    /// reply is seen only as the newest record.
    pub fn record(&mut self, r: &ChatRecord) {
        let Some(chan) = self.channels.get_mut(&r.channel) else { return };
        let Some(person) = self.person.as_deref() else { return };
        let at = ts_key(&r.ts);
        chan.newest = chan.newest.max(at);
        if ts_key(&r.thread_ts) != at {
            return;
        }
        if chan.posts.get(&at) == Some(&Post::Read) {
            chan.read_to(at);
        }
        if by_owner(r, Some(person)) {
            chan.read_to(at);
        } else if r.origin == Origin::Member && at > chan.mark && !chan.posts.contains_key(&at) {
            chan.put(at, Post::Live);
        }
    }

    /// A post deleted leaves the count, whichever came first, its delete or its record.
    pub fn deleted(&mut self, channel: &str, ts: &Ts) {
        let at = ts_key(ts);
        if let Some(chan) = self.channels.get_mut(channel).filter(|c| at > c.mark && c.posts.get(&at) != Some(&Post::Read)) {
            chan.put(at, Post::Gone);
        }
    }

    /// One event the socket gave: a new record is counted and a delete leaves the count; an edit or anything else changes
    /// nothing.
    pub fn event(&mut self, event: &Normalized) {
        match event {
            Normalized::New(r) => self.record(r),
            Normalized::Deleted { channel, ts, .. } => self.deleted(channel, ts),
            _ => {}
        }
    }

    /// The window's record of the newest post a drawer showed: the mark moves to the earlier of `ts` and the newest
    /// record received, and never back. A `ts` past the newest record reads nothing now, and is read to when the record
    /// with exactly that `ts` arrives; one no post ever has reads nothing.
    pub fn seen(&mut self, channel: &str, ts: &Ts) {
        if let Some(chan) = self.channels.get_mut(channel) {
            let at = ts_key(ts);
            chan.read_to(at.min(chan.newest));
            if at > chan.newest && !chan.posts.contains_key(&at) {
                chan.put(at, Post::Read);
            }
        }
    }

    /// Every channel that has a count now, with it, in channel order.
    pub fn counted(&self) -> Vec<(&str, Count)> {
        let mut out: Vec<(&str, Count)> = self.channels.keys().map(|c| (c.as_str(), self.count(c))).filter(|(_, n)| n.posts > 0).collect();
        out.sort_by_key(|(c, _)| *c);
        out
    }

    /// A channel's count; nothing for a channel not counted.
    pub fn count(&self, channel: &str) -> Count {
        self.channels.get(channel).map_or_else(Count::default, |c| Count { posts: c.posts.values().filter(|p| **p == Post::Live).count(), more: c.dropped > c.mark })
    }
}
