//! The Widgets drawer: how the shown session's jobs are going, and on its key's second press every session's over the whole window
//! (the wall, which one widget's full card has too), from the widgets of the sessions' folders (rows' contract, Widgets) as the lists of the connected computers have them.
//! Nothing is asked for it but the pictures in view while it is shown. Where the hub's release has a page for the drawer and the window
//! can show one, that page draws it (`page.rs`), and what is here is not drawn.

mod body;
mod figures;
mod large_words;
mod page;
#[cfg(all(test, feature = "test-window-progress"))]
mod native_fixture_tests;
mod pictures;
mod small_copy;

use std::ops::ControlFlow::{self, Break, Continue};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::ui::input::keypress::{KeyCell, KeyPress};
use crate::ui::render::cells::CellQuad;
use crate::ui::*;
use body::{Body, CellSpan, Figure, Group, Size, Step, WidgetKey};
use large_words::LargeWords;
use pictures::Pictures;
use sot_protocol::WidgetForm;

/// A tile's ground and its edge: the marked one's is wider, and a failed one's is the red of its words.
const GROUND: (u8, u8, u8) = (0x0D, 0x12, 0x20);
const EDGE: (u8, u8, u8) = (0x26, 0x2D, 0x3D);
const MARK: (u8, u8, u8) = (0x3B, 0x8E, 0xEA);
/// How far a tile's ground reaches below its last row, in rows, into the free one under it.
const BELOW: f32 = 0.5;

pub(in crate::ui) struct WidgetsPane {
    body: Body,
    pictures: Pictures<Quad>,
    large: LargeWords,
    /// The pictures of the last layout, each with its rectangle, and the drawer that clips them.
    placed: Vec<(WidgetKey, ScreenRect)>,
    clip: ScreenRect,
    /// The hub's page draws the drawer (`page.rs`), so nothing is drawn here but its title.
    paged: bool,
    /// The other computers' sessions as the hub was last told them for that page, `None` where its connection was told none.
    told: Option<Vec<sot_protocol::SessionWidgets>>,
    /// The session whose drawer that page drew last.
    of: Option<WsKey>,
    /// How often that page has been told to go one level out, whether it shows a full card, whether it answers, and the words of one that
    /// does not.
    back: u32,
    card: bool,
    /// Whether that page has full cards at all: an older hub's has none.
    cards: bool,
    answers: page::Answers,
    held_up: Option<String>,
}

