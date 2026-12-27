//! The chrome draw closure's view: `ChromeView` lends the closure one frame's snapshots, and its methods
//! paint the panes' titles, the REPL drawer body, the wireframe, the clock, the stamp and the terminals.

use super::*;
use crate::ui::drawer::repl::presentation::ReplDrawerLayout;
use super::nav_body::{tree_row_style, NavBody};
use crate::ui::drawer::chat::Tone;
use super::border_row::{self, Cut, Title};
use super::layout::{compute, LayoutGeom};
use crate::ui::persist::settings::Slot;

// Snapshot per-row chrome strings up-front so the ratatui closure
// doesn't need to borrow `self.tree` (the closure captures `frame`
// mutably elsewhere and the borrow checker dislikes mixing).
//
// When the workspace picker is active we render *its* directory
// listing in the NavTree pane instead of `self.nav.tree().rows()`, so
// Sessions mode flow visibly transitions to the picker without
// having to introduce a second pane region. A title row at the
// top shows `current_path` so the user always knows where they
// are; below it, each subdirectory is one row, plus a `[..]`
// ascend row at the very top of the list for one-key parent
// navigation.
// Each tuple: (line text, selected, stale-annotation, pinned, agent
// tone, flash). The 5th element is the state-nav agent work-state (ADR
// 0023), present only on Sessions rows that carry one — `None`
// everywhere else, so every other mode renders unchanged. The 6th is
// the status-change flash factor (0.0 = no flash), also Sessions-only.
// (text, is_selected, is_stale, is_pinned, agent_tone, flash,
//  is_pending, is_attention)
// `is_attention` (2026-09-15, field report) marks a row that
// names an action the user must take before the default is
// committed: yellow + bold, ahead of every other colour layer.
// `is_pending` (ADR 0025 §1 badge floor) flags a Sessions row whose
// workspace has a pending nav.preview result waiting — rendered as a
// non-disruptive indicator distinct from the work-state colours.
// The 9th is a Sessions row's count of new chat posts: the byte offset in the
// row's text where the session's name ends, and the count's text (`strip_count`),
// drawn as its own span there in `STRIP_COUNT_RGB`, so it never takes the row's color.
// The 10th is a finished goal's or task's row in Projects mode: a line goes through its title.
pub(super) type NavRow = (
    String,
    bool,
    bool,
    bool,
    Option<(AgentTone, bool)>,
    f32,
    bool,
    bool,
    Option<(usize, String)>,
    bool,
);

