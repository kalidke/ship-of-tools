//! Pane focus and the slots it names: `PaneFocus`, `DrawerContent`, `SpatialDir`, the cached pane rects.

use super::*;

/// Which of the four quadrant panes has keyboard focus. Spatial moves
/// via Ctrl+Arrow. Tab is deliberately not a focus switcher — it must
/// reach the terminal panes for shell/REPL completion. Status-line and
/// the panel borders signal which is active.
///
/// Pane semantics:
///   - NavTree consumes character keys as mode/nav shortcuts.
///   - Repl consumes character keys as code to evaluate.
///   - Preview / Llm are passive today (focused for visual indication and
///     so Ctrl+Arrow has a four-corner home); scroll/interaction lands
///     when those panes grow real affordances.
///
/// User-configurable layout + keybindings live in a settings file the LLM
/// can edit — TODO. For now the names + Ctrl+Arrow adjacency are coded
/// directly so the structure stays obvious.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum PaneFocus {
    NavTree,
    Preview,
    Llm,
    Repl,
}

impl PaneFocus {
    pub(in crate::ui) fn slot(self) -> crate::ui::persist::settings::Slot {
        use crate::ui::persist::settings::Slot;
        match self {
            PaneFocus::NavTree => Slot::Nav,
            PaneFocus::Preview => Slot::Preview,
            PaneFocus::Llm => Slot::Llm,
            PaneFocus::Repl => Slot::Repl,
        }
    }

    fn from_slot(slot: crate::ui::persist::settings::Slot) -> Self {
        use crate::ui::persist::settings::Slot;
        match slot {
            Slot::Nav => PaneFocus::NavTree,
            Slot::Preview => PaneFocus::Preview,
            Slot::Llm => PaneFocus::Llm,
            Slot::Repl => PaneFocus::Repl,
        }
    }

    /// Spatial neighbour of `self` in `dir`, walking only the panes the
    /// layout shows: `columns` is the preset's column order and
    /// `drawer` is the slot the open drawer shows (`None` when closed or the
    /// preset has none). Left/Right step along `columns` and stop at its
    /// ends; Down enters the drawer; Up from a column stays. The drawer pane
    /// is not a column: Up leaves it for the preview (else the first
    /// column), Left/Right for the first/last column. A `self` the layout
    /// hides lands on the first column.
    pub(in crate::ui) fn move_in(
        self,
        dir: SpatialDir,
        columns: &[crate::ui::persist::settings::Slot],
        drawer: Option<crate::ui::persist::settings::Slot>,
    ) -> Self {
        use crate::ui::persist::settings::Slot;
        use SpatialDir::*;
        let (Some(&first), Some(&last)) = (columns.first(), columns.last()) else {
            return self;
        };
        let Some(i) = columns.iter().position(|&c| c == self.slot()) else {
            if drawer != Some(self.slot()) {
                return Self::from_slot(first);
            }
            return Self::from_slot(match dir {
                Up if columns.contains(&Slot::Preview) => Slot::Preview,
                Right => last,
                Down => return self,
                _ => first,
            });
        };
        match dir {
            Left => Self::from_slot(columns[i.saturating_sub(1)]),
            Right => Self::from_slot(columns[(i + 1).min(columns.len() - 1)]),
            Down => drawer.map_or(self, Self::from_slot),
            Up => self,
        }
    }
}

/// What the bottom drawer is showing. `Closed` = hidden (three columns
/// occupy the full window height); `Repl` = the Julia REPL (Ctrl+J);
/// `Terminal` = the local PTY terminal (Ctrl+T). `layout::compute` only
/// cares whether the drawer is open (`!= Closed`); the variant selects
/// which content renders into the drawer rect and the title label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum DrawerContent {
    Closed,
    Repl,
    Terminal,
    Monitor,
    Help,
    Chat,
    Widgets,
}

impl DrawerContent {
    /// True when the drawer occupies vertical space (anything but `Closed`).
    pub(in crate::ui) fn is_open(self) -> bool {
        self != DrawerContent::Closed
    }

