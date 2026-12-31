//! The page channel. The server supplies facts and a command bus; pages never reaches into the row registry or roster.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};
use sot_protocol::FeCommandEvt;
use tokio::net::TcpStream;
use tokio::sync::{broadcast, OwnedSemaphorePermit, Semaphore};

use crate::clients::ActiveFrontend;
use crate::pages::http::{read_body, write_json, Request, MAX_BODY, SHARED_BODY};
use super::{Capability, links::Site};

const MAX_IN_FLIGHT: usize = 4;
const HANDLER_BOUND: Duration = Duration::from_secs(5);
const DIRECT_BOUND: Duration = Duration::from_secs(15);

/// What a document without the shared right is told by a shared verb and by `select` (`no_shared_scope`): the two pages that
/// have the right.
const NO_SHARED_SCOPE: &str =
    "the shared verbs answer only Ship of Tools' own Projects page and the page set as the home page in the window's settings ([home] page)";

/// The queue's view of an answer named in a question line.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PageOption {
    pub key: String,
    pub text: String,
}

/// The queue's view of a session. Empty strings mean that the registry has no value.
#[derive(Serialize)]
pub(crate) struct PageRow {
    pub handle: String,
    pub host: String,
    pub repo: String,
    pub row: String,
    pub state: String,
    pub summary: String,
    pub question: String,
    pub options: Vec<PageOption>,
    pub recommend: String,
    pub page: String,
    pub waiting: String,
    pub status_at: String,
    pub last_seen: String,
    /// The shared-workspace project the session is in, and the widgets of its folder with the newest one a page draws beside
    /// them, each left out when the session has none (wire guarantee 20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<sot_protocol::ProjectRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widget: Option<sot_protocol::Widget>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub widgets: Vec<sot_protocol::Widget>,
}

/// One widget whole, as its file has it now.
pub(crate) struct WidgetFile {
    pub widget: sot_protocol::Widget,
    /// The file's `data`, an object: what a widget's page draws.
    pub data: Value,
    /// The session's folder, and the path from there of the picture, or of the page of its own, that was asked for; a page of the release's
    /// is no file of the folder.
    pub root: PathBuf,
    pub file: Option<String>,
}

/// Why one widget is not given now.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NoWidget {
    /// The session shows none of this name.
    NotShown,
    /// Its file was caught in a write: a later ask finds it whole.
    InAWrite,
    /// The session's folder has not answered the last look at it.
    FolderOut,
}

/// Where the release keeps its Widgets page, below the resource root, and beneath it, in `ready/`, the pages a widget may name.
pub(in crate::pages) const WIDGETS_PAGE_DIR: &str = "rust/backend/pages/widgets";

/// The folder and the path in it of the release's page for a widget that names it `name`, or which there are.
fn ready_page(name: &str) -> std::result::Result<(PathBuf, String), String> {
    let folder = sot_platform::host::paths::resource_dir(WIDGETS_PAGE_DIR);
    let file = format!("ready/{name}.html");
    if folder.join(&file).is_file() {
        return Ok((folder, file));
    }
    let mut names: Vec<String> = std::fs::read_dir(folder.join("ready")).into_iter().flatten().flatten()
        .filter_map(|entry| Some(entry.file_name().to_str()?.strip_suffix(".html")?.to_string())).collect();
    names.sort_unstable();
    Err(format!("no ready-made page has this name; there are {} (a page of the project's own ends in .html)", names.join(", ")))
}

/// Rows' widgets, for the release's Widgets page. Both may block.
pub(crate) struct WidgetOps {
    /// Every session with widgets, for the page of this owner, and the one its window shows, each with the node it stands under; and the
    /// name of this daemon's computer, whose rows alone `one` answers.
    pub list: Arc<dyn Fn(u64, Option<&str>) -> (Vec<sot_protocol::SessionWidgets>, String) + Send + Sync>,
    /// The widget of this name of this daemon's row of this id, with its picture or, at `true`, with its page.
    pub one: Arc<dyn Fn(&str, &str, bool) -> std::result::Result<WidgetFile, NoWidget> + Send + Sync>,
}

