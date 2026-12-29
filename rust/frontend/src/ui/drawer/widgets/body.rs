//! What the Widgets drawer shows, in cells: tiles, one for each widget, of the shown session alone or, on the wall, of every session.
//! One layout places them for the text, the figures, the mark and the scroll. Pure: the text lines go to the chrome, the figures (a
//! bar, a plot, a picture), the grounds and the larger words to the pixel layout.

use std::collections::BTreeMap;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use sot_protocol::{Widget, WidgetForm, WidgetState};
use unicode_width::UnicodeWidthStr;

use crate::ui::chrome::{cell_row, cut, Cut};
use crate::ui::WsKey;

/// The narrowest a tile is beside another and the widest it is drawn, in cells; one that has a row of its own is as narrow as the
/// drawer.
const NARROWEST: usize = 28;
const WIDEST: usize = 48;
/// The fewest rows of a plot and of a picture, in the drawer and on the wall, and the most rows a drawer's one row of tiles is
/// stretched to for them.
const PLOT_ROWS: usize = 3;
const PICTURE_ROWS: [usize; 2] = [6, 4];
const TALLEST: usize = 16;
/// The rows larger words stand in, and how much larger they are.
const BIG_ROWS: usize = 2;
pub(in crate::ui) const BIG: f32 = 1.5;
/// What stands where there is no widget: one sentence, and the line that sets one.
const NONE: [&str; 3] = [
    "This session has no widget; a job sets one in its project's folder with a line such as",
    "No session has a widget; a job sets one in its project's folder with a line such as",
    "  sot-fe widget progress 3 10 --label epoch",
];

/// A session and the widgets of its folder.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct Group {
    pub(in crate::ui) key: WsKey,
    pub(in crate::ui) name: String,
    /// The computer it runs on, where that is not the hub.
    pub(in crate::ui) computer: Option<String>,
    /// The session's own work state, by the registry's word.
    pub(in crate::ui) state: String,
    pub(in crate::ui) widgets: Vec<Widget>,
}

/// A widget's identity in the window: its session and its name.
pub(in crate::ui) type WidgetKey = (WsKey, String);
/// The drawer's cells, across and down.
pub(in crate::ui) type Size = (usize, usize);

/// The parts of the wall, in their order: what needs a person first. The Widgets page tells its cards' states the same way (`stateOf` in
/// `widgets.js`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::ui) enum Part { Failed, Asks, Stopped, Running, Idle, Done }

impl Part {
    /// The part of `widget`, whose session's own work state is `state`; none for one that was done on another day, which shows no more.
    fn of(widget: &Widget, state: &str, now: u64) -> Option<Part> {
        Some(match widget.state {
            Some(WidgetState::Failed) => Part::Failed,
            Some(WidgetState::Done) if day(widget.at) != day(now) => return None,
            _ if widget.stopped(now) => Part::Stopped,
            Some(WidgetState::Asks) => Part::Asks,
            _ if state == "blocked" => Part::Asks,
            Some(WidgetState::Done) => Part::Done,
            Some(WidgetState::Idle) => Part::Idle,
            None => Part::Running,
        })
    }

    /// The part's word after a count of `n`, in the title and on the wall.
    fn words(self, n: usize) -> &'static str {
        match self {
            Part::Failed => "failed",
            Part::Asks if n == 1 => "waits for you",
            Part::Asks => "wait for you",
            Part::Stopped => "stopped updating",
            Part::Running => "running",
            Part::Idle => "idle",
            Part::Done => "done",
        }
    }

    /// The color of a tile's words and of its figure.
    fn ink(self) -> (Color, (u8, u8, u8)) {
        match self {
            Part::Failed => (Color::LightRed, (0xF1, 0x4C, 0x4C)),
            Part::Running | Part::Asks => (Color::White, (0x3B, 0x8E, 0xEA)),
            Part::Idle => (Color::Gray, (0x7E, 0x8A, 0xA1)),
            Part::Done => (Color::White, (0x2B, 0xC0, 0x7E)),
            Part::Stopped => (Color::DarkGray, (0x50, 0x56, 0x5E)),
        }
    }
}

