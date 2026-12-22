//! The markdown pane's media: math and table caches, the lazy math.render and markdown.tokenize requests,
//! and the placeholder-to-rect pass that places each formula, figure and table.

use crate::ui::*;
use crate::ui::preview::markdown::CellMath;

/// One per-table cosmic-text buffer hosted as an ExtraArea. `rendered`
/// is the source text the buffer was last built from; on every redraw
/// we compare it against the matching MediaBlock::Table so navigating
/// to a doc with the same table count but different content still
/// rebuilds. `natural_w_px` is the widest line, used by
/// the scroll clamp to keep the user from scrolling past the table's
/// right edge.
pub(in crate::ui) struct TableBufferEntry {
    rendered: String,
    /// The metrics it was shaped at: a text-scale change shapes again.
    font_px: f32,
    line_h_px: f32,
    /// Every row of the table, each shaped at most once: by the first frame not deferred whose pane shows it
    /// (`MarkdownMedia::show_rows`), or before that by a frame that shapes rows beyond the view
    /// (`MarkdownMedia::shape_beyond`); the buffer starts at the first row in view, so it draws from there.
    pub(in crate::ui) buffer: cosmic_text::Buffer,
    /// Before shaping, the widest line's characters at the monospace face's advance; after, never less than that, so
    /// shaping a table never lowers the scroll clamp.
    pub(in crate::ui) natural_w_px: f32,
}

impl TableBufferEntry {
    /// Whether this buffer was built from `source` at these metrics, the whole of what its shaping depends on (its
    /// width is fixed and its color is applied at the draw).
    pub(super) fn built_from(&self, source: &str, font_px: f32, line_h_px: f32) -> bool {
        self.rendered == source && self.sized(font_px, line_h_px)
    }

    /// Whether it was built at these metrics.
    pub(super) fn sized(&self, font_px: f32, line_h_px: f32) -> bool { self.font_px == font_px && self.line_h_px == line_h_px }

    pub(super) fn same_size(&self, other: &Self) -> bool { self.sized(other.font_px, other.line_h_px) }

    /// The sideways scroll at which the text `again` of this table shows at the left edge what this one does at `scroll`:
    /// the same character of the same column, though the columns left of it have become wider or narrower.
    pub(super) fn same_left(&self, again: &str, scroll: f32) -> f32 {
        let border = |text: &str| text.lines().next().unwrap_or_default().to_owned();
        // Where each column begins: at its left border, in characters.
        let columns = |border: &str| border.chars().enumerate().filter(|(_, c)| matches!(c, '┌' | '┬')).map(|(at, _)| at as f32).collect::<Vec<_>>();
        let (old, new) = (border(&self.rendered), border(again));
        let (from, to) = (columns(&old), columns(&new));
        let advance = self.natural_w_px / old.chars().count().max(1) as f32;
        let at = scroll / advance;
        match from.partition_point(|begin| *begin <= at).checked_sub(1) {
            Some(column) if at.is_finite() && from.len() == to.len() => (to[column] + at - from[column]) * advance,
            _ => scroll,
        }
    }

    /// What a kept buffer is charged: the bytes of its rendered table text, shaped or not.
    pub(super) fn charge(&self) -> usize { self.rendered.len() }

    /// The rows of the table placed at `rect` that `pane` shows: from the first whose foot is below the pane's top
    /// to the last that ends at the bottom of the last whole row the pane holds, the draw's clip.
    pub(in crate::ui) fn rows_in(&self, rect: ScreenRect, pane: ScreenRect) -> std::ops::Range<usize> {
        let pitch = self.line_h_px;
        if pitch <= 0.0 {
            return 0..0;
        }
        let bottom = whole_row_bottom(rect.y, pitch, pane.y + pane.h);
        let first = ((pane.y - rect.y) / pitch).floor().max(0.0) as usize;
        let end = (((bottom - rect.y) / pitch).round().max(0.0) as usize).min(self.buffer.lines.len());
        first.min(end)..end
    }

    /// Starts the buffer at the first of `rows` and, when `shape`, shapes each of them not shaped yet; how many it
    /// shaped.
    pub(super) fn show(&mut self, font_system: &mut cosmic_text::FontSystem, rows: std::ops::Range<usize>, shape: bool) -> usize {
        if rows.is_empty() {
            return 0;
        }
        self.buffer.set_scroll(cosmic_text::Scroll::new(rows.start, 0.0, 0.0));
        rows.filter(|row| shape && self.shape_row(font_system, *row)).count()
    }

