//! Tests of the prefix and pool listeners: pool assignment, bind fallback, serving a prefix site, and requests carried one
//! after another on a kept connection.

use super::*;

/// The pool is one table for the whole test process, whose tests run in parallel: a test takes a pool port only while
/// it holds this, and holding it starts from an empty pool (`assign_reuse_exhaust_free` counts every port as its own).
pub(super) fn own_pool() -> std::sync::MutexGuard<'static, ()> {
    static HELD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let held = HELD.lock().unwrap_or_else(|p| p.into_inner());
    POOL.write().unwrap_or_else(|p| p.into_inner()).clear();
    held
}

/// The grants are one table for the whole test process, keyed by owner, and `remove_root` ends all of an owner's: two tests
/// that chose the same owner number end each other's grants. So each such number (ten digits, the first an 8 or a 9) is
/// written once in the daemon's sources, as a constant, a `let` or an argument; a test that needs it twice names it. Not
/// seen: a number of another size, one that is computed (`S + 1`, `next_owner` of `links_tests.rs`), and one constant that
/// two tests share.
#[test]
fn every_owner_number_is_written_once() {
    let mut places = BTreeMap::<String, Vec<String>>::new();
    for (path, text) in sot_platform::test_scan::rust_sources().iter().filter(|(path, _)| path.starts_with("rust/backend/src/")) {
        for (n, line) in text.lines().enumerate().filter(|(_, line)| !line.trim_start().starts_with("//")) {
            for word in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                let number = word.trim_end_matches("u64").replace('_', "");
                if number.len() == 10 && number.starts_with(['8', '9']) && number.bytes().all(|b| b.is_ascii_digit()) {
                    places.entry(number).or_default().push(format!("{path}:{}", n + 1));
                }
            }
        }
    }
    assert!(places.len() >= 30, "the scan found only {} owner numbers", places.len());
    let twice: Vec<String> = places.iter().filter(|(_, at)| at.len() > 1).map(|(number, at)| format!("{number}: {}", at.join(", "))).collect();
    assert!(twice.is_empty(), "an owner number is written twice, so one test ends the other's grants; take an unused one:\n{}", twice.join("\n"));
}

#[cfg(test)]
mod pool_tests {
    use super::*;

