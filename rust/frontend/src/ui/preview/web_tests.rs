use super::*;

const URL: &str = "http://127.0.0.1:1236/nonce/a.html";

fn page(path: &str) -> Page {
    Page { host: HUB.into(), path: path.into() }
}

const HUB: &str = "<hub>";
const FAR: &str = "<far>";

/// The answer of a daemon that says how the file stands.
fn answers(owner: &mut PaneWeb, host: &str, url: &str, stands: &str) -> Vec<Effect> {
    owner.on(Event::Granted(host.into(), Ok(Grant { url: url.into(), stands: Some(stands.into()) })))
}

fn granted(owner: &mut PaneWeb, host: &str, url: &str) -> Vec<Effect> {
    answers(owner, host, url, "as it was")
}

fn want(page: Page, generation: u64, row: &str) -> Event {
    Event::Wants(Some(Want { row: (page.host.clone(), row.into()), page, generation }))
}

fn wants(owner: &mut PaneWeb, path: &str, generation: u64) -> Vec<Effect> {
    owner.on(want(page(path), generation, "row"))
}

fn ask(path: &str) -> Effect {
    Effect::Ask(page(path), Vec::new())
}

/// The ask that names the grants of the pages kept beside it.
fn ask_beside(path: &str, keeps: &[&str]) -> Effect {
    Effect::Ask(page(path), keeps.iter().map(|k| k.to_string()).collect())
}

/// The address a daemon grants the page `name` in tests of more than one.
fn url_of(name: &str) -> String {
    format!("http://127.0.0.1:1236/n-{name}/{name}.html")
}

/// The sessions named, each with a page of its name, shown in turn, the last one now: views 1, 2 and on.
fn shown_in_turn(names: &[&str]) -> PaneWeb {
    let mut owner = PaneWeb::new(true);
    for (at, name) in names.iter().enumerate() {
        let _ = owner.on(want(page(name), at as u64 + 1, name));
        let _ = granted(&mut owner, HUB, &url_of(name));
        assert!(owner.shows(), "{name}");
    }
    owner
}

/// A page asked for and granted: the owner shows it.
fn shown(path: &str) -> PaneWeb {
    let mut owner = PaneWeb::new(true);
    let _ = wants(&mut owner, path, 1);
    let _ = granted(&mut owner, HUB, URL);
    owner
}

#[test]
fn a_new_html_file_asks_the_preview_grant_on_its_rows_host() {
    let mut owner = PaneWeb::new(true);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [ask("/p/a.html")]);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "told again every frame, it is asked once");
    assert!(!owner.shows(), "the text shows until the grant is back");
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(1, URL.into())], "its URL builds the view, hidden");
    assert!(owner.shows());
    // another file of the session goes into the same view, whose page stops at once
    assert_eq!(wants(&mut owner, "/p/b.html", 2), [Effect::Front(1), Effect::Blank, ask("/p/b.html")]);
    assert!(!owner.shows(), "the pane does not show a page for another file");
    assert_eq!(granted(&mut owner, HUB, &url_of("b")), [Effect::Navigate(url_of("b"))]);
}

#[test]
fn a_computer_has_at_most_one_open_in_flight() {
    let mut owner = PaneWeb::new(true);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [ask("/p/a.html")]);
    assert_eq!(wants(&mut owner, "/p/b.html", 2), [], "a second file waits for the first's reply");
    assert_eq!(granted(&mut owner, HUB, URL), [ask("/p/b.html")], "the reply was for a file left: the one wanted is asked");
    assert!(!owner.shows());
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(1, URL.into())]);
    assert!(owner.shows());
    assert_eq!(granted(&mut owner, HUB, URL), [], "a reply nobody asked for changes nothing");
}

