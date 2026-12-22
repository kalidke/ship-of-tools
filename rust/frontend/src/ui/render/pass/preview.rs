//! The render pass's preview draws: the image canvas, the figure bands, the media blocks, the code panels and the
//! strike lines.

use super::*;
use crate::ui::render::brushes::Solid;
use crate::ui::render::scissor::set_scissor;

const BLOCK_PAD_Y: f32 = 4.0;

/// Each picture of the page once, by the first block that shows it, with every place in `targets` (a block's index and its
/// rect) that shows it and touches `pane`: the places off it are left out, which avoids spending pixels on offscreen
/// media.
fn picture_places<'a>(
    blocks: &'a [crate::ui::preview::markdown::MediaBlock],
    targets: &[(usize, ScreenRect)],
    pane: ScreenRect,
) -> Vec<(&'a crate::ui::preview::markdown::MediaBlock, Vec<ScreenRect>)> {
    use crate::ui::preview::markdown::MediaBlock;
    let mut index = std::collections::HashMap::new();
    let mut out: Vec<(&MediaBlock, Vec<ScreenRect>)> = Vec::new();
    for (block_idx, rect) in targets {
        let Some(block) = blocks.get(*block_idx) else {
            continue;
        };
        let picture = match block {
            MediaBlock::Math { latex, display, .. } => (latex.as_str(), Some(*display)),
            MediaBlock::Figure { url, .. } => (url.as_str(), None),
            MediaBlock::Table { .. } => continue,
        };
        if rect.y + rect.h < pane.y || rect.y > pane.y + pane.h {
            continue;
        }
        let at = *index.entry(picture).or_insert(out.len());
        if at == out.len() {
            out.push((block, Vec::new()));
        }
        out[at].1.push(*rect);
    }
    out
}

/// A `w` by `h` picture in the middle of `rect`, made smaller where it does not fit, by one scale for both sides.
fn fitted(rect: &ScreenRect, w: f32, h: f32) -> ScreenRect {
    let s = (rect.w / w.max(1.0)).min(rect.h / h.max(1.0)).min(1.0).max(0.001);
    let (w, h) = (w * s, h * s);
    ScreenRect { x: rect.x + ((rect.w - w) * 0.5).max(0.0), y: rect.y + ((rect.h - h) * 0.5).max(0.0), w, h }
}

impl State {
    pub(in crate::ui) fn paint_preview_png(
        &mut self,
        mut rpass: &mut wgpu::RenderPass<'_>,
        png_rect: Option<ScreenRect>,
        image_rect: ScreenRect,
    ) -> Result<()> {
        // Preview-layer goes under chrome text so borders and labels stay
        // legible above whatever the preview is.
        self.raster.clear_roi();
        self.ink_sync();
        self.words_frame();
        let row_key = self.active_result_row_key();
        if let (true, Some(letterbox_rect)) = (self.raster.is_shown(), png_rect) {
            let aim = self.preview_requests.take_ready_roi_aim(row_key.as_ref());
            let fired = self.shown_target().map(str::to_owned);
            let Some(frame) = self.raster.frame(image_rect, letterbox_rect, aim, fired.as_deref()) else {
                return Ok(());
            };
            let canvas_rect = frame.rect;
            self.ink.set_frame(canvas_rect, image_rect);
            self.pdf_select.set_frame(canvas_rect, image_rect);
            // The visible rectangle in source-image px, for any raster (what `fe.shown` reports), and for an image node
            // also ADR 0022's ROI, stashed so the `C` hotkey / `capture_roi` fe-command and fe-state.json know what's
            // on screen. Image files only for the ROI: a PDF page's source is the `.pdf`, which `image.crop` can't
            // decode (v2).
            let (src_w, src_h) = frame.src;
            let rect_px = self.record_visible_rect(&frame, image_rect);
            let new_roi: Option<PreviewRoi> = self.shown_target().and_then(|nid| {
                if !Self::is_image_node_id(nid) {
                    return None;
                }
                let (x, y, w, h) = rect_px?;
                Some(PreviewRoi {
                    node_id: nid.to_string(),
                    path: self.backend_abs_path(nid),
                    x,
                    y,
                    w,
                    h,
                    src_w,
                    src_h,
                    zoom: frame.zoom,
                })
            });
            self.raster.record_roi(new_roi);
            // ADR 0025: echo the effective (post-clamp) rect for a just-
            // applied `--roi` aim — `fe.command.send` is fire-and-forget,
            // so the ack couldn't carry it (2026-07-21 ADR update).
            if let Some(aim) = frame.aim {
                match self.raster.roi() {
                    Some(eff) => self.emit_preview_roi_applied(&aim, eff),
                    // Raster but not a croppable image node (e.g. a PDF
                    // page): no source-px frame to report against.
                    None => tracing::warn!(node_id = %aim.node_id,
                        "preview --roi: no source-px ROI for this preview — no roi_applied echo"),
                }
            }
            // Scissor to the IMAGE rect, not the pane: this is what stops a
            // zoomed/panned canvas from painting over the reserved caption
            // band at the bottom.
            set_scissor(&mut rpass, image_rect, (self.gpu.config().width, self.gpu.config().height));
            if let Some(quad) = self.raster.quad() {
                quad.render(
                    self.gpu.queue(),
                    self.brushes.pipeline(),
                    &mut rpass,
                    canvas_rect,
                    (self.gpu.config().width, self.gpu.config().height),
                )?;
            }
            // The drawing's overlay, over the raster at the same rectangle and under the same scissor, while its base is
            // the raster shown. A failed upload skips the overlay until it succeeds.
            self.paint_ink_overlay(&mut rpass, canvas_rect)?;
            // Reset scissor so subsequent draws (SVG, media paint,
            // chrome text) aren't clipped to the preview pane.
            rpass.set_scissor_rect(0, 0, self.gpu.config().width, self.gpu.config().height);
        }
        Ok(())
    }

