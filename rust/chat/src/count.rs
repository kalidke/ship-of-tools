//! The count of new posts in each counted channel of one workspace: every post the person neither made nor has read yet, a
//! session's and an app's as a member's. A pure model with no task, no clock and no call: its caller feeds it each record and delete the socket and
//! a delivering channel's pass hand over, the window's record of what a drawer showed (`seen`) and Slack's answers of the
//! person's read markers (`next_ask`, `answered`, the clock passed in), and reads the counts back. Nothing here is kept past the workspace's service.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

use sot_protocol::chat::{text_segments, ChatRecord, TextSegment, Ts};
use sot_protocol::ops::{ChatMarks, ChatThreadCount};

use crate::api::ApiError;
use crate::mail::by_owner;
use crate::normalize::{ts_key, Normalized};

/// Counted posts kept per channel; the oldest leave first, and the count says there are more. The wire's bound, so a
/// window never refuses what this holds.
pub const MAX_POSTS: usize = sot_protocol::ops::MAX_COUNT_POSTS as usize;
/// The person's threads kept per channel; past it the one read longest ago leaves with its replies. The wire's bound, as
/// `MAX_POSTS` is.
pub const MAX_THREADS: usize = sot_protocol::ops::MAX_COUNT_THREADS;

/// How often Slack is asked for the person's read marker of a place that has a count: a channel's top level, or a thread.
#[derive(Clone, Copy, Debug)]
pub struct AskPace {
    /// The least time between two asks of one place.
    pub every: Duration,
    /// The least time between two asks of one workspace: 20 a minute, under the 50 or so Slack allows.
    pub apart: Duration,
    /// The time between two asks of a place Slack gave no marker for, and of any place of a kind it refused for want of its two
    /// permissions. It is asked again, since a person who adds them may keep the same token, and a connect with the same
    /// tokens restarts nothing.
    pub refused: Duration,
}

impl AskPace {
    pub const PRODUCT: AskPace = AskPace { every: Duration::from_secs(30), apart: Duration::from_secs(3), refused: Duration::from_secs(600) };
}

type Key = (u128, u32);

/// A channel's count: the posts after its mark, at most `MAX_POSTS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Count {
    pub posts: usize,
    /// How many of those posts mention the person (`mentions`).
    pub mentions: usize,
    /// The replies after their threads' marks, over all the person's threads of the channel, at most `MAX_POSTS`.
    pub replies: usize,
    /// How many of those replies mention the person.
    pub reply_mentions: usize,
    /// Older posts or replies after a mark than those counted were dropped at a bound.
    pub more: bool,
    /// Whether Slack gives the person's read markers of the channel and its threads.
    pub marks: ChatMarks,
}

/// Where a channel's counted posts are, beside their sums (`Count`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Unread {
    /// The oldest counted post of the channel's top level.
    pub first: Option<Ts>,
    /// The threads with counted replies, by their first message's time.
    pub threads: Vec<ChatThreadCount>,
}

/// Posts read together, under one mark: a channel's top level, or one thread.
#[derive(Default)]
struct Place {
    /// A post at or before this is read: the latest of the person's own newest post here, the newest `seen` and Slack's marker.
    mark: Key,
    /// The counted posts after the mark, at most `MAX_POSTS` of them, the oldest leaving first, each with whether it mentions
    /// the person.
    posts: BTreeMap<Key, bool>,
    /// The newest counted post dropped at the bound; it is still unread while it is after the mark.
    dropped: Key,
    /// The fixed code of Slack's last answer of the person's read marker of this place, empty before the first, and when it came.
    code: String,
    asked: Option<Instant>,
}

#[derive(Default)]
struct Chan {
    top: Place,
    /// The person's threads, those they started, replied in or were mentioned in by a reply, by the parent's time, at most
    /// `MAX_THREADS`.
    threads: BTreeMap<Key, Place>,
    /// The last posts deleted, at most `MAX_POSTS` of them, the oldest leaving first: a record of one that comes
    /// later (a pass's, a catch-up read's page that was asked before the delete) is refused, so a delete is never undone.
    gone: BTreeSet<Key>,
}

