//! Tests of the drawer's list: what it says of each widget, where its figures stand, the mark and the scroll.

use super::*;

const NOW: u64 = 1_000_000;

fn widget(name: &str, form: WidgetForm) -> Widget {
    Widget { name: name.into(), label: String::new(), at: NOW, state: None, form }
}

fn value(name: &str) -> Widget {
    widget(name, WidgetForm::Value { text: "fitting".into(), unit: Some("nm".into()) })
}

fn progress(value: f64, of: f64) -> Widget {
    widget("epoch", WidgetForm::Progress { value, of })
}

fn series(points: &[f64]) -> Widget {
    widget("loss", WidgetForm::Series { points: points.to_vec(), unit: Some("nm".into()) })
}

fn image() -> Widget {
    widget("fit", WidgetForm::Image { file: "out/fit.png".into() })
}

fn group(name: &str, computer: Option<&str>, widgets: Vec<Widget>) -> Group {
    Group { key: ("hub".into(), name.into()), name: name.into(), computer: computer.map(str::to_owned), widgets }
}

fn body(groups: Vec<Group>) -> Body {
    let mut body = Body::default();
    body.refresh(groups);
    body
}

fn text(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(|line| line.spans.iter().map(|span| span.content.as_ref()).collect::<String>().trim_end().to_string()).collect()
}

fn shown(body: &Body, width: usize, height: usize) -> Vec<String> {
    text(&body.lines((width, height), NOW, |_| None))
}

/// Every session with its computer where that is not the hub, and under it each widget: its label or else its name, and its
/// words beside the place of its figure.
#[test]
fn a_session_is_listed_with_its_widgets_under_it() {
    let labeled = Widget { label: "stage of it".into(), ..value("stage") };
    let body = body(vec![group("alpha", None, vec![labeled, progress(3.0, 10.0)]), group("beta", Some("box-b"), vec![series(&[0.91, 0.8]), image()])]);
    let pad = " ".repeat(42);
    assert_eq!(shown(&body, 100, 14), [
        "alpha".to_string(),
        format!("  stage of it{}fitting nm", " ".repeat(15)),
        format!("  epoch{}{pad}3 of 10", " ".repeat(21)),
        "beta  box-b".into(),
        format!("  loss{}{pad}0.8 nm", " ".repeat(22)),
        String::new(), String::new(),
        format!("  fit{}{pad}out/fit.png", " ".repeat(23)),
        String::new(), String::new(), String::new(), String::new(), String::new(), String::new(),
    ]);
    let figures = body.figures((100, 14), NOW);
    let at = |y, h| CellSpan { x: 28, y, w: 40, h };
    assert_eq!(figures.iter().map(|(figure, span, _)| (matches!(figure, Figure::Bar(_)), *span)).collect::<Vec<_>>(), [(true, at(2, 1)), (false, at(4, 3)), (false, at(7, 6))]);
    assert_eq!(figures[0].0, Figure::Bar(0.3));
    assert!(matches!(&figures[2].0, Figure::Picture { file: "out/fit.png", at: NOW, .. }));
}

/// A done one has a check mark, a failed one is red and says so, and one not written for 15 minutes is dim with how long ago,
/// its figure too; a failed one that is old stays red.
#[test]
fn a_widget_says_how_its_job_ended_and_how_old_it_is() {
    let line = |state, secs| {
        let body = body(vec![group("alpha", None, vec![Widget { state, at: NOW - secs, ..progress(3.0, 10.0) }])]);
        let line = body.lines((100, 3), NOW, |_| None).remove(1);
        let ink = line.spans[3].style.fg.unwrap();
        (text(&[line])[0].split("of 10").nth(1).unwrap().to_string(), ink, body.figures((100, 3), NOW)[0].2)
    };
    use WidgetState::{Done, Failed};
    let (runs, dim, failed) = ((0x3B, 0x8E, 0xEA), (0x50, 0x56, 0x5E), (0xF1, 0x4C, 0x4C));
    assert_eq!(line(None, 15 * 60 - 1), (String::new(), Color::White, runs));
    assert_eq!(line(None, 15 * 60), ("  15m ago".into(), Color::DarkGray, dim));
    assert_eq!(line(None, 3 * 3600 + 5), ("  3h ago".into(), Color::DarkGray, dim));
    assert_eq!(line(Some(Done), 0), ("  ✓ done".into(), Color::White, runs));
    assert_eq!(line(Some(Done), 3600), ("  ✓ done  1h ago".into(), Color::DarkGray, dim));
    assert_eq!(line(Some(Failed), 0), ("  failed".into(), Color::LightRed, failed));
    let (words, ink, _) = line(Some(Failed), 3600);
    assert_eq!((words.as_str(), ink), ("  failed  1h ago", Color::Red));
}

/// With no widget anywhere there is one sentence and the line that sets one.
#[test]
fn with_no_widget_the_drawer_says_how_one_is_set() {
    let lines = shown(&body(Vec::new()), 120, 8);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("No session has a widget") && lines[1].contains("sot-fe widget progress 3 10 --label epoch"), "{lines:?}");
}

/// A narrow drawer leaves the figures out, with one row for each widget, and keeps the words; every line is within it.
#[test]
fn a_narrow_drawer_shows_words_within_its_width() {
    let long = Widget { label: "é".repeat(60), ..progress(3.0, 10.0) };
    let body = body(vec![group(&"s".repeat(80), Some("box-b"), vec![long, image()])]);
    for width in 1..60 {
        assert!(shown(&body, width, 4).iter().all(|line| line.width() <= width), "{width}");
        assert!(body.figures((width, 4), NOW).iter().all(|(_, span, _)| span.x + span.w <= width), "{width}");
    }
    assert!(body.figures((34, 4), NOW).is_empty());
    let narrow = shown(&body, 34, 4);
    assert!(narrow[1].ends_with("3 of 10") && narrow[2].ends_with("out/fit.png") && narrow[3].is_empty(), "{narrow:?}");
    let wide = body.figures((60, 9), NOW);
    assert_eq!(wide.iter().map(|(_, span, _)| (span.w, span.h)).collect::<Vec<_>>(), [(23, 1), (23, 6)]);
}

