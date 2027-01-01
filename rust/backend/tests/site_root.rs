#![cfg(unix)]
//! Which folder a page `docs.open` serves, through a real `sotd` whose home is its project root, the shape of a
//! daemon started with `--project-root $HOME`. A page, an index page and a folder opened directly are served from the
//! site they belong to, so the assets their relative links name load. The walk to the site never leaves the page's
//! repository and never takes in the home folder, and a page directly in it is refused (ADR 0024, amendment
//! 2026-10-16).

#[allow(dead_code, reason = "the shared fixture serves more suites than this one uses")]
mod support;

use std::path::Path;
use std::time::Duration;

use serde_json::json;
use sot_protocol::{op, HelloReq};
use support::{call, poll_until, try_connect, Conn, Env, BOUND};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A daemon whose home is its project root, with page servers bound where the OS assigns.
fn daemon(tag: &str) -> Env {
    let env = Env::new(tag);
    let home = env.daemon_project_root.to_string_lossy().into_owned();
    env.spawn_sotd_with_env(&[("SOT_DOCS_PORT", "0"), ("SOT_VIDEO_PORT", "0"), ("HOME", &home), ("USERPROFILE", &home)]);
    env
}

/// A window's connection: its hello names the window's host and `instance`.
async fn window(env: &Env) -> Conn {
    let stream = poll_until(|| try_connect(&env.socket_path), BOUND, "sotd's socket to accept a connection").await;
    let mut conn = tokio::io::BufReader::new(stream);
    let hello = HelloReq {
        instance: Some("window-i".into()),
        name: Some("fe@host-a".to_string()),
        ..HelloReq::this_process("client-w", "fe", Some("host-a".to_string())).expect("this process's account")
    };
    let reply = call(&mut conn, 1, op::HELLO, serde_json::to_value(&hello).expect("a hello")).await;
    assert!(reply.payload.get("error").is_none(), "hello refused: {:?}", reply.payload);
    conn
}

/// `docs.open` of `path`: the reply's payload.
async fn open_reply(conn: &mut Conn, id: u64, path: &Path) -> serde_json::Value {
    call(conn, id, op::DOCS_OPEN, json!({ "path": path })).await.payload
}

/// `docs.open` of `path`: the page's URL.
async fn open(conn: &mut Conn, id: u64, path: &Path) -> String {
    let reply = open_reply(conn, id, path).await;
    let url = reply["url"].as_str().unwrap_or_else(|| panic!("docs.open {}: {reply}", path.display()));
    url.to_string()
}

/// The status a browser is answered for `link` on the page at `page`: `link` resolves against the page's URL as a
/// browser resolves it, a `..` stopping at the origin's `/`, and a `/` link at the origin's root. A dedicated origin's
/// page URL carries its secret, which each request repeats.
async fn status(page: &str, link: &str) -> u16 {
    status_of(page, link, None).await
}

