//! The hub's counts of new chat posts as the window last heard them: the latest state of each host, replaced whole by the
//! host's next `chat.counts` and dropped with its link. The strip draws the number beside a session's name; the owner reads
//! it to tell whether the hub still shows a count where the drawer has just shown the newest post, and the strip leaves out
//! the count of the channel the drawer is showing at its newest.

use std::collections::HashMap;

use crate::ui::State;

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

    /// What a window draws of `count` on `host`: its posts, and none for the channel `at_newest` names, the one whose newest post
    /// the Chat drawer shows. The hub counts a post before the drawer's `chat.seen` of it comes back, and a person looking at a
    /// post is not told it is new. Every place that draws a count asks through here.
    fn drawn(host: &HostKey, count: &ChatCount, at_newest: Option<(&HostKey, &ChatTarget)>) -> u16 {
        let read = at_newest.is_some_and(|(h, t)| h == host && t.workspace == count.workspace && t.channel == count.channel);
        if read { 0 } else { count.posts }
    }

    /// The new posts drawn for session `row` of `host` (`drawn`), 0 when it has none or no channel.
    pub(in crate::ui) fn posts_drawn(&self, host: &HostKey, row: &str, at_newest: Option<(&HostKey, &ChatTarget)>) -> u16 {
        self.count(host, row).map_or(0, |c| Self::drawn(host, c, at_newest))
    }

    /// The new posts drawn for the session the strip calls `slug` on `host`: the hub names a session by its workspace id,
    /// which `rows` (the host's listing) pairs with the slug; 0 for a slug the listing does not hold.
    pub(in crate::ui) fn posts_of_slug(&self, host: &HostKey, rows: Option<&[crate::net::transport::WorkspaceInfo]>, slug: &str, at_newest: Option<(&HostKey, &ChatTarget)>) -> u16 {
        rows.and_then(|rows| rows.iter().find(|r| r.slug == slug)).map_or(0, |r| self.posts_drawn(host, &r.workspace_id, at_newest))
    }

    /// The new posts drawn over every host's channels (`drawn`), each channel once however many sessions show it. A state holds at
    /// most 64 channels of at most 100 posts (decoding refuses more), so a handful of hosts never reach `u16::MAX`.
    pub(in crate::ui) fn total(&self, at_newest: Option<(&HostKey, &ChatTarget)>) -> u16 {
        self.hosts.iter().flat_map(|(h, cs)| cs.iter().map(move |c| Self::drawn(h, c, at_newest))).fold(0, u16::saturating_add)
    }

    /// How many states have been taken: it changes whenever a `chat.counts` comes.
    pub(in crate::ui) fn changes(&self) -> u64 {
        self.told
    }
}

/// The session the next-posts key goes to, as an index into the strip's order: the first after the shown one, in that
/// order, whose count is above 0, wrapping round to the shown one last (the shown session's own count is the last
/// candidate, so a lone count on the shown session names it). With no session shown the search starts at the strip's
/// first. `None` when no session has a count.
pub(in crate::ui) fn next_with_posts(posts: &[u16], shown: Option<usize>) -> Option<usize> {
    let start = shown.map_or(0, |at| at + 1);
    (0..posts.len()).map(|step| (start + step) % posts.len()).find(|&at| posts[at] > 0)
}

impl State {
    /// The count drawn for each session of the strip, in the strip's order: the hub's count for the session's channel, 0 for none
    /// and for the channel the Chat drawer reads at its newest post (`PostCounts::drawn`).
    pub(in crate::ui) fn strip_posts(&self) -> Vec<u16> {
        let at_newest = self.chat.at_newest();
        self.row_presentation.keys().iter().map(|(h, s)| self.post_counts.posts_of_slug(h, self.row_directory.rows(h), s, at_newest)).collect()
    }
}

#[cfg(test)]
#[path = "counts_tests.rs"]
mod tests;
