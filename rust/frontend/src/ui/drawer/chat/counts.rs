//! The hub's counts of new chat posts as the window last heard them: the latest state of each host, replaced whole by the
//! host's next `chat.counts` and dropped with its link. The strip draws the number beside a session's name; the owner reads
//! it to tell whether the hub still shows a count where the drawer has just shown the newest post, and the strip leaves out
//! the count of the channel the drawer is showing at its newest.

use std::collections::HashMap;

use crate::ui::State;

use crate::net::dial::HostKey;
use sot_protocol::chat::Ts;
use sot_protocol::ops::{ChatCount, ChatCounts, ChatMarks, ChatTarget, ChatThreadCount};

/// The hub's count of a session's channel, or the window's total: the new posts, and how many of them mention the person.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ui) struct NewPosts {
    pub posts: u16,
    pub mentions: u16,
}

#[derive(Default)]
pub(in crate::ui) struct PostCounts {
    hosts: HashMap<HostKey, Vec<ChatCount>>,
    /// The `chat.counts` taken so far, so a reader can tell that a state it has not seen has come.
    told: u64,
    /// What each host last said of Slack's read marker of a channel, by host, workspace and channel: a state names a channel
    /// only while it has a count, and the drawer's words outlast it.
    marks: HashMap<(HostKey, String, String), ChatMarks>,
}

impl PostCounts {
    /// The latest state of `host`: it replaces what the host's last held.
    pub(in crate::ui) fn told(&mut self, host: &HostKey, counts: ChatCounts) {
        for c in counts.channels.iter().filter(|c| c.marks != ChatMarks::Unknown) {
            self.marks.insert((host.clone(), c.workspace.clone(), c.channel.as_str().into()), c.marks);
        }
        self.hosts.insert(host.clone(), counts.channels);
        self.told += 1;
    }

    /// `host`'s link is down: what it said is no longer the state of anything.
    pub(in crate::ui) fn gone(&mut self, host: &HostKey) {
        self.hosts.remove(host);
        self.marks.retain(|(h, ..), _| h != host);
    }

