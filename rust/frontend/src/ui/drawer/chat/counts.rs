//! The hub's counts of new chat posts as the window last heard them: the latest state of each host, replaced whole by the
//! host's next `chat.counts` and dropped with its link. The strip draws the number beside a session's name; the owner reads
//! it to tell whether the hub still shows a count where the drawer has just shown the newest post, and the strip leaves out
//! the count of the channel the drawer is showing at its newest.

use std::collections::HashMap;

use crate::net::dial::HostKey;
use sot_protocol::ops::{ChatCount, ChatCounts, ChatTarget};

#[derive(Default)]
pub(in crate::ui) struct PostCounts {
    hosts: HashMap<HostKey, Vec<ChatCount>>,
    /// The `chat.counts` taken so far, so a reader can tell that a state it has not seen has come.
    told: u64,
}

impl PostCounts {
    /// The latest state of `host`: it replaces what the host's last held.
    pub(in crate::ui) fn told(&mut self, host: &HostKey, counts: ChatCounts) {
        self.hosts.insert(host.clone(), counts.channels);
        self.told += 1;
    }

    /// `host`'s link is down: what it said is no longer the state of anything.
    pub(in crate::ui) fn gone(&mut self, host: &HostKey) {
        self.hosts.remove(host);
    }

    /// The count the hub states for session `row` of `host`: none when it has no channel.
    fn count(&self, host: &HostKey, row: &str) -> Option<&ChatCount> {
        self.hosts.get(host).and_then(|cs| cs.iter().find(|c| c.rows.iter().any(|r| r == row)))
    }

    /// The new posts counted for session `row` of `host`, 0 when it has none or no channel.
    pub(in crate::ui) fn posts(&self, host: &HostKey, row: &str) -> u16 {
        self.count(host, row).map_or(0, |c| c.posts)
    }

    /// The new posts the strip draws for the session it calls `slug` on `host`: the hub names a session by its workspace id,
    /// which `rows` (the host's listing) pairs with the slug; 0 for a slug the listing does not hold. Also 0 for the channel
    /// `at_newest` names, the one whose newest post the Chat drawer shows: the hub counts a post before the drawer's `chat.seen`
    /// of it comes back, and a person looking at a post is not told it is new.
    pub(in crate::ui) fn posts_of_slug(&self, host: &HostKey, rows: Option<&[crate::net::transport::WorkspaceInfo]>, slug: &str, at_newest: Option<(&HostKey, &ChatTarget)>) -> u16 {
        let Some(count) = rows.and_then(|rows| rows.iter().find(|r| r.slug == slug)).and_then(|r| self.count(host, &r.workspace_id)) else { return 0 };
        let read = at_newest.is_some_and(|(h, t)| h == host && t.workspace == count.workspace && t.channel == count.channel);
        if read { 0 } else { count.posts }
    }

    /// How many states have been taken: it changes whenever a `chat.counts` comes.
    pub(in crate::ui) fn changes(&self) -> u64 {
        self.told
    }
}

#[cfg(test)]
#[path = "counts_tests.rs"]
mod tests;
