//! The pointer address forms and the folder match. The remote-to-address pairs are the revision 10 vectors'
//! (`fixtures/vectors.json`, `repository_addresses`); nothing is copied from them here.

use serde_json::Value as Json;

use crate::{checkout_of, is_folder_address, is_repo_path, owner, repository_address, Owner, Place, Record, Store, Value};

const WS: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
const ME: &str = "a1a2a3a4a5a6a7a8a9aaabacadaeaf00";

fn id(n: u8) -> String {
    format!("{n:02x}").repeat(16)
}

#[test]
fn a_remote_becomes_the_vectors_address() {
    let v: Json = serde_json::from_str(include_str!("fixtures/vectors.json")).unwrap();
    let pairs = v["repository_addresses"].as_array().expect("the revision 10 vectors have the pairs");
    assert!(pairs.len() >= 8);
    for pair in pairs {
        let (remote, address) = (pair["remote"].as_str().unwrap(), pair["address"].as_str().unwrap());
        assert_eq!(repository_address(remote).as_deref(), Some(address), "{remote}");
        // An address is its own remote: read again it does not change.
        if !address.starts_with('/') {
            assert_eq!(repository_address(&format!("https://{address}")).as_deref(), Some(address), "{address} as an https remote");
        }
    }
}

#[test]
fn what_names_no_repository_gives_none_and_the_other_forms_are_checked() {
    for remote in ["", "  ", "git@:x", "https://", "https://host", "https://host/", "C:\\repos\\tool", "C:/repos/tool", "host", "ht tp://x/y", "https://host/a\nb"] {
        assert_eq!(repository_address(remote), None, "{remote:?}");
    }
    for ok in ["/a", "/a/b", "/a b/c", "/run~2", "/data/~v/x"] {
        assert!(is_folder_address(ok), "{ok}");
    }
    for bad in ["", "/", "a/b", "/a/", "/a//b", "/a/./b", "/a/../b", "~/a", "/a\\b"] {
        assert!(!is_folder_address(bad), "{bad}");
    }
    for ok in ["a", "a/b", "src/x y", "run~2", "~"] {
        assert!(is_repo_path(ok), "{ok}");
    }
    for bad in ["", "/a", "a/", "a//b", "./a", "a/../b", "a\\b"] {
        assert!(!is_repo_path(bad), "{bad}");
    }
}

fn record(kind: &str, id: &str, fields: &[(&str, &str)]) -> Record {
    let mut r = Record { kind: kind.into(), id: id.into(), ..Record::default() };
    for (name, value) in fields {
        r.fields.insert((*name).into(), Value::Text((*value).into()));
    }
    r
}

/// A store holding the records, as a read gave them.
fn store_of(records: Vec<Record>) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("shared"), WS, ME).unwrap();
    store.apply_read(&crate::ReadAnswer { whole: true, records, since: Some("1".into()), ..crate::ReadAnswer::default() });
    (dir, store)
}

fn pointer(n: u8, node: &str, kind: &str, address: &str, path: Option<&str>) -> Record {
    let mut fields = vec![("node", node), ("type", kind), ("address", address)];
    fields.extend(path.map(|p| ("path", p)));
    record("pointer", &id(n), &fields)
}

fn at<'a>(folder: &'a str, path: &'a str, remotes: &'a [String]) -> Place<'a> {
    Place { folder, path, remotes }
}

fn remotes(of: &[&str]) -> Vec<String> {
    of.iter().map(|s| s.to_string()).collect()
}

/// The pointer, ended.
fn ended(mut pointer: Record) -> Record {
    pointer.fields.insert("state".into(), Value::Text("ended".into()));
    pointer
}

