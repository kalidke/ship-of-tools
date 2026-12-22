//! The render pass's pane and chrome draws: the monitor chart, the REPL figures, the selection, the brand,
//! the chrome text and the nav-spill overlay.

use super::*;
use crate::ui::render::brushes::Solid;
use crate::ui::render::scissor::{scissor_px, set_scissor};
use crate::ui::drawer::repl::presentation::ReplImagePainter;

struct ReplQuadPainter<'a, 'pass> {
    queue: &'a wgpu::Queue,
    pipeline: &'a QuadPipeline,
    pass: &'a mut wgpu::RenderPass<'pass>,
}

impl ReplImagePainter<Quad> for ReplQuadPainter<'_, '_> {
    fn scissor(&mut self, x: u32, y: u32, width: u32, height: u32) {
        self.pass.set_scissor_rect(x, y, width, height);
    }

    fn image(&mut self, image: &Quad, rect: ScreenRect, surface: (u32, u32)) -> Result<()> {
        image.render(self.queue, self.pipeline, self.pass, rect, surface)
    }
}

impl State {
    pub(in crate::ui) fn paint_cell_backs(
        &mut self,
        mut rpass: &mut wgpu::RenderPass<'_>,
        cell_backs: &crate::ui::render::brushes::CellBacks,
    ) -> Result<()> {
        // Cell backgrounds (a terminal's colours and inverse cells, a
        // chrome span's bg) — first in the pass, so every figure, selection
        // and glyph in the same cells draws on top.
        self.brushes.paint_backs(&self.gpu, &mut rpass, cell_backs)
    }

    pub(in crate::ui) fn paint_monitor_chart(&self, mut rpass: &mut wgpu::RenderPass<'_>) -> Result<()> {
        // Ctrl+M monitor chart: paint the rasterised SVG quad over the
        // drawer rect (ADR 0020), reusing the same resvg→wgpu-quad path as
        // the math SVG above.
        if self.layout_help.drawer() == DrawerContent::Monitor {
            if let Some(q) = self.monitor.quad() {
                q.render(
                    self.gpu.queue(),
                    self.brushes.pipeline(),
                    &mut rpass,
                    self.monitor.rect(),
                    (self.gpu.config().width, self.gpu.config().height),
                )?;
            }
        }
        Ok(())
    }

    pub(in crate::ui) fn paint_repl_figures(&self, rpass: &mut wgpu::RenderPass<'_>) -> Result<()> {
        let mut painter = ReplQuadPainter { queue: self.gpu.queue(), pipeline: self.brushes.pipeline(), pass: rpass };
        self.repl_presentation.paint(
            self.layout_help.drawer() == DrawerContent::Repl, self.canvas.cell_w(), self.canvas.cell_h(),
            (self.gpu.config().width, self.gpu.config().height), &mut painter,
        )
    }

    /// The Chat drawer's thumbnails: each held picture's texture in the rectangles of its tiles, clipped to the drawer's body, after
    /// the cell backgrounds (which hold the tiles' boxes) and before the text. A picture is one `render_many`, since a
    /// quad's vertex buffer holds one draw's rectangles.
    pub(in crate::ui) fn paint_chat_thumbs(&mut self, rpass: &mut wgpu::RenderPass<'_>) -> Result<()> {
        let (device, queue, pipeline) = (self.gpu.device(), self.gpu.queue(), self.brushes.pipeline());
        let surface = (self.gpu.config().width, self.gpu.config().height);
        let make = |image: &image::RgbaImage| Quad::from_rgba8(device, queue, pipeline, image.as_raw(), image.width(), image.height()).ok();
        let result = self.chat.paint_thumbs(make, |quad, body, rects| {
            // An empty scissor draws nothing: a body wholly off the surface is skipped.
            if scissor_px(body, surface).is_none() {
                return Ok(());
            }
            set_scissor(rpass, body, surface);
            quad.render_many(device, queue, pipeline, rpass, rects, surface)
        });
        rpass.set_scissor_rect(0, 0, surface.0, surface.1);
        result
    }