struct Tile {
    key: WidgetKey,
    session: String,
    computer: Option<String>,
    widget: Widget,
    part: Part,
}

/// A tile where it stands: the row of tiles it is in, and its cells, the first row counted from the list's.
#[derive(Clone, Copy)]
struct Placed { tile: usize, line: usize, col: usize, x: usize, top: usize, w: usize, h: usize }

/// A rectangle in the drawer's cells; `y` can be above the drawer's first row or past its last, where the scroll cuts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct CellSpan {
    pub(in crate::ui) x: usize,
    pub(in crate::ui) y: i64,
    pub(in crate::ui) w: usize,
    pub(in crate::ui) h: usize,
}

#[derive(Debug, PartialEq)]
pub(in crate::ui) enum Figure<'a> {
    /// The tile's ground: whether it has the mark, and whether its job failed.
    Ground { marked: bool, failed: bool },
    /// How much of the whole is done, from 0 to 1.
    Bar(f64),
    Plot(&'a [f64]),
    /// The picture of an image widget: whose, the file and the time of its widget's write.
    Picture { key: WidgetKey, file: &'a str, at: u64 },
    /// Words [`BIG`] times as large as the text around them.
    Words(String),
}

/// How long ago a widget was written.
fn ago(secs: u64) -> String {
    match secs {
        0..=59 => "now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        _ => format!("{} h ago", secs / 3600),
    }
}

/// How long a bar has left, no more exact than a pace is: past ten minutes to five of them, then to the hour, then to the day.
fn time_left(secs: u64) -> String {
    let (minutes, hours) = (secs as f64 / 60.0, secs as f64 / 3600.0);
    match minutes {
        m if m < 10.0 => format!("about {} min left", m.round().max(1.0)),
        m if m < 90.0 => format!("about {} min left", (m / 5.0).round() * 5.0),
        _ if hours < 48.0 => format!("about {} h left", hours.round()),
        _ => format!("about {} days left", (hours / 24.0).round()),
    }
}

/// A number as a person reads it: at most six digits that say something, and an exponent only where it needs one.
fn number(n: f64) -> String {
    let size = n.abs();
    if size != 0.0 && !(1e-4..1e9).contains(&size) {
        return format!("{n:.3e}");
    }
    let whole_digits = if size < 1.0 { 0 } else { size.log10() as usize + 1 };
    let text = format!("{n:.*}", 6usize.saturating_sub(whole_digits));
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text }
}

/// The day of the Unix second `at` on this computer.
fn day(at: u64) -> chrono::NaiveDate {
    chrono::DateTime::from_timestamp(at as i64, 0).unwrap_or_default().with_timezone(&chrono::Local).date_naive()
}

/// The time of day of the Unix second `at` on this computer, with its day where that is not today's, and past a week the date alone: whole,
/// and what of it a narrow tile has room for. The Widgets page says the same (`clock` in `widgets.js`).
fn clock(at: u64, now: u64) -> [String; 2] {
    let local = |secs: u64| chrono::DateTime::from_timestamp(secs as i64, 0).unwrap_or_default().with_timezone(&chrono::Local);
    let (at, now) = (local(at), local(now));
    let time = at.format("%-I:%M %p").to_string();
    let day = match (now.date_naive() - at.date_naive()).num_days() {
        ..=0 => return [time.clone(), time],
        1 => "yesterday".to_string(),
        2..=6 => at.format("%a").to_string(),
        _ => { let date = at.format("%b %-d").to_string(); return [date.clone(), date] }
    };
    [format!("{day} {time}"), day]
}

fn with_unit(text: String, unit: &Option<String>) -> String {
    match unit {
        Some(unit) => format!("{text} {unit}"),
        None => text,
    }
}

