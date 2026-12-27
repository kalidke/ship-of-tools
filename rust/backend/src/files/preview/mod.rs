//! preview.get: a node's preview from a kernel plugin or the file's bytes, capped, and downsampled
//! when an oversize raster would hold the connection.

use anyhow::Context;
use anyhow::Result;
use serde_json::json;
use sot_protocol::op;
use sot_protocol::BlobDescriptor;
use sot_protocol::Frame;
use sot_protocol::PreviewGetReq;
use sot_protocol::PreviewGetRes;

use crate::files::tree::mime_for_path;
use sot_protocol::reply::HandlerOutput;
use crate::sidecars::kernel::Kernel;
use crate::session::Session;
use crate::rows::Workspace;
use crate::rows::row_or_reply;
use crate::rows::Workspaces;

pub(crate) mod crop;
pub(crate) mod ink;
pub(crate) mod scale;

use scale::{merge_png_phys_scale, merge_scale_sidecar};

/// Fallback markdown served when the requested node id is the project-root
/// directory itself — directories don't have meaningful byte content, but the
/// frontend still asks for a preview, so we give it a short blurb describing
/// where it is. File-backed nodes serve their actual bytes.
const ROOT_PREVIEW_TEMPLATE: &str =
    "# {root}\n\nFiles-mode root. Navigate the tree to preview individual files.\n";

/// Cap on the file size we'll send through `preview.get` for text/* mimes,
/// where truncating mid-stream is lossy-but-rendersable. Phase-1 frontends
/// don't yet have scrolling affordances and pulling a 100 MiB log through
/// the wire isn't useful.
pub(crate) const PREVIEW_BYTE_CAP: usize = 2 * 1024 * 1024;

/// Cap on binary mimes (image/*, application/*, etc.) where mid-stream
/// truncation corrupts the format and produces undecodable garbage on the
/// frontend. Files larger than this are refused with a text/plain blurb
/// rather than shipped as broken bytes. Set generously — scientific PNGs
/// in the hundreds of MB are real, and the wire path can handle them; the
/// frontend downsamples decoded textures that exceed the GPU's max
/// dimension so a huge image renders at reduced resolution rather than
/// failing validation.
const PREVIEW_BINARY_CAP: usize = sot_protocol::ir::PREVIEW_BINARY_CAP;

/// Preview-time downsample: an oversize raster is decoded and scaled so its
/// longest side is <= this, then re-encoded as PNG before shipping. The FE
/// already downscales decoded textures to the GPU's max dimension for *display*,
/// so a preview-sized raster is visually identical — but shipping the raw file
/// (a 473 MB real-world posterior render is real) would hold the connection minutes
/// draining bytes the FE immediately shrinks (even with the size-scaled write
/// deadline). Cap kept well above any preview pane's pixel budget so zoom keeps
/// detail. (2026-06-30, a large real-world image dir: posterior_image.png ~473 MB
/// plus several 30-70 MB renders.)
const PREVIEW_DOWNSAMPLE_MAX_DIM: u32 = 6000;

/// Only decode+downsample when the raw file exceeds this — smaller rasters ship
/// as-is (exact bytes, no decode cost). ~20 MB drains in a couple seconds even
/// over a tunnel, so the footgun is only the much larger renders.
const PREVIEW_DOWNSAMPLE_TRIGGER: usize = 20 * 1024 * 1024;

/// Decode-alloc ceiling for the backend preview downsample (mirrors the FE's
/// lifted limit). A raster whose decoded RGBA exceeds this errors cleanly and we
/// ship the raw bytes (the size-scaled write deadline still delivers them)
/// rather than OOM the daemon; a multi-gigapixel monster wants tiled decode.
const MAX_PREVIEW_DECODE_ALLOC: u64 = 4 * 1024 * 1024 * 1024;

/// Extensions whose preview plugin produces BOUNDED output regardless of input
/// size, so neither `PREVIEW_BYTE_CAP` gate (the input gate in
/// `try_plugin_preview`, the output gate in `fit_plugin_output`) may send their
/// pictures to the bytes-level reader. The gates proxy "big input → big output", which
/// is FALSE here:
///
/// - **video** (`is_servable_video`): ffmpeg poster + metadata, never reads the
///   container into the payload.
/// - **HDF5** (`.h5`/`.hdf5`/`.hdf`): the `HDF5Preview` plugin walks group/dataset
///   *metadata only* (names, shapes, dtypes, attrs) and never reads dataset
///   contents — an 8 GB file yields the same small tree as an 8 KB one.
///
/// Gating these defeats the feature: multi-GB scientific `.h5` files are the
/// whole use case, and skipping the plugin sends them to the bytes-level reader
/// which returns raw binary. (Principled follow-up: have the kernel declare
/// per-FileType whether output is bounded, instead of duplicating extension
/// knowledge here — but that's a bigger change than this urgent fix warrants.)
fn is_bounded_output_plugin(path: &std::path::Path) -> bool {
    if crate::pages::video::is_servable_video(path) {
        return true;
    }
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        // pdf: ADR 0021 — output is one page-sized PNG regardless of
        // document size, so the input-size cap must not gate it.
        Some("h5" | "hdf5" | "hdf" | "pdf")
    )
}