/// What one frame's chrome draw reads and writes. The ratatui draw closure
/// cannot borrow `self` (`terminal.draw` holds it), so `draw_chrome` lends it
/// this view of its own locals; fields below `// written by the draw` are the
/// closure's results, copied back into `draw_chrome`'s locals after the draw.
pub(super) struct ChromeView<'a> {
    pub(super) layout_preset: &'a crate::ui::persist::settings::LayoutPreset,
    pub(super) drawer_open: bool,
    /// The open drawer stands the whole height of the columns it spans (`compute`'s `drawer_full`).
    pub(super) drawer_full: bool,
    pub(super) maximize_slot: Option<Slot>,
    /// The slot above is the drawer's alone: every session's widgets, over the whole window.
    pub(super) wall: bool,
    /// The Queue is open, over the panes that the fields above lay out.
    pub(super) queue: bool,
    pub(super) nav_logo_row: bool,
    pub(super) focus: PaneFocus,
    /// The Projects mode's overview is wanted: it is drawn as one pane over the preview's and the agent pane's, and the flag
    /// says whether it has the keys.
    pub(super) overview: Option<bool>,
    pub(super) mode: Mode,
    /// The words of the session held for placing in Projects mode, which the navigation pane's title says.
    pub(super) placing: &'a Option<String>,
    /// What the cursor's row says in Projects mode (`State::projects_cursor_row`): where the pane is too narrow for the row,
    /// it is shown whole at the pane's foot.
    pub(super) cursor_row: &'a Option<String>,
    pub(super) nav_prompt_line: &'a Option<(String, String)>,
    pub(super) lease_notice: Option<&'static str>,
    pub(super) nav_line: &'a Option<String>,
    pub(super) owed_line: &'a Option<String>,
    pub(super) status: &'a String,
    /// A word answering a person's action holds the status line (`StatusLine::is_held`), so the line outranks the pane's title on a border.
    pub(super) status_held: bool,
    pub(super) tree_empty: bool,
    pub(super) contrast_dim: bool,
    pub(super) concept_status: &'a String,
    pub(super) last_key: &'a Option<KeyCell>,
    pub(super) nav_spill_active: bool,
    pub(super) preview_name: &'a Option<String>,
    pub(super) pinned_preview_node_id: &'a Option<String>,
    pub(super) drawer: DrawerContent,
    pub(super) chat_body: Option<&'a crate::ui::drawer::chat::Body>,
    pub(super) chat_title: &'a str,
    /// What the Chat drawer's compose rows are made of, while it is shown with a channel to write to.
    pub(super) chat_compose: Option<&'a crate::ui::drawer::chat::ComposeText>,
    /// How many compose rows were drawn, for the records' body to leave room for.
    pub(super) chat_foot: u16,
    /// How far the drawn chat body scrolls, and the rows it had (`ChatDrawer::set_body_end`).
    pub(super) chat_body_end: (u16, u16),
    /// The Widgets drawer, while it is shown.
    pub(super) widgets: Option<&'a crate::ui::drawer::widgets::WidgetsPane>,
    pub(super) monitor_host_connected: bool,
    pub(super) monitor_host_label: &'a HostKey,
    pub(super) repl_input: &'a String,
    pub(super) repl_lines: &'a Vec<RtLine<'static>>,
    pub(super) repl_pkg_mode: bool,
    pub(super) help_state: &'a help::Help,
    pub(super) help_bindings: &'a KeyBindings,
    pub(super) help_context: &'a help::Context,
    pub(super) clock_now: chrono::NaiveDateTime,
    pub(super) battery: &'a Option<String>,
    pub(super) version_stamp: &'a String,
    pub(super) version_skew: bool,
    /// The standing mark of this computer's update, drawn after the stamp when there is one.
    pub(super) update_mark: Option<&'a sot_protocol::Mark>,
    /// The hub's count of new chat posts over every channel, drawn after the stamp when there is one.
    pub(super) new_posts: crate::ui::drawer::chat::NewPosts,
    pub(super) pty_screen: &'a vt100::Screen,
    pub(super) pane_overlay: &'a Vec<String>,
    pub(super) term_screen: Option<&'a vt100::Screen>,
    // written by the draw
    pub(super) owed_drawn: bool,
    pub(super) leaving_drawn: bool,
    pub(super) nav_scroll: u16,
    pub(super) preview_cells: ratatui::layout::Rect,
    pub(super) repl_cells: ratatui::layout::Rect,
    pub(super) new_pane_rects: PaneRects,
    pub(super) new_repl_scroll: u16,
    pub(super) repl_scrollback_cells: ratatui::layout::Rect,
    pub(super) repl_window: (usize, usize),
    pub(super) term_size_observed: (u16, u16),
    /// The text drawn on each tree row in view, by its place in the tree, and the prompt's pinned lines, joined: in Projects
    /// mode, where a place opens only once its whole address was drawn (`State::note_drawn_places`).
    pub(super) nav_drawn: Vec<(usize, String)>,
    pub(super) prompt_drawn: String,
}

