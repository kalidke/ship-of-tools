//! Tests of the drawer's pictures, with a stand-in for the drawing child: a picture is asked for once for each write of its
//! widget, one at a time, and shows until the next is there.

use super::*;
use crate::ui::preview::image::svg_run::{Job, Outcome};
use crate::ui::preview::image::svg_wire::Ask;
use std::sync::Arc;
use std::sync::mpsc::{channel, Receiver};

const AT: (&str, u64) = ("out/a.png", 5);

/// Pictures whose child answers a file of the byte `!` with a refusal and any other with one pixel of the file's first byte.
fn pictures() -> (Pictures<u8>, Receiver<()>) {
    let (wake, woken) = channel();
    let draw: Draw = Arc::new(|jobs: Vec<Job>, _: &_| {
        jobs.iter().map(|job| match (&job.ask, job.svg[0]) {
            (_, b'!') => Outcome::Refused("it does not decode".into()),
            (Ask::Picture { .. }, byte) => Outcome::Picture { w: 1, h: 1, png: png(byte) },
            (Ask::Fit { .. }, byte) => Outcome::Drawn { w: 1, h: 1, rgba: vec![byte, 0, 0, 255] },
            (ask, _) => Outcome::Refused(format!("{ask:?}")),
        }).collect()
    });
    let wake = std::sync::Mutex::new(wake);
    (Pictures::new(move || drop(wake.lock().unwrap().send(())), draw), woken)
}

