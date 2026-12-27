//! The markdown pane's per-frame text prepare: the math and table media, then the text layer's `prepare` with the
//! preview, caption, scalebar and table buffers as extra areas.

use crate::ui::*;
use crate::ui::preview::markdown::media::{cell_formula_places, table_places};
use crate::ui::preview::markdown::MediaBlock;

impl State {
    pub(in crate::ui) fn prepare_media(&mut self, show_md: bool, md_rect: ScreenRect, preview_rect: ScreenRect,
                     preview_scroll_px: f32) -> Vec<(usize, ScreenRect)> {
        // A covered pane draws nothing, and its page is laid out as it was last seen (`layout_markdown`): its formulas are
        // asked for at that size, so an uncover finds them drawn.
        let covered = self.preview_covered();
        let md_rect = if covered { self.shaped.rect() } else { md_rect };
        // The overview covers it too, over a pane that keeps its size.
        let covered = covered || self.overview_wanted();
        // Walk the laid-out markdown buffer for FFFC placeholders, zip
        // with the shaped buffer's `media_blocks` by appearance order, and
        // pre-rasterise any math SVGs we have that haven't been
        // rasterised yet at the current pane width. Painting happens
        // inside the rpass; do the side-effecty rasterise here
        // while we have &mut self.
        let mut media_paint_targets: Vec<(usize, ScreenRect)> = if show_md {
            self.collect_media_paint_targets(md_rect, preview_scroll_px)
        } else {
            Vec::new()
        };
        // Build / refresh per-table cosmic-text buffers — must run
        // before the extras are assembled below because the extras
        // borrow each table buffer. When the buffer set already matches
        // the shaped buffer's `media_blocks` it builds nothing; once the
        // set is whole it shapes nothing either (typical steady-state
        // across redraws). It also resets
        // the table scroll to 0 when the page shown is another, so
        // navigating to a different doc starts at scroll-left.
        // A covered preview (a full-height drawer, a maximized pane or the overview) builds nothing but keeps the set it holds, so
        // uncovering it draws the tables as they were, whatever the set's size. Markdown not shown drops the set (kept
        // when within the budget). The frame that first draws an arriving row, and the first that shows the tables
        // after a frame that showed none, shapes no table; the deferral is taken on every frame. Any other frame
        // shapes the table rows the pane shows, no margin, and, when there were none to shape, rows beyond the view
        // for `BACKGROUND_SHAPING`, asking for the next frame while a row is left.
        let defer = self.md_media.take_defer();
        if show_md && !covered {
            let places = table_places(&self.shaped.md().media_blocks, &media_paint_targets);
            self.ensure_table_buffers(defer, &places, preview_rect);
        } else {
            if !show_md {
                self.md_media.clear_tables();
            }
            self.md_media.defer_next();
        }
        // Clamp the shared horizontal scroll so the user can't walk
        // past the right edge of the widest table on the current doc.
        // Uses the widest natural width across all tables — single
        // scroll var means the clamp has to cover them all (the
        // narrower tables just go past their own right edge into
        // empty space, which TextBounds clips invisibly).
        let widest_table_w = self
            .md_media
            .tables()
            .iter()
            .map(|e| e.natural_w_px)
            .fold(0.0_f32, f32::max);
        let table_max_scroll = (widest_table_w - md_rect.w).max(0.0);
        self.md_media.clamp_table_scroll(table_max_scroll);
        let body_em_px = self.shaped.md().body_em().max(1.0);
        let generation = self.preview_source.generation();
        let mut wanted = Vec::new();
        // The formulas of the page's cells are asked for with the others, in view or not, each at the size it has in the
        // page's text (a formula has one raster, whatever holds it, so a cell's is that one scaled down at the paint).
        let in_cells = self.shaped.md().media_blocks.iter().enumerate().filter_map(|(index, block)| match block {
            MediaBlock::Math { cell: Some(cell), .. } => Some((index, cell.in_text())),
            _ => None,
        });
        for (block_idx, rect) in media_paint_targets.iter().copied().chain(in_cells) {
            let Some(block) = self.shaped.md().media_blocks.get(block_idx) else {
                continue;
            };
            let MediaBlock::Math { latex, display, .. } = block else {
                continue;
            };
            let key = (latex.clone(), *display);
            let Some(entry) = self.md_media.math(&key) else {
                continue;
            };
            // Natural pixel size, derived from the SVG's ex-unit
            // dimensions and the body font. Clamped to the row
            // reservation so a malformed `<svg>` tag (or an
            // exceptionally tall `aligned` block) can't overflow the
            // letterbox and trample neighbouring paragraphs. The fit-
            // scale used to happen inside the draw; doing
            // it here lets short equations rasterise at their actual
            // size (e.g. ~3ex tall) instead of being stretched to fill
            // the slab.
            let size = match (entry.width_ex, entry.height_ex) {
                (Some(w_ex), Some(h_ex)) => {
                    let nat_w = (w_ex * MATHJAX_EX_FACTOR * body_em_px).max(1.0);
                    let nat_h = (h_ex * MATHJAX_EX_FACTOR * body_em_px).max(1.0);
                    math_raster_size(nat_w, nat_h, rect.w.min(md_rect.w), rect.h)
                }
                // Pre-fix fallback: no parsed dims, letterbox into
                // the row reservation. Should be rare — the SVG's
                // root tag is well-formed in every observed case.
                _ => ((rect.w.min(md_rect.w) as u32).max(1), (rect.h as u32).max(1)),
            };
            if entry.wants_raster(generation, size) {
                wanted.push((key, size));
            }
        }
        // A formula shown as its source whose SVG has come since, or could not be drawn before, has no place on the page
        // yet: it is asked for at its own size, within the pane, and takes one once it is drawn.
        for key in &self.shaped.md().undrawn_math {
            let Some(entry) = self.md_media.math(key) else {
                continue;
            };
            let natural = |ex: Option<f32>| ex.map_or(body_em_px, |ex| (ex * MATHJAX_EX_FACTOR * body_em_px).max(1.0));
            let size = math_raster_size(natural(entry.width_ex), natural(entry.height_ex), md_rect.w, md_rect.h);
            if entry.wants_raster(generation, size) {
                wanted.push((key.clone(), size));
            }
        }
        // The worker draws them, one child for the frame's batch (`MarkdownMedia::request_rasters`).
        self.md_media.request_rasters(&mut self.svg_draws, generation, wanted);
        if self.md_media.wants_reflow() {
            // The worker did not take them: the next frame shows their source.
            self.pacer.mark_dirty();
        }
        if covered {
            return Vec::new();
        }
        if show_md {
            let blocks = &self.shaped.md().media_blocks;
            let places = table_places(blocks, &media_paint_targets);
            media_paint_targets.extend(cell_formula_places(blocks, self.md_media.tables(), &places, preview_rect, self.md_media.table_scroll_px()));
        }
        media_paint_targets
    }

