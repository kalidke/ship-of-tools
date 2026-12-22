//! Table blocks: each cell's text and formulas, and the rendered-table media block.

use super::*;

// (combining-char strikethrough retired — strike now paints as a real
// 1-px quad in the chrome via `strike_glyph_rects`.)

/// Per-em monospace size used for table cells. Matches the 0.85× code
/// metric so tables and code blocks read at the same density — useful
/// because cells often contain code-like identifiers.
pub(super) const TABLE_FONT_SCALE: f32 = 0.85;

/// A table's font size and line height, scaled px.
pub(super) fn table_metrics(scale: f32) -> Metrics {
    Metrics::new(BODY_SIZE * TABLE_FONT_SCALE * scale, BODY_LINE_H * TABLE_FONT_SCALE * scale)
}

/// A cell's text on one line, a formula in it as the spaces it is painted over, and its formulas in order.
struct Cell {
    text: String,
    formulas: Vec<MediaBlock>,
}

/// The cell's inline nodes through the walk itself, so whatever the walk draws a cell has too: their text, with no
/// attributes, and each formula with its column in the cell.
fn walk_cell<'a, 'b>(node: &'a AstNode<'a>, ctx: Ctx, metrics: &MathMetricsMap, figures: &FigureMetricsMap, state: &mut WalkState<'b>) -> Cell {
    let mut ctx = ctx;
    ctx.cell = true;
    let (mut spans, mut formulas) = (Vec::new(), Vec::new());
    for ch in node.children() {
        walk(ch, ctx, &mut spans, &mut formulas, metrics, figures, state);
    }
    let mut text = String::new();
    let mut places = formulas.iter_mut().filter_map(|block| match block {
        MediaBlock::Math { cell, .. } => cell.as_mut(),
        _ => None,
    });
    for (span, attrs) in &spans {
        if attrs.metadata & CELL_MATH_FLAG != 0 {
            if let Some(place) = places.next() {
                place.col = text.chars().count();
            }
        }
        // A hard break is a line end in the walk; a cell is one line.
        text.push_str(&span.replace('\n', " "));
    }
    Cell { text, formulas }
}

/// Render a GFM table to a box-drawing string + the line each row
/// begins at + line count + the formulas of its cells, each placed
/// in that string. The walk
/// previously pushed the rendered string straight into the main
/// markdown buffer; we now route it through a per-table cosmic-text
/// buffer instead so it can be laid out at *natural* width without
/// soft-wrapping against the preview pane (Windows reported wide
/// tables get the box-drawing mangled by the pane-width wrap).
///
/// Loses inline emphasis (bold, italic, links) inside cells:
/// acceptable v1, listed on the TODO under per-glyph rendering.
pub(super) fn build_table_block<'a, 'b>(table_node: &'a AstNode<'a>, ctx: Ctx, metrics: &MathMetricsMap, figures: &FigureMetricsMap, state: &mut WalkState<'b>) -> Option<(String, Vec<usize>, usize, Vec<MediaBlock>)> {
    let mut rows: Vec<(bool, Vec<Cell>)> = Vec::new();
    for row_node in table_node.children() {
        if let NodeValue::TableRow(is_header) = &row_node.data.borrow().value {
            let mut cells: Vec<Cell> = Vec::new();
            for cell_node in row_node.children() {
                if matches!(&cell_node.data.borrow().value, NodeValue::TableCell) {
                    cells.push(walk_cell(cell_node, ctx, metrics, figures, state));
                }
            }
            rows.push((*is_header, cells));
        }
    }
    let ncols = rows.iter().map(|(_, r)| r.len()).max().unwrap_or(0);
    if ncols == 0 {
        return None;
    }
    let mut col_widths: Vec<usize> = vec![0; ncols];
    for (_, row) in &rows {
        for (i, cell) in row.iter().enumerate() {
            if i < ncols {
                col_widths[i] = col_widths[i].max(cell.text.chars().count());
            }
        }
    }

    let mut block = String::new();
    let mut n_lines: usize = 0;
    let mut formulas: Vec<MediaBlock> = Vec::new();
    let mut row_lines: Vec<usize> = Vec::new();
    // Top border.
    block.push('┌');
    for (i, w) in col_widths.iter().enumerate() {
        for _ in 0..(w + 2) {
            block.push('─');
        }
        block.push(if i + 1 < ncols { '┬' } else { '┐' });
    }
    block.push('\n');
    n_lines += 1;
    let last_row = rows.len() - 1;
    for (ridx, (is_header, row)) in rows.into_iter().enumerate() {
        row_lines.push(n_lines);
        let tall = row.iter().flat_map(|cell| &cell.formulas).map(|formula| match formula {
            MediaBlock::Math { cell: Some(place), .. } => place.lines,
            _ => 1,
        }).max().unwrap_or(1);
        for line in 0..tall {
            block.push('│');
            for (i, w) in col_widths.iter().enumerate() {
                // The text on the row's middle line, the others blank.
                let cell = row.get(i).filter(|_| line == tall / 2).map(|cell| cell.text.as_str()).unwrap_or("");
                block.push(' ');
                block.push_str(cell);
                for _ in cell.chars().count()..*w {
                    block.push(' ');
                }
                block.push(' ');
                block.push('│');
            }
            block.push('\n');
        }
        // Each column starts after the border and the one blank of those before it, and its own.
        let mut left = 2;
        for (cell, w) in row.into_iter().zip(&col_widths) {
            for mut formula in cell.formulas {
                if let MediaBlock::Math { cell: Some(place), .. } = &mut formula {
                    (place.line, place.lines) = (n_lines + tall / 2, tall);
                    place.col += left;
                }
                formulas.push(formula);
            }
            left += w + 3;
        }
        n_lines += tall;
        // Header separator (double-line) or row separator (single-line).
        if is_header && ridx < last_row {
            block.push('├');
            for (i, w) in col_widths.iter().enumerate() {
                for _ in 0..(w + 2) {
                    block.push('═');
                }
                block.push(if i + 1 < ncols { '┼' } else { '┤' });
            }
            block.push('\n');
            n_lines += 1;
        }
    }
    // Bottom border.
    block.push('└');
    for (i, w) in col_widths.iter().enumerate() {
        for _ in 0..(w + 2) {
            block.push('─');
        }
        block.push(if i + 1 < ncols { '┴' } else { '┘' });
    }
    block.push('\n');
    n_lines += 1;
    Some((block, row_lines, n_lines, formulas))
}
