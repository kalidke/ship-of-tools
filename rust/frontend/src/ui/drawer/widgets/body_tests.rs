//! Tests of the drawer's tiles: where they stand, what each says, the parts of the wall, the mark and the scroll.

use super::*;

const NOW: u64 = 1_000_000;

fn widget(name: &str, form: WidgetForm) -> Widget {
    Widget::new(name, NOW, form)
}

fn value(name: &str) -> Widget {
    widget(name, WidgetForm::Value { text: "fitting".into(), unit: Some("nm".into()) })
}

fn bar(name: &str, value: f64, of: f64) -> Widget {
    widget(name, WidgetForm::Progress { value, of })
}

fn series(points: &[f64]) -> Widget {
    widget("loss", WidgetForm::Series { points: points.to_vec(), unit: Some("nm".into()) })
}

fn image() -> Widget {
    widget("fit", WidgetForm::Image { file: "out/fit.png".into() })
}

fn ended(state: WidgetState, widget: Widget) -> Widget {
    Widget { state: Some(state), ..widget }
}

fn aged(secs: u64, widget: Widget) -> Widget {
    Widget { at: NOW - secs, ..widget }
}

fn group(name: &str, computer: Option<&str>, widgets: Vec<Widget>) -> Group {
    Group { key: ("hub".into(), name.into()), name: name.into(), computer: computer.map(str::to_owned), state: "working".into(), widgets }
}

/// Of a session that asks its person something.
fn asks(group: Group) -> Group {
    Group { state: "blocked".into(), ..group }
}

/// The drawer of one session.
fn drawer(widgets: Vec<Widget>) -> Body {
    let mut body = Body::default();
    body.refresh(vec![group("alpha", None, widgets)], false, "alpha".into(), NOW);
    body
}

fn wall(groups: Vec<Group>) -> Body {
    let mut body = Body::default();
    body.refresh(groups, true, "alpha".into(), NOW);
    body
}

fn text(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(|line| line.spans.iter().map(|span| span.content.as_ref()).collect::<String>().trim_end().to_string()).collect()
}

fn shown(body: &Body, size: Size) -> Vec<String> {
    text(&body.lines(size, NOW, |_| None))
}

/// The tiles' own places, without what is drawn in them.
fn grounds(body: &Body, size: Size) -> Vec<(usize, i64, usize, usize)> {
    body.figures(size).iter().filter(|(figure, ..)| matches!(figure, Figure::Ground { .. })).map(|(_, at, _)| (at.x, at.y, at.w, at.h)).collect()
}

/// The shown session's widgets stand side by side, those of a row as high as the highest, with a free row under them: the label and
/// under it a text or a bar's numbers in larger type, a plot over its last number, a picture alone.
#[test]
fn a_sessions_widgets_stand_side_by_side() {
    let body = drawer(vec![Widget { label: "epoch of it".into(), ..bar("epoch", 3.0, 10.0) }, image(), series(&[0.91, 0.8]), value("stage")]);
    let size = (92, 15);
    assert_eq!(grounds(&body, size), [(0, 0, 30, 7), (31, 0, 30, 7), (62, 0, 30, 7), (0, 8, 30, 3)]);
    let lines = shown(&body, size);
    assert_eq!(lines[0], format!(" epoch of it{}fit{}loss", " ".repeat(20), " ".repeat(28)));
    assert_eq!(lines[8], " stage");
    assert!(lines.iter().enumerate().all(|(row, line)| [0, 8].contains(&row) || line.is_empty()), "the words are drawn larger: {lines:?}");
    let figures = body.figures(size);
    let of = |what: fn(&Figure) -> bool| figures.iter().filter(|(figure, ..)| what(figure)).map(|(_, at, _)| (at.x, at.y, at.w, at.h)).collect::<Vec<_>>();
    assert_eq!(of(|f| *f == Figure::Bar(0.3)), [(1, 3, 28, 1)]);
    assert_eq!(of(|f| matches!(f, Figure::Picture { file: "out/fit.png", at: NOW, .. })), [(32, 1, 28, 6)]);
    assert_eq!(of(|f| matches!(f, Figure::Plot([0.91, 0.8]))), [(63, 1, 28, 4)]);
    let words: Vec<_> = figures.iter().filter_map(|(f, at, _)| if let Figure::Words(w) = f { Some((w.as_str(), at.x, at.y)) } else { None }).collect();
    assert_eq!(words, [("3 of 10", 1, 1), ("0.8 nm", 63, 5), ("fitting nm", 1, 9)]);
    assert_eq!(body.title(), "alpha");
}