    #[allow(clippy::too_many_lines, reason = "prepares the preview text, laying out each block kind in turn; predates the 100-line limit")]
    pub(in crate::ui) fn prepare_preview_text(
        &mut self,
        lines: Vec<crate::ui::render::text::Line>,
        media_paint_targets: Vec<(usize, ScreenRect)>,
        preview_rect: ScreenRect,
        image_rect: ScreenRect,
        png_rect: Option<ScreenRect>,
        md_rect: ScreenRect,
        preview_scroll_px: f32,
        show_md: bool,
        show_edit: bool,
        show_fatal: bool,
        caption_draw: &Option<crate::ui::preview::image::overlay::CaptionDraw>,
    ) -> Result<(Option<crate::ui::preview::image::overlay::ScalebarDraw>, Vec<(usize, ScreenRect)>)> {
        // ADR 0034: compute the scalebar geometry + shape its label BEFORE the
        // `extras` borrows and `text.prepare` — the label is pushed as an
        // ExtraArea below, and the bar rects are drawn inside the pass. `&mut
        // self` here (font_system + scalebar_label); done before the shared
        // buffer borrows the `extras` Vec takes.
        // `image_rect`, not `preview_rect`: the bar belongs to the figure, so
        // when a caption reserves the bottom band the bar rides above it with
        // no inset arithmetic of its own.
        let scalebar_draw = self.build_scalebar(png_rect, image_rect);

        // The preview text is laid out at its own line pitch, so the cell-grid
        // bottom rarely lands on a line boundary; clip at the last whole line.
        let whole_line_clip = |p: &MarkdownPreview, r: ScreenRect, scroll_px: f32| p.clip_bottom(r, scroll_px);
        let md_clip_bottom = whole_line_clip(self.shaped.md(), md_rect, preview_scroll_px);
        let mut extras: Vec<crate::ui::render::text::ExtraArea> = Vec::new();
        if let (Some(sb), Some(lbl)) = (scalebar_draw.as_ref(), self.overlays.scalebar_label()) {
            extras.push(crate::ui::render::text::ExtraArea {
                buffer: &lbl.buffer,
                x: sb.label_x,
                y: sb.label_y,
                right: image_rect.x + image_rect.w,
                bottom: image_rect.y + image_rect.h,
                clip_left: Some(image_rect.x),
                clip_top: Some(image_rect.y),
                // Near-white on the dark backing box drawn under it.
                color: (245, 245, 245),
                scroll_y_px: 0.0,
            });
        }
        if let (Some(cap), Some(lbl)) = (caption_draw.as_ref(), self.overlays.caption_label()) {
            extras.push(crate::ui::render::text::ExtraArea {
                buffer: &lbl.buffer,
                x: cap.text_x,
                y: cap.text_y,
                right: cap.backing.x + cap.backing.w,
                // `clip_bottom` (not the backing's edge) so a caption longer
                // than CAPTION_MAX_LINES is cut at the band's text area instead
                // of bleeding into the padding.
                bottom: cap.clip_bottom,
                clip_left: Some(cap.backing.x),
                clip_top: Some(cap.backing.y),
                color: (232, 232, 232),
                scroll_y_px: 0.0,
            });
        }
        if show_md {
            extras.push(crate::ui::render::text::ExtraArea {
                buffer: &self.shaped.md().buffer,
                x: md_rect.x,
                y: md_rect.y,
                right: md_rect.x + md_rect.w,
                bottom: md_clip_bottom,
                clip_left: None,
                clip_top: None,
                color: (220, 220, 220),
                scroll_y_px: preview_scroll_px,
            });
        }
        if show_edit {
            if let Some(pe) = self.editor.shaped() {
                extras.push(crate::ui::render::text::ExtraArea {
                    buffer: &pe.buffer,
                    x: preview_rect.x,
                    y: preview_rect.y,
                    right: preview_rect.x + preview_rect.w,
                    bottom: whole_line_clip(pe, preview_rect, preview_scroll_px),
                    clip_left: None,
                    clip_top: None,
                    // Warm gold tint so the user sees at a glance that
                    // this is editable, not the read-only annotation.
                    color: crate::ui::render::brushes::EDIT_TEXT_RGB,
                    scroll_y_px: preview_scroll_px,
                });
            }
        }
        // ADR 0030 §2: protocol-mismatch overlay, reusing the help overlay's
        // paint path but with a warm red tint so it reads as an error, not a
        // cheat sheet. Trumps everything (highest priority in the cascade).
        if show_fatal {
            if let Some(pf) = self.shaped.fatal() {
                extras.push(crate::ui::render::text::ExtraArea {
                    buffer: &pf.buffer,
                    x: preview_rect.x,
                    y: preview_rect.y,
                    right: preview_rect.x + preview_rect.w,
                    bottom: whole_line_clip(pf, preview_rect, 0.0),
                    clip_left: None,
                    clip_top: None,
                    color: (240, 160, 150),
                    scroll_y_px: 0.0,
                });
            }
        }
        // Per-table extras — one ExtraArea per MediaBlock::Table, hosted
        // at the FFFC's screen rect with a left-shift of
        // the table scroll so the user can drag the table
        // horizontally. TextBounds at preview-pane edges clip the
        // overflow glyph-by-glyph — no wgpu scissor needed.
        //
        // Each table's place is paired with its buffer by its index among the
        // page's tables (`table_places`), the pairing `ensure_table_buffers`
        // shapes by.
        if show_md && !self.md_media.tables().is_empty() {
            for (table_idx, rect) in table_places(&self.shaped.md().media_blocks, &media_paint_targets) {
                // Cull tables fully scrolled off the vertical viewport
                // — TextBounds would catch them anyway but the cheap
                // skip saves a glyphon TextArea entry — and one with a
                // row in view not yet shaped, whose place stays empty.
                // The buffer starts at the first row in view, so it is
                // drawn from that row's top.
                let Some(entry) = self.md_media.tables().get(table_idx) else {
                    continue;
                };
                let Some(top) = entry.drawn_top(rect.y, &entry.rows_in(rect, preview_rect)) else {
                    continue;
                };
                // `x` rides the shared horizontal scroll; `y` plants
                // the first row drawn exactly where that row of the
                // table sits below the FFFC's screen y. The ExtraArea
                // pipeline adds EXTRA_TOP_PAD_PX to the y, so we
                // subtract it back here.
                let table_x = rect.x - self.md_media.table_scroll_px();
                let table_y = top - crate::ui::render::text::EXTRA_TOP_PAD_PX;
                extras.push(crate::ui::render::text::ExtraArea {
                    buffer: &entry.buffer,
                    x: table_x,
                    y: table_y,
                    // Bounds clip to the preview pane in BOTH axes so
                    // the table's natural-width overflow gets glyph-
                    // clipped at the pane right edge, and vertical
                    // scroll past the pane edges is invisible. The bottom
                    // stops at the last whole row.
                    right: preview_rect.x + preview_rect.w,
                    bottom: whole_row_bottom(
                        rect.y,
                        entry.buffer.metrics().line_height,
                        preview_rect.y + preview_rect.h,
                    ),
                    // Pin the bounds.left to the pane edge — the
                    // glyph origin (`x`) is shifted into negative
                    // territory by the table scroll and would
                    // otherwise let bounds.left follow it off-pane.
                    clip_left: Some(preview_rect.x),
                    clip_top: Some(preview_rect.y),
                    color: (220, 220, 220),
                    scroll_y_px: 0.0,
                });
            }
        }

        extras.extend(self.chat.areas());
        extras.extend(self.widgets.areas());
        self.canvas.prepare_text(&self.gpu, &lines, &extras)?;
        Ok((scalebar_draw, media_paint_targets))
    }
}

