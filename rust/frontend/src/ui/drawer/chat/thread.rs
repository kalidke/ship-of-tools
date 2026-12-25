//! The one open thread: its own copy of the parent, the channel's view parked, and the replies read whole by the thread's
//! cursor, one read at a time; the replies made after are read when the hub counts one. What it returns is sent through the drawer's reads-in-flight set.

use std::time::Instant;

use sot_protocol::chat::{ChatRecord, Ts};
use sot_protocol::ops::{ChatCode, ChatHistoryReq, ChatHistoryRes, ChatSeenReq, ChatTarget, MAX_PAGE};

use super::counts::PostCounts;
use super::owner::{tells, ts_order, Out, LIMITED_PACE, PACE};
use super::row_channel::Stand;
use super::view::ChatView;
use crate::net::dial::HostKey;
use crate::net::transport::{ChatReply, OutgoingReq};

/// The parent and replies a thread holds: the channel keeps the rest of the drawer's 256 records, its newest 100 at least.
const HELD: usize = 156;

pub(super) struct Thread {
    host: HostKey,
    target: ChatTarget,
    parent: ChatRecord,
    /// The parent was deleted when the thread opened.
    deleted: bool,
    /// The channel's view, with its position and mark, until the thread closes.
    pub parked: ChatView,
    replies: Vec<ChatRecord>,
    /// The one read in flight.
    pub reading: Option<ChatHistoryReq>,
    /// The read the hub refused, when and with what: asked again after a pace.
    refused: Option<(Instant, ChatCode, ChatHistoryReq)>,
    /// The hub's daemon answered the read as unknown.
    unsupported: bool,
    /// Replies past `HELD` were left out.
    cut: bool,
    /// The newest reply the hub was last told was seen, and the count of the hub's states then (`owner::tells`).
    told: Option<(Ts, u64)>,
    /// The oldest reply the hub counted as new when the thread was last come to, if it counted one: where the `New` line stays
    /// until the thread closes (`new_from`). `None` until it is asked, and again after `look_away` with no line.
    new_from: Option<Option<Ts>>,
    /// The hub's states when the thread was last read, and when: a later one that counts a reply asks for the new ones.
    heard: Option<(u64, Instant)>,
}

impl Thread {
    pub fn new(host: HostKey, target: ChatTarget, parent: ChatRecord, deleted: bool, parked: ChatView) -> Self {
        Thread { host, target, parent, deleted, parked, replies: Vec::new(), reading: None, refused: None, unsupported: false, cut: false, told: None, new_from: None, heard: None }
    }

    pub fn host(&self) -> &HostKey {
        &self.host
    }

    /// Whether this is the Slack thread `parent` of `target`'s channel on `host`, whatever row asked.
    pub fn is(&self, host: &HostKey, target: &ChatTarget, parent: &Ts) -> bool {
        self.host == *host && self.target.workspace == target.workspace && self.target.channel == target.channel && self.parent.ts == *parent
    }

    pub fn parent_ts(&self) -> &Ts {
        &self.parent.ts
    }

    /// The walk from its first page, with nothing held.
    pub fn start(&mut self) -> Vec<Out> {
        (self.replies, self.cut, self.refused, self.unsupported) = (Vec::new(), false, None, false);
        self.look_away();
        self.ask(None, None)
    }

    fn ask(&mut self, after: Option<Ts>, cursor: Option<String>) -> Vec<Out> {
        let thread = Some(self.parent.ts.clone());
        let req = ChatHistoryReq { target: self.target.clone(), thread, after, upper: None, limit: MAX_PAGE, cursor };
        self.reading = Some(req.clone());
        vec![(self.host.clone(), OutgoingReq::ChatHistory { req })]
    }

    /// A reply, taken only while it equals the read in flight (replies are matched by value). Only this parent's replies
    /// join, the first `HELD - 1` by time.
    pub fn on_reply(&mut self, host: &HostKey, req: &ChatHistoryReq, reply: ChatReply<ChatHistoryRes>, now: Instant) -> Vec<Out> {
        if *host != self.host || self.reading.take_if(|r| r == req).is_none() {
            return Vec::new();
        }
        let res = match reply {
            ChatReply::Done(res) => res,
            ChatReply::Refused(code) => return self.refuse(Some((now, code, req.clone()))),
            ChatReply::Unsupported => return self.refuse(None),
        };
        let (channel, parent) = (self.target.channel.as_str(), &self.parent.ts);
        self.replies.extend(res.records.iter().filter(|r| r.channel == channel && r.thread_ts == *parent && r.ts != *parent).cloned());
        self.replies.sort_by(|a, b| ts_order(&a.ts).cmp(&ts_order(&b.ts)));
        self.replies.dedup_by(|a, b| a.ts == b.ts);
        let over = self.replies.len() >= HELD;
        self.replies.truncate(HELD - 1);
        self.cut |= over || self.replies.len() == HELD - 1 && res.next.is_some();
        match res.next {
            Some(c) if !self.cut => self.ask(req.after.clone(), Some(c)),
            _ => Vec::new(),
        }
    }