    #[test]
    fn assign_reuse_exhaust_free() {
        let _pool = own_pool();
        let base = site_port();
        // Owners far outside anything other tests produce: clients.rs tests
        // drop ClientGuards whose owners are small serials, and a drop calls
        // remove_root(owner) — with colliding owners a parallel test run
        // freed this test's pool entries mid-assert.
        const S: u64 = 9_000_000_001;
        // No owner is away unless a case says so.
        let none = Vec::new;
        // Four distinct owners fill the pool in order.
        let (p1, s1) = assign_pool_port(S + 1, Site::plain(PathBuf::from("/a")), none).unwrap();
        let (p2, s2) = assign_pool_port(S + 2, Site::plain(PathBuf::from("/b")), none).unwrap();
        let (p3, s3) = assign_pool_port(S + 3, Site::plain(PathBuf::from("/c")), none).unwrap();
        let (p4, _s4) = assign_pool_port(S + 4, Site::plain(PathBuf::from("/d")), none).unwrap();
        assert_eq!(
            vec![p1, p2, p3, p4],
            (base + 1..=base + POOL_SIZE).collect::<Vec<_>>()
        );
        // Distinct sites get distinct secrets.
        assert_ne!(s1, s2);
        assert!(s1.len() == 32 && s1.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
        // A re-open by an existing owner REPOINTS its port, not a new one,
        // and mints a FRESH secret — the old one (and any cookie it set)
        // stops working (security review).
        let (p2_again, s2_again) = assign_pool_port(S + 2, Site::plain(PathBuf::from("/b2")), none).unwrap();
        assert_eq!(p2_again, p2);
        assert_ne!(s2_again, s2);
        assert!(s2_again.len() == 32 && s2_again.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
        assert_eq!(
            pool_entry_for(p2).map(|(_, r, _)| r.site.content_root.clone()),
            Some(PathBuf::from("/b2"))
        );
        // Fifth owner: exhausted while no owner holding a port is away.
        assert_eq!(assign_pool_port(S + 5, Site::plain(PathBuf::from("/e")), || vec![S + 9]), None);
        assert_eq!(pool_in_use(), 4);
        // A window away: the fifth takes the port of the first owner in the away list that holds one, with a new
        // secret, so that window's old link is refused.
        let (p5, s5) = assign_pool_port(S + 5, Site::plain(PathBuf::from("/e")), || vec![S + 9, S + 3, S + 1]).unwrap();
        assert_eq!(p5, p3);
        assert_ne!(s5, s3);
        assert_eq!(pool_entry_for(p3).map(|(_, r, s)| (r.site.content_root.clone(), s)), Some((PathBuf::from("/e"), s5)));
        // An owner's end frees exactly its port; next claim gets it.
        remove_root(S + 4);
        assert_eq!(pool_in_use(), 3);
        let (p6, _s6) = assign_pool_port(S + 6, Site::plain(PathBuf::from("/f")), none).unwrap();
        assert_eq!(p6, p4);
    }

    /// PAGE-PORT: one browser can hold two daemons' pool sites at one pool port number (through a remote window's page
    /// proxy), and cookies are not separated by port, so the cookie is named for the listener, (daemon host, port):
    /// two daemons' names differ, and one listener's name is the same on every open, so a reopen overwrites its own
    /// cookie and the names stay bounded. A name is a cookie token whatever the host string holds.
    #[test]
    fn a_pool_cookie_is_named_for_its_listener() {
        assert_ne!(pool_cookie_name("box-a", 1237), pool_cookie_name("box-b", 1237));
        assert_ne!(pool_cookie_name("box-a", 1237), pool_cookie_name("box-a", 1238));
        assert_eq!(pool_cookie_name("box-a", 1237), "sot_pool_box-a_1237");
        assert_eq!(pool_cookie_name("x.y z;=", 1237), "sot_pool_x_y_z___1237");
        assert_eq!(pool_cookie_name("", 1237), "sot_pool_1237");
    }
}

#[cfg(test)]
mod nonce_tests {
    use super::*;

    #[test]
    fn set_root_mints_a_lowercase_hex_nonce() {
        let serial = 8_000_000_101;
        let nonce = set_root(serial, Site::plain(PathBuf::from("/mw09"))).expect("nonce");
        assert!(nonce.len() == 32 && nonce.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
        remove_root(serial);
    }

    #[test]
    fn an_owner_keeps_eight_prefix_sites_and_removes_them_together() {
        const OWNER: u64 = 8_000_000_102;
        const OTHER: u64 = 8_000_000_103;
        let other = set_root(OTHER, Site::plain(PathBuf::from("/other"))).unwrap();
        let nonces: Vec<_> = (0..9).map(|_| set_root(OWNER, Site::plain(PathBuf::from("/site"))).unwrap()).collect();
        assert!(root_for(&nonces[0]).is_none(), "the ninth open evicts the oldest");
        assert!(nonces[1..].iter().all(|nonce| root_for(nonce).is_some()), "the last eight stay live");
        remove_root(OWNER);
        assert!(nonces.iter().all(|nonce| root_for(nonce).is_none()), "an owner's end removes every grant");
        assert!(root_for(&other).is_some(), "another owner's grants survive");
        remove_root(OTHER);
    }
}

#[cfg(test)]
mod slot_tests {
    use super::*;

    fn open_at(owner: u64, slot: PageSlot, root: &str, entry: &str, scope: ReplyScope, shared: bool) -> String {
        set_place_root(owner, slot.into(), Site::plain(PathBuf::from(root)), entry, scope, shared, &[]).expect("nonce")
    }

    fn open(owner: u64, slot: PageSlot, entry: &str) -> String {
        open_at(owner, slot, "/site", entry, ReplyScope::All, false)
    }

    #[test]
    fn a_slot_grant_outlives_eight_ordinary_opens() {
        const OWNER: u64 = 8_000_000_201;
        let slot = open(OWNER, PageSlot::HomeBase, "index.html");
        let ordinary: Vec<_> = (0..9).map(|_| set_root(OWNER, Site::plain(PathBuf::from("/site"))).unwrap()).collect();
        assert!(root_for(&ordinary[0]).is_none(), "the ordinary queue still evicts");
        assert!(root_for(&slot).is_some(), "the slot's grant is not in it");
        remove_root(OWNER);
    }

    #[test]
    fn a_slot_open_made_the_same_keeps_its_url_and_one_made_otherwise_ends_it() {
        const OWNER: u64 = 8_000_000_202;
        let first = open(OWNER, PageSlot::HomeBase, "index.html");
        assert_eq!(open(OWNER, PageSlot::HomeBase, "index.html"), first);
        remove_root(OWNER);
        let changes: [(&str, fn(u64) -> String); 4] = [
            ("the reply scope", |o| open_at(o, PageSlot::HomeBase, "/site", "index.html", ReplyScope::Row { workspace_id: "w".into() }, false)),
            ("the shared right", |o| open_at(o, PageSlot::HomeBase, "/site", "index.html", ReplyScope::All, true)),
            ("the entry page", |o| open(o, PageSlot::HomeBase, "other.html")),
            ("the content root", |o| open_at(o, PageSlot::HomeBase, "/elsewhere", "index.html", ReplyScope::All, false)),
        ];
        for (what, change) in changes {
            let first = open(OWNER, PageSlot::HomeBase, "index.html");
            let second = change(OWNER);
            assert_ne!(second, first, "{what} is part of what the grant was made for");
            assert!(root_for(&first).is_none(), "{what}: the old URL answers 404");
            assert!(root_for(&second).is_some());
            remove_root(OWNER);
        }
    }

    #[test]
    fn a_page_with_no_authority_shares_its_slots_grant_with_the_site() {
        const OWNER: u64 = 8_000_000_203;
        let first = open_at(OWNER, PageSlot::Preview, "/site", "a.html", ReplyScope::None, false);
        assert_eq!(open_at(OWNER, PageSlot::Preview, "/site", "b.html", ReplyScope::None, false), first, "pages of one site, one URL space");
        assert_ne!(open_at(OWNER, PageSlot::Preview, "/other", "b.html", ReplyScope::None, false), first, "another site, another grant");
        remove_root(OWNER);
    }

    #[test]
    fn the_two_slots_are_held_apart() {
        const OWNER: u64 = 8_000_000_204;
        let home = open(OWNER, PageSlot::HomeBase, "index.html");
        let preview = open(OWNER, PageSlot::Preview, "page.html");
        let again = open(OWNER, PageSlot::Preview, "next.html");
        assert!(root_for(&preview).is_none() && root_for(&again).is_some());
        assert!(root_for(&home).is_some(), "a preview open leaves the home base's URL served");
        remove_root(OWNER);
    }

    /// The window says which of its slot's pages it still uses, and the open ends the others: the daemon counts none. A window that
    /// names none holds the page it opened last, and a name that is not of the slot's grants keeps nothing.
    #[test]
    fn an_open_ends_the_slots_pages_the_window_does_not_name() {
        const OWNER: u64 = 8_000_000_241;
        let preview = |root: &str, keeps: &[&String]| {
            let keeps: Vec<String> = keeps.iter().map(|k| k.to_string()).collect();
            set_place_root(OWNER, Place::Preview, Site::plain(PathBuf::from(root)), "a.html", ReplyScope::None, false, &keeps).expect("nonce")
        };
        let live = |nonces: &[&String]| nonces.iter().map(|n| root_for(n).is_some()).collect::<Vec<_>>();
        let home = open(OWNER, PageSlot::HomeBase, "index.html");
        let a = preview("/a", &[]);
        let b = preview("/b", &[&a]);
        let c = preview("/c", &[&a, &b]);
        assert_eq!(live(&[&a, &b, &c]), [true, true, true]);
        assert_eq!(preview("/a", &[&b, &c]), a, "a page still held keeps its URL");
        let d = preview("/d", &[&a, &c, &home]);
        assert_eq!(live(&[&a, &b, &c, &d, &home]), [true, false, true, true, true], "the one it let go");
        let e = preview("/e", &[]);
        assert_eq!(live(&[&a, &c, &d, &e, &home]), [false, false, false, true, true], "a window that names none, as an older one does");
        remove_root(OWNER);
    }

    #[test]
    fn a_replaced_slot_ends_the_page_it_framed() {
        const OWNER: u64 = 8_000_000_207;
        let first = open(OWNER, PageSlot::HomeBase, "index.html");
        let framed = embed_grant_path(OWNER, &first, Site::plain(PathBuf::from("/site")), "frame.html").unwrap();
        let framed = framed.trim_start_matches('/').split('/').next().unwrap().to_string();
        assert!(root_for(&framed).is_some());
        let second = open(OWNER, PageSlot::HomeBase, "other.html");
        assert!(root_for(&first).is_none() && root_for(&framed).is_none(), "the old page and its frame answer 404");
        assert!(!EMBED_OF.read().unwrap().contains_key(&first));
        assert!(root_for(&second).is_some());
        remove_root(OWNER);
    }

    /// What a page shows in its frames is held for that page and by nothing else: no later open ends it, and it goes with the page,
    /// also with one that is itself an ordinary open, which the ninth after it ends.
    #[test]
    fn a_framed_page_outlives_eight_later_opens_and_ends_with_the_page_that_shows_it() {
        const OWNER: u64 = 8_000_000_731;
        let folder = release();
        let frames = |caller: &str| {
            let embed = embed_grant_path(OWNER, caller, Site::plain(PathBuf::from("/site")), "frame.html").unwrap();
            let room = widget_room_path(OWNER, caller, folder.path(), "index.html").unwrap();
            [embed, room].map(|path| path.split('/').nth(1).unwrap().to_string())
        };
        let queue = grant_release_page(OWNER, Place::Projects, folder.path()).unwrap();
        let ordinary = set_root(OWNER, Site::plain(PathBuf::from("/site"))).unwrap();
        let (held, gone) = (frames(&queue), frames(&ordinary));
        assert!(held.iter().chain(&gone).all(|nonce| root_for(nonce).is_some()));
        for _ in 0..SITES_PER_WINDOW {
            set_root(OWNER, Site::plain(PathBuf::from("/site"))).unwrap();
        }
        assert!(held.iter().all(|nonce| root_for(nonce).is_some()), "a page being read goes on answering");
        assert!(root_for(&ordinary).is_none() && gone.iter().all(|nonce| root_for(nonce).is_none()), "the page and its frames ended together");
        assert_eq!(embed_grant_path(OWNER, &ordinary, Site::plain(PathBuf::from("/site")), "frame.html"), None, "a page that ended frames nothing more");
        remove_root(OWNER);
        assert!(held.iter().all(|nonce| root_for(nonce).is_none()), "and with its window");
    }

    #[test]
    fn a_slot_grant_and_the_embed_it_made_end_with_its_owner() {
        const OWNER: u64 = 8_000_000_205;
        const OTHER: u64 = 8_000_000_206;
        let home = open(OWNER, PageSlot::HomeBase, "index.html");
        let preview = open(OWNER, PageSlot::Preview, "page.html");
        let other = open(OTHER, PageSlot::HomeBase, "index.html");
        embed_grant_path(OWNER, &home, Site::plain(PathBuf::from("/site")), "frame.html").unwrap();
        embed_grant_path(OTHER, &other, Site::plain(PathBuf::from("/site")), "frame.html").unwrap();
        remove_root(OWNER);
        assert!(root_for(&home).is_none() && root_for(&preview).is_none());
        assert!(root_for(&other).is_some(), "another owner's slot survives");
        let embeds = EMBED_OF.read().unwrap();
        assert!(!embeds.contains_key(&home) && embeds.contains_key(&other), "a gone caller's embed entry goes with it");
        drop(embeds);
        assert_ne!(open(OWNER, PageSlot::HomeBase, "index.html"), home, "a window that returns gets a new grant");
        remove_root(OWNER);
        remove_root(OTHER);
    }

    /// How a file stood is kept as it is opened, before a byte of it goes: one replaced while it is sent, whose old bytes the reader gets, does
    /// not stand as it was served. The same path in another session's folder is another page. A widget's room keeps none of it.
    #[test]
    fn a_file_replaced_while_it_is_sent_is_not_as_it_was_served() {
        const OWNER: u64 = 8_000_000_732;
        let (folder, other) = (release(), release());
        std::thread::sleep(std::time::Duration::from_millis(2300));
        let site = |folder: &tempfile::TempDir| Site::decision(folder.path()).unwrap();
        let caller = set_root(OWNER, Site::plain(PathBuf::from("/site"))).unwrap();
        let shown = embed_grant_path(OWNER, &caller, site(&folder), "index.html").unwrap();
        let (_, page) = root_for(shown.split('/').nth(1).unwrap()).unwrap();
        let stands = |folder| shown_as_served(&caller, &site(folder), "index.html", &shown);
        assert!(!stands(&folder), "nothing was served");
        let (mut sent, _) = page.open("index.html", false).ok().unwrap();
        assert!(stands(&folder));
        assert!(!stands(&other), "the same path in another folder");
        assert!(!page.as_served("index.html", Duration::ZERO), "files there is no time to look at");
        std::fs::write(folder.path().join("draft"), "<p>changed!</p>").unwrap();
        std::fs::rename(folder.path().join("draft"), folder.path().join("index.html")).unwrap();
        assert_eq!(std::io::read_to_string(&mut sent).unwrap(), "<p>projects</p>", "the reader has the old page");
        assert!(!stands(&folder));
        let room = Grant::framed(site(&folder), Framed::Widgets);
        room.open("index.html", false).ok().unwrap();
        assert!(room.served.lock().unwrap().is_none(), "a widget's room keeps none");
        remove_root(OWNER);
    }

    /// A folder with the release's page in it, as an install holds one.
    fn release() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("index.html"), "<p>projects</p>").unwrap();
        folder
    }

    /// The Projects page has a place of its own in its window: asked again it answers the URL held, eight later opens leave it,
    /// and neither it nor the home base's grant ends the other, also when `[home] page` names the same page. Each window has
    /// its own, which ends with its window.
    #[test]
    fn the_projects_page_keeps_its_url_beside_the_home_base_and_eight_opens() {
        const OWNER: u64 = 8_000_000_208;
        const OTHER: u64 = 8_000_000_209;
        let release = release();
        let folder = release.path().to_str().unwrap();
        let home = open_at(OWNER, PageSlot::HomeBase, folder, "index.html", ReplyScope::All, true);
        let projects = grant_release_page(OWNER, Place::Projects, release.path()).unwrap();
        assert_ne!(projects, home, "a grant of its own for the same page and rights");
        let other = grant_release_page(OTHER, Place::Projects, release.path()).unwrap();
        assert_ne!(other, projects, "two windows hold two");
        for _ in 0..=SITES_PER_WINDOW {
            set_root(OWNER, Site::plain(PathBuf::from("/site"))).unwrap();
        }
        assert_eq!(grant_release_page(OWNER, Place::Projects, release.path()).unwrap(), projects, "asked again, the URL held");
        assert_eq!(open_at(OWNER, PageSlot::HomeBase, folder, "index.html", ReplyScope::All, true), home, "the home base's stands");
        let moved = open(OWNER, PageSlot::HomeBase, "other.html");
        assert!(root_for(&home).is_none() && root_for(&moved).is_some());
        let (_, held) = root_for(&projects).expect("another home page leaves the Projects page");
        assert!(held.serve_at("index.html") == Some((ReplyScope::All, true)) && held.serve_at("page.js").is_none(), "both rights, at the entry alone");
        remove_root(OWNER);
        assert!(root_for(&projects).is_none(), "it ends with its window");
        assert!(root_for(&other).is_some(), "and no other window's does");
        remove_root(OTHER);
    }

    /// With no `index.html` to read, the refusal names the file and says what to do, nothing is granted, and the grant the
    /// window already holds stands.
    #[test]
    fn a_missing_release_page_is_refused_by_its_path_and_grants_nothing() {
        const OWNER: u64 = 8_000_000_210;
        let empty = tempfile::tempdir().unwrap();
        let grants = || SITE_ROOTS.read().unwrap().values().filter(|(owner, _)| *owner == OWNER).count();
        let refused = |folder: &Path| {
            let (words, code) = grant_release_page(OWNER, Place::Projects, folder).unwrap_err();
            assert_eq!(code, "page_missing");
            assert!(words.contains(folder.join("index.html").to_str().unwrap()) && words.contains("installer again"), "{words}");
        };
        refused(empty.path());
        std::fs::create_dir(empty.path().join("index.html")).unwrap();
        refused(empty.path());
        assert_eq!(grants(), 0);
        let release = release();
        let held = grant_release_page(OWNER, Place::Projects, release.path()).unwrap();
        std::fs::remove_file(release.path().join("index.html")).unwrap();
        refused(release.path());
        assert!(root_for(&held).is_some() && grants() == 1, "the grant already held stands");
        remove_root(OWNER);
    }
}

#[cfg(test)]
mod bind_fallback_tests {
    use super::*;