/// A handle resolved to a row of the serving daemon, with its freshly read question's page.
pub(crate) struct RowRef {
    pub workspace_id: String,
    pub project_root: PathBuf,
    pub page: String,
}

/// The codes a shared operation may refuse with, each with the status a page is promised for it. `Fault` is the hub's
/// own failure (a store that cannot be written or does not answer): nothing is known of the change, so the page reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SharedCode {
    BadChange,
    NotJoined,
    OutboxFull,
    BadRequest,
    Fault,
}

impl SharedCode {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::BadChange => "bad_change",
            Self::NotJoined => "not_joined",
            Self::OutboxFull => "outbox_full",
            Self::BadRequest => "bad_request",
            Self::Fault => "handler_error",
        }
    }

    fn status(self) -> &'static str {
        match self {
            Self::BadChange | Self::BadRequest => "400 Bad Request",
            Self::NotJoined | Self::OutboxFull => "409 Conflict",
            Self::Fault => "500 Internal Server Error",
        }
    }
}

/// A refusal from one of the shared operations: a code and words a person can read.
pub(crate) struct SharedRefusal {
    pub code: SharedCode,
    pub words: String,
}

pub(crate) type SharedAnswer = std::result::Result<Value, SharedRefusal>;

/// The shared workspace's four operations, each given the request's decoded fields and returning the answer's JSON
/// (`ok` included) or a refusal. Pages knows nothing of what is behind them. Each may block, so it is called on a blocking
/// thread that holds the verb's slot until the operation returns: each must bound its own waits. A daemon without these
/// does not serve the shared workspace at all (every verb answers `not_joined`); the daemon always has them and answers
/// `not_joined` from the operations while nothing is joined, with words naming how to join.
pub(crate) struct SharedOps {
    /// `shared.read`, with the revision the page last read.
    pub read: Arc<dyn Fn(Option<u64>) -> SharedAnswer + Send + Sync>,
    /// `shared.change`, with the request's `sets` list, each element not yet checked.
    pub change: Arc<dyn Fn(Vec<Value>) -> SharedAnswer + Send + Sync>,
    /// `shared.dismiss`, with a non-empty `change_id`.
    pub dismiss: Arc<dyn Fn(String) -> SharedAnswer + Send + Sync>,
    /// `shared.projects`, with the revision the page last read: the answer the window's op of the same name gives.
    pub projects: Arc<dyn Fn(Option<u64>) -> SharedAnswer + Send + Sync>,
}

/// The four capabilities the server gives the page listeners at boot.
pub(crate) struct PageVerbs {
    /// Read this daemon's sessions. Blocks: called on a blocking thread.
    pub states: Arc<dyn Fn() -> Result<Vec<PageRow>> + Send + Sync>,
    /// Resolve a local row, or refuse with words naming a foreign daemon when known. Blocks.
    pub row_of: Arc<dyn Fn(&str) -> std::result::Result<RowRef, String> + Send + Sync>,
    /// The page owner's newest named, live frontend connection.
    pub window: Arc<dyn Fn(u64) -> Option<ActiveFrontend> + Send + Sync>,
    pub fe: broadcast::Sender<FeCommandEvt>,
    /// Rows' direct delivery of a page reply (workspace, handle, marked line, request id, what it answers): its receipt.
    direct: Arc<dyn Fn(String, String, String, String, Asked) -> DirectReply + Send + Sync>,
    /// Rows' receipts of direct replies, newest last.
    receipts: Arc<dyn Fn() -> Value + Send + Sync>,
    /// The shared workspace's operations; none in a daemon that does not serve the shared workspace.
    shared: Option<SharedOps>,
    /// Rows' widgets; none in a page set of a test.
    widgets: Option<WidgetOps>,
    bodies: Arc<Semaphore>,
    states_in_flight: Arc<Semaphore>,
    /// A widget's file is read from a session's folder, which may be on a drive that does not answer: such reads hold up one another alone.
    widgets_in_flight: Arc<Semaphore>,
    actions_in_flight: Arc<Semaphore>,
}

