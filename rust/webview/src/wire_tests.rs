use super::*;
use crate::{Arrow, ChordKey, Event};

fn round_trip<T: Serialize + for<'a> Deserialize<'a> + PartialEq + std::fmt::Debug>(value: T) {
    let line = serde_json::to_string(&value).expect("a line");
    assert!(!line.contains('\n'), "one value is one line: {line}");
    assert_eq!(serde_json::from_str::<T>(&line).expect("parses"), value, "{line}");
}

#[test]
fn every_command_and_event_is_one_json_line_that_reads_back() {
    let bounds = Bounds { x: -4, y: 60, width: 800, height: 500 };
    let chord = Chord { ctrl: true, alt: false, shift: true, super_: false, key: ChordKey::Char('h') };
    for command in [
        Command::Open { parent: 0x40_0001, url: "http://127.0.0.1:1236/#top\nx".into(), bounds, chords: vec![chord], by_title: vec![("queue.page".into(), vec![chord])], named_are_told: true, quiet: true },
        Command::Show,
        Command::Hide,
        Command::Bounds(bounds),
        Command::Zoom(1.5),
        Command::Navigate("http://127.0.0.1:1236/b".into()),
        Command::FocusView,
        Command::FocusParent,
        Command::Ask,
    ] {
        round_trip(command);
    }
    for event in [Event::Chord(2), Event::Named(2), Event::Titled("Widgets\n\u{e9}".into()), Event::Answered { framed: true }, Event::TookKeys, Event::Outside("http://elsewhere/".into()), Event::Gone("it ended".into())] {
        round_trip(event);
    }
    round_trip(Hello { protocol: PROTOCOL, webkit: "2.52.6".into() });
    round_trip(Chord { ctrl: false, alt: true, shift: false, super_: true, key: ChordKey::Arrow(Arrow::Left) });
}