    /// The frame's visible rectangle in source-image px (`frame.src`), computed once and returned for an image node's ROI;
    /// recorded for the view, in served pixels (the raster's own unless the GPU cap shrank it), for any raster.
    fn record_visible_rect(&mut self, frame: &crate::ui::preview::image::raster::CanvasFrame, image_rect: ScreenRect) -> Option<(u32, u32, u32, u32)> {
        let canvas_rect = frame.rect;
        let visible_in = |(w, h): (u32, u32)| {
            visible_roi_px(
                canvas_rect.x,
                canvas_rect.y,
                canvas_rect.w,
                canvas_rect.h,
                image_rect.x,
                image_rect.y,
                image_rect.w,
                image_rect.h,
                w,
                h,
            )
        };
        let rect_px = visible_in(frame.src);
        let served = self.raster.served_dims().unwrap_or(frame.src);
        let served_px = if served == frame.src { rect_px } else { visible_in(served) };
        self.raster.record_visible(served_px.map(|(x, y, w, h)| {
            (sot_protocol::ops::Region { width: served.0, height: served.1, x, y, w, h }, frame.zoom)
        }));
        rect_px
    }

    /// The drawing's overlay at `canvas_rect`, while its base is the one on show. A failed upload skips the overlay.
    fn paint_ink_overlay(&mut self, rpass: &mut wgpu::RenderPass<'_>, canvas_rect: ScreenRect) -> Result<()> {
        let shown = self.shown_ink_base();
        if shown.is_some() && shown.as_ref() == self.ink.base()
            && self.ink.upload(self.gpu.device(), self.gpu.queue(), self.brushes.pipeline()).is_ok()
        {
            if let Some(quad) = self.ink.overlay() {
                quad.render(self.gpu.queue(), self.brushes.pipeline(), rpass, canvas_rect,
                    (self.gpu.config().width, self.gpu.config().height))?;
            }
        }
        Ok(())
    }

    /// The row's canvas: a white rectangle letterboxed to `CANVAS_DIMS` in the image area, the ink over it.
    pub(in crate::ui) fn paint_canvas(
        &mut self, rpass: &mut wgpu::RenderPass<'_>, show_canvas: bool, image_rect: ScreenRect,
    ) -> Result<()> {
        if !show_canvas {
            return Ok(());
        }
        let rect = letterbox(image_rect, sot_protocol::ink::CANVAS_DIMS);
        self.ink.set_frame(rect, image_rect);
        set_scissor(rpass, image_rect, (self.gpu.config().width, self.gpu.config().height));
        self.brushes.paint(Solid::Canvas, &self.gpu, rpass, &[rect])?;
        self.paint_ink_overlay(rpass, rect)?;
        rpass.set_scissor_rect(0, 0, self.gpu.config().width, self.gpu.config().height);
        Ok(())
    }