    /// The rights listener prefers the port after the pool's (the site port 1236 gives 1241), and the OS picks both when
    /// the site port is 0.
    #[test]
    fn the_rights_listener_prefers_the_port_after_the_pool() {
        assert_eq!(rights_port_after(1236), 1236 + POOL_SIZE + 1);
        assert_eq!(rights_port_after(0), 0);
        assert_eq!(rights_port_after(u16::MAX), u16::MAX);
    }

    /// Preferred port taken → `spawn` retries, then falls back to an
    /// OS-assigned port and records it for `bound_prefix_port`, the plain listener and the rights listener alike.
    /// `start_paused` collapses the 10×300ms retry loop's sleeps.
    #[tokio::test(start_paused = true)]
    async fn spawn_falls_back_to_ephemeral_when_preferred_taken() {
        for rights in [false, true] {
            let squatter = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let taken = squatter.local_addr().unwrap().port();
            spawn(taken, PageVerbs::empty(), rights).await.expect("fallback bind should succeed");
            let bound = bound_prefix_port(rights).expect("actual port recorded");
            assert_ne!(bound, taken, "must not claim the squatted port");
        }
        assert_ne!(bound_prefix_port(false), bound_prefix_port(true), "two listeners, two ports");
    }
}

#[cfg(test)]
mod prefix_serve_tests {
    use super::*;

