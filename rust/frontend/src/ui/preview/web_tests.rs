use super::*;

const URL: &str = "http://127.0.0.1:1236/nonce/a.html";

fn page(path: &str) -> Page {
    Page { host: HUB.into(), path: path.into() }
}

const HUB: &str = "<hub>";
const FAR: &str = "<far>";

fn granted(owner: &mut PaneWeb, host: &str, url: &str) -> Vec<Effect> {
    owner.on(Event::Granted(host.into(), Ok(url.into())))
}

fn wants(owner: &mut PaneWeb, path: &str, generation: u64) -> Vec<Effect> {
    owner.on(Event::Wants(Some((page(path), generation))))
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
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [Effect::Ask(page("/p/a.html"))]);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "told again every frame, it is asked once");
    assert!(!owner.shows(), "the text shows until the grant is back");
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(URL.into())], "its URL builds the view, hidden");
    assert!(owner.shows());
    // another file of the same pane empties the view the page leaves and asks again, and its grant navigates that view
    assert_eq!(wants(&mut owner, "/p/b.html", 2), [Effect::Blank, Effect::Ask(page("/p/b.html"))]);
    assert!(!owner.shows(), "the pane does not show a page for another file");
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Navigate(URL.into())], "no second view is built");
}

#[test]
fn a_computer_has_at_most_one_open_in_flight() {
    let mut owner = PaneWeb::new(true);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [Effect::Ask(page("/p/a.html"))]);
    assert_eq!(wants(&mut owner, "/p/b.html", 2), [], "a second file waits for the first's reply");
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Ask(page("/p/b.html"))], "the reply was for a file left: the one wanted is asked");
    assert!(!owner.shows());
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(URL.into())]);
    assert!(owner.shows());
    assert_eq!(granted(&mut owner, HUB, URL), [], "a reply nobody asked for changes nothing");
}

/// The review's first case: a far computer's ask that is unanswered held back the hub's, and its late reply for another
/// file was shown under the hub's.
#[test]
fn an_unanswered_ask_of_one_computer_does_not_hold_back_another_and_a_reply_is_of_its_own_computer() {
    let mut owner = PaneWeb::new(true);
    let far = |path: &str| Page { host: FAR.into(), path: path.into() };
    assert_eq!(owner.on(Event::Wants(Some((far("/p/b.html"), 1)))), [Effect::Ask(far("/p/b.html"))]);
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [Effect::Ask(page("/p/a.html"))], "the hub is asked while the far computer has not answered");
    // the far computer answers late, for the file the pane has left: dropped, and the far computer's ask is over
    assert_eq!(granted(&mut owner, FAR, "http://127.0.0.1:1236/far/b.html"), []);
    assert!(!owner.shows(), "the far computer's page is not shown under the hub's file");
    // a reply from a computer that was asked nothing is not the hub's answer
    assert_eq!(granted(&mut owner, "<third>", "http://127.0.0.1:1236/third/c.html"), []);
    assert!(!owner.shows());
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(URL.into())]);
    assert!(owner.shows());
}

/// The review's second case: on one computer a replayed ask of another file was shown as the file now wanted. The link's
/// end loses the asks it carried, and nothing is asked until it is back, so no ask can outlive its connection.
#[test]
fn a_lost_link_loses_its_asks_and_nothing_is_asked_until_it_is_back() {
    let mut owner = PaneWeb::new(true);
    assert_eq!(wants(&mut owner, "/p/b.html", 1), [Effect::Ask(page("/p/b.html"))]);
    assert_eq!(owner.on(Event::Lost("<other>".into())), [], "another computer's link changes nothing here");
    assert_eq!(owner.on(Event::Lost(HUB.into())), []);
    assert_eq!(wants(&mut owner, "/p/c.html", 2), [], "nothing is asked of a computer whose link is down");
    assert_eq!(owner.on(Event::Reconnected(HUB.into())), [Effect::Ask(page("/p/c.html"))], "the file now wanted is asked, and it alone");
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(URL.into())]);
    assert!(owner.shows());
}