/// A picture that cannot be shown says why beside its file's name.
#[test]
fn a_picture_that_cannot_be_shown_says_why() {
    let body = body(vec![group("alpha", None, vec![image()])]);
    let lines = text(&body.lines((120, 8), NOW, |key| (key.1 == "fit").then_some("cannot be read")));
    assert_eq!(lines[1], format!("  fit{}out/fit.png cannot be read", " ".repeat(23)), "in the picture's place");
}

/// The bar holds what of the whole is done, whatever the numbers; the words are the numbers.
#[test]
fn a_bar_stays_within_its_whole_and_numbers_read_short() {
    for (value, of, part, words) in [
        (3.0, 10.0, 0.3, "3 of 10"), (12.0, 10.0, 1.0, "12 of 10"), (-1.0, 10.0, 0.0, "-1 of 10"), (1.0, 0.0, 0.0, "1 of 0"),
        (0.1 + 0.2, 1.0, 0.1 + 0.2, "0.3 of 1"), (123456.7, 1e6, 0.1234567, "123457 of 1000000"),
    ] {
        let body = body(vec![group("alpha", None, vec![progress(value, of)])]);
        assert_eq!(body.figures((100, 4), NOW)[0].0, Figure::Bar(part));
        assert!(shown(&body, 100, 4)[1].ends_with(&format!("  {words}")), "{words}: {:?}", shown(&body, 100, 4));
    }
    for (n, text) in [(0.0, "0"), (0.80, "0.8"), (0.000012345, "1.234e-5"), (1.5e12, "1.500e12"), (-2.25, "-2.25"), (999999999.0, "999999999")] {
        assert_eq!(number(n), text);
    }
    let empty = body(vec![group("alpha", None, vec![series(&[])])]);
    assert!(shown(&empty, 100, 4)[1].ends_with("no numbers yet"));
}

fn mark(body: &Body) -> (String, String) {
    body.marked().map(|(key, widget)| (key.1.clone(), widget.name.clone())).expect("a marked widget")
}

/// The mark goes from widget to widget across sessions and stops at the ends; it stays on its widget when the list changes
/// around it, and goes to the one in its place when it is gone.
#[test]
fn the_mark_goes_from_widget_to_widget_and_stays_on_its_own() {
    let (alpha, beta) = (|| group("alpha", None, vec![value("a1"), value("a2")]), || group("beta", None, vec![value("b1")]));
    let at = |session: &str, name: &str| (session.to_string(), name.to_string());
    let mut body = body(vec![alpha(), beta()]);
    let mut seen = vec![mark(&body)];
    for down in [true, true, true, false, false, false] {
        body.step(down, (80, 10));
        seen.push(mark(&body));
    }
    assert_eq!(seen, [at("alpha", "a1"), at("alpha", "a2"), at("beta", "b1"), at("beta", "b1"), at("alpha", "a2"), at("alpha", "a1"), at("alpha", "a1")]);
    body.step(true, (80, 10));
    body.refresh(vec![beta(), alpha()]);
    assert_eq!(mark(&body), at("alpha", "a2"), "the sessions changed places");
    body.refresh(vec![beta(), group("alpha", None, vec![value("a1")])]);
    assert_eq!(mark(&body), at("alpha", "a1"), "its widget is gone and it was the last");
    body.refresh(Vec::new());
    assert!(body.marked().is_none());
    body.step(true, (80, 10));
    body.refresh(vec![alpha()]);
    assert_eq!(mark(&body), at("alpha", "a1"));
}

/// The marked widget is whole in view after each step, with its session's line above the first; a scroll stops at the list's ends
/// and leaves the mark; a figure cut by the scroll keeps its place.
#[test]
fn the_marked_widget_is_in_view_and_the_scroll_stops_at_the_ends() {
    let mut body = body((0..4).map(|n| group(&format!("s{n}"), None, vec![image(), value("v")])).collect());
    let height = 7;
    for down in [true, true, true, true, true, true, true, true, false, false, false, false, false, false, false] {
        body.step(down, (80, height));
        let span = body.mark_span((80, height)).expect("the mark is in view");
        assert!(span.y >= 0 && span.y + span.h as i64 <= height as i64, "{down}: {span:?}");
    }
    assert_eq!(shown(&body, 80, height)[0], "s0", "the first widget's session is named");
    body.scroll(1000, (80, height));
    assert_eq!(shown(&body, 80, height)[height - 1].trim_start(), format!("v{}fitting nm", " ".repeat(21)), "{:?}", shown(&body, 80, height));
    assert!(body.mark_span((80, height)).is_none() && mark(&body).0 == "s0", "the mark stayed");
    body.scroll(-6, (80, height));
    let cut: Vec<_> = body.figures((80, height), NOW).iter().map(|(_, span, _)| (span.y, span.h)).collect();
    assert_eq!(cut, [(-2, 6), (6, 6)], "one begins above the drawer and one ends below it");
    body.scroll(-1000, (80, height));
    assert_eq!(shown(&body, 80, height)[0], "s0");
    body.scroll(5, (80, 1000));
    assert_eq!(shown(&body, 80, 40)[0], "s0", "a drawer taller than the list does not scroll");
}
