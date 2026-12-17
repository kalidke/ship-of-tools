//! The counts of new posts through the daemon's own composition, against the exported fake Slack with a live socket: the
//! hub counts what other members post in a paired channel, names the sessions that show it, and tells each window.

use super::chat_ops_tests::{rig, Rig};
use super::chat_watch_tests::{after_hello, live, message, until, Levers};
use crate::chat::tests::row;
use crate::rows::WorkspaceChanged;
use sot_chat::count::Count;
use sot_chat::fake_slack::FakeSlack;
use sot_protocol::ops::{ChatChannel, ChatTarget};
use std::sync::Arc;

/// The rig once its service's socket has said hello and the counts' task runs on the services' workspace bus.
async fn counting(fake: &FakeSlack) -> Rig {
    let rig = rig(fake).await;
    let target = ChatTarget { row: rig.alpha.clone(), workspace: "T0AAAA".into(), channel: ChatChannel::try_from("C0AAAA".to_string()).unwrap() };
    after_hello(&rig.services.chat, &rig.rows, &target).await;
    drop(rig.services.chat.start_counts(rig.rows.clone(), rig.services.ws_events_tx.subscribe()));
    rig
}

/// A member's post in `channel`: sent as Slack's socket sends it, under its own envelope.
fn post(lv: &Levers, channel: &str, n: u32) {
    lv.feed.send(message(channel, n)).unwrap();
}

fn posts(rig: &Rig, channel: &str) -> usize {
    rig.services.chat.hub().count_of("T0AAAA", channel).map_or(0, |c| c.posts)
}

/// The sessions the published counts name for `channel`.
fn named(rig: &Rig, channel: &str) -> Option<Vec<String>> {
    rig.services.chat.hub().counts().channels.iter().find(|c| c.channel.as_str() == channel).map(|c| c.rows.clone())
}

fn made(rig: &Rig) {
    let _ = rig.services.ws_events_tx.send(WorkspaceChanged { action: "create".into(), slug: "x".into(), workspace_id: "x".into() });
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_post_in_a_paired_channel_that_neither_delivers_nor_is_watched_is_counted() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    assert!(rig.services.chat.hub().slots().is_empty(), "something watches the channel");
    post(&lv, "C0AAAA", 1);
    post(&lv, "C0AAAA", 2);
    post(&lv, "C0BBBB", 3);
    until("the posts are counted", || posts(&rig, "C0AAAA") == 2 && posts(&rig, "C0BBBB") == 1).await;
    assert_eq!(rig.services.chat.hub().count_of("T0AAAA", "C0AAAA"), Some(Count { posts: 2, more: false }));
    // A channel the plan does not map is nobody's, and no post of it is kept.
    post(&lv, "C0ZZZZ", 4);
    post(&lv, "C0AAAA", 5);
    until("the later post is counted", || posts(&rig, "C0AAAA") == 3).await;
    assert_eq!(rig.services.chat.hub().count_of("T0AAAA", "C0ZZZZ"), Some(Count::default()));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_counts_name_every_session_of_the_folder_and_no_channel_without_one() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    let second = rig.rows.insert(row("alpha2", &rig.folders[0])).workspace_id.clone();
    post(&lv, "C0AAAA", 1);
    post(&lv, "C0BBBB", 2);
    until("both channels are named", || named(&rig, "C0AAAA").is_some() && named(&rig, "C0BBBB").is_some()).await;
    let mut both = named(&rig, "C0AAAA").unwrap();
    both.sort();
    let mut want = vec![rig.alpha.clone(), second.clone()];
    want.sort();
    assert_eq!(both, want, "every session of the folder");
    assert_eq!(named(&rig, "C0BBBB"), Some(vec![rig.beta.clone()]));
    // The inert anchor is no session, and a channel left with none is left out.
    rig.rows.set_default(&rig.alpha);
    rig.rows.remove_by_id(&rig.beta).unwrap();
    made(&rig);
    until("the anchor and the removed session are gone", || named(&rig, "C0BBBB").is_none() && named(&rig, "C0AAAA") == Some(vec![second.clone()])).await;
    assert_eq!(posts(&rig, "C0BBBB"), 1, "the count is the hub's, not the sessions'");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_made_in_a_counted_folder_is_named_at_once() {
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    // The only session of the folder goes, and then a count arrives: no session shows it.
    rig.rows.remove_by_id(&rig.alpha).unwrap();
    post(&lv, "C0AAAA", 1);
    until("the post is counted", || posts(&rig, "C0AAAA") == 1).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(named(&rig, "C0AAAA"), None, "a channel with no session was published");
    // A session made, and the bus says so: the count is named to it, with nothing else changed.
    let made_id = rig.rows.insert(row("alpha-new", &rig.folders[0])).workspace_id.clone();
    made(&rig);
    until("the new session is named", || named(&rig, "C0AAAA") == Some(vec![made_id.clone()])).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_service_takes_its_counts_with_it() {
    use crate::lifecycle::retire::Participant;
    let (fake, lv) = live().await;
    let rig = counting(&fake).await;
    post(&lv, "C0AAAA", 1);
    until("the count is published", || named(&rig, "C0AAAA").is_some()).await;
    let chat: Arc<_> = rig.services.chat.clone();
    chat.request_stop();
    assert!(chat.wait_retired(std::time::Duration::from_secs(60)));
    until("the counts are gone", || rig.services.chat.hub().counts().channels.is_empty()).await;
    assert_eq!(rig.services.chat.hub().count_of("T0AAAA", "C0AAAA"), None, "the counter outlived its service");
}