/// What a widget says in words; a picture says nothing.
fn words(widget: &Widget) -> String {
    let words = match &widget.form {
        WidgetForm::Value { text, unit } => with_unit(text.clone(), unit),
        WidgetForm::Progress { value, of } => format!("{} of {}", number(*value), number(*of)),
        WidgetForm::Series { points, unit } => points.last().map_or("no numbers yet".into(), |last| with_unit(number(*last), unit)),
        WidgetForm::Image { .. } => String::new(),
        WidgetForm::Page => "this window cannot show it".into(),
    };
    cell_row(&words).into_owned()
}

/// The tiles, the marked one and the first row shown.
#[derive(Default)]
pub(in crate::ui) struct Body {
    tiles: Vec<Tile>,
    /// Every session's, over the whole window; else the shown session's alone, whose name is `of`.
    wall: bool,
    of: String,
    /// The marked widget, and its place among the tiles for when it is gone.
    mark: Option<WidgetKey>,
    at: usize,
    top: usize,
}

/// Where the mark goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Step { Left, Right, Up, Down }

impl Body {
    /// The tiles as this frame has them, at the Unix second `now`: by part, and in a part in the order of `groups` and their
    /// widgets, so a tile moves only when its part changes. The mark stays on its widget; where that is gone, on the one now in its
    /// place. Another session's, or the wall for a session's, begins at its first.
    pub(in crate::ui) fn refresh(&mut self, groups: Vec<Group>, wall: bool, of: String, now: u64) {
        if (self.wall, &self.of) != (wall, &of) {
            (self.wall, self.of, self.mark, self.at, self.top) = (wall, of, None, 0, 0);
        }
        self.tiles = groups.into_iter().flat_map(|Group { key, name, computer, state, widgets }| {
            widgets.into_iter().filter_map(move |widget| Some(Tile {
                key: (key.clone(), widget.name.clone()), session: name.clone(), computer: computer.clone(), part: Part::of(&widget, &state, now)?, widget,
            }))
        }).collect();
        self.tiles.sort_by_key(|tile| tile.part);
        self.at = self.tiles.iter().position(|tile| Some(&tile.key) == self.mark.as_ref()).unwrap_or(self.at);
        self.mark_at(self.at);
    }

    fn mark_at(&mut self, at: usize) {
        self.at = at.min(self.tiles.len().saturating_sub(1));
        self.mark = self.tiles.get(self.at).map(|tile| tile.key.clone());
    }

    pub(in crate::ui) fn marked(&self) -> Option<(&WsKey, &Widget)> {
        self.tiles.get(self.at).map(|tile| (&tile.key.0, &tile.widget))
    }

    /// What the drawer's border says after its name: whose widgets, and on the wall how many are in each part that has any.
    pub(in crate::ui) fn title(&self) -> String {
        if !self.wall {
            return self.of.clone();
        }
        let counts = [Part::Failed, Part::Asks, Part::Stopped, Part::Running, Part::Idle, Part::Done].into_iter()
            .map(|part| (self.count(part), part)).filter(|(n, _)| *n > 0).map(|(n, part)| (n, part.words(n)));
        std::iter::once("every session".to_string()).chain(counts.map(|(n, word)| format!("{n} {word}"))).collect::<Vec<_>>().join(" · ")
    }

    /// How many are in a part: tiles, or of those that wait for a person, the sessions.
    fn count(&self, part: Part) -> usize {
        let of = self.tiles.iter().filter(|tile| tile.part == part);
        if part == Part::Asks { of.map(|tile| &tile.key.0).collect::<std::collections::HashSet<_>>().len() } else { of.count() }
    }

    /// The rows above a tile's content: its session's name on the wall, and its label.
    fn head(&self) -> usize {
        1 + usize::from(self.wall)
    }

