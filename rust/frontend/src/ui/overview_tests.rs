use super::*;
use sot_protocol::TreeNode;
use crate::ui::preview::web_drive::{pane_page_bounds, pane_rect};
use crate::ui::ScreenRect;

/// A row of the Projects tree with the kind and the path a node's row carries.
fn row(kind: &str, path: &[&str], expanded: bool) -> TreeRow {
    let mut payload = serde_json::Map::new();
    payload.insert("path".to_string(), path.to_vec().into());
    TreeRow { node: TreeNode { id: format!("projects:{kind}"), label: kind.to_string(), kind: kind.to_string(), has_children: true, badges: Vec::new(), payload }, depth: 1, expanded }
}

/// The cursor's row gives the page its fragment: the root, `Others`, the Sandbox (its computers' rows and sessions too), and a
/// node or its `Subprojects` row by the path of ids from the top, every byte outside the unreserved set escaped, ending `&open`
/// when the node's row is open or the cursor is inside it, and then with the goal or the task the row is of, its id escaped alike;
/// `&keys` last while the overview has the keys.
#[test]
fn the_fragment_names_the_rows_path_and_whether_it_is_open() {
    let one = |what: &str, id: &str| {
        let mut row = row(&format!("project_{what}"), &["atlas", "beacon"], false);
        row.node.payload.insert(what.to_string(), id.into());
        Some(row)
    };
    let table: [(&str, Option<TreeRow>, &str); 24] = [
        ("the root", Some(row("projects", &[], true)), "projects"),
        ("no row", None, "projects"),
        ("Others", Some(row("projects_others", &[], false)), "others"),
        ("the Sandbox", Some(row("projects_sandbox", &[], true)), "sandbox"),
        ("a computer under it", Some(row("projects_computer", &[], true)), "sandbox"),
        ("a session under it", Some(row("session", &[], false)), "sandbox"),
        ("a top-level node, shut", Some(row("project", &["atlas"], false)), "project=atlas"),
        ("a top-level node, open", Some(row("project", &["atlas"], true)), "project=atlas&open"),
        ("a part, by its path", Some(row("project", &["atlas", "beacon"], false)), "project=atlas/beacon"),
        ("a Subprojects row stands for its node, open", Some(row("project_group", &["atlas"], false)), "project=atlas&open"),
        ("a group of places stands for its node, open", Some(row("project_group", &["atlas", "beacon"], true)), "project=atlas/beacon&open"),
        ("a place, shut", Some(row("place", &["atlas"], false)), "project=atlas&open"),
        ("a row beneath a place", Some(row("place_entry", &["atlas", "beacon"], false)), "project=atlas/beacon&open"),
        ("an ended chat stands for its node, open", Some(row("chat_ended", &["atlas", "beacon"], false)), "project=atlas/beacon&open"),
        ("a node under Others", Some(row("project", &["flint", "beacon"], true)), "project=flint/beacon&open"),
        ("ids holding / & # %", Some(row("project", &["a/b", "c&d", "e#f", "100%"], false)), "project=a%2Fb/c%26d/e%23f/100%25"),
        ("a letter outside ASCII and a space", Some(row("project", &["naïve x", "A-b._~9"], true)), "project=na%C3%AFve%20x/A-b._~9&open"),
        ("the unreserved set is left as it is", Some(row("project", &["AZaz09-._~"], false)), "project=AZaz09-._~"),
        ("an empty id", Some(row("project", &[""], false)), "project="),
        ("the group of goals, or the one of no goal, stands for its node", Some(row("project_group", &["atlas"], true)), "project=atlas&open"),
        ("a goal", one("goal", "g-1"), "project=atlas/beacon&open&goal=g-1"),
        ("a task", one("task", "t-1"), "project=atlas/beacon&open&task=t-1"),
        ("a goal's id holding & = / % and a letter outside ASCII", one("goal", "a&b=c/d%\u{ef}"), "project=atlas/beacon&open&goal=a%26b%3Dc%2Fd%25%C3%AF"),
        ("a task's", one("task", "a&b=c/d%\u{ef}"), "project=atlas/beacon&open&task=a%26b%3Dc%2Fd%25%C3%AF"),
    ];
    for (what, row, want) in table {
        assert_eq!(fragment(row.as_ref(), false), want, "{what}");
        assert_eq!(fragment(row.as_ref(), true), format!("{want}&keys"), "{what}, with the keys in the overview");
    }
}