    /// The thread is on the screen, read whole, `at_newest` when nothing below is hidden. A state of the hub's counts that has a
    /// reply in this channel, come since the last read, may be of this thread: the replies after the newest held are read, at
    /// most once in `PACE`. Else, at the newest, the hub is told the newest reply was seen (`tells`), so its count clears.
    pub fn shown(&mut self, counts: &PostCounts, at_newest: bool, now: Instant) -> Vec<Out> {
        if !self.whole() {
            return Vec::new();
        }
        let (changes, counted) = (counts.changes(), counts.has_replies(&self.host, &self.target.row));
        let newest = self.replies.last().map(|r| r.ts.clone());
        let (heard, at) = *self.heard.get_or_insert((changes, now));
        if counted && !self.cut && changes != heard && now.duration_since(at) >= PACE {
            self.heard = Some((changes, now));
            return self.ask(newest, None);
        }
        match newest.filter(|n| at_newest && tells(&mut self.told, n, changes, counted)) {
            Some(ts) => vec![(self.host.clone(), OutgoingReq::ChatSeen { req: ChatSeenReq { target: self.target.clone(), thread: Some(self.parent.ts.clone()), ts } })],
            None => Vec::new(),
        }
    }

    /// The newest reply is not before the person: that nothing was new is forgotten, so a reply that comes meanwhile gets the
    /// `New` line (`ChatOwner::shown`'s rule, in the thread).
    pub fn look_away(&mut self) {
        self.new_from.take_if(|from| from.is_none());
    }

    /// The reply the thread's `New` line is above, if any (`ChatOwner::new_from`'s rule, in the thread).
    pub fn new_from(&mut self, counts: &PostCounts) -> Option<Ts> {
        if self.new_from.is_none() && self.whole() {
            self.new_from = Some(counts.first_new(&self.host, &self.target, Some(&self.parent.ts)));
        }
        self.new_from.clone().flatten()
    }

    /// No read of the thread is in flight, owed or impossible.
    fn whole(&self) -> bool {
        self.reading.is_none() && self.refused.is_none() && !self.unsupported
    }

    /// The hub refused the read (`Some`), or its daemon does not know it (`None`): nothing more is asked until the pace.
    fn refuse(&mut self, refused: Option<(Instant, ChatCode, ChatHistoryReq)>) -> Vec<Out> {
        (self.unsupported, self.refused) = (refused.is_none(), refused);
        Vec::new()
    }

    /// A refused read is asked again after the pace, or after the longer one for `limited`.
    pub fn tick(&mut self, now: Instant) -> Vec<Out> {
        let due = |(at, code, _): &(Instant, ChatCode, _)| now.duration_since(*at) >= if *code == ChatCode::Limited { LIMITED_PACE } else { PACE };
        let Some((_, _, req)) = self.refused.take_if(|r| due(r)) else { return Vec::new() };
        self.reading = Some(req.clone());
        vec![(self.host.clone(), OutgoingReq::ChatHistory { req })]
    }

    /// What the title says of the thread beyond its name.
    pub fn words(&self) -> String {
        match (&self.refused, self.unsupported, self.cut) {
            (Some((_, code, _)), ..) => format!("the thread is not read: {}", code.text()),
            (None, true, _) => Stand::NoChat.words(""),
            (None, false, true) => "the rest of this thread is not shown".into(),
            (None, false, false) => String::new(),
        }
    }

    /// The parent (deleted or not as it opened), then the replies by time.
    pub fn records(&self) -> Vec<(&ChatRecord, bool)> {
        std::iter::once((&self.parent, self.deleted)).chain(self.replies.iter().map(|r| (r, false))).collect()
    }

    pub fn len(&self) -> usize {
        1 + self.replies.len()
    }
}