/// Raster mimes we can decode + re-encode for a downsized preview. SVG is vector
/// (handled elsewhere); video/HDF5 come through bounded-output plugins already.
fn is_downsampleable_raster(mime: &str) -> bool {
    matches!(
        mime,
        "image/png" | "image/jpeg" | "image/webp" | "image/bmp" | "image/tiff" | "image/gif"
    )
}

/// If `bytes` is an oversize raster, decode it and — when its longest side
/// exceeds [`PREVIEW_DOWNSAMPLE_MAX_DIM`] — scale it down and re-encode as PNG.
/// Returns `Some((png, scale))` ONLY when it actually shrank the image (`scale`
/// is the linear downsample factor in (0,1), the same for both axes); `None`
/// (ship raw) when the mime isn't a raster, the file is under the trigger, the
/// dimensions already fit, or decode/encode fails. The caller uses `scale` to
/// rescale a `physical_scale` sidecar to per-served-pixel (ADR 0034 / F1).
/// CPU-bound — call via `spawn_blocking`.
fn downsample_oversize_raster(mime: &str, bytes: &[u8]) -> Option<(Vec<u8>, f32)> {
    use image::ImageEncoder;
    if bytes.len() <= PREVIEW_DOWNSAMPLE_TRIGGER || !is_downsampleable_raster(mime) {
        return None;
    }
    // Peek dimensions (header only) before committing to a full decode: a big
    // file with modest dimensions ships raw without paying the decode.
    #[allow(clippy::disallowed_methods, reason = "a project file the daemon already read whole (within the preview's binary cap) on the blocking pool, not a channel's bytes on the window's thread; the decode that follows sets its own limits")]
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    if w.max(h) <= PREVIEW_DOWNSAMPLE_MAX_DIM {
        return None;
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::no_limits();
    limits.max_alloc = Some(MAX_PREVIEW_DECODE_ALLOC);
    reader.limits(limits);
    let rgba = reader.decode().ok()?.to_rgba8();
    let scale = PREVIEW_DOWNSAMPLE_MAX_DIM as f32 / w.max(h) as f32;
    let nw = ((w as f32 * scale).floor() as u32).max(1);
    let nh = ((h as f32 * scale).floor() as u32).max(1);
    // `thumbnail` (area-averaging) matches the FE's downsample: fast on huge
    // sources with good quality for a shrink.
    let small = image::imageops::thumbnail(&rgba, nw, nh);
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(small.as_raw(), nw, nh, image::ExtendedColorType::Rgba8)
        .ok()?;
    tracing::info!(
        orig_bytes = bytes.len(),
        orig_w = w,
        orig_h = h,
        new_bytes = out.len(),
        new_w = nw,
        new_h = nh,
        "downsampled oversize raster for preview"
    );
    Some((out, scale))
}

/// Resolve the bytes actually put on the wire: a downsized PNG for an oversize
/// raster, else the input unchanged. Owns its args so it can run in
/// `spawn_blocking` and always hand the (possibly original) bytes back.
fn preview_bytes_for_wire(mime: String, bytes: Vec<u8>) -> (String, Vec<u8>, Option<f32>) {
    match downsample_oversize_raster(&mime, &bytes) {
        Some((png, scale)) => ("image/png".to_string(), png, Some(scale)),
        None => (mime, bytes, None),
    }
}

/// Multiply every axis's `nm_per_px` in `extras.physical_scale` by `factor`.
/// Used after a preview downsample: the `<img>.scale.json` sidecar calibrates
/// per ORIGINAL pixel, but a downsampled preview is served at a smaller width,
/// and the FE keys the scalebar off the SERVED width — so per-served-pixel
/// nm_per_px = per-orig-px / downsample_scale (i.e. `factor = 1/scale > 1`).
/// The downsample is geometrically uniform, so the same `factor` applies to
/// every axis and any anisotropy (x vs z) is preserved. No-op when there is no
/// `physical_scale` (or it has no numeric `nm_per_px`).
fn rescale_physical_scale(
    extras: Option<serde_json::Value>,
    factor: f64,
) -> Option<serde_json::Value> {
    let mut root = match extras {
        Some(serde_json::Value::Object(m)) => m,
        other => return other,
    };
    if let Some(serde_json::Value::Object(ps)) = root.get_mut("physical_scale") {
        if let Some(serde_json::Value::Array(axes)) = ps.get_mut("axes") {
            for ax in axes.iter_mut() {
                if let Some(v) = ax.get_mut("nm_per_px") {
                    if let Some(n) = v.as_f64() {
                        *v = serde_json::json!(n * factor);
                    }
                }
            }
        }
    }
    Some(serde_json::Value::Object(root))
}

/// Shared preview assembly for `preview.get` AND `preview.set_scale`'s re-emit:
/// resolve the node → (dir stub | plugin preview | bytes fallback), merge the
/// `<image>.scale.json` scale sidecar, and apply the F1 downsample rescale.
///
/// The OUTER `anyhow::Result` carries INFRA failures (a downsample task panic)
/// so both callers' `?` yields the server's `handler_error` — preserving
/// `preview.get`'s prior behavior when the `spawn_blocking` join fails. The
/// INNER `Result` carries DOMAIN errors (bad node id / read failure) that the
/// caller turns into a frame under its own op. Uses `node_id_to_path` (the READ
/// resolver) — write confinement is the caller's concern.
async fn build_preview_payload(
    ws: &Workspace,
    req: &PreviewGetReq,
) -> anyhow::Result<
    std::result::Result<(String, Vec<u8>, Option<serde_json::Value>), (String, String)>,
> {
    let files_mode = match ws.files_mode() {
        Ok(fm) => fm,
        Err(e) => {
            return Ok(Err((
                "files_mode_init_failed".to_string(),
                format!("files_mode init failed: {e:#}"),
            )))
        }
    };
    let kernel = ws.kernel();

    let path = match files_mode.node_id_to_path(&req.node_id) {
        Ok(p) => p,
        Err(e) => return Ok(Err(("bad_node_id".to_string(), format!("{e:#}")))),
    };
    if let (Some(watcher), Some(folder)) = (ws.watcher(), path.parent()) {
        watcher.watch_ahead(folder);
    }

    // A words request is answered with words or refused: never the page's picture, a folder's page, the file's bytes,
    // and never a scale sidecar's merge, which is for pictures.
    if req.words {
        return Ok(if path.is_dir() { Err(no_words()) } else { words_answer(&kernel, &path, req).await });
    }

    // A plugin match, resolved up front so the `is_dir`/plugin/fallback
    // three-way below can stay a plain `if`/`else if`/`else` — `Err` means
    // the kernel is unavailable for a file type with no sane bytes-level
    // fallback, and short-circuits this whole function. A picture is no
    // plugin's: the daemon reads it without asking, since the ask would start
    // the session's kernel, a Julia process that then stays.
    let plugin_matched = if path.is_dir() || mime_for_path(&path).starts_with("image/") {
        None
    } else {
        match try_plugin_preview(&kernel, &path, &req.node_id, req.page, req.fit_w, req.fit_h, false)
            .await
        {
            Ok(matched) => matched,
            Err(code_msg) => return Ok(Err(code_msg)),
        }
    };

    // The 4th element is preview PROVENANCE: true only when `bytes` is the
    // file itself. `merge_png_phys_scale` is gated on it — see its doc for
    // why a plugin's generated blob must never be read for embedded scale.
    // The 5th says the text shown is not the file's own (see `mark_generated`).
    let (mime, bytes, extras, raw_file_bytes, generated) = if path.is_dir() {
        // Directory preview: short markdown stub naming the dir. Frontend
        // would otherwise render an empty pane on dir selection.
        let label = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| path.to_str().unwrap_or("/"));
        let md = ROOT_PREVIEW_TEMPLATE.replace("{root}", label);
        ("text/markdown".to_string(), md.into_bytes(), None, false, true)
    } else if let Some((mime, bytes, extras)) = plugin_matched {
        // Plugin-routed preview: a loaded FileType plugin claimed this
        // path. Use the plugin's mime + decoded blob — that's how
        // HDF5Preview, JuliaSource, MarkdownDoc, and any future plugin
        // surface their previews end-to-end.
        // The plugins that answer a file's own text (markdown, plain text, JSON, TOML, Julia tokens) are the ones whose
        // output is not bounded; a bounded-output plugin (HDF5, video, PDF) answers a summary or a note.
        (mime, bytes, extras, false, is_bounded_output_plugin(&path))
    } else {
        // No plugin claim (or kernel unavailable / errored — logged in
        // `try_plugin_preview`). Fall back to the bytes-level reader so
        // files outside any plugin's coverage still get served, with
        // mime inferred from extension. `read_bytes_preview` is a
        // synchronous read (up to `PREVIEW_BINARY_CAP` bytes and one more) —
        // real blocking I/O, so it runs via `spawn_blocking` rather than
        // inline on this async task.
        let path_for_blk = path.clone();
        let node_id_for_blk = req.node_id.clone();
        match tokio::task::spawn_blocking(move || read_bytes_preview(&path_for_blk, &node_id_for_blk))
            .await
            .context("preview bytes-level read task")?
        {
            Ok((mime, bytes, note)) => (mime, bytes, None, true, note),
            Err(e) => return Ok(Err(("io_error".to_string(), format!("read {path:?}: {e}")))),
        }
    };

    // ADR 0034: attach a `<path>.scale.json` sidecar's contents as
    // `extras.physical_scale` so the FE can render a dynamic scalebar on
    // raster previews. Backend-side (rasters are served here, not via the
    // kernel) — `merge_scale_sidecar` is a synchronous `std::fs::read_to_string`,
    // so it runs via `spawn_blocking` too.
    let path_for_scale = path.clone();
    let mime_for_scale = mime.clone();
    let extras = tokio::task::spawn_blocking(move || {
        merge_scale_sidecar(&path_for_scale, &mime_for_scale, extras)
    })
    .await
    .context("preview scale-sidecar read task")?;
    // ADR 0034 tier 2 (embedded metadata, PNG half): a PNG that declares its
    // own density via `pHYs` gets a scalebar with no sidecar on disk. Fills
    // only when the sidecar tier produced nothing (resolution order, §1).
    let extras = merge_png_phys_scale(&bytes, &mime, extras, raw_file_bytes);

    // Ship an oversize raster as a preview-sized PNG instead of the raw file.
    // Only oversize rasters take the spawn_blocking detour (decode is CPU-heavy
    // and must stay off the async reactor). A panicking decode is near-impossible
    // (the helper is all `.ok()?`); a JoinError is INFRA — propagate via `?` so
    // the server returns `handler_error` exactly as it did before this refactor.
    let (mime, bytes, downsample_scale) =
        if bytes.len() > PREVIEW_DOWNSAMPLE_TRIGGER && is_downsampleable_raster(&mime) {
            tokio::task::spawn_blocking(move || preview_bytes_for_wire(mime, bytes))
                .await
                .context("preview downsample task")?
        } else {
            (mime, bytes, None)
        };

    // ADR 0034 / F1: when we ship a DOWNSAMPLED raster, the served image is
    // narrower than the source, but the sidecar `physical_scale` is calibrated
    // per ORIGINAL pixel. The FE keys the scalebar off the served width, so
    // rescale each axis to per-served-pixel (× 1/scale) — otherwise the bar is
    // wrong by the downsample factor (a 12000→6000 image labels every bar 2×).
    let extras = match downsample_scale {
        Some(scale) if scale > 0.0 => rescale_physical_scale(extras, 1.0 / scale as f64),
        _ => extras,
    };

    let extras = if generated { mark_generated(extras) } else { extras };

    Ok(Ok((mime, bytes, extras)))
}