fn cells(x: u16, y: u16, width: u16, height: u16) -> Rect {
    Rect { x, y, width, height }
}

fn px(r: Rect) -> ScreenRect {
    ScreenRect { x: r.x as f32 * 10.0, y: r.y as f32 * 20.0, w: r.width as f32 * 10.0, h: r.height as f32 * 20.0 }
}

/// The overview fills the preview's, the divider's and the agent pane's cells where the two columns are adjacent with the same
/// top and bottom, in either order, and the preview's alone otherwise (a drawer under one of them, a pane with no room, a gap
/// of more than the divider); it is hidden where the preview's page would be: a dialog, a help box over it, a pane that leaves no
/// preview (the agent pane maximized, a drawer at full height), and not by a help box beside it or a maximized preview.
#[test]
fn the_overview_is_hidden_where_the_previews_page_would_be() {
    let (preview, llm) = (cells(21, 1, 40, 30), cells(62, 1, 30, 30));
    assert_eq!(overview_rect(preview, llm), (cells(21, 1, 71, 30), true), "the preview first");
    let (llm_first, preview_second) = (cells(21, 1, 30, 30), cells(52, 1, 40, 30));
    assert_eq!(overview_rect(preview_second, llm_first), (cells(21, 1, 71, 30), true), "the agent pane first");
    let apart = [
        ("a drawer under the preview alone", cells(21, 1, 40, 20), cells(62, 1, 30, 30)),
        ("a gap wider than the divider", cells(21, 1, 40, 30), cells(63, 1, 30, 30)),
        ("another top", cells(21, 2, 40, 29), cells(62, 1, 30, 30)),
        ("no agent pane", cells(21, 1, 40, 30), cells(0, 0, 0, 0)),
    ];
    for (what, preview, llm) in apart {
        assert_eq!(overview_rect(preview, llm), (preview, false), "{what}");
    }

    let both = overview_rect(preview, llm).0;
    let (full, shown) = (px(both), pane_rect(px(both)));
    assert!(shown.is_some());
    let over = Some(px(cells(30, 5, 10, 5)));
    let beside = Some(px(cells(0, 5, 10, 5)));
    let table: [(&str, ScreenRect, bool, Option<ScreenRect>, bool); 6] = [
        ("shown", full, false, None, true),
        ("the close dialog", full, true, None, false),
        ("a help box over it", full, false, over, false),
        ("a help box beside it", full, false, beside, true),
        // a pane that leaves no preview has no rectangle: the agent pane maximized, a drawer at full height
        ("no preview", px(overview_rect(cells(0, 0, 0, 0), llm).0), false, None, false),
        // the preview maximized fills the window, with no agent pane
        ("the preview maximized", px(overview_rect(cells(1, 1, 90, 30), cells(0, 0, 0, 0)).0), false, None, true),
    ];
    for (what, rect, dialog, help, shows) in table {
        assert_eq!(pane_page_bounds(true, rect, dialog, help).is_some(), shows, "{what}");
    }
    assert!(pane_page_bounds(false, full, false, None).is_none(), "nothing decided on it");
}

