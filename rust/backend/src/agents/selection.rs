//! `selection.set`: the row's selection file holds exactly the rendering of the last selection (text, a PDF page's words or
//! a drawing) the daemon accepted for that row, or nothing. An accepted selection publishes `<row state folder>/selection.json`; a clear, every refusal and
//! a failed publish remove it. The check and the rendering are `selection_check.rs`'s. A process-wide map, behind one lock,
//! keeps per row the connection that set the file; that connection's end (`forget`) and the start-up walk
//! (`clear_unowned`) remove the files nobody live set, and no share publishes after its connection's end (`Setter`).

use std::io::Read;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use anyhow::{Context, Result};
use sot_protocol::ops::{op, selection_code, Drawing, InkBase, SelectedText, SelectedWords, SelectionSetReq, SelectionSetRes, SelectionState};
use sot_protocol::reply::HandlerOutput;
use sot_protocol::{selection_digest, Frame};

use super::selection_check::{check_selection, check_words, render_drawing, render_page_text, render_selection};
use crate::files::preview::ink::{compose, page_png};
use crate::files::preview::{page_words, PREVIEW_BYTE_CAP};
use crate::files::tree::FilesMode;
use crate::files::ID_PREFIX;
use crate::rows::spawn::state_root::state_dir_for;
use crate::rows::{Workspace, Workspaces};

/// The file's name in the row's state folder.
pub(crate) const FILE_NAME: &str = "selection.json";

/// The marker's name in the row's state folder: present when the row's current agent was started with the hook.
pub(crate) const MARKER_NAME: &str = "selection-hook";

/// Whether the row's current leg was launched with the row's hooks: the marker is in its state folder. Agents' meaning;
/// the selection's publisher and messaging's mark both read it here.
pub(crate) fn leg_hooked(state_dir: &Path) -> bool {
    state_dir.join(MARKER_NAME).exists()
}

/// Records, in the row's state folder, whether the leg just started hears a selection: the marker exists when the row's
/// agent is Claude, the leg carries `SOT_SELECTION_FILE` in `env`, and its `argv` carries the selection hook; it is
/// removed otherwise. Unix Codex clears its marker in the producer and ccx writes it at native exec.
/// Windows Codex ignores the marker.
pub(crate) fn write_marker(state_dir: &Path, agent_kind: &str, env: &[(String, String)], argv: &[String]) -> std::io::Result<()> {
    if agent_kind == "codex" {
        return Ok(());
    }
    let marker = state_dir.join(MARKER_NAME);
    let hears = agent_kind == "claude"
        && env.iter().any(|(k, _)| k == "SOT_SELECTION_FILE")
        && super::layer::carries_selection_hook(argv);
    if !hears {
        return sot_platform::host::remove_durable(&marker);
    }
    // the supervisor makes the folder too; this is only for a write that wins the race to it
    std::fs::create_dir_all(state_dir)?;
    sot_platform::host::write_durable(&marker, b"")
}

/// The agent kinds that take a selection; every other kind answers `no_agent`.
const TAKES_SELECTION: &[&str] = &["claude", "codex"];

/// Windows Codex has no launch marker. As for mail, require a binding written in the current run.
fn selection_hooked(ws: &Workspace, folder: &Path) -> bool {
    if cfg!(windows) && ws.agent() == "codex" {
        crate::comm::wake::codex_binding(folder, ws.observed_ready_run()).is_ok()
    } else {
        leg_hooked(folder)
    }
}

/// The rows whose file a live connection set: row id to the setting connection's roster serial and the file's path.
/// Every publish and removal of a selection file holds the lock, and no holder awaits.
static SETTERS: LazyLock<Mutex<HashMap<String, (u64, PathBuf)>>> = LazyLock::new(Mutex::default);

/// The map under its lock. A holder that panicked left the map whole (each change is one insert or remove), so a
/// poisoned lock is taken as it is rather than stopping the daemon.
fn setters() -> MutexGuard<'static, HashMap<String, (u64, PathBuf)>> {
    SETTERS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Removes `file`; a failure has nobody to answer, so it is logged and the next start-up walk removes it.
fn remove_logged(row: &str, file: &Path) {
    if let Err(e) = sot_platform::host::remove_durable(file) {
        tracing::warn!(row, error = %e, "a selection file was not removed; the next start-up walk removes it");
    }
}

/// A connection as the setter of rows' files: its roster serial and whether it is live, which every publish reads under
/// the setter lock, so a share that finishes after its connection's end changes no file and records nothing.
#[derive(Clone)]
pub(crate) struct Setter {
    serial: u64,
    live: Arc<AtomicBool>,
}