/// The review's first case: a far computer's ask that is unanswered held back the hub's, and its late reply for another
/// file was shown under the hub's.
#[test]
fn an_unanswered_ask_of_one_computer_does_not_hold_back_another_and_a_reply_is_of_its_own_computer() {
    let mut owner = PaneWeb::new(true);
    let far = |path: &str| Page { host: FAR.into(), path: path.into() };
    assert_eq!(owner.on(want(far("/p/b.html"), 1, "row")), [Effect::Ask(far("/p/b.html"), Vec::new())]);
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [ask("/p/a.html")], "the hub is asked while the far computer has not answered");
    // the far computer answers late, for the file the pane has left: dropped, and the far computer's ask is over
    assert_eq!(granted(&mut owner, FAR, "http://127.0.0.1:1236/far/b.html"), []);
    assert!(!owner.shows(), "the far computer's page is not shown under the hub's file");
    // a reply from a computer that was asked nothing is not the hub's answer
    assert_eq!(granted(&mut owner, "<third>", "http://127.0.0.1:1236/third/c.html"), []);
    assert!(!owner.shows());
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(1, URL.into())]);
    assert!(owner.shows());
}

/// The review's second case: on one computer a replayed ask of another file was shown as the file now wanted. The link's
/// end loses the asks it carried, and nothing is asked until it is back, so no ask can outlive its connection.
#[test]
fn a_lost_link_loses_its_asks_and_nothing_is_asked_until_it_is_back() {
    let mut owner = PaneWeb::new(true);
    assert_eq!(wants(&mut owner, "/p/b.html", 1), [ask("/p/b.html")]);
    assert_eq!(owner.on(Event::Lost("<other>".into())), [], "another computer's link changes nothing here");
    assert_eq!(owner.on(Event::Lost(HUB.into())), []);
    assert_eq!(wants(&mut owner, "/p/c.html", 2), [], "nothing is asked of a computer whose link is down");
    assert_eq!(owner.on(Event::Reconnected(HUB.into())), [ask("/p/c.html")], "the file now wanted is asked, and it alone");
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(1, URL.into())]);
    assert!(owner.shows());
}

#[test]
fn a_refused_page_falls_back_to_the_text_preview_with_its_words() {
    let mut owner = PaneWeb::new(true);
    let _ = wants(&mut owner, "/p/a.html", 1);
    assert_eq!(owner.on(Event::Granted(HUB.into(), Err("root_relative_links".into()))), [Effect::Say("root_relative_links".into())]);
    assert!(!owner.shows());
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "a refused page is not asked again every frame");
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [ask("/p/a.html")], "a change of the file asks again");
}

/// A file installed again is asked for again, and its page loads again where the daemon says the file stands otherwise: the page shown
/// stays until the new one has come. The same file installed again, as after a link came back, loads nothing.
#[test]
fn a_change_of_the_file_reloads_the_page() {
    let mut owner = shown("/p/a.html");
    assert_eq!(wants(&mut owner, "/p/a.html", 1), []);
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [ask("/p/a.html")]);
    assert_eq!(answers(&mut owner, HUB, URL, "changed"), [Effect::Navigate(URL.into())]);
    assert!(owner.shows());
    assert_eq!(wants(&mut owner, "/p/a.html", 3), [ask("/p/a.html")]);
    assert_eq!(answers(&mut owner, HUB, URL, "changed"), []);
    // a change while the ask is out is asked for once more
    assert_eq!(wants(&mut owner, "/p/a.html", 4), [ask("/p/a.html")]);
    assert_eq!(wants(&mut owner, "/p/a.html", 5), []);
    assert_eq!(answers(&mut owner, HUB, URL, "changed"), [ask("/p/a.html")]);
    assert_eq!(answers(&mut owner, HUB, URL, "again"), [Effect::Navigate(URL.into())]);
}

/// The page stands as the person left it: shown from the frame that wants it, with nothing loaded, once the daemon says its file and its
/// address are as they were; and the ask is made once.
#[test]
fn a_return_shows_the_page_that_was_kept_and_loads_nothing() {
    let mut owner = shown("/p/a.html");
    assert_eq!(owner.on(Event::Wants(None)), [], "the page is kept: the frame hides it");
    assert!(!owner.shows() && !owner.coming(), "a row with no html file shows no page");
    assert_eq!(wants(&mut owner, "/p/a.html", 3), [Effect::Front(1), ask("/p/a.html")]);
    assert!(owner.shows(), "before the daemon has answered");
    assert_eq!(wants(&mut owner, "/p/a.html", 3), []);
    assert_eq!(granted(&mut owner, HUB, URL), []);
    assert_eq!(wants(&mut owner, "/p/a.html", 3), []);
    assert!(owner.shows());
}

