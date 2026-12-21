use super::*;

#[test]
fn path_within_root_is_component_based() {
    assert!(path_within_root(Path::new("/a/b/c"), Path::new("/a/b")));
    assert!(path_within_root(Path::new("/a/b"), Path::new("/a/b")));
    assert!(!path_within_root(Path::new("/a/bc"), Path::new("/a/b")));
}

#[cfg(windows)]
#[test]
fn path_within_root_accepts_verbatim_child() {
    assert!(path_within_root(
        &PathBuf::from(r"\\?\C:\Users\k\proj\src\lib.rs"),
        &PathBuf::from(r"C:\Users\k\proj")
    ));
}

/// A plain (non-verbatim) Windows path — what a `notify` watcher event
/// actually carries (`to_string_lossy()` off the raw OS path, never
/// canonicalized to `\\?\...`). This wasn't exercised until the
/// preview.changed per-connection fan-out filter (`server/events.rs`'s
/// `preview_changed_visible`) started depending on `path_within_root` for
/// exactly this shape — the OLD filter did a bare `/`-only string
/// `strip_prefix`, which a `\`-separated event path never matched at all.
#[cfg(windows)]
#[test]
fn path_within_root_accepts_plain_windows_child() {
    assert!(path_within_root(
        &PathBuf::from(r"C:\a\b\file.jl"),
        &PathBuf::from(r"C:\a\b")
    ));
    assert!(path_within_root(
        &PathBuf::from(r"C:\a\b\sub\file.jl"),
        &PathBuf::from(r"C:\a\b")
    ));
    // The lookalike-sibling rejection holds here too — component-based
    // comparison, not a string prefix.
    assert!(!path_within_root(
        &PathBuf::from(r"C:\a\bx\file.jl"),
        &PathBuf::from(r"C:\a\b")
    ));
}

