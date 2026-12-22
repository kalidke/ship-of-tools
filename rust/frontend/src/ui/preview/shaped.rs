//! The shaped preview: the flowed text buffer, rect, scroll, selection and definition-line anchor, the refused-hello
//! overlay, and the highlighter every markdown shape uses.

use crate::ui::flowed_selection::{FlowedSelection, FlowedText};
use crate::ui::motion::ScrollMotion;
use crate::ui::render::text::EXTRA_TOP_PAD_PX;
use crate::ui::*;
use crate::ui::preview::markdown::TextOrigin;
use cosmic_text::Cursor;
use std::time::{Duration, Instant};

/// What the preview pane's flowed text is: one buffer, shaped for the rect the last layout pass gave it. A new
/// installation clears selection and resets the scroll to the top; the same document walked again (`reflow`) keeps both
/// where they were in it; the anchor scrolls a code
/// preview to the definition a modules row names, once per request.
pub(in crate::ui) struct ShapedPreview {
    md: MarkdownPreview,
    /// Pixel rect of the markdown pane from the most recent layout pass, so a resize re-shapes only on a real change.
    rect: ScreenRect,
    /// Tree-sitter-backed syntax highlighter for fenced code blocks. Constructed once, since
    /// `HighlightConfiguration::new` compiles the per-language highlight query.
    highlight: crate::ui::preview::markdown::highlight::HighlightService,
    /// Definition line (1-indexed) the in-flight `preview.get` should anchor to once it lands, from the selected
    /// modules-mode row's `line` payload. `None` for files-mode rows. Consumed once by the reply.
    anchor_line: Option<u32>,
    /// The definition line the shown code preview is anchored to, so a cursor move between items of the same file
    /// re-anchors without a re-fetch, and only on a real change (never fighting a manual scroll).
    anchored_to: Option<u32>,
    /// Scroll offset in body lines from the top, whole at rest (`rest` past a whole line) and fractional while a
    /// person's scroll eases; clamped at layout to the content's end. Image-only previews ignore it.
    scroll: f32,
    /// How far past a whole line the scroll rests: a reflow leaves the text at the pane's top where it is, and what the
    /// formulas and figures above it came to is no whole number of lines. Zero once a place is asked for by its line.
    rest: f32,
    /// What a person's scroll still owes `scroll`, spent at each layout.
    motion: ScrollMotion,
    /// An End asked and not yet resolved: its distance is known only against the layout's end.
    end_asked: Option<(Instant, Duration)>,
    /// Whether the last layout drew the editor, whose buffer is not the one an owed distance was asked on.
    edit_shown: bool,
    /// Buffer positions survive scrolling and resizing; a fresh buffer retires them.
    selection: FlowedSelection,
    /// The refused-hello overlay shaped for the active host (ADR 0030 §2, ADR 0042 L2a), rebuilt on set, on resize
    /// and on an active-host switch.
    fatal: Option<MarkdownPreview>,
    /// Raised by every `install`, so any reshape of the buffer (new bytes, a figure or an equation arriving, a text-size
    /// change) is a new value while the scroll and the rect may be as they were.
    generation: u64,
    /// Whether the shown buffer is the window's own note in place of the file (a binary, an oversized or a non-UTF-8
    /// file), whose lines are no lines of the file.
    note: bool,
}

impl ShapedPreview {
    pub(in crate::ui) fn new(
        md: MarkdownPreview, highlight: crate::ui::preview::markdown::highlight::HighlightService, rect: ScreenRect,
    ) -> Self {
        Self { md, rect, highlight, anchor_line: None, anchored_to: None, scroll: 0.0, rest: 0.0,
            motion: ScrollMotion::default(), end_asked: None, edit_shown: false,
            selection: FlowedSelection::default(), fatal: None, generation: 0, note: false }
    }

    pub(in crate::ui) fn md(&self) -> &MarkdownPreview { &self.md }

    /// The highlighter back, for a test that keeps one between its panes (it is slow to make).
    #[cfg(test)]
    pub(in crate::ui) fn into_highlight(self) -> crate::ui::preview::markdown::highlight::HighlightService { self.highlight }
    pub(in crate::ui) fn rect(&self) -> ScreenRect { self.rect }
    pub(in crate::ui) fn highlighter(&self) -> &crate::ui::preview::markdown::highlight::HighlightService {
        &self.highlight
    }
    pub(in crate::ui) fn fatal(&self) -> Option<&MarkdownPreview> { self.fatal.as_ref() }
    /// The position in body lines, for the tests; the drawn value is `scroll_px`.
    #[cfg(test)]
    pub(in crate::ui) fn scroll(&self) -> f32 { self.scroll }

