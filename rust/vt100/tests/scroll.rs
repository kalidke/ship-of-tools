use std::ops::RangeInclusive;

mod helpers;

#[test]
fn scroll_regions() {
    helpers::fixture("decstbm");
}

#[test]
fn origin_mode() {
    helpers::fixture("origin_mode");
}

#[test]
fn scrollback() {
    let mut parser = vt100_ctt::Parser::new(24, 80, 10);

    parser.process(b"1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n8\r\n9\r\n10\r\n11\r\n12\r\n13\r\n14\r\n15\r\n16\r\n17\r\n18\r\n19\r\n20\r\n21\r\n22\r\n23\r\n24");
    assert_eq!(
        parser.screen().contents(),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24"
    );

    parser.process(b"\r\n25\r\n26\r\n27\r\n28\r\n29\r\n30");
    assert_eq!(
        parser.screen().contents(),
        "7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30"
    );

    parser.screen_mut().set_scrollback(0);
    assert_eq!(parser.screen().scrollback(), 0);
    assert_eq!(
        parser.screen().contents(),
        "7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30"
    );

    parser.screen_mut().set_scrollback(1);
    assert_eq!(parser.screen().scrollback(), 1);
    assert_eq!(
        parser.screen().contents(),
        "6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29"
    );

    parser.screen_mut().set_scrollback(3);
    assert_eq!(parser.screen().scrollback(), 3);
    assert_eq!(
        parser.screen().contents(),
        "4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27"
    );

    parser.screen_mut().set_scrollback(6);
    assert_eq!(parser.screen().scrollback(), 6);
    assert_eq!(
        parser.screen().contents(),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24"
    );

    parser.screen_mut().set_scrollback(7);
    assert_eq!(parser.screen().scrollback(), 6);
    assert_eq!(
        parser.screen().contents(),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24"
    );

    parser.screen_mut().set_scrollback(0);
    assert_eq!(parser.screen().scrollback(), 0);
    assert_eq!(
        parser.screen().contents(),
        "7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30"
    );

    parser.screen_mut().set_scrollback(7);
    assert_eq!(parser.screen().scrollback(), 6);
    assert_eq!(
        parser.screen().contents(),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24"
    );

    parser.process(b"\r\n31");
    assert_eq!(parser.screen().scrollback(), 7);
    assert_eq!(
        parser.screen().contents(),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24"
    );

    parser.process(b"\r\n32");
    assert_eq!(parser.screen().scrollback(), 8);
    assert_eq!(
        parser.screen().contents(),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24"
    );

    parser.process(b"\r\n33");
    assert_eq!(parser.screen().scrollback(), 9);
    assert_eq!(
        parser.screen().contents(),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24"
    );

    parser.process(b"\r\n34");
    assert_eq!(parser.screen().scrollback(), 10);
    assert_eq!(
        parser.screen().contents(),
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24"
    );

    parser.process(b"\r\n35");
    assert_eq!(parser.screen().scrollback(), 10);
    assert_eq!(
        parser.screen().contents(),
        "2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25"
    );

    parser.process(b"\r\n36");
    assert_eq!(parser.screen().scrollback(), 10);
    assert_eq!(
        parser.screen().contents(),
        "3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26"
    );

    parser.screen_mut().set_scrollback(12);
    assert_eq!(parser.screen().scrollback(), 10);
    assert_eq!(
        parser.screen().contents(),
        "3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26"
    );

    parser.screen_mut().set_scrollback(0);
    assert_eq!(parser.screen().scrollback(), 0);
    assert_eq!(
        parser.screen().contents(),
        "13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30\n31\n32\n33\n34\n35\n36"
    );

    parser.process(b"\r\n37\r\n38");
    assert_eq!(parser.screen().scrollback(), 0);
    assert_eq!(
        parser.screen().contents(),
        "15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30\n31\n32\n33\n34\n35\n36\n37\n38"
    );

    parser.screen_mut().set_scrollback(5);
    assert_eq!(parser.screen().scrollback(), 5);
    assert_eq!(
        parser.screen().contents(),
        "10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30\n31\n32\n33"
    );

    parser.process(b"\r\n39\r\n40");
    assert_eq!(parser.screen().scrollback(), 7);
    assert_eq!(
        parser.screen().contents(),
        "10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30\n31\n32\n33"
    );
}