    /// Shapes `row` at its natural width with no wrap, so it is one drawn row, unless it is shaped; whether it was now.
    pub(super) fn shape_row(&mut self, font_system: &mut cosmic_text::FontSystem, row: usize) -> bool {
        if !self.buffer.lines.get(row).is_some_and(|line| line.layout_opt().is_none()) {
            return false;
        }
        let widths = self.buffer.line_layout(font_system, row).into_iter().flatten().map(|layout| layout.w);
        self.natural_w_px = widths.fold(self.natural_w_px, f32::max);
        true
    }

    /// Each row not shaped yet, with its distance from `pane` when the table is placed at `rect` (with no place, the
    /// farthest).
    pub(super) fn unshaped(&self, rect: Option<ScreenRect>, pane: ScreenRect) -> impl Iterator<Item = (f32, usize)> + '_ {
        let pitch = self.line_h_px;
        self.buffer.lines.iter().enumerate().filter(|(_, line)| line.layout_opt().is_none()).map(move |(row, _)| {
            let top = rect.map_or(f32::INFINITY, |rect| rect.y + row as f32 * pitch);
            ((pane.y - (top + pitch)).max(top - (pane.y + pane.h)).max(0.0), row)
        })
    }

    pub(super) fn rows_shaped(&self, rows: &std::ops::Range<usize>) -> bool {
        self.buffer.lines.get(rows.clone()).is_some_and(|lines| lines.iter().all(|line| line.layout_opt().is_some()))
    }

    /// Where the buffer is drawn from to show `rows` of the table placed at `top`: their first row's top, when the
    /// buffer starts at it and that row is shaped; else `None`, and the place stays empty this frame. The drawing
    /// yields the rows from there up to the first not shaped, which only a deferred frame leaves in view (an uncover
    /// that shows more rows than were shaped draws those it has, and the next frame the rest).
    pub(in crate::ui) fn drawn_top(&self, top: f32, rows: &std::ops::Range<usize>) -> Option<f32> {
        (!rows.is_empty() && self.buffer.scroll().line == rows.start && self.rows_shaped(&(rows.start..rows.start + 1)))
            .then(|| top + rows.start as f32 * self.line_h_px)
    }

    /// Where a formula of a cell is painted in the table placed at `rect` and scrolled sideways by `scroll`: over the
    /// spaces its cell reserves, on the baseline of its row's text, inside its row. `None` while no line of its row is
    /// drawn, the line of its text is below the last one drawn (the formula would hang below the table) or that line is
    /// not shaped.
    fn formula_place(&self, cell: &CellMath, rect: ScreenRect, pane: ScreenRect, scroll: f32) -> Option<ScreenRect> {
        let (pitch, drawn) = (self.line_h_px, self.rows_in(rect, pane));
        let row = cell.line - cell.lines / 2;
        if self.drawn_top(rect.y, &drawn).is_none() || cell.line >= drawn.end || row + cell.lines <= drawn.start {
            return None;
        }
        let line = self.buffer.lines.get(cell.line)?;
        let layout = line.layout_opt().as_ref()?.first()?;
        let byte = |col: usize| line.text().char_indices().nth(col).map(|(at, _)| at);
        let reserved = byte(cell.col)?..byte(cell.col + cell.cols)?;
        // The leftmost of its spaces, whichever way the row's text runs.
        let left = layout.glyphs.iter().filter(|g| reserved.contains(&g.start)).map(|g| g.x).reduce(f32::min)?;
        // The baseline as cosmic-text's `LayoutRun` has it: the line's ascent and descent centered in its height.
        let baseline = rect.y + cell.line as f32 * pitch + (pitch - layout.max_ascent - layout.max_descent) / 2.0 + layout.max_ascent;
        let top = rect.y + row as f32 * pitch;
        let y = (baseline + cell.drop - cell.h).min(top + cell.lines as f32 * pitch - cell.h).max(top);
        Some(ScreenRect { x: rect.x - scroll + left, y, w: cell.w, h: cell.h })
    }
}