/// The owner makes the view at the first need on the cursor's address and not before the hub granted a page, asks no view that
/// stands to load again, sends one that holds another grant's address to the new one at once with
/// the fragment last given, gives a fragment once and only where it differs, and says a cause
/// once at each entry. A page granted stands through the next ask, and any other answer is not known again until the hub gives one.
#[test]
fn the_owner_gives_each_address_once_and_says_each_cause_once_at_an_entry() {
    let mut o = Overview::default();
    let keys = || "k".to_string();
    assert_eq!(o.settled("projects"), None, "no view, nothing to give");
    let granted = |url: &str| Page::Granted(url.to_string());
    assert!(*o.page() == Page::Awaited && o.wanted("projects", keys).is_none(), "no page, no view");
    for refused in [Page::Older, Page::Refused("why".into())] {
        assert_eq!(o.told(refused.clone()), None);
        assert!(*o.page() == refused && o.wanted("projects", keys).is_none(), "{refused:?} makes no view");
        o.asked();
        assert_eq!(*o.page(), Page::Awaited, "asked again, {refused:?} is not known any more");
    }
    assert_eq!(o.told(granted("http://h/a")), None, "a grant makes no view");
    o.asked();
    assert_eq!(*o.page(), granted("http://h/a"), "a page granted stands while the hub is asked again");
    assert_eq!(o.wanted("projects", keys), Some(Effect::Build("http://h/a?bindings=k#projects".into())));
    assert_eq!(o.wanted("sandbox", keys), None, "wanted again: a view that stands is not asked to move");
    assert_eq!(o.settled("projects"), None, "the fragment last given");
    assert_eq!(o.settled("others"), Some(Effect::Navigate("http://h/a?bindings=k#others".into())));
    assert_eq!(o.settled("others"), None, "once");
    assert_eq!(o.settled("others&keys"), Some(Effect::Navigate("http://h/a?bindings=k#others&keys".into())));
    assert_eq!(o.keys_are(true), None, "told already");
    assert_eq!(o.keys_are(false), Some(Effect::Navigate("http://h/a?bindings=k#others".into())), "the row it holds, without the keys");
    assert_eq!(o.keys_are(false), None, "once");
    assert_eq!(o.keys_are(true), Some(Effect::Navigate("http://h/a?bindings=k#others&keys".into())));
    o.entered();
    assert_eq!(o.wanted("sandbox", keys), None, "the mode entered again: the page stands as it was left");
    assert_eq!(o.settled("sandbox"), Some(Effect::Navigate("http://h/a?bindings=k#sandbox".into())), "and is told the row of now");
    assert_eq!(o.told(granted("http://h/a")), None, "the same address again");
    assert_eq!(o.told(granted("http://h/b")), Some(Effect::Navigate("http://h/b?bindings=k#sandbox".into())), "a new grant's address, with the fragment last given");
    assert_eq!(o.wanted("projects", keys), None, "which the next frame finds loaded");
    let ended = Page::Ended("http://h/b".into(), "the engine ended".into());
    for again in ["the mode entered", "the hub's answer"] {
        o.gone("the engine ended".into());
        assert!(*o.page() == ended && o.wanted("projects", keys).is_none(), "no view is made again at once");
        if again == "the mode entered" {
            o.entered();
        } else {
            o.asked();
            assert_eq!(*o.page(), Page::Awaited, "a hub asked again may give the page again");
            assert_eq!(o.told(granted("http://h/b")), None);
        }
        assert_eq!(o.wanted("projects", keys), Some(Effect::Build("http://h/b?bindings=k#projects".into())), "a view made again after {again}");
    }
    assert_eq!(o.say_once("why".into()), Some("why".into()));
    assert_eq!(o.say_once("why".into()), None, "once");
    assert_eq!(o.say_once("another why".into()), Some("another why".into()), "another cause in the same entry is said");
    assert_eq!(o.unsaid(), Some("another why".into()), "an overview can show");
    assert_eq!(o.say_once("another why".into()), Some("another why".into()), "and then cannot, for the same cause");
    o.entered();
    assert_eq!(o.say_once("another why".into()), Some("another why".into()), "again at the next entry");
    assert!(!o.keys_left(false) && !o.keys_left(true) && o.keys_left(false) && !o.keys_left(false));
}

