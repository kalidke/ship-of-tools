use super::*;

fn at(ms: u64, base: Instant) -> Instant {
    base + Duration::from_millis(ms)
}

fn host(name: &str) -> HostKey {
    name.to_string()
}

/// U1. A host is told once the view has been still for `SETTLE` and what it would be told changed: not before, once
/// (the same view again tells nothing), never twice within `SETTLE` however often the view changes, and again after
/// its connection ended and came back. `next_due` is the instant it becomes due, and nothing once every host is told.
#[test]
fn a_host_is_told_once_after_the_view_settles_and_again_after_a_reconnect() {
    let t0 = Instant::now();
    let a = host("a");
    let mut r = ShownReport::default();
    r.observe(Some(&a), 1, t0);
    assert!(r.due(at(1000, t0)).is_empty(), "a host that is down is told nothing");
    r.connection(&a, true);
    assert_eq!(
        r.next_due(),
        Some(at(500, t0)),
        "due once the view has been still for SETTLE"
    );
    assert!(r.due(at(499, t0)).is_empty(), "not before it has been still");
    assert_eq!(r.due(at(500, t0)), [(a.clone(), true)]);
    r.sent(&a);
    assert!(r.due(at(5000, t0)).is_empty(), "told once");
    assert_eq!(r.next_due(), None, "nothing is owed");

    // The same view observed again is no change; a changed one restarts the wait, so a view that keeps changing is
    // told once it stops, at most once per SETTLE.
    r.observe(Some(&a), 1, at(6000, t0));
    assert_eq!(r.next_due(), None);
    r.observe(Some(&a), 2, at(6000, t0));
    r.observe(Some(&a), 3, at(6300, t0));
    r.observe(Some(&a), 4, at(6600, t0));
    assert!(r.due(at(7000, t0)).is_empty(), "still changing at 6600");
    assert_eq!(r.next_due(), Some(at(7100, t0)));
    assert_eq!(r.due(at(7100, t0)), [(a.clone(), true)]);
    r.sent(&a);

    // A connection that ended forgets what the host holds: it is told again, at once, the view being still.
    r.connection(&a, false);
    assert!(r.due(at(9000, t0)).is_empty());
    r.connection(&a, true);
    assert_eq!(r.next_due(), Some(at(7100, t0)));
    assert_eq!(r.due(at(9000, t0)), [(a.clone(), true)]);
}

/// U2. The selected host is told the row; every other connected host is told no row, once, and a switch to another
/// computer tells the one left that it shows no row and the one arrived at the row. A change of the view alone tells a
/// host that was told no row nothing.
#[test]
fn only_the_selected_computer_is_told_a_row() {
    let t0 = Instant::now();
    let (a, b) = (host("a"), host("b"));
    let mut r = ShownReport::default();
    r.connection(&a, true);
    r.connection(&b, true);
    r.observe(Some(&a), 7, t0);
    let mut due = r.due(at(500, t0));
    due.sort();
    assert_eq!(
        due,
        [(a.clone(), true), (b.clone(), false)],
        "the selected host is told the row, the other no row"
    );
    r.sent(&a);
    r.sent(&b);

    // The view changes on the selected computer: the other computer's report ("no row") is unchanged.
    r.observe(Some(&a), 8, at(1000, t0));
    assert_eq!(r.due(at(1500, t0)), [(a.clone(), true)]);
    r.sent(&a);

    // The person switches to the other computer's session: the one left is told no row, the one arrived at its row.
    r.observe(Some(&b), 9, at(2000, t0));
    let mut due = r.due(at(2500, t0));
    due.sort();
    assert_eq!(due, [(a.clone(), false), (b.clone(), true)]);
    r.sent(&a);
    r.sent(&b);
    assert_eq!(r.next_due(), None);

    // A view with no session of any computer selected tells no row to each host that was told a row, and no other.
    r.observe(None, 0, at(3000, t0));
    assert_eq!(r.due(at(3500, t0)), [(b, false)]);
}
