//! The image ROI: raster-node test and the crop capture with its applied report.

use crate::ui::*;
use crate::net::transport::CropFor;

impl State {
    /// True if a `files:` node id names a raster image the backend can decode
    /// + crop (ADR 0022). SVGs are excluded too: the pane draws one as a picture, but the daemon cannot crop or
    /// compose it. PDFs are excluded — their preview is a rasterized
    /// page, not the `.pdf` file `image.crop` would try to decode.
    pub(in crate::ui) fn is_image_node_id(node_id: &str) -> bool {
        let lower = node_id.to_ascii_lowercase();
        [
            ".png", ".jpg", ".jpeg", ".bmp", ".gif", ".webp", ".tif", ".tiff",
        ]
        .iter()
        .any(|e| lower.ends_with(e))
    }

    /// ADR 0022: capture the current image-preview ROI. Fires `image.crop`
    /// against the active workspace; `for_` stays in the window's table of
    /// requests in flight and is given to that request's reply (the daemon is
    /// not told it). For `CropFor::Agent` the `ImageCropped` reply pastes a
    /// "look at this" line into the LLM pane AND moves focus there, so the
    /// user can type context and hit Enter without a pane hop; for
    /// `CropFor::Clipboard` it puts that line on the clipboard and touches
    /// neither the pane nor the focus. No-op (with a status hint) when the
    /// preview isn't a croppable image — and no focus move on any failure
    /// path, so a no-op leaves you on the image.
    pub(in crate::ui) fn capture_roi(&mut self, for_: CropFor) {
        let Some(roi) = self.raster.roi().cloned() else {
            self.preview_says(no_roi_line(self.raster.node()));
            self.window.request_redraw();
            return;
        };
        let name = roi
            .node_id
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&roi.node_id)
            .to_string();
        tracing::info!(node_id = %roi.node_id, x = roi.x, y = roi.y, w = roi.w, h = roi.h,
            "image.crop requested (capture_roi)");
        // ADR 0042 L2a codex review, item F: pin the requesting host so
        // the ImageCropped/ImageCropFailed reply (which pastes into the
        // LLM pane or writes the clipboard — a side effect, not just a
        // paint) can confirm it's still answering FOR this host before
        // acting, even if the user switched hosts between the request and
        // the reply landing.
        let roi_host = self.selected.host().clone();
        if self
            .send_to(
                &roi_host,
                crate::net::transport::OutgoingReq::ImageCrop {
                    node_id: roi.node_id.clone(),
                    x: roi.x,
                    y: roi.y,
                    w: roi.w,
                    h: roi.h,
                    workspace_id: self.selected.workspace_id().clone(),
                    for_,
                },
            )
            .is_err()
        {
            self.preview_says("capture: transport closed");
            self.window.request_redraw();
            return;
        }
        self.preview_requests.arm_crop(roi_host);
        let to = match for_ {
            CropFor::Agent => "→ LLM",
            CropFor::Clipboard => "→ clipboard",
        };
        self.preview_says(format!("capturing ROI {}×{} of {} {to}…", roi.w, roi.h, name));
        self.window.request_redraw();
    }

    /// ADR 0025 (2026-07-21 update): after a `preview --roi` aim is applied,
    /// echo the *effective* (post-clamp) viewport rect back to the daemon.
    /// `fe.command.send` is fire-and-forget — the daemon acks `{ok:true}`
    /// before any FE acts — so the effective rect can't ride that ack; it
    /// rides the FE→daemon notification channel that already exists instead:
    /// the `agent.send` relay, which the daemon re-broadcasts to every
    /// connection as an `agent.message` evt (a `sot-fe … --await-roi`
    /// consumer watches that). `clamped` is true when the requested rect is
    /// not fully inside the effective one (beyond a small rounding
    /// tolerance): the aim hit the zoom ceiling or ran off the image, and the
    /// caller may want to re-aim.
    pub(in crate::ui) fn emit_preview_roi_applied(&self, aim: &RoiAim, eff: &PreviewRoi) {
        if self.active_result_row_key().as_ref() != Some(&aim.row_key) {
            return;
        }
        // `visible_roi_px`'s floor/ceil quantization can nibble an edge pixel;
        // don't call that a clamp.
        const TOL: u32 = 2;
        let req = aim.rect;
        let contained = eff.x <= req.x.saturating_add(TOL)
            && eff.y <= req.y.saturating_add(TOL)
            && eff.x.saturating_add(eff.w).saturating_add(TOL) >= req.x.saturating_add(req.w)
            && eff.y.saturating_add(eff.h).saturating_add(TOL) >= req.y.saturating_add(req.h);
        let payload = serde_json::json!({
            "evt": "preview_roi_applied",
            "ws": aim.workspace,
            "path": aim.path,
            "requested": { "x": req.x, "y": req.y, "w": req.w, "h": req.h },
            "effective": {
                "x": eff.x, "y": eff.y, "w": eff.w, "h": eff.h,
                "src_w": eff.src_w, "src_h": eff.src_h,
            },
            "clamped": !contained,
        });
        tracing::info!(ws = %aim.workspace, path = %aim.path, clamped = !contained,
            x = eff.x, y = eff.y, w = eff.w, h = eff.h,
            "preview --roi applied — echoing effective rect");
        if let Err(e) = self.send(crate::net::transport::OutgoingReq::AgentSend {
            from: self_comm_handle(),
            to: String::new(),
            text: payload.to_string(),
        }) {
            tracing::warn!(error = %e, "preview_roi_applied: transport closed — echo dropped");
        }
    }
}

/// What a crop reply does with the line that names the crop: the bytes to paste into the agent pane (only for
/// `CropFor::Agent`) and the words for the status line. `CropFor::Clipboard` hands the line to `clipboard` and pastes
/// nothing; `CropFor::Agent` never calls it.
pub(in crate::ui) fn deliver_crop(
    for_: CropFor,
    line: &str,
    (w, h, name): (u32, u32, &str),
    clipboard: impl FnOnce(String) -> Result<(), String>,
) -> (Option<Vec<u8>>, String) {
    match for_ {
        CropFor::Agent => (
            Some(bracketed_paste_bytes(line)),
            format!("ROI {w}×{h} of {name} → LLM pane · Enter to send"),
        ),
        CropFor::Clipboard => (
            None,
            match clipboard(line.to_string()) {
                Ok(()) => format!("copied ROI {w}×{h} of {name}"),
                Err(error) => {
                    tracing::warn!(%error, "failed to copy the crop's line");
                    format!("copy failed · {error}")
                }
            },
        ),
    }
}

/// Why a capture has no ROI to cut. A shown SVG gets its own line: the daemon crops raster files, so no crop of an
/// SVG is offered, and the generic hint to zoom would never help.
fn no_roi_line(shown: Option<&str>) -> String {
    match shown {
        Some(node) if node.to_ascii_lowercase().ends_with(".svg") => {
            "capture: an SVG cannot be cropped (the daemon crops raster files)".to_string()
        }
        _ => "capture: no image ROI in preview (zoom an image first)".to_string(),
    }
}

#[cfg(test)]
#[path = "roi_tests.rs"]
mod tests;