/// The largest size of the formula's aspect that fits `max_w` x `max_h`, never
/// enlarged past natural, each side at least 1. No scale floor, so a very wide
/// formula can never exceed the pane.
fn math_raster_size(nat_w: f32, nat_h: f32, max_w: f32, max_h: f32) -> (u32, u32) {
    let nat_w = nat_w.max(1.0);
    let nat_h = nat_h.max(1.0);
    let s = (max_w.max(1.0) / nat_w).min(max_h.max(1.0) / nat_h).min(1.0);
    let w = ((nat_w * s).floor().max(1.0) as u32).min(max_w.max(1.0) as u32);
    let h = ((nat_h * s).ceil().max(1.0) as u32).min(max_h.max(1.0) as u32);
    (w, h)
}

#[cfg(test)]
mod math_raster_tests {
    use super::math_raster_size;

    #[test]
    fn a_formula_wider_than_the_pane_rasterizes_at_the_pane_width() {
        let (w, h) = math_raster_size(100_748.0, 40.0, 1200.0, 400.0);
        assert!(w <= 1200 && w > 1000, "w={w}");
        assert!(h >= 1, "h={h}");
        assert_eq!(math_raster_size(300.0, 40.0, 1200.0, 400.0), (300, 40));
        let (w, h) = math_raster_size(1e9, 1.0, 1200.0, 400.0);
        assert!(w <= 1200 && h <= 1 && h >= 1, "{w}x{h}");
    }
}
