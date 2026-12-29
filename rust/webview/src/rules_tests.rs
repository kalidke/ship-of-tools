//! The rules every view keeps: the granted origin, the page's place and WebView2's arguments.

use super::{browser_args, keep_fragment, left_by_title, Left, Loads, Origin, Repeats};
use crate::{Arrow, Chord, ChordKey};

#[test]
fn admits_only_the_granted_origin() {
    let granted = Origin::of("http://127.0.0.1:1236/p/abc/index.html").expect("an http origin");
    for same in ["http://127.0.0.1:1236/", "http://127.0.0.1:1236/p/other?q=1#frag", "HTTP://127.0.0.1:1236/x"] {
        assert!(granted.admits(same), "{same} is the granted origin");
    }
    for other in [
        "https://127.0.0.1:1236/",
        "http://127.0.0.1:1237/",
        "http://127.0.0.1/",
        "http://localhost:1236/",
        "http://127.0.0.1.example:1236/",
        "http://127.0.0.1:1236@elsewhere/",
        "http://user:pw@elsewhere:1236/",
        "file:///etc/hosts",
        "data:text/html,x",
        "not a url",
    ] {
        assert!(!granted.admits(other), "{other} is not the granted origin");
    }
    assert!(Origin::of("file:///etc/hosts").is_none(), "a file has no origin to grant");
    // A default port is the same origin spelled either way.
    assert!(Origin::of("http://localhost/").expect("origin").admits("http://localhost:80/x"));
}

#[test]
fn a_new_url_keeps_the_current_fragment() {
    let here = "http://127.0.0.1:1236/n1/log/a.html#/session/7";
    // the same page of the same site, though the daemon's port moved: the place stays
    assert_eq!(keep_fragment(here, "http://127.0.0.1:1300/n1/log/a.html"), "http://127.0.0.1:1300/n1/log/a.html#/session/7");
    assert_eq!(keep_fragment(here, "http://127.0.0.1:1300/n2/log/a.html"), "http://127.0.0.1:1300/n2/log/a.html#/session/7");
    // another page does not take the first one's place
    assert_eq!(keep_fragment(here, "http://127.0.0.1:1300/n1/log/b.html"), "http://127.0.0.1:1300/n1/log/b.html");
    // A fragment the new URL carries is the new URL's own; a page with none keeps none.
    assert_eq!(keep_fragment(here, "http://127.0.0.1:1300/n1/log/a.html#top"), "http://127.0.0.1:1300/n1/log/a.html#top");
    assert_eq!(keep_fragment("http://127.0.0.1:1236/n1/", "http://127.0.0.1:1300/n1/"), "http://127.0.0.1:1300/n1/");
    // What is not a URL is passed on as given.
    assert_eq!(keep_fragment("not a url", "http://127.0.0.1:1300/"), "http://127.0.0.1:1300/");
}

/// A chord left to the page is the page's at each press, with its repeats; Escape is once for each title, and its repeats are no one's. A chord
/// the title does not name is not the page's.
#[test]
fn the_page_gets_one_escape_for_each_title_and_every_press_of_another_chord() {
    let chord = |ctrl, key| Chord { ctrl, alt: false, shift: false, super_: false, key };
    let (escape, down, up) = (chord(false, ChordKey::Escape), chord(true, ChordKey::Arrow(Arrow::Down)), chord(true, ChordKey::Arrow(Arrow::Up)));
    let by_title: crate::ByTitle = [("queue", vec![down]), ("queue.page", vec![escape])].map(|(name, chords)| (name.to_string(), chords)).into();
    let mut left = Left::default();
    assert_eq!((left.gives(&escape), left.gives(&down)), (None, None), "before any title");
    for (title, escapes) in [("P (keys: queue queue.page)", Some(Repeats::NoOnes)), ("P (keys: queue)", None), ("P (keys: queue queue.page)", Some(Repeats::NoOnes))] {
        left.titled(&by_title, title);
        assert_eq!([escape, down, up, escape, down].map(|c| left.gives(&c)), [escapes, Some(Repeats::ThePages), None, None, Some(Repeats::ThePages)], "{title}");
    }
    assert!(left.names(&escape), "it is named still");
}

/// What the engine and the window do to a view's loads, in order, and which failures end the view. The view is built on an address, so
/// each case begins with one load asked for.
#[test]
fn a_load_that_a_later_one_overtook_ends_no_view_and_the_last_one_that_fails_does() {
    #[derive(Debug)]
    enum Step {
        Asked,
        Began(u64),
        Stands,
        /// The load failed, and whether that ends the view.
        Failed(u64, bool),
    }
    use Step::{Asked, Began, Failed, Stands};
    for (what, steps) in [
        ("a load that fails with nothing after it", vec![Began(1), Failed(1, true)]),
        ("overtaken, the second begun first, as documented", vec![Began(1), Asked, Began(2), Failed(1, false), Stands]),
        ("overtaken, the first ended before the second begins", vec![Began(1), Asked, Failed(1, false), Began(2), Stands]),
        ("overtaken before the engine told of the first", vec![Asked, Began(1), Failed(1, false), Began(2), Stands]),
        ("overtaken twice at once", vec![Asked, Asked, Began(1), Failed(1, false), Began(2), Failed(2, false), Began(3), Stands]),
        ("overtaken by the page's own", vec![Began(1), Began(2), Failed(1, false), Stands]),
        ("the later one aborted, the earlier going on", vec![Began(1), Asked, Began(2), Failed(2, false), Stands]),
        ("the server goes away: the last one tells it", vec![Began(1), Asked, Began(2), Failed(1, false), Failed(2, true)]),
        ("a redirect is the same load", vec![Began(1), Began(1), Failed(1, true)]),
        ("a redirect is not the load asked for since", vec![Began(1), Asked, Began(1), Failed(1, false), Began(2), Stands]),
        ("a move inside a page still loading, which then breaks off", vec![Began(1), Asked, Stands, Failed(1, true)]),
        ("a load after a move inside the page", vec![Began(1), Stands, Asked, Stands, Asked, Began(2), Failed(2, true)]),
        ("a load after one the engine never ended", vec![Began(1), Asked, Began(2), Stands, Asked, Began(3), Failed(3, true)]),
    ] {
        let mut loads = Loads::default();
        loads.asked();
        for step in &steps {
            match step {
                Asked => loads.asked(),
                Began(id) => loads.began(*id),
                Stands => loads.stands(),
                Failed(id, ends) => assert_eq!(loads.failed(*id), *ends, "{what}: load {id} of {steps:?}"),
            }
        }
    }
}