/// A few tiles are as wide as they need, no wider than 48 cells, and one row of them with a plot or a picture takes the drawer's
/// height; words that would not fit larger are in the text's own size, whole.
#[test]
fn a_few_tiles_are_larger_and_words_larger_only_where_they_fit() {
    let of = |widgets, size| grounds(&drawer(widgets), size);
    assert_eq!(of(vec![image()], (92, 15)), [(0, 0, 48, 15)]);
    assert_eq!(of(vec![image(), value("v")], (92, 40)), [(0, 0, 45, 16), (46, 0, 45, 16)]);
    assert_eq!(of(vec![value("v")], (92, 15)), [(0, 0, 48, 3)], "nothing to draw larger");
    let long = "a text of forty characters, no larger one";
    let body = drawer(vec![widget("v", WidgetForm::Value { text: long.into(), unit: None })]);
    assert_eq!((shown(&body, (60, 9))[1].trim(), body.figures((60, 9)).len()), (long, 1));
}

/// The wall is in parts: what failed first, then what waits for its person, by its session's question or its own word, then what is updated no
/// more, those that run and those that were done today, each left out where it is empty; one done on another day is not there. In a part the tiles are in the sessions' order, and each says whose it is, on
/// which computer, and how old what it says is.
#[test]
fn the_wall_is_in_parts_and_its_title_counts_them() {
    use WidgetState::{Done, Failed};
    let body = wall(vec![
        group("alpha", None, vec![bar("a1", 1.0, 2.0), ended(Done, aged(86_400, bar("a2", 2.0, 2.0))), aged(15 * 60 + 1, value("a3")), ended(Done, bar("a4", 2.0, 2.0))]),
        group("beta", Some("box-b"), vec![ended(Failed, aged(16 * 60, value("b1"))), Widget { read: Some(NOW - 15 * 60), ..bar("b2", 1.0, 4.0) }]),
        asks(group("gamma", None, vec![value("c1"), ended(Done, value("c2"))])),
    ]);
    assert_eq!(body.title(), "every session · 1 failed · 1 waits for you · 1 stopped updating · 2 running · 2 done", "what its session asks is not of a job that ended");
    let both = wall(vec![asks(group("a", None, vec![value("v")])), asks(group("b", None, vec![value("v"), value("w")]))]);
    assert_eq!((both.title().as_str(), shown(&both, (58, 9))[0].as_str()), ("every session · 3 wait for you", "wait for you"));
    let own = wall(vec![group("a", None, vec![ended(WidgetState::Asks, aged(80_000, value("v")))])]);
    assert_eq!(own.title(), "every session · 1 waits for you", "however long its job waits already");
    let free = |secs| wall(vec![group("a", None, vec![bar("b", 1.0, 2.0), ended(WidgetState::Idle, aged(secs, value("v")))])]);
    assert_eq!([free(900).title(), free(901).title()], ["every session · 1 running · 1 idle", "every session · 1 stopped updating · 1 running"], "a thing that is idle is counted as such while it is read");
    let size = (58, 40);
    let lines = shown(&body, size);
    let at = |what: &str| lines.iter().position(|line| line.contains(what)).unwrap_or_else(|| panic!("no {what:?} in {lines:#?}"));
    assert_eq!([0, 6, 12, 18, 25].map(|row| lines[row].as_str()), ["failed", "waits for you", "stopped updating", "running", "done"]);
    assert_eq!(lines[1], format!(" beta box-b{}16 min ago", " ".repeat(6)));
    assert!(lines[2].starts_with(" b1 ") && lines[2].ends_with(&format!("failed {}", clock(NOW - 16 * 60, NOW)[0])), "{:?}", lines[2]);
    assert!(lines[14].starts_with(" a3 ") && lines[14].ends_with(&format!(" since {}", clock(NOW - 15 * 60 - 1, NOW)[0])), "{:?}", lines[14]);
    assert_eq!(lines[19], format!(" alpha{}now   beta box-b{}15 min ago", " ".repeat(18), " ".repeat(6)));
    assert_eq!((lines[21].as_str(), at("c1"), at("a4")), (" 1 of 2                       1 of 4", 8, 27));
    assert!(!lines.iter().any(|line| line.contains("a2")));
    let ground = |failed| CellSpan { x: 0, y: if failed { 1 } else { 19 }, w: 28, h: if failed { 4 } else { 5 } };
    let figures = body.figures(size);
    assert_eq!(figures[0], (Figure::Ground { marked: true, failed: true }, ground(true), (0xF1, 0x4C, 0x4C)));
    assert!(figures.contains(&(Figure::Ground { marked: false, failed: false }, ground(false), (0x3B, 0x8E, 0xEA))));
    let one = wall(vec![group("alpha", None, vec![value("v")])]);
    assert_eq!((one.title().as_str(), shown(&one, size)[0].as_str()), ("every session · 1 running", "running"));
}