    pub(in crate::ui) fn paint_figure_bands(
        &mut self,
        mut rpass: &mut wgpu::RenderPass<'_>,
        image_rect: ScreenRect,
        preview_rect: ScreenRect,
        scalebar_draw: &Option<crate::ui::preview::image::overlay::ScalebarDraw>,
        caption_draw: &Option<crate::ui::preview::image::overlay::CaptionDraw>,
    ) -> Result<()> {
        // ADR 0034: dynamic scalebar overlay, drawn after the image quad so
        // it sits on top, re-scissored to the pane so it can't bleed. Black
        // backing box under a white bar (the label rides in `extras`).
        // Dedicated quad fields, not the shared `border_quads` map: each
        // `render_many` mutably borrows its quad for the whole render-pass
        // lifetime (`'a`), so two colours must come from two disjoint
        // fields — one map borrowed twice would alias. The raster's
        // borrow ended when the image block closed.
        if let Some(sb) = scalebar_draw.as_ref() {
            set_scissor(&mut rpass, image_rect, (self.gpu.config().width, self.gpu.config().height));
            self.brushes.paint(Solid::ScalebarBack, &self.gpu, &mut rpass, std::slice::from_ref(&sb.backing))?;
            self.brushes.paint(Solid::ScalebarBar, &self.gpu, &mut rpass, std::slice::from_ref(&sb.bar))?;
            rpass.set_scissor_rect(0, 0, self.gpu.config().width, self.gpu.config().height);
        }
        // Figure-caption band. Its own quad field for the aliasing reason
        // documented on the scalebar above. Scissored to the FULL pane
        // (`preview_rect`) — the band lives in the strip `image_rect`
        // deliberately gave up, which is outside the image scissor.
        if let Some(cap) = caption_draw.as_ref() {
            set_scissor(&mut rpass, preview_rect, (self.gpu.config().width, self.gpu.config().height));
            self.brushes.paint(Solid::CaptionBack, &self.gpu, &mut rpass, std::slice::from_ref(&cap.backing))?;
            rpass.set_scissor_rect(0, 0, self.gpu.config().width, self.gpu.config().height);
        }
        Ok(())
    }

    pub(in crate::ui) fn paint_media_blocks(&mut self, mut rpass: &mut wgpu::RenderPass<'_>, preview_rect: ScreenRect,
                          media_paint_targets: Vec<(usize, ScreenRect)>) -> Result<()> {
        // Media paint: math SVGs and figures share this pass since
        // they both ride FFFC placeholders. Paint after the file
        // preview so the bitmap sits on top of any background
        // tinting, and BEFORE text so the FFFC placeholder glyph
        // (and any default-font visual artefact) gets covered.
        //
        // `rect` here is the row reservation (full preview width by
        // the FFFC line's reserved height) for display math and
        // figures; an inline-math rect is already sized + anchored
        // to the FFFC glyph. The bitmap was sized to natural aspect
        // at rasterise time; centre it inside the rect rather than
        // stretching non-uniformly.
        //
        // Scissor the whole pass to the preview pane: a figure (or a
        // tall display-math block) whose reservation straddles the
        // pane's bottom edge would otherwise paint its lower half
        // straight into the terminal drawer below. The code-block
        // panels solve the same bleed by rect-CLAMPING (a solid quad
        // clamps cleanly); a textured image can't — clamping the dest
        // rect squashes the bitmap — so it gets the same wgpu scissor
        // the PNG canvas path uses, then reset to full-frame after.
        {
            set_scissor(&mut rpass, preview_rect, (self.gpu.config().width, self.gpu.config().height));
        }
        // A formula or a figure the page shows in several places is
        // one texture, and a quad's vertex buffer holds one draw's
        // rectangles, so each picture is one draw of all its places
        // (a draw for each place left only the last of them on the
        // screen, the others empty).
        let surface = (self.gpu.config().width, self.gpu.config().height);
        let mut rects = Vec::new();
        for (block, places) in picture_places(&self.shaped.md().media_blocks, &media_paint_targets, preview_rect) {
            rects.clear();
            // Resolve the kind-specific source quad + the paint
            // size policy. Math SVGs are pre-rasterised at a size
            // that already fits the row reservation (uniform
            // downscale done at rasterise time), so the paint pass
            // just centers them inside the rect; a table cell's rect
            // is smaller by the table's text size, and a pane made
            // narrower leaves a smaller one than the raster's.
            // Figures are
            // cached at natural pixel size and might exceed the
            // row reservation in either dimension. Both are
            // uniform-scaled to fit on the paint side (`fitted`).
            let quad: &mut Quad = match block {
                crate::ui::preview::markdown::MediaBlock::Math { latex, display, .. } => {
                    let Some(q) = self.md_media.math_raster_mut(&(latex.clone(), *display)) else {
                        continue;
                    };
                    let (pw, ph) = q.size_px;
                    rects.extend(places.iter().map(|rect| fitted(rect, pw as f32, ph as f32)));
                    q
                }
                crate::ui::preview::markdown::MediaBlock::Figure { url, .. } => {
                    let Some(entry) = self.figures.get_mut(url) else {
                        continue;
                    };
                    let pw = entry.natural_w_px as f32;
                    let ph = entry.natural_h_px as f32;
                    rects.extend(places.iter().map(|rect| fitted(rect, pw, ph)));
                    &mut entry.quad
                }
                // Tables paint via the extras text path, not the
                // quad pipeline — buffer is built before
                // text.prepare, hosted in `extras`, with TextBounds
                // clipping the overflow to the preview pane and
                // the table scroll shifting the text left for
                // horizontal scroll. Nothing to do in this loop.
                crate::ui::preview::markdown::MediaBlock::Table { .. } => continue,
            };
            quad.render_many(self.gpu.device(), self.gpu.queue(), self.brushes.pipeline(), &mut rpass, &rects, surface)?;
        }
        // Reset scissor so subsequent draws (code panels, strike
        // lines, chrome text) aren't clipped to the preview pane.
        rpass.set_scissor_rect(0, 0, self.gpu.config().width, self.gpu.config().height);
        Ok(())
    }