impl Setter {
    pub(crate) fn new(serial: u64) -> Self { Self { serial, live: Arc::new(AtomicBool::new(true)) } }

    /// The connection's end. The flag is cleared before `forget` takes the setter lock, so a publish that read it live
    /// recorded an entry `forget` removes.
    pub(crate) fn end(&self) {
        self.live.store(false, Ordering::Relaxed);
        forget(self.serial);
    }

    fn live(&self) -> bool { self.live.load(Ordering::Relaxed) }
}

/// A connection's end, after its flag: removes every file that `serial` set, and none another connection set.
fn forget(serial: u64) {
    setters().retain(|row, (setter, file)| {
        if *setter == serial {
            remove_logged(row, file);
        }
        *setter != serial
    });
}

/// The start-up walk's call for one row: removes its file only when it exists and no live connection of this process
/// set it (a row with no file costs one `stat`); answers whether it removed one.
pub(crate) fn clear_unowned(state_root: &Path, row: &str) -> bool {
    let map = setters();
    let file = state_dir_for(state_root, row).join(FILE_NAME);
    let removable = !map.contains_key(row) && file.try_exists().unwrap_or(true);
    if removable {
        remove_logged(row, &file);
    }
    removable
}

/// `selection.set`: one reply. `window` is whether the connection is a window's, the server's one definition
/// (`clients::window_name`); `setter` is the connection (`ClientGuard::selection`). An accepted selection answers `shared` when the row shows evidence of the hook and `held` otherwise; a clear answers `shared`.
pub(crate) async fn handle_selection_set(
    req_id: u64, payload: serde_json::Value, state_root: Option<&Path>, workspaces: &Workspaces, window: bool, setter: &Setter,
) -> Result<HandlerOutput> {
    let req: SelectionSetReq = serde_json::from_value(payload).context("selection.set payload")?;
    let result = match (&req.drawing, &req.words) {
        (Some(drawing), _) => set_drawing(state_root, workspaces, window, setter, &req.workspace_id, drawing).await,
        (_, Some(words)) => set_words(state_root, workspaces, window, setter, &req.workspace_id, words).await,
        _ => set_selection(state_root, workspaces, window, setter, &req),
    };
    let frame = match result {
        Ok(state) => Frame::res(req_id, op::SELECTION_SET, serde_json::to_value(SelectionSetRes { state })?),
        Err(code) => {
            let payload = serde_json::json!({ "error": format!("selection not shared: {code}"), "code": code });
            Frame::res(req_id, op::SELECTION_SET, payload)
        }
    };
    Ok(vec![(frame, None)])
}

/// The checks every request passes first, in order: a window's connection, the state root, the row. Answers the row
/// and its state folder.
fn row_of(
    state_root: Option<&Path>, workspaces: &Workspaces, window: bool, workspace: &str,
) -> Result<(Arc<Workspace>, PathBuf), &'static str> {
    if !window {
        return Err(selection_code::NOT_A_WINDOW);
    }
    let state_root = state_root.ok_or(selection_code::PUBLISH_FAILED)?;
    let ws = workspaces.resolve(Some(workspace)).ok_or(selection_code::UNKNOWN_WORKSPACE)?;
    let folder = state_dir_for(state_root, &ws.workspace_id);
    Ok((ws, folder))
}

/// Applies a text selection or a clear (`req` holds no drawing) to its row's file under `state_root`; the refusal is a
/// `selection_code`. The row is resolved and the project file read and rendered before the lock; the lock covers the
/// file's publish or removal and the map.
fn set_selection(
    state_root: Option<&Path>, workspaces: &Workspaces, window: bool, setter: &Setter, req: &SelectionSetReq,
) -> Result<SelectionState, &'static str> {
    let (ws, folder) = row_of(state_root, workspaces, window, &req.workspace_id)?;
    let checked = req.selection.as_ref().map(|sel| {
        if takes_selection(&ws.agent()) { render(&ws, sel) } else { Err(selection_code::NO_AGENT) }
    });
    publish(&ws, &folder, setter, checked)
}

/// Applies a PDF page's selected words to its row's file. After the row's checks and its agent's (a kind that takes text
/// takes them), the row's kernel reads the page's words before the setter lock, unless the share's connection has
/// ended, so a wait for one row's kernel holds no other connection's selection.
async fn set_words(
    state_root: Option<&Path>, workspaces: &Workspaces, window: bool, setter: &Setter, workspace: &str, words: &SelectedWords,
) -> Result<SelectionState, &'static str> {
    let (ws, folder) = row_of(state_root, workspaces, window, workspace)?;
    let checked = if takes_selection(&ws.agent()) { render_words(&ws, setter, words).await } else { Err(selection_code::NO_AGENT) };
    publish(&ws, &folder, setter, Some(checked))
}

