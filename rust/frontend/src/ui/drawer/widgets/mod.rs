//! The Widgets drawer: how every session's jobs are going, from the widgets of the sessions' folders (rows' contract, Widgets) as
//! the lists of the connected computers have them. Nothing is asked for it but the pictures in view while it is shown.

mod body;
mod figures;
#[cfg(all(test, feature = "test-window-progress"))]
mod native_fixture_tests;
mod pictures;
mod small_copy;

use std::ops::ControlFlow::{self, Break, Continue};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::ui::input::keypress::{KeyCell, KeyPress};
use crate::ui::render::cells::CellQuad;
use crate::ui::*;
use body::{Body, CellSpan, Figure, Group, Size, WidgetKey};
use pictures::Pictures;
use sot_protocol::WidgetForm;

/// The marked widget's ground, and the bar at its left edge.
const MARK: (u8, u8, u8) = (0x24, 0x28, 0x2E);
const MARK_BAR: (u8, u8, u8) = (0x1D, 0x9B, 0xD1);

pub(in crate::ui) struct WidgetsPane {
    body: Body,
    pictures: Pictures<Quad>,
    /// The pictures of the last layout, each with its rectangle, and the drawer that clips them.
    placed: Vec<(WidgetKey, ScreenRect)>,
    clip: ScreenRect,
}