#[test]
fn browser_args_keep_wry_default_and_keep_the_page_on_this_computer() {
    let args = browser_args();
    // wry 0.58.2 (`src/webview2/mod.rs`, the default of `additional_browser_args`): a given set replaces it.
    assert!(args.starts_with("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection "), "{args}");
    // the dead proxy; link-local addresses no longer bypass it; WebRTC is held to proxied UDP
    assert!(args.contains(" --proxy-server=http://127.0.0.1:9 --proxy-bypass-list=<-loopback>;127.0.0.1 "), "{args}");
    assert!(args.ends_with(" --webrtc-ip-handling-policy=disable_non_proxied_udp"), "{args}");
}

/// A title leaves its page the chords of the names in its ending, `(keys: ...)` or the older `(arrows: ...)`, and any other title none.
#[test]
fn a_title_names_the_chords_it_leaves_to_its_page() {
    let chord = |key| Chord { ctrl: true, alt: false, shift: false, super_: false, key };
    let (up, down, left, right) = (chord(ChordKey::Arrow(Arrow::Up)), chord(ChordKey::Arrow(Arrow::Down)), chord(ChordKey::Arrow(Arrow::Left)), chord(ChordKey::Arrow(Arrow::Right)));
    let (tasks, moved) = (chord(ChordKey::Char('t')), Chord { shift: true, ..up });
    let by_title: crate::ByTitle = [("overview", vec![tasks]), ("queue", vec![down, moved]), ("queue.page", vec![left]), ("mute", vec![]),
        ("up", vec![up]), ("down", vec![down]), ("left", vec![left]), ("right", vec![right])].map(|(name, chords)| (name.to_string(), chords)).into();
    for (title, leaves) in [
        ("Projects (keys: overview)", vec![tasks]),
        ("Projects (keys: overview queue)", vec![tasks, down, moved]),
        ("Projects (keys: overview queue queue.page)", vec![tasks, down, moved, left]),
        ("Projects (keys: queue)", vec![down, moved]),
        ("Projects (keys: queue queue.page)", vec![down, moved, left]),
        ("Projects (keys: mute queue.page)", vec![left]),
        // an older page's
        ("Projects (arrows: up down right)", vec![up, down, right]),
        ("Projects (arrows: up down left right)", vec![up, down, left, right]),
        ("Projects (arrows: right left)", vec![right, left]),
        ("A (b) (arrows: left) (arrows: up)", vec![up]),
        ("A (b) (arrows: left) (keys: queue.page)", vec![left]),
        // anything else leaves none
        ("", vec![]),
        ("Projects", vec![]),
        ("Projects (keys: )", vec![]),
        ("Projects (keys: overview, queue)", vec![]),
        ("Projects (keys: overview elsewhere)", vec![]),
        ("Projects (keys: Queue)", vec![]),
        ("Projects (keys: queue) and more", vec![]),
        ("Projects (keys: queue", vec![]),
        ("Projects(keys: queue)", vec![]),
        ("Projects (queue)", vec![]),
        ("Projects (arrows: )", vec![]),
        ("Projects (arrows:)", vec![]),
        ("Projects (arrows: up, down)", vec![]),
        ("Projects (arrows: up  down)", vec![]),
        ("Projects (arrows: up down )", vec![]),
        ("Projects (arrows: up sideways)", vec![]),
        ("Projects (arrows: Up)", vec![]),
        ("Projects (arrows: up) ", vec![]),
        ("Projects (arrows: up) and more", vec![]),
        ("Projects (arrows: up", vec![]),
        ("Projects(arrows: up)", vec![]),
    ] {
        assert_eq!(left_by_title(&by_title, title), leaves, "{title:?}");
        assert!(left_by_title(&Vec::new(), title).is_empty(), "{title:?}, a page that is given none");
    }
    // an entry of the names as they stand, and of no others
    let own = [by_title, vec![("queue queue.page".to_string(), vec![up])]].concat();
    for (names, leaves) in [("queue queue.page", vec![up]), ("overview queue queue.page", vec![tasks, down, moved, left]), ("queue.page queue", vec![left, down, moved]), ("queue", vec![down, moved])] {
        assert_eq!(left_by_title(&own, &format!("Projects (keys: {names})")), leaves, "{names:?}");
    }
}
