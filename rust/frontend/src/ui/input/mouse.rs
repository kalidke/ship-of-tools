//! Pointer events: cursor moves, clicks and the wheel, each sent to the pane it acts on.

use super::*;
use crate::ui::drawer::chat::ChatHit;
use crate::ui::input::global_keys::confirm_quit_key;
use winit::dpi::PhysicalPosition;
use winit::keyboard::ModifiersState;

pub(in crate::ui) fn cursor_moved(state: &mut State, position: PhysicalPosition<f64>) {
    state.pointer.moved_to((position.x as f32, position.y as f32));
    // Both owners extend an active drag with non-strict mapping to the visible pane edge.
    let end = state.llm_cell_at_px(state.pointer.at_px(), false);
    let agent_changed = state.agent_pane.extend_drag(end);
    let preview_changed = state.shaped.extend_drag(state.pointer.at_px());
    let chat_changed = state.chat.extend_drag(state.pointer.at_px());
    if agent_changed || preview_changed || chat_changed { state.window.request_redraw(); }
    state.ink_moved();
    state.words_moved();
}

pub(in crate::ui) fn mouse_input(state: &mut State, event_loop: &ActiveEventLoop, btn_state: ElementState, button: MouseButton) {
    // a press the window got is not in the page: the keys are the window's again
    if btn_state == ElementState::Pressed {
        state.person_acted();
        // a click into a page that came before this press is heard before it
        state.drain_pane_view();
        for url in state.drain_overview_view() {
            crate::ui::home_drive::open_outside(&url);
        }
        state.drain_widgets_view();
        state.take_keys_from_page();
        state.projects.places().person_acted();
    }
    pointer_continuation(state, btn_state == ElementState::Pressed, button,
        |state, pressed| state.report_presence(pressed),
        |state| {
            if state.focus_prompts.quit_choice().is_none() { return None; }
            let (x, y) = ((state.pointer.at_px().0 - state.canvas.origin_x()) / state.canvas.cell_w().max(1.0),
                (state.pointer.at_px().1 - state.canvas.origin_y()) / state.canvas.cell_h().max(1.0));
            let left_at = (button == MouseButton::Left && x >= 0.0 && y >= 0.0).then_some((x as u16, y as u16));
            Some(quit_prompt_click(state.close_dialog().and_then(|d| d.answers), left_at))
        },
        |state, step| confirm_quit_key(state, event_loop, step),
        |state| {
            let dismissed = state.focus_prompts.dismiss_stay_press();
            if dismissed { state.window.request_redraw(); }
            dismissed
        },
        |state| if !state.press_overview() { press_selections(state) },
        |state| { state.agent_pane.release(); state.shaped.release(); state.release_chat(); state.ink_released(); state.words_released(); },
        |state, down| state.ink_right(down));
}

/// Only the geometry and effects needed to route a press into the two selectable text panes.
pub(in crate::ui) trait SelectionContext {
    fn agent_cell(&self) -> Option<(u16, u16)>;
    fn preview_cursor(&self) -> Option<cosmic_text::Cursor>;
    /// Every left press begins by clearing the PDF page's selection, as a text preview's goes at a press elsewhere; a press on
    /// the page then begins its own.
    fn clear_words(&mut self);
    /// A left press the drawing takes: it focuses the preview itself and starts no selection.
    fn draw_press(&mut self) -> bool;
    /// A left press on a shown PDF page when drawing is off: it focuses the preview itself and starts a words selection.
    fn words_press(&mut self) -> bool;
    fn focus_selection_pane(&mut self, pane: PaneFocus);
    fn press_agent(&mut self, cell: Option<(u16, u16)>);
    fn press_preview(&mut self, cursor: Option<cosmic_text::Cursor>);
    /// The chat's body line under the pointer, in the record there.
    fn chat_hit(&self) -> Option<ChatHit>;
    fn press_chat(&mut self, hit: Option<ChatHit>);
}

pub(in crate::ui) fn press_selections(context: &mut impl SelectionContext) {
    context.clear_words();
    if context.draw_press() { context.press_agent(None); context.press_chat(None); return; }
    if context.words_press() { context.press_agent(None); context.press_chat(None); context.press_preview(None); return; }
    let cell = context.agent_cell();
    let cursor = context.preview_cursor();
    agent_press_continuation(context, cell, |c| c.focus_selection_pane(PaneFocus::Llm), |c, cell| c.press_agent(cell));
    agent_press_continuation(context, cursor, |c| c.focus_selection_pane(PaneFocus::Preview), |c, cursor| c.press_preview(cursor));
    let hit = context.chat_hit();
    agent_press_continuation(context, hit, |c| c.focus_selection_pane(PaneFocus::Repl), |c, hit| c.press_chat(hit));
}