#[test]
fn a_refused_page_falls_back_to_the_text_preview_with_its_words() {
    let mut owner = PaneWeb::new(true);
    let _ = wants(&mut owner, "/p/a.html", 1);
    assert_eq!(owner.on(Event::Granted(HUB.into(), Err("root_relative_links".into()))), [Effect::Say("root_relative_links".into())]);
    assert!(!owner.shows());
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "a refused page is not asked again every frame");
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [Effect::Ask(page("/p/a.html"))], "a change of the file asks again");
}

#[test]
fn a_change_of_the_file_reloads_the_page() {
    let mut owner = shown("/p/a.html");
    assert_eq!(wants(&mut owner, "/p/a.html", 1), []);
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [Effect::Navigate(URL.into())]);
    assert!(owner.shows());
}

#[test]
fn leaving_the_file_empties_the_view_and_a_return_asks_again() {
    let mut owner = shown("/p/a.html");
    assert_eq!(owner.on(Event::Wants(None)), [Effect::Blank], "the page stops: no fetch, script or sound goes on");
    assert!(!owner.shows(), "a row with no html file shows no page");
    assert_eq!(owner.on(Event::Wants(None)), [], "the page is emptied once");
    assert_eq!(wants(&mut owner, "/p/a.html", 3), [Effect::Ask(page("/p/a.html"))], "nothing is parked: a return asks again");
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Navigate(URL.into())], "into the view that stands");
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
    // a return: the page was dropped, the file wanted again
    assert_eq!(owner.on(Event::Wants(None)), [Effect::Blank]);
    assert!(!owner.coming(), "no file wanted: the pane holds something else");
    let _ = wants(&mut owner, "/p/a.html", 3);
    assert!(owner.coming(), "the return holds no text of the file from its first frame");
    // a link that comes back forgets the page and asks again
    let _ = granted(&mut owner, HUB, URL);
    assert_eq!(owner.on(Event::Reconnected(HUB.into())), [Effect::Blank, Effect::Ask(page("/p/a.html"))]);
    assert!(owner.coming());
    // where no page can come the text shows: refused, its view ended, the link down
    let _ = owner.on(Event::Granted(HUB.into(), Err("root_relative_links".into())));
    assert!(!owner.coming(), "refused");
    let mut owner = shown("/p/a.html");
    let _ = owner.on(Event::Gone("the page did not load".into()));
    assert!(!owner.coming(), "the view ended");
    let mut owner = PaneWeb::new(true);
    let _ = owner.on(Event::Lost(HUB.into()));
    let _ = wants(&mut owner, "/p/a.html", 1);
    assert!(!owner.coming(), "the link is down: nothing is asked, so no page is coming");
    assert!(!PaneWeb::new(false).coming(), "no view can be made");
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
        owner.on(Event::Gone("the page did not load".into())),
        [Effect::End, Effect::Say("the page did not load".into())],
        "the view that ended is dropped, and the words are the page's"
    );
    assert!(!owner.shows());
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "a view that ended is not started every frame");
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [Effect::Ask(page("/p/a.html"))]);
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(URL.into())], "a new view, the old one having ended");
}

#[test]
fn a_reconnect_empties_a_page_a_restarted_daemon_forgot_and_asks_again() {
    let mut owner = shown("/p/a.html");
    assert_eq!(owner.on(Event::Reconnected("<other>".into())), [], "another computer's link changes nothing");
    assert!(owner.shows());
    assert_eq!(owner.on(Event::Reconnected(HUB.into())), [Effect::Blank, Effect::Ask(page("/p/a.html"))], "a daemon that restarted keeps no URL");
    assert!(!owner.shows());
}

#[test]
fn a_view_that_ends_while_it_holds_no_page_is_dropped_and_the_next_page_builds_another() {
    let mut owner = shown("/p/a.html");
    assert_eq!(owner.on(Event::Wants(None)), [Effect::Blank]);
    assert_eq!(owner.on(Event::Gone("the web process ended".into())), [Effect::End], "no page was held, so no words");
    assert_eq!(wants(&mut owner, "/p/b.html", 4), [Effect::Ask(page("/p/b.html"))]);
    assert_eq!(granted(&mut owner, HUB, URL), [Effect::Build(URL.into())]);
}
