//! The folded comparison of the home folder and the repository top, a folder index whose text leads out, and a target
//! through a symlinked folder that the refusal names. The fixture and the request helpers are `links_tests.rs`'s.

use super::tests::{body_text, fixture, get, git, r3, serve, widened, write, Fixture};
use super::*;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;

fn raw(b: &[u8]) -> &Path {
    Path::new(std::ffi::OsStr::from_bytes(b))
}

/// A site whose bounds name `home` as the home folder, with the fixture's mount folder.
fn site_of(f: &Fixture, home: PathBuf) -> Site {
    Site {
        content_root: f.repo.join("site"),
        url_root: f.repo.clone(),
        bounds: Bounds { home: Some(home), ..f.bounds.clone() },
        git: None,
        pin: None,
    }
}

/// Exercise the real final-open walker after a swap in the gap following the base identity check.
#[test]
fn a_decision_file_open_uses_the_pin_after_a_row_or_ancestor_swap() {
    use std::io::Read;
    use std::os::fd::AsFd;
    for ancestor in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let parent = tmp.path().join("parent");
        let row = parent.join("row");
        let other = tmp.path().join("other");
        let other_row = other.join("row");
        for base in [&row, &other_row] {
            std::fs::create_dir_all(base.join("assets")).unwrap();
        }
        std::fs::write(row.join("assets/page.html"), "original").unwrap();
        std::fs::write(other.join("row/assets/page.html"), "other row").unwrap();
        let site = Site::decision(&row).unwrap();
        let pin = site.pin.as_ref().unwrap();
        assert_eq!(sot_platform::host::dir_identity(&row).unwrap(), pin.identity().unwrap());
        let replaced = if ancestor { &parent } else { &row };
        std::fs::rename(replaced, tmp.path().join("moved")).unwrap();
        let target = if ancestor { other.clone() } else { other.join("row") };
        symlink(target, replaced).unwrap();
        assert_eq!(std::fs::read_to_string(row.join("assets/page.html")).unwrap(), "other row");
        let mut file = open_beneath_fd(pin.as_fd(), Path::new("assets/page.html")).unwrap();
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        assert_eq!(text, "original", "the final open stays on the original row (ancestor={ancestor})");
    }
}

/// A site opened the way a folder's own page is served: the content root is its url root, with git attached.
async fn site_root(f: &Fixture) -> Site {
    let mut site = Site::open(f.repo.join("site"), f.repo.clone(), false).await;
    site.bounds = f.bounds.clone();
    site
}

#[test]
fn starts_with_folded_is_equal_or_folded_by_whole_component() {
    assert!(starts_with_folded(Path::new("/a/b/c"), Path::new("/a/b")));
    assert!(starts_with_folded(Path::new("/a/b"), Path::new("/a/b")));
    assert!(starts_with_folded(Path::new("/A/B/c"), Path::new("/a/b")));
    assert!(starts_with_folded(Path::new("/x/Ä/f"), Path::new("/x/ä")));
}

#[test]
fn starts_with_folded_is_not_a_string_prefix() {
    assert!(!starts_with_folded(Path::new("/a/bc"), Path::new("/a/b")));
    assert!(!starts_with_folded(Path::new("/a/BC"), Path::new("/a/b")));
    assert!(!starts_with_folded(Path::new("/a"), Path::new("/a/b")));
}

#[test]
fn starts_with_folded_compares_a_name_that_is_not_utf8_exactly() {
    assert!(starts_with_folded(raw(b"/x/\xff/f"), raw(b"/x/\xff")));
    assert!(!starts_with_folded(raw(b"/x/A\xff/f"), raw(b"/x/a\xff")));
}

#[test]
fn base_for_refuses_the_home_folder_under_another_case_spelling() {
    let f = fixture();
    assert_eq!(f.bounds.base_for(&f.base.join("mnt/home/u/notes.txt")), Err("in the home folder"));
    assert_eq!(f.bounds.base_for(&f.base.join("mnt/Home/U/notes.txt")), Err("in the home folder"));
}