impl SelectionContext for State {
    fn agent_cell(&self) -> Option<(u16, u16)> { self.llm_cell_at_px(self.pointer.at_px(), true) }
    fn preview_cursor(&self) -> Option<cosmic_text::Cursor> {
        let pane = self.pane_rects.preview;
        if pane.width == 0 || pane.height == 0 || self.editor.is_editing() || !self.preview_shows().md { return None; }
        self.shaped.hit(self.pointer.at_px(), true)
    }
    fn draw_press(&mut self) -> bool { self.press_ink() }
    fn clear_words(&mut self) { self.pdf_select.clear(); }
    fn words_press(&mut self) -> bool { self.press_words() }
    fn focus_selection_pane(&mut self, pane: PaneFocus) { self.set_focus(pane); }
    fn press_agent(&mut self, cell: Option<(u16, u16)>) {
        if self.agent_pane.press(cell) { self.window.request_redraw(); }
    }
    fn press_preview(&mut self, cursor: Option<cosmic_text::Cursor>) {
        if self.shaped.press(cursor) { self.window.request_redraw(); }
    }
    fn chat_hit(&self) -> Option<ChatHit> {
        if self.layout_help.drawer() != DrawerContent::Chat { return None; }
        self.chat.hit(self.pointer.at_px())
    }
    fn press_chat(&mut self, hit: Option<ChatHit>) {
        let in_body = hit.is_some();
        if self.chat.press(hit) { self.window.request_redraw(); }
        // A press on a picture's tile is kept (it selected nothing above: the band holds no text); its release opens it.
        if in_body {
            self.chat.press_tile(self.pointer.at_px());
        }
    }
}

/// Presence precedes modal interception; a release ends a drag, of either button, even when a dialog is showing.
pub(in crate::ui) fn pointer_continuation<S>(state: &mut S, pressed: bool, button: MouseButton,
    presence: impl FnOnce(&mut S, bool), question: impl FnOnce(&mut S) -> Option<QuitPromptStep>,
    answer: impl FnOnce(&mut S, QuitPromptStep), dismiss: impl FnOnce(&mut S) -> bool,
    press: impl FnOnce(&mut S), release: impl FnOnce(&mut S), right: impl FnOnce(&mut S, bool)) {
    presence(state, pressed);
    if pressed {
        if let Some(step) = question(state) { answer(state, step); return; }
        if dismiss(state) { return; }
    }
    match button {
        MouseButton::Left if pressed => press(state),
        MouseButton::Left => release(state),
        MouseButton::Right => right(state, pressed),
        _ => {}
    }
}

/// The same clicked cell selects the pane and begins its selection, in that order. Outside clears selection.
pub(in crate::ui) fn agent_press_continuation<S, C>(state: &mut S, cell: Option<C>,
    focus: impl FnOnce(&mut S), press: impl FnOnce(&mut S, Option<C>)) {
    if cell.is_some() { focus(state); }
    press(state, cell);
}

/// The wheel dispatcher needs only pointer geometry and its routing effects, never general State access.
#[derive(Clone, Copy)]
struct WheelGeometry {
    cell_w: f32,
    cell_h: f32,
    focus: PaneFocus,
    residue: f32,
    /// The pane shows neither the text nor the editor (the canvas, an image, the overlay, the overview over it): the wheel has
    /// nothing to scroll.
    preview_hidden: bool,
}
trait WheelContext {
    fn report_wheel_presence(&mut self);
    fn wheel_geometry(&mut self) -> WheelGeometry;
    fn scroll_preview_horizontal(&mut self, pixels: f32);
    fn store_wheel_residue(&mut self, residue: f32);
    fn route_wheel_rows(&mut self, rows: i32);
}

pub(in crate::ui) fn mouse_wheel(state: &mut State, modifiers: ModifiersState, delta: MouseScrollDelta) {
    dispatch_wheel(state, modifiers, delta);
}

