//! The nav pane's body inside the chrome draw: the header, the tree rows and their colours, the scroll and the spill segments.

use super::*;
use super::border_row::{cut, Cut, MIN_CUT};
use super::view::{ChromeView, NavRow};

/// The rows the foot of the nav pane has in Projects mode, used or not: at 36 cells they hold a project's name, the address of
/// a place or a title of some ninety letters after its state.
const FOOT_ROWS: usize = 3;

/// The nav pane's widgets for one frame: the list's height, the rows pinned under it, the status pinned at its top, the tree
/// scrolled beneath the status and what is read whole at the list's foot, each with the rect it is drawn in.
pub(super) struct NavBody {
    pub(super) list_h: usize,
    pub(super) pinned: Vec<String>,
    pub(super) header: (ratatui::layout::Rect, Paragraph<'static>),
    pub(super) tree: (ratatui::layout::Rect, Paragraph<'static>),
    pub(super) foot: (ratatui::layout::Rect, Paragraph<'static>),
}

/// The cells of a tree row's marks at the start of its text: the cursor's caret, the indent, the disclosure sign and the
/// space after it (`format_tree_row`'s `{caret} {indent}{disclosure} `). Text of another shape has none.
fn row_marks(text: &str) -> usize {
    use unicode_width::UnicodeWidthChar;
    let mut chars = text.chars();
    let (Some(caret), Some(' ')) = (chars.next(), chars.next()) else { return 0 };
    let mut cells = caret.width().unwrap_or(0) + 1;
    let mut rest = chars.as_str().trim_start_matches(' ');
    cells += chars.as_str().len() - rest.len();
    let Some(sign) = rest.chars().next().filter(|c| *c != ' ') else { return 0 };
    rest = &rest[sign.len_utf8()..];
    if rest.starts_with(' ') { cells + sign.width().unwrap_or(0) + 1 } else { 0 }
}

/// `line` within `width` cells. A line that is wider keeps its marks, the cursor, the tree's signs, the badge and a
/// session's count, and its widest span, the name, is cut with `…` where the border row cuts (a name whose room would
/// show fewer than `MIN_CUT` cells is not cut alone: the line then ends at the pane's edge with the mark). Cells are
/// counted by display width, so a double-width letter is never drawn half and never passes the edge.
fn fit_line(mut line: RtLine<'static>, width: usize) -> RtLine<'static> {
    use unicode_width::UnicodeWidthStr;
    let cells = |s: &Span| UnicodeWidthStr::width(s.content.as_ref());
    let total: usize = line.spans.iter().map(cells).sum();
    if total <= width {
        return line;
    }
    let widest = (0..line.spans.len()).max_by_key(|&i| (cells(&line.spans[i]), std::cmp::Reverse(i))).unwrap_or(0);
    let room = width.saturating_sub(total - cells(&line.spans[widest]));
    if room >= row_marks(line.spans[widest].content.as_ref()) + MIN_CUT {
        let name = &mut line.spans[widest];
        name.content = cut(name.content.as_ref(), room, Cut::End).into();
        return line;
    }
    let mut left = width;
    let mut kept = Vec::new();
    for mut span in line.spans {
        let w = cells(&span);
        if w <= left {
            left -= w;
            kept.push(span);
            continue;
        }
        span.content = cut(span.content.as_ref(), left, Cut::End).into();
        kept.push(span);
        break;
    }
    line.spans = kept;
    line
}

/// A plain tree row's style: light yellow on the cursor's row, dim on every other. The nav pane's rows take it when nothing
/// else colors them, and so do the rows of the Chat drawer's channel list.
pub(super) fn tree_row_style(cursor: bool) -> Style {
    if cursor { Style::default().fg(Color::LightYellow) } else { Style::default().add_modifier(Modifier::DIM) }
}

impl ChromeView<'_> {
    pub(super) fn nav_body(
        &mut self,
        nav_rect: ratatui::layout::Rect,
        preview_rect: ratatui::layout::Rect,
        tree_lines: Vec<NavRow>,
        nav_spill_segs_out: &mut Vec<NavSpillSeg>,
    ) -> NavBody {
        let ChromeView { nav_prompt_line, lease_notice, nav_line, owed_line, status, tree_empty, cursor_row, mode, mut nav_scroll, .. } = *self;
        let owed_drawn;
        let leaving_drawn;
        let (nav_w, nav_h) = (nav_rect.width as usize, nav_rect.height as usize);
        let (nav_list_h, nav_pinned, line_whole) = nav_pinned_rows(
            nav_prompt_line.as_ref().map(|(t, c)| (t.as_str(), c.as_str())),
            lease_notice,
            nav_line.as_deref(),
            nav_w,
            nav_h,
        );
        // Only a line drawn whole is acked: a grant's count here, the
        // leaving line once presented (`Leaving::presented`).
        owed_drawn = line_whole && owed_line.is_some() && nav_line == owed_line;
        leaving_drawn = line_whole;
        let mut body_lines: Vec<RtLine<'static>> = Vec::new();
        if tree_empty {
            body_lines.push(RtLine::from(vec![Span::styled(
                "  (no tree yet)",
                Style::default().add_modifier(Modifier::DIM),
            )]));
        }
        // The cursor is the selected row the tree hands over (the picker's
        // header rows ahead of its entries included).
        let cursor = tree_lines.iter().position(|row| row.1);
        let (tree_rows_body_start, tree_rows_body_end) = self.nav_tree_rows(&mut body_lines, tree_lines);
        let cursor = cursor.map(|i| tree_rows_body_start + i);
        // The status's rows and the spacer under them are pinned at the
        // top, as many whatever the status says, so nothing it says moves
        // the tree and no scroll hides it; only a pane too short for the
        // tree's one row cuts them, from their foot.
        let (mut header, longer) = status_head(status, nav_w);
        header.push(RtLine::from(""));
        let header_h = header.len().min(nav_list_h.saturating_sub(1));
        // At the foot: a status that its rows at the top cut, and under it
        // in Projects mode the cursor's row where the pane cuts it, since the
        // overview stands where a long row would be drawn out. An open
        // question has the row's place, and is not said a second time where
        // the status says it too.
        let asked = nav_prompt_line.as_ref().map(|(text, _)| text);
        let mut room = (nav_list_h - header_h).saturating_sub(1);
        let mut foot = if longer && room >= 3 && asked != Some(status) { status_spans(status, nav_w, room / 2) } else { Vec::new() };
        let said = foot.len();
        room -= said;
        if let Some(row) = cursor_row.as_ref().filter(|_| asked.is_none() && cursor.is_some_and(|c| body_lines[c].width() > nav_w)) {
            let rows = first_rows(wrap_status(&cell_row(row), nav_w, nav_w), room, nav_w);
            foot.extend(rows.into_iter().map(|row| RtLine::from(Span::styled(row, tree_row_style(true)))));
        }
        // In Projects mode the cursor's row and the pinned rows have a place
        // whether they are there or not, at most half of the rows it is taken
        // from. The tree scrolls as if nothing stood outside the place: what
        // does covers the tree's last rows.
        let place = |rows: usize| if mode == Mode::Projects { FOOT_ROWS.min(rows / 2) } else { 0 };
        let under = nav_h - header_h;
        let nav_inner_h = under - place(under);
        let tree_h = under - said - place(under - said).max(foot.len() - said + nav_pinned.len());
        let header_rect = ratatui::layout::Rect { height: header_h as u16, ..nav_rect };
        let body_rect = ratatui::layout::Rect { y: header_rect.bottom(), height: tree_h as u16, ..nav_rect };
        let foot_rect = ratatui::layout::Rect { y: body_rect.bottom(), height: foot.len() as u16, ..nav_rect };
        // Scroll the tree so the selected row stays in the comfort
        // zone — the middle 1/3 of the tree's rows. Going down: once
        // the cursor crosses the bottom-third boundary, the scroll
        // advances so the cursor stays planted at that boundary, no
        // big jumps. Going up: same on the top boundary. At the actual
        // top/bottom of the body the cursor falls through to the real
        // first/last row, since clamping `nav_scroll` to
        // [0, max_scroll] releases it. Below three rows the zone is
        // the whole height.
        let body_len = body_lines.len();
        match cursor {
            Some(cursor_pos) if body_len > nav_inner_h => {
                let scrolloff = (nav_inner_h / 3).max(1).min(nav_inner_h.saturating_sub(1) / 2);
                let min_view = scrolloff;
                // last comfort row in the viewport (inclusive)
                let max_view = nav_inner_h.saturating_sub(scrolloff).saturating_sub(1);
                // Compared in body rows, so a cursor above the view is
                // seen above it even when the zone's top is the view's.
                let (top, bottom) = (nav_scroll as usize + min_view, nav_scroll as usize + max_view);
                if cursor_pos < top {
                    nav_scroll = (cursor_pos.saturating_sub(min_view)) as u16;
                } else if cursor_pos > bottom {
                    nav_scroll = (cursor_pos - max_view) as u16;
                }
                let max_scroll = body_len.saturating_sub(nav_inner_h) as u16;
                if nav_scroll > max_scroll {
                    nav_scroll = max_scroll;
                }
            }
            _ => nav_scroll = 0,
        }
        // The cursor's row is always drawn: only where the foot would cover it does the tree move for the foot.
        if let Some(cursor_pos) = cursor {
            nav_scroll = nav_scroll.max((cursor_pos + 1).saturating_sub(tree_h) as u16);
        }
        self.collect_nav_spill(body_rect, preview_rect, nav_scroll, tree_rows_body_start, tree_rows_body_end, &body_lines, nav_spill_segs_out);
        // The spill above kept the rows whole; what the pane draws ends at the pane's edge.
        let body_lines: Vec<RtLine<'static>> = body_lines.into_iter().map(|line| fit_line(line, nav_w)).collect();
        if mode == Mode::Projects {
            let in_view = body_lines.iter().enumerate().skip(nav_scroll as usize).take(tree_h);
            let text = |line: &RtLine| line.spans.iter().map(|s| s.content.as_ref()).collect::<String>();
            self.nav_drawn = in_view.filter(|(i, _)| (tree_rows_body_start..tree_rows_body_end).contains(i)).map(|(i, line)| (i - tree_rows_body_start, text(line))).collect();
            self.prompt_drawn = nav_prompt_line.as_ref().filter(|_| nav_w > 0).map(|_| nav_pinned.join(" ")).unwrap_or_default();
        }
        self.owed_drawn = owed_drawn;
        self.leaving_drawn = leaving_drawn;
        // A pane that is not laid out keeps its place in the tree, so what covers it (a maximized pane, the Queue) gives it back as it was.
        if nav_h > 0 { self.nav_scroll = nav_scroll; }
        NavBody {
            list_h: nav_list_h,
            pinned: nav_pinned,
            header: (header_rect, Paragraph::new(header)),
            foot: (foot_rect, Paragraph::new(foot)),
            tree: (body_rect, Paragraph::new(body_lines).scroll((nav_scroll, 0))),
        }
    }

    fn nav_tree_rows(&self, body_lines: &mut Vec<RtLine<'static>>, tree_lines: Vec<NavRow>) -> (usize, usize) {
        let ChromeView { concept_status, last_key, .. } = *self;
        // Exact tree-row span of body_lines, captured AT ASSEMBLY:
        // it starts after the "(no tree yet)" line when there is one,
        // and the annotation and key lines after it never spill. The
        // picker's own header row lives inside
        // tree_lines and stays spill-eligible on purpose: floating
        // the full picker path is exactly what the spill is for.
        let tree_rows_body_start = body_lines.len();
        for (
            text,
            is_selected,
            is_stale,
            is_pinned,
            agent,
            flash,
            is_pending,
            is_attention,
            count,
            is_finished,
        ) in
            &tree_lines
        {
            let mut style = self.nav_row_style(is_attention, is_stale, agent, is_pinned, flash, is_selected);
            // Badge floor (ADR 0025 §1): a workspace with a pending
            // nav.preview result gets a non-disruptive "result waiting"
            // badge — a leading `● ` sigil in bright white + bold,
            // and the row fg pulled to the same accent (clearing DIM) so
            // it reads distinctly from the work-state tones (green
            // working / purple waiting / red blocked / etc.) and the
            // cyan pin, without adding another hue to the palette. The
            // view is never switched; only the colour/sigil changes.
            const PENDING_ACCENT: Color = Color::Rgb(255, 255, 255);
            if *is_pending {
                style = style.fg(PENDING_ACCENT).remove_modifier(Modifier::DIM);
                if *is_selected {
                    style = style.add_modifier(Modifier::BOLD);
                }
            }
            // The count of new chat posts, when the row has one, is its own span after the name, in its own ink
            // (the strip's), so it never takes the row's color; the glance and the rest follow it.
            let mut spans = Vec::new();
            if *is_pending {
                spans.push(Span::styled("● ", Style::default().fg(PENDING_ACCENT).add_modifier(Modifier::BOLD)));
            }
            match count {
                Some((end, count)) => {
                    let (name, rest) = text.split_at(*end);
                    spans.push(Span::styled(cell_row(name).into_owned(), style));
                    // The count's space stays the row's; a mention's badge is filled from its glyph on.
                    let (gap, badge) = count.split_at(1);
                    spans.push(Span::styled(gap.to_string(), style));
                    spans.push(Span::styled(badge.to_string(), count_style(count)));
                    spans.push(Span::styled(cell_row(rest).into_owned(), style));
                }
                // The line goes through the title alone: the signs before it are the tree's (each one byte
                // and one cell).
                None if *is_finished => {
                    let (marks, title) = text.split_at(row_marks(text));
                    spans.push(Span::styled(marks.to_string(), style));
                    spans.push(Span::styled(cell_row(title).into_owned(), style.add_modifier(Modifier::CROSSED_OUT)));
                }
                None => spans.push(Span::styled(cell_row(text).into_owned(), style)),
            }
            body_lines.push(RtLine::from(spans));
        }
        let tree_rows_body_end = body_lines.len();
        body_lines.push(RtLine::from(""));
        body_lines.push(RtLine::from(vec![Span::styled(
            cell_row(concept_status).into_owned(),
            Style::default().fg(Color::LightMagenta),
        )]));
        body_lines.push(RtLine::from(""));
        body_lines.push(RtLine::from(vec![
            Span::styled("key: ", Style::default().fg(Color::DarkGray)),
            Span::raw(last_key.as_ref().map_or("(none)".to_string(), |k| k.text().to_string())),
        ]));
        (tree_rows_body_start, tree_rows_body_end)
    }

    fn nav_row_style(
        &self,
        is_attention: &bool,
        is_stale: &bool,
        agent: &Option<(AgentTone, bool)>,
        is_pinned: &bool,
        flash: &f32,
        is_selected: &bool,
    ) -> Style {
        let ChromeView { contrast_dim, mode, .. } = *self;
        let mut style = Style::default();
        // Cross-cutting colour layer. `is_stale` (annotation
        // drift OR, since ADR 0030 §8 decision 31c, a foreign-
        // build capsule row) is loudest and checked FIRST — a
        // row that is drifted or unusable must read that way
        // regardless of any work-state tone it also carries.
        // Below that, state-nav agent tone (ADR 0023) owns the
        // colour of a Sessions row that has one: working/idle/
        // blocked/done each get a hue, a stale "working" wilts
        // (DIM), and selection still reads through the `>`
        // caret + bold so the cursor stays visible over the
        // state colour. Without an agent tone either, the
        // original layer applies: the pinned accent (bright
        // cyan, distinct from the yellow stale/selected hues),
        // then selection (light yellow), then dim.
        if *is_attention {
            // Attention row: yellow + BOLD. Scoped to rows that
            // announce a key the user must press BEFORE the
            // default commits, so it never competes with the
            // cross-cutting stale hue below (which stays plain
            // yellow — drift is noticed, not shouted).
            style = style.fg(Color::Yellow).add_modifier(Modifier::BOLD);
        } else if *is_stale {
            style = style.fg(Color::Yellow);
        } else if let Some((tone, aged)) = agent {
            // Resolve the tone to RGB through the shared contrast
            // helper so the nav row and the bottom strip render
            // the same pixels. `Color::Rgb` (not the named tone
            // colour) is required because the "bright"/"dim"
            // levers and the status-change flash scale/lerp the
            // channels — ratatui can't lerp a named colour. Bold
            // still composes with the colour, and the
            // stale-"working" wilt still DIMs.
            let (rgb, bold, dim) =
                contrast_tone_rgb(*tone, *aged, *is_selected, contrast_dim, *flash);
            if let Some((r, g, b)) = rgb {
                style = style.fg(Color::Rgb(r, g, b));
            }
            if dim {
                style = style.add_modifier(Modifier::DIM);
            }
            if bold {
                style = style.add_modifier(Modifier::BOLD);
            }
        } else if *is_pinned {
            style = style.fg(Color::Cyan).add_modifier(Modifier::BOLD);
        } else if *flash > 0.0 {
            // Tone-less Sessions row that just changed state:
            // resolve the base fg + flash toward white so the
            // blink reads even without a state colour.
            let base = if *is_selected {
                (245, 245, 67)
            } else {
                (204, 204, 204)
            };
            let (r, g, b) = lerp_to_white(base, *flash);
            style = style.fg(Color::Rgb(r, g, b));
            if *is_selected {
                style = style.add_modifier(Modifier::BOLD);
            }
        } else if *is_selected {
            style = tree_row_style(true);
        } else if contrast_dim && mode == Mode::Sessions {
            // "dim" lever: fade non-selected Sessions rows that
            // carry no tone so the selection pops by contrast.
            // Scoped to Sessions so Files/Modules nav is untouched.
            let (r, g, b) = scale_rgb((204, 204, 204), CONTRAST_DIM_FACTOR);
            style = style.fg(Color::Rgb(r, g, b));
        } else {
            style = tree_row_style(false);
        }
        style
    }

    /// `body_rect` is where the scrolled tree is drawn, under the pinned status.
    fn collect_nav_spill(
        &self,
        body_rect: ratatui::layout::Rect,
        preview_rect: ratatui::layout::Rect,
        nav_scroll: u16,
        tree_rows_body_start: usize,
        tree_rows_body_end: usize,
        body_lines: &[RtLine<'static>],
        nav_spill_segs_out: &mut Vec<NavSpillSeg>,
    ) {
        let ChromeView { nav_spill_active, .. } = *self;
        // Nav-spill segment collection: for each visible TREE row
        // whose text is wider than the nav column, record the full
        // row (truncated to the overlay's reach cap) so the render-
        // pass tail can float it over the preview's left edge.
        // TREE rows only — the assembly-captured span above: the
        // trailing chrome lines (concept/key) never spill (codex
        // review); the pinned status is outside the body. Widths are terminal
        // CELLS via unicode-width, so CJK/emoji names measure and
        // truncate exactly (codex review).
        if nav_spill_active && body_rect.width > 0 && preview_rect.width > 0 {
            use unicode_width::UnicodeWidthStr;
            // Reach: from the nav left edge to 2 cells short of the
            // preview's right edge, in cells.
            let max_cells = (preview_rect.x + preview_rect.width)
                .saturating_sub(2)
                .saturating_sub(body_rect.x) as usize;
            let first = nav_scroll as usize;
            let tree_span = tree_rows_body_start..tree_rows_body_end;
            let visible = body_lines.iter().skip(first).take(body_rect.height as usize);
            for (vis_idx, line) in visible.enumerate() {
                if !tree_span.contains(&(first + vis_idx)) {
                    continue;
                }
                let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
                let cell_w = UnicodeWidthStr::width(text.as_str());
                let Some(take) = nav_spill_take(cell_w, body_rect.width as usize, max_cells)
                else {
                    continue;
                };
                // Style of the widest span — rows are one span, or
                // sigil + text where the text span dominates (and
                // the pending sigil shares the text's accent
                // anyway), so a single-run overlay is colour-
                // faithful in practice.
                let style = line
                    .spans
                    .iter()
                    .max_by_key(|s| UnicodeWidthStr::width(s.content.as_ref()))
                    .map(|s| s.style)
                    .unwrap_or_default();
                let (shown, shown_cells) = if take < cell_w {
                    truncate_to_cells(&text, take)
                } else {
                    let w = UnicodeWidthStr::width(text.as_str());
                    (text, w)
                };
                let width_cells = shown_cells as u16;
                nav_spill_segs_out.push(NavSpillSeg {
                    x: body_rect.x,
                    row: body_rect.y + vis_idx as u16,
                    text: shown,
                    width_cells,
                    color: crate::ui::render::cells::ratatui_color_to_rgb(style.fg),
                    bold: style.add_modifier.contains(Modifier::BOLD),
                    dim: style.add_modifier.contains(Modifier::DIM),
                });
            }
        }
    }
}