#[test]
fn judge_refuses_a_link_into_the_home_folder_under_another_case_spelling() {
    let f = fixture();
    let at = f.repo.join("h");
    symlink(f.base.join("mnt/home/u"), &at).unwrap();
    let site = site_of(&f, f.base.join("mnt/Home/U"));
    assert_eq!(judge(&site, &at, Path::new("h"), None).map(|_| ()), Err("the link points outside the bounds"));
}

#[test]
fn judge_refuses_a_link_into_the_repository_top_under_another_case_spelling() {
    let f = fixture();
    let site = site_of(&f, f.base.join("mnt/home/u"));
    let top = f.base.join("mnt/SHARE");
    let at = f.repo.join("data");
    assert_eq!(
        judge(&site, &at, Path::new("data"), Some(&top)).map(|_| ()),
        Err("the link points into the repository")
    );
}

#[test]
fn judge_refuses_a_file_in_the_repository_top_under_another_case_spelling() {
    let f = fixture();
    let site = site_of(&f, f.base.join("mnt/home/u"));
    let top = f.base.join("mnt/share/RESULTS/r1");
    let at = f.repo.join("data");
    let q = at.join("results/r1/movie.mp4");
    assert_eq!(judge(&site, &q, Path::new("data"), Some(&top)).map(|_| ()), Err("in the repository"));
}

/// A folder index that links straight out is refused with the link's R3 answer, as it always was.
#[tokio::test]
async fn a_folder_index_linking_out_is_r3_before_it_is_looked_up() {
    let f = fixture();
    std::fs::create_dir_all(f.repo.join("site/dir")).unwrap();
    symlink(f.base.join("outside/secret.txt"), f.repo.join("site/dir/index.html")).unwrap();
    git(&f.repo, &["add", "site/dir/index.html"]);
    let site = site_root(&f).await;
    let refusal = resolve_and_open(&site, "dir/").err().expect("a refusal");
    assert_eq!(refusal.status, "403 Forbidden");
    assert_eq!(refusal.body, r3("dir", "dir/index.html"));
}

/// The index's own text leads out of the site, though the file it names resolves inside the site through a link
/// below the folder: the text decides before the lookup, so the answer is R3 and no file is served.
#[tokio::test]
async fn a_folder_index_whose_text_leads_out_is_r3_though_it_resolves_inside() {
    let f = fixture();
    std::fs::create_dir_all(f.repo.join("site/sub")).unwrap();
    std::fs::create_dir_all(f.repo.join("site/dir")).unwrap();
    write(&f.repo.join("site/x"), b"inside");
    symlink(f.repo.join("site/sub"), f.base.join("outside/ln")).unwrap();
    symlink(f.base.join("outside/ln/../x"), f.repo.join("site/dir/index.html")).unwrap();
    git(&f.repo, &["add", "site/dir/index.html"]);
    let site = site_root(&f).await;
    let refusal = resolve_and_open(&site, "dir/").err().expect("a refusal");
    assert_eq!(refusal.status, "403 Forbidden");
    assert_eq!(refusal.body, r3("dir", "dir/index.html"));
}

/// A target that runs through a symlinked folder under a mount folder is refused, and the refusal names that folder
/// rather than suggesting the share is not mounted.
#[tokio::test]
async fn a_target_through_a_symlinked_folder_under_a_mount_folder_names_that_folder() {
    let f = fixture();
    symlink(&f.share, f.base.join("mnt/alias")).unwrap();
    symlink(f.base.join("mnt/alias/results"), f.repo.join("via")).unwrap();
    git(&f.repo, &["add", "via"]);
    let (addr, nonce, serial) = serve(widened(&f).await).await;
    let (st, _, body) = get(addr, &format!("/{nonce}/via/r1/movie.mp4"), &[]).await;
    let body = body_text(&body);
    assert_eq!(st, 403, "{body}");
    let named = format!(
        "the link's target runs through the symlinked folder {}/mnt/alias:",
        f.base.display()
    );
    assert!(body.contains(&named), "{body}");
    assert!(!body.contains("is its share mounted"), "{body}");
    remove_root(serial);
}