/// A tile keeps its place while its job writes, and while others are written; it moves when its job ends.
#[test]
fn a_tile_moves_only_when_its_part_changes() {
    let of = |b1: Widget, b2: Widget| wall(vec![group("alpha", None, vec![aged(3, bar("a1", 3.0, 9.0))]), group("beta", None, vec![b1, b2])]);
    let place = |body: &Body, name: &str| {
        let tile = body.tiles.iter().position(|tile| tile.key.1 == name).unwrap();
        let at = body.placed((90, 30)).0[tile];
        (at.x, at.top)
    };
    let first = of(aged(60, bar("b1", 1.0, 9.0)), aged(600, series(&[1.0])));
    for (b1, b2) in [(bar("b1", 2.0, 9.0), aged(1, series(&[1.0, 2.0]))), (aged(899, bar("b1", 9.0, 9.0)), series(&[]))] {
        let later = of(b1, b2);
        assert!(["a1", "b1", "loss"].iter().all(|name| place(&later, name) == place(&first, name)));
    }
    let done = of(ended(WidgetState::Done, bar("b1", 9.0, 9.0)), series(&[1.0]));
    assert_ne!(place(&done, "b1"), place(&first, "b1"));
    assert_eq!(place(&done, "a1"), place(&first, "a1"));
}

/// A failed widget is red and a done one green, each with the time it ended; one that says neither is dim once it is updated no more, its figure
/// too, and says since when.
#[test]
fn a_tile_says_how_its_job_ended_or_how_old_it_is() {
    use WidgetState::{Done, Failed};
    let (runs, dim, failed, done) = ((0x3B, 0x8E, 0xEA), (0x50, 0x56, 0x5E), (0xF1, 0x4C, 0x4C), (0x2B, 0xC0, 0x7E));
    let of = |widget| {
        let body = drawer(vec![widget]);
        let said = shown(&body, (40, 6))[0].trim_start().trim_start_matches("epoch").trim_start().to_string();
        (said, body.figures((40, 6)).iter().find(|(f, ..)| matches!(f, Figure::Bar(_))).unwrap().2)
    };
    let epoch = || bar("epoch", 3.0, 10.0);
    assert_eq!(of(aged(15 * 60, epoch())), (String::new(), runs));
    for secs in [15 * 60 + 1, 3 * 3600] {
        assert_eq!(of(aged(secs, epoch())), (format!("no update since {}", clock(NOW - secs, NOW)[0]), dim));
    }
    assert_eq!(of(Widget { read: Some(NOW - 61), every: Some(5), ..epoch() }), (format!("no update since {}", clock(NOW - 61, NOW)[0]), dim), "by what it says of its readings");
    assert_eq!(of(ended(Done, epoch())), (format!("done {}", clock(NOW, NOW)[0]), done));
    for secs in [0, 3600] {
        assert_eq!(of(aged(secs, ended(Failed, epoch()))), (format!("failed {}", clock(NOW - secs, NOW)[0]), failed));
    }
}