/// What a page's reply answers.
pub(crate) enum Asked {
    /// No question: a person sent it from a widget, and what its session asked is another matter.
    Nothing,
    /// The question that stands as the reply comes: its page names none.
    Standing,
    /// The question that its page shows, by the start of its text (rows' `question::named`), and no other.
    Named(String),
}

pub(crate) type DirectReply = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value>> + Send>>;

impl PageVerbs {
    pub(crate) fn new(
        states: Arc<dyn Fn() -> Result<Vec<PageRow>> + Send + Sync>,
        row_of: Arc<dyn Fn(&str) -> std::result::Result<RowRef, String> + Send + Sync>,
        window: Arc<dyn Fn(u64) -> Option<ActiveFrontend> + Send + Sync>,
        fe: broadcast::Sender<FeCommandEvt>,
    ) -> Self {
        Self {
            states, row_of, window, fe,
            direct: Arc::new(|_: String, _: String, _: String, _: String, _: Asked| -> DirectReply {
                Box::pin(async { anyhow::bail!("no direct reply delivery") })
            }),
            receipts: Arc::new(|| json!([])),
            shared: None,
            widgets: None,
            widgets_in_flight: Arc::new(Semaphore::new(MAX_IN_FLIGHT)),
            bodies: Arc::new(Semaphore::new(MAX_IN_FLIGHT)),
            states_in_flight: Arc::new(Semaphore::new(MAX_IN_FLIGHT)),
            actions_in_flight: Arc::new(Semaphore::new(MAX_IN_FLIGHT)),
        }
    }

    /// Rows' direct delivery and its receipts, for pages whose grant carries a reply scope.
    pub(crate) fn with_direct(
        mut self,
        direct: Arc<dyn Fn(String, String, String, String, Asked) -> DirectReply + Send + Sync>,
        receipts: Arc<dyn Fn() -> Value + Send + Sync>,
    ) -> Self {
        self.direct = direct;
        self.receipts = receipts;
        self
    }

    /// The shared workspace's operations, for pages whose grant carries the shared right.
    pub(crate) fn with_shared(mut self, shared: SharedOps) -> Self {
        self.shared = Some(shared);
        self
    }

    /// Rows' widgets, for the release's Widgets page.
    pub(crate) fn with_widgets(mut self, widgets: WidgetOps) -> Self {
        self.widgets = Some(widgets);
        self
    }

    #[cfg(test)]
    pub(super) fn empty() -> Arc<Self> {
        Arc::new(Self::new(Arc::new(|| Ok(Vec::new())), Arc::new(|_| Err("no row".into())),
            Arc::new(|_| None), broadcast::channel(16).0))
    }

