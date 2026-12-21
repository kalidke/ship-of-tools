//! Editor file ops: `file.read`, `file.write`, `file.delete`, `dir.create`, each taking the row's `FilesMode` from
//! `files_mode_or_reply` and resolving the node with `resolve_file_node`, which refuses a write into a place of a project.

use anyhow::Context;
use anyhow::Result;
use serde_json::json;
use sot_protocol::op;
use sot_protocol::DirCreateReq;
use sot_protocol::DirCreateRes;
use sot_protocol::FileDeleteReq;
use sot_protocol::FileDeleteRes;
use sot_protocol::FileReadReq;
use sot_protocol::FileReadRes;
use sot_protocol::FileWriteReq;
use sot_protocol::FileWriteRes;
use sot_protocol::Frame;
use crate::files::confine::{place_read_only, PLACE_READ_ONLY};
use crate::files::io;
use crate::files::io::WriteResult;
use crate::files::tree::FilesMode;
use std::sync::Arc;
use crate::session::Session;
use crate::rows::row_or_reply;
use crate::rows::Workspaces;
use sot_protocol::reply::HandlerOutput;

/// Read a source file's full text for the in-frontend editor. Unlike
/// `preview.get` (kernel-rendered), this is raw backend byte IO — no kernel
/// dependency — returning the text plus a content `version` for the matching
/// conflict-aware `file.write`.
pub async fn handle_file_read(
    req_id: u64,
    payload_json: serde_json::Value,
    _session: &Session,
    workspaces: &Workspaces,
) -> Result<HandlerOutput> {
    let req: FileReadReq = serde_json::from_value(payload_json).context("file.read payload")?;
    tracing::info!(
        node_id = %req.node_id,
        workspace_id = req.workspace_id.as_deref().unwrap_or("<default>"),
        "file.read"
    );

    let path = match resolve_file_node(
        op::FILE_READ,
        req_id,
        &req.node_id,
        req.workspace_id.as_deref(),
        workspaces,
        Use::Read,
    ) {
        Ok(p) => p,
        Err(out) => return Ok(out),
    };

    match io::read_file(&path) {
        Ok(Some(r)) => {
            let res = FileReadRes {
                node_id: req.node_id,
                exists: true,
                content: r.content,
                version: r.version,
            };
            Ok(vec![(
                Frame::res(req_id, op::FILE_READ, serde_json::to_value(res)?),
                None,
            )])
        }
        Ok(None) => {
            let res = FileReadRes {
                node_id: req.node_id,
                exists: false,
                content: String::new(),
                version: String::new(),
            };
            Ok(vec![(
                Frame::res(req_id, op::FILE_READ, serde_json::to_value(res)?),
                None,
            )])
        }
        Err(e) => Ok(vec![(
            Frame::res(
                req_id,
                op::FILE_READ,
                json!({ "error": format!("{e:#}"), "code": "file_read_failed", "node_id": req.node_id }),
            ),
            None,
        )]),
    }
}

/// Write a source file from the in-frontend editor with optimistic concurrency.
/// When `expected_version` is set and the on-disk content has changed since the
/// matching `file.read`, the write is refused with `code: "conflict"` and the
/// response carries the current on-disk content/version for reconciliation.
pub async fn handle_file_write(
    req_id: u64,
    payload_json: serde_json::Value,
    session: &Session,
    workspaces: &Workspaces,
) -> Result<HandlerOutput> {
    let req: FileWriteReq = serde_json::from_value(payload_json).context("file.write payload")?;
    tracing::info!(
        node_id = %req.node_id,
        len = req.content.len(),
        expected_set = req.expected_version.is_some(),
        workspace_id = req.workspace_id.as_deref().unwrap_or("<default>"),
        "file.write"
    );

    let path = match resolve_file_node(
        op::FILE_WRITE,
        req_id,
        &req.node_id,
        req.workspace_id.as_deref(),
        workspaces,
        Use::Write,
    ) {
        Ok(p) => p,
        Err(out) => return Ok(out),
    };
    // resolve_file_node validated the workspace and built its FilesMode; the write goes through the same one.
    let files_mode = match files_mode_or_reply(op::FILE_WRITE, req_id, req.workspace_id.as_deref(), workspaces) {
        Ok(fm) => fm,
        Err(reply) => return Ok(reply),
    };

    match io::write_file(&files_mode, &req.node_id, &req.content, req.expected_version.as_deref()) {
        Ok(WriteResult::Written { version }) => {
            let res = FileWriteRes {
                node_id: req.node_id.clone(),
                path: path.to_string_lossy().to_string(),
                version,
                written: req.content.len() as u64,
            };
            // A source write mutates the project; bump the revision so a
            // reconnecting client (and the file-watcher consumers) know.
            let rev = session
                .bump("file.written", json!({ "node_id": req.node_id }))
                .await;
            Ok(vec![(
                Frame::res(req_id, op::FILE_WRITE, serde_json::to_value(res)?).with_rev(rev),
                None,
            )])
        }
        Ok(WriteResult::Conflict {
            current_content,
            current_version,
        }) => Ok(vec![(
            Frame::res(
                req_id,
                op::FILE_WRITE,
                json!({
                    "error": "conflict: on-disk content changed since read",
                    "code": "conflict",
                    "node_id": req.node_id,
                    "current_content": current_content,
                    "current_version": current_version,
                }),
            ),
            None,
        )]),
        Err(e) => {
            // A name the write refuses answers as a node id, like the resolver's refusals.
            let refused = e
                .downcast_ref::<std::io::Error>()
                .is_some_and(|io| io.kind() == std::io::ErrorKind::InvalidInput);
            let code = if refused { "bad_node_id" } else { "file_write_failed" };
            Ok(vec![(
                Frame::res(
                    req_id,
                    op::FILE_WRITE,
                    json!({ "error": format!("{e:#}"), "code": code, "node_id": req.node_id }),
                ),
                None,
            )])
        }
    }
}

