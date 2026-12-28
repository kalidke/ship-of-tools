// The rule for the example pages: an `.html` file under `examples/` loads nothing from an internet address (a page in the
// preview pane reaches this computer's own address only) and every file it loads is tracked. The test reads the tracked
// files of the repository, outside this crate (gate piece `tree examples`).
//
// The rule for the Projects page that ships with the release (`rust/backend/pages/projects`, in this crate's folder), which
// has rights an example has not, is stricter: it is exactly the tracked files its entry loads, from beside it. The page's
// worked cases (`rust/backend/pages/tests`) run here too, in node.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use sot_platform::test_wait::{run_within, try_run_within};

use super::http::content_type;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tracked() -> BTreeSet<String> {
    let out = run_within(Command::new("git").current_dir(repo()).args(["ls-files", "-z"]), Duration::from_secs(30)).ok();
    out.stdout.split('\0').filter(|s| !s.is_empty()).map(String::from).collect()
}

/// Every address an HTML text loads: a `src`, `poster` or `data` attribute, an `href` of a `<link>`, and an `@import` or
/// `url(...)` in any text (a style block or a style attribute). An `<a href>` is a link a person clicks, not a load.
fn loads(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        let end = rest.find('>').unwrap_or(rest.len());
        let tag = &rest[..end];
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_ascii_lowercase();
        let mut attrs = tag[name.len().min(tag.len())..].trim_start();
        while let Some(eq) = attrs.find('=') {
            let key = attrs[..eq].split_whitespace().last().unwrap_or("").to_ascii_lowercase();
            let after = attrs[eq + 1..].trim_start();
            let (val, next) = match after.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let body = &after[1..];
                    let close = body.find(q).unwrap_or(body.len());
                    (&body[..close], &body[(close + 1).min(body.len())..])
                }
                _ => {
                    let close = after.find(char::is_whitespace).unwrap_or(after.len());
                    (&after[..close], &after[close..])
                }
            };
            if matches!(key.as_str(), "src" | "poster" | "data") || (key == "href" && name == "link") {
                found.push(val.to_string());
            }
            if key == "style" {
                found.extend(css_loads(val));
            }
            attrs = next;
        }
    }
    // a style block: its text runs between tags, so scan the whole file for the two CSS forms
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(s) = lower[from..].find("<style") {
        let open = from + s;
        let Some(close) = lower[open..].find("</style") else { break };
        found.extend(css_loads(&html[open..open + close]));
        from = open + close;
    }
    found
}

fn css_loads(css: &str) -> Vec<String> {
    let mut found = Vec::new();
    for word in ["url(", "@import"] {
        let mut rest = css;
        while let Some(i) = rest.find(word) {
            rest = &rest[i + word.len()..];
            let arg = rest.trim_start();
            let arg = arg.trim_start_matches(['"', '\'']);
            let end = arg.find(['"', '\'', ')', ';']).unwrap_or(arg.len());
            found.push(arg[..end].trim().to_string());
        }
    }
    found
}

fn is_address(s: &str) -> bool {
    let s = s.trim().to_ascii_lowercase();
    s.starts_with("http://") || s.starts_with("https://") || s.starts_with("//")
}

/// The problems of one page: each load that is an address, or a relative file that is not tracked.
fn problems(page: &str, html: &str, tracked: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for load in loads(html) {
        if is_address(&load) {
            out.push(format!("{page} loads {load} from an internet address"));
        } else if load.starts_with("data:") || load.starts_with('#') || load.is_empty() {
            continue;
        } else {
            let rel = load.split(['?', '#']).next().unwrap();
            // text, never `Path`: git's names use `/` on every system
            let mut parts: Vec<&str> = page.split('/').collect();
            parts.pop();
            for part in rel.split('/') {
                match part {
                    "" | "." => {}
                    ".." => {
                        parts.pop();
                    }
                    other => parts.push(other),
                }
            }
            let path = parts.join("/");
            if !tracked.contains(&path) {
                out.push(format!("{page} loads {load}, which is not a tracked file"));
            }
        }
    }
    out
}