    /// A freshly shaped buffer replaces the shown one: selection goes, and scroll returns to the top.
    pub(in crate::ui) fn install(&mut self, md: MarkdownPreview) {
        self.clear_selection();
        self.md = md;
        self.generation = self.generation.wrapping_add(1);
        self.note = false;
        self.moves_at_once(0.0);
    }

    /// The shown document walked again, now that a formula, a figure or a fence's colors came or failed, or the pane has
    /// another size: the text at the pane's top stays where it is, what a person's scroll still owes stays owed, and the
    /// selection keeps the text it has, unless an end of it lies past something that changed in its own line.
    pub(in crate::ui) fn reflow(&mut self, md: MarkdownPreview) {
        let line_h = self.md.line_height().max(1.0);
        let top = self.scroll_px();
        if let Some(there) = self.md.same_place(&md, top).filter(|_| self.scroll > 0.0) {
            self.scroll = (self.scroll + (there - top) / line_h).max(0.0);
            self.rest = self.scroll.fract();
        }
        self.selection.carry(|end| {
            let line = self.md.same_line(&md, end.line)?;
            let before = |md: &MarkdownPreview, line: usize| md.buffer.lines.get(line)?.text().get(..end.index).map(str::to_owned);
            (before(&self.md, end.line)? == before(&md, line)?).then_some(Cursor { line, ..end })
        });
        self.md = md;
        self.generation = self.generation.wrapping_add(1);
        self.note = false;
    }

    /// `install` of a note the window wrote in place of the file's text: its lines are not the file's, so a report of
    /// the lines in view tells none (the selection share is unchanged: a note's text is shared as `install`'s is).
    pub(in crate::ui) fn install_note(&mut self, md: MarkdownPreview) {
        self.install(md);
        self.note = true;
    }

    /// Which shaping of the buffer is shown: it changes at every `install`.
    pub(in crate::ui) fn generation(&self) -> u64 { self.generation }

    /// The drawn offset in pixels: the position times the body line, on a whole physical pixel while it is between
    /// lines, so text, code panels, media and the hit test all move together.
    pub(in crate::ui) fn scroll_px(&self) -> f32 {
        let px = self.scroll * self.md.line_height().max(1.0);
        if self.scroll.fract() == 0.0 { px } else { px.round() }
    }

    /// The text renderer clips at the last whole visual line, after its top padding.
    fn clip_bottom(&self) -> f32 {
        (self.rect.y + EXTRA_TOP_PAD_PX
            + self.md.whole_line_bottom(self.scroll_px(), self.rect.h - EXTRA_TOP_PAD_PX))
            .min(self.rect.y + self.rect.h)
    }