/// A shared grant's right covers the documents inside the site folder only: a page reached through a tracked link to a
/// share (which other people may write) is served, and its POST has neither the right nor the reply scope. A document inside the site folder has it,
/// through a folder index too.
#[tokio::test]
async fn a_shared_grant_has_no_right_or_scope_on_a_document_reached_through_a_link_out_of_the_site_folder() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let f = fixture();
    write(&f.share.join("results/r1/page.html"), b"<p>linked</p>");
    write(&f.repo.join("site/sub/index.html"), b"<p>sub</p>");
    const OWNER: u64 = 8_000_000_092;
    let nonce = set_root_scoped(OWNER, widened(&f).await, "site/index.html", ReplyScope::All, true).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move { let _ = handle_conn(stream, ServeMode::Prefix, PageVerbs::empty()).await; });
        }
    });
    let states = |path: String| async move {
        let body = r#"{"verb":"states"}"#;
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let head = format!("POST {path} HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        stream.write_all(head.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut raw)).await.unwrap().unwrap();
        let text = String::from_utf8(raw).unwrap();
        let json = serde_json::from_str::<serde_json::Value>(text.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        (json["shared"].clone(), json["reply_scope"].clone())
    };
    let (all, none) = (serde_json::json!({"scope": "all"}), serde_json::json!({"scope": "none"}));
    for inside in ["site/index.html", "site/sub/", "site/sub/index.html"] {
        assert_eq!(states(format!("/{nonce}/{inside}")).await, (serde_json::json!(true), all.clone()), "{inside}");
    }
    for outside in ["site/lnk/results/r1/page.html", "data/results/r1/page.html", "site/nothing.html"] {
        assert_eq!(states(format!("/{nonce}/{outside}")).await, (serde_json::json!(false), none.clone()), "{outside}");
    }
    remove_root(OWNER);
}

/// A page a shared grant reaches outside its site folder (a share another person may write) is served on the grant's own
/// address and sandboxed, so it has an opaque origin: it cannot read the framing page's address, and what it posts
/// carries `Origin: null`, which the channel refuses. A document inside the folder is not sandboxed, and nothing under a
/// shared grant exchanges.
#[tokio::test]
async fn a_document_outside_the_site_folder_is_served_sandboxed_under_a_shared_grant() {
    let f = fixture();
    write(&f.share.join("results/r1/page.html"), b"<p>linked</p>");
    write(&f.repo.join("site/sub/index.html"), b"<p>sub</p>");
    const OWNER: u64 = 8_000_000_093;
    let nonce = set_root_scoped(OWNER, widened(&f).await, "site/index.html", ReplyScope::All, true).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move { let _ = handle_conn(stream, ServeMode::Prefix, PageVerbs::empty()).await; });
        }
    });
    for inside in ["site/index.html", "site/sub/", "site/sub/index.html"] {
        let (status, head, _) = get(addr, &format!("/{nonce}/{inside}"), &[]).await;
        assert!(status == 200 && !head.contains("Content-Security-Policy"), "{inside}: {head}");
    }
    for outside in ["site/lnk/results/r1/page.html", "data/results/r1/page.html"] {
        let (status, head, body) = get(addr, &format!("/{nonce}/{outside}"), &[]).await;
        assert_eq!(status, 200, "{outside}: a shared grant exchanges nothing: {head}");
        assert!(head.contains("Content-Security-Policy: sandbox allow-scripts\r\n"), "{outside}: {head}");
        assert_eq!(body_text(&body), "<p>linked</p>");
    }
    let (status, head, _) = get(addr, &format!("/{nonce}/site/nothing.html"), &[]).await;
    assert_eq!(status, 404, "{head}");
    remove_root(OWNER);
}
