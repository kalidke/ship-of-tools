use super::*;
use crate::net::transport::{ProjectsRead, SharedProjectsReply};

const DATA: &str = "projects:t/atlas#data";
const RUN3: &str = "projects:t/atlas#data/p-run3";

fn place(pointer: &str, group: &str, kind: &str, address: &str) -> ProjectPlace {
    ProjectPlace { pointer: pointer.to_string(), group: group.to_string(), kind: kind.to_string(), address: address.to_string(), path: None, opens: kind != "url" }
}

/// A made-up answer: Atlas and Beacon at the top level, Beacon a part of Atlas too; Atlas has a repository, a folder of data and
/// a web address, Beacon a repository of which it names a folder.
fn answer() -> ProjectsRead {
    let node = |name: &str, parts: &[&str], places: Vec<ProjectPlace>| ProjectNode {
        name: name.to_string(),
        kind: "project".to_string(),
        parts: parts.iter().map(|p| p.to_string()).collect(),
        places,
        ..ProjectNode::default()
    };
    let analysis = ProjectPlace { path: Some("analysis".to_string()), ..place("p/b", "code", "repository", "forge.example/acme/gear") };
    let atlas = vec![
        place("p-widget", "code", "repository", "forge.example/acme/widget"),
        place("p-run2", "data", "folder", "/srv/data/run2"),
        place("p-run3", "data", "folder", "/srv/data/run3"),
        place("p-paper", "references", "url", "https://forge.example/x"),
    ];
    ProjectsRead {
        revision: 7,
        connected: true,
        workspace: "ws".to_string(),
        top: ["atlas", "beacon"].map(String::from).to_vec(),
        nodes: [("atlas", node("Atlas", &["beacon"], atlas)), ("beacon", node("Beacon", &[], vec![analysis]))]
            .into_iter()
            .map(|(id, node)| (id.to_string(), node))
            .collect(),
        ..ProjectsRead::default()
    }
}

/// The hub `host-a`, up, listing the sessions named, with the chats of the nodes named.
fn facts(sessions: &[&str], chats: &[&str]) -> HubFacts {
    let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    HubFacts { host: "host-a".to_string(), name: "host-a".to_string(), connected: true, chord: "Ctrl+Enter".to_string(), expand: "Right".to_string(), sessions: set(sessions), chats: set(chats), ended: HashSet::new() }
}

fn view(hub: HubFacts) -> ProjectsView {
    let mut view = ProjectsView::default();
    assert!(view.told(SharedProjectsReply::Tree(answer())));
    view.places().see(hub);
    view
}

fn rows(view: &ProjectsView, open: &[&str]) -> Vec<TreeRow> {
    let open = open.iter().map(|id| id.to_string()).chain([ROOT_ID.to_string()]).collect();
    view.rows(&Hub::Up, &open, Vec::new())
}

fn labels(rows: &[TreeRow]) -> Vec<String> {
    rows.iter().map(|r| format!("{}{}", "  ".repeat(r.depth), r.node.label)).collect()
}

fn opened(node_id: &str) -> OpenPlaceReply {
    OpenPlaceReply::Opened { workspace_id: "id-chat".to_string(), node_id: node_id.to_string(), folder: "/home/u/widget".to_string() }
}

fn shut(why: &str) -> OpenPlaceReply {
    OpenPlaceReply::Shut { why: why.to_string(), words: "a file stands\nat data/x".to_string() }
}

/// Where the held tree says the place is, as its row shows it.
fn at(view: &ProjectsView, pointer: &str) -> At {
    At::of(view.place(pointer).expect("a listed place"))
}

fn ask(view: &mut ProjectsView, pointer: &str) -> bool {
    let at = at(view, pointer);
    view.places().ask(pointer, at, "a row")
}

fn awaited(row: &str) -> Option<Told> {
    Some(Told { row: row.to_string(), awaited: true })
}

fn told(view: &mut ProjectsView, pointer: &str, reply: OpenPlaceReply) {
    assert!(ask(view, pointer));
    assert_eq!(view.places().told(pointer, reply), awaited("a row"));
}

