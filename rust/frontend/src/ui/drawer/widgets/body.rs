//! What the Widgets drawer shows, in cells: the sessions with widgets in the strip's order, each with its widgets under it, the
//! mark and the scroll. Pure: the text lines go to the chrome, the figures (a bar, a plot, a picture) to the pixel layout.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use sot_protocol::{Widget, WidgetForm, WidgetState};
use unicode_width::UnicodeWidthStr;

use crate::ui::chrome::{cell_row, cut, Cut};
use crate::ui::WsKey;

/// A widget not written for this long is old: dim, with how long ago.
const OLD_SECS: u64 = sot_protocol::WIDGET_RUNS_SECS;
/// The rows of a plot and of a picture.
const PLOT_ROWS: usize = 3;
const PICTURE_ROWS: usize = 6;
/// The widest a figure is drawn, in cells; the narrowest, below which every widget is one row of words; and the room a figure
/// leaves the words.
const FIGURE_CELLS: usize = 40;
const LEAST_FIGURE_CELLS: usize = 6;
const WORDS_CELLS: usize = 16;
/// What stands where no session has a widget: one sentence, and the line that sets one.
const NONE: [&str; 2] = ["No session has a widget; a job sets one in its project's folder with a line such as", "  sot-fe widget progress 3 10 --label epoch"];

/// A session and the widgets of its folder.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct Group {
    pub(in crate::ui) key: WsKey,
    pub(in crate::ui) name: String,
    /// The computer it runs on, where that is not the hub.
    pub(in crate::ui) computer: Option<String>,
    pub(in crate::ui) widgets: Vec<Widget>,
}

/// A widget's identity in the window: its session and its name.
pub(in crate::ui) type WidgetKey = (WsKey, String);
/// The drawer's cells, across and down.
pub(in crate::ui) type Size = (usize, usize);