/// Says in the reply's extras that the text of a preview is not the file's own: a folder's page, a summary or a note a
/// bounded-output plugin wrote (HDF5, a video or PDF the tools could not read), the reader's own notes (a video no plugin
/// decoded, a path that is no regular file, a binary past its cap). A window that reports which lines of the file are in
/// view reports none of such a text. Left out of an ordinary reply, so an older daemon's reads as the file's own.
fn mark_generated(extras: Option<serde_json::Value>) -> Option<serde_json::Value> {
    let mut obj = match extras {
        Some(serde_json::Value::Object(m)) => m,
        _ => serde_json::Map::new(),
    };
    obj.insert("generated".to_string(), true.into());
    Some(serde_json::Value::Object(obj))
}

pub async fn handle_preview_get(
    req_id: u64,
    payload_json: serde_json::Value,
    session: &Session,
    workspaces: &Workspaces,
) -> Result<HandlerOutput> {
    let req: PreviewGetReq = serde_json::from_value(payload_json).context("preview.get payload")?;
    tracing::info!(
        node_id = %req.node_id,
        workspace_id = req.workspace_id.as_deref().unwrap_or("<default>"),
        "preview.get"
    );

    let ws = match row_or_reply(workspaces, req.workspace_id.as_deref(), req_id, op::PREVIEW_GET) {
        Ok(ws) => ws,
        Err(reply) => return Ok(reply),
    };

    match build_preview_payload(&ws, &req).await? {
        Ok((mime, bytes, extras)) => {
            let res = PreviewGetRes {
                mime: mime.clone(),
                blob: BlobDescriptor {
                    len: bytes.len() as u64,
                    mime,
                },
                extras,
            };
            let rev = session
                .bump("preview.served", json!({ "node_id": req.node_id }))
                .await;
            Ok(vec![(
                Frame::res(req_id, op::PREVIEW_GET, serde_json::to_value(res)?).with_rev(rev),
                Some(bytes),
            )])
        }
        Err((code, msg)) => Ok(vec![(
            Frame::res(req_id, op::PREVIEW_GET, json!({ "error": msg, "code": code })),
            None,
        )]),
    }
}