/// Every op that writes at or beside a path a client names, asked at a place of a project: in the chat's own session, in a
/// session whose folder holds the chat's, and by a path that reaches the place through another link. Each write is refused
/// with one code and the words that say where the file really is, and nothing in the place changes; what is written for a
/// place's file in the chat's own folder (a note, a crop) still is, and a file reached through a link of an ordinary session
/// is sized as before.
#[cfg(unix)]
#[tokio::test]
async fn no_write_reaches_a_place_through_its_link() {
    use crate::rows::Workspace;
    use crate::session::Session;
    use serde_json::{json, Value};
    use sot_protocol::reply::HandlerOutput;
    use std::os::unix::fs::symlink;

    let scratch = |name: &str| {
        let dir = tempfile::Builder::new().prefix(name).tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap();
        (dir, path)
    };
    let ((_a, home), (_b, data), (_c, ordinary)) = (scratch("sot-chats-"), scratch("sot-run-"), scratch("sot-plain-"));
    let chat = home.join("atlas");
    std::fs::create_dir_all(chat.join("data")).unwrap();
    std::fs::create_dir(data.join("raw")).unwrap();
    std::fs::write(data.join("notes.txt"), "notes").unwrap();
    std::fs::write(data.join("doc.qmd"), "doc").unwrap();
    std::fs::write(data.join("nb.jl"), "### A Pluto.jl notebook ###\n").unwrap();
    image::RgbaImage::new(4, 4).save(data.join("fig.png")).unwrap();
    symlink(&data, chat.join("data/run3")).unwrap();
    // A way to the place that starts elsewhere, and a link whose own target goes through the place's.
    symlink(&chat, home.join("other-way")).unwrap();
    symlink(chat.join("data/run3/raw"), home.join("deeper")).unwrap();
    symlink(&data, ordinary.join("results")).unwrap();

    let workspaces = Workspaces::new();
    let row = |label: &str, folder: &Path| Workspace::from_label(label, folder.to_path_buf(), false, "none".into(), String::new(), String::new());
    let mut its_chat = row("chat", &chat);
    its_chat.project_chat = true;
    workspaces.insert(its_chat);
    workspaces.insert(row("above", &home));
    workspaces.insert(row("ordinary", &ordinary));
    // The place is a session's own folder too, as a repository's checkout is.
    workspaces.insert(row("its-own", &data));

    let session = Session::new();
    let pluto = crate::sidecars::pluto::Pluto::new(PathBuf::new(), PathBuf::new());
    let said = |out: anyhow::Result<HandlerOutput>| -> Value { out.unwrap()[0].0.payload.clone() };
    let standing = || {
        let mut found: Vec<_> = ["", "raw"].iter().flat_map(|sub| std::fs::read_dir(data.join(sub)).unwrap()).map(|e| e.unwrap().path()).collect();
        found.sort();
        (found, std::fs::read_to_string(data.join("notes.txt")).unwrap())
    };
    let scale = json!({ "axes": [{ "name": "x", "nm_per_px": 5.0 }, { "name": "y", "nm_per_px": 5.0 }], "unit": "nm" });
    let before = standing();
    for (row, node, path) in [
        ("chat", "files:data/run3", chat.join("data/run3")),
        ("above", "files:atlas/data/run3", chat.join("data/run3")),
        ("above", "files:other-way/data/run3", home.join("other-way/data/run3")),
    ] {
        let (asked, at) = (|name: &str| json!({ "node_id": format!("{node}/{name}"), "workspace_id": row }), |name: &str| path.join(name).to_str().unwrap().to_string());
        let with = |mut request: Value, member: &str, value: Value| {
            request[member] = value;
            request
        };
        let answers = [
            ("a save", "notes.txt", said(super::super::io_ops::handle_file_write(7, with(asked("notes.txt"), "content", json!("x")), &session, &workspaces).await)),
            ("a new file", "new/deep.txt", said(super::super::io_ops::handle_file_write(7, with(asked("new/deep.txt"), "content", json!("x")), &session, &workspaces).await)),
            ("a new folder", "new", said(super::super::io_ops::handle_dir_create(7, asked("new"), &session, &workspaces).await)),
            ("a delete", "notes.txt", said(super::super::io_ops::handle_file_delete(7, asked("notes.txt"), &session, &workspaces).await)),
            ("a pixel size", "fig.png", said(super::super::preview::scale::handle_preview_set_scale(7, with(asked("fig.png"), "physical_scale", scale.clone()), &session, &workspaces).await)),
            ("an upload", "up.bin", said(super::super::transfer::handle_file_upload(7, json!({ "dir": path, "name": "up.bin", "offset": 0, "total": 1, "eof": true, "data_b64": "eA==" }), &workspaces).await)),
            ("a render", "doc.qmd", said(crate::pages::ops::handle_quarto_open(7, json!({ "path": at("doc.qmd"), "execute": false }), &session, &workspaces).await)),
            ("a notebook", "nb.jl", said(crate::sidecars::ops::handle_pluto_open(7, json!({ "path": at("nb.jl") }), &session, &pluto, &workspaces).await)),
        ];
        for (what, name, answer) in answers {
            assert_eq!(answer["code"], PLACE_READ_ONLY, "{what} at {node}: {answer}");
            assert_eq!(answer["error"], json!(format!("a place is read-only here; this is really {}", data.join(name).display())), "{what} at {node}");
            assert_eq!(standing(), before, "{what} at {node}");
        }
    }
    let answer = said(super::super::transfer::handle_file_upload(7, json!({ "dir": home.join("deeper"), "name": "up.bin", "offset": 0, "total": 1, "eof": true, "data_b64": "eA==" }), &workspaces).await);
    assert_eq!((answer["code"].as_str(), standing()), (Some(PLACE_READ_ONLY), before.clone()), "{answer}");

    // A place's file is read, and what is written of it goes in the chat's own folder.
    let read = said(super::super::io_ops::handle_file_read(7, json!({ "node_id": "files:data/run3/notes.txt", "workspace_id": "chat" }), &session, &workspaces).await);
    assert_eq!(read["content"], "notes", "{read}");
    let note = said(super::super::concept_ops::handle_concept_write(7, json!({ "target": "data/run3/notes.txt", "content": "n", "workspace_id": "chat" }), &session, &workspaces).await);
    let crop = said(super::super::preview::crop::handle_image_crop(7, json!({ "node_id": "files:data/run3/fig.png", "x": 0, "y": 0, "w": 2, "h": 2, "workspace_id": "chat" }), &session, &workspaces).await);
    for (what, answer) in [("a note", note), ("a crop", crop)] {
        assert!(answer["path"].as_str().is_some_and(|p| Path::new(p).starts_with(&chat)), "{what}: {answer}");
    }
    assert_eq!(standing(), before);
    // Results on other storage, linked into an ordinary session's folder, are sized beside the image as before.
    let sized = said(super::super::preview::scale::handle_preview_set_scale(7, json!({ "node_id": "files:results/fig.png", "physical_scale": scale, "workspace_id": "ordinary" }), &session, &workspaces).await);
    assert!(sized.get("error").is_none() && data.join("fig.png.scale.json").is_file(), "{sized}");
}