// xterm's scrollback rule: a line entering scrollback depends on the
// scroll REGION'S TOP, not its bottom. A pinned-footer TUI (DECSTBM
// leaving the top margin at row 1, the bottom short of the last row --
// exactly what Codex's inline renderer emits) must still fill
// scrollback for everything scrolling above the footer.
#[test]
fn scrollback_with_pinned_footer_region() {
    let mut parser = vt100_ctt::Parser::new(5, 10, 10);

    // Rows 1-4 (0-indexed 0..=3) scroll normally; row 5 (index 4) is a
    // pinned footer outside the region.
    parser.process(b"\x1b[1;4r");
    parser.process(b"1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n8\r\n");

    parser.screen_mut().set_scrollback(10);
    assert_eq!(parser.screen().scrollback(), 5);
}

#[test]
fn edge_of_screen() {
    let mut parser = vt100_ctt::Parser::default();

    parser.process(b"\x1b[31m\x1b[24;75Hfooba\x08r\x08\x1b[1@a");
    assert_eq!(parser.screen().cursor_position(), (23, 79));
    assert_eq!(
        parser.screen().contents(),
        "\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n                                                                          foobar"
    );
    // Upstream also pinned this screen's escape-sequence rendering, both
    // absolute and as a diff. The fork moves state by checkpoint, so the
    // round trip is what has to hold at the bottom-right corner.
    helpers::assert_roundtrips(&mut parser);
}

#[test]
fn scrollback_larger_than_rows() {
    let mut parser = vt100_ctt::Parser::new(3, 20, 10);

    parser.process(gen_nums(1..=10, "\r\n").as_bytes());

    // 1. Extra rows returned
    parser.screen_mut().set_scrollback(4);
    assert_eq!(parser.screen().contents(), gen_nums(4..=6, "\n"));

    // 2. Subtraction overflow
    parser.screen_mut().set_scrollback(10);
    assert_eq!(parser.screen().contents(), gen_nums(1..=3, "\n"));
}

/// A view held back in scrollback must not drift as new output arrives:
/// the rows being read stay put, and the offset grows to keep them there.
/// This is the guarantee the frontend's LLM and Terminal panes rest on —
/// they hold no copy of the offset, they read this one.
#[test]
fn scrollback_view_stays_put_under_new_output() {
    let mut parser = vt100_ctt::Parser::new(4, 20, 100);
    parser.process(b"1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n8");
    parser.screen_mut().set_scrollback(3);
    let held = parser.screen().contents();
    assert_eq!(held, "2\n3\n4\n5");

    parser.process(b"\r\n9\r\n10\r\n11");
    assert_eq!(parser.screen().contents(), held);
    assert_eq!(parser.screen().scrollback(), 6);
}

fn gen_nums(range: RangeInclusive<u8>, join: &str) -> String {
    range
        .map(|num| num.to_string())
        .collect::<Vec<String>>()
        .join(join)
}

/// Lines 1 to 60 and a prompt with no line end, on a screen they fill.
fn full_screen(rows: u16, cols: u16) -> vt100_ctt::Parser {
    let mut parser = vt100_ctt::Parser::new(rows, cols, 200);
    for i in 1..=60 {
        parser.process(format!("line {i}\r\n").as_bytes());
    }
    parser.process(b"$ ");
    parser
}