    pub(in crate::ui) fn paint_text_selections(
        &mut self,
        mut rpass: &mut wgpu::RenderPass<'_>,
        llm_selection: Option<((u16, u16), (u16, u16))>,
        show_md: bool,
        show_png: bool,
        edit_bands: Vec<ScreenRect>,
        edit_bar: Option<ScreenRect>,
    ) -> Result<()> {
        // LLM-pane selection highlight — render a pastel-yellow rect
        // for each row of the selection before text.render so glyphs
        // sit on top. Per-row geometry: the first and last rows may
        // be partial (start_col..pane_cols and 0..=end_col); middle
        // rows are full-width.
        let mut row_rects = if show_md && !self.preview_covered() { self.shaped.selection_rects() } else { Vec::new() };
        // The words selected on a PDF page are marked in the same brush and batch.
        if show_png {
            row_rects.extend(self.pdf_select.bands());
        }
        if let Some(sel) = llm_selection {
            let (a, b) = sel;
            let (start, end) = if a <= b { (a, b) } else { (b, a) };
            let (sr, sc) = start;
            let (er, ec) = end;
            let pane = self.pane_rects.llm;
            if pane.width > 0 && pane.height > 0 {
                let origin_x = self.canvas.origin_x() + pane.x as f32 * self.canvas.cell_w();
                let origin_y = self.canvas.origin_y() + pane.y as f32 * self.canvas.cell_h();
                let max_row = pane.height.saturating_sub(1);
                let max_col = pane.width.saturating_sub(1);
                let sr = sr.min(max_row);
                let er = er.min(max_row);
                let sc = sc.min(max_col);
                let ec = ec.min(max_col);
                // Batched: a per-row `render()` loop rewrites the same
                // vbuf inside one render pass, so only the LAST row's
                // highlight ever reached the GPU — a multiline drag
                // looked like single-line selection (the copy walked
                // the real range all along). Same fix as the markdown
                // code-bg panels.
                for row in sr..=er {
                    let cs = if row == sr { sc } else { 0 };
                    let ce = if row == er { ec } else { max_col };
                    if ce < cs {
                        continue;
                    }
                    let span = (ce - cs + 1) as f32;
                    row_rects.push(ScreenRect {
                        x: origin_x + cs as f32 * self.canvas.cell_w(),
                        y: origin_y + row as f32 * self.canvas.cell_h(),
                        w: span * self.canvas.cell_w(),
                        h: self.canvas.cell_h(),
                    });
                }
            }
        }
        if !row_rects.is_empty() {
            self.brushes.paint(Solid::SelectionBg, &self.gpu, &mut rpass, &row_rects)?;
        }
        // The editor's selection is bands of its own, under the glyphs and never part of the text (so it cannot move
        // a wrap or color a letter), and its cursor a bar over them.
        for (brush, rects) in crate::ui::preview::editor::rows::edit_paints(edit_bands, edit_bar) {
            if !rects.is_empty() {
                self.brushes.paint(brush, &self.gpu, &mut rpass, &rects)?;
            }
        }
        Ok(())
    }

    pub(in crate::ui) fn paint_brand(&mut self, mut rpass: &mut wgpu::RenderPass<'_>, strip_logo_rects: Vec<ScreenRect>) -> Result<()> {
        // Brand chrome: the dark logo at each ship's bow in the strip, plus
        // the wordmark at the top-right of the nav pane. Drawn just before
        // the text layer so any glyphs (e.g. the nav title) stay legible on
        // top. Cosmetic — each is skipped when its quad failed to decode
        // (field is None).
        //
        // Bow wheels via render_many, NOT a render() loop: render()
        // rewrites the quad's vbuf at offset 0, so a per-rect loop in one
        // pass leaves only the LAST rect on the GPU (see Quad::render_many's
        // own docstring) — that bug showed exactly one logo at the right end.
        if !strip_logo_rects.is_empty() {
            let wheel_angle = self.strip_motion.wheel_angle();
            self.brushes.paint_logos(&self.gpu, &mut rpass, &strip_logo_rects, wheel_angle)?;
        }
        // Wordmark — the nav pane's FIRST row, left-aligned (decided
        // 2026-09-06). The tree body starts on the row below (`nav_rect` in
        // the draw closure is carved by the same wordmark presence),
        // so nothing is ever drawn under it. One row tall; width follows the
        // PNG's aspect, clamped to the pane's width minus a cell each side.
        if let Some((nw, nh)) = self.brushes.wordmark_size() {
            let nav = self.pane_rects.nav;
            let nav_x = self.canvas.origin_x() + nav.x as f32 * self.canvas.cell_w();
            let nav_y = self.canvas.origin_y() + nav.y as f32 * self.canvas.cell_h();
            let nav_w = nav.width as f32 * self.canvas.cell_w();
            let mut wm_h = self.canvas.cell_h();
            let mut wm_w = wm_h * (nw as f32 / nh.max(1) as f32);
            let max_w = (nav_w - 2.0 * self.canvas.cell_w()).max(1.0);
            if wm_w > max_w {
                wm_w = max_w;
                wm_h = wm_w * (nh as f32 / nw.max(1) as f32);
            }
            self.brushes.paint_wordmark(
                &self.gpu,
                &mut rpass,
                ScreenRect {
                    x: nav_x + self.canvas.cell_w(),
                    y: nav_y + (self.canvas.cell_h() - wm_h) * 0.5,
                    w: wm_w,
                    h: wm_h,
                },
            )?;
        }
        Ok(())
    }