    /// Both the site's capability and its Origin are checked before a body can dispatch a verb.
    pub(super) async fn serve(
        &self,
        stream: &mut TcpStream,
        buf: &mut Vec<u8>,
        request: &Request,
        capability: &Capability,
        reply_scope: &sot_protocol::ReplyScope,
        shared: bool,
        set_cookie: Option<&str>,
    ) -> Result<bool> {
        let own_origin = request.host.as_ref().map(|host| format!("http://{host}"));
        if own_origin.is_none() || request.origin != own_origin {
            return refuse(stream, "403 Forbidden", "forbidden", "the request must come from this site's origin", false).await;
        }
        let Ok(reader) = self.bodies.clone().try_acquire_owned() else {
            return refuse(stream, "503 Service Unavailable", "server_busy", "all four page body readers are busy; try again", false).await;
        };
        // The verb is not known until the body is read, so the cap follows the right and the operations alone.
        let cap = if shared && self.shared.is_some() { SHARED_BODY } else { MAX_BODY };
        let bytes = match read_body(stream, buf, request, cap).await? {
            Ok(bytes) => bytes,
            Err(error) => return refuse(stream, error.status, error.code, error.words, false).await,
        };
        drop(reader);
        let body = serde_json::from_slice::<Value>(&bytes).ok().filter(Value::is_object);
        let Some(mut body) = body else {
            return bad_request(stream, request.keep).await;
        };
        // A blocked action must not spend polling capacity.
        let verb = body.get("verb").and_then(Value::as_str).unwrap_or("").to_string();
        let verb = verb.as_str();
        let budget = match verb {
            "states" | "widgets" | "shared.read" | "shared.projects" => &self.states_in_flight,
            "widget" => &self.widgets_in_flight,
            _ => &self.actions_in_flight,
        };
        let Ok(permit) = budget.clone().try_acquire_owned() else {
            return refuse(stream, "503 Service Unavailable", "server_busy", "all four handlers for this verb class are busy; try again", request.keep).await;
        };
        let permit = Arc::new(permit);
        // Only a direct reply types under the wake's gate (a still-screen hold and bounded input steps): it gets longer, and
        // a page that sees its deadline reads the outcome from `states`' receipts by its request id.
        let bound = if verb == "reply" { DIRECT_BOUND } else { HANDLER_BOUND };
        let (status, answer) = match tokio::time::timeout(bound, self.dispatch(capability, reply_scope, shared, verb, &mut body, permit.clone())).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(cause)) => {
                tracing::warn!(error = %cause, "page verb failed");
                ("500 Internal Server Error", error("handler_error", "the page request could not be completed; check the daemon log"))
            }
            Err(_) => ("503 Service Unavailable", error("handler_timeout", &match verb {
                // The operation goes on past the deadline, so a change may yet be made: its page reads to see.
                "shared.change" | "shared.dismiss" => format!(
                    "the shared workspace did not answer within {} s; the change may still be made: do not send it again, read and look for it in waiting or refused",
                    bound.as_secs()),
                "shared.read" | "shared.projects" => format!("the shared workspace did not answer within {} s; read again", bound.as_secs()),
                _ => format!("the page handler exceeded its {} s deadline; a direct reply's outcome is in states' replies", bound.as_secs()),
            }))
        };
        if verb == "reply" {
            // Every page reply leaves one line whatever became of it (a direct receipt, or refused here), so an answer that
            // never landed can be found (2026-10-27: card answers lost with no trace). The answer's own words may quote what
            // stands in the session's box, so they are not in it.
            let text = |value: &Value| value.as_str().unwrap_or("").to_string();
            let (handle, receipt) = (text(&body["handle"]), &answer["receipt"]);
            let became = if receipt.is_null() { text(&answer["code"]) } else { text(&receipt["outcome"]) };
            // The page's own id, also where nothing was delivered or not in time, else the one that delivery gave.
            let request = request_id(&body).map_or_else(|| text(&receipt["request_id"]), String::from);
            tracing::info!(target: "page_reply", handle, scope = ?reply_scope, status, request, became, "page reply answered");
        }
        write_json(stream, status, &answer, set_cookie, request.keep).await
    }

    async fn dispatch(&self, capability: &Capability, reply_scope: &sot_protocol::ReplyScope, shared: bool, verb: &str, body: &mut Value, permit: Arc<OwnedSemaphorePermit>) -> Result<(&'static str, Value)> {
        if !capability.live() { return Ok(grant_gone()); }
        if verb == "states" {
            let states = self.states.clone();
            let rows = tokio::task::spawn_blocking(move || { let _permit = permit; states() }).await??;
            if !capability.live() { return Ok(grant_gone()); }
            return Ok(("200 OK", json!({"ok": true, "rows": rows, "reply_scope": reply_scope, "shared": shared, "replies": (self.receipts)()})));
        }
        if matches!(verb, "shared.read" | "shared.projects" | "shared.change" | "shared.dismiss") {
            return self.shared_verb(capability, shared, verb, body, permit).await;
        }
        if verb == "select" {
            return self.select(capability, shared, body);
        }
        if matches!(verb, "widgets" | "widget") || verb == "goto" && body.get("row").is_some() {
            return self.widget_verb(capability, reply_scope, verb, body, permit).await;
        }
        // No HTTP verb confirms or types a reply.
        if !matches!(verb, "goto" | "open" | "reply") {
            return Ok(bad_request_value());
        }
        let Some(handle) = body.get("handle").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            return Ok(bad_request_value());
        };
        let row_of = self.row_of.clone();
        let lookup_handle = handle.to_string();
        let work = permit.clone();
        let row = match tokio::task::spawn_blocking(move || { let _permit = work; row_of(&lookup_handle) }).await? {
            Ok(row) => row,
            Err(words) => return Ok(("409 Conflict", error("not_a_row", &words))),
        };
        let mut page = None;
        let (cmd, mut args) = if verb == "goto" {
            ("goto_workspace", json!({"workspace": row.workspace_id}))
        } else if verb == "reply" {
            let Some(text) = body.get("text").and_then(Value::as_str) else {
                return Ok(bad_request_value());
            };
            let line = match sot_protocol::page_reply::line(text) {
                Ok(line) => line,
                Err(reason) => return Ok(("400 Bad Request", error("bad_text", &reason.to_string()))),
            };
            // Only a grant with a reply scope answers, and it types directly; a row scope answers only its own row. An
            // entry with none is refused with a reason its page can show: no reply waits on the window's bar, where
            // answers were lost unseen (the maintainer, 2026-10-27).
            if *reply_scope == sot_protocol::ReplyScope::None {
                return Ok(("403 Forbidden", error("no_reply_scope",
                    "this page was opened without a reply scope; open it with sot-fe docs --direct (its own row) or --direct-all to answer from it")));
            }
            if let sot_protocol::ReplyScope::Row { workspace_id } = reply_scope {
                if *workspace_id != row.workspace_id {
                    return Ok(("403 Forbidden", error("out_of_scope", "this page answers only its own row's question")));
                }
            }
            let request_id = request_id(body).unwrap_or_default().to_string();
            let asked = match body.get("question") {
                _ if capability.is_widgets_page() => Asked::Nothing,
                None | Some(Value::Null) => Asked::Standing,
                Some(Value::String(question)) => Asked::Named(question.clone()),
                Some(_) => return Ok(bad_request_value()),
            };
            if !capability.live() { return Ok(grant_gone()); }
            let receipt = (self.direct)(row.workspace_id, handle.to_string(), line, request_id, asked).await?;
            return Ok(("200 OK", json!({"ok": true, "receipt": receipt})));
        } else {
            if row.page.is_empty() {
                return Ok(("409 Conflict", error("no_page", "the row's question names no page")));
            }
            let workspace = row.workspace_id;
            let embed = body.get("embed").and_then(Value::as_bool) == Some(true);
            // the address the calling page shows, by its word
            let shown = match (capability, body.get("shown").and_then(Value::as_str)) {
                (super::Capability::Prefix { nonce, .. }, Some(shown)) if embed => Some((nonce.clone(), shown.to_string())),
                _ => None,
            };
            let work = permit.clone();
            let prepared = tokio::task::spawn_blocking(move || {
                let _permit = work;
                let (site, relative) = page_inside(&row.project_root, &row.page)?;
                let same = shown.is_some_and(|(caller, shown)| super::shown_as_served(&caller, &site, &relative, &shown));
                Some((site, relative, same))
            }).await?;
            let Some((site, relative, same)) = prepared else {
                return Ok(("403 Forbidden", error("page_outside", "the question's page must resolve under the row's project folder")));
            };
            // `embed: true` answers the page's URL for the calling page's own frame instead of opening it in the
            // window: an ordinary grant (the frame cannot answer), one per calling page, by a path its origin resolves. Where the
            // page it shows is that one and nothing served for it changed, it is told so, and its address goes on answering.
            if same {
                return Ok(("200 OK", json!({"ok": true, "same": true})));
            }
            if embed {
                let super::Capability::Prefix { owner, nonce } = capability else {
                    return Ok(("409 Conflict", error("embed_unsupported",
                        "only a page served under a /<nonce>/ prefix can embed: this page has its own origin")));
                };
                let Some(url) = super::embed_grant_path(*owner, nonce, site, &relative) else {
                    if !capability.live() { return Ok(grant_gone()); }
                    anyhow::bail!("could not mint a secure page grant");
                };
                return Ok(("200 OK", json!({"ok": true, "url": url})));
            }
            page = Some((site, relative));
            ("docs", json!({"workspace": workspace}))
        };
        if !capability.live() { return Ok(grant_gone()); }
        let Some(window) = (self.window)(capability.owner()) else {
            return Ok(window_gone());
        };
        if let Some((site, relative)) = page {
            // The page grant holds a reply scope, so its page is on the rights listener: asked before the grant is minted.
            if super::bound_prefix_port(true).is_none() {
                return Ok(("503 Service Unavailable", error("rights_server_down", super::RIGHTS_SERVER_DOWN)));
            }
            let workspace = args["workspace"].as_str().expect("resolved row").to_string();
            let Some(path) = super::page_grant_path(capability.owner(), site, &relative, workspace) else {
                anyhow::bail!("could not mint a secure page grant");
            };
            args["path"] = path.into();
        }
        let evt = FeCommandEvt {
            v: 1, cmd: cmd.into(), args,
            target: Some(window.handle), target_serial: Some(window.serial),
        };
        if self.fe.send(evt).is_err() {
            return Ok(window_gone());
        }
        Ok(("202 Accepted", json!({"ok": true})))
    }
}

