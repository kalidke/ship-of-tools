//! The rules every view keeps: the granted origin, the page's place, WebView2's arguments and its data folder.

use sot_platform::host::env::Env;

use super::{browser_args, data_folder_in, keep_fragment, Origin};

#[test]
fn admits_only_the_granted_origin() {
    let granted = Origin::of("http://127.0.0.1:1236/p/abc/index.html").expect("an http origin");
    for same in ["http://127.0.0.1:1236/", "http://127.0.0.1:1236/p/other?q=1#frag", "HTTP://127.0.0.1:1236/x"] {
        assert!(granted.admits(same), "{same} is the granted origin");
    }
    for other in [
        "https://127.0.0.1:1236/",
        "http://127.0.0.1:1237/",
        "http://127.0.0.1/",
        "http://localhost:1236/",
        "http://127.0.0.1.example:1236/",
        "http://127.0.0.1:1236@elsewhere/",
        "http://user:pw@elsewhere:1236/",
        "file:///etc/hosts",
        "data:text/html,x",
        "not a url",
    ] {
        assert!(!granted.admits(other), "{other} is not the granted origin");
    }
    assert!(Origin::of("file:///etc/hosts").is_none(), "a file has no origin to grant");
    // A default port is the same origin spelled either way.
    assert!(Origin::of("http://localhost/").expect("origin").admits("http://localhost:80/x"));
}

#[test]
fn a_new_url_keeps_the_current_fragment() {
    let here = "http://127.0.0.1:1236/p/a/index.html#/session/7";
    assert_eq!(keep_fragment(here, "http://127.0.0.1:1300/p/b/index.html"), "http://127.0.0.1:1300/p/b/index.html#/session/7");
    // A fragment the new URL carries is the new URL's own; a page with none keeps none.
    assert_eq!(keep_fragment(here, "http://127.0.0.1:1300/p/b/#top"), "http://127.0.0.1:1300/p/b/#top");
    assert_eq!(keep_fragment("http://127.0.0.1:1236/p/a/", "http://127.0.0.1:1300/p/b/"), "http://127.0.0.1:1300/p/b/");
    // What is not a URL is passed on as given.
    assert_eq!(keep_fragment("not a url", "http://127.0.0.1:1300/"), "http://127.0.0.1:1300/");
}

#[test]
fn browser_args_keep_wry_defaults_and_add_the_dead_proxy() {
    let args = browser_args();
    // wry 0.58.2 (`src/webview2/mod.rs`, the default of `additional_browser_args`): a given set replaces these.
    assert!(args.starts_with("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection "), "{args}");
    assert!(args.contains(" --proxy-server=http://127.0.0.1:9 "), "{args}");
    assert!(args.ends_with(" --proxy-bypass-list=127.0.0.1;localhost"), "{args}");
}

#[test]
fn the_view_data_folder_is_per_computer() {
    let on = |host: &str| {
        let env = Env::empty()
            .with("XDG_STATE_HOME", "/state")
            .with("LOCALAPPDATA", "/state")
            .with("SOT_SELF_HOST", host);
        data_folder_in(&env).expect("a host name")
    };
    let (a, b) = (on("one"), on("two"));
    let state = if cfg!(windows) { "/state/sot/state" } else { "/state/sot" };
    assert_eq!(a, std::path::Path::new(state).join("webview").join("one"));
    assert_ne!(a, b);
    assert_eq!(b.parent(), a.parent(), "two computers' folders sit side by side");
}