/// Each formula of the table cells `pane` shows, by block, with where it is painted: `places` are the tables' (their
/// index among the page's and their rects), `tables` their buffers.
pub(in crate::ui) fn cell_formula_places(
    blocks: &[crate::ui::preview::markdown::MediaBlock],
    tables: &[TableBufferEntry],
    places: &[(usize, ScreenRect)],
    pane: ScreenRect,
    scroll: f32,
) -> Vec<(usize, ScreenRect)> {
    use crate::ui::preview::markdown::MediaBlock;
    let mut seen = 0;
    let mut out = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        match block {
            MediaBlock::Table { .. } => seen += 1,
            MediaBlock::Math { cell: Some(cell), .. } => {
                let place = places.iter().find(|(table, _)| table + 1 == seen).and_then(|(table, rect)| {
                    tables.get(*table)?.formula_place(cell, *rect, pane, scroll)
                });
                out.extend(place.map(|place| (index, place)));
            }
            _ => {}
        }
    }
    out
}

/// An entry that holds `rendered` and no shaped text, for the tests of what a kept set is charged.
#[cfg(test)]
pub(super) fn unshaped(rendered: String, font_px: f32, line_h_px: f32) -> TableBufferEntry {
    let buffer = cosmic_text::Buffer::new_empty(cosmic_text::Metrics::new(font_px, line_h_px));
    TableBufferEntry { rendered, font_px, line_h_px, buffer, natural_w_px: 0.0 }
}

/// One table's entry, its rows not shaped: its natural width is its widest line's characters at the monospace face's advance,
/// so the scroll clamp is known before any table is shaped.
pub(in crate::ui) fn table_entry(
    font_system: &mut cosmic_text::FontSystem,
    rendered: String,
    font_px: f32,
    line_h_px: f32,
) -> TableBufferEntry {
    let metrics = cosmic_text::Metrics::new(font_px, line_h_px);
    let advance = crate::ui::render::text::monospace_advance(font_system, metrics).unwrap_or(0.0);
    let widest = rendered.lines().map(|line| line.chars().count()).max().unwrap_or(0);
    let mut buffer = cosmic_text::Buffer::new_empty(metrics);
    buffer.set_wrap(font_system, cosmic_text::Wrap::None);
    // No height: with one, the drawing would stop inside a table taller than it.
    buffer.set_size(font_system, Some(10_000.0), None);
    let attrs = cosmic_text::Attrs::new().family(cosmic_text::Family::Monospace).metrics(metrics);
    crate::ui::render::text::replace_buffer_lines(&mut buffer, 0..0, rendered.lines(), attrs);
    TableBufferEntry { rendered, font_px, line_h_px, buffer, natural_w_px: widest as f32 * advance }
}

/// One table's entry, shaped.
#[cfg(test)]
pub(in crate::ui) fn table_buffer(
    font_system: &mut cosmic_text::FontSystem,
    rendered: String,
    font_px: f32,
    line_h_px: f32,
) -> TableBufferEntry {
    let mut entry = table_entry(font_system, rendered, font_px, line_h_px);
    let rows = entry.buffer.lines.len();
    entry.show(font_system, 0..rows, true);
    entry
}

/// Each table's place among `targets` (a frame's media rects, by block), as its index among the page's tables.
pub(in crate::ui) fn table_places(
    blocks: &[crate::ui::preview::markdown::MediaBlock],
    targets: &[(usize, ScreenRect)],
) -> Vec<(usize, ScreenRect)> {
    let mut tables = 0;
    let index: Vec<Option<usize>> = blocks
        .iter()
        .map(|block| matches!(block, crate::ui::preview::markdown::MediaBlock::Table { .. }).then(|| {
            tables += 1;
            tables - 1
        }))
        .collect();
    targets.iter().filter_map(|(block, rect)| Some((index.get(*block).copied().flatten()?, *rect))).collect()
}


/// Bottom of the last whole `pitch`-tall row of a buffer whose first row's
/// top is at `top`, clipped at `limit`: a table reaching the pane bottom stops
/// at a row boundary instead of slicing one. `top` (nothing drawn) when not
/// even the first row fits; `limit` for a degenerate pitch.
pub(in crate::ui) fn whole_row_bottom(top: f32, pitch: f32, limit: f32) -> f32 {
    if pitch <= 0.0 {
        return limit;
    }
    top + ((limit - top + 0.5) / pitch).floor().max(0.0) * pitch
}