/// A page kept whose file has changed, or that a restarted daemon grants another address, is emptied at the daemon's answer and loads
/// again: nothing of the old form is drawn after that. One the daemon refuses now leaves the text with the words.
#[test]
fn a_return_to_a_page_that_is_another_now_loads_it_again() {
    for (url, stands) in [(URL, "changed"), ("http://127.0.0.1:1236/other/a.html", "as it was")] {
        let mut owner = shown("/p/a.html");
        let _ = owner.on(Event::Wants(None));
        let _ = wants(&mut owner, "/p/a.html", 3);
        assert_eq!(answers(&mut owner, HUB, url, stands), [Effect::Blank, Effect::Navigate(url.into())], "{url} {stands}");
        assert!(owner.shows());
    }
    let mut owner = shown("/p/a.html");
    let _ = owner.on(Event::Wants(None));
    let _ = wants(&mut owner, "/p/a.html", 3);
    assert_eq!(owner.on(Event::Granted(HUB.into(), Err("no such path".into()))), [Effect::End(1), Effect::Say("no such path".into())]);
    assert!(!owner.shows());
    // the answer for a page left meanwhile changes nothing, and the next return asks anew
    let mut owner = shown("/p/a.html");
    let _ = owner.on(Event::Wants(None));
    let _ = wants(&mut owner, "/p/a.html", 3);
    let _ = owner.on(Event::Wants(None));
    assert_eq!(answers(&mut owner, HUB, URL, "changed"), []);
    assert_eq!(wants(&mut owner, "/p/a.html", 4), [Effect::Front(1), ask("/p/a.html")]);
    assert_eq!(answers(&mut owner, HUB, URL, "changed"), [Effect::Blank, Effect::Navigate(URL.into())]);
}

/// The pages of four sessions are kept, the shown one among them; a fifth session's ends the one shown longest ago with its view and has a
/// view of its own, so nothing of another session's page is in it, and the daemon is told at each ask which of its grants the other sessions still use.
#[test]
fn the_window_keeps_the_pages_of_the_last_four_sessions_and_a_fifth_ends_the_one_shown_longest_ago() {
    let mut owner = shown_in_turn(&["a", "b", "c", "d"]);
    let back = |owner: &mut PaneWeb, name: &str, generation: u64| owner.on(want(page(name), generation, name));
    assert_eq!(back(&mut owner, "a", 11), [Effect::Front(1), ask_beside("a", &["n-b", "n-c", "n-d"])], "a return makes it the last shown");
    assert_eq!(granted(&mut owner, HUB, &url_of("a")), []);
    assert_eq!(back(&mut owner, "e", 12), [ask_beside("e", &["n-b", "n-c", "n-d", "n-a"])], "none ends before the new page may come");
    assert_eq!(granted(&mut owner, HUB, &url_of("e")), [Effect::End(2), Effect::Build(5, url_of("e"))], "the view goes with its page");
    for (generation, name) in [(13, "c"), (14, "d"), (15, "a")] {
        let _ = back(&mut owner, name, generation);
        assert!(owner.shows(), "{name} was kept");
        assert_eq!(granted(&mut owner, HUB, &url_of(name)), [], "{name}");
    }
    assert_eq!(back(&mut owner, "b", 16), [ask_beside("b", &["n-e", "n-c", "n-d", "n-a"])]);
    assert!(owner.coming(), "the one that ended is loaded anew");
    // a session whose page is refused has none, and its view goes
    let _ = back(&mut owner, "d", 17);
    let _ = owner.on(Event::Granted(HUB.into(), Err("no".into())));
    assert_eq!(owner.on(Event::Granted(HUB.into(), Err("no".into()))), [Effect::End(4), Effect::Say("no".into())]);
    let _ = back(&mut owner, "b", 18);
    assert_eq!(granted(&mut owner, HUB, &url_of("b")), [Effect::Build(6, url_of("b"))]);
}