/// A time of another day is said with that day, and past a week the date alone; a tile too narrow for both has the day.
#[test]
fn a_time_of_another_day_is_said_with_its_day() {
    let of = |days: u64| clock(NOW - days * 86_400, NOW);
    let [time, short] = of(0);
    assert!(time == short && (time.ends_with(" AM") || time.ends_with(" PM")), "{time}");
    assert_eq!(of(1), [format!("yesterday {time}"), "yesterday".into()]);
    for days in 2..=6 {
        let [whole, day] = of(days);
        assert!(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].contains(&day.as_str()) && whole == format!("{day} {time}"), "{days}: {whole}");
    }
    for days in [7, 9] {
        let [whole, day] = of(days);
        assert!(whole == day && day.starts_with("Jan ") && day[4..].parse::<u32>().is_ok(), "{days}: {whole}");
    }
    let says = |width| { let lines = shown(&drawer(vec![aged(86_400, ended(WidgetState::Failed, value("v")))]), (width, 6)); lines[0].trim_start_matches(" v").trim_start().to_string() };
    assert_eq!((says(48), says(28)), (format!("failed yesterday {time}"), "failed yesterday".to_string()));
}

/// With no widget there is one sentence, the session's or every session's, and the line that sets one.
#[test]
fn with_no_widget_the_drawer_says_how_one_is_set() {
    for (body, begins) in [(drawer(Vec::new()), "This session has no widget"), (wall(Vec::new()), "No session has a widget")] {
        let lines = shown(&body, (120, 8));
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with(begins) && lines[1].contains("sot-fe widget progress 3 10 --label epoch"), "{lines:?}");
    }
    assert_eq!(wall(Vec::new()).title(), "every session");
}

/// Whatever the size, a tile and what is in it stay within the width, and nothing panics; where only one tile fits, it has the width.
#[test]
fn a_narrow_or_short_drawer_keeps_the_tiles_within_it() {
    let long = Widget { label: "é".repeat(60), ..bar("epoch", 123456.0, 1234567.0) };
    let widgets = vec![long, image(), series(&[1.0, 2.0]), ended(WidgetState::Failed, value("v"))];
    let bodies = [drawer(widgets.clone()), wall(vec![group(&"s".repeat(80), Some("box-b"), widgets.clone()), group("b", None, widgets)])];
    for mut body in bodies {
        for width in 0..130 {
            for height in [0, 1, 2, 3, 7, 40] {
                let size = (width, height);
                let lines = shown(&body, size);
                assert!(lines.len() == height && lines.iter().all(|line| line.width() <= width), "{size:?}: {lines:?}");
                assert!(body.figures(size).iter().all(|(_, at, _)| at.x + at.w <= width.max(1)), "{size:?}");
                for step in [Step::Down, Step::Right, Step::Up, Step::Left] { body.step(step, size); }
                body.scroll(3, size);
            }
        }
        assert!(grounds(&body, (40, 40)).iter().all(|(x, _, w, _)| (*x, *w) == (0, 40)));
    }
}

/// The time left stands under the bar of a job that runs, in a row kept free for it, so the tile does not grow as it comes; a job
/// that ended has none and no row for it.
#[test]
fn the_time_left_stands_under_a_running_bar() {
    let left = |secs: Option<u64>| Widget { ends: secs.map(|secs| NOW + secs), ..bar("epoch", 1.0, 2.0) };
    let size = (40, 9);
    for (of, row) in [((|widget| drawer(vec![widget])) as fn(Widget) -> Body, 4), (|widget| wall(vec![group("alpha", None, vec![widget])]), 5)] {
        let body = of(left(Some(300)));
        assert_eq!(shown(&body, size)[row], " about 5 min left");
        let grounds = grounds(&body, size);
        assert_eq!((grounds[0].1 + grounds[0].3 as i64) as usize, row + 1, "the last row of its tile");
        for none in [None, Some(0)] { assert_eq!(shown(&of(left(none)), size)[row], "", "{none:?}"); }
    }
    let done = drawer(vec![ended(WidgetState::Done, left(Some(300)))]);
    assert_eq!((grounds(&done, size)[0].3, shown(&done, size).concat().contains("left")), (4, false));
}