    /// Why reading `target`'s channel, or a thread of it, in Slack's own app does not clear its count here, as `host` said it; none
    /// while it does, or while the host has not said. Of the channel it is what the host last said, since showing the channel
    /// takes it out of the state; of its threads, whose replies that clears not, what the state says now, while it counts a reply.
    pub(super) fn why_kept(&self, host: &str, target: &ChatTarget) -> Option<&'static str> {
        let refused = |c: &ChatCount| c.replies > 0 && c.marks == ChatMarks::NoThreadScope;
        match self.marks.get(&(host.into(), target.workspace.clone(), target.channel.as_str().into()))? {
            ChatMarks::NoScope => Some("Reading this channel in Slack does not clear its count of new posts here: your Slack app lacks two permissions, channels:read and groups:read. The manual's page Setting up Slack says how to add them."),
            ChatMarks::NoThreadScope if self.of_channel(host, target).is_some_and(refused) => Some("Reading a thread in Slack does not clear its new replies here: your Slack app lacks two permissions, channels:history and groups:history. The manual's page Setting up Slack says how to add them."),
            ChatMarks::NoMarker => Some("Reading this channel in Slack does not clear its count of new posts here: Slack does not say what you have read in it."),
            _ => None,
        }
    }

    /// The count the hub states for session `row` of `host`: none when it has no channel.
    fn count(&self, host: &HostKey, row: &str) -> Option<&ChatCount> {
        self.hosts.get(host).and_then(|cs| cs.iter().find(|c| c.rows.iter().any(|r| r == row)))
    }

    /// The new top-level posts counted for session `row` of `host`, none when it has none or no channel.
    pub(in crate::ui) fn new_posts(&self, host: &HostKey, row: &str) -> NewPosts {
        self.count(host, row).map_or_else(NewPosts::default, |c| NewPosts { posts: c.posts, mentions: c.mentions })
    }

    /// Whether the hub counts a new reply in a thread of the channel of session `row` of `host`.
    pub(super) fn has_replies(&self, host: &HostKey, row: &str) -> bool {
        self.count(host, row).is_some_and(|c| c.replies > 0)
    }

    /// What `host` states of `target`'s channel: none when it counts nothing there.
    fn of_channel(&self, host: &str, target: &ChatTarget) -> Option<&ChatCount> {
        self.hosts.get(host)?.iter().find(|c| c.workspace == target.workspace && c.channel == target.channel)
    }

    /// The oldest post `host` counts as new in `target`'s channel, or in its `thread`, if it counts one.
    pub(super) fn first_new(&self, host: &str, target: &ChatTarget, thread: Option<&Ts>) -> Option<Ts> {
        let count = self.of_channel(host, target)?;
        match thread {
            None => count.first.clone(),
            Some(root) => count.threads.iter().find(|t| t.thread == *root).map(|t| t.first.clone()),
        }
    }

    /// The threads of `target`'s channel with new replies, as `host` states them.
    pub(super) fn new_replies(&self, host: &str, target: &ChatTarget) -> Vec<ChatThreadCount> {
        self.of_channel(host, target).map_or_else(Vec::new, |c| c.threads.clone())
    }

    /// What a window draws of `count` on `host`: its posts, its replies and the mentions among them, and the replies alone for
    /// the channel `at_newest` names, the one whose newest post the Chat drawer shows (no thread is read there). The hub counts a post before the drawer's `chat.seen` of it comes back, and a person
    /// looking at a post is not told it is new. Every place that draws a count asks through here.
    fn drawn(host: &HostKey, count: &ChatCount, at_newest: Option<(&HostKey, &ChatTarget)>) -> NewPosts {
        let read = at_newest.is_some_and(|(h, t)| h == host && t.workspace == count.workspace && t.channel == count.channel);
        let (posts, mentions) = if read { (0, 0) } else { (count.posts, count.mentions) };
        NewPosts { posts: posts + count.replies, mentions: mentions + count.reply_mentions }
    }

    /// The new posts drawn for session `row` of `host` (`drawn`), none when it has none or no channel.
    pub(in crate::ui) fn new_posts_drawn(&self, host: &HostKey, row: &str, at_newest: Option<(&HostKey, &ChatTarget)>) -> NewPosts {
        self.count(host, row).map_or_else(NewPosts::default, |c| Self::drawn(host, c, at_newest))
    }

    /// The new posts drawn for the session the strip calls `slug` on `host`: the hub names a session by its workspace id,
    /// which `rows` (the host's listing) pairs with the slug; none for a slug the listing does not hold.
    pub(in crate::ui) fn new_posts_of_slug(&self, host: &HostKey, rows: Option<&[crate::net::transport::WorkspaceInfo]>, slug: &str, at_newest: Option<(&HostKey, &ChatTarget)>) -> NewPosts {
        rows.and_then(|rows| rows.iter().find(|r| r.slug == slug)).map_or_else(NewPosts::default, |r| self.new_posts_drawn(host, &r.workspace_id, at_newest))
    }

    /// The new posts, and the mentions among them, drawn over every host's channels (`drawn`), each channel of each workspace
    /// once however many sessions show it and however many hosts tell it: two hubs that count the same Slack channel are
    /// counting the same posts, so the larger of their counts is the channel's (the posts and the mentions each). A state
    /// holds at most 64 channels of at most 100 posts and 100 replies (decoding refuses more), so a handful of hosts never reach `u16::MAX`.
    pub(in crate::ui) fn total(&self, at_newest: Option<(&HostKey, &ChatTarget)>) -> NewPosts {
        let mut channels: HashMap<(&str, &str), NewPosts> = HashMap::new();
        for (h, cs) in &self.hosts {
            for c in cs {
                let drawn = Self::drawn(h, c, at_newest);
                let held = channels.entry((c.workspace.as_str(), c.channel.as_str())).or_default();
                *held = NewPosts { posts: held.posts.max(drawn.posts), mentions: held.mentions.max(drawn.mentions) };
            }
        }
        channels.into_values().fold(NewPosts::default(), |t, c| NewPosts { posts: t.posts.saturating_add(c.posts), mentions: t.mentions.saturating_add(c.mentions) })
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
    /// The count drawn for each session of the strip, in the strip's order: the hub's count for the session's channel, none for none
    /// and for the channel the Chat drawer reads at its newest post (`PostCounts::drawn`).
    pub(in crate::ui) fn strip_posts(&self) -> Vec<NewPosts> {
        let at_newest = self.chat.at_newest();
        self.row_presentation.keys().iter().map(|(h, s)| self.post_counts.new_posts_of_slug(h, self.row_directory.rows(h), s, at_newest)).collect()
    }
}

#[cfg(test)]
#[path = "counts_tests.rs"]
mod tests;
