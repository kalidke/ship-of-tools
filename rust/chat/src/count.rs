//! The count of new posts in each counted channel of one workspace: the posts other people made that the person has not
//! yet read. A pure model with no task, no clock and no call: its caller feeds it each record and delete the socket and
//! a delivering channel's pass hand over (`Watches::count` makes the socket's handover), and the window's record of what
//! a drawer showed (`seen`), and reads the counts back. Nothing here is kept past the workspace's service.

use std::collections::{BTreeSet, HashMap};

use sot_protocol::chat::{ChatRecord, Origin, Ts};

use crate::mail::by_owner;
use crate::normalize::ts_key;

/// Counted posts kept per channel; the oldest leave first, and the count says there are more.
pub const MAX_POSTS: usize = 100;

type Key = (u128, u32);

/// A channel's count: the posts after its mark, at most `MAX_POSTS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Count {
    pub posts: usize,
    /// Older posts after the mark than the `posts` held were dropped at the bound.
    pub more: bool,
}

#[derive(Default)]
struct Chan {
    /// A post at or before this is read: the later of the person's own newest top-level post and the newest `seen`.
    mark: Key,
    /// The newest record received in the channel, whatever its origin and whether or not it is a reply: what a `seen`
    /// is held to, so a window cannot clear a post not yet made.
    newest: Key,
    posts: BTreeSet<Key>,
    /// The newest post dropped at the bound; it is still unread while it is after the mark.
    dropped: Key,
}

impl Chan {
    /// The mark only moves forward, and takes the posts it covers with it.
    fn read_to(&mut self, to: Key) {
        if to > self.mark {
            self.mark = to;
            self.posts = self.posts.split_off(&(to.0, to.1.saturating_add(1)));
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
    /// one at or before the mark never counts. Only another member's top-level post counts. The person's own top-level
    /// post reads what came before it; a row's, a bot's or the drawer's counts nothing and reads nothing. A reply is
    /// seen only as the newest record.
    pub fn record(&mut self, r: &ChatRecord) {
        let Some(chan) = self.channels.get_mut(&r.channel) else { return };
        let Some(person) = self.person.as_deref() else { return };
        let at = ts_key(&r.ts);
        chan.newest = chan.newest.max(at);
        if ts_key(&r.thread_ts) != at {
            return;
        }
        if by_owner(r, Some(person)) {
            chan.read_to(at);
        } else if r.origin == Origin::Member && at > chan.mark {
            chan.posts.insert(at);
            while chan.posts.len() > MAX_POSTS {
                if let Some(oldest) = chan.posts.pop_first() {
                    chan.dropped = chan.dropped.max(oldest);
                }
            }
        }
    }

    /// A post deleted leaves the count.
    pub fn deleted(&mut self, channel: &str, ts: &Ts) {
        if let Some(chan) = self.channels.get_mut(channel) {
            chan.posts.remove(&ts_key(ts));
        }
    }

    /// The window's record of the newest post a drawer showed: the mark moves to the earlier of `ts` and the newest
    /// record received, and never back.
    pub fn seen(&mut self, channel: &str, ts: &Ts) {
        if let Some(chan) = self.channels.get_mut(channel) {
            let to = ts_key(ts).min(chan.newest);
            chan.read_to(to);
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
        self.channels.get(channel).map_or_else(Count::default, |c| Count { posts: c.posts.len(), more: c.dropped > c.mark })
    }
}
