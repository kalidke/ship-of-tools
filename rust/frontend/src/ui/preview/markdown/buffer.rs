//! `MarkdownPreview`'s methods (build, resize, scroll and hit-test math) and its text helpers.

use super::*;
use crate::ui::render::text::{flagged_runs, monospace_advance};

/// Collapse CRLF / lone-CR line endings to LF before handing text to the
/// shaper. cosmic-text treats a `\r` as its own line break, so a Windows
/// CRLF (`\r\n`) source renders a blank line between *every* real line —
/// the bug of double-spaced code in module mode, which only showed up for
/// repos checked out with CRLF endings (e.g. RJTrack) while LF repos
/// rendered fine. Display-only normalization: the edit buffer and the
/// clipboard-yank paths read their own bytes elsewhere, so this doesn't
/// touch what gets written or copied. U+0085, U+2028 and U+2029 become LF
/// too: a file's own line and paragraph separators end its lines. (Any other
/// bidi paragraph separator becomes a space at the shaper's door,
/// `set_buffer_text`.) Returns a borrow when there is nothing to change (the
/// common LF case).
pub(super) fn normalize_newlines(s: &str) -> std::borrow::Cow<'_, str> {
    if s.contains(['\r', '\u{85}', '\u{2028}', '\u{2029}']) {
        std::borrow::Cow::Owned(
            s.replace("\r\n", "\n")
                .replace(['\r', '\u{85}', '\u{2028}', '\u{2029}'], "\n"),
        )
    } else {
        std::borrow::Cow::Borrowed(s)
    }
}
/// Given the source split into lines and the 0-indexed line of a definition
/// (`def_idx`), return the 0-indexed line where the item "begins" for preview
/// anchoring: the first line of an *immediately preceding* Julia docstring if
/// one is attached, else `def_idx` itself. Handles multi-line `"""…"""`,
/// single-line `"""…"""`, and single-quoted `"…"` docstrings. Heuristic and
/// deliberately conservative — a blank line above, a comment, or anything
/// ambiguous falls back to `def_idx`, so anchoring never lands somewhere
/// surprising. (Documenter/Base convention: the docstring sits directly above
/// the definition with no blank line between, which is what we key off.)
pub(super) fn item_anchor_line(lines: &[&str], def_idx: usize) -> usize {
    if def_idx == 0 {
        return 0;
    }
    let above = lines[def_idx - 1].trim();
    if above.is_empty() {
        return def_idx; // blank line between -> no attached docstring
    }
    // Single-line triple-quoted docstring: `"""text"""`
    if above.starts_with("\"\"\"") && above.len() > 3 && above.ends_with("\"\"\"") {
        return def_idx - 1;
    }
    // Multi-line docstring: the line above is its closing `"""`. Walk up to
    // the line that opens it (first line, scanning up, whose trim starts with
    // `"""`).
    if above.ends_with("\"\"\"") {
        let mut i = def_idx - 1;
        while i > 0 {
            i -= 1;
            if lines[i].trim_start().starts_with("\"\"\"") {
                return i;
            }
        }
        return 0;
    }
    // Single-line single-quoted docstring: `"text"`
    if above.len() > 1 && above.starts_with('"') && above.ends_with('"') {
        return def_idx - 1;
    }
    def_idx
}