/// One cached MathJax-rendered math span. SVG bytes survive across
/// re-renders so navigation/scroll doesn't re-roundtrip; the
/// rasterised quad is built lazily on first paint and held in the
/// `rasterised` slot so subsequent frames skip the SVG decode.
pub(in crate::ui) struct MathSvg {
    pub(in crate::ui) svg_bytes: Vec<u8>,
    /// The `ex` pixel value the sidecar told MathJax to use when
    /// emitting this SVG (see `rust/backend/sidecars/mathjax/render.mjs`
    /// — currently hardcoded to 8). Combined with [`MATHJAX_EX_FACTOR`]
    /// it's how we recover the SVG's intended size relative to body
    /// text. Held but not directly consumed; [`width_ex`/`height_ex`]
    /// below carry the per-block geometry.
    #[allow(dead_code)]
    pub(in crate::ui) ex: f32,
    /// SVG root `width="N ex"` parsed at insert time. `None` if the
    /// `<svg>` tag couldn't be parsed (defensive — falls back to the
    /// pre-fix letterbox sizing path).
    pub(in crate::ui) width_ex: Option<f32>,
    /// SVG root `height="N ex"` — same parse path as `width_ex`.
    pub(in crate::ui) height_ex: Option<f32>,
    /// SVG root `style="vertical-align: N ex"`. Negative (the SVG
    /// hangs `N ex` below the text baseline).
    pub(in crate::ui) vertical_align_ex: Option<f32>,
    /// Lazily-rasterised quad. Populated on first paint inside the
    /// markdown pane; reset to None when the cache entry is replaced
    /// (response superseded by a re-render) so the next frame
    /// re-rasterises at the current pixel size.
    pub(in crate::ui) rasterised: Option<Quad>,
    /// The generation of the pane's source this snippet's raster was last asked of the drawing worker under, and the
    /// size it was asked at (`wants_raster`).
    pub(in crate::ui) asked: Option<(u64, (u32, u32))>,
}

impl MathSvg {
    pub(in crate::ui) fn wants_raster(&self, generation: u64, size: (u32, u32)) -> bool {
        wants_raster(self.rasterised.as_ref().map(|quad| quad.size_px), self.asked, generation, size)
    }
}

/// Whether the worker is to be asked for a raster of `size` under `generation`, one of size `drawn` being held and one
/// last `asked` for. With none held it is asked once per generation, so a refusal ends it until the source is installed
/// anew. One held is asked for again only when the place it goes in has become larger, in a wider pane or at a larger
/// text size, once for each such size: a smaller place is painted from the picture there is. A pixel is no difference
/// (the same formula in a cell and in the text can round to sizes a pixel apart).
pub(super) fn wants_raster(drawn: Option<(u32, u32)>, asked: Option<(u64, (u32, u32))>, generation: u64, size: (u32, u32)) -> bool {
    let larger = |than: (u32, u32)| size.0 > than.0 + 1 || size.1 > than.1 + 1;
    let asked = asked.filter(|(under, _)| *under == generation).map(|(_, size)| size);
    match drawn {
        None => asked.is_none(),
        Some(drawn) => larger(drawn) && asked.is_none_or(larger),
    }
}

/// MathJax's `ex_factor` — the ratio of x-height to em-height for its
/// bundled TeX font. SVG dimensions come back in `ex` units; pixel size
/// at body font `F` (px) is `value_ex * MATHJAX_EX_FACTOR * F`.
/// MathJax-src's `CommonOutputJax.OPTIONS` defaults this to 0.5, and
/// that's what we bake in: the sidecar uses MathJax defaults
/// (`em: 16, ex: 8`, exactly 0.5), and any per-body-font override is a
/// future refinement once we measure x-height from fontdb.
pub(in crate::ui) const MATHJAX_EX_FACTOR: f32 = 0.5;