/// Ask the kernel `file.preview {path}` and decode the response. Returns
/// `Some((mime, bytes))` if a loaded plugin claimed the path; `None` if no
/// plugin matched, the kernel was unreachable, or the response was malformed
/// — in those cases the caller falls back to the bytes-level reader. Errors
/// are logged but not propagated; preview failures should never break the
/// frontend's chrome.
/// `Ok(Some(...))`: a plugin claimed the path and rendered it. `Ok(None)`:
/// no plugin matched, OR the kernel failed in some way that still leaves the
/// bytes-level fallback a REASONABLE degrade (a live kernel's wire/protocol
/// error, or the kernel being `Dead` for a file type the bytes-level reader
/// can still show something sane for, e.g. raw Julia source as plain text).
/// `Err((code, msg))`: the kernel is confirmed `Dead` (see `KernelDead`) AND
/// this path is a bounded-output-only plugin (`is_bounded_output_plugin` —
/// HDF5/video/PDF) where the bytes-level fallback would serve raw binary
/// nonsense instead of a preview; callers surface this straight to the FE
/// as "Julia kernel unavailable: <reason>" rather than silently degrading.
#[allow(clippy::too_many_lines, reason = "asks the Julia kernel for one preview and maps each failure to a reply; predates the 100-line limit")]
async fn try_plugin_preview(
    kernel: &Kernel,
    path: &std::path::Path,
    node_id: &str,
    page: Option<u32>,
    fit_w: Option<u32>,
    fit_h: Option<u32>,
    words: bool,
) -> std::result::Result<Option<(String, Vec<u8>, Option<serde_json::Value>)>, (String, String)> {
    // Gate on input size before invoking the plugin. Plugins for structured
    // mimes (e.g. `application/vnd.sot.tokens+json` from JuliaSource)
    // produce output proportional to input; if we let the plugin run on a
    // 50 MiB file we'd either have to ship 50 MiB across the wire or
    // truncate the JSON mid-array — both wrong. Skipping the plugin path
    // sends the caller to the bytes-level reader, which truncates safely
    // (text mime, byte-cut at any offset is still valid bytes).
    // Bounded-output plugins (video, HDF5 — see `is_bounded_output_plugin`) are
    // EXEMPT: their payload is bounded regardless of input size, so the
    // input-size-proxies-output-size assumption behind the cap is wrong for
    // them. Without the exemption a real (>2 MiB) video skips the plugin and
    // shows a blank pane, and — the bug this fixes — a multi-GB `.h5` (the whole
    // point of the HDF5 feature) skips the metadata-only plugin and falls back
    // to the bytes reader, which returns raw HDF5 binary.
    match path.metadata() {
        Ok(md) if md.len() as usize > PREVIEW_BYTE_CAP && !is_bounded_output_plugin(path) => {
            tracing::info!(
                %node_id,
                size = md.len(),
                cap = PREVIEW_BYTE_CAP,
                "skipping plugin path on oversize input; falling back to bytes-level reader"
            );
            return Ok(None);
        }
        _ => {}
    }
    // Request params ride a nested `params` object (ADR 0021) so the kernel
    // payload stays open for future per-request knobs (dpi, sheet, …)
    // without the backend learning what they mean.
    let mut params = serde_json::Map::new();
    if let Some(p) = page {
        params.insert("page".into(), p.into());
    }
    if let Some(w) = fit_w {
        params.insert("fit_w".into(), w.into());
    }
    if let Some(h) = fit_h {
        params.insert("fit_h".into(), h.into());
    }
    if words {
        params.insert("words".into(), true.into());
    }
    let payload = if params.is_empty() {
        json!({ "path": path.to_string_lossy() })
    } else {
        json!({ "path": path.to_string_lossy(), "params": params })
    };
    let v = match kernel.request("file.preview", payload).await {
        Ok(v) => v,
        Err(e) => {
            // Kernel unavailable (dead or still starting): for a bounded-
            // output plugin (HDF5/video/PDF) the bytes-level fallback below
            // would serve raw binary nonsense, not a degraded-but-sane
            // preview — surface the reason instead. Every other file type
            // (and every other kind of kernel failure — a live kernel's own
            // wire/protocol error) keeps the existing silent fallback: raw
            // bytes are still a reasonable thing to show for, say, Julia
            // source.
            if let Some(unavailable) = e.downcast_ref::<crate::sidecars::kernel::KernelUnavailable>() {
                if is_bounded_output_plugin(path) {
                    tracing::warn!(
                        %node_id,
                        %unavailable,
                        "kernel unavailable for a bounded-output-only file type; no usable fallback"
                    );
                    return Err((
                        "kernel_unavailable".to_string(),
                        format!("Julia kernel unavailable: {unavailable}"),
                    ));
                }
                tracing::warn!(%node_id, %unavailable, "kernel unavailable; falling back to bytes-level reader");
                return Ok(None);
            }
            tracing::warn!(
                %node_id,
                error = %e,
                "kernel.file.preview failed; falling back to bytes-level reader"
            );
            return Ok(None);
        }
    };
    let matched = v.get("matched").and_then(|m| m.as_bool()).unwrap_or(false);
    if !matched {
        return Ok(None);
    }
    let Some(mime) = v.get("mime").and_then(|m| m.as_str()) else {
        return Ok(None);
    };
    let mime = mime.to_string();
    // Prefer `blob_base64` (canonical, supports binary). Plain `text` is also
    // emitted for text/* mimes — but decoding base64 still gives the right
    // bytes either way, so we route everything through the same path.
    let Some(b64) = v.get("blob_base64").and_then(|b| b.as_str()) else {
        return Ok(None);
    };
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    let bytes = match STANDARD.decode(b64) {
        Ok(b) => b,
        Err(e) => {
            tracing::warn!(
                %node_id,
                error = %e,
                "kernel.file.preview returned undecodable blob_base64; falling back"
            );
            return Ok(None);
        }
    };
    let bytes = match fit_plugin_output(path, node_id, &mime, bytes) {
        Ok(b) => b,
        Err(Unfit::Reader) => return Ok(None),
        // A words request is for words: a picture past the bound is no words, not a refusal of a picture.
        Err(Unfit::TooLarge(_)) if words => return Ok(None),
        Err(Unfit::TooLarge(len)) => {
            return Err((
                "preview_too_large".to_string(),
                format!(
                    "this picture is {:.1} MiB; the preview shows at most {} MiB",
                    len as f64 / (1024.0 * 1024.0),
                    MAX_BOUNDED_PICTURE_BYTES / (1024 * 1024)
                ),
            ))
        }
    };
    // Plugin-reported metadata (page/page_count, …) — forwarded verbatim,
    // opaque here (ADR 0021).
    let extras = v.get("extras").cloned();
    Ok(Some((mime, bytes, extras)))
}