    /// The buffer and where it paints, lent to the selection owner. Media reservations hold no selectable text.
    fn flowed(&self) -> FlowedText<'_> {
        FlowedText {
            buffer: &self.md.buffer,
            rect: self.rect,
            origin_y: self.rect.y + EXTRA_TOP_PAD_PX - self.scroll_px(),
            clip_bottom: self.clip_bottom(),
            reserved: (!self.md.media_blocks.is_empty()).then_some(crate::ui::preview::markdown::MATH_PLACEHOLDER),
            shown: None,
        }
    }

    /// A drag clamps to the visible text; a press must be inside the flowed rect. The separate media buffers are not
    /// hit here.
    pub(in crate::ui) fn hit(&self, at: (f32, f32), strict: bool) -> Option<Cursor> {
        FlowedSelection::hit(&self.flowed(), at, strict)
    }

    /// A press replaces the old range, including an outside press, which also ends a previous drag.
    pub(in crate::ui) fn press(&mut self, cursor: Option<Cursor>) -> bool { self.selection.press(cursor) }

    pub(in crate::ui) fn extend_drag(&mut self, at: (f32, f32)) -> bool {
        if !self.selection.dragging() { return false; }
        let end = self.hit(at, false);
        self.selection.extend_drag(end)
    }

    pub(in crate::ui) fn release(&mut self) { self.selection.release(); }

    pub(in crate::ui) fn clear_selection(&mut self) { self.selection.clear(); }

    pub(in crate::ui) fn selected_text(&self) -> Option<String> { self.selection.text(&self.flowed()) }

    /// The released, non-empty selection as the file's text: a plain or token buffer's own `(line, byte)` range and the
    /// text it covers, rendered markdown's source lines whole with the file's text there, nothing for a rendered
    /// buffer with no map. Nothing during a drag.
    pub(in crate::ui) fn released_selection(&self) -> Option<(((usize, usize), (usize, usize)), String)> {
        if self.selection.dragging() { return None; }
        let range = self.selection.range()?;
        match self.md.origin() {
            TextOrigin::File => Some((range, self.selected_text()?)),
            TextOrigin::Rendered(map) => map.file_selection(range),
            TextOrigin::Unshared => None,
        }
    }

    /// The buffer lines (first, last, 0-based) with a layout row drawn whole in the pane: from the pane's text top to the
    /// clip's foot, by the same origin and clip the selection's rectangles use. `None` when no row is drawn whole.
    fn rows_in_view(&self) -> Option<(usize, usize)> {
        let text = self.flowed();
        let top = self.rect.y + EXTRA_TOP_PAD_PX;
        let mut seen: Option<(usize, usize)> = None;
        for run in text.buffer.layout_runs() {
            let (row_top, row_bottom) = (text.origin_y + run.line_top, text.origin_y + run.line_top + run.line_height);
            if row_top < top - 0.5 {
                continue;
            }
            if row_bottom > text.clip_bottom + 0.5 {
                break;
            }
            seen = Some(seen.map_or((run.line_i, run.line_i), |(first, _)| (first, run.line_i)));
        }
        seen
    }

    /// The file lines (1-based, inclusive) the rows drawn whole came from: a plain or token buffer's lines are the
    /// file's, rendered markdown's are the source lines its text was rendered from, and a buffer with no map names
    /// none. A wrapped line counts once. Costs one walk of the layout, so it is asked only when a report is sent.
    pub(in crate::ui) fn lines_in_view(&self) -> Option<(usize, usize)> {
        if self.note {
            return None;
        }
        let (first, last) = self.rows_in_view()?;
        match self.md.origin() {
            TextOrigin::File => Some((first + 1, last + 1)),
            TextOrigin::Rendered(map) => map.lines_of(((first, 0), (last, usize::MAX))),
            TextOrigin::Unshared => None,
        }
    }

    pub(in crate::ui) fn selection_rects(&self) -> Vec<ScreenRect> {
        if self.selection.is_empty() { return Vec::new(); }
        self.selection.rects(&self.flowed())
    }

    pub(in crate::ui) fn show_fatal(&mut self, fatal: Option<MarkdownPreview>) { self.fatal = fatal; }
    pub(in crate::ui) fn clear_fatal(&mut self) { self.fatal = None; }

    /// Julia fences the last shape left untokenized, taken once for `markdown.tokenize`.
    pub(in crate::ui) fn take_pending_token_fences(&mut self) -> Vec<(String, u64, String)> {
        std::mem::take(&mut self.md.pending_token_fences)
    }

    /// The layout pass's rect: the buffer is resized only when the rect changed by more than half a pixel.
    /// Whether the page's formulas in cells have the size this rect gives them (`MarkdownPreview::fits`): not when the
    /// page must be walked again.
    pub(in crate::ui) fn layout(&mut self, rect: ScreenRect, font_system: &mut glyphon::FontSystem) -> bool {
        let size_changed = (rect.w - self.rect.w).abs() > 0.5 || (rect.h - self.rect.h).abs() > 0.5;
        if size_changed {
            self.md.resize(font_system, rect.w, rect.h);
        }
        self.rect = rect;
        self.md.fits(rect)
    }

    /// A person asked to move by `delta` body lines at `now`: they arrive over `length`, or at once when it is zero.
    /// The top stops it.
    pub(in crate::ui) fn scroll_by(&mut self, delta: i32, now: Instant, length: Duration) {
        self.ask(delta as f32, now, length);
    }
    fn ask(&mut self, delta: f32, now: Instant, length: Duration) {
        let at_once = self.motion.ask(delta, now, length);
        self.scroll = (self.scroll + at_once).max(0.0);
    }
    /// The editor's cursor row spans `top..bottom` px in its buffer: scroll just far enough, in whole lines of this
    /// preview, to show it in a pane `visible_px` tall, counting what is already owed. A row in view moves nothing.
    pub(in crate::ui) fn follow(&mut self, top: f32, bottom: f32, visible_px: f32, now: Instant, length: Duration) {
        let line_h = self.md.line_height().max(1.0);
        // The scroll clamp floors the pane at a line; so does this.
        let visible_px = visible_px.max(line_h);
        let from = (self.scroll + self.motion.owed()) * line_h;
        // The scroll moves in whole preview lines, so the row's foot is shown from `lo` on and its top up to `hi`.
        // Where no whole line does both (a short pane, a row off the preview's line grid) the top is shown, and the
        // same key again asks for the same place: the view never flips between the two.
        let (lo, hi) = (((bottom - visible_px) / line_h).ceil(), (top / line_h).floor());
        let target = if top >= from && bottom <= from + visible_px {
            return;
        } else if top >= from && lo <= hi {
            lo
        } else {
            hi
        };
        self.scroll_to(target, now, length);
    }

    /// A person asked for the top; the distance is what lies between the asked position and it.
    pub(in crate::ui) fn scroll_to_top(&mut self, now: Instant, length: Duration) { self.scroll_to(0.0, now, length); }
    /// A person asked for the far end; the next layout knows where it is.
    pub(in crate::ui) fn scroll_to_end(&mut self, now: Instant, length: Duration) {
        if length.is_zero() {
            self.moves_at_once(u16::MAX as f32);
        } else {
            self.end_asked = Some((now, length));
        }
    }

    /// A person's ask for the whole distance to the whole line `target`, counting what is already owed.
    fn scroll_to(&mut self, target: f32, now: Instant, length: Duration) {
        // The last ask wins: an End not yet resolved is this ask's to replace.
        self.end_asked = None;
        self.rest = 0.0;
        self.ask(target - self.scroll - self.motion.owed(), now, length);
    }

    /// Another rule sets the position (a new file, a reply's anchor, an end the layout will clamp): nothing is owed.
    fn moves_at_once(&mut self, to: f32) {
        self.motion.stop();
        self.end_asked = None;
        self.rest = 0.0;
        self.scroll = to;
    }

    /// One layout: an End asked resolves against `max_scroll`, a frame at `now` spends what is owed (at most
    /// `visible` lines of it eased), the end and the top stop it, and a rest lands on a whole line (`rest` past one). Returns whether
    /// frames must keep coming. The editor's buffer and the preview's are not the same ground, so a change of which
    /// is drawn ends what is owed.
    pub(in crate::ui) fn advance(&mut self, now: Instant, max_scroll: u16, visible: f32, show_edit: bool) -> bool {
        if self.edit_shown != show_edit {
            self.edit_shown = show_edit;
            self.moves_at_once(self.scroll);
        }
        let max = max_scroll as f32;
        if let Some((at, length)) = self.end_asked.take() {
            self.scroll_to(max, at, length);
        }
        let next = self.scroll + self.motion.spend(now, visible);
        if next > max || next < 0.0 {
            self.motion.stop();
        }
        self.scroll = next.min(max).max(0.0);
        // Either end is a whole line of its own.
        if self.scroll == 0.0 || self.scroll == max {
            self.rest = 0.0;
        }
        if !self.motion.moving() {
            self.scroll = ((self.scroll - self.rest).round() + self.rest).clamp(0.0, max);
        }
        self.motion.moving()
    }

    /// A `preview.get` was sent: its reply anchors to `line`, if any.
    pub(in crate::ui) fn arm_anchor(&mut self, line: Option<u32>) { self.anchor_line = line; }
    pub(in crate::ui) fn clear_anchor(&mut self) { self.anchor_line = None; }

    /// The cursor moved within the shown file: on a real change of target line, a code preview scrolls to the new
    /// definition. Returns whether it scrolled.
    pub(in crate::ui) fn reanchor(&mut self, line: Option<u32>, is_code: bool, now: Instant, length: Duration) -> bool {
        if line == self.anchored_to {
            return false;
        }
        let mut scrolled = false;
        if let Some(l) = line {
            if l > 0 && is_code {
                self.scroll_to(self.md.anchor_scroll_for_def_line(l as usize) as f32, now, length);
                scrolled = true;
            }
        }
        self.anchored_to = line;
        scrolled
    }

    /// A preview reply landed: its armed anchor is consumed, and scrolls to the definition only when `applies`
    /// (a code reply for the request that armed it, with a real line).
    pub(in crate::ui) fn settle_anchor(&mut self, applies: bool) {
        match self.anchor_line.take() {
            Some(def_line) if def_line > 0 && applies => {
                self.moves_at_once(self.md.anchor_scroll_for_def_line(def_line as usize) as f32);
                self.anchored_to = Some(def_line);
            }
            _ => self.anchored_to = None,
        }
    }
}

#[cfg(test)]
#[path = "shaped_tests.rs"]
mod tests;