/// The time left is said no more exactly than a pace is: to the minute, past ten to five of them, then to the hour, then to the day.
#[test]
fn the_time_left_is_no_more_exact_than_its_pace() {
    for (secs, says) in [
        (20, "about 1 min left"), (570, "about 10 min left"), (1500, "about 25 min left"), (5000, "about 85 min left"), (5400, "about 2 h left"),
        (100_000, "about 28 h left"), (200_000, "about 2 days left"),
    ] {
        assert_eq!(time_left(secs), says, "{secs}");
    }
}

/// Where the window draws the drawer itself, a widget that is a web page alone says that it cannot be shown, in a tile of its own among the
/// others; one with a graphic beside its page shows that.
#[test]
fn a_page_says_that_this_window_cannot_show_it() {
    let page = Widget { page: Some("w/run.html".into()), ..widget("run", WidgetForm::Page) };
    let bar = Widget { page: page.page.clone(), ..bar("epoch", 3.0, 10.0) };
    assert!(drawer(vec![bar]).figures((60, 8)).iter().any(|(figure, ..)| *figure == Figure::Bar(0.3)));
    let lines = shown(&drawer(vec![page.clone(), value("stage")]), (60, 8));
    assert_eq!(lines[1], " this window cannot show it");
    assert!(shown(&wall(vec![group("alpha", None, vec![page])]), (60, 12)).concat().contains("this window cannot show it"));
}

/// A picture that cannot be shown says why in its place.
#[test]
fn a_picture_that_cannot_be_shown_says_why() {
    let lines = text(&drawer(vec![image()]).lines((60, 8), NOW, |key| (key.1 == "fit").then_some("cannot be read")));
    assert_eq!(lines[1], " out/fit.png cannot be read");
}

/// The bar holds what of the whole is done, whatever the numbers; the words are the numbers.
#[test]
fn a_bar_stays_within_its_whole_and_numbers_read_short() {
    for (value, of, part, said) in [
        (3.0, 10.0, 0.3, "3 of 10"), (12.0, 10.0, 1.0, "12 of 10"), (-1.0, 10.0, 0.0, "-1 of 10"), (1.0, 0.0, 0.0, "1 of 0"),
        (0.1 + 0.2, 1.0, 0.1 + 0.2, "0.3 of 1"), (123456.7, 1e6, 0.1234567, "123457 of 1000000"),
    ] {
        let figures = drawer(vec![bar("epoch", value, of)]);
        let figures = figures.figures((60, 6));
        assert_eq!((&figures[1].0, &figures[2].0), (&Figure::Bar(part), &Figure::Words(said.into())));
    }
    for (n, text) in [(0.0, "0"), (0.80, "0.8"), (0.000012345, "1.234e-5"), (1.5e12, "1.500e12"), (-2.25, "-2.25"), (999999999.0, "999999999")] {
        assert_eq!(number(n), text);
    }
    assert_eq!(words(&series(&[])), "no numbers yet");
}

fn mark(body: &Body) -> (String, String) {
    body.marked().map(|(key, widget)| (key.1.clone(), widget.name.clone())).expect("a marked widget")
}