impl PageVerbs {
    /// A shared verb: the right first, then the operations' presence, then the request's fields; the operation runs on a
    /// blocking thread that holds the verb's slot until it ends. As `reply` does, a change or a dismissal checks the grant
    /// before the operation (in `dispatch`) and answers what it made after; a read is not answered to a grant that ended.
    async fn shared_verb(&self, capability: &Capability, shared: bool, verb: &str, body: &mut Value, permit: Arc<OwnedSemaphorePermit>) -> Result<(&'static str, Value)> {
        if !shared {
            return Ok(("403 Forbidden", error("no_shared_scope", NO_SHARED_SCOPE)));
        }
        let Some(ops) = &self.shared else {
            return Ok(("409 Conflict", error("not_joined", "this daemon does not serve the shared workspace")));
        };
        let bad = |code: SharedCode, words: &str| Ok((code.status(), error(code.code(), words)));
        let work: Box<dyn FnOnce() -> SharedAnswer + Send> = match verb {
            "shared.read" | "shared.projects" => {
                let after = match body.get("after").filter(|v| !v.is_null()) {
                    None => None,
                    Some(v) => match v.as_u64() {
                        Some(revision) => Some(revision),
                        None => return bad(SharedCode::BadRequest, "after must be a revision number the last read gave"),
                    },
                };
                let read = if verb == "shared.read" { ops.read.clone() } else { ops.projects.clone() };
                Box::new(move || read(after))
            }
            "shared.change" => {
                let Some(Value::Array(sets)) = body.get_mut("sets").map(Value::take) else {
                    return bad(SharedCode::BadChange, "sets must be a list");
                };
                let change = ops.change.clone();
                Box::new(move || change(sets))
            }
            _ => {
                let Some(id) = body.get("change_id").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                    return bad(SharedCode::BadRequest, "change_id is required");
                };
                let (dismiss, id) = (ops.dismiss.clone(), id.to_string());
                Box::new(move || dismiss(id))
            }
        };
        let answered = tokio::task::spawn_blocking(move || { let _permit = permit; work() }).await?;
        if matches!(verb, "shared.read" | "shared.projects") && !capability.live() { return Ok(grant_gone()); }
        Ok(match answered {
            Ok(answer) => ("200 OK", answer),
            Err(SharedRefusal { code, words }) => (code.status(), error(code.code(), &words)),
        })
    }
}

