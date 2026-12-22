//! The Terminal drawer's eased scroll over a real shell's ring: a row at a time, ended by typing.

use super::*;

const LENGTH: Duration = Duration::from_millis(150);

fn after(t: Instant, ms: u64) -> Instant { t + Duration::from_millis(ms) }
fn back(d: &TerminalDrawer) -> usize { d.screen().expect("shell").scrollback() }

/// A drawer whose shell ran `script` and exited, once `shown` holds of its screen.
fn ran(script: &str, shown: impl Fn(&vt100::Screen) -> bool) -> TerminalDrawer {
    let mut d = TerminalDrawer::new();
    let shell = ResolvedShell { program: "/bin/sh".to_string(), args: vec!["-c".to_string(), script.to_string()] };
    d.spawn(&shell, None, Box::new(|| {})).expect("spawn /bin/sh");
    let give_up = Instant::now() + Duration::from_secs(5);
    loop {
        d.pump();
        if shown(d.screen().expect("shell")) { return d; }
        assert!(Instant::now() < give_up, "the shell's output never reached the screen");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 80 lines printed, so 56 of them are in the ring of a 24-row screen.
fn printed() -> TerminalDrawer { ran("seq 1 80", |s| s.contents().lines().any(|l| l.trim() == "80")) }

/// Frames every 8 ms from `ms` until the scroll rests; how many came after the one that last moved the ring.
fn idle_frames(d: &mut TerminalDrawer, t: Instant, mut ms: u64) -> u32 {
    let mut idle = 0;
    loop {
        let before = back(d);
        let moving = d.spend_scroll(after(t, ms));
        idle = if back(d) != before { 0 } else { idle + 1 };
        if !moving { return idle; }
        ms += 8;
        assert!(ms < 10_000, "a scroll that never rests");
    }
}

#[test]
fn a_page_scrolls_the_ring_a_row_at_a_time_and_typing_returns_at_once() {
    let t = Instant::now();
    let mut d = printed();
    d.scroll(8, t, LENGTH);
    assert_eq!(back(&d), 0, "nothing moves at the event itself");
    // The first row shows at the first frame, and the page comes to rest on its eight rows, with the last of them.
    assert!(d.spend_scroll(after(t, 8)));
    assert!(back(&d) >= 1 && back(&d) < 8, "{}", back(&d));
    assert_eq!(idle_frames(&mut d, t, 16), 0, "the roll ends with the frame that shows its last row");
    assert_eq!(back(&d), 8);
    // The live tail ends a scroll toward it at the frame that meets it, so nothing is owed past the edge.
    let t = after(t, 1000);
    d.scroll(-40, t, LENGTH);
    assert!(!d.spend_scroll(after(t, 8)));
    assert_eq!(back(&d), 0);
    // Typing returns to the live tail at once and ends what is owed, even inside the length.
    let t = after(t, 1000);
    d.scroll(8, t, LENGTH);
    assert!(d.spend_scroll(after(t, 8)));
    assert!(back(&d) > 0);
    d.type_input(b"x");
    assert_eq!(back(&d), 0);
    assert!(!d.spend_scroll(after(t, 16)));
    assert_eq!(back(&d), 0, "a stopped motion owes nothing");
    // A zero length is today's: all of it at the event.
    d.scroll(5, after(t, 1000), Duration::ZERO);
    assert_eq!(back(&d), 5);
    assert!(!d.spend_scroll(after(t, 1008)));
}

#[test]
fn a_reshape_stops_a_roll_and_a_program_on_the_alternate_screen_is_moved_at_once() {
    let t = Instant::now();
    let mut d = printed();
    d.fit(80, 24);
    d.scroll(8, t, LENGTH);
    assert!(d.spend_scroll(after(t, 8)));
    d.fit(80, 22);
    assert!(!d.roll.moving() && !d.spend_scroll(after(t, 16)), "a reshape ends what is owed");
    // A program that owns the screen is never eased: nothing is owed after the ask.
    let mut d = ran("seq 1 80; printf '\\033[?1049h'", |s| s.alternate_screen());
    d.scroll(8, t, LENGTH);
    assert!(!d.roll.moving());
}

#[test]
fn a_silent_shell_tells_nothing_and_an_ended_one_is_told_once_until_a_key_or_a_return() {
    // `cat` waits for input and prints nothing.
    let mut d = spawned("cat");
    assert!((0..5).all(|_| !d.pump()), "a shell that has only just opened was told of");

    assert!(!TerminalDrawer::new().pump(), "no shell");
    let mut d = spawned("true");
    until("the shell's end is told", || d.pump());
    assert!((0..5).all(|_| !d.pump()), "a later frame told it again");
    d.type_input(b"x");
    assert!(d.pump() && !d.pump(), "a key typed into it tells it once more");
    d.hidden();
    assert!(d.pump() && !d.pump(), "a return to the drawer tells it once more");
}

#[test]
fn an_opening_lets_go_of_an_ended_shell_and_keeps_a_live_one() {
    let mut d = spawned("cat");
    assert!(!d.opened() && d.is_spawned(), "a live shell was let go");
    // Ended while the drawer was closed, so no frame ever pumped it.
    let mut d = spawned("true");
    d.fit(90, 12);
    until("the shell's end", || d.term.as_mut().unwrap().is_dead());
    assert!(d.opened() && !d.is_spawned() && d.size.is_none() && !d.pump(), "an ended shell was kept");
}

/// Linux: on macOS a terminal is taken from every program when the shell that leads it ends.
#[cfg(target_os = "linux")]
#[test]
fn nothing_typed_into_an_ended_shell_is_sent_to_a_program_it_left_behind() {
    let file = std::env::temp_dir().join(format!("sot-term-left-behind-{}", std::process::id()));
    // The shell ends and leaves a reader on its terminal.
    let script = format!("trap '' HUP; exec 3<&0; cat <&3 > '{}' & exit", file.display());
    let mut d = TerminalDrawer::new();
    d.spawn(&ResolvedShell { program: "/bin/sh".to_string(), args: vec!["-c".to_string(), script] }, None, Box::new(|| {})).expect("spawn /bin/sh");
    until("the shell's end", || d.pump());
    d.type_input(b"typed\r");
    d.forward_input(b"wheel\r", 1);
    // Sent past the drawer, to show that the reader is there and what came before it.
    d.term.as_mut().unwrap().send_input(b"after\r");
    until("the reader's line", || std::fs::read_to_string(&file).unwrap_or_default().ends_with("after\n"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "after\n");
    d.term.as_mut().unwrap().send_input(b"\x04");
    let _ = std::fs::remove_file(&file);
}

fn spawned(program: &str) -> TerminalDrawer {
    let mut d = TerminalDrawer::new();
    d.spawn(&ResolvedShell { program: program.to_string(), args: vec![] }, None, Box::new(|| {})).expect(program);
    d
}

/// Polls `done`; the wait is a bound on a broken run, not a time that is checked.
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let give_up = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < give_up, "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The drawer leaving its full height keeps the shell's newest lines.
#[test]
fn a_shorter_drawer_keeps_the_newest_lines() {
    let mut d = printed();
    d.fit(80, 24);
    d.fit(80, 10);
    let text = d.screen().expect("shell").contents();
    assert!(text.trim_end().ends_with("79\n80"), "{text:?}");
}
