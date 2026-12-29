//! What the Projects page is told of the keys, and what its title leaves to it.
use super::super::*;
use serde_json::{json, Value};

/// What a person's `keybindings.toml` makes of the keys the page is told, all of them where it says nothing.
fn told(file: &str) -> Value {
    let mut b = KeyBindings::defaults();
    b.merge_text(file);
    serde_json::from_str(&b.page_bindings()).expect("a JSON object")
}

/// The chords left to the page under `name` in its title.
fn left(file: &str, name: &str) -> Vec<sot_webview::Chord> {
    let mut b = KeyBindings::defaults();
    b.merge_text(file);
    b.page_by_title().into_iter().find(|(n, _)| n == name).expect("a name of the title's").1
}

fn ctrl(key: sot_webview::ChordKey) -> sot_webview::Chord {
    sot_webview::Chord { ctrl: true, alt: false, shift: false, super_: false, key }
}

/// The window's defaults are the page's: every action of its three scopes and the four of the window's, each with its keys.
#[test]
fn the_page_is_told_every_one_of_its_keys() {
    let primary = if cfg!(target_os = "macos") { "Super" } else { "Ctrl" };
    assert_eq!(told(""), json!({
        "overview.queue": ["q"], "overview.tasks": ["t"], "overview.new_task": ["n"], "overview.keys": ["?"], "overview.task_done": ["Space", "x"],
        "queue.next": ["Ctrl+ArrowDown"], "queue.previous": ["Ctrl+ArrowUp"], "queue.page.open": ["Ctrl+ArrowRight"], "queue.dismiss": ["d"],
        "queue.page.close": ["Ctrl+ArrowLeft"], "queue.page.line_down": ["ArrowDown"], "queue.page.line_up": ["ArrowUp"],
        "queue.page.page_down": ["PageDown", "Space"], "queue.page.page_up": ["PageUp", "Shift+Space"],
        "queue.toggle": ["Ctrl+q"], "projects.chat": [format!("{primary}+Enter")], "workspace.cycle_next": ["Shift+ArrowRight"], "workspace.cycle_prev": ["Shift+ArrowLeft"],
    }));
}

/// A key is spelled one way however the file writes it: the modifiers in one order, a letter small with its Shift named, any other character the
/// one the press types.
#[test]
fn the_page_reads_each_key_in_one_spelling() {
    for (written, spelled) in [
        ("super+shift+alt+control+K", "Ctrl+Alt+Shift+Super+k"), ("Cmd+j", "Super+j"), ("R", "Shift+r"), ("Shift+r", "Shift+r"), ("Ctrl+R", "Ctrl+r"),
        ("?", "?"), ("Shift+?", "?"), ("Shift+/", "?"), ("/", "/"), ("Ctrl+Shift+/", "Ctrl+?"), ("Ctrl+?", "Ctrl+?"), ("Shift+1", "!"),
        ("Ctrl+=", "Ctrl+="), ("Ctrl++", "Ctrl++"), ("Ctrl+Shift+=", "Ctrl++"), ("+", "+"), ("Shift+Alt+,", "Alt+<"),
        ("Shift+Space", "Shift+Space"), ("Ctrl+Up", "Ctrl+ArrowUp"), ("Shift+PageDown", "Shift+PageDown"), ("Insert", "Insert"), ("Delete", "Delete"),
        ("Ctrl+Home", "Ctrl+Home"), ("Shift+End", "Shift+End"), ("F12", "F12"), ("Alt+Return", "Alt+Enter"),
        ("ö", "ö"), ("Ö", "Shift+ö"), ("Shift+ö", "Shift+ö"), ("Shift+Ö", "Shift+ö"), ("Ctrl+Shift+ö", "Ctrl+Shift+ö"), ("Ctrl+Ö", "Ctrl+ö"), ("Д", "Shift+д"), ("ß", "ß"), ("€", "€"),
    ] {
        assert_eq!(told(&format!("help.toggle = \"F2\"\noverview.tasks = \"{written}\"\n"))["overview.tasks"], json!([spelled]), "{written}");
    }
}