impl PageVerbs {
    /// What the release's Widgets page asks, of an entry that answers every session (the scope `all`) and no other, since an answer
    /// opens a folder's files to its caller. `widgets {shown}` lists the sessions that have any, and the one of the id `shown`, `host` being this daemon's computer and `now` its Unix second, by which the page reckons every age. `widget {row,
    /// name, page}` answers one of its rows whole, `url` being the path on the caller's own origin of the picture it names, or where `page` is
    /// true of its page, or `refused` why that cannot be shown; a widget that is there and does not read now is a 503, and what the page shows of it stands. `goto {host, row, name}`, a listed session and a widget's name, has the window go to that widget as its
    /// own key does (`goto_widget`): a session of another computer too, which the window reaches itself.
    async fn widget_verb(&self, capability: &Capability, reply_scope: &sot_protocol::ReplyScope, verb: &str, body: &Value, permit: Arc<OwnedSemaphorePermit>) -> Result<(&'static str, Value)> {
        let (Some(ops), sot_protocol::ReplyScope::All) = (&self.widgets, reply_scope) else {
            return Ok(("403 Forbidden", error("no_widgets_scope", "the widgets of every session are shown by Ship of Tools' own Widgets page")));
        };
        let text = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
        let (row, name, page) = (text("row"), text("name"), body.get("page").and_then(Value::as_bool).unwrap_or(false));
        if verb == "widget" {
            let Capability::Prefix { owner, nonce } = capability else { return Ok(bad_request_value()) };
            let (one, owner, nonce) = (ops.one.clone(), *owner, nonce.clone());
            // the slot is this call's and not the read's: a folder that never answers holds a thread, and the slot no longer than the
            // verb's bound, so that the other folders have it
            let _permit = permit;
            let answer = tokio::task::spawn_blocking(move || {
                let WidgetFile { widget, data, root, file } = one(&row, &name, page)?;
                let mut answer = json!({"ok": true, "widget": widget, "data": data});
                let shown = match (&widget.page, file) {
                    (Some(ready), None) if page => Some(ready_page(ready)),
                    (_, file) => file.map(|file| Ok((root, file))),
                };
                match shown.map(|shown| shown.and_then(|(root, file)| super::widget_room_path(owner, &nonce, &root, &file))) {
                    Some(Ok(url)) => answer["url"] = url.into(),
                    Some(Err(words)) => answer["refused"] = words.into(),
                    None => {}
                }
                Ok(answer)
            }).await?;
            return Ok(match answer {
                Ok(answer) => ("200 OK", answer),
                Err(NoWidget::NotShown) => ("409 Conflict", error("no_widget", "the session shows no widget of this name")),
                Err(NoWidget::InAWrite) => ("503 Service Unavailable", error("in_a_write", "the widget's file is being written; ask again")),
                Err(NoWidget::FolderOut) => ("503 Service Unavailable", error("folder_out", "the session's folder does not answer")),
            });
        }
        let (list, owner, shown) = (ops.list.clone(), capability.owner(), body.get("shown").and_then(Value::as_str).map(String::from));
        let (sessions, computer) = tokio::task::spawn_blocking(move || { let _permit = permit; list(owner, shown.as_deref()) }).await?;
        if !capability.live() { return Ok(grant_gone()); }
        if verb == "widgets" {
            let now = std::time::UNIX_EPOCH.elapsed().map_or(0.0, |now| now.as_secs_f64());
            return Ok(("200 OK", json!({"ok": true, "host": computer, "now": now, "sessions": sessions})));
        }
        let host = text("host");
        if !sessions.iter().any(|s| (&s.host, &s.row) == (&host, &row) && s.widgets.iter().any(|widget| widget.name == name)) {
            return Ok(("409 Conflict", error("no_widget", "no session shows this widget any more")));
        }
        Ok(self.tell_window(capability, "goto_widget", json!({"host": host, "workspace": row, "name": name})))
    }