/// The scrollback's rows, oldest first, then the screen's.
fn whole(parser: &mut vt100_ctt::Parser) -> (Vec<String>, Vec<String>) {
    let screen = parser.screen_mut();
    let before = screen.scrollback();
    let (_, cols) = screen.size();
    let top = |s: &vt100_ctt::Screen| s.rows(0, cols).next().unwrap();
    screen.set_scrollback(usize::MAX);
    let ring = (1..=screen.scrollback()).rev().map(|back| {
        screen.set_scrollback(back);
        top(screen)
    }).collect();
    screen.set_scrollback(0);
    let rows = screen.rows(0, cols).collect();
    screen.set_scrollback(before);
    (ring, rows)
}

/// Lines `from` to 60 and the prompt, with `blank` empty rows below.
fn lines(from: u16, blank: usize) -> Vec<String> {
    let mut rows: Vec<String> = (from..=60).map(|i| format!("line {i}")).collect();
    rows.push("$ ".into());
    rows.extend(std::iter::repeat_n(String::new(), blank));
    rows
}

/// A full screen that gets fewer rows keeps its newest lines and the cursor's; the oldest go to the scrollback. More
/// rows again are blank ones below, and the next loss of rows takes those first, so a change back and forth costs nothing.
#[test]
fn fewer_rows_keep_the_newest_lines_and_the_oldest_go_to_the_scrollback() {
    let mut parser = full_screen(35, 45);
    assert_eq!(whole(&mut parser).1, lines(27, 0));

    parser.screen_mut().set_size(33, 42);
    let (ring, rows) = whole(&mut parser);
    assert_eq!(rows, lines(29, 0), "the newest lines and the prompt stay");
    assert_eq!(ring, (1..=28).map(|i| format!("line {i}")).collect::<Vec<_>>(), "the oldest are in the scrollback, once each");
    assert_eq!(parser.screen().cursor_position(), (32, 2), "the cursor stays after its prompt");

    parser.screen_mut().set_size(35, 45);
    let (ring, rows) = whole(&mut parser);
    assert_eq!((ring.len(), rows), (28, lines(29, 2)), "more rows are blank ones below");
    assert_eq!(parser.screen().cursor_position(), (32, 2));

    parser.screen_mut().set_size(33, 42);
    let (ring, rows) = whole(&mut parser);
    assert_eq!((ring.len(), rows), (28, lines(29, 0)), "the blank rows go before any line does");
}

/// A screen with room below its cursor loses that room and no line.
#[test]
fn fewer_rows_take_the_blank_rows_below_the_cursor_first() {
    let mut parser = vt100_ctt::Parser::new(10, 20, 200);
    parser.process(b"one\r\ntwo\r\n$ ");
    parser.screen_mut().set_size(4, 20);
    let (ring, rows) = whole(&mut parser);
    assert_eq!((ring.len(), rows), (0, vec!["one".to_string(), "two".into(), "$ ".into(), String::new()]));
    assert_eq!(parser.screen().cursor_position(), (2, 2));
}

/// A shell under a full-screen program keeps its newest lines too, and has its cursor back on the prompt when that
/// program leaves; the program's own rows never enter the scrollback.
#[test]
fn a_shell_under_a_full_screen_program_keeps_its_newest_lines() {
    let mut parser = full_screen(35, 45);
    parser.process(b"\x1b[?1049h\x1b[H");
    parser.process("page\r\n".repeat(34).as_bytes());
    parser.screen_mut().set_size(33, 42);
    parser.process(b"\x1b[?1049l");
    let (ring, rows) = whole(&mut parser);
    assert_eq!(rows, lines(29, 0));
    assert_eq!(ring, (1..=28).map(|i| format!("line {i}")).collect::<Vec<_>>());
    assert_eq!(parser.screen().cursor_position(), (32, 2));
}

/// A view scrolled back stays on its text while the rows below it move up.
#[test]
fn a_view_scrolled_back_stays_on_its_text_when_the_rows_get_fewer() {
    let mut parser = full_screen(35, 45);
    parser.screen_mut().set_scrollback(5);
    let top = parser.screen().rows(0, 45).next();
    assert_eq!(top.as_deref(), Some("line 22"));
    parser.screen_mut().set_size(33, 45);
    assert_eq!(parser.screen().rows(0, 45).next(), top);
}