/// A walk through the page files of one session's tree stays in that session's own view: no other session's page ends by it, and the page
/// left last is not kept.
#[test]
fn a_walk_through_one_sessions_pages_ends_no_other_sessions_page() {
    let mut owner = shown_in_turn(&["a", "b", "c"]);
    let shows = |owner: &mut PaneWeb, generation: u64, name: &str, row: &str| {
        let _ = owner.on(want(page(name), generation, row));
        let at_once = owner.shows();
        let _ = granted(owner, HUB, &url_of(name));
        assert!(owner.shows(), "{name}");
        at_once
    };
    for (generation, name) in [(11, "d"), (12, "e"), (13, "f")] {
        assert!(!shows(&mut owner, generation, name, "walked"), "{name} is loaded");
    }
    for (generation, name) in [(21, "a"), (22, "b"), (23, "c")] {
        assert!(shows(&mut owner, generation, name, name), "the walk ended {name}");
    }
    assert!(!shows(&mut owner, 31, "e", "walked"), "a page the walk has left");
}

/// A closed session ends its page, and no other's, also where another session shows the same file.
#[test]
fn a_closed_session_ends_its_page() {
    let mut owner = PaneWeb::new(true);
    for (generation, row) in [(1, "one"), (2, "two")] {
        let _ = owner.on(want(page("a"), generation, row));
        assert_eq!(granted(&mut owner, HUB, &url_of("a")), [Effect::Build(generation, url_of("a"))]);
    }
    assert_eq!(owner.on(Event::Closed(("<far>".into(), "one".into()))), [], "a session of that name on another computer");
    assert_eq!(owner.on(Event::Closed((HUB.into(), "one".into()))), [Effect::End(1)]);
    assert!(owner.shows());
    assert_eq!(owner.on(Event::Closed((HUB.into(), "two".into()))), [Effect::End(2)]);
    assert!(!owner.shows());
}

/// A daemon that does not say how a file stands ends a page's address at its next grant: the window keeps none of its pages for a
/// return, as before pages were kept.
#[test]
fn an_older_daemons_page_is_emptied_as_the_pane_leaves_it() {
    let old = |owner: &mut PaneWeb, name: &str| owner.on(Event::Granted(HUB.into(), Ok(Grant { url: url_of(name), stands: None })));
    let mut owner = PaneWeb::new(true);
    let _ = wants(&mut owner, "a", 1);
    assert_eq!(old(&mut owner, "a"), [Effect::Build(1, url_of("a"))]);
    assert_eq!(wants(&mut owner, "a", 2), [ask("a")], "installed again");
    assert_eq!(old(&mut owner, "a"), [Effect::Navigate(url_of("a"))], "it may have changed, so it loads again");
    assert_eq!(owner.on(want(page("b"), 3, "other")), [Effect::Blank, ask("b")]);
    assert_eq!(old(&mut owner, "b"), [Effect::Build(2, url_of("b"))]);
    assert_eq!(owner.on(Event::Wants(None)), [Effect::Blank]);
    assert_eq!(owner.on(want(page("b"), 4, "other")), [Effect::Front(2), ask("b")]);
    assert!(owner.coming());
}

/// The pane holds a file shown as a page from the frame that wants it: its text is not drawn while the page is asked and
/// loaded, and is again wherever no page can come.
#[test]
fn the_page_is_coming_from_the_frame_that_wants_it_until_it_is_granted_or_cannot_come() {
    let mut owner = PaneWeb::new(true);
    assert!(!owner.coming(), "no file wanted");
    let _ = wants(&mut owner, "/p/a.html", 1);
    assert!(owner.coming() && !owner.shows(), "asked: the page is on its way and the text is not drawn");
    let _ = granted(&mut owner, HUB, URL);
    assert!(!owner.coming() && owner.shows(), "granted: the page is the pane's");
    let _ = wants(&mut owner, "/p/b.html", 2);
    assert!(owner.coming() && !owner.shows(), "it holds neither the page as it was nor the text");
    // where no page can come the text shows: refused, its view ended, the link down
    let _ = owner.on(Event::Granted(HUB.into(), Err("root_relative_links".into())));
    assert!(!owner.coming(), "refused");
    let mut owner = shown("/p/a.html");
    let _ = owner.on(Event::Gone(1, "the page did not load".into()));
    assert!(!owner.coming(), "the view ended");
    let mut owner = PaneWeb::new(true);
    let _ = owner.on(Event::Lost(HUB.into()));
    let _ = wants(&mut owner, "/p/a.html", 1);
    assert!(!owner.coming(), "the link is down: nothing is asked, so no page is coming");
    assert!(!PaneWeb::new(false).coming(), "no view can be made");
}