    /// The rows of a widget's words: larger ones in the drawer, and on the wall those of a text, which is all it has.
    fn word_rows(&self, widget: &Widget) -> usize {
        match widget.form {
            WidgetForm::Image { .. } => 0,
            WidgetForm::Value { .. } => BIG_ROWS,
            WidgetForm::Page => 1,
            _ if self.wall => 1,
            _ => BIG_ROWS,
        }
    }

    /// The fewest rows a tile takes: a row is kept free under the bar of a job that runs for the time left, so a tile does not
    /// grow as that comes.
    fn rows_of(&self, widget: &Widget) -> usize {
        self.head() + self.word_rows(widget) + match widget.form {
            WidgetForm::Value { .. } | WidgetForm::Page => 0,
            WidgetForm::Progress { .. } => 1 + usize::from(widget.state.is_none()),
            WidgetForm::Series { .. } => PLOT_ROWS,
            WidgetForm::Image { .. } => PICTURE_ROWS[usize::from(self.wall)],
        }
    }

    /// Every tile's place, and on the wall each part's line. The tiles of a row are as high as the highest needs, and there is one
    /// free row under each row of them.
    fn placed(&self, (width, height): Size) -> (Vec<Placed>, Vec<(usize, Part)>) {
        let most = ((width + 1) / (NARROWEST + 1)).max(1);
        let across = if self.wall { most } else { most.min(self.tiles.len()).max(1) };
        let w = ((width + 1) / across).saturating_sub(1).min(WIDEST);
        let (mut placed, mut parts, mut top, mut line, mut tile) = (Vec::new(), Vec::new(), 0, 0, 0);
        let chunks: Vec<&[Tile]> = if self.wall { self.tiles.chunk_by(|a, b| a.part == b.part).collect() } else { vec![&self.tiles] };
        for chunk in chunks {
            if self.wall {
                parts.push((top, chunk[0].part));
                top += 1;
            }
            for row in chunk.chunks(across) {
                let least = row.iter().map(|tile| self.rows_of(&tile.widget)).max().unwrap_or(0);
                let figures = row.iter().any(|tile| matches!(tile.widget.form, WidgetForm::Series { .. } | WidgetForm::Image { .. }));
                let h = if !self.wall && figures && self.tiles.len() <= across { least.max(height.min(TALLEST)) } else { least };
                for col in 0..row.len() {
                    placed.push(Placed { tile, line, col, x: col * (w + 1), top, w, h });
                    tile += 1;
                }
                (top, line) = (top + h + 1, line + 1);
            }
        }
        (placed, parts)
    }

    /// Moves the mark: left and right through the tiles in their order, up and down to the tile above or below it. It is shown
    /// whole, with its part's line above it.
    pub(in crate::ui) fn step(&mut self, step: Step, size: Size) {
        let (placed, parts) = self.placed(size);
        let Some(from) = placed.get(self.at).copied() else { return };
        let to = match step {
            Step::Left => self.at.saturating_sub(1),
            Step::Right => self.at + 1,
            Step::Up | Step::Down => {
                let line = if step == Step::Down { from.line + 1 } else { from.line.wrapping_sub(1) };
                placed.iter().rev().find(|p| p.line == line && p.col <= from.col).map_or(self.at, |p| p.tile)
            }
        };
        self.mark_at(to);
        let at = placed[self.at];
        let first = if parts.iter().any(|(top, _)| top + 1 == at.top) { at.top - 1 } else { at.top };
        self.top = self.first_row(size).min(first).max((at.top + at.h).saturating_sub(size.1)).min(at.top);
    }

    /// Scrolls by `rows`, up where negative; the mark stays where it is.
    pub(in crate::ui) fn scroll(&mut self, rows: i64, size: Size) {
        self.top = (self.first_row(size) as i64 + rows).max(0) as usize;
        self.top = self.first_row(size);
    }

    /// The first row shown: never past the last tile's end.
    fn first_row(&self, size: Size) -> usize {
        let rows = self.placed(size).0.last().map_or(0, |last| last.top + last.h);
        self.top.min(rows.saturating_sub(size.1))
    }