/// Trash a file from Files-mode nav (FE Ctrl+D). v1 contract: directories are
/// refused (`code: "is_directory"`) and nothing is ever hard-unlinked —
/// `io::trash_file` goes to the system trash (`gio trash`) or falls back
/// to `<workspace_root>/.sot-trash/` (the response's `trash_path` says
/// which). Bumps the session revision like file.write so the watcher and
/// reconnecting clients refresh.
pub async fn handle_file_delete(
    req_id: u64,
    payload_json: serde_json::Value,
    session: &Session,
    workspaces: &Workspaces,
) -> Result<HandlerOutput> {
    let req: FileDeleteReq = serde_json::from_value(payload_json).context("file.delete payload")?;
    tracing::info!(
        node_id = %req.node_id,
        workspace_id = req.workspace_id.as_deref().unwrap_or("<default>"),
        "file.delete"
    );

    let path = match resolve_file_node(
        op::FILE_DELETE,
        req_id,
        &req.node_id,
        req.workspace_id.as_deref(),
        workspaces,
        Use::Delete,
    ) {
        Ok(p) => p,
        Err(out) => return Ok(out),
    };

    // symlink_metadata: a symlink *to* a directory is still trashable as a
    // file (we move the link, never its target); only real directories are
    // refused in v1.
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) => {
            return Ok(vec![(
                Frame::res(
                    req_id,
                    op::FILE_DELETE,
                    json!({ "error": format!("{e:#}"), "code": "not_found", "node_id": req.node_id }),
                ),
                None,
            )]);
        }
    };
    if meta.is_dir() {
        return Ok(vec![(
            Frame::res(
                req_id,
                op::FILE_DELETE,
                json!({ "error": "directories are not deletable in v1", "code": "is_directory", "node_id": req.node_id }),
            ),
            None,
        )]);
    }

    // resolve_file_node already validated the workspace; re-resolve for the
    // project root the fallback trash dir lives under.
    let ws = match row_or_reply(workspaces, req.workspace_id.as_deref(), req_id, op::FILE_DELETE) {
        Ok(ws) => ws,
        Err(reply) => return Ok(reply),
    };

    match io::trash_file(&path, &ws.project_root) {
        Ok(trash_path) => {
            let res = FileDeleteRes {
                node_id: req.node_id.clone(),
                path: path.to_string_lossy().to_string(),
                trashed: true,
                trash_path: trash_path.map(|p| p.to_string_lossy().to_string()),
            };
            let rev = session
                .bump("file.deleted", json!({ "node_id": req.node_id }))
                .await;
            Ok(vec![(
                Frame::res(req_id, op::FILE_DELETE, serde_json::to_value(res)?).with_rev(rev),
                None,
            )])
        }
        Err(e) => Ok(vec![(
            Frame::res(
                req_id,
                op::FILE_DELETE,
                json!({ "error": format!("{e:#}"), "code": "file_delete_failed", "node_id": req.node_id }),
            ),
            None,
        )]),
    }
}