#[test]
fn an_example_page_loads_nothing_from_an_internet_address_and_every_file_it_loads_is_tracked() {
    let tracked = tracked();
    let pages: Vec<&String> = tracked.iter().filter(|p| p.starts_with("examples/") && p.ends_with(".html")).collect();
    assert!(pages.iter().any(|p| p.ends_with("preview/sample.html")), "the example page is not tracked");
    let mut bad = Vec::new();
    for page in pages {
        let html = std::fs::read_to_string(repo().join(page)).unwrap();
        bad.extend(problems(page, &html, &tracked));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_rule_names_each_kind_of_load_and_spares_a_link_a_person_clicks() {
    let tracked: BTreeSet<String> = ["examples/p/a.html", "examples/p/ok.png"].map(String::from).into();
    let html = r#"<link rel="stylesheet" href="https://x/a.css"><script src='//x/b.js'></script>
        <img src="ok.png"><img src="./ok.png"><img src="sub/../ok.png"><img src="missing.png"><video src="http://x/v.mp4"><source src="ok.png"></video>
        <style>@import "https://x/c.css"; p { background: url( 'https://x/d.png' ); } @font-face { src: url(f.woff2); }</style>
        <a href="https://example.org/">a link</a><a href="missing.html">another</a>"#;
    let got = problems("examples/p/a.html", html, &tracked).join("\n");
    for want in ["https://x/a.css", "//x/b.js", "missing.png", "http://x/v.mp4", "https://x/c.css", "https://x/d.png", "f.woff2"] {
        assert!(got.contains(want), "{want} not named in:\n{got}");
    }
    assert!(!got.contains("example.org") && !got.contains("missing.html"), "{got}");
    assert_eq!(got.lines().count(), 7, "{got}");
}

#[test]
fn a_page_server_gives_a_browser_the_types_it_needs_for_a_page_s_style_script_and_font() {
    assert_eq!(content_type(Path::new("katex/katex.min.css")), "text/css; charset=utf-8");
    assert_eq!(content_type(Path::new("katex/katex.min.js")), "text/javascript; charset=utf-8");
    assert_eq!(content_type(Path::new("katex/fonts/KaTeX_Main-Regular.woff2")), "font/woff2");
}

/// Where the Projects page lies, from the top of the repository; `pages::ops` serves the same folder.
const SHIPPED: &str = "rust/backend/pages/projects/";

/// The content policy the shipped page carries, letter for letter. It frames its own origin alone, for the decision page of a
/// question: the frame shows what the verb `open` answers with `embed`, which the daemon serves in a sandbox, so what is framed
/// has an opaque origin and can neither read the page around it nor post as it
/// (`tests/page_channel.rs::an_embedded_question_page_is_on_the_callers_origin_and_one_per_caller`).
const POLICY: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'self'; script-src 'self'; style-src 'self'; \
    img-src 'self' data:; connect-src 'self'; form-action 'none'; frame-src 'self'; object-src 'none'; base-uri 'none'\">";

/// The endings of a file a script could name to load.
const LOADED: [&str; 7] = [".js", ".css", ".json", ".html", ".svg", ".png", ".woff2"];

/// Each quoted name in a script that ends as a file's does: the last word before the closing quote.
fn quoted_files(script: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, quote) in script.char_indices().filter(|(_, c)| matches!(c, '"' | '\'' | '`')) {
        let before = &script[..at];
        if LOADED.iter().any(|end| before.ends_with(end)) {
            let start = before.rfind(|c: char| c == quote || c.is_whitespace()).map_or(0, |i| i + 1);
            found.push(before[start..].to_string());
        }
    }
    found
}

/// The internet addresses a text holds: `http://` or `https://` with a host after it.
fn addresses(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    ["http://", "https://"]
        .iter()
        .flat_map(|scheme| lower.match_indices(scheme).map(|(at, scheme)| lower[at..].chars().take(scheme.len() + 24).collect::<String>()))
        .filter(|found| found.split_once("//").is_some_and(|(_, host)| host.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '[')))
        .collect()
}