impl WidgetsPane {
    pub(in crate::ui) fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let none = ScreenRect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        Self { body: Body::default(), pictures: Pictures::new(wake, small_copy::child()), large: LargeWords::default(), placed: Vec::new(), clip: none, paged: false, told: None, of: None, back: 0, card: false, cards: false, answers: page::Answers::default(), held_up: None }
    }

    /// The drawer's text in `size`.
    pub(in crate::ui) fn lines(&self, size: Size) -> Vec<RtLine<'static>> {
        if self.paged {
            return Vec::new();
        }
        self.body.lines(size, unix_now(), |key| self.pictures.refused(key))
    }

    /// What the drawer's border says after its name: that its page does not answer, or `Body::title`.
    pub(in crate::ui) fn title(&self) -> String {
        self.held_up.clone().unwrap_or_else(|| self.body.title())
    }

    /// The larger words, for the frame's text pass.
    pub(in crate::ui) fn areas(&self) -> Vec<crate::ui::render::text::ExtraArea<'_>> {
        self.large.areas()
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
    /// The sessions with widgets on every computer the window is connected to, in the strip's order, and the shown one, or that alone.
    fn widget_groups(&self, wall: bool) -> Vec<Group> {
        let hub = self.monitor_host();
        self.row_presentation.keys().iter()
            .filter(|(host, slug)| self.hosts.host_connected.get(host) == Some(&true) && (wall || self.shows_session(host, [Some(slug), None])))
            .filter_map(|key| {
                let (host, slug) = key;
                let row = self.row_directory.rows(host)?.iter().find(|row| row.slug == *slug)?;
                if row.widgets.is_empty() && !self.shows_session(host, [Some(slug), None]) { return None; }
                Some(Group {
                    key: key.clone(),
                    name: self.row_presentation.label(host, slug).unwrap_or(slug).to_string(),
                    computer: (*host != hub).then(|| host_label(&self.hosts.declared_host, host).to_string()),
                    state: self.row_presentation.state(host, slug).map(|(state, _)| state.to_string()).unwrap_or_default(),
                    widgets: row.widgets.clone(),
                })
            })
            .collect()
    }

    /// The tiles for the frame about to be drawn, while the drawer is shown.
    pub(in crate::ui) fn refresh_widgets(&mut self) {
        if self.drawer_drawn() != DrawerContent::Widgets {
            return self.widgets.large.clear();
        }
        let wall = self.layout_help.every_session();
        let of = self.active_ws_key();
        let of = self.row_presentation.label(&of.0, &of.1).unwrap_or_default().to_string();
        let groups = self.widget_groups(wall);
        self.widgets.body.refresh(groups, wall, of, unix_now());
        self.widgets.paged = self.widgets_paged();
        self.widgets.held_up = self.widgets.answers.late(Instant::now()).then(|| {
            format!("a widget's page holds up the cards: close this with {} and open it again", self.bindings.first_label(Action::ToggleWidgetsDrawer))
        });
    }

    /// The figures of the drawer at `rect`, of `size` cells: the rectangles of its tiles, bars and plots; its pictures and its larger
    /// words are placed for the pass, and the next picture that is missing is asked for.
    pub(in crate::ui) fn layout_widgets(&mut self, rect: ScreenRect, size: Size) -> Vec<CellQuad> {
        let (cell_w, cell_h, scale) = (self.canvas.cell_w(), self.canvas.cell_h(), self.canvas.cell_h() / BASE_CELL_H);
        let px = |span: CellSpan| ScreenRect {
            x: rect.x + span.x as f32 * cell_w, y: rect.y + span.y as f32 * cell_h, w: span.w as f32 * cell_w, h: span.h as f32 * cell_h,
        };
        if self.widgets.paged {
            self.widgets.large.clear();
            self.widgets.placed.clear();
            return Vec::new();
        }
        let WidgetsPane { body, pictures, large, placed, clip, .. } = &mut self.widgets;
        (*clip, *placed) = (rect, Vec::new());
        let (mut quads, mut view, mut words) = (Vec::new(), Vec::new(), Vec::new());
        for (figure, span, color) in body.figures(size) {
            let slot = px(span);
            // A figure of more than one row stands a little within them, so two under each other do not touch.
            let inset = (0.15 * cell_h).round();
            let slot = if span.h > 1 { ScreenRect { y: slot.y + inset, h: slot.h - 2.0 * inset, ..slot } } else { slot };
            match figure {
                Figure::Ground { marked, failed } => {
                    let (edge, pen) = if marked { (MARK, 2.0) } else { (if failed { color } else { EDGE }, 1.0) };
                    let (at, pen) = (px(span), (pen * scale).round().max(1.0));
                    let (y, h) = (at.y.round(), (at.h + BELOW * cell_h).round());
                    quads.push(((at.x, y, at.w, h), GROUND));
                    let (right, foot) = (at.x + at.w - pen, y + h - pen);
                    quads.extend([(at.x, y, at.w, pen), (at.x, foot, at.w, pen), (at.x, y, pen, h), (right, y, pen, h)].map(|at| (at, edge)));
                }
                Figure::Words(text) => words.push((text, px(span), color)),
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
        let text_scale = self.canvas.scale() * self.canvas.text_scale_mult();
        self.canvas.shape(|fonts| large.layout(fonts, text_scale, rect, words));
        // A picture is held while its widget is in its computer's list, whether or not this drawer shows it.
        let (rows, up) = (&self.row_directory, &self.hosts.host_connected);
        let listed = |((host, slug), name): &WidgetKey| {
            up.get(host) == Some(&true) && rows.rows(host).is_some_and(|rows| rows.iter().any(|row| row.slug == *slug && row.widgets.iter().any(|w| w.name == *name)))
        };
        pictures.keep(listed, |key| view.iter().any(|(shown, ..)| shown == key));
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
        if self.drawer_drawn() != DrawerContent::Widgets || placed.is_empty() || scissor_px(*clip, surface).is_none() {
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

    /// The wall is closed, the session's own drawer is as it was, and the pane that had the keys has them again.
    fn close_wall(&mut self) {
        let base = self.settings.resolve_preset(self.monitor_aspect);
        self.layout_help.close_wall(base).apply(self, None);
    }

    pub(in crate::ui) fn scroll_widgets(&mut self, rows: i64) {
        self.widgets.body.scroll(rows, self.widgets_size());
        self.window.request_redraw();
    }

    /// Enter: the marked widget's session is shown, with the keys in its agent pane; of an image, with the file in the preview
    /// and the keys there. The wall ends with the keys gone from it, and the session's own drawer is as it was left. A session that cannot be shown is refused in words and nothing moves.
    fn go_to_marked_widget(&mut self) {
        if let Some((key, widget)) = self.widgets.body.marked().map(|(key, widget)| (key.clone(), widget.clone())) {
            self.go_to_widget(key, widget);
        }
    }

    /// The hub's page asks for the same, naming the widget's session by its computer's name and its row's id there.
    pub(in crate::ui) fn go_to_paged_widget(&mut self, computer: &str, workspace: &str, name: &str) {
        let of = |(host, slug): &WsKey| {
            let row = self.row_directory.rows(host)?.iter().find(|row| row.slug == *slug && row.workspace_id == workspace)?;
            row.widgets.iter().find(|widget| widget.name == name && host_label(&self.hosts.declared_host, host) == computer).cloned()
        };
        match self.row_presentation.keys().iter().find_map(|key| Some((key.clone(), of(key)?))) {
            Some((key, widget)) => self.go_to_widget(key, widget),
            None => self.status.set("widgets \u{b7} this window has no such session now"),
        }
    }

    fn go_to_widget(&mut self, (host, slug): WsKey, widget: sot_protocol::Widget) {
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

/// A key in the drawer: the mark, the scroll, Enter, and Escape, which goes back to the navigation pane, of the wall closes it, and of
/// a full card leads to the small ones.
pub(in crate::ui) fn widgets_key(state: &mut State, key: KeyPress<'_>, label: KeyCell) -> ControlFlow<()> {
    let size = state.widgets_size();
    let page = (size.1 / 2).max(1) as i64;
    match key.action {
        Some(Action::WidgetsNext) => state.widgets.body.step(Step::Right, size),
        Some(Action::WidgetsPrev) => state.widgets.body.step(Step::Left, size),
        Some(Action::WidgetsDown) => state.widgets.body.step(Step::Down, size),
        Some(Action::WidgetsUp) => state.widgets.body.step(Step::Up, size),
        Some(Action::ScrollPageDown) => state.scroll_widgets(page),
        Some(Action::ScrollPageUp) => state.scroll_widgets(-page),
        Some(Action::WidgetsOpen) if !key.event.repeat => state.go_to_marked_widget(),
        Some(Action::ReturnNav) if !key.event.repeat && state.widgets_card_open() => state.widgets_page_goes_back(),
        Some(Action::ReturnNav) if !key.event.repeat && state.layout_help.wall() => state.close_wall(),
        Some(Action::ReturnNav) if !key.event.repeat => state.set_focus(PaneFocus::NavTree),
        _ => return Continue(()),
    }
    state.last_key = Some(label);
    state.window.request_redraw();
    Break(())
}