    /// Toggle `slot`: opens its content, swaps to it if the other is
    /// showing, and closes if its own content is already showing. A
    /// drawer's key does this through `LayoutHelp::cycle_drawer`, which
    /// puts a full height between open and closed.
    pub(in crate::ui) fn toggle(self, slot: DrawerContent) -> DrawerContent {
        if self == slot {
            DrawerContent::Closed
        } else {
            slot
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(in crate::ui) enum SpatialDir {
    Up,
    Down,
    Left,
    Right,
}

/// The slot that has the whole area, if any: a maximized pane's, the drawer's with every session's widgets, and the preview's
/// with the open Queue. While a leave has a line to show, none: the nav pane draws that line (`nav_pinned_rows`).
pub(in crate::ui) fn maximize_slot(maximized: bool, focus: PaneFocus, leave_line: bool) -> Option<crate::ui::persist::settings::Slot> {
    (maximized && !leave_line).then(|| focus.slot())
}

/// Cached pane geometry.
#[derive(Default, Clone, Copy, Debug)]
pub(in crate::ui) struct PaneRects {
    pub(in crate::ui) nav: ratatui::layout::Rect,
    pub(in crate::ui) preview: ratatui::layout::Rect,
    pub(in crate::ui) llm: ratatui::layout::Rect,
    /// Drawer (REPL) rect when the drawer is open; zero-area when
    /// closed. Consumers using `.repl.height` already handle zero
    /// safely (clamp to 1 / no-op).
    pub(in crate::ui) repl: ratatui::layout::Rect,
    /// Where the frame drew the overview or the open Queue, which has the whole window; else where the overview would be. Beneath
    /// the Queue `preview` and `llm` stay what they are without it, and `nav` and `repl` are empty.
    pub(in crate::ui) queue: ratatui::layout::Rect,
    /// The preview pane's size in physical pixels at the layout that produced these cells (the cells times that
    /// frame's cell size), so a size read between a text-scale change and the next layout is the pane's own, not the
    /// old cell count at the new cell size. Zero before the first layout.
    pub(in crate::ui) preview_px: (u32, u32),
}

impl State {
    /// Delegate ordinary moves without changing prompts or notices. The Queue has the keys while it is open, so a move to
    /// another pane (a drawer's key, a press in the chat) ends it.
    pub(in crate::ui) fn set_focus(&mut self, to: PaneFocus) {
        if to != PaneFocus::Preview {
            let _ = self.overview.queue_close();
        }
        self.focus_prompts.set_focus(to);
        let keys = self.focus_beneath();
        self.layout_help.focus_moved(keys);
    }

    /// Whether the last frame drew no preview pane (a full-height drawer, or maximize, covers it). Before a frame has
    /// drawn any pane nothing is known, and nothing is covered.
    pub(in crate::ui) fn preview_covered(&self) -> bool {
        let drawn = |r: ratatui::layout::Rect| r.width > 0 && r.height > 0;
        let p = self.pane_rects;
        !drawn(p.preview) && [p.nav, p.llm, p.repl, p.queue].into_iter().any(drawn)
    }

    /// Something is about to be shown in the preview because a person asked: a full-height drawer that covers it
    /// returns to its height or leaves maximize. Decided by what is drawn, not by the layout state, so a layout whose full height leaves
    /// the preview in view keeps it. Words never come here: the status line is on the drawer's border.
    pub(in crate::ui) fn reveal_preview(&mut self) {
        if self.preview_covered() && self.preview_possible() { self.layout_help.uncover_preview(); }
    }

    /// The layout has `pane` now, a drawer only while it is open.
    pub(in crate::ui) fn pane_laid_out(&self, pane: PaneFocus) -> bool {
        let (columns, drawer) = self.layout_help.spatial_slots(self.settings.resolve_preset(self.monitor_aspect), pane);
        columns.contains(&pane.slot()) || drawer == Some(pane.slot())
    }

    /// Whether the layout has a preview pane to show: a preset with no preview column (the portrait preset has one)
    /// can show nothing there, so nothing is uncovered for it.
    pub(in crate::ui) fn preview_possible(&self) -> bool {
        let base = self.settings.resolve_preset(self.monitor_aspect);
        self.layout_help.effective_preset(base).columns.iter().any(|c| c.slot == crate::ui::persist::settings::Slot::Preview)
    }

    pub(in crate::ui) fn apply_prompt_effect(&mut self, effect: PromptEffect) {
        if let Some(status) = effect.status { self.status.set(status); }
        if effect.redraw { self.window.request_redraw(); }
    }

    pub(in crate::ui) fn cancel_nav_prompt(&mut self) {
        let effect = self.focus_prompts.cancel();
        self.apply_prompt_effect(effect);
    }
}

#[cfg(test)]
#[path = "panes_tests.rs"]
mod tests;