/// One thing of the list at its rows: a session's line, or one of its widgets.
struct Placed<'a> {
    group: &'a Group,
    widget: Option<&'a Widget>,
    top: usize,
    rows: usize,
}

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
    /// How much of the whole is done, from 0 to 1.
    Bar(f64),
    Plot(&'a [f64]),
    /// The picture of an image widget: whose, the file and the time of its widget's write.
    Picture { key: WidgetKey, file: &'a str, at: u64 },
}

/// The columns of a drawer `width` cells wide: the label's, the figure's and the words'.
struct Columns { label: (usize, usize), figure: Option<(usize, usize)>, words: usize }

fn columns(width: usize) -> Columns {
    let label = (2, (width / 4).clamp(4, 24));
    let next = label.0 + label.1 + 2;
    let figure = width.saturating_sub(next + 2 + WORDS_CELLS).min(FIGURE_CELLS);
    if figure < LEAST_FIGURE_CELLS {
        return Columns { label, figure: None, words: next };
    }
    Columns { label, figure: Some((next, figure)), words: next + figure + 2 }
}

fn rows_of(widget: &Widget, width: usize) -> usize {
    match widget.form {
        WidgetForm::Series { .. } if columns(width).figure.is_some() => PLOT_ROWS,
        WidgetForm::Image { .. } if columns(width).figure.is_some() => PICTURE_ROWS,
        _ => 1,
    }
}

/// How long ago, for a widget that is old at `now`.
fn age(widget: &Widget, now: u64) -> Option<String> {
    let secs = now.saturating_sub(widget.at);
    (secs >= OLD_SECS).then(|| if secs < 3600 { format!("{}m ago", secs / 60) } else { format!("{}h ago", secs / 3600) })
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

fn with_unit(text: String, unit: &Option<String>) -> String {
    match unit {
        Some(unit) => format!("{text} {unit}"),
        None => text,
    }
}

/// What a widget says in words beside its figure.
fn words(widget: &Widget) -> String {
    match &widget.form {
        WidgetForm::Value { text, unit } => with_unit(text.clone(), unit),
        WidgetForm::Progress { value, of } => format!("{} of {}", number(*value), number(*of)),
        WidgetForm::Series { points, unit } => points.last().map_or("no numbers yet".into(), |last| with_unit(number(*last), unit)),
        WidgetForm::Image { file } => file.clone(),
    }
}

/// The color of a widget's words and of its figure: red where its job failed, and dim, in either case, where it is old.
pub(in crate::ui) fn color(widget: &Widget, now: u64) -> (Color, (u8, u8, u8)) {
    match (widget.state == Some(WidgetState::Failed), age(widget, now).is_some()) {
        (true, false) => (Color::LightRed, (0xF1, 0x4C, 0x4C)),
        (true, true) => (Color::Red, (0x7A, 0x2C, 0x2C)),
        (false, false) => (Color::White, (0x3B, 0x8E, 0xEA)),
        (false, true) => (Color::DarkGray, (0x50, 0x56, 0x5E)),
    }
}

/// The list, the marked widget and the first row shown.
#[derive(Default)]
pub(in crate::ui) struct Body {
    groups: Vec<Group>,
    /// The marked widget, and its place in the list for when it is gone.
    mark: Option<WidgetKey>,
    at: usize,
    top: usize,
}

impl Body {
    /// The list as this frame has it. The mark stays on its widget; where that is gone, on the one now in its place.
    pub(in crate::ui) fn refresh(&mut self, groups: Vec<Group>) {
        self.groups = groups;
        let keys = self.keys();
        self.at = self.mark.as_ref().and_then(|mark| keys.iter().position(|key| key == mark)).unwrap_or(self.at).min(keys.len().saturating_sub(1));
        self.mark = keys.into_iter().nth(self.at);
    }

    fn keys(&self) -> Vec<WidgetKey> {
        self.groups.iter().flat_map(|group| group.widgets.iter().map(|widget| (group.key.clone(), widget.name.clone()))).collect()
    }

    pub(in crate::ui) fn marked(&self) -> Option<(&WsKey, &Widget)> {
        let (key, name) = self.mark.as_ref()?;
        let group = self.groups.iter().find(|group| group.key == *key)?;
        group.widgets.iter().find(|widget| widget.name == *name).map(|widget| (key, widget))
    }

    pub(in crate::ui) fn has(&self, key: &WidgetKey) -> bool {
        self.groups.iter().any(|group| group.key == key.0 && group.widgets.iter().any(|widget| widget.name == key.1))
    }

    fn placed(&self, width: usize) -> Vec<Placed<'_>> {
        let mut top = 0;
        let mut out = Vec::new();
        for group in &self.groups {
            for widget in std::iter::once(None).chain(group.widgets.iter().map(Some)) {
                let rows = widget.map_or(1, |widget| rows_of(widget, width));
                out.push(Placed { group, widget, top, rows });
                top += rows;
            }
        }
        out
    }

    fn is_marked(&self, placed: &Placed<'_>) -> bool {
        self.mark.as_ref().is_some_and(|(key, name)| placed.group.key == *key && placed.widget.is_some_and(|widget| widget.name == *name))
    }

    /// Moves the mark one widget down or up and shows it whole, with its session's line above the first.
    pub(in crate::ui) fn step(&mut self, down: bool, (width, height): Size) {
        let keys = self.keys();
        self.at = if down { (self.at + 1).min(keys.len().saturating_sub(1)) } else { self.at.saturating_sub(1) };
        self.mark = keys.into_iter().nth(self.at);
        let placed = self.placed(width);
        let Some(i) = placed.iter().position(|p| self.is_marked(p)) else { return };
        let first = if placed[i - 1].widget.is_none() { placed[i - 1].top } else { placed[i].top };
        let end = placed[i].top + placed[i].rows;
        self.top = self.first_row((width, height)).min(first).max(end.saturating_sub(height)).min(placed[i].top);
    }

    /// Scrolls by `rows`, up where negative; the mark stays where it is.
    pub(in crate::ui) fn scroll(&mut self, rows: i64, size: Size) {
        self.top = (self.first_row(size) as i64 + rows).max(0) as usize;
        self.top = self.first_row(size);
    }

    /// The first row shown: never past the list's end.
    fn first_row(&self, (width, height): Size) -> usize {
        let rows = self.placed(width).last().map_or(0, |last| last.top + last.rows);
        self.top.min(rows.saturating_sub(height))
    }

    /// The drawer's text at the Unix second `now`, which wraps where nothing is listed. `refused` is what stands in the place of a
    /// picture that cannot be shown.
    pub(in crate::ui) fn lines(&self, (width, height): Size, now: u64, refused: impl Fn(&WidgetKey) -> Option<&'static str>) -> Vec<Line<'static>> {
        if self.groups.is_empty() {
            return NONE.map(Line::from).to_vec();
        }
        let (first, cols) = (self.first_row((width, height)), columns(width));
        let mut lines = vec![Line::default(); height];
        for placed in self.placed(width) {
            let Some(line) = placed.top.checked_sub(first).and_then(|row| lines.get_mut(row)) else { continue };
            let spans = match placed.widget {
                None => session_line(placed.group),
                Some(widget) => {
                    let refused = matches!(widget.form, WidgetForm::Image { .. }).then(|| refused(&(placed.group.key.clone(), widget.name.clone())));
                    widget_line(widget, &cols, now, self.is_marked(&placed), refused.flatten())
                }
            };
            *line = fit(spans, width);
        }
        lines
    }

    /// The figures of the widgets in view, each with its place and color.
    pub(in crate::ui) fn figures(&self, size: Size, now: u64) -> Vec<(Figure<'_>, CellSpan, (u8, u8, u8))> {
        let Some((x, w)) = columns(size.0).figure else { return Vec::new() };
        self.in_view(size)
            .filter_map(|(placed, y)| {
                let widget = placed.widget?;
                let figure = match &widget.form {
                    WidgetForm::Value { .. } => return None,
                    WidgetForm::Progress { value, of } => Figure::Bar(if *of > 0.0 { (value / of).clamp(0.0, 1.0) } else { 0.0 }),
                    WidgetForm::Series { points, .. } => Figure::Plot(points),
                    WidgetForm::Image { file } => Figure::Picture { key: (placed.group.key.clone(), widget.name.clone()), file, at: widget.at },
                };
                Some((figure, CellSpan { x, y, w, h: placed.rows }, color(widget, now).1))
            })
            .collect()
    }

    /// The rows of the marked widget, where any is in view.
    pub(in crate::ui) fn mark_span(&self, size: Size) -> Option<CellSpan> {
        self.in_view(size).find(|(placed, _)| self.is_marked(placed)).map(|(placed, y)| CellSpan { x: 0, y, w: size.0, h: placed.rows })
    }

    fn in_view(&self, (width, height): Size) -> impl Iterator<Item = (Placed<'_>, i64)> {
        let first = self.first_row((width, height));
        self.placed(width).into_iter().filter(move |p| p.top + p.rows > first && p.top < first + height).map(move |p| {
            let y = p.top as i64 - first as i64;
            (p, y)
        })
    }
}

fn session_line(group: &Group) -> Vec<Span<'static>> {
    let mut spans = vec![Span::styled(cell_row(&group.name).into_owned(), Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD))];
    if let Some(computer) = &group.computer {
        spans.push(Span::styled(format!("  {}", cell_row(computer)), Style::default().fg(Color::Gray)));
    }
    spans
}

