//! Opening a place of a project (`shared.open_place`): where the pointer's folder is on this computer, and the link to it in
//! the folder of the project's chat, through whose files the place is then read (shared's contract, the daemon's half).
//! The address a request names is the one its row showed, compared with the record's and never opened itself, and no path is
//! checked by its text here: the link is made following no link, and a read of the place is an ordinary files request of the
//! chat's session, whose resolver is the boundary.

use std::io::{Error, ErrorKind};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use sot_shared::Value as Field;
use sot_shared::{checkout_of, is_folder_address, project_tree, repository_address, Place, Store};

use crate::pages::site::verbs::{SharedAnswer, SharedCode, SharedRefusal};
use crate::rows::ops::project_chat;
use crate::rows::Workspace;
use crate::shared_suggest::Found;

/// How long the look at a place's folder and the making of its link may take together before the place is said to be slow.
pub(crate) const FOLDER_BOUND: Duration = Duration::from_secs(5);

/// Why a place is not opened.
#[derive(Debug, PartialEq)]
pub(crate) enum Stop {
    /// It does not open on this computer: the answer's `why`.
    Shut(&'static str),
    /// The record's address or path is not the one the request says its row showed: what it is now, as the tree lists it.
    Changed { address: String, path: Option<String> },
    /// Something in the chat's folder stands where the link goes, in words.
    InTheWay(String),
    /// A fault, in words.
    Fault(String),
}

impl Stop {
    pub(crate) fn answer(self) -> SharedAnswer {
        let shut = |why: &str| json!({ "ok": true, "opened": false, "why": why });
        match self {
            Stop::Shut(why) => Ok(shut(why)),
            Stop::Changed { address, path } => {
                let mut answer = shut("changed");
                answer["address"] = json!(address);
                if let Some(path) = path {
                    answer["path"] = json!(path);
                }
                Ok(answer)
            }
            Stop::InTheWay(words) => {
                let mut answer = shut("in_the_way");
                answer["words"] = json!(words.replace(char::is_control, " "));
                Ok(answer)
            }
            Stop::Fault(words) => Err(SharedRefusal { code: SharedCode::Fault, words }),
        }
    }
}

/// What a request names: a place by its pointer, and the address and path the row of it showed when the person asked.
pub(crate) struct Shown {
    pub(crate) pointer: String,
    pub(crate) address: String,
    pub(crate) path: Option<String>,
}

impl Shown {
    /// The request's `place`. `None` for any other shape, among them the pointer alone an earlier window sent, whose row's
    /// address is not known: nothing is opened for it.
    pub(crate) fn of(payload: &Value) -> Option<Self> {
        let place = payload.get("place")?;
        let text = |member: &str| place.get(member).and_then(Value::as_str).map(str::to_string);
        let path = match place.get("path") {
            None => None,
            Some(path) => Some(path.as_str()?.to_string()),
        };
        Some(Shown { pointer: text("pointer")?, address: text("address")?, path })
    }
}

/// A place that is listed, at the address and path its row showed, which are the record's own.
pub(crate) struct Asked {
    pointer: String,
    pub(crate) node: String,
    group: &'static str,
    pub(crate) kind: String,
    address: String,
    path: Option<String>,
}

/// The place `shown` among those the project tree lists (`project_tree`, the one rule of what is listed), or why it opens
/// nothing: not listed, or listed now at another address or path than its row showed, which a member can change at any time.
/// A record whose address or path is not what the tree shows of it (a control character, shown as a space) names a folder no
/// row can show, and is no folder a place opens at.
pub(crate) fn listed(store: &Store, shown: Shown) -> Result<Asked, Stop> {
    let tree = project_tree(store, store.server_keeps_links());
    let found = tree.nodes.iter().find_map(|(node, n)| n.places.iter().find(|p| p.pointer == shown.pointer).map(|p| (node, p)));
    let (Some((node, place)), Some(record)) = (found, store.record("pointer", &shown.pointer)) else { return Err(Stop::Shut("not_listed")) };
    if (&place.address, &place.path) != (&shown.address, &shown.path) {
        return Err(Stop::Changed { address: place.address.clone(), path: place.path.clone() });
    }
    let text = |field: &str| match record.fields.get(field) {
        Some(Field::Text(text)) if !text.is_empty() => Some(text.clone()),
        _ => None,
    };
    if (text("address").unwrap_or_default(), text("path")) != (shown.address.clone(), shown.path.clone()) {
        return Err(Stop::Shut("not_a_folder"));
    }
    Ok(Asked { pointer: shown.pointer, node: node.clone(), group: place.group, kind: text("type").unwrap_or_default(), address: shown.address, path: shown.path })
}

/// Opens `asked` in `chat`, its project's: the folder a folder pointer names, or of a repository the checkout among
/// `checkouts`, looked at and linked on a blocking thread within `bound`. The answer names the chat, the node its files list
/// and the folder. A task the bound left behind goes on until the file system answers it.
pub(crate) async fn opened(asked: Asked, chat: Arc<Workspace>, checkouts: Vec<(String, Found)>, bound: Duration) -> Result<Value, Stop> {
    let (folder, named, path, missing) = match asked.kind.as_str() {
        "folder" if is_folder_address(&asked.address) => (asked.address.clone(), asked.address, None, Stop::Shut("no_folder")),
        "repository" => {
            let places: Vec<Place> = checkouts.iter().map(|(_, f)| Place { folder: &f.folder, path: &f.path, remotes: &f.remotes }).collect();
            let top = checkout_of(&asked.address, &places).ok_or(Stop::Shut("no_checkout"))?;
            (top, repository_address(&asked.address).unwrap_or_default(), asked.path, Stop::Shut("no_checkout"))
        }
        _ => return Err(Stop::Shut("not_a_folder")),
    };
    let entry = project_chat::place_entry(asked.group, named.rsplit('/').next().unwrap_or_default(), &asked.pointer);
    let node_id = format!("files:{entry}{}", path.map(|p| format!("/{p}")).unwrap_or_default());
    let answer = json!({ "ok": true, "opened": true, "workspace_id": chat.workspace_id, "node_id": node_id, "folder": folder.replace(char::is_control, " ") });
    let (folder, pointer) = (PathBuf::from(folder), asked.pointer);
    let made = tokio::task::spawn_blocking(move || {
        sot_platform::hold_point!("shared.open_place.folder", pointer);
        if !folder.is_dir() {
            return Err(missing);
        }
        project_chat::link_place(&chat, &entry, &folder).map_err(|e| refused(e, &entry))
    });
    match tokio::time::timeout(bound, made).await {
        Err(_) => Err(Stop::Shut("slow")),
        Ok(Err(_)) => Err(Stop::Fault("the work of opening the place did not finish".into())),
        Ok(Ok(made)) => made.map(|()| answer),
    }
}

/// What a link that was not made is said as: platform's refusal of what stands at the name or on the way to it names the
/// entry, and any other error is a fault, among them that of a computer whose platform makes no link: Windows, where no
/// project has a chat either (`project_chat::not_made_here`), so no open comes this far.
fn refused(e: Error, entry: &str) -> Stop {
    match e.kind() {
        ErrorKind::AlreadyExists | ErrorKind::InvalidInput => Stop::InTheWay(format!("the link {entry} cannot be made in the folder of the project's chat: {e}")),
        _ => Stop::Fault(format!("the link {entry} could not be made in the folder of the project's chat: {e}")),
    }
}

#[cfg(test)]
#[path = "shared_place_tests.rs"]
mod tests;