/// The refusal of a words request: its code, and words that say what a person can do about it.
fn no_words() -> (String, String) {
    ("no_words".to_string(), "this page's words cannot be read: the file is no PDF, or this computer's PDF tools cannot read its text".to_string())
}

/// A page's words from the kernel's plugin (`params.words`), the plugin's document as it answered, or `no_words`. Only the
/// plugin's words mime is shipped: a note of the plugin's, a picture of a plugin that ignored the parameter, no plugin,
/// and an output past the cap (which `try_plugin_preview` sends to the bytes-level reader) are each `no_words`, because
/// that reader would answer with the file's own bytes. A kernel confirmed dead is the error `try_plugin_preview` gives
/// for a bounded-output type (PDF, HDF5, video). The request is the page and `words`: the plugin reads no fit for words.
/// When the PDF plugin answered a note, its fixed words are logged, so a missing tool is told from a bad PDF.
async fn words_answer(
    kernel: &Kernel,
    path: &std::path::Path,
    req: &PreviewGetReq,
) -> std::result::Result<(String, Vec<u8>, Option<serde_json::Value>), (String, String)> {
    match try_plugin_preview(kernel, path, &req.node_id, req.page, None, None, true).await? {
        Some((mime, bytes, extras)) if mime == sot_protocol::ops::PAGE_WORDS_MIME => Ok((mime, bytes, extras)),
        other => {
            let note = other.as_ref().and_then(|(mime, bytes, _)| plugin_note(path, mime, bytes));
            tracing::info!(node_id = %req.node_id, answered = ?other.map(|(m, b, _)| (m, b.len())), note = note.as_deref().unwrap_or(""), "words request not answered with words");
            Err(no_words())
        }
    }
}