/// The scrollback keeps the newest of the rows that leave, up to its bound, and a line that wrapped is still one line where
/// the screen's top cuts it.
#[test]
fn rows_that_leave_the_top_keep_to_the_scrollbacks_bound_and_keep_their_wraps() {
    let mut parser = vt100_ctt::Parser::new(8, 10, 3);
    for i in 1..=6 {
        parser.process(format!("line {i}\r\n").as_bytes());
    }
    parser.process(b"abcdefghijklm");
    parser.screen_mut().set_size(2, 10);
    let (ring, rows) = whole(&mut parser);
    assert_eq!(ring, ["line 4", "line 5", "line 6"]);
    assert_eq!(rows, ["abcdefghij", "klm"]);

    parser.process(b"\r\nnext");
    assert_eq!(whole(&mut parser), (vec!["line 5".into(), "line 6".into(), "abcdefghij".into()], vec!["klm".into(), "next".into()]));
    parser.screen_mut().set_size(4, 10);
    parser.screen_mut().set_scrollback(1);
    assert_eq!(parser.screen().contents(), "abcdefghijklm\nnext", "the wrap flag left with its row");
}

/// The saved cursor stays on the text it was saved at, and at the top when that text left the screen.
#[test]
fn the_saved_cursor_moves_with_its_text() {
    let mut parser = vt100_ctt::Parser::new(6, 20, 200);
    parser.process(b"one\r\ntwo\r\nthree\r\nfour \x1b7\r\nfive\r\nsix");
    parser.screen_mut().set_size(4, 20);
    parser.process(b"\x1b8!");
    assert_eq!(whole(&mut parser).1, ["three", "four !", "five", "six"]);
    parser.process(b"\x1b[1;1H\x1b7\x1b[4;1H");
    parser.screen_mut().set_size(2, 20);
    parser.process(b"\x1b8");
    assert_eq!(parser.screen().cursor_position(), (0, 0));
}

/// A full-screen program's rows keep their place: it has no scrollback to put them in and names rows from the top, so a
/// row it writes before it has drawn again (or in a window whose terminal kept its size) lands on that row.
#[test]
fn a_full_screen_programs_rows_keep_their_place() {
    let mut parser = vt100_ctt::Parser::new(6, 20, 200);
    parser.process(b"$ page\r\n\x1b[?1049h");
    for row in 1..=6 {
        parser.process(format!("\x1b[{row};1Hrow {row}").as_bytes());
    }
    parser.screen_mut().set_size(4, 20);
    assert_eq!(whole(&mut parser), (vec![], vec!["row 1".into(), "row 2".into(), "row 3".into(), "row 4".into()]));
    assert_eq!(parser.screen().cursor_position(), (3, 5));
    parser.process(b"\x1b[2;1Hrow 2 again\x1b[?1049l");
    assert_eq!(whole(&mut parser), (vec![], vec!["$ page".into(), String::new(), String::new(), String::new()]));
    parser.process(b"\x1b[?47h");
    assert_eq!(whole(&mut parser).1, ["row 1", "row 2 again", "row 3", "row 4"]);
}

/// A wide character the new width would cut in half is never halved: in a row that leaves for the scrollback it starts the
/// next row, from one that stays on the screen it goes, and both rows can be drawn over and saved.
#[test]
fn a_wide_character_at_the_cut_goes_whole_in_the_rows_that_leave_too() {
    let mut parser = vt100_ctt::Parser::new(4, 8, 200);
    parser.process("ab\u{4e2d}c\r\nab\u{4e2d}d\r\nab\u{4e2d}e\r\nab\u{4e2d}f".as_bytes());
    parser.screen_mut().set_size(2, 3); // the third column holds the character's first half
    let ring: Vec<String> = ["ab", "\u{4e2d}c", "ab", "\u{4e2d}d"].map(String::from).into();
    assert_eq!(whole(&mut parser), (ring.clone(), vec!["ab".into(); 2]), "whole on the next row, or gone from the screen");
    let bytes = parser.screen().checkpoint().expect("the resized screen is one the format holds");
    let mut restored = vt100_ctt::Parser::new(2, 3, 200);
    restored.restore_screen(&bytes).unwrap();
    restored.process(b"\x1b[1;1Hxyz");
    assert_eq!(whole(&mut restored), (ring, vec!["xyz".into(), "ab".into()]));
}