/// Why the text shows in place of the page: the daemon's own words, the view's at its end, the link; none while the page
/// shows, is on its way or is not wanted, and a changed file keeps the words of its refusal until it is answered.
#[test]
fn the_text_in_place_of_a_page_has_its_reason() {
    let mut owner = PaneWeb::new(true);
    assert_eq!(owner.why_text(), None, "no file wanted");
    let _ = wants(&mut owner, "/p/a.html", 1);
    assert_eq!(owner.why_text(), None, "on its way");
    let _ = owner.on(Event::Granted(HUB.into(), Err("a link starts with /".into())));
    assert_eq!(owner.why_text(), Some("a link starts with /"));
    let _ = wants(&mut owner, "/p/a.html", 2);
    assert_eq!(owner.why_text(), Some("a link starts with /"), "asked again: its text still shows");
    let _ = granted(&mut owner, HUB, URL);
    assert_eq!(owner.why_text(), None, "shown");
    let _ = owner.on(Event::Gone(1, "the helper ended".into()));
    assert_eq!(owner.why_text(), Some("the helper ended"));
    let _ = owner.on(Event::Lost(HUB.into()));
    let _ = wants(&mut owner, "/p/b.html", 3);
    assert_eq!(owner.why_text(), Some("the link to its computer is down"));
    let mut owner = PaneWeb::new(true);
    owner.set_bound(Duration::ZERO);
    let _ = wants(&mut owner, "/p/a.html", 1);
    owner.tick(Instant::now());
    assert_eq!(owner.why_text(), Some("its computer has not answered for the page yet"));
}

/// A page file the daemon refused keeps showing its text while the changed file's page is asked again: only a grant replaces
/// the text, and a second refusal leaves it as it is.
#[test]
fn a_refused_page_that_changes_keeps_its_text_while_it_is_asked_again() {
    let mut owner = PaneWeb::new(true);
    let _ = wants(&mut owner, "/p/a.html", 1);
    let _ = owner.on(Event::Granted(HUB.into(), Err("root_relative_links".into())));
    assert!(!owner.coming(), "refused: the text shows");
    for generation in 2..5 {
        let asked = wants(&mut owner, "/p/a.html", generation);
        assert_eq!(asked.is_empty(), generation > 2, "the change asks again once, and the ask in flight is not repeated: {asked:?}");
        assert!(!owner.coming(), "the file changed (generation {generation}): its text stays while the page is asked again");
    }
    // the file changed again while the ask was out, so it is asked once more
    assert_eq!(owner.on(Event::Granted(HUB.into(), Err("root_relative_links".into()))), [Effect::Say("root_relative_links".into()), ask("/p/a.html")]);
    assert!(!owner.coming() && !owner.shows(), "refused again: the text, as it was");
    let _ = owner.on(Event::Granted(HUB.into(), Err("root_relative_links".into())));
    assert_eq!(wants(&mut owner, "/p/a.html", 4), [], "refused for the generation now wanted: not asked again every frame");
    // a change that is granted replaces the text with the page
    assert_eq!(wants(&mut owner, "/p/a.html", 5), [ask("/p/a.html")]);
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(1, URL.into())]);
    assert!(owner.shows() && !owner.coming());
}

/// The wait for a page has an end: a daemon that answers pings and never answers the ask leaves no page file blank for longer
/// than the bound, and the page still takes the pane when its answer comes.
#[test]
fn a_page_not_granted_within_the_bound_leaves_its_text_and_a_late_grant_still_shows_the_page() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut owner = PaneWeb::new(true);
    owner.set_bound(Duration::from_millis(2000));
    assert_eq!(owner.due(), None, "nothing wanted: no frame owed");
    let _ = wants(&mut owner, "/p/a.html", 1);
    owner.tick(at(100));
    assert!(owner.coming());
    assert_eq!(owner.due(), Some(at(2100)), "the bound counts from the frame that first saw the page wanted");
    owner.tick(at(2099));
    assert!(owner.coming(), "inside the bound");
    owner.tick(at(2100));
    assert!(!owner.coming() && !owner.shows(), "past the bound the file's text shows");
    assert_eq!(owner.due(), None, "no frame is owed once it has");
    owner.tick(at(5000));
    assert!(!owner.coming());
    // the file changing while it waits does not start the wait again
    let _ = wants(&mut owner, "/p/a.html", 2);
    owner.tick(at(5100));
    assert!(!owner.coming(), "the same page, still waited out");
    // the late answer replaces the text
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(1, URL.into()), ask("/p/a.html")], "and the change since is asked for");
    assert_eq!(granted(&mut owner, HUB, URL), []);
    owner.tick(at(5200));
    assert!(owner.shows() && !owner.coming());
    // a page that loads again has its whole bound
    owner.tick(at(5300));
    let _ = wants(&mut owner, "/p/b.html", 3);
    let _ = granted(&mut owner, HUB, &url_of("b"));
    let _ = wants(&mut owner, "/p/a.html", 4);
    owner.tick(at(5400));
    assert!(owner.coming(), "a page asked again after it was shown is waited for afresh");
    assert_eq!(owner.due(), Some(at(7400)));
}