impl Place {
    /// The mark only moves forward, and takes what it covers with it.
    fn read_to(&mut self, to: Key) {
        if to > self.mark {
            self.mark = to;
            self.posts = self.posts.split_off(&(to.0, to.1.saturating_add(1)));
        }
    }

    fn put(&mut self, at: Key, mention: bool) {
        self.posts.entry(at).or_insert(mention);
        if self.posts.len() > MAX_POSTS {
            self.dropped = self.dropped.max(self.posts.pop_first().map(|(at, _)| at).unwrap_or_default());
        }
    }

    fn mentions(&self) -> usize {
        self.posts.values().filter(|m| **m).count()
    }
}

impl Chan {
    /// The thread of `root` is the person's, read up to `to`; past the bound the one read longest ago leaves.
    fn keep(&mut self, root: Key, to: Key) {
        self.threads.entry(root).or_default().read_to(to);
        if self.threads.len() > MAX_THREADS {
            let oldest = self.threads.iter().min_by_key(|(_, t)| t.mark).map(|(root, _)| *root);
            self.threads.remove(&oldest.unwrap_or_default());
        }
    }

    /// Every place of the channel: its top level, then each thread with its first message's time.
    fn places(&self) -> impl Iterator<Item = (Option<Key>, &Place)> {
        std::iter::once((None, &self.top)).chain(self.threads.iter().map(|(root, t)| (Some(*root), t)))
    }
}

/// The counted channels of one workspace and its person.
pub struct Counter {
    /// The Slack id of the workspace's person; none when it is not known, and then nothing counts, since the person's
    /// own posts cannot be told from another's.
    person: Option<String>,
    channels: HashMap<String, Chan>,
    /// When Slack last answered a read marker of the workspace.
    asked: Option<Instant>,
    /// When Slack refused the last ask for a channel's marker, and the last for a thread's, for want of a permission; `None` where
    /// it did not. The two need different permissions, and a refusal is the login's: every place's of the kind, a later one's too.
    no_scope: [Option<Instant>; 2],
}