/// Where the cursor stands above the last row, the rows below it go and then only as many top rows as are still too many.
/// Every size leaves the cursor on the smaller of its row and the last one, the row a cut at the bottom alone leaves it on:
/// what comes next lands on the same rows in a window and a session of different releases.
#[test]
fn the_rows_below_the_cursor_go_and_then_only_the_top_rows_still_too_many() {
    for (rows, below) in [(12, 0), (11, 1), (10, 2), (9, 2), (8, 2), (3, 2), (2, 2)] {
        let mut parser = vt100_ctt::Parser::new(12, 20, 200);
        let mut all: Vec<String> = (1..=9).map(|i| format!("line {i}")).collect();
        all.extend(["> typed".into(), "status".into(), "help".into()]);
        parser.process(all.join("\r\n").as_bytes());
        parser.process(b"\x1b[10;3H"); // on the typed row, two above the last
        parser.screen_mut().set_size(rows, 20);
        all.truncate(12 - below);
        let left = all.split_off(all.len() - usize::from(rows));
        assert_eq!(whole(&mut parser), (all, left), "12 rows to {rows}");
        assert_eq!(parser.screen().cursor_position(), (9.min(rows - 1), 2), "12 rows to {rows}");
    }
}

/// A narrower screen splits a line of the history into rows that say they are one line, and the width it had gives back
/// the same rows, wraps and colors included.
#[test]
fn a_narrower_screen_wraps_the_history_again_and_the_old_width_gives_it_back() {
    let mut parser = vt100_ctt::Parser::new(3, 20, 200);
    // One row full to its end, one line the terminal wrapped, an empty one, a short one; then a screen narrow enough to stay.
    parser.process(b"0123456789abcdefghij\r\n\x1b[31mABCDEFGHIJKLMNOPQRST\x1b[42mUVWXYZ\x1b[m\r\n\r\nshort\r\none\r\ntwo\r\n$ ");
    let before = parser.screen().checkpoint().unwrap();

    parser.screen_mut().set_size(3, 8);
    let (ring, rows) = whole(&mut parser);
    assert_eq!(ring, ["01234567", "89abcdef", "ghij", "ABCDEFGH", "IJKLMNOP", "QRSTUVWX", "YZ", "", "short"]);
    assert_eq!(rows, ["one", "two", "$ "]);
    parser.screen_mut().set_scrollback(6);
    assert_eq!(parser.screen().contents(), "ABCDEFGHIJKLMNOPQRSTUVWX", "a copy reads one line");
    parser.screen_mut().set_scrollback(0);

    parser.screen_mut().set_size(3, 20);
    assert_eq!(whole(&mut parser).0, ["0123456789abcdefghij", "ABCDEFGHIJKLMNOPQRST", "UVWXYZ", "", "short"]);
    assert!(parser.screen().checkpoint().unwrap() == before, "the old width gives back every cell and wrap flag");
}

/// The rows a shorter and narrower screen sends to the scrollback go there before the cut, so they lose no text.
#[test]
fn rows_that_leave_in_the_same_resize_leave_whole() {
    let mut parser = vt100_ctt::Parser::new(5, 12, 200);
    parser.process(b"one abcdefgh\r\ntwo abcdefgh\r\nsix abcdefgh\r\nten abcdefgh\r\n$ ");
    parser.screen_mut().set_size(3, 8);
    let (ring, rows) = whole(&mut parser);
    assert_eq!(ring, ["one abcd", "efgh", "two abcd", "efgh"]);
    assert_eq!(rows, ["six abcd", "ten abcd", "$ "], "the rows that stay are cut");
}