    /// Write `contents` at `root/rel`, creating parent directories as needed.
    fn write_asset(root: &Path, rel: &str, contents: &[u8]) {
        let full = root.join(rel);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(full, contents).unwrap();
    }

    /// Issue a raw `GET path` against the prefix server at `addr` and return
    /// `(status_code, content_type, body)`. Minimal hand-rolled HTTP/1.1
    /// client — mirrors the server's own hand-rolled parsing, no crate needed
    /// for a handful of headers over loopback.
    ///
    /// `read_to_end` is bounded by a timeout (codex review): every response
    /// here closes the connection (`Connection: close`), so a healthy server
    /// always hits EOF quickly — a server-side regression that stops writing
    /// or stops closing should fail this test fast, not hang the CI job
    /// until its overall timeout.
    async fn get(addr: std::net::SocketAddr, path: &str) -> (u16, Option<String>, Vec<u8>) {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream
            .write_all(format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut raw = Vec::new();
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            stream.read_to_end(&mut raw),
        )
        .await
        .expect("server did not close the connection within 5s")
        .unwrap();
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("response must have a header/body separator");
        let head = String::from_utf8_lossy(&raw[..split]);
        let body = raw[split + 4..].to_vec();
        let mut lines = head.split("\r\n");
        let status_line = lines.next().unwrap_or("");
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let ctype = lines.find_map(|l| {
            l.split_once(':').and_then(|(k, v)| {
                k.trim()
                    .eq_ignore_ascii_case("content-type")
                    .then(|| v.trim().to_string())
            })
        });
        (status, ctype, body)
    }