    pub(in crate::ui) fn paint_code_panels(&mut self, mut rpass: &mut wgpu::RenderPass<'_>, show_md: bool, preview_rect: ScreenRect,
                         md_rect: ScreenRect, preview_scroll_px: f32) -> Result<()> {
        // Markdown code-bg panel — paint the slate quad behind
        // every contiguous code-glyph run the walk tagged with
        // CODE_GLYPH_META. Rects come back in buffer-local coords;
        // we add the markdown pane origin + EXTRA_TOP_PAD_PX (the
        // same headroom the text gets) and subtract the scroll so
        // the panel rides with the text on wheel. Clipped to the
        // preview rect so a code line that's just scrolled past
        // doesn't bleed into the wireframe.
        // Single batched render for both block panels (full pane
        // width) and inline pills (text width + padding). Combined
        // because each `render_many` rewrites its quad's vertex buffer,
        // so two paints with one brush in one pass would leave only the
        // second; one merged Vec sidesteps it.
        if show_md {
            // One rect per fenced block, spanning from the first
            // line's top to the last line's bottom — covers blank
            // lines inside the fence that `code_block_line_rects`
            // skipped, so the panel reads as one continuous strip
            // rather than per-line stripes with gaps.
            let block_rects = self.shaped.md().code_block_rects();
            let inline_rects = self.shaped.md().code_glyph_rects();
            if !block_rects.is_empty() || !inline_rects.is_empty() {
                const PAD_X: f32 = 3.0;
                const PAD_Y: f32 = 1.0;
                let pane_top = preview_rect.y;
                let pane_bot = preview_rect.y + preview_rect.h;
                let pane_left = md_rect.x;
                let pane_right = md_rect.x + md_rect.w;
                let mut batched: Vec<ScreenRect> =
                    Vec::with_capacity(block_rects.len() + inline_rects.len());
                // Block panels first — full pane width per block, no
                // x-padding; the line already covers the gutter.
                for (by, bh) in block_rects {
                    let sy = md_rect.y + crate::ui::render::text::EXTRA_TOP_PAD_PX + by
                        - preview_scroll_px
                        - BLOCK_PAD_Y;
                    let sh = bh + 2.0 * BLOCK_PAD_Y;
                    // Clamp the panel to the preview pane's visible band,
                    // not just cull: a block taller than the pane (a long
                    // HDF5 tree, say) must stop at the drawer top
                    // (`pane_bot`) instead of bleeding down into the
                    // drawer, and at `pane_top` when scrolled up.
                    let top = sy.max(pane_top);
                    let bot = (sy + sh).min(pane_bot);
                    if bot <= top {
                        continue;
                    }
                    batched.push(ScreenRect {
                        x: md_rect.x,
                        y: top,
                        w: md_rect.w,
                        h: bot - top,
                    });
                }
                // Inline pills — text-width + small padding. Skipped
                // for any glyph also tagged CODE_BLOCK_FLAG (the
                // walker filters those out).
                for (bx, by, bw, bh) in inline_rects {
                    let sy = md_rect.y + crate::ui::render::text::EXTRA_TOP_PAD_PX + by
                        - preview_scroll_px
                        - PAD_Y;
                    let sh = bh + 2.0 * PAD_Y;
                    if sy + sh < pane_top || sy > pane_bot {
                        continue;
                    }
                    let raw_x = md_rect.x + bx - PAD_X;
                    let raw_w = bw + 2.0 * PAD_X;
                    let sx = raw_x.max(pane_left);
                    let sw = (raw_x + raw_w).min(pane_right) - sx;
                    if sw <= 0.0 {
                        continue;
                    }
                    batched.push(ScreenRect {
                        x: sx,
                        y: sy,
                        w: sw,
                        h: sh,
                    });
                }
                if !batched.is_empty() {
                    self.brushes.paint(Solid::CodeBg, &self.gpu, &mut rpass, &batched)?;
                }
                self.paint_code_borders(rpass, md_rect, preview_scroll_px, pane_top, pane_bot)?;
            }
        }
        Ok(())
    }

