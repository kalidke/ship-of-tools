use super::*;

const URL: &str = "http://127.0.0.1:1236/nonce/index.html";

fn granted(owner: &mut HomeBase, url: &str) -> Vec<Effect> {
    owner.on(Event::Granted(Ok(url.into())))
}

#[test]
fn a_hello_of_the_hub_asks_for_the_home_grant() {
    let (hub, other) = ("<hub>".to_string(), "<other>".to_string());
    assert_eq!(page_to_ask(&hub, &hub, Some("/site/home.html")), Some("/site/home.html"));
    assert_eq!(page_to_ask(&other, &hub, Some("/site/home.html")), None, "another computer's hello asks nothing");
    assert_eq!(page_to_ask(&hub, &hub, None), None, "no page set asks nothing");
}

#[test]
fn the_same_url_again_changes_nothing() {
    let mut owner = HomeBase::new();
    assert_eq!(granted(&mut owner, URL), [Effect::Build(URL.into())], "the first grant builds the view, hidden");
    assert_eq!(granted(&mut owner, URL), [], "a reconnect to the same daemon reloads nothing");
}

#[test]
fn a_new_url_navigates_the_view_that_stands() {
    let mut owner = HomeBase::new();
    granted(&mut owner, URL);
    let restarted = "http://127.0.0.1:1236/other/index.html";
    assert_eq!(granted(&mut owner, restarted), [Effect::Navigate(restarted.into())], "the same view, not a new one");
}

#[test]
fn a_refused_grant_is_told_at_the_press() {
    let mut owner = HomeBase::new();
    assert_eq!(owner.on(Event::Granted(Err("outside every session folder".into()))), []);
    assert_eq!(owner.on(Event::Toggle), [Effect::Say("outside every session folder".into())]);
    assert_eq!(owner.on(Event::Toggle), [Effect::Say("outside every session folder".into())], "it stays until a grant");
    granted(&mut owner, URL);
    assert_eq!(owner.on(Event::Toggle), [Effect::Show], "a grant clears it");
}

/// Each row is an owner reached by `before`, then `event`, and the effects it returns. Rows that start from a shown
/// owner begin with `Toggle`.
#[test]
fn home_base_transitions() {
    use Effect::*;
    let gone = || "the view ended".to_string();
    let rows: Vec<(&str, Vec<Event>, Event, Vec<Effect>)> = vec![
        ("a press with no grant says the hub has not answered", vec![], Event::Toggle, vec![Say(NOT_GRANTED_YET.into())]),
        ("a press shows the built view", vec![Event::Granted(Ok(URL.into()))], Event::Toggle, vec![Show]),
        ("a press while shown cuts in", vec![Event::Granted(Ok(URL.into())), Event::Toggle], Event::Toggle, vec![CutIn]),
        ("a go-to while shown cuts in", vec![Event::Granted(Ok(URL.into())), Event::Toggle], Event::GoTo, vec![CutIn]),
        ("a go-to while hidden does nothing", vec![Event::Granted(Ok(URL.into()))], Event::GoTo, vec![]),
        ("a close request while shown cuts in", vec![Event::Granted(Ok(URL.into())), Event::Toggle], Event::CloseRequest, vec![CutIn]),
        ("a close request while hidden does nothing", vec![Event::Granted(Ok(URL.into()))], Event::CloseRequest, vec![]),
        ("focus regained while shown gives the page the keys", vec![Event::Granted(Ok(URL.into())), Event::Toggle], Event::FocusRegained, vec![FocusView]),
        ("focus regained while hidden does nothing", vec![Event::Granted(Ok(URL.into()))], Event::FocusRegained, vec![]),
        ("a view that ends while shown cuts in with its words", vec![Event::Granted(Ok(URL.into())), Event::Toggle], Event::Gone(gone()), vec![CutIn, Say(gone())]),
        ("a view that ends while hidden says nothing", vec![Event::Granted(Ok(URL.into()))], Event::Gone(gone()), vec![]),
        ("the press after a view ended builds a new one", vec![Event::Granted(Ok(URL.into())), Event::Toggle, Event::Gone(gone())], Event::Toggle, vec![Build(URL.into()), Show]),
        ("a press after a cut back shows the same view", vec![Event::Granted(Ok(URL.into())), Event::Toggle, Event::Toggle], Event::Toggle, vec![Show]),
    ];
    for (name, before, event, want) in rows {
        let mut owner = HomeBase::new();
        for earlier in before {
            let _ = owner.on(earlier);
        }
        assert_eq!(owner.on(event), want, "{name}");
    }
}
