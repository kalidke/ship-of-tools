//! The count of new posts in each counted channel of one workspace: the posts other people made that the person has not
//! yet read. A pure model with no task, no clock and no call: its caller feeds it each record and delete the socket and
//! a delivering channel's pass hand over, and the window's record of what a drawer showed (`seen`), and reads the counts
//! back. Nothing here is kept past the workspace's service.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use sot_protocol::chat::{text_segments, ChatRecord, Origin, TextSegment, Ts};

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
    /// How many of those posts mention the person (`mentions`).
    pub mentions: usize,
    /// Older posts after the mark than the `posts` held were dropped at the bound.
    pub more: bool,
}

#[derive(Default)]
struct Chan {
    /// A post at or before this is read: the later of the person's own newest top-level post and the newest `seen`.
    mark: Key,
    /// The counted posts after the mark, at most `MAX_POSTS` of them, the oldest leaving first, each with whether it mentions
    /// the person.
    posts: BTreeMap<Key, bool>,
    /// The newest counted post dropped at the bound; it is still unread while it is after the mark.
    dropped: Key,
    /// The posts deleted after the mark, at most `MAX_POSTS` of them, the oldest leaving first: a record of one that comes
    /// later (a pass's, a catch-up read's page that was asked before the delete) is refused, so a delete is never undone.
    gone: BTreeSet<Key>,
}

impl Chan {
    /// The mark only moves forward, and takes what it covers with it.
    fn read_to(&mut self, to: Key) {
        if to > self.mark {
            self.mark = to;
            self.posts = self.posts.split_off(&(to.0, to.1.saturating_add(1)));
            self.gone = self.gone.split_off(&(to.0, to.1.saturating_add(1)));
        }
    }

    fn put(&mut self, at: Key, mention: bool) {
        if self.gone.contains(&at) {
            return;
        }
        self.posts.entry(at).or_insert(mention);
        if self.posts.len() > MAX_POSTS {
            self.dropped = self.dropped.max(self.posts.pop_first().map(|(at, _)| at).unwrap_or_default());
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
    /// Counts `channels` from here on.
    pub fn new<'a>(person: Option<&str>, channels: impl IntoIterator<Item = &'a str>) -> Counter {
        Counter { person: person.filter(|p| !p.is_empty()).map(String::from), channels: channels.into_iter().map(|c| (c.into(), Chan::default())).collect() }
    }

    /// One record received. Idempotent by `ts`: a record handed over twice (the socket's, then a pass's) counts once, and
    /// one at or before the mark never counts. Only another member's top-level post counts. The person's own top-level
    /// post reads what came before it; a row's, a bot's or the drawer's counts nothing and reads nothing.
    pub fn record(&mut self, r: &ChatRecord) {
        let Some(chan) = self.channels.get_mut(&r.channel) else { return };
        let Some(person) = self.person.as_deref() else { return };
        let at = ts_key(&r.ts);
        if ts_key(&r.thread_ts) != at {
            return;
        }
        if by_owner(r, Some(person)) {
            chan.read_to(at);
        } else if r.origin == Origin::Member && at > chan.mark {
            chan.put(at, mentions(&r.text, person));
        }
    }

    /// A read of a channel's newest page of top-level messages after the socket was down or being made again, `page` whole:
    /// a post of another member newer than `after` (the instant the service started, so a read never counts what was there
    /// before it) and than the mark joins the count, once however often it is read; a counted post inside the page's range
    /// that the page lacks is gone (a delete the socket never told) and leaves; the person's own post reads what came
    /// before it, as `record` does. Posts older than the page are never touched.
    pub fn catch_up(&mut self, channel: &str, page: &[ChatRecord], after: &Ts) {
        let Some(person) = self.person.clone() else { return };
        let Some(chan) = self.channels.get_mut(channel) else { return };
        let held: BTreeSet<Key> = page.iter().filter(|r| r.channel == channel).map(|r| ts_key(&r.ts)).collect();
        if let (Some(&oldest), Some(&newest)) = (held.first(), held.last()) {
            chan.posts.retain(|at, _| *at < oldest || *at > newest || held.contains(at));
        }
        let floor = ts_key(after);
        for r in page.iter().filter(|r| ts_key(&r.ts) > floor || by_owner(r, Some(&person))) {
            self.record(r);
        }
    }

    /// A post deleted leaves the count, and no record of it counts afterward: a post deleted is deleted whatever order its
    /// record and its delete come in (a pass's or a catch-up page's record that was read before the delete included). The
    /// last `MAX_POSTS` deletes after the mark are remembered; a post older than the oldest of them is not protected.
    pub fn deleted(&mut self, channel: &str, ts: &Ts) {
        if let Some(chan) = self.channels.get_mut(channel) {
            let at = ts_key(ts);
            chan.posts.remove(&at);
            if at > chan.mark {
                chan.gone.insert(at);
                if chan.gone.len() > MAX_POSTS {
                    chan.gone.pop_first();
                }
            }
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

    /// The newest post a drawer showed: the mark moves to `ts`, and never back. Every post at or before `ts` is one the
    /// drawer showed or an older one.
    pub fn seen(&mut self, channel: &str, ts: &Ts) {
        if let Some(chan) = self.channels.get_mut(channel) {
            chan.read_to(ts_key(ts));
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
        self.channels.get(channel).map_or_else(Count::default, |c| Count { posts: c.posts.len(), mentions: c.posts.values().filter(|m| **m).count(), more: c.dropped > c.mark })
    }
}

/// Whether `text` holds a mention token of `person`: Slack's `<@id>` or `<@id|label>`, read as wire's one text grammar reads
/// them, so a literal `<@id>` the poster typed (sent escaped, and so plain text) is none, and neither is `<!here>`,
/// `<!channel>`, a user group's `<!subteam^…>` or another person's id.
fn mentions(text: &str, person: &str) -> bool {
    text_segments(text).iter().any(|s| match s {
        TextSegment::Markup(token) => token.strip_prefix("<@").and_then(|t| t.strip_suffix('>')).is_some_and(|t| t.split('|').next() == Some(person)),
        TextSegment::Text(_) => false,
    })
}