/// An open node's row has, after its parts and its chats, one row for each of the four groups in one order, each with its count,
/// and beneath an open one its places in the answer's order, by address and path. A group with none does not open. A node
/// listed in two places has its places at both, each row with its own identity.
#[test]
fn an_open_project_lists_its_four_place_groups_after_chats_each_place_by_its_address() {
    let view = view(facts(&[], &["atlas", "beacon"]));
    let all = [
        "projects:t/atlas", "projects:t/atlas#subprojects", "projects:t/atlas#code", DATA, "projects:t/atlas#references",
        "projects:t/atlas/beacon", "projects:t/atlas/beacon#code", "projects:t/beacon", "projects:t/beacon#code",
    ];
    let rows = rows(&view, &all);
    let beacon = |depth: &str| ["Subprojects (0)", "Chats (0) · only you", "Code (1)", "  forge.example/acme/gear · analysis", "Data (0)", "Results (0)", "References (0)"].map(|l| format!("{depth}{l}"));
    let want: Vec<String> = [
        ["Projects", "  Atlas", "    Subprojects (1)", "      Beacon"].map(String::from).to_vec(),
        beacon("        ").to_vec(),
        ["    Chats (0) · only you", "    Code (1)", "      forge.example/acme/widget", "    Data (2)", "      /srv/data/run2", "      /srv/data/run3", "    Results (0)", "    References (1)", "      https://forge.example/x · does not open as files", "  Beacon"].map(String::from).to_vec(),
        beacon("    ").to_vec(),
        ["  Sandbox"].map(String::from).to_vec(),
    ]
    .concat();
    assert_eq!(labels(&rows), want);

    let at = |id: &str| rows.iter().find(|r| r.node.id == id).unwrap_or_else(|| panic!("no row {id}: {:?}", rows.iter().map(|r| &r.node.id).collect::<Vec<_>>()));
    let (group, empty, run3) = (at(DATA), at("projects:t/atlas#results"), at(RUN3));
    assert_eq!((group.node.kind.as_str(), group.node.has_children, group.expanded), ("project_group", true, true));
    assert_eq!((empty.node.kind.as_str(), empty.node.has_children, empty.expanded), ("project_group", false, false));
    assert_eq!(group.node.payload["scope"], "t");
    assert_eq!((run3.node.kind.as_str(), run3.node.has_children), ("place", false));
    assert_eq!(["scope", "node", "pointer"].map(|key| run3.node.payload[key].as_str().unwrap()), ["t", "atlas", "p-run3"]);
    // The pointer's id goes into the row's identity escaped, under each row of the node.
    for id in ["projects:t/atlas/beacon#code/p%2Fb", "projects:t/beacon#code/p%2Fb"] {
        assert_eq!(at(id).node.payload["pointer"], "p/b");
    }
}