    pub(in crate::ui) fn paint_chrome_text(
        &mut self,
        mut rpass: &mut wgpu::RenderPass<'_>,
        border_rects_by_color: HashMap<(u8, u8, u8), Vec<ScreenRect>>,
    ) -> Result<()> {
        // Pane-border quads — one batched render per colour, drawn just
        // before text.render so glyphs stay legible on top. The rects come
        // from chrome::project_border_quads (arm-from-centre, gap-free
        // tiling) computed above with the same origin/scale as the chrome
        // text. Each colour has its own brush, built before the pass.
        if !border_rects_by_color.is_empty() {
            self.brushes.paint_borders(&self.gpu, &mut rpass, &border_rects_by_color)?;
        }

        self.canvas.render_text(&mut rpass)?;
        Ok(())
    }

    pub(in crate::ui) fn paint_overlays(
        &mut self,
        mut rpass: &mut wgpu::RenderPass<'_>,
        help_overlay_rect: Option<ScreenRect>,
        dialog_rect: Option<ScreenRect>,
        overlay_lines: Vec<crate::ui::render::text::Line>,
    ) -> Result<()> {
        // Nav-spill overlay, close dialog and help peek — the ONLY draws
        // above the main text pass. (A web view's rectangle, which is the system's, is above all of these, so what would
        // draw over a page hides it instead, or is not drawn: `place_pane_page`, `prepare_overlays`.)
        // Backing strips first (opaque surface navy, one cell row
        // tall, from the nav left edge across the border cell to the
        // spilled text's end + 1 cell pad), then the overlay glyphs on
        // top via the overlay text layer. Draw order inside the pass
        // is the z-order: these cover preview images AND main-pass
        // glyphs, which is exactly what "floating over the preview"
        // means. Full-surface scissor — the segments were reach-capped
        // at collection time. The close dialog's panel takes the same
        // backing in the same batch: one quad, one `render_many`.
        let strip_rects: Vec<ScreenRect> = self
            .nav_spill
            .segments()
            .iter()
            .map(|seg| ScreenRect {
                x: self.canvas.origin_x() + seg.x as f32 * self.canvas.cell_w(),
                y: self.canvas.origin_y() + seg.row as f32 * self.canvas.cell_h(),
                w: (seg.width_cells + 1) as f32 * self.canvas.cell_w(),
                h: self.canvas.cell_h(),
            })
            .chain(dialog_rect)
            .collect();
        if !strip_rects.is_empty() {
            rpass.set_scissor_rect(0, 0, self.gpu.config().width, self.gpu.config().height);
            self.brushes.paint(Solid::OverlayBack, &self.gpu, &mut rpass, &strip_rects)?;
        }
        if let (Some(rect), true) = (help_overlay_rect, self.brushes.has_help_back()) {
            rpass.set_scissor_rect(0, 0, self.gpu.config().width, self.gpu.config().height);
            self.brushes.paint_help_back(&self.gpu, &mut rpass, rect)?;
        }
        if !overlay_lines.is_empty() {
            rpass.set_scissor_rect(0, 0, self.gpu.config().width, self.gpu.config().height);
            self.canvas.render_overlay(&mut rpass)?;
        }
        Ok(())
    }
}