    /// The text at the Unix second `now`, which wraps where there is no widget. `refused` is what stands in the place of a picture
    /// that cannot be shown.
    pub(in crate::ui) fn lines(&self, size: Size, now: u64, refused: impl Fn(&WidgetKey) -> Option<&'static str>) -> Vec<Line<'static>> {
        if self.tiles.is_empty() {
            return vec![Line::from(NONE[usize::from(self.wall)]), Line::from(NONE[2])];
        }
        let (placed, parts) = self.placed(size);
        let mut rows = Rows { first: self.first_row(size), rows: vec![BTreeMap::new(); size.1] };
        for (top, part) in parts {
            rows.put(top, 0, size.0, part.words(self.count(part)), Style::default().fg(Color::Gray));
        }
        for at in &placed {
            self.tile_text(&mut rows, at, now, &refused);
        }
        rows.lines()
    }

    fn tile_text(&self, rows: &mut Rows, at: &Placed, now: u64, refused: impl Fn(&WidgetKey) -> Option<&'static str>) {
        let Tile { key, session, computer, widget, part } = &self.tiles[at.tile];
        let (x, w, ink) = (at.x + 1, at.w.saturating_sub(2), part.ink().0);
        let plain = |color| Style::default().fg(color);
        let old = *part == Part::Stopped;
        let muted = if old { Color::DarkGray } else { Color::Gray };
        let age = ago(now.saturating_sub(widget.read_at()));
        let mut row = at.top;
        if self.wall {
            let room = rows.put_right(row, x, w, &age, plain(Color::DarkGray));
            let name = if old { Color::DarkGray } else { Color::LightCyan };
            let used = rows.put(row, x, room, session, plain(name).add_modifier(Modifier::BOLD));
            if let Some(computer) = computer {
                rows.put(row, x + used + 1, room.saturating_sub(used + 1), computer, plain(muted));
            }
            row += 1;
        }
        let (said, since, said_ink) = match widget.state {
            // on the wall the part's line says the rest
            _ if old => (if self.wall { "since" } else { "no update since" }, widget.read_at(), Color::Yellow),
            Some(WidgetState::Failed) => ("failed", widget.at, Color::LightRed),
            Some(WidgetState::Done) => ("done", widget.at, Color::LightGreen),
            Some(WidgetState::Asks) => ("waits for you", widget.at, Color::White),
            Some(WidgetState::Idle) => ("idle", widget.at, Color::Gray),
            None => ("", now, Color::DarkGray),
        };
        let mut room = w;
        for when in clock(since, now) {
            if !said.is_empty() && room == w { room = rows.put_right(row, x, w, &format!("{said} {when}"), plain(said_ink)); }
        }
        rows.put(row, x, room, if widget.label.is_empty() { &widget.name } else { &widget.label }, plain(muted));
        row += 1;
        if let WidgetForm::Image { file } = &widget.form {
            if let Some(why) = refused(key) {
                rows.put(row, x, w, &format!("{file} {why}"), plain(ink));
            }
        } else if !self.large(widget, w) {
            rows.put(self.words_row(at, widget), x, w, &words(widget), plain(ink));
        }
        if let (WidgetForm::Progress { .. }, None) = (&widget.form, widget.state) {
            rows.put(row + self.word_rows(widget) + 1, x, w, &widget.ends.and_then(|ends| ends.checked_sub(now)).filter(|left| *left > 0).map(time_left).unwrap_or_default(), plain(muted));
        }
    }

    /// The words of `widget` are drawn larger in `w` cells: where they are given the rows for it and fit whole.
    fn large(&self, widget: &Widget, w: usize) -> bool {
        self.word_rows(widget) == BIG_ROWS && (words(widget).width() as f32 * BIG).ceil() as usize <= w
    }

    /// The first row of a tile's words: under its label, and of a series at the tile's foot.
    fn words_row(&self, at: &Placed, widget: &Widget) -> usize {
        match widget.form {
            WidgetForm::Series { .. } => at.top + at.h - self.word_rows(widget),
            _ => at.top + self.head(),
        }
    }

    /// The tiles in view as figures: each one's ground, and over it its bar, its plot or its picture, and its larger words, each
    /// with its place and color.
    pub(in crate::ui) fn figures(&self, size: Size) -> Vec<(Figure<'_>, CellSpan, (u8, u8, u8))> {
        let first = self.first_row(size);
        let mut out = Vec::new();
        for at in self.placed(size).0.into_iter().filter(|p| p.top + p.h > first && p.top < first + size.1) {
            let Tile { key, widget, part, .. } = &self.tiles[at.tile];
            let ((ink, paint), w, y) = (part.ink(), at.w.saturating_sub(2), |row: usize| row as i64 - first as i64);
            out.push((Figure::Ground { marked: at.tile == self.at, failed: *part == Part::Failed }, CellSpan { x: at.x, y: y(at.top), w: at.w, h: at.h }, paint));
            let (head, said) = (self.head(), self.word_rows(widget));
            let (figure, row, h) = match &widget.form {
                WidgetForm::Value { .. } | WidgetForm::Page => (None, 0, 0),
                WidgetForm::Progress { value, of } => (Some(Figure::Bar(if *of > 0.0 { (value / of).clamp(0.0, 1.0) } else { 0.0 })), head + said, 1),
                WidgetForm::Series { points, .. } => (Some(Figure::Plot(points)), head, at.h - head - said),
                WidgetForm::Image { file } => (Some(Figure::Picture { key: key.clone(), file, at: widget.at }), head, at.h - head),
            };
            out.extend(figure.map(|figure| (figure, CellSpan { x: at.x + 1, y: y(at.top + row), w, h }, paint)));
            if self.large(widget, w) {
                out.push((Figure::Words(words(widget)), CellSpan { x: at.x + 1, y: y(self.words_row(&at, widget)), w, h: BIG_ROWS }, rgb(ink)));
            }
        }
        out
    }
}

/// The color larger words are drawn in for `ink`, as the chrome draws it.
fn rgb(ink: Color) -> (u8, u8, u8) {
    crate::ui::render::cells::ratatui_color_to_rgb(Some(ink)).unwrap_or((220, 220, 220))
}

/// The rows of the drawer's text in view, each its pieces by the cell they begin at.
struct Rows { first: usize, rows: Vec<BTreeMap<usize, Span<'static>>> }

impl Rows {
    /// Writes `text` at the list's row `row` from cell `x`, cut with a mark where it is wider than `w`; the cells it takes.
    fn put(&mut self, row: usize, x: usize, w: usize, text: &str, style: Style) -> usize {
        let text = cut(&cell_row(text), w, Cut::End);
        let used = text.width();
        if let Some(cells) = row.checked_sub(self.first).and_then(|row| self.rows.get_mut(row)).filter(|_| used > 0) {
            cells.insert(x, Span::styled(text, style));
        }
        used
    }

    /// Writes `text` at the right end of the `w` cells from `x`, where it leaves what stands at their left a few; the cells left.
    fn put_right(&mut self, row: usize, x: usize, w: usize, text: &str, style: Style) -> usize {
        let used = text.width();
        if used == 0 || used + 9 > w {
            return w;
        }
        self.put(row, x + w - used, used, text, style);
        w - used - 1
    }

    fn lines(self) -> Vec<Line<'static>> {
        self.rows.into_iter().map(|pieces| {
            let (mut at, mut spans) = (0, Vec::new());
            for (x, span) in pieces {
                spans.push(Span::raw(" ".repeat(x.saturating_sub(at))));
                at = x.max(at) + span.content.width();
                spans.push(span);
            }
            Line::from(spans)
        }).collect()
    }
}

#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