/// The breaches of the shipped page's rule by `files`, its folder's tracked files by name with their text.
fn shipped_problems(files: &BTreeMap<String, String>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(index) = files.get("index.html") else { return vec!["there is no tracked index.html".to_string()] };
    let loaded = loads(index);
    for load in &loaded {
        if load.contains('/') {
            out.push(format!("index.html loads {load}, which is no plain name"));
        } else if !files.contains_key(load) {
            out.push(format!("index.html loads {load}, which is not a tracked file beside it"));
        }
    }
    for (name, text) in files {
        if name != "index.html" && !loaded.contains(name) {
            out.push(format!("{name} is tracked and index.html does not load it"));
        }
        out.extend(addresses(text).into_iter().map(|address| format!("{name} holds the internet address {address}")));
        if name.ends_with(".css") {
            out.extend(css_loads(text).into_iter().filter(|load| is_address(load)).map(|load| format!("{name} loads {load} from an internet address")));
        }
        if name.ends_with(".js") {
            out.extend(quoted_files(text).into_iter().filter(|f| !files.contains_key(f)).map(|f| format!("{name} names {f}, which is no file beside it")));
        }
    }
    let first_load = ["<link", "<script", "<style", "<img"].iter().filter_map(|tag| index.find(tag)).min().unwrap_or(index.len());
    if !index[..first_load].contains(POLICY) {
        out.push("index.html does not carry the content policy before its first load".to_string());
    }
    out
}

/// The Projects page is served with every session's reply and the shared right, so nothing of it may come from elsewhere: the
/// tracked files of its folder are its entry and what the entry loads by a plain name, and none of them holds an internet
/// address, names a file that is not there, or loosens the content policy, which is what stops a script that a person wrote
/// into a name from running in it.
#[test]
fn the_shipped_page_loads_only_the_tracked_files_beside_it_and_nothing_from_an_internet_address() {
    let files: BTreeMap<String, String> = tracked()
        .iter()
        .filter_map(|path| path.strip_prefix(SHIPPED))
        .map(|name| (name.to_string(), std::fs::read_to_string(repo().join(SHIPPED).join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))))
        .collect();
    let bad = shipped_problems(&files);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_rule_of_the_shipped_page_names_each_kind_of_breach() {
    let page = |policy: &str, loads: &str| format!("<!DOCTYPE html>\n<meta charset=\"utf-8\">\n{policy}\n{loads}\n<p>a page</p>");
    let good = || -> BTreeMap<String, String> {
        [
            ("index.html", page(POLICY, "<link rel=\"stylesheet\" href=\"page.css\"><script src=\"page.js\"></script>")),
            ("page.css", ".a { background: url(data:image/png;base64,AA) }".to_string()),
            ("page.js", "say('page.css'); say('a link starts with https:// or http://'); say(`${x}.jsx`)".to_string()),
        ]
        .map(|(name, text)| (name.to_string(), text))
        .into()
    };
    assert_eq!(shipped_problems(&good()), Vec::<String>::new(), "a page that keeps the rule");
    let index = |policy: &str, more: &str| page(policy, &format!("<link rel=\"stylesheet\" href=\"page.css\"><script src=\"page.js\"></script>{more}"));
    let looser = POLICY.replace("script-src 'self'", "script-src 'self' 'unsafe-inline'");
    let late = format!("<script src=\"page.js\"></script><link rel=\"stylesheet\" href=\"page.css\">{POLICY}");
    let table = [
        ("a look one folder up", "index.html", index(POLICY, "<script src=\"../queue-common.js\"></script>"), "loads ../queue-common.js, which is no plain name"),
        ("an address in the entry's load", "index.html", index(POLICY, "<script src=\"//forge.example/a.js\"></script>"), "loads //forge.example/a.js, which is no plain name"),
        ("an untracked file", "index.html", index(POLICY, "<script src=\"later.js\"></script>"), "loads later.js, which is not a tracked file beside it"),
        ("a file nobody loads", "left.js", "0".to_string(), "left.js is tracked and index.html does not load it"),
        ("an address in a script", "page.js", "go('https://forge.example/a')".to_string(), "page.js holds the internet address https://forge.example"),
        ("an address by number", "page.js", "go('HTTP://[::1]:80')".to_string(), "page.js holds the internet address http://[::1]"),
        ("an address in a style", "page.css", "@import \"//forge.example/a.css\";".to_string(), "page.css loads //forge.example/a.css from an internet address"),
        ("a lookup of a missing file", "page.js", "need(\"sessions.js\")".to_string(), "page.js names sessions.js, which is no file beside it"),
        ("a lookup by a made name", "page.js", "need(`${kind}.json`)".to_string(), "page.js names ${kind}.json, which is no file beside it"),
        ("no policy", "index.html", index("", ""), "does not carry the content policy"),
        ("a looser policy", "index.html", index(&looser, ""), "does not carry the content policy"),
        ("a policy that frames any address", "index.html", index(&POLICY.replace("frame-src 'self'", "frame-src *"), ""), "does not carry the content policy"),
        ("a policy after the first load", "index.html", page("", &late), "does not carry the content policy"),
    ];
    for (what, file, text, want) in table {
        let mut files = good();
        files.insert(file.to_string(), text);
        let got = shipped_problems(&files);
        assert!(got.len() == 1 && got[0].contains(want), "{what}: {got:?}, not one breach saying {want:?}");
    }
    let mut empty = good();
    empty.remove("index.html");
    assert_eq!(shipped_problems(&empty), ["there is no tracked index.html"]);
}

