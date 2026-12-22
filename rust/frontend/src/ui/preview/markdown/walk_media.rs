//! Tables, math and images in the markdown walk: each reserves a placeholder glyph and
//! records a MediaBlock the chrome paints.

use super::*;

use comrak::nodes::{NodeLink, NodeMath};

pub(super) fn walk_table<'a, 'b>(node: &'a AstNode<'a>, ctx: Ctx, out: &mut Vec<(String, Attrs<'static>)>, media: &mut Vec<MediaBlock>, metrics: &MathMetricsMap, figures: &FigureMetricsMap, state: &mut WalkState<'b>) {
    // Build the box-drawing block at natural width; the chrome
    // will host it in a separate cosmic-text buffer so wide
    // tables don't soft-wrap against the preview pane (that
    // wrap destroys the box-drawing column alignment — the
    // whole reason for Path 1 of (e)).
    let Some((rendered, rows, n_lines, formulas)) = build_table_block(node, ctx, metrics, figures, state) else {
        return;
    };
    let Metrics { font_size: font_px, line_height: line_h_px } = table_metrics(ctx.scale);
    let reserved_h = (n_lines as f32) * line_h_px;
    push_break(out, "\n", ctx.scale);
    // FFFC placeholder mirrors the math/figure pattern: zero-
    // alpha colour so the glyph doesn't bleed through, metric
    // override sets the line height to the table's full reserved
    // vertical span so vertical scroll past the table works
    // through the existing `preview_scroll_px` math without
    // chrome-side awareness of table block geometry.
    let placeholder_attrs = Attrs::new()
        .family(Family::SansSerif)
        .color(Color::rgba(0, 0, 0, 0))
        .metrics(Metrics::new(BODY_SIZE * ctx.scale, reserved_h));
    out.push((MATH_PLACEHOLDER.to_string(), placeholder_attrs));
    push_break(out, "\n\n", ctx.scale);
    media.push(MediaBlock::Table {
        rendered,
        n_lines,
        rows,
        line_h_px,
        font_px,
    });
    media.extend(formulas);
}

/// Joins the placeholder and its spacers into one word. Without it the line breaker breaks after the placeholder (class CB)
/// and after every em space, and cosmic-text lays each space out as a blank that may hang past the line's width, so a formula
/// that did not fit the rest of its line was cut at the pane's edge with its tail of spaces on the next line.
const WORD_JOINER: char = '\u{2060}';

pub(super) fn walk_math(ctx: Ctx, m: NodeMath, out: &mut Vec<(String, Attrs<'static>)>, media: &mut Vec<MediaBlock>, metrics: &MathMetricsMap, state: &mut WalkState<'_>) {
    let cached = metrics.get(&(m.literal.clone(), m.display_math)).copied();
    if cached.is_some_and(|c| c.not_drawn()) {
        walk_undrawn_math(ctx, &m, out);
        state.undrawn_math.push((m.literal, m.display_math));
    } else if ctx.cell {
        walk_cell_math(ctx, m, cached, out, media, state);
    } else if m.display_math {
        // $$...$$ — reserve a placeholder line whose height is
        // the SVG's natural pixel height (once cached) or a
        // conservative default otherwise. The chrome locates
        // FFFC in the layout and paints the pre-rendered SVG
        // centred over it.
        push_break(out, "\n", ctx.scale);
        let line_h = cached
            .map(|c| c.height_px.max(BODY_LINE_H))
            .unwrap_or(MATH_BLOCK_H_DEFAULT);
        // Fully transparent color so the OBJECT REPLACEMENT
        // CHARACTER glyph itself never bleeds through next to
        // the SVG we overpaint at this rect.
        let placeholder_attrs = Attrs::new()
            .family(Family::SansSerif)
            .color(Color::rgba(0, 0, 0, 0))
            .metrics(Metrics::new(BODY_SIZE * ctx.scale, line_h * ctx.scale));
        out.push((MATH_PLACEHOLDER.to_string(), placeholder_attrs));
        push_break(out, "\n\n", ctx.scale);
        media.push(MediaBlock::Math {
            latex: m.literal,
            display: true,
            cell: None,
        });
    } else {
        // Inline `$...$` — emit FFFC (paint anchor, body em so
        // shaping is undisturbed) followed by enough U+2003 EM
        // SPACE characters to reserve the SVG's natural width.
        // Mixing one larger em-space caused cosmic-text to
        // give that line a giant ascent (font_size, not
        // line_height, drives ascent) and stack the next line on
        // top of it. So all spacer ems stay at body font_size:
        // total advance is rounded UP to the next body em,
        // worst case ~1 em of trailing whitespace per inline
        // equation — acceptable; tightening further needs a
        // glyph-advance probe of FFFC + body em-space, future
        // work.
        let body_em_px = BODY_SIZE * ctx.scale;
        let line_h_px = BODY_LINE_H * ctx.scale;
        let svg_w = match cached {
            Some(c) => (c.width_px * ctx.scale).max(1.0),
            None => body_em_px * INLINE_MATH_FALLBACK_EM_SPACES as f32,
        };
        // Account for FFFC's own ~0.7 em advance so the
        // em-space count doesn't double-reserve. Floor + clamp
        // so a very short equation (e.g. `$x$`) still gets at
        // least one em of spacer between FFFC and following
        // text — looks better than the SVG abutting the next
        // glyph.
        let remaining = (svg_w - body_em_px * 0.7).max(body_em_px);
        let em_spaces = (remaining / body_em_px.max(1.0)).ceil().max(1.0) as usize;
        let placeholder_attrs = |em_px: f32| Attrs::new()
            .family(Family::SansSerif)
            .color(Color::rgba(0, 0, 0, 0))
            .metrics(Metrics::new(em_px, line_h_px));
        // One wider than the pane is drawn at the pane's width, so it reserves that width and the words after it start
        // the next line. Not rounded up here, since a space too many would start that line, nor short, since a comma
        // would fit over the picture: the anchor is 1 px, whatever its font, and the spaces share the rest.
        let line_px = (state.pane.0 - 2.0).max(1.0);
        let wide = svg_w > state.pane.0;
        state.widest_math = state.widest_math.max(svg_w);
        let (em_spaces, space_px) = if wide {
            let n = (line_px / body_em_px.max(1.0)).ceil().max(1.0);
            (n as usize, line_px / n)
        } else {
            (em_spaces, body_em_px)
        };
        let mut s = String::with_capacity(1 + em_spaces * 6 + 3);
        s.push(MATH_PLACEHOLDER);
        if wide {
            s.push(WORD_JOINER);
            out.push((std::mem::take(&mut s), placeholder_attrs(1.0)));
        }
        for _ in 0..em_spaces {
            s.push(WORD_JOINER);
            s.push('\u{2003}');
        }
        s.push(WORD_JOINER);
        out.push((s, placeholder_attrs(space_px)));
        media.push(MediaBlock::Math {
            latex: m.literal,
            display: false,
            cell: None,
        });
    }
}

/// A formula whose picture will not come shows its source, as inline code, on its own line when it is a display formula.
fn walk_undrawn_math(ctx: Ctx, m: &NodeMath, out: &mut Vec<(String, Attrs<'static>)>) {
    let mut c = ctx;
    c.code = true;
    let own_line = m.display_math && !ctx.cell;
    if own_line {
        push_break(out, "\n", ctx.scale);
    }
    out.push((math_source(m), attrs_for(c)));
    if own_line {
        push_break(out, "\n\n", ctx.scale);
    }
}

/// The formula as the file writes it, on one line.
fn math_source(m: &NodeMath) -> String {
    let mark = if m.display_math { "$$" } else { "$" };
    format!("{mark}{}{mark}", m.literal.replace('\n', " "))
}

/// A formula in a table cell: the spaces it is painted over, as many characters as its width takes, flagged for
/// `build_table_block`, which places it. Of a size with the table's text, so its column is as wide as it is, and scaled
/// down where that is larger than the pane, so it is never wider or taller than what a person can see at once.
fn walk_cell_math(ctx: Ctx, m: NodeMath, cached: Option<MathMetrics>, out: &mut Vec<(String, Attrs<'static>)>, media: &mut Vec<MediaBlock>, state: &WalkState<'_>) {
    let table = table_metrics(ctx.scale);
    let (w, h, drop) = match cached {
        Some(c) => {
            let scale = ctx.scale * TABLE_FONT_SCALE;
            (c.width_px * scale, c.height_px * scale, c.baseline_drop_px * scale)
        }
        None => (table.font_size * INLINE_MATH_FALLBACK_EM_SPACES as f32, table.line_height, 0.0),
    };
    let own = (w, h);
    let fit = cell_fit(own, state.pane);
    let (w, h, drop) = (w * fit, h * fit, drop * fit);
    let cols = ((w / state.cell_advance).ceil() as usize).max(1);
    // Odd, so the row's text has a middle line and the formula hangs on its baseline.
    let lines = (h / table.line_height - 0.01).ceil().max(1.0) as usize | 1;
    out.push((" ".repeat(cols), Attrs::new().metadata(CELL_MATH_FLAG)));
    media.push(MediaBlock::Math {
        latex: m.literal,
        display: m.display_math,
        cell: Some(CellMath { line: 0, col: 0, cols, lines, own, w, h, drop }),
    });
}

/// An image's alt text on one line: the text of its inline nodes, a formula as its source.
fn alt_text<'a>(node: &'a AstNode<'a>, out: &mut String) {
    for ch in node.children() {
        match &ch.data.borrow().value {
            NodeValue::Text(s) => out.push_str(s),
            NodeValue::Code(c) => out.push_str(&c.literal),
            NodeValue::Math(m) => out.push_str(&math_source(m)),
            NodeValue::SoftBreak | NodeValue::LineBreak => out.push(' '),
            _ => alt_text(ch, out),
        }
    }
}

pub(super) fn walk_image<'a>(node: &'a AstNode<'a>, ctx: Ctx, link: NodeLink, out: &mut Vec<(String, Attrs<'static>)>, media: &mut Vec<MediaBlock>, figures: &FigureMetricsMap) {
    // `![alt](url)` — reserve a block-level placeholder line.
    // The chrome fetches `link.url` (resolved relative to the
    // current markdown file) and paints the decoded bitmap over
    // the FFFC. Children of an Image node are the alt text;
    // we deliberately don't recurse into them so the alt text
    // doesn't show up next to the rendered image. While the
    // bytes are in flight the rect stays blank — the user
    // gets a visible reservation rather than reflowing text
    // when the image lands.
    //
    // Images that will NEVER paint — remote/data URLs (the
    // chrome only fetches workspace-local files) and terminal
    // failures (0-size metrics from the chrome's failed set) —
    // collapse to one compact dim line instead: README banner
    // images and badges otherwise reserve a screenful of
    // permanently empty FIGURE_BLOCK_H_DEFAULT boxes.
    let mut alt = String::new();
    alt_text(node, &mut alt);
    if ctx.cell {
        out.push((alt, attrs_for(ctx)));
        return;
    }
    let cached = figures.get(&link.url).copied();
    let never_paints = link.url.contains("://")
        || link.url.starts_with("data:")
        || cached.is_some_and(|c| c.height_px <= 0.0);
    if never_paints {
        let mut label = alt.trim().to_string();
        if label.is_empty() {
            label = link
                .url
                .rsplit('/')
                .next()
                .unwrap_or("image")
                .split('?')
                .next()
                .unwrap_or("image")
                .to_string();
        }
        if label.len() > 60 {
            // At a character's edge: `truncate` panics inside one.
            label.truncate((0..=60).rev().find(|at| label.is_char_boundary(*at)).unwrap_or(0));
            label.push('…');
        }
        // Single \n breaks (not the figure path's \n\n): a badge
        // row collapses to adjacent one-liners, not a column of
        // double-spaced gaps.
        push_break(out, "\n", ctx.scale);
        out.push((
            format!("⟦image: {label}⟧"),
            Attrs::new()
                .family(Family::SansSerif)
                .color(Color::rgb(102, 102, 102))
                .metrics(Metrics::new(
                    BODY_SIZE * ctx.scale,
                    BODY_LINE_H * ctx.scale,
                )),
        ));
        push_break(out, "\n", ctx.scale);
        // No MediaBlock: the chrome must not pair a paint rect
        // (or fire a fetch) for a figure that can't load —
        // FFFC runs and media_blocks pair by index.
        return;
    }
    push_break(out, "\n", ctx.scale);
    let line_h = cached
        .map(|c| c.height_px.max(BODY_LINE_H))
        .unwrap_or(FIGURE_BLOCK_H_DEFAULT);
    let placeholder_attrs = Attrs::new()
        .family(Family::SansSerif)
        .color(Color::rgba(0, 0, 0, 0))
        .metrics(Metrics::new(BODY_SIZE * ctx.scale, line_h * ctx.scale));
    out.push((MATH_PLACEHOLDER.to_string(), placeholder_attrs));
    push_break(out, "\n\n", ctx.scale);
    media.push(MediaBlock::Figure {
        url: link.url,
        alt,
    });
}
