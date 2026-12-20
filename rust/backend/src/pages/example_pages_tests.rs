// The rule for the example pages: an `.html` file under `examples/` loads nothing from an internet address (a page in the
// preview pane reaches this computer's own address only) and every file it loads is tracked. The test reads the tracked
// files of the repository, outside this crate (gate piece `tree examples`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use sot_platform::test_wait::run_within;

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