/// The page's rules are held by worked cases that run in node alone (`rust/backend/pages/tests/run.mjs`). Node is found as the
/// MathJax child finds it; a computer without it, or with one older than the runner's top-level await needs, fails here in
/// words, and is not skipped.
#[test]
fn the_pages_worked_cases_pass() {
    const NEEDS: &str = "the Projects page's worked cases need node 14.8 or newer, as SOT_NODE_BIN or as node on PATH";
    let node = std::env::var("SOT_NODE_BIN").unwrap_or_else(|_| "node".to_string());
    let version = try_run_within(Command::new(&node).arg("--version"), Duration::from_secs(30)).unwrap_or_else(|why| panic!("{NEEDS}: {why}"));
    let mut parts = version.stdout.trim().trim_start_matches('v').split('.').map_while(|n| n.parse::<u32>().ok());
    let found = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    assert!(found >= (14, 8), "{NEEDS}; {node} answers {:?}", version.stdout.trim());
    let run = run_within(Command::new(&node).current_dir(repo()).arg("rust/backend/pages/tests/run.mjs"), Duration::from_secs(60));
    // a failing case is its line and the indented reasons under it
    let mut failing = false;
    let failed: Vec<&str> = run
        .stdout
        .lines()
        .filter(|line| {
            failing = line.starts_with("FAIL ") || (failing && line.starts_with(' '));
            failing
        })
        .collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(run.status.success() && run.stdout.lines().any(|line| line.contains(" passed, 0 failed, ") && !line.starts_with("0 ")), "{run}");
}

/// Where the Widgets page lies, with the pages a widget may name in `ready/`.
const WIDGETS: &str = "rust/backend/pages/widgets/";

/// The Widgets page answers every session, and frames the pages of others from its own origin, each a closed room of its own
/// (`site/tests.rs`): so it takes nothing from elsewhere either, and its content policy comes before its first load. A page that a widget
/// may name loads what lies beside it, and has an example of its data that a session can take as it is.
#[test]
fn the_widgets_page_and_the_pages_a_widget_may_name_load_only_what_ships_with_them() {
    let tracked = tracked();
    let files: Vec<&String> = tracked.iter().filter(|path| path.starts_with(WIDGETS) && !path.ends_with(".woff2")).collect();
    let mut bad = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(repo().join(path)).unwrap();
        let html = if path.ends_with(".css") { format!("<style>{text}</style>") } else { text.clone() };
        if path.ends_with(".css") || path.ends_with(".html") { bad.extend(problems(path, &html, &tracked)); }
        // the name of SVG's own namespace is no address that is loaded
        let named = text.replace("http://www.w3.org/2000/svg", "");
        if !path.ends_with(".txt") { bad.extend(addresses(&named).into_iter().map(|address| format!("{path} holds the internet address {address}"))); }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let index = std::fs::read_to_string(repo().join(WIDGETS).join("index.html")).unwrap();
    let policy = index.find("http-equiv=\"Content-Security-Policy\" content=\"default-src 'self'; script-src 'self'; style-src 'self';").expect("the content policy");
    assert!(policy < index.find("<link").unwrap() && !index.contains("unsafe"), "{index}");
    let ready: Vec<&str> = files.iter().filter_map(|path| path.strip_prefix(WIDGETS)?.strip_prefix("ready/")?.strip_suffix(".html")).collect();
    assert!(ready.len() >= 3, "{ready:?}");
    for name in ready {
        assert!(sot_protocol::is_ready_page(name), "{name}");
        let example = std::fs::read(repo().join(WIDGETS).join(format!("ready/{name}.json"))).unwrap_or_else(|e| panic!("{name} has no example: {e}"));
        let json: serde_json::Value = serde_json::from_slice(&example).unwrap_or_else(|e| panic!("{name}.json: {e}"));
        assert!(json.is_object() && example.len() < 1024 * 1024, "{name}.json is no object a widget's file could hold");
    }
}
