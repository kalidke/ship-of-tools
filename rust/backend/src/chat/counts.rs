//! The counts of new posts the hub tells its windows: one task makes the one latest state (`ChatCounts`) from every
//! running workspace's counter and the sessions whose project maps to each counted channel, and stores it in the hub's
//! `watch` value. A channel with no session is left out, so the total a window draws is the sum of what some session
//! shows. The sessions are resolved on the blocking pool (each folder is canonicalized, a disk call), never in an owner's
//! loop or a connection's, and again whenever a session is made or removed, which only the workspace bus tells.

use std::sync::{Arc, Weak};

use sot_chat::config::Resolution;
use sot_protocol::ops::{ChatChannel, ChatCount, ChatCounts, ChatMarks, MAX_COUNTED, MAX_COUNT_ROWS};
use tokio::sync::broadcast;

use super::watch::Hub;
use super::{Chat, Listener};
use crate::rows::{WorkspaceChanged, Workspaces};

/// The bus action a row's work state sends many times a minute; it changes no session's project.
const WORK_STATE: &str = "agent_state";

impl<L: Listener> Chat<L> {
    /// Start the task that publishes the counts, from the hub's counters and `rows`, again at each change of a counter and
    /// at each session made or removed (`bus`, the workspace bus). It ends when the chat is gone or the bus is.
    pub(crate) fn start_counts(self: &Arc<Self>, rows: Workspaces, bus: broadcast::Receiver<WorkspaceChanged>) {
        tokio::spawn(publish(Arc::downgrade(self), self.hub.clone(), rows, bus));
    }

    /// The (session, workspace, channel) of every session whose folder maps to a channel now, the inert anchor never.
    fn sessions_mapped(&self, rows: &Workspaces) -> Vec<(String, String, String)> {
        rows.list()
            .iter()
            .filter_map(|ws| match self.resolve(rows, &ws.workspace_id) {
                Ok((Resolution::Mapped { workspace, channel, .. }, _)) => Some((ws.workspace_id.clone(), workspace, channel)),
                _ => None,
            })
            .collect()
    }
}

async fn publish<L: Listener>(weak: Weak<Chat<L>>, hub: Arc<Hub>, rows: Workspaces, mut bus: broadcast::Receiver<WorkspaceChanged>) {
    loop {
        // The chat is held only while the state is made, never across the wait.
        let counted = hub.counted();
        let sessions = {
            let Some(chat) = weak.upgrade() else { return };
            match counted.is_empty() {
                true => Vec::new(),
                false => {
                    let rows = rows.clone();
                    tokio::task::spawn_blocking(move || chat.sessions_mapped(&rows)).await.unwrap_or_default()
                }
            }
        };
        hub.set_counts(counts_of(&counted, &sessions));
        // A change after the state was read left a wake, so it is not lost between the read and this wait.
        loop {
            tokio::select! {
                () = hub.dirty().notified() => break,
                event = bus.recv() => match event {
                    Ok(e) if e.action == WORK_STATE => {}
                    Err(broadcast::error::RecvError::Closed) => return,
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => break,
                },
            }
        }
    }
}

/// The channels a count's catch-up reads: each mapped channel once, but those that deliver mail (a floor is set), whose pass
/// recovers what the socket missed.
pub(super) fn catching<'a>(mappings: impl Iterator<Item = (&'a str, &'a str, Option<&'a sot_protocol::chat::Ts>)>) -> Vec<String> {
    let mut channels: Vec<String> = mappings.filter(|(_, _, floor)| floor.is_none()).map(|(_, channel, _)| channel.to_string()).collect();
    channels.sort();
    channels.dedup();
    channels
}

/// The channels with a count and a session, each with at most `MAX_COUNT_ROWS` sessions, and the first `MAX_COUNTED` of
/// them in workspace and channel order: the event says nothing of the channels past them, and a window's total may be short.
fn counts_of(counted: &[(String, String, sot_chat::count::Count)], sessions: &[(String, String, String)]) -> ChatCounts {
    let channels = counted
        .iter()
        .filter_map(|(workspace, channel, count)| {
            let rows: Vec<String> = sessions.iter().filter(|(_, w, c)| w == workspace && c == channel).map(|(id, _, _)| id.clone()).take(MAX_COUNT_ROWS).collect();
            let channel = ChatChannel::try_from(channel.clone()).ok()?;
            let n = |n: usize| u16::try_from(n).ok();
            (!rows.is_empty()).then_some(ChatCount {
                workspace: workspace.clone(), channel, posts: n(count.posts)?, mentions: n(count.mentions)?,
                replies: n(count.replies)?, reply_mentions: n(count.reply_mentions)?, more: count.more, rows, marks: ChatMarks::Unknown,
            })
        })
        .take(MAX_COUNTED)
        .collect();
    ChatCounts { channels }
}

#[cfg(test)]
#[path = "counts_tests.rs"]
mod tests;