/// Pull `width="N ex"`, `height="N ex"`, and `style="vertical-align: N ex"`
/// out of the SVG's root tag. MathJax-SVG emits these as ASCII float
/// literals with a literal `ex` suffix, so a regex-free scan is enough.
/// Returns `None` for any attribute that isn't present or doesn't parse,
/// leaving the caller to fall back to letterbox sizing.
pub(in crate::ui) fn parse_math_svg_dims(svg_bytes: &[u8]) -> (Option<f32>, Option<f32>, Option<f32>) {
    let Ok(text) = std::str::from_utf8(svg_bytes) else {
        return (None, None, None);
    };
    // Limit the scan to the root opening tag — MathJax SVGs are huge
    // (one path per glyph), and the dims we want are always on the first
    // `<svg ...>` tag.
    let tag = match text.find("<svg") {
        Some(start) => {
            let end = text[start..]
                .find('>')
                .map(|n| start + n + 1)
                .unwrap_or(text.len());
            &text[start..end]
        }
        None => return (None, None, None),
    };
    let parse_ex_attr = |attr: &str| -> Option<f32> {
        // attr is something like `width="`. After the `=` we look for
        // `"`-delimited content ending in `ex`.
        let needle = format!("{attr}=\"");
        let i = tag.find(&needle)?;
        let rest = &tag[i + needle.len()..];
        let j = rest.find('"')?;
        let val = &rest[..j];
        let val = val.trim();
        let val = val.strip_suffix("ex")?.trim();
        val.parse::<f32>().ok()
    };
    let w = parse_ex_attr("width");
    let h = parse_ex_attr("height");
    // vertical-align lives inside the `style="..."` attribute, not as
    // its own attribute. Pull it out separately.
    let v = (|| -> Option<f32> {
        let i = tag.find("style=\"")?;
        let rest = &tag[i + "style=\"".len()..];
        let j = rest.find('"')?;
        let style = &rest[..j];
        let k = style.find("vertical-align:")?;
        let after = &style[k + "vertical-align:".len()..];
        let after = after.trim_start();
        // Strip up to the next `;`, end-of-style, or whitespace.
        let stop = after.find([';', ' ']).unwrap_or(after.len());
        let v = after[..stop].trim();
        let v = v.strip_suffix("ex")?.trim();
        v.parse::<f32>().ok()
    })();
    (w, h, v)
}

impl State {
    /// Fire `math.render` for every block in the latest markdown
    /// preview that isn't already cached or in flight. Called after
    /// the shaped buffer is (re)built. Idempotent — repeated calls with
    /// the same blocks do nothing once the cache is warm.
    pub(in crate::ui) fn dispatch_pending_math(&mut self) {
        let keys = self.shaped.md().media_blocks.iter().filter_map(|block| match block {
            crate::ui::preview::markdown::MediaBlock::Math { latex, display, .. } => Some((latex.clone(), *display)),
            _ => None,
        }).collect();
        self.ask_for_math(keys);
    }

    /// A fresh reply for the page shown, whatever brought it (its first view, a change of its file, a reconnect), asks
    /// once again for each formula it shows as source. Nothing else does: no timer, no reflow, no return to a session.
    /// The source stands until the picture is drawn, and a formula already asked for is not asked twice.
    pub(in crate::ui) fn retry_failed_math(&mut self) { self.ask_for_math(self.shaped.md().undrawn_math.clone()); }

    fn ask_for_math(&mut self, keys: Vec<(String, bool)>) {
        for key in keys {
            let (latex, display) = key.clone();
            if self.md_media.math_handled(&key) {
                continue;
            }
            if let Err(e) = self.send(crate::net::transport::OutgoingReq::MathRender {
                latex: latex.clone(),
                display,
            }) {
                tracing::warn!(error = %e,
                    "drop math.render request — channel closed");
                self.md_media.fail_math(&key);
                self.window.request_redraw();
                continue;
            }
            self.md_media.mark_math_pending(key);
        }
    }