    fn paint_code_borders(
        &mut self,
        mut rpass: &mut wgpu::RenderPass<'_>,
        md_rect: ScreenRect,
        preview_scroll_px: f32,
        pane_top: f32,
        pane_bot: f32,
    ) -> Result<()> {
                // Per-block 1-px border around the slate panel —
                // top / bottom / left / right edges. A different
                // brush from the code background, so a second
                // paint in this pass is fine (the vertex buffer
                // is per brush, not per pass).
                // Inline pills don't get bordered; the visual
                // affordance is only useful at panel scale.
                // Clamped panel rect + whether the real top / bottom edge
                // falls inside the pane. When a panel is clipped at the
                // drawer top (or pane top on scroll), we suppress the edge
                // at the clip line so there's no false border drawn across
                // the drawer boundary.
                let block_panels: Vec<(ScreenRect, bool, bool)> = self
                    .shaped
                    .md()
                    .code_block_rects()
                    .into_iter()
                    .filter_map(|(by, bh)| {
                        let sy = md_rect.y + crate::ui::render::text::EXTRA_TOP_PAD_PX + by
                            - preview_scroll_px
                            - BLOCK_PAD_Y;
                        let sh = bh + 2.0 * BLOCK_PAD_Y;
                        let top = sy.max(pane_top);
                        let bot = (sy + sh).min(pane_bot);
                        if bot <= top {
                            return None;
                        }
                        let top_visible = sy >= pane_top;
                        let bot_visible = sy + sh <= pane_bot;
                        Some((
                            ScreenRect {
                                x: md_rect.x,
                                y: top,
                                w: md_rect.w,
                                h: bot - top,
                            },
                            top_visible,
                            bot_visible,
                        ))
                    })
                    .collect();
                if !block_panels.is_empty() {
                    const BORDER: f32 = 1.0;
                    let mut edges: Vec<ScreenRect> = Vec::with_capacity(block_panels.len() * 4);
                    for (r, top_visible, bot_visible) in &block_panels {
                        // Top edge — only if the real top is in-pane.
                        if *top_visible {
                            edges.push(ScreenRect {
                                x: r.x,
                                y: r.y,
                                w: r.w,
                                h: BORDER,
                            });
                        }
                        // Bottom edge — only if the real bottom is in-pane
                        // (else it'd draw a false line at the drawer top).
                        if *bot_visible {
                            edges.push(ScreenRect {
                                x: r.x,
                                y: r.y + r.h - BORDER,
                                w: r.w,
                                h: BORDER,
                            });
                        }
                        // Left / right edges span the clamped visible
                        // height (corner overlap with top/bottom is the
                        // same colour, so harmless).
                        edges.push(ScreenRect {
                            x: r.x,
                            y: r.y,
                            w: BORDER,
                            h: r.h,
                        });
                        edges.push(ScreenRect {
                            x: r.x + r.w - BORDER,
                            y: r.y,
                            w: BORDER,
                            h: r.h,
                        });
                    }
                    self.brushes.paint(Solid::CodeBorder, &self.gpu, &mut rpass, &edges)?;
                }
        Ok(())
    }