/// Page `page` of `node_id`'s words, from the request a window's words request is (`preview.get` with `words`, through
/// `build_preview_payload`), read by wire's one decoder: what agents' check of a share of selected words reads. Its
/// refusal is a `selection_code`: `bad_node_id` for a node the read resolver refuses, `not_file_text` for every other
/// answer than a document the decoder reads (`no_words`, a kernel that cannot be asked).
pub(crate) async fn page_words(ws: &Workspace, node_id: &str, page: u32) -> std::result::Result<sot_protocol::ops::PageWords, ink::Refusal> {
    use sot_protocol::ops::selection_code::{BAD_NODE_ID, NOT_FILE_TEXT};
    let req = PreviewGetReq { node_id: node_id.to_string(), workspace_id: None, page: Some(page), fit_w: None, fit_h: None, words: true };
    match build_preview_payload(ws, &req).await {
        Ok(Ok((_, bytes, _))) => serde_json::from_slice(&bytes).map_err(|e| (NOT_FILE_TEXT, format!("the page's words: {e}"))),
        Ok(Err((code, message))) if code == "bad_node_id" => Err((BAD_NODE_ID, message)),
        Ok(Err((code, message))) => Err((NOT_FILE_TEXT, format!("{code}: {message}"))),
        Err(e) => Err((NOT_FILE_TEXT, format!("{e:#}"))),
    }
}