fn dispatch_wheel(context: &mut impl WheelContext, modifiers: ModifiersState, delta: MouseScrollDelta) {
    // Presence precedes all routing, including a fractional step that produces no whole row.
    context.report_wheel_presence();
    let geometry = context.wheel_geometry();
    // Convert the platform delta into fractional rows, then
    // accumulate. Precision touchpads emit small sub-row
    // pixel deltas that would otherwise truncate to zero
    // and feel dead. Standard wheel ticks (LineDelta y=1)
    // step three rows, matching the common TUI cadence.
    let (delta_rows, raw_px_y, raw_px_x): (f32, f32, f32) = match delta {
        MouseScrollDelta::LineDelta(x, y) => {
            (y * 3.0, y * geometry.cell_h * 3.0, x * geometry.cell_w * 3.0)
        }
        MouseScrollDelta::PixelDelta(pos) => {
            (pos.y as f32 / geometry.cell_h, pos.y as f32, pos.x as f32)
        }
    };
    // Shift+wheel-Y *or* a horizontal-axis wheel event in
    // Preview focus → wide-table horizontal scroll. Take
    // it before the vertical accumulator runs so a held
    // Shift doesn't also walk preview_scroll. Sign: wheel
    // up shifts the table left (reveal more right-side
    // content). Clamp happens in redraw.
    let shift = modifiers.shift_key();
    if geometry.focus == PaneFocus::Preview && !geometry.preview_hidden {
        let h_px = if shift && raw_px_y.abs() > 0.0 {
            -raw_px_y
        } else if raw_px_x.abs() > 0.0 {
            raw_px_x
        } else {
            0.0
        };
        if h_px.abs() > 0.0 {
            context.scroll_preview_horizontal(h_px);
            return;
        }
    }
    let accumulated = geometry.residue + delta_rows;
    let rows_above = accumulated.trunc() as i32;
    let residue = accumulated - rows_above as f32;
    context.store_wheel_residue(residue);
    tracing::info!(
        delta_rows,
        rows_above,
        residue,
        ?geometry.focus,
        "wheel"
    );
    if rows_above == 0 || geometry.focus == PaneFocus::Preview && geometry.preview_hidden {
        return;
    }
    context.route_wheel_rows(rows_above);
}

impl WheelContext for State {
    fn report_wheel_presence(&mut self) { self.report_presence(true); }
    fn wheel_geometry(&mut self) -> WheelGeometry {
        let shows = self.preview_shows();
        WheelGeometry { cell_w: self.canvas.cell_w(), cell_h: self.canvas.cell_h(), focus: self.wheel_pane(), residue: self.pointer.residue(), preview_hidden: !(shows.edit || shows.md) || self.overview_wanted() }
    }
    fn scroll_preview_horizontal(&mut self, pixels: f32) {
        self.md_media.scroll_tables(pixels);
        self.window.request_redraw();
    }
    fn store_wheel_residue(&mut self, residue: f32) { self.pointer.store_residue(residue); }
    fn route_wheel_rows(&mut self, rows: i32) { route_wheel_rows(self, rows); }
}

fn route_wheel_rows(state: &mut State, rows_above: i32) {
    if let Some(effect) = state.layout_help.help_wheel(rows_above, state.wheel_pane(), &state.bindings) {
        effect.apply(state, None);
        return;
    }

    // Preview's scroll origin is the top of the doc, REPL
    // and LLM's are the tail — sign flip lives in each
    // pane's apply step so a single positive `rows_above`
    // feels like "show content above" everywhere.
    match state.wheel_pane() {
        PaneFocus::Repl => match help::DrawerInput::of(state.layout_help.drawer()) {
            help::DrawerInput::Terminal => wheel_terminal(state, rows_above),
            help::DrawerInput::Repl => {
                let (now, length) = state.scroll_ask();
                state.repl_model.scroll_rows(rows_above, now, length);
                state.window.request_redraw();
            }
            help::DrawerInput::Chat => {
                let _ = drawer::chat::chat_apply(state, drawer::chat::chat_wheel(rows_above));
            }
            help::DrawerInput::Widgets => state.scroll_widgets(-i64::from(rows_above)),
            // Monitor and Help scroll nothing the wheel can reach, and never the REPL.
            help::DrawerInput::Inert => {}
        },
        PaneFocus::Preview => {
            let (now, length) = state.scroll_ask();
            state.shaped.scroll_by(-rows_above, now, length);
            state.window.request_redraw();
        }
        PaneFocus::Llm => {
            wheel_agent_pane(state, rows_above);
        }
        PaneFocus::NavTree => {
            // Nav is cursor-driven; wheel-scroll without
            // moving the cursor would desync the two. No-op
            // until there's a richer story for it.
        }
    }
}