impl ChromeView<'_> {
    pub(super) fn paint(
        &mut self,
        frame: &mut ratatui::Frame<'_>,
        tree_lines: Vec<NavRow>,
        nav_spill_segs_out: &mut Vec<NavSpillSeg>,
    ) {
        let ChromeView { focus, .. } = *self;
        let area = frame.area();
        // The open Queue is drawn in the panes as they are with no drawer. Beneath it the preview and the agent pane keep the
        // cells they have with the drawer, so neither is scrolled or resized by it.
        let (laid, bare) = self.geometry(area);
        let kept = [Slot::Preview, Slot::Llm].map(|slot| laid.rect_for(slot));
        let queue = crate::ui::overview::queue_rect(bare.rect_for(Slot::Preview), bare.rect_for(Slot::Llm));
        let (geom, nav_frame_rect, nav_rect, preview_rect, llm_rect, repl_rect) = self.pane_rects(if self.queue { bare } else { laid });

        // Style palette: borders are uniform gray; focus is
        // signalled only through title colour (cyan when the
        // pane has focus, gray otherwise). No per-pane border
        // colour means the wireframe stays internally
        // consistent.
        let border_style = Style::default().fg(Color::DarkGray);
        let focus_title_style = Style::default().fg(Color::LightCyan);
        let idle_title_style = Style::default().fg(Color::DarkGray);

        let nav_body = self.nav_body(nav_rect, preview_rect, tree_lines, nav_spill_segs_out);

        // Body widgets. No Block / borders
        // — we paint the frame ourselves below so the math is
        // exact and there are no double walls.
        self.export_pane_rects(nav_frame_rect, kept, repl_rect, queue);

        let repl_focus = focus == PaneFocus::Repl;
        let (repl_split, scroll_para, input_para) = self.repl_drawer_body(repl_rect, repl_focus);

        render_nav_widgets(frame, nav_body, nav_rect, self.nav_prompt_line.is_some());
        self.render_drawer_widgets(frame, repl_rect, scroll_para, input_para, repl_split);

        // Paint the wireframe directly into the buffer.
        // vlines/hlines drive the inner borders + corner
        // junctions; outer perimeter is always drawn. Each
        // border cell is written exactly once. The overview is one pane: no divider between the two panes it covers.
        let overview = self.overview.map(|keys| (if self.queue { queue } else { crate::ui::overview::overview_rect(preview_rect, llm_rect) }, keys));
        let divider = overview.filter(|((_, covers), _)| *covers).and_then(|_| [preview_rect, llm_rect].iter().map(|r| r.x + r.width).min());
        let vlines: Vec<u16> = geom.vlines.iter().copied().filter(|x| Some(*x) != divider).collect();
        let buf = frame.buffer_mut();
        draw_wireframe(
            buf,
            area,
            &vlines,
            &geom.hlines,
            geom.drawer_x_end,
            geom.llm_left_vline.filter(|x| Some(*x) != divider),
            border_style,
        );
        // Each pane's top edge is written once, by `paint_border_row`, over the wireframe: a cell no piece covers keeps
        // the wireframe's glyph, a junction included.
        let reserved = self.clock_spans(area);
        let status = (nav_frame_rect.width == 0).then(|| (cell_row(self.status).trim().to_string(), self.status_held)).filter(|(w, _)| !w.is_empty());
        for (slot, rect) in [
            (PaneFocus::NavTree, nav_frame_rect),
            (PaneFocus::Preview, preview_rect),
            (PaneFocus::Llm, llm_rect),
            (PaneFocus::Repl, repl_rect),
        ] {
            // The overview's one title stands where the preview's would, over the rectangle the two panes share.
            let (rect, overview) = match overview {
                Some(((frame, _), keys)) if slot == PaneFocus::Preview => (frame, Some(keys)),
                Some(((_, true), _)) if slot == PaneFocus::Llm => continue,
                _ => (rect, None),
            };
            if rect.width > 0 {
                let status = status.as_ref().filter(|_| slot == PaneFocus::Repl).map(|(w, held)| (w.as_str(), *held));
                self.paint_border_row(buf, area, rect, slot, overview, &reserved, status, focus_title_style, idle_title_style);
            }
        }

        self.paint_clock(buf, area, &reserved, idle_title_style);

        self.paint_version_stamp(buf, area, idle_title_style);

        self.paint_pane_terminals(buf, llm_rect, repl_rect, overview.is_some_and(|((_, covers), _)| covers));
    }

    /// The panes with the drawer as it is, and with none, where a maximized pane's place is the preview's. The widgets over the
    /// whole window are a drawer here and no maximized pane.
    fn geometry(&self, area: ratatui::layout::Rect) -> (LayoutGeom, LayoutGeom) {
        let ChromeView { layout_preset, drawer_open, drawer_full, maximize_slot, wall, .. } = *self;
        (compute(area, layout_preset, drawer_open, drawer_full, maximize_slot), compute(area, layout_preset, false, false, maximize_slot.filter(|_| !wall).map(|_| Slot::Preview)))
    }

    fn pane_rects(
        &self,
        geom: LayoutGeom,
    ) -> (LayoutGeom, ratatui::layout::Rect, ratatui::layout::Rect, ratatui::layout::Rect, ratatui::layout::Rect, ratatui::layout::Rect) {
        let nav_logo_row = self.nav_logo_row;
        // Inner divisions positioned by the user-configurable
        // settings (defaults 50/50, see settings.toml). Range
        // clamped to [10, 90] at parse time so the math here
        // can't degenerate.
        // Pane geometry — pure integer math, no Block borders.
        // Borders are drawn by us into the buffer below so every
        // shared edge is exactly one cell wide and junctions are
        // proper line-drawing characters. The "content" rects
        // are the interior of each quadrant (no border cells).
        //
        //   col 0 = outer left   col mid_col = inner vertical   col last = outer right
        //   row 0 = outer top    row mid_row = inner horizontal row last = outer bottom
        // Preset-driven geometry.
        // Each named slot gets a rect; vlines/hlines drive the
        // wireframe + title positioning. Maximisation collapses
        // every other slot + every inner border so the focused
        // pane absorbs the area; zero-sized siblings' paint
        // paths no-op (the pty.open/resize guard at
        // `cols >= 2 && rows >= 2` similarly keeps the BL
        // backend safe). Toggle: Ctrl+z. A leave's line restores the
        // panes (`maximize_slot`).
        // Names preserved so the rest of the closure reads
        // unchanged: nav = old TL (left column), preview = old
        // TR (middle column), llm = old BL (rightmost column
        // in the 3-col layout), repl = old BR (bottom drawer).
        // `nav_frame_rect` is the pane as laid out (title and focus border
        // hang off it); `nav_rect` is what the tree body may use -- one
        // row shorter when the wordmark owns the first row.
        let nav_frame_rect = geom.rect_for(Slot::Nav);
        let nav_rect = if nav_logo_row && nav_frame_rect.height > 1 {
            ratatui::layout::Rect {
                y: nav_frame_rect.y + 1,
                height: nav_frame_rect.height - 1,
                ..nav_frame_rect
            }
        } else {
            nav_frame_rect
        };
        let preview_rect = geom.rect_for(Slot::Preview);
        let llm_rect = geom.rect_for(Slot::Llm);
        let repl_rect = geom.rect_for(Slot::Repl);
        (geom, nav_frame_rect, nav_rect, preview_rect, llm_rect, repl_rect)
    }

    fn export_pane_rects(
        &mut self,
        nav_frame_rect: ratatui::layout::Rect,
        [preview, llm]: [ratatui::layout::Rect; 2],
        repl_rect: ratatui::layout::Rect,
        queue: (ratatui::layout::Rect, bool),
    ) {
        // The preview slot still needs its content cell rect
        // exported for the wgpu preview-layer surface.
        self.preview_cells = preview;
        // Drawer cell rect, exported for the Ctrl+M monitor chart quad.
        self.repl_cells = repl_rect;
        // Cache the four pane content rects for between-frame
        // hit-testing (mouse wheel → which pane scrolls).
        self.new_pane_rects = PaneRects { nav: nav_frame_rect, preview, llm, repl: repl_rect, queue, preview_px: (0, 0) };
    }

    fn repl_drawer_body(
        &mut self,
        repl_rect: ratatui::layout::Rect,
        repl_focus: bool,
    ) -> (ReplDrawerLayout, Paragraph<'static>, Paragraph<'static>) {
        let ChromeView { repl_input, repl_lines, repl_pkg_mode, new_repl_scroll, .. } = *self;
        // The input wraps at the drawer's width and takes the rows it needs, up to the cap the layout sets; past the cap
        // its last rows show, so the cursor stays in view.
        let mut input_rt_lines = crate::ui::drawer::repl::presentation::input_lines(
            repl_input, repl_pkg_mode, repl_focus, repl_rect.width as usize,
        );
        let repl_split = ReplPresentation::<Quad>::drawer_layout(
            repl_rect, input_rt_lines.len().min(u16::MAX as usize) as u16, repl_lines.len(), new_repl_scroll,
        );
        let (start, end) = repl_split.window;
        let scroll_para = Paragraph::new(repl_lines[start..end].to_vec());
        let hidden = input_rt_lines.len().saturating_sub(repl_split.input.height as usize);
        let input_para = Paragraph::new(input_rt_lines.split_off(hidden));
        self.new_repl_scroll = repl_split.scroll;
        self.repl_scrollback_cells = repl_split.scrollback;
        self.repl_window = repl_split.window;
        (repl_split, scroll_para, input_para)
    }

    fn render_drawer_widgets(
        &mut self,
        frame: &mut ratatui::Frame<'_>,
        repl_rect: ratatui::layout::Rect,
        scroll_para: Paragraph<'static>,
        input_para: Paragraph<'static>,
        repl_split: ReplDrawerLayout,
    ) {
        let ChromeView { drawer, chat_body, chat_compose, widgets, help_state, help_bindings, .. } = *self;
        if let Some(widgets) = widgets {
            let lines = widgets.lines((repl_rect.width as usize, repl_rect.height as usize));
            frame.render_widget(Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }), repl_rect);
        }
        if let Some(body) = chat_body.filter(|_| drawer == DrawerContent::Chat) {
            let (width, height) = (repl_rect.width as usize, repl_rect.height as usize);
            self.chat_body_end = (body.scroll_end(width, height), repl_rect.height);
            let lines: Vec<RtLine> = body.rows(width, height).into_iter().map(|(text, tone)| match tone {
                Tone::Words => RtLine::from(text),
                Tone::Row | Tone::Cursor => RtLine::from(Span::styled(text, tree_row_style(tone == Tone::Cursor))),
            }).collect();
            frame.render_widget(Paragraph::new(lines), repl_rect);
        }
        if let Some(text) = chat_compose.filter(|_| drawer == DrawerContent::Chat) {
            let rows = crate::ui::drawer::chat::compose_rows(text, repl_rect.width as usize, repl_rect.height as usize);
            let n = rows.len() as u16;
            let foot = ratatui::layout::Rect { y: repl_rect.y + repl_rect.height - n, height: n, ..repl_rect };
            frame.render_widget(Paragraph::new(rows.join("\n")), foot);
            self.chat_foot = n;
        }
        if drawer == DrawerContent::Help {
            help::render(frame, repl_rect, help_state, help_bindings);
        }
        if drawer == DrawerContent::Repl {
            frame.render_widget(scroll_para, repl_split.scrollback);
            frame.render_widget(input_para, repl_split.input);
        }
    }

    /// A pane's name and its title for its top border: the name, and what the pane says after it. With the keys in the pane
    /// the name is the help context's (`Preview · text`) and the title is only what the name does not say (the preview's
    /// file and its pin, the Monitor's host, the Chat drawer's channel and state, the session held for placing); without them
    /// it is the pane's own short name, and the title also says what the keys' name would (`nav · mode: Files`, `repl · julia`).
    fn pane_words(&self, slot: PaneFocus) -> (String, Title) {
        let ChromeView { focus, drawer, mode, preview_name, pinned_preview_node_id, monitor_host_connected, monitor_host_label, chat_title, widgets, help_context, placing, .. } = *self;
        let words = |s: &str| cell_row(s).trim().to_string();
        let plain = |text: String| Title { text, keep: String::new(), how: Cut::End };
        let keys = focus == slot;
        let (short, own) = match slot {
            PaneFocus::NavTree => ("nav", plain(match placing {
                Some(held) => words(held),
                None if keys => String::new(),
                None => format!("mode: {}", mode.label()),
            })),
            PaneFocus::Llm => ("llm", Title::none()),
            PaneFocus::Preview => {
                let pinned = pinned_preview_node_id.is_some();
                ("preview", match preview_name {
                    Some(name) => Title { text: words(name), keep: if pinned { " · [pinned *]".into() } else { String::new() }, how: Cut::Middle },
                    None => plain(if pinned { "[pinned *]".into() } else { String::new() }),
                })
            }
            PaneFocus::Repl => match drawer {
                DrawerContent::Terminal => ("terminal", Title::none()),
                DrawerContent::Monitor => ("monitor", plain(words(&format!("{monitor_host_label}{}", if monitor_host_connected { "" } else { " [not connected]" })))),
                DrawerContent::Help => ("help", Title::none()),
                DrawerContent::Widgets => ("widgets", plain(words(&widgets.map(|w| w.title()).unwrap_or_default()))),
                DrawerContent::Chat => ("chat", plain(words(chat_title.trim_start().strip_prefix("chat · ").unwrap_or(chat_title)))),
                DrawerContent::Closed | DrawerContent::Repl => ("repl", if keys { Title::none() } else { plain("julia".into()) }),
            },
        };
        if keys { (help_context.title(), own) } else { (short.to_string(), own) }
    }

    /// One pane's top border row: its name, its title and, with the keys in the pane, the hint of its keys, and for the
    /// drawer, while the nav pane that carries it is not laid out (a full-height or maximized drawer), the status line. The
    /// cells are the pane's interior less what `reserved` (the clock and the battery) takes of the row; `border_row::fit`
    /// says what shows. Nothing is written over a cell no piece covers.
    fn paint_border_row(
        &self,
        buf: &mut ratatui::buffer::Buffer,
        area: ratatui::layout::Rect,
        rect: ratatui::layout::Rect,
        slot: PaneFocus,
        overview: Option<bool>,
        reserved: &[(u16, String)],
        status: Option<(&str, bool)>,
        focus_title_style: Style,
        idle_title_style: Style,
    ) {
        let y = rect.y.saturating_sub(1);
        let start = rect.x + 1;
        let mut end = (rect.x + rect.width).saturating_sub(1);
        if y == area.y {
            end = reserved.iter().map(|(x, _)| *x).fold(end, u16::min);
        }
        let cells = end.saturating_sub(start) as usize;
        let keys = overview.unwrap_or(self.focus == slot);
        let (help_context, help_bindings) = (self.help_context, self.help_bindings);
        let page = if help_context.queue { "queue" } else { "overview" };
        let (name, title) = if overview.is_some() { (page.to_string(), Title::none()) } else { self.pane_words(slot) };
        let fitted = border_row::fit(cells, &name, &title, status, |room| keys.then(|| help::border(help_context, help_bindings, room)).flatten());
        write_title(buf, start, y, &fitted.left, cells as u16, if keys { focus_title_style } else { idle_title_style });
        if let Some((at, text)) = fitted.status {
            write_title(buf, start + at as u16, y, &text, cells as u16 - at as u16, Style::default().fg(Color::LightGreen));
        }
    }

    /// The clock and the battery as `paint_clock` writes them, each with its first cell: the cells on the top row that no
    /// other painter may write.
    fn clock_spans(&self, area: ratatui::layout::Rect) -> Vec<(u16, String)> {
        let ChromeView { clock_now, battery, .. } = *self;
        // Right-aligned on the top edge, one cell inside the outer-right corner glyph; none where the window is too narrow
        // to fit it, and the battery sits left of the clock with a one-cell gap, none where it would meet the left border.
        let clock = format!(" {} ", clock_label(clock_now, area.width));
        let clock_cells = clock.chars().count() as u16;
        if area.width <= clock_cells + 2 {
            return Vec::new();
        }
        let clock_x = area.x + area.width - 1 - clock_cells;
        let battery = battery.as_deref().map(|b| format!(" {b} ")).filter(|b| clock_x > area.x + b.chars().count() as u16 + 1);
        let battery_at = battery.as_ref().map(|b| clock_x - b.chars().count() as u16);
        battery_at.zip(battery).into_iter().chain([(clock_x, clock)]).collect()
    }

    /// The clock and the battery (`clock_spans`), in the style of an idle pane title; the clock repaints about once a second
    /// from the idle loop's `about_to_wait` deadline.
    fn paint_clock(&self, buf: &mut ratatui::buffer::Buffer, area: ratatui::layout::Rect, spans: &[(u16, String)], idle_title_style: Style) {
        for (x, label) in spans {
            write_title(buf, *x, area.y, label, label.chars().count() as u16, idle_title_style);
        }
    }

    fn paint_version_stamp(
        &self,
        buf: &mut ratatui::buffer::Buffer,
        area: ratatui::layout::Rect,
        idle_title_style: Style,
    ) {
        let ChromeView { version_stamp, version_skew, update_mark, new_posts, .. } = *self;
        // FE/BE version stamp, left-aligned on the BOTTOM outer edge
        // — the mirror of the `nav · mode:` title on the top edge,
        // same `write_title` treatment and the same two-cell inset
        // from the corner glyph. Sits ON the border line; the session
        // strip is a pixel overlay one row lower, so the two don't
        // fight for the same cells.
        //
        // Dark gray when FE and BE agree, yellow when they don't:
        // the halves drift independently (rebuild one, forget the
        // other), and a skew you have to read character-by-character
        // to notice isn't surfaced at all.
        {
            let stamp_cells = version_stamp.chars().count() as u16;
            let bot_y = area.y + area.height - 1;
            // Same guard shape as the clock: skip entirely rather
            // than smear a truncated version across the corner when
            // the window is too narrow to hold it.
            if area.width > stamp_cells + 2 {
                write_title(
                    buf,
                    area.x + 2,
                    bot_y,
                    &version_stamp,
                    stamp_cells,
                    if version_skew {
                        Style::default().fg(Color::Yellow)
                    } else {
                        idle_title_style
                    },
                );
                // The count of new chat posts, on the same row: one border cell after the stamp, a space either side,
                // in the count's own ink, and drawn only where it fits before the row's last two cells.
                let mut after = area.x + 2 + stamp_cells + 1;
                let total = crate::ui::chrome::strip_count(new_posts);
                if !total.is_empty() {
                    let cells = total.chars().count() as u16 + 1;
                    if after + cells + 2 <= area.x + area.width {
                        // The space either side stays the border's; a mention's badge is filled between them.
                        write_title(buf, after, bot_y, " ", 1, Style::default());
                        write_title(buf, after + 1, bot_y, &total[1..], cells - 2, count_style(&total));
                        write_title(buf, after + cells - 1, bot_y, " ", 1, Style::default());
                        after += cells + 1;
                    }
                }
                // The update's mark, on the same row: one border cell after the stamp (or after the count), a space either
                // side of its words as the stamp has, and the row's last two cells (one border cell and the corner) left
                // alone. It takes the words that fit that room whole (`update_mark_words`) and is not drawn where the
                // stamp is not. Nothing else is laid out for it: it overwrites border cells only.
                if let Some(mark) = update_mark {
                    let x = after;
                    let room = (area.x + area.width).saturating_sub(x + 2);
                    if let Some(words) = update_mark_words(mark, room.saturating_sub(2)) {
                        let style = match mark.kind {
                            sot_protocol::MarkKind::Coming => idle_title_style,
                            sot_protocol::MarkKind::Ready => Style::default().fg(Color::LightGreen),
                            sot_protocol::MarkKind::Warning => Style::default().fg(Color::Yellow),
                        };
                        write_title(buf, x, bot_y, &format!(" {words} "), room, style);
                    }
                }
            }
        }
    }

    fn paint_pane_terminals(
        &mut self,
        buf: &mut ratatui::buffer::Buffer,
        llm_rect: ratatui::layout::Rect,
        repl_rect: ratatui::layout::Rect,
        llm_covered: bool,
    ) {
        let ChromeView { pty_screen, pane_overlay, drawer, term_screen, mut term_size_observed, .. } = *self;
        // LLM pane: paint the vt100 terminal grid into the
        // BL content rect. Walk every cell of the emulator
        // screen at (row, col), look up its glyph + colour,
        // and write into the chrome buffer at the matching
        // (llm_rect.x + col, llm_rect.y + row). The emulator
        // was sized to llm_rect earlier, so the grid fits
        // exactly. Under the overview the pane keeps its size and draws nothing: the overview's own pane is blank until its page
        // has drawn.
        if !llm_covered {
            paint_terminal(buf, llm_rect, &pty_screen);
        }
        // ADR 0030 §8 "Where it is shown", widened by ADR 0045
        // decision 1 (Codex review): overlays the persistent reason
        // line, and under it the discarded-input count, whenever
        // either is set —
        // whatever `pty_screen` actually painted underneath,
        // including a checkpointed client's own now-STALE frozen
        // content (a live failure/retry must never hide behind
        // real-but-old output), not only the dead-uncheckpointed
        // fallback to the (usually blank, unrelated) tmux screen
        // this originally covered.
        if llm_rect.width > 2 && !llm_covered {
            for (row, line) in pane_overlay.iter().enumerate().take(llm_rect.height as usize) {
                let line = pane_overlay_row(line, llm_rect.width.saturating_sub(2) as usize);
                write_title(
                    buf,
                    llm_rect.x + 1,
                    llm_rect.y + row as u16,
                    &line,
                    llm_rect.width - 2,
                    Style::default().fg(Color::Yellow),
                );
            }
        }
        // G3: local terminal drawer — paint its vt100 grid into the
        // drawer rect (same renderer as the LLM pane). Record the
        // rect so the PTY can be resized to match after the closure.
        if drawer == DrawerContent::Terminal && repl_rect.width > 0 {
            if let Some(scr) = term_screen {
                paint_terminal(buf, repl_rect, scr);
            }
            term_size_observed = (repl_rect.width, repl_rect.height);
        }
        // (The active-workspace indicator is now the bottom session
        // strip — all sessions, active centered + bold — drawn as a
        // pixel-positioned overlay after this ratatui pass via
        // `session_strip_lines`. It supersedes the old single
        // centered marker that used to paint here.)
        self.term_size_observed = term_size_observed;
    }
}