/// The same for what a browser says it asks for (`Sec-Fetch-Dest`).
async fn status_of(page: &str, link: &str, dest: Option<&str>) -> u16 {
    let rest = page.strip_prefix("http://127.0.0.1:").expect("a loopback page URL");
    let (port, path) = rest.split_once('/').expect("a path");
    let (path, secret) = path.split_once("?secret=").map_or((path, String::new()), |(p, s)| (p, format!("?secret={s}")));
    let port: u16 = port.parse().expect("a port");
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    let link = link.strip_prefix('/').map_or(link, |l| {
        parts.clear();
        l
    });
    for seg in link.split('/') {
        match seg {
            "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.expect("the page server");
    let dest = dest.map(|dest| format!("Sec-Fetch-Dest: {dest}\r\n")).unwrap_or_default();
    let request = format!("GET /{}{secret} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{dest}Connection: close\r\n\r\n", parts.join("/"));
    stream.write_all(request.as_bytes()).await.expect("a request");
    let mut reply = Vec::new();
    tokio::time::timeout(BOUND, stream.read_to_end(&mut reply)).await.expect("a reply within the bound").expect("read");
    let reply = String::from_utf8_lossy(&reply);
    reply.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or_else(|| panic!("no status in {reply:?}"))
}

fn write(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("mkdir");
    std::fs::write(path, body).expect("write");
}

/// A git repository at `dir`.
fn repo(dir: &Path) {
    std::fs::create_dir_all(dir).expect("mkdir");
    let mut git = std::process::Command::new("git");
    git.args(["init", "-q"]).arg(dir).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE");
    sot_platform::test_wait::run_within(&mut git, BOUND).ok();
}

/// A project log in a repository: one site with index pages inside it (`journal/`, each campaign's) and a folder with
/// none between (`experiments/`).
fn project_log(env: &Env) -> std::path::PathBuf {
    repo(&env.daemon_project_root.join("code/project"));
    let log = env.daemon_project_root.join("code/project/project-log");
    let css = |up: &str| {
        format!("<link rel=\"stylesheet\" href=\"{up}assets/site.css\"><script src=\"{up}assets/site.js\">")
    };
    write(&log.join("index.html"), &css(""));
    write(&log.join("assets/site.css"), "p {}");
    write(&log.join("assets/site.js"), "");
    write(&log.join("journal/index.html"), &css("../"));
    write(&log.join("experiments/camp/index.html"), &css("../../"));
    write(&log.join("experiments/camp/run.html"), &css("../../"));
    log
}

/// The field red: a campaign page opened directly was served from its campaign folder, whose index ended the walk
/// below the index-less `experiments/`, and lost the log's CSS and scripts. It is served from the log now.
#[tokio::test]
async fn a_campaign_page_opened_directly_loads_the_log_assets() {
    let env = daemon("siteroot-camp");
    let log = project_log(&env);
    let mut w = window(&env).await;
    let run = open(&mut w, 2, &log.join("experiments/camp/run.html")).await;
    let assets = (status(&run, "../../assets/site.css").await, status(&run, "../../assets/site.js").await);
    assert_eq!(assets, (200, 200), "a campaign page's assets: {run}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// An index page opened directly, or its folder, was always served from that folder. Each is served from the site it
/// belongs to, at the folder's place there; the front page is served as before.
#[tokio::test]
async fn an_index_page_opened_directly_loads_its_site_assets() {
    let env = daemon("siteroot-index");
    let log = project_log(&env);
    let mut w = window(&env).await;
    let camp = open(&mut w, 2, &log.join("experiments/camp/index.html")).await;
    assert_eq!(status(&camp, "../../assets/site.css").await, 200, "a campaign's index page: {camp}");
    let journal = open(&mut w, 3, &log.join("journal/index.html")).await;
    assert_eq!(status(&journal, "../assets/site.css").await, 200, "the journal's index page: {journal}");
    let front = open(&mut w, 4, &log.join("index.html")).await;
    assert_eq!(status(&front, "assets/site.css").await, 200, "the front page: {front}");
    let folder = open(&mut w, 5, &log.join("journal")).await;
    assert_eq!(status(&folder, "../assets/site.css").await, 200, "the journal's folder: {folder}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A report in a repository with no index page of its own was served from the first folder above it holding one, here
/// a folder of several repositories, so its page could read another repository's files. The walk ends at the top of
/// the page's repository.
#[tokio::test]
async fn a_site_never_leaves_its_repository() {
    let env = daemon("siteroot-repo");
    let code = env.daemon_project_root.join("code");
    write(&code.join("index.html"), "<p>code</p>");
    write(&code.join("other/notes.txt"), "notes");
    repo(&code.join("report"));
    write(&code.join("report/results/run7/report.html"), "<img src=\"f.png\">");
    write(&code.join("report/results/run7/f.png"), "png");
    let mut w = window(&env).await;
    let report = open(&mut w, 2, &code.join("report/results/run7/report.html")).await;
    assert_eq!(status(&report, "f.png").await, 200, "the report's own figure: {report}");
    assert_eq!(status(&report, "../../../other/notes.txt").await, 404, "a file outside its repository: {report}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A page with no index between it and an index page in the home folder was served from the home folder, so its page
/// could read the ssh keys there. The walk to its site stops below the home folder.
#[tokio::test]
async fn a_site_never_takes_in_the_home_folder() {
    let env = daemon("siteroot-home");
    let home = &env.daemon_project_root;
    write(&home.join("index.html"), "<p>home</p>");
    write(&home.join(".ssh/id_test"), "key");
    write(&home.join("downloads/bundle/page.html"), "<p>page</p>");
    let mut w = window(&env).await;
    let page = open(&mut w, 2, &home.join("downloads/bundle/page.html")).await;
    assert_eq!(status(&page, "page.html").await, 200, "the page itself: {page}");
    assert_eq!(status(&page, "../../.ssh/id_test").await, 404, "a file in the home folder: {page}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A page directly in the home folder was served from the home folder, keys and all. No site root holds the home
/// folder, so the open is refused and says why.
#[tokio::test]
async fn a_page_in_the_home_folder_is_refused() {
    let env = daemon("siteroot-homepage");
    let home = &env.daemon_project_root;
    write(&home.join(".ssh/id_test"), "key");
    write(&home.join("report.html"), "<p>report</p>");
    let mut w = window(&env).await;
    let reply = open_reply(&mut w, 2, &home.join("report.html")).await;
    assert_eq!(reply["code"], "home_folder", "a page in the home folder: {reply}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A source tree with an index page of its own, and its build below: `dist/index.html` loads `/assets/` root-relative.
/// The page's origin is the build, as before the site walk: its assets load and the source tree's untracked files
/// are not on it.
fn vite_project(env: &Env) -> std::path::PathBuf {
    let app = env.daemon_project_root.join("code/app");
    repo(&app);
    write(&app.join("index.html"), "<script type=\"module\" src=\"/src/main.js\"></script>");
    write(&app.join(".env.local"), "VITE_API_KEY=secret");
    write(&app.join("dist/index.html"), "<script src=\"/assets/index-a.js\"></script><link href=\"/assets/index-a.css\">");
    write(&app.join("dist/assets/index-a.js"), "");
    write(&app.join("dist/assets/index-a.css"), "p {}");
    app
}

/// The review's blocker: a root-relative build below a source index page was rooted at the source tree, so its assets
/// 404ed and the origin served `.env.local`.
#[tokio::test]
async fn a_root_relative_build_below_a_source_index_is_its_own_origin() {
    let env = daemon("siteroot-vite");
    let app = vite_project(&env);
    let mut w = window(&env).await;
    for (id, entry) in [(2, app.join("dist/index.html")), (3, app.join("dist"))] {
        let page = open(&mut w, id, &entry).await;
        let assets = (status(&page, "/assets/index-a.js").await, status(&page, "/assets/index-a.css").await);
        assert_eq!(assets, (200, 200), "the build's assets: {page}");
        assert_eq!(status(&page, "/.env.local").await, 404, "the source tree's secret: {page}");
    }
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A Jekyll site: a front-matter `index.html` at the top and the built `_site/index.html` loading `/css/main.css`.
#[tokio::test]
async fn a_jekyll_build_below_a_source_index_loads_its_css() {
    let env = daemon("siteroot-jekyll");
    let blog = env.daemon_project_root.join("code/blog");
    repo(&blog);
    write(&blog.join("index.html"), "---\n---\n<p>home</p>");
    write(&blog.join("_site/index.html"), "<link href=\"/css/main.css\">");
    write(&blog.join("_site/css/main.css"), "p {}");
    let mut w = window(&env).await;
    let page = open(&mut w, 2, &blog.join("_site/index.html")).await;
    assert_eq!(status(&page, "/css/main.css").await, 200, "the built site's css: {page}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A Franklin `__site` served from its own folder and from a page below it, each root-relative.
#[tokio::test]
async fn a_franklin_site_serves_its_css_from_every_page() {
    let env = daemon("siteroot-franklin");
    let site = env.daemon_project_root.join("code/lab/__site");
    repo(&env.daemon_project_root.join("code/lab"));
    let css = "<link href=\"/css/x.css\">";
    write(&site.join("index.html"), css);
    write(&site.join("blog/index.html"), css);
    write(&site.join("blog/post.html"), css);
    write(&site.join("css/x.css"), "p {}");
    let mut w = window(&env).await;
    for (id, page) in ["index.html", "blog/index.html", "blog/post.html"].into_iter().enumerate() {
        let url = open(&mut w, 2 + id as u64, &site.join(page)).await;
        assert_eq!(status(&url, "/css/x.css").await, 200, "{page}: {url}");
    }
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A file opens at its own name, so an index page spelled `index.htm` or `INDEX.HTML` is a page like any other; only
/// the folder rule's `index.html` opens at its folder's URL.
#[tokio::test]
async fn a_page_named_like_an_index_opens_at_its_own_name() {
    let env = daemon("siteroot-indexname");
    let docs = env.daemon_project_root.join("code/docs");
    repo(&docs);
    write(&docs.join("a/index.htm"), "<link href=\"x.css\">");
    write(&docs.join("a/x.css"), "p {}");
    write(&docs.join("b/INDEX.HTML"), "<link href=\"x.css\">");
    write(&docs.join("b/x.css"), "p {}");
    let mut w = window(&env).await;
    for (id, page) in ["a/index.htm", "b/INDEX.HTML"].into_iter().enumerate() {
        let url = open(&mut w, 2 + id as u64, &docs.join(page)).await;
        let itself = url.rsplit('/').next().expect("a last segment");
        assert_eq!((status(&url, itself).await, status(&url, "x.css").await), (200, 200), "{page}: {url}");
    }
    drop(w);
    env.kill_daemon_bounded().await;
}

/// The root a page is narrowed to shows in its own URL, and the page can read the URL, so it must not depend on a
/// file outside the site: a link through a symlink out of the build never narrows by its target, present or missing.
#[tokio::test]
async fn a_link_out_of_the_build_does_not_change_the_page_url() {
    let env = daemon("siteroot-oracle");
    let app = vite_project(&env);
    let outside = env.home_root.join("ext-target");
    write(&app.join("dist/index.html"), "<link href=\"/ext/key\"><script src=\"/assets/index-a.js\"></script>");
    std::os::unix::fs::symlink(&outside, app.join("dist/ext")).expect("symlink");
    let mut w = window(&env).await;
    let path = |url: &str| url.split_once("?secret=").expect("a pool URL").0.rsplit_once('/').expect("a path").0.to_string();
    let missing = open(&mut w, 2, &app.join("dist/index.html")).await;
    write(&outside.join("key"), "key");
    let present = open(&mut w, 3, &app.join("dist/index.html")).await;
    assert_eq!(
        path(&missing).split_once('/').map(|x| x.1.to_string()),
        path(&present).split_once('/').map(|x| x.1.to_string()),
        "{missing} vs {present}"
    );
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A build whose first links are a folder URL and a missing icon is still rooted at the build.
#[tokio::test]
async fn a_build_whose_first_links_are_no_files_is_still_its_own_origin() {
    let env = daemon("siteroot-firstlinks");
    let app = vite_project(&env);
    write(
        &app.join("dist/index.html"),
        "<a href=\"/about/\"><link rel=\"icon\" href=\"/missing.ico\"><script src=\"/assets/index-a.js\"></script>",
    );
    let mut w = window(&env).await;
    let page = open(&mut w, 2, &app.join("dist/index.html")).await;
    assert_eq!(status(&page, "/assets/index-a.js").await, 200, "the build's script: {page}");
    assert_eq!(status(&page, "/.env.local").await, 404, "the source tree's secret: {page}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A symlink to `/` inside the build let a link spell the build's absolute path and still resolve to a file in it, so
/// the page's URL confirmed a guess at where it sits on disk. A link narrows only along a path with no symlink.
#[tokio::test]
async fn a_right_guess_of_the_pages_absolute_path_gives_the_same_url() {
    let env = daemon("siteroot-guess");
    let app = vite_project(&env);
    std::os::unix::fs::symlink("/", app.join("dist/ext")).expect("symlink");
    let dist = app.join("dist").canonicalize().expect("dist");
    let mut urls = Vec::new();
    for (id, guess) in [(2, dist.clone()), (3, dist.join("wrong"))] {
        let link = format!("/ext{}/assets/index-a.js", guess.display());
        write(&app.join("dist/index.html"), &format!("<script src=\"{link}\"></script>"));
        let mut w = window(&env).await;
        let url = open(&mut w, id, &app.join("dist/index.html")).await;
        urls.push(url.split_once('/').map(|x| x.1.to_string()).and_then(|r| r.split_once('/').map(|x| x.1.split('?').next().unwrap().to_string())));
    }
    assert_eq!(urls[0], urls[1], "a right and a wrong guess");
    env.kill_daemon_bounded().await;
}

/// A page with thousands of links that name nothing opens within a bound: each distinct plain link costs a few stats
/// per folder on the walk, so the links tried are capped.
#[tokio::test]
async fn a_page_of_many_missing_links_opens_within_a_bound() {
    let env = daemon("siteroot-manylinks");
    let app = vite_project(&env);
    let links: String = (0..17_000).map(|i| format!("<link href=\"/missing-{i}.css\">")).collect();
    write(&app.join("a/b/c/d/index.html"), &links);
    let mut w = window(&env).await;
    let started = std::time::Instant::now();
    open(&mut w, 2, &app.join("a/b/c/d/index.html")).await;
    assert!(started.elapsed() < std::time::Duration::from_secs(2), "took {:?}", started.elapsed());
    drop(w);
    env.kill_daemon_bounded().await;
}

/// `docs.open` of `path` for the home base's slot, asking for every session's reply as the window does: the page's URL.
async fn open_home(conn: &mut Conn, id: u64, path: &Path) -> String {
    let reply = call(conn, id, op::DOCS_OPEN, json!({ "path": path, "slot": "home_base", "direct": { "scope": "all" } })).await.payload;
    reply["url"].as_str().unwrap_or_else(|| panic!("docs.open {}: {reply}", path.display())).to_string()
}

/// A slot open of a page that was opened before answers what an ordinary open of it answers, after what decides the
/// page's site moved: an index page appeared above it (with and without a repository), or a session was made on the
/// page's own folder, which bounds the walk. The grant held for the old site answered a URL that no longer served.
#[tokio::test]
async fn a_slot_open_after_the_sites_root_moves_serves_what_an_ordinary_open_serves() {
    let env = daemon("siteroot-slot-moves");
    let mut w = window(&env).await;
    let mut id = 2;
    for (case, in_repository, change) in [("an index appears above", false, "index"), ("the same in a repository", true, "index"), ("a session on the page's folder", true, "session")] {
        let site = env.daemon_project_root.join(format!("code/slot-{id}/site"));
        if in_repository {
            repo(site.parent().expect("a folder"));
        }
        // With no repository the page's own link would already widen its site; the page alone shows the move.
        write(&site.join("pages/home.html"), if in_repository { "<link href=\"../style.css\">" } else { "<p>home</p>" });
        write(&site.join("style.css"), "p {}");
        if change == "session" {
            write(&site.join("index.html"), "<p>front</p>");
        }
        let page = site.join("pages/home.html");
        let held = open_home(&mut w, id, &page).await;
        if change == "index" {
            write(&site.join("index.html"), "<p>front</p>");
        } else {
            let create = json!({ "label": "slot-first", "project_root": site.join("pages"), "runtime": "capsule", "agent": "none" });
            let made = call(&mut w, id + 1, op::WORKSPACE_CREATE, create).await.payload;
            assert!(made.get("error").is_none(), "{case}: {made}");
        }
        let again = open_home(&mut w, id + 2, &page).await;
        let ordinary = open(&mut w, id + 3, &page).await;
        assert_eq!(status(&again, "home.html").await, 200, "{case}: the page itself, held {held}, again {again}");
        assert_eq!(status(&again, "../style.css").await, status(&ordinary, "../style.css").await, "{case}: its stylesheet, again {again}, ordinary {ordinary}");
        id += 10;
    }
    drop(w);
    env.kill_daemon_bounded().await;
}

/// The page opened in a slot again keeps its URL; another page of another site ends it (the old URL answers 404).
#[tokio::test]
async fn a_slot_open_keeps_the_url_of_the_same_page_and_ends_it_for_another_site() {
    let env = daemon("siteroot-slot-keeps");
    let log = project_log(&env);
    let other = env.daemon_project_root.join("code/other/page.html");
    write(&other, "<p>other</p>");
    let mut w = window(&env).await;
    let first = open_home(&mut w, 2, &log.join("index.html")).await;
    assert_eq!(open_home(&mut w, 3, &log.join("index.html")).await, first, "the same page again");
    assert_eq!(status(&first, "index.html").await, 200);
    let second = open_home(&mut w, 4, &other).await;
    assert_ne!(second, first);
    assert_eq!(status(&second, "page.html").await, 200, "the new page: {second}");
    assert_eq!(status(&first, "index.html").await, 404, "the old URL ends: {first}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// The preview's grant of `path` for a window that keeps the pages at the URLs `keeps`: its URL, and how the page stands.
async fn open_preview(conn: &mut Conn, id: u64, path: &Path, keeps: &[&str]) -> (String, String) {
    let keeps: Vec<_> = keeps.iter().map(|url| url.split('/').nth(3).expect("the grant's name")).collect();
    let reply = call(conn, id, op::DOCS_OPEN, json!({ "path": path, "slot": "preview", "keeps": keeps })).await.payload;
    let said = |field: &str| reply[field].as_str().unwrap_or_else(|| panic!("{field} in {reply}")).to_string();
    (said("url"), said("stands"))
}

/// The preview's pages: the window names those it keeps and their URLs go on answering; the answer says how the page stands, the
/// same word until its file is another, also on the window's next connection.
#[tokio::test]
async fn a_window_keeps_the_previews_pages_it_names_and_hears_when_a_file_has_changed() {
    let env = daemon("siteroot-pages-kept");
    let page = |name: &str| env.daemon_project_root.join(format!("code/{name}/page.html"));
    for name in ["a", "b", "c"] {
        write(&page(name), "<p>first</p>");
        write(&page(name).with_file_name("data.txt"), name);
    }
    let mut w = window(&env).await;
    let (a, a_stands) = open_preview(&mut w, 2, &page("a"), &[]).await;
    assert_eq!(status_of(&a, "page.html", Some("document")).await, 200);
    let (b, _) = open_preview(&mut w, 3, &page("b"), &[&a]).await;
    assert_eq!((status(&a, "data.txt").await, status(&b, "data.txt").await), (200, 200), "a page kept can still fetch");
    drop(w);
    let mut w = window(&env).await;
    assert_eq!(open_preview(&mut w, 4, &page("a"), &[&b]).await, (a.clone(), a_stands.clone()), "the next connection: the same page, unchanged");
    write(&page("a"), "<p>other</p>");
    let (again, stands) = open_preview(&mut w, 5, &page("a"), &[&b]).await;
    assert_eq!(again, a);
    assert_ne!(stands, a_stands, "the file was written again, at the same length");
    let (c, _) = open_preview(&mut w, 6, &page("c"), &[&b]).await;
    assert_eq!((status(&a, "data.txt").await, status(&b, "data.txt").await, status(&c, "data.txt").await), (404, 200, 200), "the page let go");
    let ordinary = open_reply(&mut w, 7, &page("a")).await;
    assert!(ordinary.get("stands").is_none(), "an ordinary open says nothing of the page: {ordinary}");
    drop(w);
    env.kill_daemon_bounded().await;
}

/// A file system that does not answer for a picture holds back neither the answer, in which the page stands as it did, nor the next ask,
/// and a page asked for again and again meanwhile leaves one look waiting for it. The page's own file is looked at first, so its change is
/// told all the same, and a change the late look finds is told at the next ask.
#[tokio::test]
async fn a_picture_whose_file_system_does_not_answer_holds_back_no_ask() {
    let env = daemon("siteroot-look-held");
    let file = |name: &str| env.daemon_project_root.join("report").join(name);
    for (name, text) in [("page.html", "<img src=a.svg><img src=z.svg>"), ("a.svg", "<svg>1</svg>"), ("z.svg", "<svg>1</svg>")] {
        write(&file(name), text);
    }
    async fn load(url: &str) {
        for (name, dest) in [("page.html", "document"), ("a.svg", "image"), ("z.svg", "image")] {
            assert_eq!(status_of(url, name, Some(dest)).await, 200, "{name}");
        }
    }
    let mut w = window(&env).await;
    let (url, first) = open_preview(&mut w, 2, &file("page.html"), &[]).await;
    load(&url).await;
    let arm = env.holds.arm("pages.look").key(file("a.svg").canonicalize().unwrap().display()).hold(2);
    write(&file("z.svg"), "<svg>drawn again</svg>");
    let mut id = 2;
    let mut ask = async |w: &mut Conn| {
        id += 1;
        let asked = tokio::time::timeout(Duration::from_secs(5), open_preview(w, id, &file("page.html"), &[])).await;
        asked.expect("the ask waits for the file system").1
    };
    for _ in 0..3 {
        assert_eq!(ask(&mut w).await, first, "kept as it stands");
    }
    assert_eq!(arm.arrivals(), 1, "one look waits");
    arm.release(0);
    let second = loop {
        let now = ask(&mut w).await;
        if now != first {
            break now;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    load(&url).await;
    assert_eq!(ask(&mut w).await, second, "the file system does not answer again");
    write(&file("page.html"), "<img src=a.svg><img src=z.svg><p>more");
    assert_ne!(ask(&mut w).await, second, "its own file is looked at first");
    assert_eq!(arm.arrivals(), 2);
    drop(w);
    arm.release(1);
    env.kill_daemon_bounded().await;
}

/// A page stands otherwise once a file it was loaded with does: a picture written again, or one put where there was none. What a script of
/// the page reads itself does not count where the browser says so, and neither do the files of a page of the same folder left before.
#[tokio::test]
async fn a_page_stands_otherwise_once_a_picture_it_was_loaded_with_is_another() {
    let env = daemon("siteroot-page-made-of");
    let file = |name: &str| env.daemon_project_root.join("report").join(name);
    for (name, text) in [("page.html", "<img src=figure.svg>"), ("figure.svg", "<svg>1</svg>"), ("live.json", "1"), ("next.html", "<p>next</p>")] {
        write(&file(name), text);
    }
    async fn load(url: &str) {
        for (name, dest, status) in [("page.html", "document", 200), ("figure.svg", "image", 200), ("late.png", "image", 404), ("live.json", "empty", 200)] {
            assert_eq!(status_of(url, name, Some(dest)).await, status, "{name}");
        }
    }
    let mut w = window(&env).await;
    let (url, first) = open_preview(&mut w, 2, &file("page.html"), &[]).await;
    load(&url).await;
    write(&file("live.json"), "22");
    assert_eq!(open_preview(&mut w, 3, &file("page.html"), &[]).await, (url.clone(), first.clone()), "data a script read");
    write(&file("figure.svg"), "<svg>2</svg>");
    let (again, drawn) = open_preview(&mut w, 4, &file("page.html"), &[]).await;
    assert!(again == url && drawn != first, "the figure was drawn again: {again} {drawn}");
    load(&url).await;
    assert_eq!(open_preview(&mut w, 5, &file("page.html"), &[]).await.1, drawn, "loaded with it");
    assert_eq!(status(&url, "live.json").await, 200, "asked for by a browser that does not say for what");
    write(&file("live.json"), "333");
    let (_, untold) = open_preview(&mut w, 6, &file("page.html"), &[]).await;
    assert_ne!(untold, drawn);
    load(&url).await;
    write(&file("late.png"), "a picture");
    let (_, late) = open_preview(&mut w, 7, &file("page.html"), &[]).await;
    assert_ne!(late, untold, "a picture that was missing");
    // the window goes from that page to another of the folder, and keeps the first no more
    let (next, stands) = open_preview(&mut w, 8, &file("next.html"), &[]).await;
    assert_eq!(status_of(&next, "next.html", Some("document")).await, 200);
    write(&file("page.html"), "<p>of no use to the next</p>");
    assert_eq!(open_preview(&mut w, 9, &file("next.html"), &[]).await.1, stands);
    drop(w);
    env.kill_daemon_bounded().await;
}