/// What a place's row says after its address, one row of the table for each line of the rule, in the order that decides: the
/// first that holds is said, and an opened folder that is listed says nothing.
#[test]
fn a_places_row_says_in_plain_words_why_it_does_not_open() {
    let chat = || facts(&["id-chat"], &["atlas"]);
    let down = || HubFacts { connected: false, ..chat() };
    let folder = || Some(opened("files:data/run3"));
    let ended_only = || HubFacts { ended: ["atlas".to_string()].into(), ..facts(&["id-other"], &["beacon"]) };
    let table: Vec<(&str, HubFacts, Option<OpenPlaceReply>, &str, &str)> = vec![
        ("a type that does not open", chat(), None, "p-paper", "does not open as files"),
        ("a type that does not open, the hub down", down(), None, "p-paper", "does not open as files"),
        ("the hub down", down(), None, "p-run3", "opens on the hub host-a, which is not connected"),
        ("the hub down over a held open", down(), folder(), "p-run3", "opens on the hub host-a, which is not connected"),
        ("a chat not listed yet", facts(&[], &["atlas"]), folder(), "p-run3", "opened in a chat this window has not listed yet; Ctrl+Enter again"),
        ("a repository opened", chat(), Some(opened("files:code/widget")), "p-widget", "opened at /home/u/widget"),
        ("a folder opened and not listed", chat(), folder(), "p-run3", "opened; Right lists it"),
        ("the address changed", chat(), Some(OpenPlaceReply::Changed { address: "/srv/data/run3".to_string(), path: None }), "p-run3", "its address changed, so it was not opened; Ctrl+Enter opens the one shown now"),
        ("not listed", chat(), Some(shut("not_listed")), "p-run3", "no longer listed on the hub; reading it again"),
        ("no chat", facts(&[], &[]), Some(shut("no_chat")), "p-run3", "no chat on the hub host-a yet; Ctrl+Enter starts one"),
        ("not a folder", chat(), Some(shut("not_a_folder")), "p-run3", "not a folder the hub host-a can open"),
        ("no folder", chat(), Some(shut("no_folder")), "p-run3", "no folder at this address on the hub host-a; it may be gone or on another computer"),
        ("no checkout", chat(), Some(shut("no_checkout")), "p-widget", "no session on the hub host-a works in a checkout of it"),
        ("slow", chat(), Some(shut("slow")), "p-run3", "its folder did not answer on the hub host-a; Ctrl+Enter tries again"),
        ("in the way", chat(), Some(shut("in_the_way")), "p-run3", "something in the chat's folder is in the way: a file stands at data/x"),
        ("a later daemon's reason", chat(), Some(shut("a_later_reason")), "p-run3", "does not open here: a_later_reason"),
        ("an older daemon", chat(), Some(OpenPlaceReply::Unsupported), "p-run3", "the hub's daemon is older than this window and opens no place"),
        ("nothing joined", chat(), Some(OpenPlaceReply::NotJoined("no shared workspace\nis joined".to_string())), "p-run3", "no shared workspace is joined"),
        ("refused", chat(), Some(OpenPlaceReply::Refused("the store did not answer".to_string())), "p-run3", "the store did not answer"),
        ("no chat listed", facts(&["id-other"], &["beacon"]), None, "p-run3", "no chat yet; Ctrl+Enter starts one"),
        ("no chat listed, and one ended", ended_only(), None, "p-run3", "no chat runs; Ctrl+Enter opens the last one again"),
        ("no chat, and one ended", ended_only(), Some(shut("no_chat")), "p-run3", "no chat runs; Ctrl+Enter opens the last one again"),
        ("one ended beside one that runs", HubFacts { ended: ended_only().ended, ..chat() }, None, "p-run3", ""),
        ("nothing asked", chat(), None, "p-run3", ""),
    ];
    let open = ["projects:t/atlas", "projects:t/atlas#code", DATA, "projects:t/atlas#references"];
    let label = |view: &ProjectsView, pointer: &str| {
        let rows = rows(view, &open);
        let row = rows.iter().find(|r| r.node.payload.get("pointer").is_some_and(|p| p == pointer)).expect("the place's row");
        (row.node.label.clone(), row.node.has_children)
    };
    for (what, hub, reply, pointer, words) in table {
        let opens = hub.connected && matches!(reply, Some(OpenPlaceReply::Opened { .. }));
        let mut view = view(hub);
        if let Some(reply) = reply {
            told(&mut view, pointer, reply);
        }
        let address = answer().nodes["atlas"].places.iter().find(|p| p.pointer == pointer).unwrap().address.clone();
        let want = if words.is_empty() { address } else { format!("{address} · {words}") };
        assert_eq!(label(&view, pointer), (want, opens), "{what}");
    }

    // An open that is out is said over the last reply, and one at a time is asked.
    let mut view = view(chat());
    told(&mut view, "p-run3", shut("slow"));
    assert!(ask(&mut view, "p-run3") && !ask(&mut view, "p-run3"));
    assert_eq!(label(&view, "p-run3").0, "/srv/data/run3 · opening");
    assert_eq!(view.places().told("p-run3", opened("files:data/run3")), awaited("a row"));
    assert_eq!(view.places().told("p-run3", shut("slow")), None, "a reply nobody waits for");
    // A listing refused is said on the place's row, a repository's over where it opened, and on a folder's beneath it.
    told(&mut view, "p-widget", opened("files:code/widget/gone"));
    view.places().list("id-chat", "files:code/widget/gone");
    assert_eq!(label(&view, "p-widget").0, "forge.example/acme/widget · opened at /home/u/widget");
    assert!(view.places().listed("id-chat".to_string(), "files:code/widget/gone".to_string(), Err("not a directory".to_string())));
    assert_eq!(label(&view, "p-widget").0, "forge.example/acme/widget · could not be read: not a directory");
    view.places().list("id-chat", "files:data/run3");
    assert!(view.places().listed("id-chat".to_string(), "files:data/run3".to_string(), Err("no such\nfolder".to_string())));
    assert_eq!(label(&view, "p-run3").0, "/srv/data/run3 · could not be read: no such folder");
    view.places().list("id-chat", "files:data/run3");
    assert_eq!(label(&view, "p-run3").0, "/srv/data/run3", "while the listing is out");
    let raw = TreeNode { id: "files:data/run3/raw".to_string(), label: "raw".to_string(), kind: "dir".to_string(), has_children: true, badges: Vec::new(), payload: Default::default() };
    assert!(view.places().listed("id-chat".to_string(), "files:data/run3".to_string(), Ok(vec![raw])));
    view.places().list("id-chat", "files:data/run3/raw");
    assert!(view.places().listed("id-chat".to_string(), "files:data/run3/raw".to_string(), Err("denied".to_string())));
    let beneath = labels(&rows(&view, &["projects:t/atlas", DATA, RUN3]));
    assert!(beneath.contains(&"        raw · could not be read: denied".to_string()), "{beneath:?}");

    // The hub's connection ending drops what is held; a read of the tree keeps it for the places still listed.
    let mut fewer = ProjectsRead { revision: 8, ..answer() };
    told(&mut view, "p-run2", opened("files:data/run2"));
    fewer.nodes.get_mut("atlas").unwrap().places.remove(1);
    view.told(SharedProjectsReply::Tree(fewer));
    view.told(SharedProjectsReply::Tree(ProjectsRead { revision: 9, ..answer() }));
    assert_eq!((label(&view, "p-run2").1, label(&view, "p-run3").1), (false, true));
    view.places().ended();
    assert_eq!(label(&view, "p-run3"), ("/srv/data/run3".to_string(), false));
}