    /// A widget's page is a closed room: every response of its grant carries an origin of its own and a policy that names that grant's
    /// address alone, it is found under no other's, and its documents have the script that keeps them apart before any of their own, and
    /// after their doctype. A folder has one room, whose address changes when the file is written again; the caller's end ends its rooms, and past 32 folders the oldest ends.
    #[tokio::test]
    async fn a_widgets_page_is_served_in_a_closed_room_of_its_folder() {
        const OWNER: u64 = 8_000_000_213;
        let top = tempfile::tempdir().unwrap();
        let root = top.path().join("project");
        for (name, bytes) in [("w/run.html", b"<p>run</p>".as_slice()), ("w/typed.html", b"\xEF\xBB\xBF<!-- a > b -->\n<!DocType html>\n<script>run()</script>"), ("w/wide.html", b"\xFF\xFE<\0p\0>\0"), ("w/a b.png", b"\x89PNG"), (".git/config", b"x"), ("../above.html", b"<p>above</p>")] {
            write_asset(&root, name, bytes);
        }
        let caller = grant_release_page(OWNER, Place::Widgets, release_with_index(top.path())).unwrap();
        let opens: Vec<_> = (0..SITES_PER_WINDOW).map(|_| set_root(OWNER, Site::plain(root.clone())).unwrap()).collect();
        let url = widget_room_path(OWNER, &caller, &root, "w/run.html").unwrap();
        let (path, written) = url.split_once("?written=").unwrap();
        let nonce = path.trim_start_matches('/').split('/').next().unwrap().to_string();
        assert!(nonce != caller && opens.iter().all(|open| root_for(open).is_some()), "a grant of its own, outside the window's eight");
        let picture = widget_room_path(OWNER, &caller, &root, "w/a b.png").unwrap();
        assert!(picture.starts_with(&format!("/{nonce}/w/a%20b.png?")), "one room for the folder: {picture}");

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(async move { let _ = handle_conn(stream, ServeMode::Prefix, PageVerbs::empty()).await; });
            }
        });
        let headers = room_headers(&addr.to_string(), &nonce);
        let own = format!("http://{addr}/{nonce}/");
        for (directive, sources) in headers.trim_start_matches("Content-Security-Policy: ").lines().next().unwrap().split("; ").filter_map(|d| d.split_once(' ')) {
            for source in sources.split_whitespace() {
                let closed = [own.as_str(), "'none'", "data:", "blob:"].contains(&source)
                    || ["'unsafe-inline'", "'unsafe-eval'"].contains(&source) && ["script-src", "style-src"].contains(&directive)
                    || (directive, source) == ("sandbox", "allow-scripts") || (directive, source) == ("frame-ancestors", &format!("http://{addr}"));
                assert!(closed, "{directive} lets in {source}");
            }
        }
        assert!(headers.contains("default-src 'none'") && headers.contains("form-action 'none'") && headers.contains("base-uri 'none'"), "{headers}");
        let [typed, wide] = ["typed", "wide"].map(|page| widget_room_path(OWNER, &caller, &root, &format!("w/{page}.html")).unwrap());
        let script = ROOM_SCRIPT.as_bytes();
        for (at, status, body) in [
            (url.as_str(), 200, [script, b"<p>run</p>"].concat()),
            (&typed, 200, [b"\xEF\xBB\xBF<!-- a > b -->\n<!DocType html>".as_slice(), script, b"\n<script>run()</script>"].concat()), (&wide, 200, b"\xFF\xFE<\0p\0>\0".to_vec()), (&picture, 200, b"\x89PNG".to_vec()),
            (&format!("/{nonce}/../above.html"), 403, Vec::new()), (&format!("/{nonce}/%2e%2e/above.html"), 403, Vec::new()), (&format!("/{nonce}/.git/config"), 403, Vec::new()),
        ] {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            stream.write_all(format!("GET {at} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
            let mut raw = Vec::new();
            tokio::time::timeout(std::time::Duration::from_secs(5), stream.read_to_end(&mut raw)).await.unwrap().unwrap();
            let end = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let head = String::from_utf8_lossy(&raw[..end]).to_string();
            assert!(head.starts_with(&format!("HTTP/1.1 {status} ")), "{at}: {head}");
            if status == 200 { assert!(head.contains(&headers) && raw[end..] == body[..], "{at}: {head}"); }
        }

        std::fs::File::options().write(true).open(root.join("w/run.html")).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(1_767_225_600_123)).unwrap();
        let again = widget_room_path(OWNER, &caller, &root, "w/run.html").unwrap();
        assert!(again == format!("{path}?written=1767225600123") && written != "1767225600123", "{again}");
        assert!(widget_room_path(OWNER, &caller, &root, "w/none.html").is_err() && widget_room_path(OWNER, &caller, &root, "../above.html").is_err());

        let mut rooms = Vec::new();
        for n in 0..ROOMS {
            let folder = top.path().join(format!("p{n}"));
            write_asset(&folder, "run.html", b"<p>run</p>");
            let url = widget_room_path(OWNER, &caller, &folder, "run.html").unwrap();
            rooms.push(url[1..].split('/').next().unwrap().to_string());
        }
        assert!(root_for(&nonce).is_none() && rooms.iter().all(|room| root_for(room).is_some()), "the folder asked for longest ago ended for the last");
        remove_root(OWNER);
        assert!(rooms.iter().all(|room| root_for(room).is_none()), "the rooms end with the page's window");
        assert!(widget_room_path(OWNER, &caller, &root, "w/run.html").is_err(), "and a page whose grant ended gets none");
    }

    fn release_with_index(at: &Path) -> &Path {
        write_asset(at, "index.html", b"<p>widgets</p>");
        at
    }

    /// An embed's HTML documents, and nothing else that is served, end with the script that scrolls them at their parent's word:
    /// not an embed's text, picture or style, not a page saved in UTF-16, and no document of any other grant, the sandboxed ones of
    /// a grant with a right included. The length is the whole body's, also at a HEAD and where a range is asked for, and the
    /// sandbox is the one every embed has.
    #[tokio::test]
    async fn only_an_embeds_html_document_ends_with_the_scroll_script() {
        const OWNER: u64 = 8_000_000_063;
        let root = std::env::temp_dir().join(format!("sot-site-scroll-{}", sot_updater::unique::suffix()));
        let html = b"<!doctype html><title>t</title><p>words</p>\n".as_slice();
        let utf16 = [0xFF, 0xFE, b'<', 0, b'p', 0, b'>', 0].as_slice();
        for (name, bytes) in [("page.html", html), ("other.htm", html), ("wide.html", utf16), ("empty.html", b"".as_slice()), ("notes.txt", b"<p>words"), ("s.css", b"p{}"), ("x.png", b"\x89PNG")] {
            write_asset(&root, name, bytes);
        }
        let mut at = Vec::new();
        for rights in [false, true] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            at.push(listener.local_addr().unwrap());
            tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let mode = if rights { ServeMode::Rights } else { ServeMode::Prefix };
                    tokio::spawn(async move { let _ = handle_conn(stream, mode, PageVerbs::empty()).await; });
                }
            });
        }
        let site = || Site::plain(root.clone());
        let plain = set_root(OWNER, site()).unwrap();
        let entry = set_root_scoped(OWNER, site(), "page.html", ReplyScope::All, true).unwrap();
        let embed = embed_grant_path(OWNER, &entry, site(), "page.html").unwrap();
        let embed = embed.strip_suffix("/page.html").unwrap();
        let scripted = |bytes: &[u8]| [bytes, SCROLL_SCRIPT.as_bytes()].concat();
        for addr in &at {
            for name in ["page.html", "other.htm"] {
                assert_eq!(get(*addr, &format!("{embed}/{name}")).await.2, scripted(html), "{name}");
            }
            assert_eq!(get(*addr, &format!("{embed}/empty.html")).await.2, scripted(b""), "an empty document");
            assert_eq!(get(*addr, &format!("{embed}/wide.html")).await.2, utf16, "a page in UTF-16 is served as it is");
            for (name, bytes) in [("notes.txt", b"<p>words".as_slice()), ("s.css", b"p{}"), ("x.png", b"\x89PNG")] {
                assert_eq!(get(*addr, &format!("{embed}/{name}")).await.2, bytes, "{name}");
            }
        }
        for (addr, nonce) in [(at[0], &plain), (at[1], &entry)] {
            for name in ["page.html", "other.htm"] {
                assert_eq!(get(addr, &format!("/{nonce}/{name}")).await.2, html, "{name} of a grant that is no embed");
            }
        }
        for (method, sent) in [("HEAD", Vec::new()), ("GET", scripted(html))] {
            let mut stream = TcpStream::connect(at[0]).await.unwrap();
            let head = format!("{method} {embed}/page.html HTTP/1.1\r\nHost: {}\r\nRange: bytes=2-5\r\nConnection: close\r\n\r\n", at[0]);
            stream.write_all(head.as_bytes()).await.unwrap();
            let mut raw = Vec::new();
            tokio::time::timeout(std::time::Duration::from_secs(5), stream.read_to_end(&mut raw)).await.unwrap().unwrap();
            let end = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let head = String::from_utf8_lossy(&raw[..end]).to_string();
            assert!(head.starts_with("HTTP/1.1 200 OK\r\n") && head.contains(&format!("Content-Length: {}\r\n", scripted(html).len())), "{method}: {head}");
            assert!(head.contains(SANDBOX_HEADERS), "{method}: {head}");
            assert_eq!(raw[end..], sent, "{method}");
        }
        remove_root(OWNER);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Field-report regression: `docs.open`/`o` need the WHOLE site reachable
    /// under one root, not just the entry file — a synthetic site with a
    /// stylesheet, a script, an image, and a nested page all linked
    /// page-relatively, all served with the right content-type, plus the
    /// traversal guard refusing an escape past the root.
    #[tokio::test]
    async fn serves_index_and_relative_subresources_refuses_traversal() {
        // Unique by construction, not by clock: this name carried the clock
        // ALONE — not even a pid — so it was not separated across processes
        // either. Same premise as the race that reddened a macOS leg.
        let base = std::env::temp_dir()
            .join(format!("sot-site-serve-test-{}", sot_updater::unique::suffix()));
        let root = base.join("site");
        std::fs::create_dir_all(&root).unwrap();
        write_asset(
            &root,
            "index.html",
            b"<html><head><link rel=stylesheet href=assets/site.css>\
              <script src=assets/site.js></script></head>\
              <body><img src=figures/x.png><a href=pages/two.html>two</a></body></html>",
        );
        write_asset(&root, "assets/site.css", b"body{}");
        write_asset(&root, "assets/site.js", b"console.log(1)");
        write_asset(&root, "figures/x.png", &[0x89, b'P', b'N', b'G']);
        write_asset(&root, "pages/two.html", b"<html>two</html>");
        // Outside the root — a canonicalizing traversal target that EXISTS
        // (so the guard is proven by the root-containment check, not just
        // by the file happening not to exist).
        std::fs::write(base.join("secret.txt"), b"nope").unwrap();

        // Serial far outside anything other tests in this file produce
        // (pool_tests uses 9_000_000_00x) — parallel test runs share the
        // same static maps.
        const SERIAL: u64 = 8_000_000_001;
        let nonce = set_root(SERIAL, Site::plain(root.clone())).expect("set_root");

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        tokio::spawn(async move {
                            let _ = handle_conn(stream, ServeMode::Prefix, PageVerbs::empty()).await;
                        });
                    }
                    Err(_) => break,
                }
            }
        });

        let (status, ctype, body) = get(addr, &format!("/{nonce}/")).await;
        assert_eq!(status, 200, "index via directory-index");
        assert_eq!(ctype.as_deref(), Some("text/html; charset=utf-8"));
        assert!(!body.is_empty());

        for (rel, expected_ctype, expected_body) in [
            (
                "assets/site.css",
                "text/css; charset=utf-8",
                Some(&b"body{}"[..]),
            ),
            (
                "assets/site.js",
                "text/javascript; charset=utf-8",
                Some(&b"console.log(1)"[..]),
            ),
            ("figures/x.png", "image/png", None),
            (
                "pages/two.html",
                "text/html; charset=utf-8",
                Some(&b"<html>two</html>"[..]),
            ),
        ] {
            let (status, ctype, body) = get(addr, &format!("/{nonce}/{rel}")).await;
            assert_eq!(status, 200, "GET {rel} should 200");
            assert_eq!(
                ctype.as_deref(),
                Some(expected_ctype),
                "GET {rel} content-type"
            );
            if let Some(expected) = expected_body {
                assert_eq!(body, expected, "GET {rel} body");
            }
        }

        // A `../` escape past the root is refused even though the target
        // exists on disk.
        let (status, _, _) = get(addr, &format!("/{nonce}/../secret.txt")).await;
        assert_eq!(status, 403, "traversal escape must be refused");

        remove_root(SERIAL);
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod persistent_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use tokio::io::{AsyncBufReadExt, BufReader, DuplexStream};

    /// A page's files, as many as the deck that loaded only partly holds, each with bytes of its own.
    const FILES: usize = 60;
    /// The connections a browser opens to one origin at once (six in Chrome, Edge and Firefox).
    const SLOTS: usize = 6;
    /// The logins the stand-in gateway lets through before it refuses every later one. The field's gateway let eight
    /// to thirteen through in a burst, then dropped new connections for half a minute.
    const LIMIT: usize = 8;

    fn file_bytes(i: usize) -> Vec<u8> {
        vec![i as u8; 2048 + i]
    }

    /// One page login, as a remote window makes one for each browser connection (`pipe_one`): past `LIMIT` the
    /// stand-in gateway refuses it; otherwise it carries the daemon's dial of the page port and its splice
    /// (`pipe_bidirectional`, as `proxy.connect` runs it).
    async fn login(logins: &AtomicUsize, port: u16) -> Option<BufReader<DuplexStream>> {
        if logins.fetch_add(1, SeqCst) >= LIMIT {
            return None;
        }
        let upstream = TcpStream::connect(("127.0.0.1", port)).await.ok()?;
        let (window, daemon) = tokio::io::duplex(64 * 1024);
        let (rd, wr) = tokio::io::split(daemon);
        tokio::spawn(sot_protocol::pipe::pipe_bidirectional(rd, wr, upstream, "page login"));
        Some(BufReader::new(window))
    }

    /// GET `path` as a browser does: no `Connection: close`, the reply read to its length. The status, the body and
    /// whether the connection stays open, or `None` when it ends before the whole reply.
    async fn get(conn: &mut BufReader<DuplexStream>, path: &str) -> Option<(u16, Vec<u8>, bool)> {
        let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:54321\r\n\r\n");
        conn.get_mut().write_all(request.as_bytes()).await.ok()?;
        let (mut status, mut length, mut keep) = (0, 0, true);
        loop {
            let mut line = Vec::new();
            if conn.read_until(b'\n', &mut line).await.ok()? == 0 {
                return None;
            }
            let line = String::from_utf8_lossy(&line).trim_end().to_string();
            if line.is_empty() {
                break;
            }
            if status == 0 {
                status = line.split_whitespace().nth(1)?.parse().ok()?;
                continue;
            }
            let (name, value) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().ok()?;
            } else if name.eq_ignore_ascii_case("connection") && value.trim().eq_ignore_ascii_case("close") {
                keep = false;
            }
        }
        let mut body = vec![0; length];
        conn.read_exact(&mut body).await.ok()?;
        Some((status, body, keep))
    }

    /// One browser connection slot: it takes the page's next file until none is left, on the connection it holds while
    /// the server keeps it open, else on a new login. A refused login is a missing figure; a browser does not retry it.
    async fn slot(next: Arc<AtomicUsize>, logins: Arc<AtomicUsize>, port: u16, nonce: String) -> usize {
        let (mut conn, mut loaded) = (None, 0);
        loop {
            let i = next.fetch_add(1, SeqCst);
            if i >= FILES {
                return loaded;
            }
            if conn.is_none() {
                conn = login(&logins, port).await;
            }
            let Some(c) = conn.as_mut() else { continue };
            match get(c, &format!("/{nonce}/figs/f{i:02}.png")).await {
                Some((200, body, keep)) if body == file_bytes(i) => {
                    loaded += 1;
                    if !keep {
                        conn = None;
                    }
                }
                _ => conn = None,
            }
        }
    }

    /// PAGE-PROXY-PARTIAL: a remote window makes one ssh login per browser connection, so a page costs a login per
    /// connection only while a connection carries one request after another. Sixty files through a browser's six
    /// connections, past a gateway that refuses every login after the eighth, all load.
    #[tokio::test]
    async fn a_page_of_sixty_files_loads_through_six_logins() {
        let root = std::env::temp_dir().join(format!("sot-site-persistent-test-{}", sot_updater::unique::suffix()));
        std::fs::create_dir_all(root.join("figs")).unwrap();
        for i in 0..FILES {
            std::fs::write(root.join(format!("figs/f{i:02}.png")), file_bytes(i)).unwrap();
        }
        // Far outside the serials the other tests in this folder use.
        const SERIAL: u64 = 8_000_000_002;
        let nonce = set_root(SERIAL, Site::plain(root.clone())).expect("set_root");
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let _ = handle_conn(stream, ServeMode::Prefix, PageVerbs::empty()).await;
                });
            }
        });
        let (next, logins) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let slots: Vec<_> = (0..SLOTS)
            .map(|_| tokio::spawn(slot(next.clone(), logins.clone(), port, nonce.clone())))
            .collect();
        let mut loaded = 0;
        for s in slots {
            loaded += tokio::time::timeout(Duration::from_secs(30), s).await.expect("a browser slot within 30 s").unwrap();
        }
        remove_root(SERIAL);
        let _ = std::fs::remove_dir_all(&root);
        let logins = logins.load(SeqCst);
        println!("a page of {FILES} files through {SLOTS} browser connections: {loaded} loaded, {logins} logins (the gateway refuses past {LIMIT})");
        assert!(loaded == FILES && logins <= SLOTS, "the page loaded only partly: {loaded} of {FILES} files, {logins} logins");
    }
}