/// Whether the PDF plugin claims `path`, by its own rule (`matches` in the plugin): the path as the kernel is handed it,
/// lowercased, ends in `.pdf`. A file whose whole name is `.pdf` is one, which `Path::extension` would not call one. The
/// daemon's one test of it: the drawing's page read (`ink::page_png`) and the log of a plugin's note both ask it.
pub(crate) fn is_pdf_path(path: &std::path::Path) -> bool {
    path.to_string_lossy().to_lowercase().ends_with(".pdf")
}

/// The PDF plugin's note, when `mime` and `bytes` are one: its fixed words, the first line after the heading, at most 200
/// characters. Another file's text answer is never logged.
fn plugin_note(path: &std::path::Path, mime: &str, bytes: &[u8]) -> Option<String> {
    if !is_pdf_path(path) || mime != "text/markdown" {
        return None;
    }
    let text = String::from_utf8_lossy(bytes);
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.chars().take(200).collect())
}

/// The most a bounded-output plugin's picture ships: a 4096 x 4096 picture at four bytes a pixel, a bound chosen for
/// what one kernel line may make the daemon hold and ship (the PDF plugin caps one axis at 4096 px when asked to fit a
/// pane, and nothing caps the other, a figure's page, or a video's poster). A PNG is at most about its raw size.
const MAX_BOUNDED_PICTURE_BYTES: usize = 4096 * 4096 * 4;

/// Why a plugin's output is not shipped.
#[derive(Debug, PartialEq)]
enum Unfit {
    /// The bytes-level reader answers for it.
    Reader,
    /// A bounded-output plugin's picture past `MAX_BOUNDED_PICTURE_BYTES`, of this many bytes: refused, since the
    /// reader would answer with the file's own bytes.
    TooLarge(usize),
}

/// A plugin's output as `preview.get` ships it, or why it does not. The rule is in `CLAUDE.md` (this folder).
fn fit_plugin_output(path: &std::path::Path, node_id: &str, mime: &str, mut bytes: Vec<u8>) -> Result<Vec<u8>, Unfit> {
    if bytes.len() <= PREVIEW_BYTE_CAP {
        return Ok(bytes);
    }
    if mime.starts_with("text/") {
        bytes.truncate(PREVIEW_BYTE_CAP);
        tracing::warn!(
            %node_id,
            size = bytes.len(),
            mime = %mime,
            "plugin-rendered text preview truncated at PREVIEW_BYTE_CAP"
        );
        return Ok(bytes);
    }
    if mime.starts_with("image/") && is_bounded_output_plugin(path) {
        if bytes.len() <= MAX_BOUNDED_PICTURE_BYTES {
            return Ok(bytes);
        }
        tracing::warn!(
            %node_id,
            size = bytes.len(),
            mime = %mime,
            cap = MAX_BOUNDED_PICTURE_BYTES,
            "bounded plugin's picture exceeds the shipped bound; refused"
        );
        return Err(Unfit::TooLarge(bytes.len()));
    }
    tracing::warn!(
        %node_id,
        size = bytes.len(),
        mime = %mime,
        cap = PREVIEW_BYTE_CAP,
        "plugin output exceeds cap on non-text mime; falling back to bytes-level reader"
    );
    Err(Unfit::Reader)
}