fn render_nav_widgets(
    frame: &mut ratatui::Frame<'_>,
    nav_body: NavBody,
    nav_rect: ratatui::layout::Rect,
    prompt_open: bool,
) {
        let NavBody { list_h: nav_list_h, pinned: nav_pinned, header, tree, foot } = nav_body;
        // Render content widgets into the interior content
        // rects (no borders). The drawer's REPL scrollback + input
        // only render when the drawer is actually showing the REPL;
        // when it shows the Terminal (G3) the vt100 grid is painted
        // into `repl_rect` after the wireframe instead.
        frame.render_widget(header.1, header.0);
        frame.render_widget(tree.1, tree.0);
        frame.render_widget(foot.1, foot.0);
        frame.render_widget(
            Paragraph::new(
                nav_pinned
                    .iter()
                    .map(|r| RtLine::from(Span::styled(r.clone(), if prompt_open { Style::default().fg(Color::Yellow).add_modifier(ratatui::style::Modifier::BOLD) } else { Style::default().fg(Color::LightGreen) })))
                    .collect::<Vec<_>>(),
            ),
            ratatui::layout::Rect {
                y: nav_rect.y + nav_list_h as u16,
                height: nav_pinned.len() as u16,
                ..nav_rect
            },
        );
}

#[cfg(test)]
#[cfg_attr(feature = "test-window-progress", allow(unused_imports, dead_code, reason = "the harness=false native targets run none of these tests"))]
#[path = "view_tests.rs"]
mod tests;