#[test]
fn the_most_specific_folder_wins_across_folder_and_repository_pointers() {
    let (a, b, c, gone) = (id(0xa0), id(0xa1), id(0xa2), id(0xa3));
    let (_dir, store) = store_of(vec![
        record("node", &a, &[("type", "project"), ("name", "Whole repo")]),
        record("node", &b, &[("type", "project"), ("name", "A folder of it")]),
        record("node", &c, &[("type", "project"), ("name", "A folder of the checkout")]),
        record("node", &gone, &[("type", "project"), ("name", "Old"), ("state", "retired")]),
        // The whole repository, and a deeper folder of it named by path, and the checkout's own folder above both.
        pointer(1, &a, "repository", "forge.example/acme/widget", None),
        pointer(2, &b, "repository", "https://Forge.Example/Acme/Widget.git", Some("docs/guide")),
        pointer(3, &c, "folder", "/work/tool", None),
        pointer(4, &gone, "folder", "/work/tool/docs/guide/deep", None),
        // A pointer that ended is where the content was, and holds nothing.
        ended(pointer(5, &c, "repository", "forge.example/acme/widget", Some("docs/guide/deep"))),
        ended(pointer(6, &c, "folder", "/work/tool/src", None)),
    ]);
    let r = remotes(&["git@forge.example:acme/widget.git"]);
    // At the checkout's top: the folder pointer names /work/tool (depth 2), the repository pointer the same folder (a, depth 2): a tie.
    assert_eq!(owner(&store, &at("/work/tool", "", &r)), Owner::Several(vec![a.clone(), c.clone()]));
    // In docs/guide: the path pointer names the folder it is in, deeper than both.
    assert_eq!(owner(&store, &at("/work/tool/docs/guide", "docs/guide", &r)), Owner::Node(b.clone()));
    // Below it: still b; the retired node's pointer is left out.
    assert_eq!(owner(&store, &at("/work/tool/docs/guide/deep", "docs/guide/deep", &r)), Owner::Node(b.clone()));
    // The ended pointers of c name deeper folders and are no owner: a folder under them is still b's, and src is the tie as before.
    // In another folder of the checkout, only the whole-repository and the checkout's folder pointers hold it, the same depth.
    assert_eq!(owner(&store, &at("/work/tool/src", "src", &r)), Owner::Several(vec![a.clone(), c.clone()]));
    // A second checkout of the same repository elsewhere: any remote matches, and the folder pointer does not.
    assert_eq!(owner(&store, &at("/other/widget", "", &remotes(&["https://forge.example/acme/widget", "https://example.org/mirror"]))), Owner::Node(a.clone()));
    // A checkout of another repository, or no checkout, with no folder pointer above it: no one.
    assert_eq!(owner(&store, &at("/other/else", "", &remotes(&["https://forge.example/acme/other"]))), Owner::None);
    assert_eq!(owner(&store, &at("/work/toolbox", "", &[])), Owner::None);
    // A folder pointer holds only whole parts of a path: /work/tool does not hold /work/tool2.
    assert_eq!(owner(&store, &at("/work/tool2", "", &[])), Owner::None);
}

#[test]
fn a_pointer_that_cannot_be_read_holds_nothing_and_a_nodes_pointers_are_one_owner() {
    let (a, b) = (id(0xb0), id(0xb1));
    let (_dir, store) = store_of(vec![
        record("node", &a, &[("type", "project"), ("name", "A")]),
        record("node", &b, &[("type", "project"), ("name", "B")]),
        pointer(1, &a, "folder", "relative/path", None),
        pointer(2, &a, "folder", "/work/x/", None),
        pointer(3, &a, "repository", "forge.example/q/r", Some("../up")),
        pointer(4, &b, "repository", "not a remote", None),
        pointer(5, &b, "slack", "/work/x", None),
        // No node of that id at all.
        pointer(6, &id(0xee), "folder", "/work/x", None),
    ]);
    let r = remotes(&["https://forge.example/q/r"]);
    // The trailing slash of a stored folder address is read away; the unreadable ones and the others' types hold nothing.
    assert_eq!(owner(&store, &at("/work/x", "", &r)), Owner::Node(a.clone()));
    assert_eq!(owner(&store, &at("/elsewhere", "", &r)), Owner::None);
}