/// The page is told only the keys an action wins, so it needs no rule for two on one key: a way out of the page keeps its key, then come the page's own, the
/// first of the catalog, the Queue's before its decision page's, then the window's. The overview and the Queue may share a key.
#[test]
fn an_action_is_told_only_the_keys_it_wins() {
    let shared = "overview.tasks = [\"F6\", \"F7\"]\nqueue.next = \"F6\"\n";
    for (file, action, keys) in [
        // a way out
        ("queue.next = [\"Ctrl+q\", \"F6\"]\n", "queue.next", json!(["F6"])),
        ("queue.next = [\"Ctrl+q\", \"F6\"]\n", "queue.toggle", json!(["Ctrl+q"])),
        ("queue.next = \"Ctrl+q\"\n", "queue.next", json!([])),
        ("overview.tasks = \"F1\"\n", "overview.tasks", json!([])),
        ("overview.tasks = \"Ctrl+Shift+q\"\n", "overview.tasks", json!([])),
        ("overview.tasks = \"Primary+p\"\n", "overview.tasks", json!([])),
        ("help.toggle = \"Ctrl+Shift+/\"\nqueue.dismiss = \"Ctrl+?\"\n", "queue.dismiss", json!([])),
        // of two window actions on a way out's key the window runs the first
        ("view.selfie = \"Ctrl+q\"\nqueue.next = \"Ctrl+q\"\n", "queue.toggle", json!([])),
        ("view.selfie = \"Ctrl+q\"\nqueue.next = \"Ctrl+q\"\n", "queue.next", json!([])),
        ("quit = \"Ctrl+q\"\n", "queue.toggle", json!([])),
        // on a key that the web view cannot take from the page it leads out of nothing, and the window tells no key that it would not get
        ("help.toggle = \"?\"\n", "overview.keys", json!(["?"])),
        ("queue.toggle = \"q\"\n", "overview.queue", json!(["q"])),
        ("queue.toggle = [\"q\", \"Ctrl+Space\", \"Ctrl+ö\", \"F9\"]\n", "queue.toggle", json!(["F9"])),
        ("queue.toggle = [\"Space\", \"F9\"]\n", "queue.toggle", json!(["F9", "Space"])),
        ("help.toggle = \"Space\"\nprojects.toggle = \"Space\"\n", "queue.toggle", json!(["Ctrl+q"])),
        ("queue.toggle = \"Ctrl+Space\"\nqueue.next = \"Ctrl+Space\"\n", "queue.next", json!(["Ctrl+Space"])),
        ("home.toggle = \"Alt+Enter\"\nprojects.chat = \"Alt+Enter\"\n", "projects.chat", json!(["Alt+Enter"])),
        // the page's own over any other key of the window
        ("overview.tasks = \"Primary+t\"\n", "overview.tasks", if cfg!(target_os = "macos") { json!(["Super+t"]) } else { json!(["Ctrl+t"]) }),
        ("overview.tasks = \"Shift+ArrowRight\"\n", "overview.tasks", json!(["Shift+ArrowRight"])),
        ("overview.tasks = \"Shift+ArrowRight\"\n", "workspace.cycle_next", json!([])),
        ("drawer.repl = \"Shift+ArrowRight\"\n", "workspace.cycle_next", json!([])),
        // two of the page's
        ("overview.new_task = \"t\"\n", "overview.tasks", json!(["t"])),
        ("overview.new_task = \"t\"\n", "overview.new_task", json!([])),
        ("queue.page.line_down = [\"d\", \"j\"]\n", "queue.page.line_down", json!(["j"])),
        ("queue.page.line_down = [\"d\", \"j\"]\n", "queue.dismiss", json!(["d"])),
        (shared, "overview.tasks", json!(["F6", "F7"])),
        (shared, "queue.next", json!(["F6"])),
        // the page opens with plain Enter whatever it is bound to
        ("projects.chat = [\"Enter\", \"Alt+Enter\"]\n", "projects.chat", json!(["Alt+Enter"])),
    ] {
        assert_eq!(told(file)[action], keys, "{action} after {file:?}");
    }
}

/// Each scope's name leaves the page the window's chords among the scope's keys, and no way out's; an arrow's name, which an older page's title
/// says, leaves the arrow with Ctrl whatever the file binds.
#[test]
fn a_title_leaves_the_page_the_chords_its_scopes_win() {
    use sot_webview::{Arrow, ChordKey};
    let arrow = |a| ctrl(ChordKey::Arrow(a));
    assert_eq!(left("", "overview"), [], "bare text and Space are no chords of the window's");
    assert_eq!(left("", "queue"), [arrow(Arrow::Down), arrow(Arrow::Up), arrow(Arrow::Right)]);
    assert_eq!(left("", "queue.page")[0], arrow(Arrow::Left));
    let bound = "overview.tasks = \"Ctrl+t\"\nqueue.next = [\"Ctrl+q\", \"Ctrl+j\"]\nqueue.previous = \"Ctrl+Shift+/\"\nhelp.toggle = \"Ctrl+?\"\nqueue.page.open = \"Alt+=\"\n";
    assert_eq!(left(bound, "overview"), [ctrl(ChordKey::Char('t'))]);
    assert_eq!(left(bound, "queue"), [ctrl(ChordKey::Char('j')), sot_webview::Chord { ctrl: false, alt: true, ..ctrl(ChordKey::Char('=')) }], "Ctrl+q and Ctrl+? stay the window's");
    // the Queue of its key with a decision page open: that page's Escape too, and nowhere else
    let escape = sot_webview::Chord { ctrl: false, ..ctrl(ChordKey::Escape) };
    for file in ["", bound] {
        assert_eq!(left(file, "queue queue.page"), [left(file, "queue"), left(file, "queue.page"), vec![escape]].concat(), "{file:?}");
        assert!(["overview", "queue", "queue.page"].iter().all(|name| !left(file, name).contains(&escape)), "{file:?}");
    }
    for (name, a) in [("up", Arrow::Up), ("down", Arrow::Down), ("left", Arrow::Left), ("right", Arrow::Right)] {
        assert_eq!((left("", name), left(bound, name)), (vec![arrow(a)], vec![arrow(a)]), "{name}");
    }
}