/// The address has the keys as one more member of its query, escaped, read once for each view made: a new grant's address, given to the view
/// that stands, has those the view was made with, whose chords are of the same moment.
#[test]
fn the_address_tells_the_page_the_keys_its_view_was_made_with() {
    let mut o = Overview::default();
    assert_eq!(o.told(Page::Granted("http://h/a".into())), None);
    let keys = r#"{"queue.next":["Ctrl++"," "]}"#;
    let told = "bindings=%7B%22queue.next%22%3A%5B%22Ctrl%2B%2B%22%2C%22%20%22%5D%7D";
    assert_eq!(o.wanted("projects", || keys.into()), Some(Effect::Build(format!("http://h/a?{told}#projects"))));
    assert_eq!(o.wanted("projects", || panic!("read again for a view that stands")), None);
    assert_eq!(o.settled("others"), Some(Effect::Navigate(format!("http://h/a?{told}#others"))));
    assert_eq!(o.told(Page::Granted("http://h/b?k=1".into())), Some(Effect::Navigate(format!("http://h/b?k=1&{told}#others"))), "beside a member the address has");
    o.gone("the engine ended".into());
    o.entered();
    assert_eq!(o.wanted("projects", || "k".into()), Some(Effect::Build("http://h/b?k=1&bindings=k#projects".into())), "the next view reads them again");
}

/// The page reads its keys as `decodeURIComponent` does, by `%XX` alone: a plus sign is itself and no space, so none stands bare, and a key
/// that would end the member or the query is escaped.
#[test]
fn the_page_decodes_its_keys_as_one_component_of_the_address() {
    let mut b = crate::ui::input::keybindings::KeyBindings::defaults();
    b.merge_text("overview.tasks = [\"Ctrl++\", \"&\", \"#\", \"%\", \"=\", \"é\", '\"', \"Shift+Space\"]\n");
    let mut o = Overview::default();
    assert_eq!(o.told(Page::Granted("http://h/a".into())), None);
    let Some(Effect::Build(url)) = o.wanted("projects", || b.page_bindings()) else { panic!("no view was asked for") };
    let member = url.strip_prefix("http://h/a?bindings=").and_then(|rest| rest.strip_suffix("#projects")).expect("one member and the fragment");
    assert!(!member.contains(['+', '&', '#', ' ']), "{member}");
    let mut parts = member.split('%');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        bytes.push(u8::from_str_radix(&part[..2], 16).expect("two hexadecimal digits"));
        bytes.extend_from_slice(&part.as_bytes()[2..]);
    }
    let read: serde_json::Value = serde_json::from_slice(&bytes).expect("a JSON object");
    assert_eq!(read, serde_json::from_str::<serde_json::Value>(&b.page_bindings()).unwrap());
    assert_eq!(read["overview.tasks"], serde_json::json!(["Ctrl++", "&", "#", "%", "=", "é", "\"", "Shift+Space"]));
}

/// The Queue's key steps one session's questions, every session's, closed, and with no session shown begins at every session's.
/// What closing gives back is what the first press was told; the session's id is escaped as a row's is; and what the right side was
/// before the Queue is what a focus on the preview finds after it.
#[test]
fn the_queue_steps_from_one_session_to_every_session_to_closed() {
    use crate::ui::DrawerContent;
    let (pane, full) = (PaneFocus::Repl, RowDrawer { content: DrawerContent::Chat, full: true });
    let mut o = Overview::default();
    o.looked(false);
    assert!(!o.queue_open() && o.queue_fragment(true).is_none() && o.queue_close().is_none());
    assert!(o.queue_step(Some("a/b&c".into()), pane, full));
    assert_eq!(o.queue_fragment(true).as_deref(), Some("queue=a%2Fb%26c&keys"));
    o.looked(true);
    assert!(o.queue_step(Some("other".into()), PaneFocus::Preview, RowDrawer::default()));
    assert_eq!(o.queue_fragment(false).as_deref(), Some("queue"));
    assert!(!o.queue_step(Some("other".into()), PaneFocus::Preview, RowDrawer::default()), "the third press closes");
    assert_eq!(o.queue_close(), Some((pane, full)));
    assert!(!o.queue_open() && !o.is_up(PaneFocus::Preview, true), "the Queue is no overview for the preview's focus to find");
    assert!(o.queue_step(None, pane, full) && o.queue_fragment(false).as_deref() == Some("queue") && !o.queue_step(None, pane, full));
}
