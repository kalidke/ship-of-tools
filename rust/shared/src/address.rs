//! The forms of a pointer's address and the one match of a folder against the pointers: the single owner of both.
//!
//! The server checks no form; the client writes the form (`repository_address`, `is_folder_address`, `is_repo_path`) and
//! normalizes what it reads before comparing (`owner`). `src/fixtures/vectors.json` (revision 10, `repository_addresses`)
//! holds the remote-to-address pairs the first is tested against.

use crate::{Store, Value};

/// A repository's address made from a git remote: the scheme, the user and credentials and the port dropped, `user@host:path`
/// read as `host/path`, the host in lowercase and the path as it is with a trailing `/` and then a trailing `.git`
/// dropped; a remote that is a path (or a `file:` URL) gives the path, and an address already in its form (`host/path`) is read
/// as it is. `None` for a remote that names no repository.
pub fn repository_address(remote: &str) -> Option<String> {
    let remote = remote.trim();
    if remote.is_empty() || remote.contains('\\') || remote.chars().any(char::is_control) {
        return None;
    }
    if remote.starts_with('/') {
        return named(remote);
    }
    if let Some((scheme, rest)) = remote.split_once("://") {
        let scheme_ok = scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c));
        if !scheme_ok {
            return None;
        }
        let (authority, path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
        let path = format!("/{path}");
        if scheme.eq_ignore_ascii_case("file") && (authority.is_empty() || authority.eq_ignore_ascii_case("localhost")) {
            return named(&path);
        }
        let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        let host = match host.rsplit_once(':') {
            Some((h, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => h,
            _ => host,
        };
        return host_and(host, &path);
    }
    // user@host:path or host:path; a one-letter host is a drive, not a computer.
    if let Some((front, path)) = remote.split_once(':').filter(|(front, _)| !front.contains('/')) {
        let host = front.rsplit_once('@').map_or(front, |(_, h)| h);
        if host.len() < 2 {
            return None;
        }
        return host_and(host, &format!("/{}", path.trim_start_matches('/')));
    }
    // An address already in its form, `host/path`, which is read as it is (so a stored address is read as a remote is).
    let (host, path) = remote.split_once('/')?;
    host_and(host, &format!("/{path}"))
}

/// `host` and the `/`-led `path` as an address, the path stripped of its trailing `/` and `.git`.
fn host_and(host: &str, path: &str) -> Option<String> {
    if host.is_empty() || host.contains('/') || host.chars().any(char::is_whitespace) {
        return None;
    }
    let path = named(path)?;
    Some(format!("{}{path}", host.to_ascii_lowercase()))
}

/// `path` with its trailing `/` and then its trailing `.git` dropped, when something is left of it past the first `/`.
fn named(path: &str) -> Option<String> {
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    (path.len() > 1 && path.starts_with('/')).then(|| path.to_string())
}

/// A folder pointer's address: absolute, with no `.` or `..` or empty part and no trailing `/`. (The specification forbids a
/// leading `~`, which an absolute address cannot have; a `~` inside a name is a name.)
pub fn is_folder_address(address: &str) -> bool {
    address.starts_with('/') && parts_ok(&address[1..])
}

/// A repository pointer's `path`: a folder of the repository from its top, so relative, under the same part rules.
pub fn is_repo_path(path: &str) -> bool {
    !path.starts_with('/') && parts_ok(path)
}

fn parts_ok(parts: &str) -> bool {
    !parts.is_empty() && !parts.contains('\\') && parts.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

/// Where a session is: its folder (absolute, links resolved), the folder's path from the top of its checkout (empty at the top,
/// and for a folder in no checkout) and every remote's url of that checkout.
pub struct Place<'a> {
    pub folder: &'a str,
    pub path: &'a str,
    pub remotes: &'a [String],
}

/// Which project a folder belongs to.
#[derive(Debug, PartialEq)]
pub enum Owner {
    /// The one node whose pointer names the most specific folder holding the session's.
    Node(String),
    /// Several nodes' pointers name equally specific folders: their ids.
    Several(Vec<String>),
    None,
}

/// The depth (number of parts) of an absolute folder.
fn depth(folder: &str) -> usize {
    folder.split('/').filter(|p| !p.is_empty()).count()
}

/// `remote`'s repository as two are compared: its address, whatever the capitals of the path. Of a stored address too, which
/// is read as a remote is.
fn compared(remote: &str) -> Option<String> {
    repository_address(remote).map(|a| a.to_lowercase())
}

/// The top folder of a checkout of the repository at `address` among `places`: one with a remote of that address (compared as
/// `owner` compares them), the folder less its path in the checkout. Of several the first by the bytes of its top, so every
/// open of one address gives the same; `None` when no place is in a checkout of it.
pub fn checkout_of(address: &str, places: &[Place]) -> Option<String> {
    let wanted = compared(address)?;
    let top = |place: &Place| match place.path {
        "" => Some(place.folder.to_string()),
        path => place.folder.strip_suffix(path)?.strip_suffix('/').filter(|top| !top.is_empty()).map(String::from),
    };
    places.iter().filter(|p| p.remotes.iter().any(|r| compared(r).as_ref() == Some(&wanted))).filter_map(top).min()
}

/// The owner of `place` among the copy's pointers, those of a retired or unknown node and the ended ones left out. A folder pointer names its
/// address, and holds the session's folder when that is the address or inside it. A repository pointer holds it when its
/// address (read as a remote would be, compared ignoring case) is that of one of the checkout's remotes and its `path`, whole
/// repository when absent, is the session's path or a parent of it; it names the folder its `path` is in this checkout. The
/// most specific folder named wins, in the one absolute depth; a tie between two nodes is `Several`, never a choice.
pub fn owner(store: &Store, place: &Place) -> Owner {
    let remotes: Vec<String> = place.remotes.iter().filter_map(|r| compared(r)).collect();
    let session_path: Vec<&str> = place.path.split('/').filter(|p| !p.is_empty()).collect();
    let text = |fields: &std::collections::BTreeMap<String, Value>, name: &str| match fields.get(name) {
        Some(Value::Text(t)) => Some(t.clone()),
        _ => None,
    };
    let mut best: Option<usize> = None;
    let mut nodes: Vec<String> = Vec::new();
    for pointer in store.records_of("pointer") {
        let (Some(node), Some(kind), Some(address)) = (text(&pointer.fields, "node"), text(&pointer.fields, "type"), text(&pointer.fields, "address")) else { continue };
        let active = store.record("node", &node).is_some_and(|n| text(&n.fields, "state").as_deref() != Some("retired"));
        if !active || text(&pointer.fields, "state").as_deref() == Some("ended") {
            continue;
        }
        let named_depth = match kind.as_str() {
            "folder" => {
                let folder = address.trim_end_matches('/');
                let inside = place.folder == folder || place.folder.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'));
                (is_folder_address(folder) && inside).then(|| depth(folder))
            }
            "repository" => {
                let Some(wanted) = compared(&address) else { continue };
                let path = text(&pointer.fields, "path").unwrap_or_default();
                let wanted_path: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
                let held = remotes.contains(&wanted) && session_path.starts_with(&wanted_path);
                held.then(|| depth(place.folder).saturating_sub(session_path.len() - wanted_path.len()))
            }
            _ => None,
        };
        let Some(named_depth) = named_depth else { continue };
        match best {
            Some(b) if named_depth < b => {}
            Some(b) if named_depth == b => nodes.push(node),
            _ => {
                best = Some(named_depth);
                nodes = vec![node];
            }
        }
    }
    nodes.sort();
    nodes.dedup();
    match nodes.len() {
        0 => Owner::None,
        1 => Owner::Node(nodes.remove(0)),
        _ => Owner::Several(nodes),
    }
}