/// The buffer line each span of `firsts` begins on: a span's line ends are counted as the shaper splits them.
fn block_lines(spans: &[(String, Attrs<'static>)], firsts: &[usize]) -> Vec<usize> {
    let mut ends = vec![0usize];
    for (text, _) in spans {
        ends.push(ends[ends.len() - 1] + text.matches(['\n', '\r']).count());
    }
    firsts.iter().map(|first| ends[*first]).collect()
}

impl MarkdownPreview {
    pub fn new(
        font_system: &mut FontSystem,
        source: &str,
        width: f32,
        height: f32,
        scale: f32,
        math_metrics: &MathMetricsMap,
        figure_metrics: &FigureMetricsMap,
        highlight: &crate::ui::preview::markdown::highlight::HighlightService,
        token_cache: &std::collections::HashMap<
            (String, u64),
            Vec<crate::net::transport::MarkdownToken>,
        >,
        maps_source: bool,
    ) -> Self {
        let mut buffer = Buffer::new(
            font_system,
            Metrics::new(BODY_SIZE * scale, BODY_LINE_H * scale),
        );
        // Width bounds wrapping; height is left unbounded (None) so
        // `LayoutRunIter` doesn't stop at the visible-rect height —
        // content past the rect needs to be laid out for scroll to
        // reveal it. Render-time clipping happens via the TextArea's
        // bounds, not the buffer's height.
        buffer.set_size(font_system, Some(width.max(1.0)), None);

        let arena = Arena::new();
        let mut opts = Options::default();
        // GFM extensions — match VS Code's markdown-it baseline so
        // GitHub-style markdown round-trips visually. `math_dollars` is
        // a comrak addition not in the GFM spec but standard in
        // Documenter.jl / Julia ecosystems and required for our math
        // pane. `tagfilter` is left off because we don't render raw
        // HTML anyway.
        opts.extension.math_dollars = true;
        opts.extension.table = true;
        opts.extension.strikethrough = true;
        opts.extension.tasklist = true;
        opts.extension.autolink = true;
        opts.extension.footnotes = true;
        // Recognise a leading `---` YAML block as front matter so it's
        // parsed into a (non-rendered) FrontMatter node instead of a setext
        // H2. Required for Quarto `.qmd` (always has a YAML header) and
        // harmless for plain `.md`. The walk's catch-all arm renders nothing
        // for the FrontMatter node, so the header is cleanly skipped.
        opts.extension.front_matter_delimiter = Some("---".to_string());
        let root = parse_document(&arena, source, &opts);

        let mut spans: Vec<(String, Attrs<'static>)> = Vec::new();
        let mut media_blocks: Vec<MediaBlock> = Vec::new();
        let mut walk_state = WalkState {
            block_counter: 0,
            block_sources: Vec::new(),
            highlight,
            token_cache,
            pending_token_fences: Vec::new(),
            cell_advance: monospace_advance(font_system, table_metrics(scale)).unwrap_or(BODY_SIZE * TABLE_FONT_SCALE * scale * 0.6),
            pane: (width.max(1.0), height.max(1.0)),
            widest_math: 0.0,
            undrawn_math: Vec::new(),
            block_spans: Vec::new(),
            line_offset: 0,
            marks: Vec::new(),
        };
        let mut root_ctx = Ctx::default();
        root_ctx.scale = scale;
        walk(
            root,
            root_ctx,
            &mut spans,
            &mut media_blocks,
            math_metrics,
            figure_metrics,
            &mut walk_state,
        );

        let default_attrs = Attrs::new()
            .family(Family::SansSerif)
            .metrics(Metrics::new(BODY_SIZE * scale, BODY_LINE_H * scale));
        let span_iter = spans.iter().map(|(s, a)| (s.as_str(), *a));
        set_buffer_rich_text(&mut buffer, font_system, span_iter, default_attrs, Shaping::Advanced);
        buffer.shape_until_scroll(font_system, false);

        // Only the preview pane's shape of a project file is ever shared, so only it builds a map.
        let origin = match maps_source.then(|| SourceLines::build(source, &spans, &walk_state.marks, &buffer)) {
            Some(Some(map)) => TextOrigin::Rendered(map),
            Some(None) => {
                tracing::warn!("markdown source lines did not line up with the shaped buffer; a selection here is not shared");
                TextOrigin::Unshared
            }
            None => TextOrigin::Unshared,
        };
        let block_lines = block_lines(&spans, &walk_state.block_spans);
        Self {
            buffer,
            origin,
            undrawn_math: walk_state.undrawn_math,
            widest_math: (walk_state.widest_math, walk_state.pane.0),
            block_lines,
            _spans: spans,
            scale,
            body_line_h: BODY_LINE_H,
            media_blocks,
            code_block_sources: walk_state.block_sources,
            pending_token_fences: walk_state.pending_token_fences,
        }
    }

    /// Whether every formula has the size a pane of `rect` gives it: one that a pane of another size had to scale down,
    /// or that this one must, does not, and the page is walked again. Of those in the text the widest tells.
    pub(in crate::ui) fn fits(&self, rect: crate::ui::ScreenRect) -> bool {
        let (widest, walked_w) = self.widest_math;
        (widest.min(walked_w) - widest.min(rect.w.max(1.0))).abs() < 0.5 && self.media_blocks.iter().all(|block| match block {
            MediaBlock::Math { cell: Some(cell), .. } => (cell.w - cell.own.0 * cell_fit(cell.own, (rect.w, rect.h))).abs() < 0.5,
            _ => true,
        })
    }

    /// The buffer line of `again`, another walk of the same document, that stands where `line` does here: the same line
    /// of the same block. `None` when the two are not walks of one document.
    pub(in crate::ui) fn same_line(&self, again: &Self, line: usize) -> Option<usize> {
        let block = self.block_lines.partition_point(|first| *first <= line).checked_sub(1)?;
        if self.block_lines.len() != again.block_lines.len() {
            return None;
        }
        // A picture that failed holds a line less than its place did, so the last line of a block may be its last there.
        let end = again.block_lines.get(block + 1).copied().unwrap_or(again.buffer.lines.len());
        let first = again.block_lines[block];
        Some((first + line - self.block_lines[block]).min(end.max(first + 1) - 1))
    }

    /// Where `y` (px from the document's top) is in `again`, another walk of the same document: the same row of the same
    /// line, or inside a table the same row of the table, as far down it. `None` as `same_line` has it.
    pub(in crate::ui) fn same_place(&self, again: &Self, y: f32) -> Option<f32> {
        let run = self.buffer.layout_runs().find(|run| run.line_top + run.line_height > y)?;
        let wrapped = self.buffer.layout_runs().filter(|other| other.line_i == run.line_i && other.line_top < run.line_top).count();
        let line = self.same_line(again, run.line_i)?;
        let mut rows = again.buffer.layout_runs().filter(|other| other.line_i == line);
        let there = rows.nth(wrapped).or_else(|| again.buffer.layout_runs().filter(|other| other.line_i == line).last())?;
        let down = y - run.line_top;
        let tables = |md: &Self, line: usize| md.table_at(line).map(|(rows, pitch)| (rows.to_vec(), pitch));
        let down = match (tables(self, run.line_i), tables(again, line)) {
            (Some((from, pitch)), Some((to, _))) => {
                let at = (down / pitch).max(0.0);
                match from.partition_point(|first| *first as f32 <= at).checked_sub(1).filter(|row| *row < to.len()) {
                    Some(row) => (to[row] as f32 + (at - from[row] as f32)) * pitch,
                    None => down,
                }
            }
            _ => down,
        };
        Some(there.line_top + down.min(there.line_height))
    }

    /// The rows and the line height of the table that buffer line `line` stands for, when it stands for one.
    fn table_at(&self, line: usize) -> Option<(&[usize], f32)> {
        let is_place = |text: &str| text == "\u{FFFC}";
        if !is_place(self.buffer.lines.get(line)?.text()) {
            return None;
        }
        // The placeholders before it, in the order of the blocks that have one.
        let before: usize = self.buffer.lines[..line].iter().map(|line| line.text().matches(MATH_PLACEHOLDER).count()).sum();
        match self.media_blocks.iter().filter(|block| !matches!(block, MediaBlock::Math { cell: Some(_), .. })).nth(before)? {
            MediaBlock::Table { rows, line_h_px, .. } => Some((rows, *line_h_px)),
            _ => None,
        }
    }

    /// Plain monospace buffer — code, data, log, anything that isn't
    /// markdown. Skips the comrak walk; the whole `source` is one span
    /// in the default sans... wait, monospace family and metrics.
    pub fn new_plain(
        font_system: &mut FontSystem,
        source: &str,
        width: f32,
        scale: f32,
    ) -> Self {
        let metrics = Metrics::new(BODY_SIZE * scale, CODE_LINE_H * scale);
        let mut buffer = Buffer::new(font_system, metrics);
        buffer.set_size(font_system, Some(width.max(1.0)), None);
        let attrs = Attrs::new().family(Family::Monospace).metrics(metrics);
        set_buffer_text(&mut buffer, font_system, &normalize_newlines(source), attrs, Shaping::Advanced);
        buffer.shape_until_scroll(font_system, false);
        Self {
            buffer,
            origin: TextOrigin::File,
            _spans: Vec::new(),
            scale,
            body_line_h: CODE_LINE_H,
            media_blocks: Vec::new(),
            undrawn_math: Vec::new(),
            widest_math: (0.0, 0.0),
            block_lines: Vec::new(),
            code_block_sources: Vec::new(),
            pending_token_fences: Vec::new(),
        }
    }

    /// Plain monospace buffer like `new_plain`, from the edit's spans (header, body, footer), each line-normalized
    /// alone (`normalize_newlines`), in the default color: the editor's selection and cursor are drawn over the rows,
    /// not in the text. The whole-text shaping the editor's in-place updates are held equal to.
    pub fn new_plain_spans(
        font_system: &mut FontSystem,
        spans: &[String],
        width: f32,
        scale: f32,
    ) -> Self {
        let metrics = Metrics::new(BODY_SIZE * scale, CODE_LINE_H * scale);
        let mut buffer = Buffer::new(font_system, metrics);
        buffer.set_size(font_system, Some(width.max(1.0)), None);
        let attrs = Attrs::new().family(Family::Monospace).metrics(metrics);
        let owned: Vec<std::borrow::Cow<'_, str>> = spans.iter().map(|text| normalize_newlines(text)).collect();
        set_buffer_rich_text(&mut buffer, font_system, owned.iter().map(|s| (s.as_ref(), attrs)), attrs, Shaping::Advanced);
        buffer.shape_until_scroll(font_system, false);
        Self {
            buffer,
            origin: TextOrigin::File,
            _spans: Vec::new(),
            scale,
            body_line_h: CODE_LINE_H,
            media_blocks: Vec::new(),
            undrawn_math: Vec::new(),
            widest_math: (0.0, 0.0),
            block_lines: Vec::new(),
            code_block_sources: Vec::new(),
            pending_token_fences: Vec::new(),
        }
    }

    /// Tokenised monospace buffer — `.jl` source via JuliaSource's
    /// `application/vnd.sot.tokens+json` mime, one cosmic-text span
    /// per token. Per-kind colours are applied via `Attrs::color`;
    /// "text" / "ident" / unknown kinds fall through to the default
    /// pane colour. Concatenated span text must reproduce the file
    /// (verified live on the dev backend).
    pub fn new_tokens(
        font_system: &mut FontSystem,
        spans: &[(String, String)],
        width: f32,
        scale: f32,
    ) -> Self {
        let metrics = Metrics::new(BODY_SIZE * scale, CODE_LINE_H * scale);
        let mut buffer = Buffer::new(font_system, metrics);
        buffer.set_size(font_system, Some(width.max(1.0)), None);

        let owned: Vec<(String, Attrs<'static>)> = spans
            .iter()
            .map(|(text, kind)| {
                let mut a = Attrs::new().family(Family::Monospace).metrics(metrics);
                if let Some(c) = crate::ui::preview::markdown::highlight::color_for_scope(kind) {
                    a = a.color(c);
                }
                (normalize_newlines(text).into_owned(), a)
            })
            .collect();

        let default_attrs = Attrs::new().family(Family::Monospace).metrics(metrics);
        let iter = owned.iter().map(|(s, a)| (s.as_str(), *a));
        set_buffer_rich_text(&mut buffer, font_system, iter, default_attrs, Shaping::Advanced);
        buffer.shape_until_scroll(font_system, false);

        Self {
            buffer,
            origin: TextOrigin::File,
            _spans: owned,
            scale,
            body_line_h: CODE_LINE_H,
            media_blocks: Vec::new(),
            undrawn_math: Vec::new(),
            widest_math: (0.0, 0.0),
            block_lines: Vec::new(),
            code_block_sources: Vec::new(),
            pending_token_fences: Vec::new(),
        }
    }

    /// What a range of the buffer names in the previewed file.
    pub(in crate::ui) fn origin(&self) -> &TextOrigin {
        &self.origin
    }

    pub fn resize(&mut self, font_system: &mut FontSystem, width: f32, height: f32) {
        // Same reasoning as in `new`: height stays None so content
        // past the visible rect gets laid out and is available for
        // scroll to reveal.
        let _ = height;
        self.buffer
            .set_size(font_system, Some(width.max(1.0)), None);
        self.buffer.shape_until_scroll(font_system, false);
    }

    /// Body line-height in physical pixels — the unit row-based scroll
    /// maths uses. Heading lines are taller in display, but the scroll
    /// step stays body-sized so wheel-rows feel consistent regardless
    /// of which heading is at the top of the viewport.
    pub fn line_height(&self) -> f32 {
        self.body_line_h * self.scale
    }

    /// Bottom, px below the viewport top, of the last laid-out line that fits
    /// whole in a `visible_px`-tall viewport scrolled `scroll_px` in: the chrome
    /// clips there so no row is drawn sliced. `visible_px` when none fits whole.
    pub fn whole_line_bottom(&self, scroll_px: f32, visible_px: f32) -> f32 {
        let fit = self
            .buffer
            .layout_runs()
            .map(|r| r.line_top + r.line_height - scroll_px)
            .take_while(|&bot| bot <= visible_px + 0.5)
            .fold(0.0_f32, f32::max);
        if fit > 0.0 {
            fit
        } else {
            visible_px
        }
    }

    /// The y on screen below which text drawn in `rect`, scrolled `scroll_px`, is clipped: the foot of the last whole
    /// line, after the top padding (`whole_line_bottom`).
    pub fn clip_bottom(&self, rect: crate::ui::ScreenRect, scroll_px: f32) -> f32 {
        let pad = crate::ui::render::text::EXTRA_TOP_PAD_PX;
        rect.y + pad + self.whole_line_bottom(scroll_px, rect.h - pad)
    }

    /// Body em (font size) in physical pixels. Used by the math-paint
    /// pass to size SVG bitmaps relative to body text: a MathJax SVG
    /// reports `width="N ex"` and the pixel width is `N * ex_factor *
    /// body_em`.
    pub fn body_em(&self) -> f32 {
        BODY_SIZE * self.scale
    }

    /// Scroll offset (in `body_line_h` units — what the preview scroll stores)
    /// that puts the item defined at `def_line` (1-indexed source line) at the
    /// top of the pane, anchored to its docstring start when one is attached.
    /// Walks the shaped buffer for the target line's layout run and converts
    /// its pixel top to body-line units. Returns 0 if the line is out of range
    /// or hasn't been laid out; the caller's scroll clamp keeps items near EOF
    /// on-screen. Only meaningful for the code shapers (`new_plain` /
    /// `new_tokens`), where one buffer line == one source line.
    pub fn anchor_scroll_for_def_line(&self, def_line: usize) -> u16 {
        if def_line == 0 {
            return 0;
        }
        let lines: Vec<&str> = self.buffer.lines.iter().map(|l| l.text()).collect();
        if def_line > lines.len() {
            return 0;
        }
        let target = item_anchor_line(&lines, def_line - 1);
        let line_h = self.line_height().max(1.0);
        let top = self
            .buffer
            .layout_runs()
            .find(|r| r.line_i == target)
            .map(|r| r.line_top)
            .unwrap_or(0.0);
        (top / line_h).round().max(0.0) as u16
    }

    /// Total pixel height of the laid-out document, accounting for
    /// per-line `line_height_opt` overrides emitted by tall placeholder
    /// spans (display math, embedded figures). `total_visual_lines`
    /// alone undercounts when figures stretch a single BufferLine to
    /// many body-line heights, leaving the preview scroll's clamp short
    /// of the actual bottom. `body_line_h` is the fallback for any
    /// LayoutLine that didn't carry its own override.
    ///
    /// Unshaped BufferLines contribute exactly `body_line_h` (one body
    /// line, conservative — matches `total_visual_lines`'s 1-line
    /// pessimism). The next shape pass populates them and a follow-up
    /// call yields the precise total.
    pub fn total_visual_pixels(&self, body_line_h: f32) -> f32 {
        self.buffer
            .lines
            .iter()
            .map(|line| match line.layout_opt() {
                Some(layout) if !layout.is_empty() => layout
                    .iter()
                    .map(|ll| ll.line_height_opt.unwrap_or(body_line_h))
                    .sum::<f32>(),
                _ => body_line_h,
            })
            .sum()
    }

    /// Per-contiguous-code-run rects in *buffer-local* coords as
    /// `(x, y, w, h)`. The chrome offsets by the markdown pane origin
    /// and the scroll to get screen rects, then paints a bg quad under
    /// each one before the text layer renders. Glyphs are marked code
    /// via `CODE_GLYPH_META` in their Attrs metadata; consecutive
    /// code-glyphs in the same `LayoutRun` merge into one rect, with
    /// breaks across non-code runs or line boundaries. Inline `<code>`
    /// and fenced `CodeBlock` both flow through this path.
    /// Per-contiguous-strike-run rects in *buffer-local* coords. Same
    /// shape as `code_glyph_rects` but the chrome paints these as a
    /// thin (1–2 px) horizontal quad at the glyph's x-height midline
    /// rather than a full-cell panel. Driven by `STRIKE_GLYPH_FLAG`.
    pub fn strike_glyph_rects(&self) -> Vec<(f32, f32, f32, f32)> {
        flagged_runs(&self.buffer, |m| m & STRIKE_GLYPH_FLAG != 0)
    }

    /// Per-LayoutRun rects for any glyphs carrying `CODE_BLOCK_FLAG`,
    /// returned in buffer-local coords. One rect per line that
    /// contains any block-code glyph — the chrome expands each to the
    /// full preview-pane width when rendering so the panel reads as a
    /// proper block instead of a text-width pill. `y` is the run's
    /// `line_top`, `h` is the run's `line_height`; `x` and `w` cover
    /// the line's full layout width (rendered range) so the per-line
    /// rect already maps to one painted strip.
    pub fn code_block_line_rects(&self) -> Vec<(f32, f32, f32, f32)> {
        let mut rects = Vec::new();
        for run in self.buffer.layout_runs() {
            let has_block = run
                .glyphs
                .iter()
                .any(|g| (g.metadata & CODE_BLOCK_FLAG) != 0);
            if !has_block {
                continue;
            }
            rects.push((0.0, run.line_top, run.line_w, run.line_height));
        }
        rects
    }

    /// One `(y_top, height)` per fenced code block — covers every
    /// rendered line in the block as a single continuous strip, including
    /// any blank lines inside the fence (which have no glyphs of their
    /// own and would otherwise leave a visible gap in the panel). Grouped
    /// by the block id packed into `Attrs::metadata` above
    /// `CODE_BLOCK_ID_SHIFT`. Chrome paints these at full markdown-pane
    /// width.
    pub fn code_block_rects(&self) -> Vec<(f32, f32)> {
        // (top, bottom) per block_id, in first-seen order.
        let mut order: Vec<usize> = Vec::new();
        let mut bounds: HashMap<usize, (f32, f32)> = HashMap::new();
        for run in self.buffer.layout_runs() {
            let mut block_id: usize = 0;
            for g in run.glyphs.iter() {
                if (g.metadata & CODE_BLOCK_FLAG) != 0 {
                    block_id = g.metadata >> CODE_BLOCK_ID_SHIFT;
                    if block_id != 0 {
                        break;
                    }
                }
            }
            if block_id == 0 {
                continue;
            }
            let top = run.line_top;
            let bot = run.line_top + run.line_height;
            match bounds.get_mut(&block_id) {
                Some(entry) => {
                    if top < entry.0 {
                        entry.0 = top;
                    }
                    if bot > entry.1 {
                        entry.1 = bot;
                    }
                }
                None => {
                    order.push(block_id);
                    bounds.insert(block_id, (top, bot));
                }
            }
        }
        order
            .into_iter()
            .filter_map(|id| bounds.get(&id).copied())
            .map(|(top, bot)| (top, bot - top))
            .collect()
    }

    /// Inline-only code rects — same shape as before but now excludes
    /// fenced-block glyphs (those land in `code_block_line_rects`
    /// instead). Splitting the two lets the chrome render inline as a
    /// text-sized pill and block as a full-pane-width panel.
    pub fn code_glyph_rects(&self) -> Vec<(f32, f32, f32, f32)> {
        // Inline-only: block code is reported via `code_block_line_rects` instead so the chrome can expand to pane width.
        flagged_runs(&self.buffer, |m| m & CODE_GLYPH_FLAG != 0 && m & CODE_BLOCK_FLAG == 0)
    }
}