impl Counter {
    /// Counts `channels` from here on.
    pub fn new<'a>(person: Option<&str>, channels: impl IntoIterator<Item = &'a str>) -> Counter {
        Counter { person: person.filter(|p| !p.is_empty()).map(String::from), channels: channels.into_iter().map(|c| (c.into(), Chan::default())).collect(), asked: None, no_scope: [None; 2] }
    }

    /// One record received. Idempotent by `ts`: a record handed over twice (the socket's, then a pass's) counts once, and
    /// one at or before its place's mark never counts. The person's own post (`by_owner`) reads what came before it in its own
    /// place, a top-level post the channel's and a reply its thread's alone, and makes the thread theirs (a top-level post the
    /// one it may start). Any other post counts, whoever made it: at the channel's top level, or as a reply in a thread of the
    /// person's, which a reply that mentions them makes it from that reply on.
    pub fn record(&mut self, r: &ChatRecord) {
        let Some(chan) = self.channels.get_mut(&r.channel) else { return };
        let Some(person) = self.person.as_deref() else { return };
        let (at, root) = (ts_key(&r.ts), ts_key(&r.thread_ts));
        if by_owner(r, Some(person)) {
            if at == root {
                chan.top.read_to(at);
            }
            return chan.keep(root, at);
        }
        if chan.gone.contains(&at) {
            return;
        }
        let mention = mentions(&r.text, person);
        if mention && at != root && !chan.threads.contains_key(&root) {
            // Read up to just before this reply: it counts, and the thread is not the one read longest ago.
            chan.keep(root, at.1.checked_sub(1).map_or((at.0.saturating_sub(1), u32::MAX), |frac| (at.0, frac)));
        }
        let place = if at == root { Some(&mut chan.top) } else { chan.threads.get_mut(&root) };
        if let Some(place) = place.filter(|p| at > p.mark) {
            place.put(at, mention);
        }
    }

    /// A read of a channel's newest page of top-level messages after the socket was down or being made again, `page` whole:
    /// a post not the person's newer than `after` (the instant the service started, so a read never counts what was there
    /// before it) and than the mark joins the count, once however often it is read; a counted post inside the page's range
    /// that the page lacks is gone (a delete the socket never told) and leaves; the person's own post reads what came
    /// before it, as `record` does. Posts older than the page are never touched.
    pub fn catch_up(&mut self, channel: &str, page: &[ChatRecord], after: &Ts) {
        let Some(person) = self.person.clone() else { return };
        let Some(chan) = self.channels.get_mut(channel) else { return };
        let held: BTreeSet<Key> = page.iter().filter(|r| r.channel == channel).map(|r| ts_key(&r.ts)).collect();
        if let (Some(&oldest), Some(&newest)) = (held.first(), held.last()) {
            chan.top.posts.retain(|at, _| *at < oldest || *at > newest || held.contains(at));
        }
        let floor = ts_key(after);
        for r in page.iter().filter(|r| ts_key(&r.ts) > floor || by_owner(r, Some(&person))) {
            self.record(r);
        }
    }

    /// A post deleted leaves the count, and no record of it counts afterward: a post deleted is deleted whatever order its
    /// record and its delete come in (a pass's or a catch-up page's record that was read before the delete included). The
    /// last `MAX_POSTS` deletes are remembered; a post older than the oldest of them is not protected.
    pub fn deleted(&mut self, channel: &str, ts: &Ts) {
        if let Some(chan) = self.channels.get_mut(channel) {
            let at = ts_key(ts);
            // A delete names no thread.
            for place in std::iter::once(&mut chan.top).chain(chan.threads.values_mut()) {
                place.posts.remove(&at);
            }
            chan.gone.insert(at);
            if chan.gone.len() > MAX_POSTS {
                chan.gone.pop_first();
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

    /// The newest post a drawer showed at the channel's top level, or in `thread`: that place's mark moves to `ts`, and never
    /// back. Every post at or before `ts` is one the drawer showed or an older one. A thread not kept has nothing to read.
    pub fn seen(&mut self, channel: &str, thread: Option<&Ts>, ts: &Ts) {
        if let Some(place) = self.place(channel, thread) {
            place.read_to(ts_key(ts));
        }
    }

    /// The channel's top level, or its `thread` while it is kept.
    fn place(&mut self, channel: &str, thread: Option<&Ts>) -> Option<&mut Place> {
        let chan = self.channels.get_mut(channel)?;
        thread.map_or(Some(&mut chan.top), |root| chan.threads.get_mut(&ts_key(root)))
    }

    /// The place whose read marker Slack is asked for next, a channel's top level or its thread, and when (`None`: at once): only
    /// one with counted posts, the first due, and of those due at one instant, as a refusal of their kind makes them, the one
    /// whose last answer is oldest, so a place Slack refuses keeps no other from its turn.
    pub fn next_ask(&self, pace: &AskPace) -> Option<(Option<Instant>, &str, Option<Ts>)> {
        let due = |thread: bool, p: &Place| {
            let own = p.asked.map(|at| at + if marks(&p.code) == ChatMarks::NoMarker { pace.refused } else { pace.every });
            own.max(self.no_scope[usize::from(thread)].map(|at| at + pace.refused))
        };
        let places = self.channels.iter().flat_map(|(name, c)| c.places().map(move |(root, p)| (name.as_str(), root, p)));
        let (at, _, channel, root) = places.filter(|(.., p)| !p.posts.is_empty()).map(|(name, root, p)| (due(root.is_some(), p), p.asked, name, root)).min()?;
        Some((at.max(self.asked.map(|at| at + pace.apart)), channel, root.map(ts_of)))
    }

    /// Slack's answer of the person's read marker of `channel`, or of its `thread`, come at `now`: a marker reads that place up
    /// to it and no other place, and never moves a mark back. `missing_scope` is the login's, so every place's of the kind. The
    /// answer's fixed code, when it is not the place's last one, for the caller to log.
    pub fn answered(&mut self, channel: &str, thread: Option<&Ts>, answer: &Result<Option<Ts>, ApiError>, now: Instant) -> Option<String> {
        let code = match answer {
            Ok(Some(_)) => "slack",
            Ok(None) => "no_marker",
            Err(ApiError::Slack(code)) => code.as_str(),
            Err(e) => e.code(),
        };
        self.asked = Some(now);
        let refused = std::mem::replace(&mut self.no_scope[usize::from(thread.is_some())], (code == NO_SCOPE).then_some(now));
        let place = self.place(channel, thread)?;
        let last = std::mem::replace(&mut place.code, code.into());
        place.asked = Some(now);
        if let Ok(Some(ts)) = answer {
            place.read_to(ts_key(ts));
        }
        (code != if refused.is_some() { NO_SCOPE } else { last.as_str() }).then(|| code.into())
    }

    /// What `c`'s count says of Slack's read markers: the channel's own missing permission or marker first, then the threads'
    /// missing permission.
    fn marks(&self, c: &Chan) -> ChatMarks {
        let [channels, threads] = self.no_scope;
        match marks(&c.top.code) {
            _ if channels.is_some() => ChatMarks::NoScope,
            ChatMarks::NoMarker => ChatMarks::NoMarker,
            _ if threads.is_some() => ChatMarks::NoThreadScope,
            own => own,
        }
    }

    /// Every channel that has a count now, with it, in channel order.
    pub fn counted(&self) -> Vec<(&str, Count)> {
        let mut out: Vec<(&str, Count)> = self.channels.keys().map(|c| (c.as_str(), self.count(c))).filter(|(_, n)| n.posts + n.replies > 0).collect();
        out.sort_by_key(|(c, _)| *c);
        out
    }

    /// A channel's count; nothing for a channel not counted.
    pub fn count(&self, channel: &str) -> Count {
        let Some(c) = self.channels.get(channel) else { return Count::default() };
        let replies: usize = c.threads.values().map(|t| t.posts.len()).sum();
        let reply_mentions: usize = c.threads.values().map(Place::mentions).sum();
        Count {
            posts: c.top.posts.len(),
            mentions: c.top.mentions(),
            replies: replies.min(MAX_POSTS),
            reply_mentions: reply_mentions.min(MAX_POSTS),
            more: replies > MAX_POSTS || c.places().any(|(_, p)| p.dropped > p.mark),
            marks: self.marks(c),
        }
    }

    /// Where a channel's counted posts are; nothing for a channel not counted.
    pub fn unread(&self, channel: &str) -> Unread {
        let Some(c) = self.channels.get(channel) else { return Unread::default() };
        let first = |p: &Place| p.posts.keys().next().map(|at| ts_of(*at));
        // A place holds at most `MAX_POSTS`, which is a u16.
        let thread = |(root, t): (&Key, &Place)| Some(ChatThreadCount { thread: ts_of(*root), first: first(t)?, replies: t.posts.len() as u16, mentions: t.mentions() as u16 });
        Unread { first: first(&c.top), threads: c.threads.iter().filter_map(thread).collect() }
    }
}

/// Slack's code for a permission the login lacks.
const NO_SCOPE: &str = "missing_scope";

/// What a place's last answer, by its fixed code, says of the person's read marker there.
fn marks(code: &str) -> ChatMarks {
    match code {
        "slack" => ChatMarks::Slack,
        "no_marker" | "channel_not_found" | "thread_not_found" => ChatMarks::NoMarker,
        _ => ChatMarks::Unknown,
    }
}

/// The time a thread's key was read from.
fn ts_of((secs, frac): Key) -> Ts {
    Ts::parse(&format!("{secs}.{frac:06}")).expect("a key is a timestamp's seconds and six digits")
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