impl WidgetsPane {
    pub(in crate::ui) fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let none = ScreenRect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        Self { body: Body::default(), pictures: Pictures::new(wake, small_copy::child()), placed: Vec::new(), clip: none }
    }

    /// The drawer's text in `size`.
    pub(in crate::ui) fn lines(&self, size: Size) -> Vec<RtLine<'static>> {
        self.body.lines(size, unix_now(), |key| self.pictures.refused(key))
    }

    /// Whether a reply named `ask` (`OutgoingReq::FigureGet`'s url) is of a picture this drawer asked for.
    pub(in crate::ui) fn asked(ask: &str) -> bool {
        Pictures::<Quad>::owns(ask)
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

impl State {
    /// The sessions with widgets on every computer the window is connected to, in the strip's order.
    fn widget_groups(&self) -> Vec<Group> {
        let hub = self.monitor_host();
        self.row_presentation.keys().iter()
            .filter(|(host, _)| self.hosts.host_connected.get(host) == Some(&true))
            .filter_map(|key| {
                let (host, slug) = key;
                let row = self.row_directory.rows(host)?.iter().find(|row| row.slug == *slug && !row.widgets.is_empty())?;
                Some(Group {
                    key: key.clone(),
                    name: self.row_presentation.label(host, slug).unwrap_or(slug).to_string(),
                    computer: (*host != hub).then(|| host_label(&self.hosts.declared_host, host).to_string()),
                    widgets: row.widgets.clone(),
                })
            })
            .collect()
    }

    /// The drawer's list for the frame about to be drawn, while the drawer is shown.
    pub(in crate::ui) fn refresh_widgets(&mut self) {
        if self.layout_help.drawer() == DrawerContent::Widgets {
            let groups = self.widget_groups();
            self.widgets.body.refresh(groups);
        }
    }

    /// The figures of the drawer at `rect`, of `size` cells: the rectangles of its bars and plots; its pictures are
    /// placed for the pass, and the next one that is missing is asked for.
    pub(in crate::ui) fn layout_widgets(&mut self, rect: ScreenRect, size: Size) -> Vec<CellQuad> {
        let (cell_w, cell_h, scale) = (self.canvas.cell_w(), self.canvas.cell_h(), self.canvas.cell_h() / BASE_CELL_H);
        let px = |span: CellSpan| ScreenRect {
            x: rect.x + span.x as f32 * cell_w, y: rect.y + span.y as f32 * cell_h, w: span.w as f32 * cell_w, h: span.h as f32 * cell_h,
        };
        let WidgetsPane { body, pictures, placed, clip } = &mut self.widgets;
        (*clip, *placed) = (rect, Vec::new());
        let mut quads = Vec::new();
        if let Some(mark) = body.mark_span(size).map(px) {
            quads.push(((mark.x, mark.y, mark.w, mark.h), MARK));
            quads.push(((mark.x, mark.y, (2.0 * scale).round().max(1.0), mark.h), MARK_BAR));
        }
        let mut view = Vec::new();
        for (figure, span, color) in body.figures(size, unix_now()) {
            let slot = px(span);
            // A figure of more than one row stands a little within them, so two under each other do not touch.
            let inset = (0.15 * cell_h).round();
            let slot = if span.h > 1 { ScreenRect { y: slot.y + inset, h: slot.h - 2.0 * inset, ..slot } } else { slot };
            match figure {
                Figure::Bar(part) => quads.extend(figures::bar(slot, part, color)),
                Figure::Plot(points) => quads.extend(figures::plot(slot, points, (1.5 * scale).round().max(1.0), color)),
                Figure::Picture { key, file, at } => {
                    if let Some(quad) = pictures.shown(&key) {
                        placed.push((key.clone(), figures::fitted(quad.size_px, slot)));
                    }
                    view.push((key, file.to_string(), at));
                }
            }
        }
        pictures.keep(|key| body.has(key), |key| view.iter().any(|(shown, ..)| shown == key));
        let ask = pictures.ask(view.iter().map(|(key, file, at)| (key, file.as_str(), *at)), Instant::now());
        if let Some((((host, slug), name), url)) = ask {
            let file = view.iter().find(|(key, ..)| *key == ((host.clone(), slug.clone()), name.clone())).map(|(_, file, _)| file.clone()).unwrap_or_default();
            let ask = OutgoingReq::FigureGet { url: url.clone(), node_id: format!("files:{file}"), workspace_id: Some(slug) };
            if self.send_to(&host, ask).is_err() {
                self.widgets.pictures.arrived(&url, None, Instant::now());
            }
        }
        quads.into_iter().filter_map(|(at, color)| figures::within(rect, at, color)).collect()
    }

    /// The reply to a picture's ask: its file, or none.
    pub(in crate::ui) fn on_widget_picture(&mut self, ask: &str, file: Option<(&str, Vec<u8>)>) {
        self.widgets.pictures.arrived(ask, file, Instant::now());
        self.window.request_redraw();
    }

    /// The small copies that have come, made textures.
    pub(in crate::ui) fn settle_widget_pictures(&mut self) {
        let (device, queue, pipeline) = (self.gpu.device(), self.gpu.queue(), self.brushes.pipeline());
        if self.widgets.pictures.drain(|copy| Quad::from_rgba8(device, queue, pipeline, &copy.rgba, copy.w, copy.h).ok(), Instant::now()) {
            self.pacer.mark_dirty();
        }
    }

    /// The drawer's pictures, clipped to it.
    pub(in crate::ui) fn paint_widget_pictures(&self, rpass: &mut wgpu::RenderPass<'_>) -> Result<()> {
        use crate::ui::render::scissor::{scissor_px, set_scissor};
        let WidgetsPane { pictures, placed, clip, .. } = &self.widgets;
        let surface = (self.gpu.config().width, self.gpu.config().height);
        if self.layout_help.drawer() != DrawerContent::Widgets || placed.is_empty() || scissor_px(*clip, surface).is_none() {
            return Ok(());
        }
        set_scissor(rpass, *clip, surface);
        for (key, rect) in placed {
            if let Some(quad) = pictures.shown(key) {
                quad.render(self.gpu.queue(), self.brushes.pipeline(), rpass, *rect, surface)?;
            }
        }
        rpass.set_scissor_rect(0, 0, surface.0, surface.1);
        Ok(())
    }

    fn widgets_size(&self) -> Size {
        (self.pane_rects.repl.width as usize, self.pane_rects.repl.height as usize)
    }

    pub(in crate::ui) fn scroll_widgets(&mut self, rows: i64) {
        self.widgets.body.scroll(rows, self.widgets_size());
        self.window.request_redraw();
    }

    /// Enter: the marked widget's session is shown, with the keys in its agent pane; of an image, with the file in the preview
    /// and the keys there. A session that cannot be shown is refused in words and nothing moves.
    fn go_to_marked_widget(&mut self) {
        let Some(((host, slug), widget)) = self.widgets.body.marked().map(|(key, widget)| (key.clone(), widget.clone())) else { return };
        let file = match widget.form { WidgetForm::Image { file } => Some(file), _ => None };
        if !self.shows_session(&host, [Some(&slug), None]) && !self.switch_to_workspace(host, Some(slug), None, true) {
            return;
        }
        if let Some(file) = file {
            self.drive_same_ws_open(&file);
            self.layout_help.uncover_preview();
            self.set_focus(PaneFocus::Preview);
        } else {
            let effect = self.layout_help.reveal_agent();
            layout_help::finish_agent_reveal(effect, self, None);
        }
        self.window.request_redraw();
    }
}

/// A key in the drawer: the mark, the scroll, Enter, and Escape back to the navigation pane.
pub(in crate::ui) fn widgets_key(state: &mut State, key: KeyPress<'_>, label: KeyCell) -> ControlFlow<()> {
    let size = state.widgets_size();
    let page = (size.1 / 2).max(1) as i64;
    match key.action {
        Some(Action::WidgetsNext) => state.widgets.body.step(true, size),
        Some(Action::WidgetsPrev) => state.widgets.body.step(false, size),
        Some(Action::ScrollPageDown) => state.scroll_widgets(page),
        Some(Action::ScrollPageUp) => state.scroll_widgets(-page),
        Some(Action::WidgetsOpen) if !key.event.repeat => state.go_to_marked_widget(),
        Some(Action::ReturnNav) if !key.event.repeat => state.set_focus(PaneFocus::NavTree),
        _ => return Continue(()),
    }
    state.last_key = Some(label);
    state.window.request_redraw();
    Break(())
}