/// Applies a drawing to its row's file. After the row's checks and its agent's, a base that names a page has the row's
/// kernel draw it, so a wait for one row's kernel holds no other connection's drawing; then, on the blocking pool, off
/// the connection's loop, the picture is composed and written beside the row's picture, and renamed over it under the
/// setter lock, after the live check, with the file's publish, so the file names the picture it holds and a share that
/// is refused or whose connection has ended replaces no picture.
async fn set_drawing(
    state_root: Option<&Path>, workspaces: &Workspaces, window: bool, setter: &Setter, workspace: &str, drawing: &Drawing,
) -> Result<SelectionState, &'static str> {
    let (ws, folder) = row_of(state_root, workspaces, window, workspace)?;
    let page = match takes_drawing(&ws.agent()) {
        false => Err(selection_code::NO_AGENT),
        true if !setter.live() => Err(selection_code::PUBLISH_FAILED),
        true => page_of(&ws, drawing).await,
    };
    let (setter, drawing) = (setter.clone(), drawing.clone());
    let drawn = tokio::task::spawn_blocking(move || draw(&ws, &folder, &setter, &drawing, page)).await;
    drawn.unwrap_or(Err(selection_code::PUBLISH_FAILED))
}

/// `set_drawing` on the blocking pool: the hook's output for `drawing` over `page` (its figure's paths, its page and the
/// digest of the drawing as the wire serializes it, all before its picture's write), and the picture renamed over the
/// row's only once the setter lock is held with the setter live, which the file's publish then holds on to.
fn draw(
    ws: &Workspace, folder: &Path, setter: &Setter, drawing: &Drawing, page: Result<Option<Vec<u8>>, &'static str>,
) -> Result<SelectionState, &'static str> {
    let row = &ws.workspace_id;
    let mut held = None;
    let checked = page.and_then(|page| {
        let files = ws.files_mode().map_err(|_| selection_code::BAD_NODE_ID)?;
        let figure = match &drawing.base {
            InkBase::Canvas => None,
            InkBase::Figure { node_id, page } => {
                let path = files.node_id_to_path(node_id).map_err(|_| selection_code::BAD_NODE_ID)?;
                Some((path.to_string_lossy().into_owned(), in_project(&files, &path)?, *page))
            }
        };
        let digest = selection_digest(&serde_json::to_string(drawing).map_err(|_| selection_code::PUBLISH_FAILED)?);
        let picture = compose(&files, row, drawing, page.as_deref(), || {
            sot_platform::hold_point!("agents.selection.publish", row);
            let map = setters();
            if !setter.live() {
                return Err(std::io::Error::other("the share's connection has ended"));
            }
            held = Some(map);
            Ok(())
        });
        let picture = picture.map_err(|(code, message)| {
            tracing::debug!(row = %row, code, %message, "a drawing's picture was not written");
            code
        })?;
        let figure = figure.as_ref().map(|(abs, rel, page)| (abs.as_str(), rel.as_str(), *page));
        Ok(render_drawing(figure, &picture.to_string_lossy(), drawing.strokes.len(), digest))
    });
    let result = match held {
        Some(map) => publish_under(map, ws, folder, setter.serial, Some(checked)),
        None => publish(ws, folder, setter, Some(checked)),
    };
    sot_platform::hold_point!("agents.selection.drawn", row);
    result
}

/// The file after `checked` (`None` for a clear), under the setter lock, for a setter whose connection is live; one
/// whose connection has ended changes nothing.
fn publish(
    ws: &Workspace, folder: &Path, setter: &Setter, checked: Option<Result<String, &'static str>>,
) -> Result<SelectionState, &'static str> {
    let map = setters();
    if !setter.live() {
        // its connection's end withdrew what it set, and nobody reads this answer
        return Err(selection_code::PUBLISH_FAILED);
    }
    publish_under(map, ws, folder, setter.serial, checked)
}

/// The file after `checked`, under `map`, the setter lock, held since the setter `serial` was found live; then records
/// that setter for a request that sets something (`checked` is `Some`) and drops it otherwise.
fn publish_under(
    mut map: MutexGuard<'static, HashMap<String, (u64, PathBuf)>>, ws: &Workspace, folder: &Path, serial: u64,
    checked: Option<Result<String, &'static str>>,
) -> Result<SelectionState, &'static str> {
    let row = &ws.workspace_id;
    let sets = checked.is_some();
    let file = folder.join(FILE_NAME);
    let hooked = matches!(checked, Some(Ok(_))) && selection_hooked(ws, folder);
    let result = apply(&file, checked, hooked);
    match (&result, sets) {
        (Ok(_), true) => map.insert(row.to_string(), (serial, file)),
        // a removal that failed leaves the file and its setter's entry, so that setter's end or a later clear retries it
        (Err(_), _) if file.exists() => None,
        _ => map.remove(row),
    };
    result
}