/// A second page file wanted behind an ask that was never answered is not sent (one ask runs per computer), and has its own
/// bound from the frame that wanted it.
#[test]
fn a_second_page_file_behind_an_unanswered_ask_has_its_own_bound() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut owner = PaneWeb::new(true);
    owner.set_bound(Duration::from_millis(2000));
    let _ = wants(&mut owner, "/p/a.html", 1);
    owner.tick(at(0));
    owner.tick(at(1500));
    assert_eq!(wants(&mut owner, "/p/b.html", 2), [], "queued behind the first ask: none is sent");
    owner.tick(at(1500));
    assert!(owner.coming(), "the second file is waited for");
    assert_eq!(owner.due(), Some(at(3500)), "from the frame that wanted it, not the first file's");
    owner.tick(at(3499));
    assert!(owner.coming());
    owner.tick(at(3500));
    assert!(!owner.coming(), "its text shows, with the first ask still out");
    // the first ask's late reply is for a file left: the one wanted is asked, and its grant shows the page
    assert_eq!(granted(&mut owner, HUB, URL), [ask("/p/b.html")]);
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(1, URL.into())]);
    assert!(owner.shows());
}

#[test]
fn no_view_keeps_todays_text_preview() {
    let mut owner = PaneWeb::new(false);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "nothing is asked where no view can be made");
    assert!(!owner.shows());
}

#[test]
fn a_view_that_ends_leaves_the_text_with_its_words_until_the_file_changes() {
    let mut owner = shown("/p/a.html");
    assert_eq!(
        owner.on(Event::Gone(1, "the page did not load".into())),
        [Effect::End(1), Effect::Say("the page did not load".into())],
        "the view that ended is dropped, and the words are the page's"
    );
    assert!(!owner.shows());
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "a view that ended is not started every frame");
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [ask("/p/a.html")]);
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(2, URL.into())], "a new view, the old one having ended");
}

/// The page shown stays through a link's end and its return, and loads again only where the daemon that answers grants another address.
#[test]
fn a_link_that_came_back_leaves_the_page_and_a_restarted_daemon_has_it_load_again() {
    let mut owner = shown("/p/a.html");
    assert_eq!(owner.on(Event::Reconnected("<other>".into())), [], "another computer's link changes nothing");
    assert_eq!(owner.on(Event::Lost(HUB.into())), []);
    assert!(owner.shows());
    assert_eq!(owner.on(Event::Reconnected(HUB.into())), [ask("/p/a.html")]);
    assert_eq!(granted(&mut owner, HUB, URL), [], "the same daemon");
    assert_eq!(owner.on(Event::Reconnected(HUB.into())), [ask("/p/a.html")]);
    let other = "http://127.0.0.1:1236/other/a.html";
    assert_eq!(granted(&mut owner, HUB, other), [Effect::Blank, Effect::Navigate(other.into())], "one that keeps no URL of the last");
}

#[test]
fn a_view_that_ends_behind_the_shown_one_is_dropped_without_words() {
    let mut owner = shown_in_turn(&["a", "b"]);
    assert_eq!(owner.on(Event::Gone(1, "the web process ended".into())), [Effect::End(1)]);
    assert!(owner.shows());
    assert_eq!(owner.on(Event::Gone(1, "again".into())), [], "a view told of once");
    assert_eq!(owner.on(want(page("a"), 4, "a")), [ask_beside("a", &["n-b"])]);
    assert_eq!(granted(&mut owner, HUB, &url_of("a")), [Effect::Build(3, url_of("a"))]);
}