/// The bytes-level reader's answer for a path that names no regular file.
const NOT_A_FILE_NOTE: &str =
    "# no preview\n\nThis is not a regular file (a folder, a pipe, a socket or a device), so it is not opened or read.\n";

/// Bytes-level reader: read the file at `path`, infer mime from extension,
/// truncate text mimes at PREVIEW_BYTE_CAP, refuse oversized binary mimes
/// with a text/plain blurb (truncating a PNG/JPEG mid-stream produces an
/// undecodable file, which is worse than not rendering at all). Used when
/// no plugin claims the path.
///
/// The path is looked up before anything is opened, following links as the read resolver does (`node_id_to_path`):
/// what is no regular file is answered `NOT_A_FILE_NOTE` unopened, and a binary past its cap is refused by the
/// lookup's size, unread. A regular file is opened through platform's `open_regular` and read to its cap and one
/// byte more, never whole.
///
/// The third element says the answer is one of the reader's own notes, not the file's bytes.
fn read_bytes_preview(path: &std::path::Path, node_id: &str) -> std::io::Result<(String, Vec<u8>, bool)> {
    // A video reaching the bytes-level reader means no plugin claimed it —
    // the ShipToolsVideoFile kernel plugin isn't loaded (or the kernel is down).
    // Don't ship the raw container (the frontend can't render it and it may be
    // huge); surface why instead of a silent blank pane.
    if crate::pages::video::is_servable_video(path) {
        tracing::warn!(%node_id, "video reached bytes-level reader — video plugin not loaded");
        let msg = "# video preview unavailable\n\nNo plugin decoded this video — the `ShipToolsVideoFile` kernel plugin isn't loaded (or the kernel is down). Ensure the kernel env has it (`Pkg.develop(path=\"julia/plugins/video-file\")`).\n".to_string();
        return Ok(("text/markdown".to_string(), msg.into_bytes(), true));
    }
    let mime = mime_for_path(path).to_string();
    let found = std::fs::metadata(path)?;
    if !found.is_file() {
        tracing::warn!(%node_id, "bytes-level reader: not a regular file; not opened");
        return Ok(("text/markdown".to_string(), NOT_A_FILE_NOTE.into(), true));
    }
    let is_text = mime.starts_with("text/");
    let cap = if is_text { PREVIEW_BYTE_CAP } else { PREVIEW_BINARY_CAP };
    let most = cap as u64 + 1;
    let mut bytes = Vec::new();
    if is_text || found.len() < most {
        use std::io::Read as _;
        bytes.try_reserve_exact(found.len().min(most) as usize)?;
        sot_platform::host::open_regular(path)?.take(most).read_to_end(&mut bytes)?;
    }
    // The size told is the lookup's, or what was read of a file that grew past it since.
    let size = found.len().max(bytes.len() as u64);
    if is_text && bytes.len() > PREVIEW_BYTE_CAP {
        bytes.truncate(PREVIEW_BYTE_CAP);
        tracing::warn!(
            %node_id,
            size,
            "text preview truncated at PREVIEW_BYTE_CAP"
        );
    } else if !is_text && size > PREVIEW_BINARY_CAP as u64 {
        let mib = size as f64 / (1024.0 * 1024.0);
        let cap_mib = PREVIEW_BINARY_CAP / (1024 * 1024);
        let msg = format!(
            "# preview too large\n\nfile is {mib:.1} MiB; binary preview cap is {cap_mib} MiB.\n\nbinary mimes can't be safely truncated — a partial PNG/JPEG won't decode.\n",
        );
        tracing::warn!(
            %node_id,
            size,
            mime = %mime,
            "binary preview refused: exceeds PREVIEW_BINARY_CAP"
        );
        return Ok(("text/markdown".to_string(), msg.into_bytes(), true));
    }
    Ok((mime, bytes, false))
}

#[cfg(test)]
#[path = "preview_gate_tests.rs"]
mod preview_gate_tests;

#[cfg(test)]
#[path = "preview_downsample_tests.rs"]
mod preview_downsample_tests;

#[cfg(test)]
#[path = "ink_tests.rs"]
pub(crate) mod ink_tests;