fn widget_line(widget: &Widget, cols: &Columns, now: u64, marked: bool, refused: Option<&str>) -> Vec<Span<'static>> {
    let (ink, _) = color(widget, now);
    let old = age(widget, now);
    let label = if widget.label.is_empty() { &widget.name } else { &widget.label };
    let label = cut(&cell_row(label), cols.label.1, Cut::End);
    let label_ink = if marked { Color::LightYellow } else if ink == Color::White { Color::Gray } else { ink };
    let words = refused.map_or_else(|| words(widget), |why| format!("{} {why}", words(widget)));
    // The words of a figure stand after it, and in its place where there is none.
    let at = match (&widget.form, cols.figure) {
        (_, None) => cols.words,
        (WidgetForm::Value { .. }, Some((x, _))) => x,
        (_, Some((x, _))) if refused.is_some() => x,
        _ => cols.words,
    };
    let start = cols.label.0 + label.width();
    let mut spans = vec![
        Span::raw(" ".repeat(cols.label.0)),
        Span::styled(label, Style::default().fg(label_ink)),
        Span::raw(" ".repeat(at.saturating_sub(start).max(1))),
        Span::styled(cell_row(&words).into_owned(), Style::default().fg(ink)),
    ];
    match widget.state {
        Some(WidgetState::Done) => spans.push(Span::styled("  ✓ done", Style::default().fg(if old.is_some() { ink } else { Color::LightGreen }))),
        Some(WidgetState::Failed) => spans.push(Span::styled("  failed", Style::default().fg(ink))),
        None => {}
    }
    if let Some(old) = old {
        spans.push(Span::styled(format!("  {old}"), Style::default().fg(ink)));
    }
    spans
}

/// `spans` within `width` cells, the last one that does not fit cut with a mark.
fn fit(spans: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let mut room = width;
    let mut out = Vec::new();
    for span in spans {
        if room == 0 { break }
        let text = cut(&span.content, room, Cut::End);
        let whole = text.width() == span.content.width();
        room = if whole { room - text.width() } else { 0 };
        out.push(Span::styled(text, span.style));
    }
    Line::from(out)
}

#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