    /// Gives the window that opened the page a command: 202, or 503 `window_gone` where none is live.
    fn tell_window(&self, capability: &Capability, cmd: &str, args: Value) -> (&'static str, Value) {
        let Some(window) = (self.window)(capability.owner()) else {
            return window_gone();
        };
        let evt = FeCommandEvt { v: 1, cmd: cmd.into(), args, target: Some(window.handle), target_serial: Some(window.serial) };
        if self.fe.send(evt).is_err() {
            return window_gone();
        }
        ("202 Accepted", json!({"ok": true}))
    }
}

impl PageVerbs {
    /// `select`, `{node?, open?}`: the shared right first, as the shared verbs check it, then the fields, then the window
    /// command `projects_select {node, open}` by `goto`'s route (the grant owner's newest live named connection). An absent
    /// or null `node` is sent as `""` and an absent or null `open` as `false`.
    fn select(&self, capability: &Capability, shared: bool, body: &Value) -> Result<(&'static str, Value)> {
        if !shared {
            return Ok(("403 Forbidden", error("no_shared_scope", NO_SHARED_SCOPE)));
        }
        let field = |name: &str| body.get(name).filter(|v| !v.is_null());
        let node = match field("node") {
            None => "",
            Some(v) => match v.as_str() {
                Some(node) => node,
                None => return Ok(("400 Bad Request", error("bad_request", "node must be the text of a node's id"))),
            },
        };
        let open = match field("open") {
            None => false,
            Some(v) => match v.as_bool() {
                Some(open) => open,
                None => return Ok(("400 Bad Request", error("bad_request", "open must be true or false"))),
            },
        };
        if !capability.live() { return Ok(grant_gone()); }
        Ok(self.tell_window(capability, "projects_select", json!({"node": node, "open": open})))
    }
}

