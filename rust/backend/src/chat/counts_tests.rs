use super::*;

fn count(posts: usize) -> sot_chat::count::Count {
    sot_chat::count::Count { posts, mentions: 0, more: false }
}

/// The event is bounded on the wire, and a window refuses one past a bound whole: past 16 sessions of a channel the rest are
/// left out, and past 64 channels the first 64 in workspace and channel order are told.
#[test]
fn the_counts_keep_to_the_wires_bounds() {
    let counted: Vec<_> = (0..MAX_COUNTED + 6).map(|n| ("T0AAAA".to_string(), format!("C{n:04}"), count(1))).collect();
    let sessions: Vec<_> = (0..MAX_COUNT_ROWS + 4).map(|n| (format!("ws-{n}"), "T0AAAA".to_string(), "C0000".to_string())).chain([("ws-x".to_string(), "T0AAAA".to_string(), "C0001".to_string())]).collect();
    let told = counts_of(&counted, &sessions);
    assert_eq!(told.channels.len(), 2, "a channel with no session is left out");
    assert_eq!(told.channels[0].rows.len(), MAX_COUNT_ROWS);
    let sessions: Vec<_> = counted.iter().map(|(w, c, _)| (format!("ws-{c}"), w.clone(), c.clone())).collect();
    let told = counts_of(&counted, &sessions);
    assert_eq!(told.channels.len(), MAX_COUNTED);
    assert_eq!(told.channels.last().unwrap().channel.as_str(), format!("C{:04}", MAX_COUNTED - 1));
}

/// A state is put into the hub's channel only when it differs from the last: a reading connection is told once for a change,
/// never for the same state again.
#[test]
fn a_state_is_told_only_when_it_differs() {
    let hub = Hub::new();
    let mut watcher = hub.connect();
    watcher.read_counts();
    let one = counts_of(&[("T0AAAA".into(), "C0AAAA".into(), count(1))], &[("ws-a".into(), "T0AAAA".into(), "C0AAAA".into())]);
    hub.set_counts(one.clone());
    let rx = watcher.counts.as_mut().unwrap();
    assert!(rx.has_changed().unwrap(), "a new state was not told");
    rx.borrow_and_update();
    hub.set_counts(one);
    assert!(!rx.has_changed().unwrap(), "the same state was told again");
}

/// A channel that delivers mail is not read by the catch-up, since its pass recovers what the socket missed; every other
/// mapped channel is, once however many projects map it.
#[test]
fn a_delivering_channel_is_not_read() {
    let floor = sot_protocol::chat::Ts::parse("1700000000.000100").unwrap();
    let maps = [("/a", "C0BBBB", None), ("/b", "C0AAAA", None), ("/c", "C0DELI", Some(&floor)), ("/d", "C0AAAA", None)];
    assert_eq!(catching(maps.into_iter()), ["C0AAAA", "C0BBBB"]);
    assert_eq!(catching([("/c", "C0DELI", Some(&floor))].into_iter()), Vec::<String>::new());
}