/// Create a directory from Files-mode nav (FE Ctrl+N, a name ending in `/`).
/// Non-recursive (`FilesMode::create_dir`, beneath the root and following no
/// link): a missing parent fails loudly instead of being silently created,
/// and a link or a file at a folder of the path is refused `bad_node_id`. Any entry at
/// the target path is refused with `code: "already_exists"` rather than
/// silently succeeding. Bumps the session revision like file.write/delete so
/// the watcher and reconnecting clients refresh.
pub async fn handle_dir_create(
    req_id: u64,
    payload_json: serde_json::Value,
    session: &Session,
    workspaces: &Workspaces,
) -> Result<HandlerOutput> {
    let req: DirCreateReq = serde_json::from_value(payload_json).context("dir.create payload")?;
    tracing::info!(
        node_id = %req.node_id,
        workspace_id = req.workspace_id.as_deref().unwrap_or("<default>"),
        "dir.create"
    );

    if let Err(out) = resolve_file_node(op::DIR_CREATE, req_id, &req.node_id, req.workspace_id.as_deref(), workspaces, Use::Write) {
        return Ok(out);
    }
    let files_mode = match files_mode_or_reply(op::DIR_CREATE, req_id, req.workspace_id.as_deref(), workspaces) {
        Ok(fm) => fm,
        Err(reply) => return Ok(reply),
    };

    match files_mode.create_dir(&req.node_id) {
        Ok(path) => {
            let res = DirCreateRes {
                node_id: req.node_id.clone(),
                path: path.to_string_lossy().to_string(),
            };
            let rev = session
                .bump("dir.created", json!({ "node_id": req.node_id }))
                .await;
            Ok(vec![(
                Frame::res(req_id, op::DIR_CREATE, serde_json::to_value(res)?).with_rev(rev),
                None,
            )])
        }
        Err(e) => {
            // A name the rule refuses (a link or a file at a folder of the path included) answers as a node id.
            let kind = e.downcast_ref::<std::io::Error>().map(std::io::Error::kind);
            let (error, code) = match kind {
                Some(std::io::ErrorKind::AlreadyExists) => ("already exists".to_string(), "already_exists"),
                Some(std::io::ErrorKind::InvalidInput) => (format!("{e:#}"), "bad_node_id"),
                _ => (format!("{e:#}"), "dir_create_failed"),
            };
            Ok(vec![(
                Frame::res(req_id, op::DIR_CREATE, json!({ "error": error, "code": code, "node_id": req.node_id })),
                None,
            )])
        }
    }
}

/// The row's `FilesMode`, or the reply to send: an unknown row's, or `files_mode_init_failed` when its root does not
/// resolve.
fn files_mode_or_reply(
    op_name: &'static str,
    req_id: u64,
    workspace_id: Option<&str>,
    workspaces: &Workspaces,
) -> std::result::Result<Arc<FilesMode>, HandlerOutput> {
    let ws = row_or_reply(workspaces, workspace_id, req_id, op_name)?;
    ws.files_mode().map_err(|e| {
        vec![(
            Frame::res(
                req_id,
                op_name,
                json!({ "error": format!("files_mode init failed: {e:#}"), "code": "files_mode_init_failed" }),
            ),
            None,
        )]
    })
}

/// What a handler resolves a node for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Read,
    Write,
    Delete,
}

/// Shared workspace → FilesMode → safe path resolution for the file.read /
/// file.write / file.delete / dir.create handlers. On any failure returns the
/// error `HandlerOutput` to send back (tagged with `op`); on success returns
/// the resolved absolute path. Both resolvers reject `..`/absolute ids;
/// a delete takes the confined resolver (`node_id_to_path_confined`, the
/// symlink escape guard) and the others the
/// READ resolver (follows user symlinks, e.g. NAS mounts — see
/// files/tree.rs). A write or a delete in a place of a project is refused
/// first (`confine::place_read_only`).
fn resolve_file_node(
    op_name: &'static str,
    req_id: u64,
    node_id: &str,
    workspace_id: Option<&str>,
    workspaces: &Workspaces,
    asked: Use,
) -> std::result::Result<std::path::PathBuf, HandlerOutput> {
    let files_mode = files_mode_or_reply(op_name, req_id, workspace_id, workspaces)?;
    let place = files_mode.node_id_to_path(node_id).ok().filter(|_| asked != Use::Read).and_then(|path| place_read_only(&path, workspaces));
    if let Some(words) = place {
        let payload = json!({ "error": words, "code": PLACE_READ_ONLY, "node_id": node_id });
        return Err(vec![(Frame::res(req_id, op_name, payload), None)]);
    }
    let resolved = if asked == Use::Delete {
        files_mode.node_id_to_path_confined(node_id)
    } else {
        files_mode.node_id_to_path(node_id)
    };
    match resolved {
        Ok(p) => Ok(p),
        Err(e) => Err(vec![(
            Frame::res(
                req_id,
                op_name,
                json!({ "error": format!("{e:#}"), "code": "bad_node_id" }),
            ),
            None,
        )]),
    }
}

#[cfg(test)]
#[path = "io_ops_tests.rs"]
mod tests;