fn wheel_terminal(state: &mut State, rows_above: i32) {
    // The drawer is the local terminal. If the running app
    // grabbed the mouse (vim/less/htop), forward the wheel
    // as an SGR sequence so it scrolls its own view; else
    // walk our vt100 scrollback ring (the emulator owns
    // the offset). Sign: positive rows_above = up =
    // older = larger offset, matching the REPL pane.
    let mouse_on = state.term_drawer.mouse_tracking_on();
    if mouse_on {
        let button = if rows_above > 0 { 64 } else { 65 };
        let n = rows_above.unsigned_abs().min(8);
        let seq = format!("\x1b[<{button};1;1M");
        state.term_drawer.forward_input(seq.as_bytes(), n);
    } else {
        scroll_drawer_ring(state, rows_above);
    }
    state.window.request_redraw();
}

fn wheel_agent_pane(state: &mut State, rows_above: i32) {
    let (now, length) = state.scroll_ask();
    match state.agent_pane.wheel(rows_above, now, length) {
        WheelEffect::Pending => {},
        WheelEffect::ClearResidue => state.pointer.clear_residue(),
        WheelEffect::Redraw => state.window.request_redraw(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SelectionProbe {
        shaped: crate::ui::preview::shaped::ShapedPreview,
        at: (f32, f32),
        agent: Option<(u16, u16)>,
        focus: PaneFocus,
        text_shown: bool,
        focused_before_press: bool,
        drawing: bool,
        /// The press is on a shown PDF page, and how many presses its words took.
        on_page: bool,
        words_pressed: u32,
        words_cleared: u32,
        pressed_agent: Vec<Option<(u16, u16)>>,
        chat: crate::ui::drawer::chat::ChatView,
    }
    impl SelectionContext for SelectionProbe {
        fn agent_cell(&self) -> Option<(u16, u16)> { self.agent }
        fn preview_cursor(&self) -> Option<cosmic_text::Cursor> {
            self.text_shown.then(|| self.shaped.hit(self.at, true)).flatten()
        }
        fn draw_press(&mut self) -> bool {
            if self.drawing { self.focus = PaneFocus::Preview; }
            self.drawing
        }
        fn clear_words(&mut self) { self.words_cleared += 1; }
        fn words_press(&mut self) -> bool {
            if self.on_page { self.focus = PaneFocus::Preview; self.words_pressed += 1; }
            self.on_page
        }
        fn focus_selection_pane(&mut self, pane: PaneFocus) { self.focus = pane; }
        fn press_agent(&mut self, cell: Option<(u16, u16)>) { self.pressed_agent.push(cell); }
        fn chat_hit(&self) -> Option<ChatHit> { self.chat.hit(self.at) }
        fn press_chat(&mut self, hit: Option<ChatHit>) {
            if hit.is_some() { self.focused_before_press = self.focus == PaneFocus::Repl; }
            self.chat.press(hit);
        }
        fn press_preview(&mut self, cursor: Option<cosmic_text::Cursor>) {
            self.focused_before_press = cursor.is_some() && self.focus == PaneFocus::Preview;
            self.shaped.press(cursor);
        }
    }

    #[test]
    fn preview_press_focuses_and_selects_and_agent_press_clears_it() {
        use crate::ui::preview::{markdown::{MarkdownPreview, highlight::HighlightService}, shaped::ShapedPreview};
        use crate::ui::render::{quad::ScreenRect, text::EXTRA_TOP_PAD_PX};
        let md = MarkdownPreview::new_plain(&mut glyphon::FontSystem::new(), "alpha\nbravo", 200.0, 1.0);
        let rect = ScreenRect { x: 20.0, y: 30.0, w: 200.0, h: 80.0 };
        let mut probe = SelectionProbe {
            shaped: ShapedPreview::new(md, HighlightService::new().unwrap(), rect),
            at: (rect.x, rect.y + EXTRA_TOP_PAD_PX + 5.0), agent: None, focus: PaneFocus::NavTree,
            text_shown: true, focused_before_press: false, drawing: false, on_page: false, words_pressed: 0, words_cleared: 0, pressed_agent: Vec::new(), chat: Default::default(),
        };
        pointer_continuation(&mut probe, true, MouseButton::Left, |_, _| {}, |_| None, |_, _| {}, |_| false,
            press_selections, |p| p.shaped.release(), |_, _| {});
        assert_eq!(probe.focus, PaneFocus::Preview);
        assert!(probe.focused_before_press);
        let end = (rect.x + rect.w - 1.0, rect.y + EXTRA_TOP_PAD_PX + 25.0);
        assert!(probe.shaped.extend_drag(end));
        pointer_continuation(&mut probe, false, MouseButton::Left, |_, _| {}, |_| None, |_, _| {}, |_| false,
            press_selections, |p| p.shaped.release(), |_, _| {});
        assert_eq!(probe.shaped.selected_text().as_deref(), Some("alpha\nbravo"));
        assert!(!probe.shaped.extend_drag(probe.at));

        probe.at = (0.0, 0.0);
        probe.agent = Some((0, 0));
        press_selections(&mut probe);
        assert_eq!(probe.focus, PaneFocus::Llm);
        assert!(probe.shaped.selected_text().is_none());

        probe.agent = None;
        probe.at = (rect.x, rect.y + EXTRA_TOP_PAD_PX + 5.0);
        probe.text_shown = false;
        press_selections(&mut probe);
        assert_eq!(probe.focus, PaneFocus::Llm, "an image or editor does not start preview selection");
        assert!(!probe.shaped.extend_drag(end));

        // The chat's records area: a press focuses the drawer and a body line starts a selection there.
        let (rec, body) = (chat_record(), CHAT_BODY);
        let mut fonts = glyphon::FontSystem::new();
        probe.chat.layout(&mut fonts, &[(&rec, false)], body, 1.0, 1_700_000_100, chrono::FixedOffset::east_opt(0).unwrap());
        let (chat_at, header) = (probe.chat.point_at(&rec.ts, 2, 3).unwrap(), probe.chat.point_at(&rec.ts, 1, 0).unwrap());
        probe.focus = PaneFocus::NavTree;
        probe.at = chat_at;
        probe.text_shown = false;
        press_selections(&mut probe);
        assert_eq!(probe.focus, PaneFocus::Repl);
        assert!(probe.focused_before_press);
        probe.chat.extend_drag((body.x + body.w - 1.0, chat_at.1));
        assert_eq!(probe.chat.selected_text().as_deref(), Some("ha bravo"));
        // A header press is in the records area and starts no selection.
        probe.focus = PaneFocus::NavTree;
        probe.at = header;
        press_selections(&mut probe);
        assert_eq!(probe.focus, PaneFocus::Repl);
        assert!(probe.chat.selected_text().is_none());
        // An agent press clears a selection.
        probe.at = chat_at;
        press_selections(&mut probe);
        assert!(probe.chat.selected_text().is_none(), "a press only begins a selection; the drag extends it");
        probe.chat.extend_drag((body.x + body.w - 1.0, chat_at.1));
        assert!(probe.chat.selected_text().is_some());
        probe.at = (0.0, 0.0);
        probe.agent = Some((0, 0));
        press_selections(&mut probe);
        assert_eq!(probe.focus, PaneFocus::Llm);
        assert!(probe.chat.selected_text().is_none(), "an agent press clears the chat's selection");
    }

    const CHAT_BODY: ScreenRect = ScreenRect { x: 300.0, y: 200.0, w: 200.0, h: 100.0 };

    fn chat_record() -> sot_protocol::chat::ChatRecord {
        serde_json::from_value(serde_json::json!({ "workspace": "WS1", "channel": "CH1", "ts": "1700000001.000100",
            "thread_ts": "1700000001.000100", "author": { "id": "U1", "name": "Ada" }, "origin": "member",
            "text": "alpha bravo", "reply_count": 0, "files": [] })).unwrap()
    }

    #[test]
    fn a_press_the_drawing_takes_focuses_the_preview_and_starts_no_selection() {
        use crate::ui::preview::{markdown::{MarkdownPreview, highlight::HighlightService}, shaped::ShapedPreview};
        use crate::ui::render::{quad::ScreenRect, text::EXTRA_TOP_PAD_PX};
        let md = MarkdownPreview::new_plain(&mut glyphon::FontSystem::new(), "alpha\nbravo", 200.0, 1.0);
        let rect = ScreenRect { x: 20.0, y: 30.0, w: 200.0, h: 80.0 };
        let mut probe = SelectionProbe {
            shaped: ShapedPreview::new(md, HighlightService::new().unwrap(), rect),
            at: (rect.x, rect.y + EXTRA_TOP_PAD_PX + 5.0), agent: Some((0, 0)), focus: PaneFocus::NavTree,
            text_shown: true, focused_before_press: false, drawing: true, on_page: false, words_pressed: 0, words_cleared: 0, pressed_agent: Vec::new(), chat: Default::default(),
        };
        let (rec, mut fonts) = (chat_record(), glyphon::FontSystem::new());
        probe.chat.layout(&mut fonts, &[(&rec, false)], CHAT_BODY, 1.0, 1_700_000_100, chrono::FixedOffset::east_opt(0).unwrap());
        let chat_at = probe.chat.point_at(&rec.ts, 2, 3).unwrap();
        let hit = probe.chat.hit(chat_at);
        probe.chat.press(hit);
        probe.chat.extend_drag((CHAT_BODY.x + CHAT_BODY.w - 1.0, chat_at.1));
        assert!(probe.chat.selected_text().is_some());
        press_selections(&mut probe);
        assert_eq!(probe.focus, PaneFocus::Preview);
        assert!(probe.chat.selected_text().is_none(), "a drawing press clears the chat's selection");
        assert_eq!(probe.words_cleared, 1, "a press the drawing takes clears the PDF page's selection too");
        assert_eq!(probe.pressed_agent, [None], "a drawing press clears the agent pane's selection");
        assert!(!probe.focused_before_press && !probe.shaped.extend_drag((rect.x + 100.0, rect.y + 60.0)),
            "a drawing press begins no text selection");
        probe.drawing = false;
        press_selections(&mut probe);
        assert_eq!(probe.pressed_agent, [None, Some((0, 0))], "any other press routes as before");
    }

    fn selections_held(probe: &SelectionProbe) {
        assert!(probe.shaped.selected_text().is_some() && probe.chat.selected_text().is_some(), "both selections were held before the press");
    }

    /// A left press on a shown PDF page goes to its words, after the drawing: with drawing on the press is the drawing's and
    /// the words see none; with it off the words take it, focus the preview and clear the agent pane's, the chat's and the
    /// text selection, and the press starts no text selection of its own; off the page it routes as before.
    #[test]
    fn a_press_on_a_pdf_page_goes_to_its_words_after_the_drawing() {
        use crate::ui::preview::{markdown::{MarkdownPreview, highlight::HighlightService}, shaped::ShapedPreview};
        use crate::ui::render::{quad::ScreenRect, text::EXTRA_TOP_PAD_PX};
        let md = MarkdownPreview::new_plain(&mut glyphon::FontSystem::new(), "alpha\nbravo", 200.0, 1.0);
        let rect = ScreenRect { x: 20.0, y: 30.0, w: 200.0, h: 80.0 };
        let mut probe = SelectionProbe {
            shaped: ShapedPreview::new(md, HighlightService::new().unwrap(), rect),
            at: (rect.x, rect.y + EXTRA_TOP_PAD_PX + 5.0), agent: Some((0, 0)), focus: PaneFocus::NavTree,
            text_shown: true, focused_before_press: false, drawing: true, on_page: true, words_pressed: 0, words_cleared: 0, pressed_agent: Vec::new(), chat: Default::default(),
        };
        press_selections(&mut probe);
        assert_eq!(probe.words_cleared, 1, "the page's selection is cleared before the drawing takes the press");
        assert_eq!((probe.words_pressed, probe.pressed_agent.as_slice()), (0, &[None][..]), "the drawing took the press first");
        probe.drawing = false;
        probe.pressed_agent.clear();
        // The text and chat selections held before the press are cleared by it.
        probe.text_shown = true;
        probe.shaped.press(probe.shaped.hit(probe.at, true));
        probe.shaped.extend_drag((rect.x + rect.w - 1.0, rect.y + EXTRA_TOP_PAD_PX + 25.0));
        probe.shaped.release();
        let (rec, mut fonts) = (chat_record(), glyphon::FontSystem::new());
        probe.chat.layout(&mut fonts, &[(&rec, false)], CHAT_BODY, 1.0, 1_700_000_100, chrono::FixedOffset::east_opt(0).unwrap());
        let chat_at = probe.chat.point_at(&rec.ts, 2, 3).unwrap();
        let hit = probe.chat.hit(chat_at);
        probe.chat.press(hit);
        probe.chat.extend_drag((CHAT_BODY.x + CHAT_BODY.w - 1.0, chat_at.1));
        selections_held(&probe);
        press_selections(&mut probe);
        assert!(probe.shaped.selected_text().is_none() && probe.chat.selected_text().is_none(), "the press cleared neither selection it found");
        assert_eq!((probe.words_pressed, probe.focus, probe.pressed_agent.as_slice()), (1, PaneFocus::Preview, &[None][..]));
        assert!(!probe.focused_before_press, "the words' press begins no text selection of the preview's");
        probe.on_page = false;
        probe.pressed_agent.clear();
        press_selections(&mut probe);
        assert_eq!((probe.words_pressed, probe.pressed_agent.as_slice()), (1, &[Some((0, 0))][..]), "off the page it routes as before");
    }

    #[derive(Debug, PartialEq)]
    enum Event { Presence, Geometry, Residue, Horizontal(f32), Rows(i32) }
    struct WheelProbe {
        geometry: WheelGeometry,
        events: Vec<Event>,
    }
    impl WheelContext for WheelProbe {
        fn report_wheel_presence(&mut self) { self.events.push(Event::Presence); }
        fn wheel_geometry(&mut self) -> WheelGeometry {
            self.events.push(Event::Geometry);
            self.geometry
        }
        fn scroll_preview_horizontal(&mut self, pixels: f32) { self.events.push(Event::Horizontal(pixels)); }
        fn store_wheel_residue(&mut self, residue: f32) {
            self.events.push(Event::Residue);
            self.geometry.residue = residue;
        }
        fn route_wheel_rows(&mut self, rows: i32) { self.events.push(Event::Rows(rows)); }
    }

    #[test]
    fn a_wheel_step_reports_presence_before_fractional_routing() {
        let mut context = WheelProbe {
            geometry: WheelGeometry { cell_w: 2.0, cell_h: 4.0, focus: PaneFocus::Llm, residue: 0.0, preview_hidden: false },
            events: Vec::new(),
        };
        dispatch_wheel(&mut context, ModifiersState::empty(), MouseScrollDelta::LineDelta(0.0, 0.05));
        assert_eq!(context.events, vec![Event::Presence, Event::Geometry, Event::Residue]);
        assert!((context.geometry.residue - 0.15).abs() < 0.00001);

        context.events.clear();
        dispatch_wheel(&mut context, ModifiersState::empty(), MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 0.4)));
        assert_eq!(context.events, vec![Event::Presence, Event::Geometry, Event::Residue]);
        assert!((context.geometry.residue - 0.25).abs() < 0.00001);

        context.events.clear();
        dispatch_wheel(&mut context, ModifiersState::empty(), MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(context.events, vec![Event::Presence, Event::Geometry, Event::Residue, Event::Rows(3)]);
        assert!((context.geometry.residue - 0.25).abs() < 0.00001);

        context.events.clear();
        context.geometry = WheelGeometry { focus: PaneFocus::Preview, ..context.geometry };
        dispatch_wheel(&mut context, ModifiersState::empty(), MouseScrollDelta::LineDelta(1.0, 0.0));
        assert_eq!(context.events, vec![Event::Presence, Event::Geometry, Event::Horizontal(6.0)]);
        assert!((context.geometry.residue - 0.25).abs() < 0.00001);
    }

    #[test]
    fn the_wheel_scrolls_only_what_the_preview_pane_shows() {
        let mut context = WheelProbe {
            geometry: WheelGeometry { cell_w: 2.0, cell_h: 4.0, focus: PaneFocus::Preview, residue: 0.0, preview_hidden: true },
            events: Vec::new(),
        };
        for delta in [MouseScrollDelta::LineDelta(0.0, 1.0), MouseScrollDelta::LineDelta(1.0, 0.0)] {
            dispatch_wheel(&mut context, ModifiersState::empty(), delta);
        }
        assert!(!context.events.iter().any(|e| matches!(e, Event::Rows(_) | Event::Horizontal(_))), "{:?}", context.events);
        context.geometry.preview_hidden = false;
        dispatch_wheel(&mut context, ModifiersState::empty(), MouseScrollDelta::LineDelta(0.0, 1.0));
        assert!(context.events.contains(&Event::Rows(3)));
    }
}