fn png(red: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(1, 1, image::Rgba([red, 0, 0, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn key(name: &str) -> WidgetKey {
    (("hub".into(), "alpha".into()), name.into())
}

struct Bench { pictures: Pictures<u8>, woken: Receiver<()>, now: Instant }

impl Bench {
    fn new() -> Self {
        let (pictures, woken) = pictures();
        Bench { pictures, woken, now: Instant::now() }
    }

    fn ask(&mut self, view: &[(&str, (&str, u64))]) -> Option<(String, String)> {
        let view: Vec<_> = view.iter().map(|(name, (file, at))| (key(name), *file, *at)).collect();
        self.pictures.ask(view.iter().map(|(key, file, at)| (key, *file, *at)), self.now).map(|(key, ask)| (key.1, ask))
    }

    fn drawn(&mut self) {
        self.woken.recv_timeout(Duration::from_secs(20)).expect("the child's outcome");
        assert!(self.pictures.drain(|copy| Some(copy.rgba[0]), self.now));
    }

    /// Asks for `name` at `of` and answers with `bytes`.
    fn read(&mut self, name: &str, of: (&str, u64), mime: &str, bytes: &[u8]) {
        let (asked, ask) = self.ask(&[(name, of)]).expect("an ask");
        assert_eq!(asked, name);
        self.pictures.arrived(&ask, Some((mime, bytes.to_vec())), self.now);
        self.drawn();
    }
}

#[test]
fn a_picture_is_asked_for_once_for_each_write_and_one_at_a_time() {
    let mut bench = Bench::new();
    let view = [("a", AT), ("b", ("out/b.svg", 5))];
    let (first, ask) = bench.ask(&view).unwrap();
    assert_eq!(first, "a");
    assert!(Pictures::<u8>::owns(&ask) && !Pictures::<u8>::owns("out/a.png") && !Pictures::<u8>::owns("widget 1"));
    assert_eq!(bench.ask(&view), None, "one is on its way");
    bench.pictures.arrived("\u{0}widget 99", Some(("image/png", vec![1])), bench.now);
    assert_eq!(bench.ask(&view), None, "another ask's reply is not this one's");
    bench.pictures.arrived(&ask, Some(("image/png", vec![7])), bench.now);
    assert_eq!(bench.ask(&view), None, "the child has it");
    bench.drawn();
    assert_eq!(bench.pictures.shown(&key("a")), Some(&7));
    bench.read("b", view[1].1, "image/svg+xml", &[9]);
    assert_eq!(bench.pictures.shown(&key("b")), Some(&9));
    assert_eq!(bench.ask(&view), None, "both are of the last write");
    // The widget is written again: the old picture stands until the new one is there.
    let (_, ask) = bench.ask(&[("a", ("out/a.png", 6))]).expect("a new write");
    assert_eq!(bench.pictures.shown(&key("a")), Some(&7));
    bench.pictures.arrived(&ask, Some(("image/png", vec![8])), bench.now);
    bench.drawn();
    assert_eq!(bench.pictures.shown(&key("a")), Some(&8));
}

#[test]
fn a_picture_that_cannot_be_shown_says_why_and_is_tried_again_later() {
    let mut bench = Bench::new();
    let (_, ask) = bench.ask(&[("a", AT)]).unwrap();
    bench.pictures.arrived(&ask, None, bench.now);
    assert_eq!(bench.pictures.refused(&key("a")), Some("cannot be read"));
    bench.read("b", AT, "image/png", b"!");
    assert_eq!(bench.pictures.refused(&key("b")), Some("cannot be shown"));
    assert_eq!(bench.ask(&[("a", AT), ("b", AT)]), None, "not at once");
    bench.now += AGAIN;
    bench.read("a", AT, "image/png", &[7]);
    assert_eq!((bench.pictures.shown(&key("a")), bench.pictures.refused(&key("a"))), (Some(&7), None));
    // A file caught in the middle of a later write leaves the picture there was.
    bench.read("a", ("out/a.png", 6), "image/png", b"!");
    assert_eq!((bench.pictures.shown(&key("a")), bench.pictures.refused(&key("a"))), (Some(&7), None));
}

#[test]
fn a_picture_on_its_way_from_a_computer_that_has_gone_holds_no_other() {
    let mut bench = Bench::new();
    let (_, ask) = bench.ask(&[("a", AT)]).unwrap();
    bench.pictures.keep(|key| key.1 != "a", |_| true);
    let (next, _) = bench.ask(&[("b", AT)]).expect("the next is asked for");
    assert_eq!(next, "b");
    bench.pictures.arrived(&ask, Some(("image/png", vec![1])), bench.now);
    assert!(bench.pictures.shown(&key("a")).is_none() && bench.pictures.refused(&key("a")).is_none(), "the late reply is nobody's");
    assert_eq!(bench.ask(&[("b", AT)]), None, "b is still on its way");
}

#[test]
fn an_ask_without_an_answer_ends_and_the_next_picture_is_asked_for() {
    let mut bench = Bench::new();
    let view = [("a", AT), ("b", AT)];
    let (_, ask) = bench.ask(&view).unwrap();
    bench.now += AGAIN - Duration::from_millis(1);
    assert_eq!(bench.ask(&view), None, "it may still answer");
    bench.now += Duration::from_millis(1);
    let (next, second) = bench.ask(&view).expect("the next is asked for");
    assert_eq!((next.as_str(), bench.pictures.refused(&key("a"))), ("b", Some("does not answer")));
    bench.pictures.arrived(&ask, Some(("image/png", vec![1])), bench.now);
    assert_eq!(bench.pictures.shown(&key("a")), None, "the late answer is dropped");
    bench.pictures.arrived(&second, Some(("image/png", vec![7])), bench.now);
    bench.now += AGAIN;
    assert_eq!(bench.ask(&view), None, "a file that has come is the child's to end");
    bench.drawn();
    assert_eq!(bench.pictures.shown(&key("b")), Some(&7));
    assert_eq!(bench.ask(&view).expect("again").0, "a");
}

/// Two pictures of a folder that does not answer, first in the list, would take turns for ever: one not tried comes first, then
/// the one refused the longest ago.
#[test]
fn pictures_that_never_come_do_not_keep_the_others_from_their_turn() {
    let mut bench = Bench::new();
    let dead = [("a", AT), ("b", AT)];
    let mut turns = String::new();
    for at in [5, 5, 5, 6, 6, 6, 6] {
        let (name, ask) = bench.ask(&[dead[0], dead[1], ("live", ("out/live.png", at))]).expect("a turn");
        if name == "live" {
            bench.pictures.arrived(&ask, Some(("image/png", vec![at as u8])), bench.now);
            bench.drawn();
        } else {
            bench.now += AGAIN;
        }
        turns += &format!("{name} ");
    }
    assert_eq!((turns.as_str(), bench.pictures.shown(&key("live"))), ("a b live live a b a ", Some(&6)));
}

#[test]
fn pictures_of_no_widget_go_and_past_the_bound_those_out_of_view() {
    let mut bench = Bench::new();
    let names: Vec<String> = (0..HELD + 1).map(|n| format!("p{n}")).collect();
    for name in &names[..HELD] {
        bench.read(name, AT, "image/png", &[1]);
    }
    bench.pictures.keep(|_| true, |_| false);
    assert_eq!(bench.pictures.held.len(), HELD);
    bench.read(&names[HELD], AT, "image/png", &[1]);
    bench.pictures.keep(|_| true, |key| key.1 == "p3");
    assert_eq!(bench.pictures.held.keys().map(|key| key.1.as_str()).collect::<Vec<_>>(), ["p3"]);
    bench.pictures.keep(|_| false, |_| true);
    assert!(bench.pictures.held.is_empty());
}