#[cfg(test)]
mod kept_connection_tests {
    use super::*;

    async fn listen(mode: ServeMode) -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let _ = handle_conn(stream, mode, PageVerbs::empty()).await;
                });
            }
        });
        port
    }

    fn root_with(tag: &str, body: &[u8]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("sot-site-kept-test-{tag}-{}", sot_updater::unique::suffix()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.txt"), body).unwrap();
        root
    }

    /// One request on a kept connection, its reply read to its length: the status.
    async fn one(s: &mut TcpStream, req: &str) -> u16 {
        s.write_all(req.as_bytes()).await.unwrap();
        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            assert_eq!(s.read(&mut b).await.unwrap(), 1, "closed mid-head");
            head.push(b[0]);
        }
        let head = String::from_utf8_lossy(&head).into_owned();
        let len: usize = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().trim().parse().unwrap();
        let mut body = vec![0; len];
        s.read_exact(&mut body).await.unwrap();
        head.split_whitespace().nth(1).unwrap().parse().unwrap()
    }

    /// ADR 0029: every request rechecks its nonce, secret or cookie, so one that
    /// stopped being valid is refused on a connection that served it a moment before.
    #[tokio::test]
    async fn a_kept_connection_checks_every_request_on_its_own() {
        let root = root_with("reauth", b"one");
        const OWNER: u64 = 8_000_000_012;
        let n1 = set_root(OWNER, Site::plain(root.clone())).unwrap();
        let port = listen(ServeMode::Prefix).await;
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let a = one(&mut s, &format!("GET /{n1}/a.txt HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")).await;
        let n2 = set_root(OWNER, Site::plain(root.clone())).unwrap();
        // All retained nonces are checked anew; only the oldest past eight becomes stale.
        for _ in 0..SITES_PER_WINDOW - 1 {
            set_root(OWNER, Site::plain(root.clone())).unwrap();
        }
        let b = one(&mut s, &format!("GET /{n1}/a.txt HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")).await;
        let c = one(&mut s, &format!("GET /{n2}/a.txt HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")).await;
        assert_eq!((a, b, c), (200, 404, 200));
        remove_root(OWNER);
        // Pool: the old secret's cookie on the same kept connection is refused after a reopen.
        let pool = own_pool();
        const POWNER: u64 = 8_000_000_013;
        let (pport, s1) = assign_pool_port(POWNER, Site::plain(root.clone()), Vec::new).unwrap();
        let lport = listen(ServeMode::Pool(pport)).await;
        let mut s = TcpStream::connect(("127.0.0.1", lport)).await.unwrap();
        let name = pool_cookie_name(pool_cookie_host(), pport);
        let a = one(&mut s, &format!("GET /a.txt?secret={s1} HTTP/1.1\r\nHost: 127.0.0.1:{lport}\r\n\r\n")).await;
        let b = one(&mut s, &format!("GET /a.txt HTTP/1.1\r\nHost: 127.0.0.1:{lport}\r\nCookie: {name}={s1}\r\n\r\n")).await;
        let (_, s2) = assign_pool_port(POWNER, Site::plain(root.clone()), Vec::new).unwrap();
        let c = one(&mut s, &format!("GET /a.txt HTTP/1.1\r\nHost: 127.0.0.1:{lport}\r\nCookie: {name}={s1}\r\n\r\n")).await;
        let d = one(&mut s, &format!("GET /a.txt HTTP/1.1\r\nHost: 127.0.0.1:{lport}\r\nCookie: {name}={s2}\r\n\r\n")).await;
        assert_eq!((a, b, c, d), (200, 200, 403, 200));
        // And a request with neither secret nor cookie, after ones that carried them.
        assert_eq!(one(&mut s, &format!("GET /a.txt HTTP/1.1\r\nHost: 127.0.0.1:{lport}\r\n\r\n")).await, 403);
        remove_root(POWNER);
        drop(pool);
        // Video: the grant token is looked up on each request of a kept connection, so a wrong or missing one is
        // refused between two valid ones.
        let movie = root.join("clip.mp4");
        std::fs::write(&movie, b"movie").unwrap();
        let token = crate::pages::video::register_video(movie).unwrap();
        let vport = {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    tokio::spawn(async move {
                        let _ = crate::pages::video::handle_conn(stream).await;
                    });
                }
            });
            port
        };
        let mut s = TcpStream::connect(("127.0.0.1", vport)).await.unwrap();
        let host = format!("Host: 127.0.0.1:{vport}\r\n");
        let a = one(&mut s, &format!("GET /{token} HTTP/1.1\r\n{host}\r\n")).await;
        let b = one(&mut s, &format!("GET /not-a-grant HTTP/1.1\r\n{host}\r\n")).await;
        let c = one(&mut s, &format!("GET / HTTP/1.1\r\n{host}\r\n")).await;
        let d = one(&mut s, &format!("GET /{token} HTTP/1.1\r\n{host}\r\n")).await;
        assert_eq!((a, b, c, d), (200, 404, 404, 200));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The site's prefix server and the video server, each serving `clip.mp4` of `root`: the name, the port, the path
    /// asked for and the file's name in the log.
    async fn both_servers(owner: u64, root: &Path) -> [(&'static str, u16, String, String); 2] {
        let nonce = set_root(owner, Site::plain(root.to_path_buf())).unwrap();
        let site = listen(ServeMode::Prefix).await;
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let video = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let _ = crate::pages::video::handle_conn(stream).await;
                });
            }
        });
        let token = crate::pages::video::register_video(root.join("clip.mp4")).unwrap();
        [
            ("site", site, format!("/{nonce}/clip.mp4"), format!("{}/clip.mp4", root.display())),
            ("video", video, format!("/{token}"), root.join("clip.mp4").display().to_string()),
        ]
    }

    /// The whole reply to `ask` on the kept connection `s`, head and body, byte for byte.
    async fn reply(s: &mut TcpStream, ask: &str) -> Vec<u8> {
        s.write_all(ask.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        while !raw.ends_with(b"\r\n\r\n") {
            raw.push(s.read_u8().await.expect("a reply's head"));
        }
        let head = String::from_utf8(raw.clone()).unwrap();
        let len: usize = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
        let mut body = vec![0; len];
        s.read_exact(&mut body).await.expect("the reply whole");
        raw.extend(body);
        raw
    }

    /// Moves the clock past `FILE_SLOW`; nothing waits for it.
    async fn past_slow() {
        tokio::time::pause();
        tokio::time::advance(crate::pages::http::FILE_SLOW + Duration::from_secs(1)).await;
        tokio::time::resume();
    }

    /// The lines the blocking threads of a runtime have logged about the file system.
    #[derive(Clone, Default)]
    struct Told(Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Told {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl Told {
        fn lines(&self) -> Vec<String> {
            let log = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
            log.lines().filter(|l| l.contains("the file system")).map(str::to_string).collect()
        }
    }

    /// A share that stops answering for a while, at each wait a served file makes on it, on both servers: nothing is
    /// logged while the wait is held; once it has ended one line names the file and the wait, written on a blocking thread
    /// and never on the runtime's; and the reply is the one an answering file system gives, byte for byte. A file system
    /// that answers in time is not told.
    #[test]
    fn a_slow_file_system_is_told_once_it_answers_and_the_reply_is_whole() {
        let told = Told::default();
        let sink = told.clone();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .on_thread_start(move || {
                let sink = sink.clone();
                let log = tracing_subscriber::fmt().with_ansi(false).without_time().with_writer(move || sink.clone()).finish();
                std::mem::forget(sot_platform::test_log::install(log));
            })
            .build()
            .unwrap();
        // The runtime's own thread is this one.
        let on_runtime = sot_platform::test_log::capture();
        runtime.block_on(async {
            let root = root_with("slow", b"x").canonicalize().unwrap();
            // From byte 7 on it is two reads long.
            std::fs::write(root.join("clip.mp4"), (0..100 * 1024u32).map(|i| i as u8).collect::<Vec<_>>()).unwrap();
            const OWNER: u64 = 8_000_000_093;
            let mut count = 0;
            for (server, port, path, file) in both_servers(OWNER, &root).await {
                let ask = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nRange: bytes=7-\r\n\r\n");
                let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                for (at, wait) in ["open", "length", "seek", "read", "read"].into_iter().enumerate() {
                    let case = format!("{server}, wait {at}, {wait}");
                    let prompt = reply(&mut s, &ask).await;
                    assert!(prompt.starts_with(b"HTTP/1.1 206 ") && prompt.ends_with(&[254, 255]), "{case}");
                    let arm = sot_platform::test_hold::Holds::here().arm("pages.file").key(&file).hold(at + 1);
                    let held = async {
                        for answered in 0..at {
                            arm.reached_async(answered).await;
                            arm.release(answered);
                        }
                        arm.reached_async(at).await;
                        past_slow().await;
                        // Long enough for a line written at the bound to be there.
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        let while_held = told.lines().len();
                        arm.release(at);
                        while_held
                    };
                    let (slow, while_held) = tokio::join!(reply(&mut s, &ask), held);
                    assert!(slow == prompt, "{case}: the reply differs from the prompt one");
                    assert_eq!(while_held, count, "{case}: told while held, or a prompt wait told: {:?}", told.lines());
                    count += 1;
                    let _ = tokio::time::timeout(Duration::from_secs(20), async {
                        while told.lines().len() < count {
                            tokio::time::sleep(Duration::from_millis(5)).await;
                        }
                    })
                    .await;
                    let lines = told.lines();
                    assert_eq!(lines.len(), count, "{case}: {lines:?}");
                    let line = lines.last().unwrap();
                    assert!(line.contains("WARN") && line.contains("page server: the file system took "), "{case}: {line}");
                    assert!(line.contains(&format!("file={file:?} wait={wait:?}")), "{case}: {line}");
                }
            }
            assert!(!on_runtime.text().contains("the file system"), "told on the runtime's thread: {}", on_runtime.text());
            remove_root(OWNER);
            let _ = std::fs::remove_dir_all(&root);
        });
    }

    /// Two hundred requests on a stalled share hold what two hundred waits hold, and no more however long it lasts: each
    /// client asks again as soon as it is answered, as a browser does, and none is answered until the share does. In a
    /// process of its own, so that the threads and descriptors counted are this test's.
    #[cfg(target_os = "linux")]
    #[test]
    fn held_requests_take_no_more_threads_or_descriptors_as_the_stall_goes_on() {
        if !sot_platform::test_isolated::run_isolated(
            "pages::site::tests::kept_connection_tests::held_requests_take_no_more_threads_or_descriptors_as_the_stall_goes_on",
        ) {
            return;
        }
        const HELD: usize = 200;
        const OWNER: u64 = 8_000_000_094;
        let count = |what: &str| std::fs::read_dir(format!("/proc/self/{what}")).unwrap().count();
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            let root = root_with("held", b"x").canonicalize().unwrap();
            std::fs::write(root.join("clip.mp4"), b"movie").unwrap();
            let [(_, port, path, file), _] = both_servers(OWNER, &root).await;
            let ask = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
            let arm = sot_platform::test_hold::Holds::here().arm("pages.file").key(&file).hold(usize::MAX);
            let (threads, descriptors) = (count("task"), count("fd"));
            let clients: Vec<_> = (0..HELD)
                .map(|_| {
                    let ask = ask.clone();
                    tokio::spawn(async move {
                        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                        let mut asked = 1;
                        while !reply(&mut s, &ask).await.starts_with(b"HTTP/1.1 200 ") {
                            asked += 1;
                        }
                        asked
                    })
                })
                .collect();
            // A descriptor for each end of a connection and one for its file, whose open is told as answered only at the
            // stand-in's release.
            while (arm.arrivals(), count("fd") - descriptors) != (HELD, 3 * HELD) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let first = count("task") - threads;
            println!("{HELD} held requests: {first} threads, {} descriptors", 3 * HELD);
            for _ in 0..4 {
                past_slow().await;
                // Long enough for a client that was answered to ask again.
                tokio::time::sleep(Duration::from_millis(200)).await;
                assert_eq!((arm.arrivals(), count("fd") - descriptors), (HELD, 3 * HELD));
                assert!(count("task") - threads <= first, "{} threads, at first {first}", count("task") - threads);
            }
            drop(arm);
            for client in clients {
                assert_eq!(client.await.unwrap(), 1, "each request is answered once, and whole");
            }
            remove_root(OWNER);
            let _ = std::fs::remove_dir_all(&root);
        });
    }
}