/// The screen's own rows stay one for one at a narrower width: a program that names rows finds each where it drew it.
#[test]
fn the_screens_own_rows_are_cut_one_for_one() {
    let mut parser = vt100_ctt::Parser::new(4, 12, 200);
    parser.process(b"gone\r\nrow 1 abcdef\r\nrow 2 abcdef\r\nrow 3 abcdef\r\nrow 4 abcdef\x1b[3;10H");
    parser.screen_mut().set_size(4, 7);
    assert_eq!(whole(&mut parser), (vec!["gone".into()], ["row 1 a", "row 2 a", "row 3 a", "row 4 a"].map(String::from).into()));
    assert_eq!(parser.screen().cursor_position(), (2, 6));
    parser.process(b"\x1b[2;1H2 again");
    assert_eq!(whole(&mut parser).1, ["row 1 a", "2 again", "row 3 a", "row 4 a"]);
}

/// Where the split makes more rows than the scrollback holds, the oldest give way.
#[test]
fn the_historys_bound_keeps_the_newest_rows_after_a_split() {
    let mut parser = vt100_ctt::Parser::new(2, 12, 4);
    for i in 1..=6 {
        parser.process(format!("line {i} wxyz\r\n").as_bytes());
    }
    assert_eq!(whole(&mut parser).0, ["line 2 wxyz", "line 3 wxyz", "line 4 wxyz", "line 5 wxyz"]);
    parser.screen_mut().set_scrollback(4);
    parser.screen_mut().set_size(2, 7);
    assert_eq!(parser.screen().scrollback(), 4, "a view of a row that gave way is of the oldest one left");
    assert_eq!(whole(&mut parser).0, ["line 4 ", "wxyz", "line 5 ", "wxyz"]);
}

/// A view scrolled back starts at the line it started in, whichever of the line's rows that was.
#[test]
fn a_view_scrolled_back_starts_at_its_line_after_a_change_of_width() {
    let mut parser = vt100_ctt::Parser::new(4, 20, 200);
    for i in 1..=30 {
        parser.process(format!("line {i} abcdefghijk\r\n").as_bytes());
    }
    parser.screen_mut().set_scrollback(12);
    let top = |p: &vt100_ctt::Parser| p.screen().rows(0, 8).next().unwrap();
    assert_eq!(top(&parser), "line 16 ");
    for cols in [8, 13, 40, 20] {
        parser.screen_mut().set_size(4, cols);
        assert_eq!(top(&parser), "line 16 ", "at {cols} columns");
    }
    assert_eq!(parser.screen().scrollback(), 12);

    parser.screen_mut().set_size(4, 8);
    let back = parser.screen().scrollback();
    parser.screen_mut().set_scrollback(back - 1);
    assert_eq!(top(&parser), "abcdefgh", "the premise: the view starts at the line's second row");
    parser.screen_mut().set_size(4, 13);
    assert_eq!(top(&parser), "line 16 ");
}

/// The blanks a program moved its cursor over are part of a line where a cut falls in them, and a wide character that does
/// not fit starts the next row; neither is changed by a narrower screen and back.
#[test]
fn a_gap_and_a_wide_character_survive_a_narrower_screen_and_back() {
    let mut parser = vt100_ctt::Parser::new(2, 20, 200);
    parser.process("ab\x1b[10Gcd\r\nabcdefg\u{4e2d}hi\r\n\r\n\r\n$ ".as_bytes());
    let before = parser.screen().checkpoint().unwrap();
    parser.screen_mut().set_size(2, 8);
    assert_eq!(whole(&mut parser).0, ["ab", " cd", "abcdefg", "\u{4e2d}hi", ""]);
    parser.screen_mut().set_size(2, 20);
    assert_eq!(whole(&mut parser).0, ["ab       cd", "abcdefg\u{4e2d}hi", ""]);
    assert!(parser.screen().checkpoint().unwrap() == before);
}