/// The file after a clear (`checked` is `None`) or the checked rendering, with the map's lock held by the caller.
fn apply(file: &Path, checked: Option<Result<String, &'static str>>, hooked: bool) -> Result<SelectionState, &'static str> {
    let withdraw = || sot_platform::host::remove_durable(file).map_err(|_| selection_code::PUBLISH_FAILED);
    let Some(checked) = checked else {
        withdraw()?;
        return Ok(SelectionState::Shared);
    };
    let rendering = match checked {
        Ok(r) => r,
        Err(code) => {
            withdraw()?;
            return Err(code);
        }
    };
    if sot_platform::host::write_durable(file, rendering.as_bytes()).is_err() {
        let _ = withdraw();
        return Err(selection_code::PUBLISH_FAILED);
    }
    Ok(if hooked { SelectionState::Shared } else { SelectionState::Held })
}

/// Whether an agent of `kind` takes a drawing.
fn takes_drawing(kind: &str) -> bool {
    takes_selection(kind)
}

/// Whether an agent of `kind` takes a selection.
fn takes_selection(kind: &str) -> bool {
    TAKES_SELECTION.contains(&kind)
}

/// The hook's output for `sel`, from the file's own text: resolved as `preview.get` resolves (a link out of the root is
/// followed, never further than the preview reads) and read to at most the preview's cap.
fn render(ws: &Workspace, sel: &SelectedText) -> Result<String, &'static str> {
    let files = ws.files_mode().map_err(|_| selection_code::BAD_NODE_ID)?;
    let path = files.node_id_to_path(&sel.node_id).map_err(|_| selection_code::BAD_NODE_ID)?;
    let bytes = read_prefix(&path).ok_or(selection_code::NOT_FILE_TEXT)?;
    let text = check_selection(&bytes, sel).ok_or(selection_code::NOT_FILE_TEXT)?;
    Ok(render_selection(&text, &path.to_string_lossy(), &in_project(&files, &path)?))
}

/// The hook's output for `sel`, from the page's words as the row's kernel reads them now (files' `page_words`, the request
/// a window's words request is), the file resolved as `render` resolves it.
async fn render_words(ws: &Workspace, setter: &Setter, sel: &SelectedWords) -> Result<String, &'static str> {
    let files = ws.files_mode().map_err(|_| selection_code::BAD_NODE_ID)?;
    let path = files.node_id_to_path(&sel.node_id).map_err(|_| selection_code::BAD_NODE_ID)?;
    sot_platform::hold_point_async!("agents.selection.kernel", &ws.workspace_id);
    if !setter.live() {
        // nobody reads the answer of a share whose connection has ended, so it asks the row's kernel nothing
        return Err(selection_code::PUBLISH_FAILED);
    }
    let page = page_words(ws, &sel.node_id, sel.page).await.map_err(|(code, message)| {
        tracing::debug!(row = %ws.workspace_id, code, %message, "a selection's page words were not read");
        code
    })?;
    let text = check_words(&page, sel).ok_or(selection_code::NOT_FILE_TEXT)?;
    Ok(render_page_text(&text, sel.page, &path.to_string_lossy(), &in_project(&files, &path)?))
}

/// The path of `path` in the project, as the rendering names it: files' node id less its prefix.
fn in_project(files: &FilesMode, path: &Path) -> Result<String, &'static str> {
    let id = files.path_to_node_id(path).ok_or(selection_code::BAD_NODE_ID)?;
    id.strip_prefix(ID_PREFIX).map(str::to_string).ok_or(selection_code::BAD_NODE_ID)
}

/// The page under `drawing` as the row's kernel draws it, for a base that names one; none for any other base.
async fn page_of(ws: &Workspace, drawing: &Drawing) -> Result<Option<Vec<u8>>, &'static str> {
    let InkBase::Figure { node_id, page: Some(page) } = &drawing.base else { return Ok(None) };
    page_png(ws, node_id, *page).await.map(Some).map_err(|(code, message)| {
        tracing::debug!(row = %ws.workspace_id, code, %message, "a drawing's page was not drawn");
        code
    })
}

/// The first `PREVIEW_BYTE_CAP` bytes of a regular file (never a pipe or device, whose open may wait), or `None`.
fn read_prefix(path: &Path) -> Option<Vec<u8>> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(PREVIEW_BYTE_CAP as u64).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
