use super::*;

const URL: &str = "http://127.0.0.1:1236/nonce/a.html";

fn page(path: &str) -> Page {
    Page { host: "<hub>".into(), path: path.into() }
}

fn wants(owner: &mut PaneWeb, path: &str, generation: u64) -> Vec<Effect> {
    owner.on(Event::Wants(Some((page(path), generation))))
}

/// A page asked for and granted: the owner shows it.
fn shown(path: &str) -> PaneWeb {
    let mut owner = PaneWeb::new(true);
    let _ = wants(&mut owner, path, 1);
    let _ = owner.on(Event::Granted(Ok(URL.into())));
    owner
}

#[test]
fn a_new_html_file_asks_the_preview_grant_on_its_rows_host() {
    let mut owner = PaneWeb::new(true);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [Effect::Ask(page("/p/a.html"))]);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "told again every frame, it is asked once");
    assert!(!owner.shows(), "the text shows until the grant is back");
    assert_eq!(owner.on(Event::Granted(Ok(URL.into()))), [Effect::Build(URL.into())], "its URL builds the view, hidden");
    assert!(owner.shows());
    // another file of the same pane asks again, and its grant navigates the view that stands
    assert_eq!(wants(&mut owner, "/p/b.html", 2), [Effect::Ask(page("/p/b.html"))]);
    assert!(!owner.shows(), "the pane does not show a page for another file");
    assert_eq!(owner.on(Event::Granted(Ok(URL.into()))), [Effect::Navigate(URL.into())]);
}

#[test]
fn a_slot_has_at_most_one_open_in_flight() {
    let mut owner = PaneWeb::new(true);
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [Effect::Ask(page("/p/a.html"))]);
    assert_eq!(wants(&mut owner, "/p/b.html", 2), [], "a second file waits for the first's reply");
    assert_eq!(owner.on(Event::Granted(Ok(URL.into()))), [Effect::Ask(page("/p/b.html"))], "the reply was for a file left: the one wanted is asked");
    assert!(!owner.shows());
    assert_eq!(owner.on(Event::Granted(Ok(URL.into()))), [Effect::Build(URL.into())]);
    assert!(owner.shows());
    assert_eq!(owner.on(Event::Granted(Ok(URL.into()))), [], "a reply nobody asked for changes nothing");
}

#[test]
fn a_refused_page_falls_back_to_the_text_preview_with_its_words() {
    let mut owner = PaneWeb::new(true);
    let _ = wants(&mut owner, "/p/a.html", 1);
    assert_eq!(owner.on(Event::Granted(Err("root_relative_links".into()))), [Effect::Say("root_relative_links".into())]);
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
fn leaving_the_file_hides_the_page_and_a_return_reloads_it() {
    let mut owner = shown("/p/a.html");
    assert_eq!(owner.on(Event::Wants(None)), []);
    assert!(!owner.shows(), "a row with no html file shows no page");
    assert_eq!(wants(&mut owner, "/p/a.html", 3), [Effect::Ask(page("/p/a.html"))], "nothing is parked: a return asks again");
    assert_eq!(owner.on(Event::Granted(Ok(URL.into()))), [Effect::Navigate(URL.into())], "into the view that stands");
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
    assert_eq!(owner.on(Event::Gone("the page did not load".into())), [Effect::Say("the page did not load".into())]);
    assert!(!owner.shows());
    assert_eq!(wants(&mut owner, "/p/a.html", 1), [], "a view that ended is not started every frame");
    assert_eq!(wants(&mut owner, "/p/a.html", 2), [Effect::Ask(page("/p/a.html"))]);
    assert_eq!(owner.on(Event::Granted(Ok(URL.into()))), [Effect::Build(URL.into())], "a new view, the old one having ended");
}

#[test]
fn a_reconnect_asks_again_what_the_old_link_lost_and_what_a_restarted_daemon_forgot() {
    let mut owner = PaneWeb::new(true);
    let _ = wants(&mut owner, "/p/a.html", 1);
    assert_eq!(owner.on(Event::Reconnected("<other>".into())), [], "another computer's link changes nothing");
    assert_eq!(owner.on(Event::Reconnected("<hub>".into())), [Effect::Ask(page("/p/a.html"))], "the unanswered ask is lost");
    let _ = owner.on(Event::Granted(Ok(URL.into())));
    assert_eq!(owner.on(Event::Reconnected("<hub>".into())), [Effect::Ask(page("/p/a.html"))], "a daemon that restarted keeps no URL");
    assert!(!owner.shows());
}