/// The id that a page gave its reply, where it is one: 1 to 64 letters, digits, `-` and `_`.
fn request_id(body: &Value) -> Option<&str> {
    body.get("request_id").and_then(Value::as_str)
        .filter(|id| !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

fn page_inside(root: &Path, page: &str) -> Option<(Site, String)> {
    let page = Path::new(page);
    if !page.is_absolute() { return None; }
    let site = Site::decision(root)?;
    if crate::pages::home_folder().is_some_and(|home| home.starts_with(&site.content_root)) { return None; }
    let page = page.canonicalize().ok()?;
    let relative = page.strip_prefix(&site.content_root).ok()?.to_str()?.replace(std::path::MAIN_SEPARATOR, "/");
    // No git link authority is attached to a decision page. The same checks run again when its bytes are served.
    super::links::resolve_and_open(&site, &relative).ok()?;
    Some((site, relative))
}

fn grant_gone() -> (&'static str, Value) {
    ("403 Forbidden", error("forbidden", "the page's grant has ended; reopen the page"))
}

fn error(code: &str, words: &str) -> Value { json!({"error": words, "code": code}) }

fn window_gone() -> (&'static str, Value) {
    ("503 Service Unavailable", error("window_gone", "the window that opened this page is away"))
}

fn bad_request_value() -> (&'static str, Value) {
    ("400 Bad Request", error("bad_request", "expected states, goto, open, reply, select, widgets, widget or a shared verb with the required fields"))
}

async fn bad_request(stream: &mut TcpStream, keep: bool) -> Result<bool> {
    let (status, body) = bad_request_value();
    write_json(stream, status, &body, None, keep).await
}

pub(super) async fn refuse(stream: &mut TcpStream, status: &str, code: &str, words: &str, keep: bool) -> Result<bool> {
    write_json(stream, status, &error(code, words), None, keep).await
}