/// What the hub said of a place is held at the address it was asked at. A read that lists the place at another address, or with
/// another path, closes it: its row says the address changed, no file of the old folder is beneath the new address, and a
/// reply still out for the old one is dropped. What was only refused at the old address is dropped with no word.
#[test]
fn an_address_that_changed_closes_the_place_and_says_so() {
    let moved = |pointer: &str, address: &str, path: Option<&str>| {
        let mut tree = ProjectsRead { revision: 8, ..answer() };
        let places = &mut tree.nodes.get_mut("atlas").unwrap().places;
        let place = places.iter_mut().find(|p| p.pointer == pointer).unwrap();
        (place.address, place.path) = (address.to_string(), path.map(String::from));
        SharedProjectsReply::Tree(tree)
    };
    let words = "its address changed, so it was not opened; Ctrl+Enter opens the one shown now";
    let open = ["projects:t/atlas", "projects:t/atlas#code", DATA, RUN3];
    let notes = TreeNode { id: "files:data/run3/notes.txt".to_string(), label: "notes.txt".to_string(), kind: "file".to_string(), has_children: false, badges: Vec::new(), payload: Default::default() };
    let has = |view: &ProjectsView, line: &str| labels(&rows(view, &open)).iter().any(|l| l.trim_start() == line);

    let mut run3 = view(facts(&["id-chat"], &["atlas"]));
    told(&mut run3, "p-run3", opened("files:data/run3"));
    run3.places().list("id-chat", "files:data/run3");
    run3.places().listed("id-chat".to_string(), "files:data/run3".to_string(), Ok(vec![notes.clone()]));
    assert!(has(&run3, "notes.txt") && has(&run3, "/srv/data/run3"));
    run3.told(moved("p-run3", "/srv/data/run4", None));
    assert!(has(&run3, &format!("/srv/data/run4 · {words}")) && !has(&run3, "notes.txt"), "{:?}", labels(&rows(&run3, &open)));
    // Opened again, at the new address: a listing asked of the old folder and answered late is not taken for the new one's.
    run3.places().list("id-chat", "files:data/run3");
    told(&mut run3, "p-run3", opened("files:data/run3"));
    run3.places().list("id-chat", "files:data/run3");
    assert!(!run3.places().listed("id-chat".to_string(), "files:data/run3".to_string(), Ok(vec![notes])), "the earlier listing was taken");
    assert!(run3.places().listed("id-chat".to_string(), "files:data/run3".to_string(), Ok(Vec::new())));
    assert!(has(&run3, "/srv/data/run4") && !has(&run3, "notes.txt"));

    let mut widget = view(facts(&["id-chat"], &["atlas"]));
    assert!(ask(&mut widget, "p-widget"));
    widget.told(moved("p-widget", "forge.example/acme/widget", Some("keys")));
    assert_eq!(widget.places().told("p-widget", opened("files:code/widget")), None, "the reply was of the old path");
    assert!(has(&widget, &format!("forge.example/acme/widget · keys · {words}")), "{:?}", labels(&rows(&widget, &open)));

    let mut slow = view(facts(&["id-chat"], &["atlas"]));
    told(&mut slow, "p-run3", shut("slow"));
    slow.told(moved("p-run3", "/srv/data/run4", None));
    assert!(has(&slow, "/srv/data/run4"));
}

/// The reply to an open is awaited until the person does something, and one open at a time is.
#[test]
fn a_reply_is_awaited_until_the_person_does_something() {
    let mut view = view(facts(&["id-chat"], &["atlas"]));
    let late = |row: &str| Some(Told { row: row.to_string(), awaited: false });
    assert!(ask(&mut view, "p-run3"));
    view.places().person_acted();
    assert_eq!(view.places().told("p-run3", opened("files:data/run3")), late("a row"));
    // The key pressed again on the place while its open is out: nothing more is asked, and that open is waited for.
    assert!(ask(&mut view, "p-run3"));
    view.places().person_acted();
    assert!(!ask(&mut view, "p-run3"));
    assert_eq!(view.places().told("p-run3", opened("files:data/run3")), awaited("a row"));
    let (run2, run3) = (at(&view, "p-run2"), at(&view, "p-run3"));
    assert!(view.places().ask("p-run3", run3, "row 3") && view.places().ask("p-run2", run2, "row 2"));
    assert_eq!(view.places().told("p-run3", opened("files:data/run3")), late("row 3"));
    assert_eq!(view.places().told("p-run2", opened("files:data/run2")), awaited("row 2"));
}