/// The page keeps some keys for itself. One bound to an action of its scopes is dropped, with one line in the log that names the action; the
/// action's other keys stand, and where none is left it keeps the ones it had.
#[test]
fn a_key_the_page_keeps_is_bound_to_none_of_its_actions() {
    let everywhere = ["Enter", "Return", "Escape", "Tab", "Shift+Tab", "Backspace"];
    let but_the_decision_page = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End"];
    for (action, default) in [("overview.tasks", json!(["t"])), ("queue.dismiss", json!(["d"])), ("queue.page.line_down", json!(["ArrowDown"]))] {
        for key in everywhere.into_iter().chain(but_the_decision_page) {
            let kept = everywhere.contains(&key) || action != "queue.page.line_down";
            let capture = sot_platform::test_log::capture();
            assert_eq!(told(&format!("{action} = \"{key}\"\n"))[action], if kept { default.clone() } else { json!([key]) }, "{action} = {key}");
            assert_eq!(told(&format!("{action} = [\"{key}\", \"F6\"]\n"))[action], if kept { json!(["F6"]) } else { json!([key, "F6"]) }, "{action} = {key} and F6");
            let log = capture.text();
            let lines: Vec<&str> = log.lines().collect();
            assert_eq!(lines.len(), if kept { 2 } else { 0 }, "{log}");
            assert!(lines.iter().all(|l| l.contains(action)), "{log}");
        }
    }
    // held with a modifier a key is another key, and an action of the window's own is bound as ever
    assert_eq!(told("overview.tasks = [\"Ctrl+Enter\", \"Shift+ArrowUp\", \"Alt+Home\"]\n")["overview.tasks"], json!(["Ctrl+Enter", "Shift+ArrowUp", "Alt+Home"]));
    let mut b = KeyBindings::defaults();
    b.merge_text("nav.open = \"Tab\"\n");
    assert_eq!(b.labels_for(Action::NavOpen, false), "Tab");
}

/// The Widgets page is told the drawer's own keys and its scroll as a person's file has them, and by its title it keeps the keys that
/// would leave the drawer.
#[test]
fn the_widgets_page_is_told_the_drawers_keys_and_keeps_the_way_back() {
    let told = |file: &str| {
        let mut b = KeyBindings::defaults();
        b.merge_text(file);
        (serde_json::from_str::<Value>(&b.widget_bindings()).expect("a JSON object"), b.widgets_by_title())
    };
    let escape = |key| sot_webview::Chord { ctrl: false, alt: false, shift: false, super_: false, key };
    let (keys, by_title) = told("");
    assert_eq!(keys, json!({
        "widgets.next": ["ArrowRight"], "widgets.prev": ["ArrowLeft"], "widgets.down": ["ArrowDown"], "widgets.up": ["ArrowUp"],
        "widgets.open": ["Enter"], "view.page_down": ["PageDown"], "view.page_up": ["PageUp"],
    }));
    let [(name, back)] = &by_title[..] else { panic!("one name: {by_title:?}") };
    assert!(name == "back" && back.contains(&escape(sot_webview::ChordKey::Escape)), "{by_title:?}");
    let (keys, by_title) = told("widgets.large = \"f\"\nwidgets.open = \"g\"\nview.return_nav = \"F6\"\n");
    assert_eq!((&keys["widgets.open"], keys.get("widgets.large")), (&json!(["g"]), None), "a file that names the key of an older window does what else it says");
    assert!(by_title[0].1.iter().any(|chord| *chord != escape(sot_webview::ChordKey::Escape)), "a person's own way back too: {by_title:?}");
}