    /// Build (or rebuild) the per-table cosmic-text Buffers that host
    /// wide GFM tables at natural width — see `TableBufferEntry`
    /// docstring. Compares the current `media_blocks` Table sources
    /// and metrics against the held set; if they differ, the set kept
    /// for a document shown before is taken back, else a set of every
    /// table replaces it, none shaped but those the page already showed.
    /// Another page resets the horizontal scroll to 0 so navigation
    /// between docs starts fresh. Then the
    /// rows that `pane` shows of the tables at `places` (each table's
    /// index and place this frame) not yet shaped are shaped; when
    /// there were none, rows beyond the view are, nearest first, for
    /// `BACKGROUND_SHAPING`, and while a row is left the pacer is marked.
    /// With `defer` (the frame that first draws an arriving row, or
    /// that first shows the tables after a frame that showed none)
    /// nothing is shaped: a table whose first row in view is not shaped
    /// draws nothing, its place, which the walk reserves from the
    /// rendered text, empty, one whose later rows in view are not draws
    /// the rows before them, and the next frame shapes those rows.
    pub(in crate::ui) fn ensure_table_buffers(&mut self, defer: bool, places: &[(usize, ScreenRect)], pane: ScreenRect) {
        use crate::ui::preview::markdown::MediaBlock;
        let page = (self.active_ws_key(), self.preview_source.node_id().map(str::to_owned));
        // Snapshot the (rendered, font_px, line_h_px) of every Table in
        // current source order. Snapshot avoids the &mut self / &self
        // borrow conflict when we walk media_blocks then build buffers.
        let snapshots: Vec<(String, f32, f32)> = self
            .shaped
            .md()
            .media_blocks
            .iter()
            .filter_map(|b| match b {
                MediaBlock::Table {
                    rendered,
                    font_px,
                    line_h_px,
                    ..
                } => Some((rendered.clone(), *font_px, *line_h_px)),
                _ => None,
            })
            .collect();
        self.canvas.shape(|fs| self.md_media.show_tables(page, snapshots, |rendered, font_px, line_h_px| table_entry(fs, rendered, font_px, line_h_px)));
        let (waiting, shaped) = self.canvas.shape(|fs| self.md_media.show_rows(fs, places, pane, !defer));
        // A frame that shaped no row in view shapes a few more toward the whole set, nearest the view first, and the
        // frames go on until none is left.
        if !defer && shaped == 0 {
            self.canvas.shape(|fs| self.md_media.shape_beyond(fs, places, pane, super::media_store::BACKGROUND_SHAPING));
        }
        if waiting || self.md_media.has_unshaped() {
            self.pacer.mark_dirty();
        }
    }

    /// Drain the shaped buffer's `pending_token_fences` and fire
    /// `OutgoingReq::MarkdownTokenize` for each `(lang, source_hash)`
    /// that's not already in cache or in flight. Replies route through
    /// `IncomingEvt::MarkdownTokens`, populate the per-fence cache, and
    /// trigger a reflow so the next redraw consumes the overlay.
    pub(in crate::ui) fn dispatch_pending_markdown_tokens(&mut self) {
        let pending = self.shaped.take_pending_token_fences();
        for (lang, source_hash, source) in pending {
            let key = (lang.clone(), source_hash);
            if self.md_media.tokens_handled(&key) {
                continue;
            }
            if let Err(e) = self.send(crate::net::transport::OutgoingReq::MarkdownTokenize {
                lang: lang.clone(),
                source_hash,
                source,
            }) {
                tracing::warn!(error = %e,
                    "drop markdown.tokenize request — channel closed");
                continue;
            }
            self.md_media.mark_tokens_pending(key);
        }
    }