/// Left and right go through the tiles in their order; up and down to the tile above or below, the last of a shorter row, across
/// the parts too; at an end the mark stays.
#[test]
fn the_arrows_move_the_mark_over_the_tiles() {
    // Two across: a failed one, then three running, then a done one.
    let mut body = wall(vec![group("alpha", None, vec![
        ended(WidgetState::Failed, value("f")), value("r1"), value("r2"), value("r3"), ended(WidgetState::Done, value("d")),
    ])]);
    let size = (58, 40);
    let mut walk = |steps: &[Step]| steps.iter().map(|step| { body.step(*step, size); mark(&body).1 }).collect::<Vec<_>>();
    use Step::{Down, Left, Right, Up};
    assert_eq!(walk(&[Left, Up, Right, Right, Right, Right, Right]), ["f", "f", "r1", "r2", "r3", "d", "d"]);
    assert_eq!(walk(&[Down, Up, Up, Right, Up, Down]), ["d", "r3", "r1", "r2", "f", "r1"]);
    assert_eq!(walk(&[Right, Down, Down]), ["r2", "r3", "d"], "the last of a shorter row");
}

/// The mark stays on its widget as others come, go and change places, and goes to the one in its place when it is gone. The wall,
/// and another session's drawer, begin at their first.
#[test]
fn the_mark_stays_on_its_widget() {
    let (alpha, beta) = (|| group("alpha", None, vec![value("a1"), value("a2")]), || group("beta", None, vec![value("b1")]));
    let at = |session: &str, name: &str| (session.to_string(), name.to_string());
    let mut body = wall(vec![alpha(), beta()]);
    assert_eq!(mark(&body), at("alpha", "a1"));
    body.step(Step::Right, (90, 20));
    body.refresh(vec![beta(), alpha()], true, "alpha".into(), NOW);
    assert_eq!(mark(&body), at("alpha", "a2"), "the sessions changed places");
    let failed = group("alpha", None, vec![value("a1"), ended(WidgetState::Failed, value("a2"))]);
    body.refresh(vec![beta(), failed], true, "alpha".into(), NOW);
    assert_eq!((mark(&body), body.at), (at("alpha", "a2"), 0), "its job failed");
    body.refresh(vec![beta(), group("alpha", None, vec![value("a1")])], true, "alpha".into(), NOW);
    assert_eq!(mark(&body), at("beta", "b1"), "it is gone");
    body.refresh(Vec::new(), true, "alpha".into(), NOW);
    assert!(body.marked().is_none());
    body.step(Step::Down, (90, 20));
    body.refresh(vec![alpha()], false, "alpha".into(), NOW);
    body.step(Step::Right, (90, 20));
    assert_eq!(mark(&body), at("alpha", "a2"));
    body.refresh(vec![alpha(), beta()], true, "alpha".into(), NOW);
    assert_eq!(mark(&body), at("alpha", "a1"), "the wall begins at its first");
}

/// The marked tile is whole in view after each step, with its part's line above the part's first row; a scroll stops at the ends and
/// leaves the mark; a tile cut by the scroll keeps its place.
#[test]
fn the_marked_tile_is_in_view_and_the_scroll_stops_at_the_ends() {
    let mut body = wall((0..8).map(|n| group(&format!("s{n}"), None, vec![image()])).collect());
    // One across: a line, then eight tiles of six rows, each with a free one under it.
    let size = (30, 9);
    for step in [Step::Down; 9].into_iter().chain([Step::Up; 9]) {
        body.step(step, size);
        let (_, at, _) = body.figures(size).into_iter().find(|(f, ..)| matches!(f, Figure::Ground { marked: true, .. })).expect("the mark is in view");
        assert!(at.y >= 0 && at.y + at.h as i64 <= size.1 as i64, "{step:?}: {at:?}");
    }
    assert_eq!(shown(&body, size)[0], "running", "the part's line is above its first tile");
    body.scroll(1000, size);
    assert_eq!(grounds(&body, size), [(0, -4, 30, 6), (0, 3, 30, 6)], "the last one ends at the foot, and one begins above it");
    assert_eq!(mark(&body).0, "s0", "the mark stayed");
    body.scroll(-1000, size);
    assert_eq!(shown(&body, size)[0], "running");
    body.scroll(5, (30, 1000));
    assert_eq!(shown(&body, (30, 1000))[0], "running", "a wall taller than the tiles does not scroll");
}