    pub(in crate::ui) fn paint_strike_lines(
        &mut self,
        mut rpass: &mut wgpu::RenderPass<'_>,
        show_md: bool,
        preview_rect: ScreenRect,
        md_rect: ScreenRect,
        preview_scroll_px: f32,
    ) -> Result<()> {
        // Markdown strikethrough — thin horizontal quad at the
        // line's x-height midline for every STRIKE_GLYPH_FLAG run.
        // Replaces the combining-mark fallback that rasterised
        // inconsistently across font picks.
        if show_md {
            let rects = self.shaped.md().strike_glyph_rects();
            if !rects.is_empty() {
                const STRIKE_THICKNESS: f32 = 1.5;
                let pane_top = preview_rect.y;
                let pane_bot = preview_rect.y + preview_rect.h;
                let pane_left = md_rect.x;
                let pane_right = md_rect.x + md_rect.w;
                let mut batched: Vec<ScreenRect> = Vec::with_capacity(rects.len());
                for (bx, by, bw, bh) in rects {
                    // Mid-x-height is ≈ 55% down from line_top for a
                    // single-size run; close enough for the heading
                    // / paragraph mix the preview shows.
                    let line_y = md_rect.y + crate::ui::render::text::EXTRA_TOP_PAD_PX + by
                        - preview_scroll_px
                        + bh * 0.55
                        - STRIKE_THICKNESS * 0.5;
                    if line_y + STRIKE_THICKNESS < pane_top || line_y > pane_bot {
                        continue;
                    }
                    let raw_x = md_rect.x + bx;
                    let sx = raw_x.max(pane_left);
                    let sw = (raw_x + bw).min(pane_right) - sx;
                    if sw <= 0.0 {
                        continue;
                    }
                    batched.push(ScreenRect {
                        x: sx,
                        y: line_y,
                        w: sw,
                        h: STRIKE_THICKNESS,
                    });
                }
                self.brushes.paint(Solid::StrikeLine, &self.gpu, &mut rpass, &batched)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{fitted, picture_places, ScreenRect};
    use crate::ui::preview::markdown::MediaBlock;

    #[test]
    fn a_picture_keeps_its_shape_in_a_place_too_small_for_it() {
        // A formula drawn in a wide pane, painted in one made narrower: the numbers of the case seen.
        let place = |w, h| ScreenRect { x: 10.0, y: 20.0, w, h };
        let got = fitted(&place(235.0, 30.0), 448.0, 30.0);
        assert!((got.w - 235.0).abs() < 0.01 && (got.h - 235.0 * 30.0 / 448.0).abs() < 0.01, "{got:?}");
        assert!(got.x == 10.0 && (got.y - 20.0 - (30.0 - got.h) / 2.0).abs() < 0.01, "in the middle of its place: {got:?}");
        // One that fits is painted at its own size.
        let got = fitted(&place(100.0, 40.0), 60.0, 20.0);
        assert_eq!((got.x, got.y, got.w, got.h), (30.0, 30.0, 60.0, 20.0));
    }

    #[test]
    fn a_picture_shown_in_several_places_is_one_draw_of_them_all() {
        let math = |latex: &str, display| MediaBlock::Math { latex: latex.into(), display, cell: None };
        let figure = |url: &str| MediaBlock::Figure { url: url.into(), alt: String::new() };
        let table = MediaBlock::Table { rendered: String::new(), n_lines: 1, rows: vec![0], line_h_px: 10.0, font_px: 8.0 };
        // A figure and a formula of one name are two pictures, and so are a formula's inline and display forms.
        let blocks = [math("x", false), table, figure("x"), math("x", false), math("x", true), figure("x"), math("x", false)];
        let at = |y: f32| ScreenRect { x: 0.0, y, w: 10.0, h: 10.0 };
        let targets: Vec<_> = (0..blocks.len()).map(|i| (i, at(20.0 * i as f32))).collect();
        let pane = ScreenRect { x: 0.0, y: 0.0, w: 100.0, h: 105.0 };
        let got: Vec<(String, Vec<f32>)> = picture_places(&blocks, &targets, pane)
            .into_iter()
            .map(|(block, places)| (format!("{block:?}").split(' ').next().unwrap().to_owned(), places.iter().map(|r| r.y).collect()))
            .collect();
        let want = [("Math", vec![0.0, 60.0]), ("Figure", vec![40.0, 100.0]), ("Math", vec![80.0])];
        assert_eq!(got, want.map(|(kind, places)| (kind.to_owned(), places)), "the last formula is below the pane");
    }
}