    /// Walk the shaped buffer's laid-out runs looking for the FFFC
    /// (OBJECT REPLACEMENT CHARACTER) placeholders that
    /// `walk` (ui/preview/markdown/walk.rs) emitted for `$$…$$` / `$…$` / `![](…)`
    /// regions. Returns one entry per FFFC glyph, in source order,
    /// paired with the screen rect to paint into (md_rect-relative
    /// + scroll-adjusted). The order matches the shaped buffer's `media_blocks`
    /// so callers can zip the two by index without re-parsing the
    /// buffer text. The formulas of table cells have no placeholder here:
    /// `cell_formula_places` adds them once the tables' rows are shaped.
    ///
    /// `preview_scroll_px` is applied so a placeholder that's scrolled
    /// off-screen produces a rect with `y` < `md_rect.y` — caller culls.
    ///
    /// **Takes `md_rect`, NOT `preview_rect`** — and adds
    /// `EXTRA_TOP_PAD_PX` exactly as the text pass does (ui/render/text.rs, `TextLayer::prepare`).
    /// The two passes must share one origin: buffer coordinates are laid
    /// out inside `md_rect` (= preview_rect + pad), so anchoring media at
    /// `preview_rect` painted every SVG `pad_y + EXTRA_TOP_PAD_PX` too
    /// high and `pad_x` too far left. At a typical cell that vertical
    /// error is ~a full body em, which read as inline math being
    /// superscripted. Display math had the identical bug but hid it —
    /// it is centred in a tall reserved row, so the shift was invisible.
    pub(in crate::ui) fn collect_media_paint_targets(
        &self,
        md_rect: ScreenRect,
        preview_scroll_px: f32,
    ) -> Vec<(usize, ScreenRect)> {
        // The text pass shifts glyph origins down by this; media must match.
        let top = md_rect.y + crate::ui::render::text::EXTRA_TOP_PAD_PX;
        use crate::ui::preview::markdown::MediaBlock;
        let mut out = Vec::new();
        if self.shaped.md().media_blocks.is_empty() {
            return out;
        }
        let body_em_px = self.shaped.md().body_em().max(1.0);
        // The blocks that have a placeholder of their own, in its order: a cell's formula is placed by its table.
        let mut placed = self.shaped.md().media_blocks.iter().enumerate()
            .filter(|(_, block)| !matches!(block, MediaBlock::Math { cell: Some(_), .. }));
        for run in self.shaped.md().buffer.layout_runs() {
            for g in run.glyphs.iter() {
                // The glyph's start/end span the source text byte
                // range it represents; checking the slice avoids
                // having to know cosmic-text's glyph-id mapping for
                // FFFC.
                let end = g.end.min(run.text.len());
                if end <= g.start {
                    continue;
                }
                if &run.text[g.start..end] != "\u{FFFC}" {
                    continue;
                }
                let Some((block_idx, block)) = placed.next() else {
                    continue;
                };
                let rect = match block {
                    MediaBlock::Math { display: true, .. }
                    | MediaBlock::Figure { .. }
                    | MediaBlock::Table { .. } => {
                        // Block-level (display math / figure / table) —
                        // claim the full row the FFFC reserved. The
                        // paint pass centres the bitmap inside it for
                        // math/figure; for tables, the chrome hosts a
                        // separate cosmic-text buffer at natural width
                        // and lets TextBounds clip the overflow to the
                        // preview pane (Path 1 of (e)).
                        ScreenRect {
                            x: md_rect.x,
                            y: top + run.line_top - preview_scroll_px,
                            w: md_rect.w,
                            h: run.line_height,
                        }
                    }
                    MediaBlock::Math {
                        display: false,
                        latex,
                        ..
                    } => {
                        // Inline: anchor at the FFFC glyph's x position, size
                        // to the cached SVG's natural pixel dimensions, and
                        // baseline-align using MathJax's `vertical-align`
                        // (negative ex → SVG bottom hangs N px below the
                        // text baseline). The cache lookup might miss on the
                        // first paint after a reflow if the SVG was dropped
                        // between then and now — fall back to a single-line
                        // anchor rect so we don't paint at (0, 0).
                        let key = (latex.clone(), false);
                        let entry = self.md_media.math(&key);
                        let (svg_w_px, svg_h_px, drop_px) = match entry {
                            Some(e) => {
                                let w = e
                                    .width_ex
                                    .map(|v| v * MATHJAX_EX_FACTOR * body_em_px)
                                    .unwrap_or(body_em_px * 2.0);
                                let h = e
                                    .height_ex
                                    .map(|v| v * MATHJAX_EX_FACTOR * body_em_px)
                                    .unwrap_or(run.line_height);
                                let d = e
                                    .vertical_align_ex
                                    .map(|v| (-v) * MATHJAX_EX_FACTOR * body_em_px)
                                    .unwrap_or(0.0);
                                (w, h, d)
                            }
                            None => (body_em_px * 2.0, run.line_height, 0.0),
                        };
                        let baseline_y = top + run.line_y - preview_scroll_px;
                        let svg_bottom_y = baseline_y + drop_px;
                        let svg_top_y = svg_bottom_y - svg_h_px;
                        ScreenRect {
                            x: md_rect.x + g.x,
                            y: svg_top_y,
                            // One wider than the pane is drawn at the pane's width, so its place is no wider: the paint
                            // pass centers a picture in its place, which put it right of the line's start, cut at the edge.
                            w: svg_w_px.min(md_rect.w),
                            h: svg_h_px,
                        }
                    }
                };
                out.push((block_idx, rect));
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