#[test]
fn a_stored_path_is_read_as_a_remote_is_before_it_is_compared_and_a_tilde_in_a_name_is_a_name() {
    let (a, b) = (id(0xc0), id(0xc1));
    let (_dir, store) = store_of(vec![
        record("node", &a, &[("type", "project"), ("name", "A")]),
        record("node", &b, &[("type", "project"), ("name", "B")]),
        // Another client's forms: a trailing slash and a doubled one in a path, and a folder with `~` inside a name.
        pointer(1, &a, "repository", "forge.example/q/r", Some("src/")),
        pointer(2, &a, "repository", "forge.example/q/r", Some("lib//deep")),
        pointer(3, &b, "folder", "/work/run~2", None),
    ]);
    let r = remotes(&["https://forge.example/q/r"]);
    assert_eq!(owner(&store, &at("/p/src/x", "src/x", &r)), Owner::Node(a.clone()));
    assert_eq!(owner(&store, &at("/p/lib/deep", "lib/deep", &r)), Owner::Node(a.clone()));
    assert_eq!(owner(&store, &at("/p", "", &r)), Owner::None, "a folder above the path is not held");
    assert_eq!(owner(&store, &at("/work/run~2/sub", "", &[])), Owner::Node(b));
}

#[test]
fn a_remote_matches_ignoring_the_case_of_its_path_on_either_side() {
    let a = id(0xd0);
    let (_dir, store) = store_of(vec![
        record("node", &a, &[("type", "project"), ("name", "A")]),
        pointer(1, &a, "repository", "https://Forge.Example/Acme/Widget.jl.git", None),
    ]);
    // The pointer is made of capitals and the remote of others, and the other way round.
    assert_eq!(owner(&store, &at("/p", "", &remotes(&["git@forge.example:acme/widget.jl.git"]))), Owner::Node(a.clone()));
    assert_eq!(owner(&store, &at("/p", "", &remotes(&["ssh://git@FORGE.EXAMPLE/ACME/WIDGET.JL"]))), Owner::Node(a.clone()));
    assert_eq!(owner(&store, &at("/p", "", &remotes(&["git@forge.example:acme/widget.git"]))), Owner::None);
}

/// A repository's checkout among the sessions' places: one with a remote of the address in any form, whatever its capitals,
/// given by its top folder also for a session below it; of several the first top folder by its bytes; none otherwise.
#[test]
fn a_repositorys_checkout_is_the_first_top_folder_whose_remotes_hold_its_address() {
    let address = "forge.example/acme/widget";
    for remote in ["https://forge.example/acme/widget.git", "ssh://git@forge.example:22/acme/widget", "git@Forge.Example:Acme/Widget.git"] {
        let r = remotes(&["https://forge.example/acme/mirror", remote]);
        assert_eq!(checkout_of(address, &[at("/work/widget", "", &r)]).as_deref(), Some("/work/widget"), "{remote}");
        assert_eq!(checkout_of("https://FORGE.example/ACME/widget.git", &[at("/work/widget", "", &r)]).as_deref(), Some("/work/widget"), "{remote}");
    }
    let r = remotes(&["https://forge.example/acme/widget"]);
    assert_eq!(checkout_of(address, &[at("/work/widget/src/deep", "src/deep", &r)]).as_deref(), Some("/work/widget"));
    let other = remotes(&["https://forge.example/acme/widget2"]);
    let places = [at("/a/other", "", &other), at("/work/widget-b/src", "src", &r), at("/work/widget-a", "", &r), at("/work/Widget", "", &r), at("/work/widget-a/z", "z", &r)];
    assert_eq!(checkout_of(address, &places).as_deref(), Some("/work/Widget"), "the first by its bytes, not the first asked");
    assert_eq!(checkout_of(address, &places[..3]).as_deref(), Some("/work/widget-a"));
    // No match: another repository, no remote, an address that names no repository, a path that is not the folder's end.
    assert_eq!(checkout_of(address, &places[..1]), None);
    assert_eq!(checkout_of(address, &[at("/work/widget", "", &[])]), None);
    assert_eq!(checkout_of("not a repository", &places), None);
    assert_eq!(checkout_of(address, &[at("/work/widget", "src", &r)]), None);
}
