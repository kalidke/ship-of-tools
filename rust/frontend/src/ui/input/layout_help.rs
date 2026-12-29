//! Runtime layout and contextual Help. Operations own transitions; State applies owned effects.
use super::*;
pub(in crate::ui) use super::global_keys::{LayoutEffect, LayoutPort, HelpKeyEffect, HelpBrowser,
    HelpBrowserPort, AgentRevealPort, finish_help_key, finish_agent_reveal};
use super::keybindings::{Scope, ACTIONS};
use crate::ui::persist::settings::{LayoutPreset, Slot};
use std::time::{Duration, Instant};

pub const PEEK_HOLD: Duration = Duration::from_secs(5);
pub const PEEK_FADE: Duration = Duration::from_millis(240);

#[derive(Debug, Clone)]
pub struct Peek { context: help::Context, started: Instant }
impl Peek {
    pub fn context(&self) -> &help::Context { &self.context }
    pub fn started(&self) -> Instant { self.started }
    pub fn opacity(&self, now: Instant) -> f32 { hold_then_fade(self.started, now) }
}

/// A floating box's opacity `now` when it was shown at `started`: full for `PEEK_HOLD`, then linear to none over
/// `PEEK_FADE`. The help peek and the preview's notice are timed by this one rule.
pub fn hold_then_fade(started: Instant, now: Instant) -> f32 {
    let elapsed = now.saturating_duration_since(started);
    if elapsed <= PEEK_HOLD { 1.0 } else {
        (1.0 - (elapsed - PEEK_HOLD).as_secs_f32() / PEEK_FADE.as_secs_f32()).clamp(0.0, 1.0)
    }
}

#[derive(Default)]
pub struct Help {
    context: help::Context,
    query: String,
    selected: usize,
    all_panes: bool,
    peek: Option<Peek>,
}
impl Help {
    pub fn context(&self) -> &help::Context { &self.context }
    pub fn query(&self) -> &str { &self.query }
    pub fn selected(&self) -> usize { self.selected }
    pub fn all_panes(&self) -> bool { self.all_panes }
    pub fn actions(&self, bindings: &KeyBindings) -> Vec<Action> {
        let query = self.query.to_lowercase();
        let mut actions: Vec<_> = ACTIONS.iter()
            .filter(|s| self.all_panes || self.context.lists(s.action))
            .filter(|s| query.split_whitespace().all(|word| {
                let (label, detail) = self.context.words(s.action);
                format!("{} {} {} {} {}", label, detail, s.name, s.group, bindings.labels(s.action))
                    .to_lowercase().contains(word)
            }))
            .map(|s| s.action).collect();
        actions.sort_by_key(|a| matches!(a.spec().scope, Scope::Global | Scope::Workspace | Scope::Restore));
        actions
    }
    pub fn selected_action(&self, bindings: &KeyBindings) -> Option<Action> {
        self.actions(bindings).get(self.selected).copied()
    }
    fn open(&mut self, context: help::Context) {
        self.context = context;
        self.query.clear();
        self.selected = 0;
        self.all_panes = false;
        self.peek = None;
    }
    fn move_selection(&mut self, delta: isize, bindings: &KeyBindings) {
        let count = self.actions(bindings).len();
        self.selected = self.selected.saturating_add_signed(delta).min(count.saturating_sub(1));
    }
}

/// A row's drawer, whole: which tenant it shows (never Help) and whether it stands at full height. The one record a row
/// switch parks and restores; a closed drawer is never full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) struct RowDrawer { pub content: DrawerContent, pub full: bool }
impl Default for RowDrawer {
    fn default() -> Self { Self { content: DrawerContent::Closed, full: false } }
}

#[derive(Clone, Copy)]
struct HelpOrigin { focus: PaneFocus, drawer: DrawerContent, maximized: bool }

pub(in crate::ui) struct LayoutHelp {
    drawer: DrawerContent,
    /// A drawer's key asked for full height: the second half of the shown row's drawer (`RowDrawer`, parked with the
    /// tenant), only true while the drawer is open (`set_drawer`); whether it is drawn is `full_shown`'s, and `settle`
    /// drops it when it is not. Of the Widgets drawer it is the wall (`wall`), which is no height of a drawer.
    full: bool,
    /// The wall is one widget's full card, opened in the drawer (`show_card`); meaningful only while there is a wall.
    card: bool,
    /// The shown row's own drawer while the Widgets stand over it: they are the window's, as Help is, so they go along at a
    /// switch of row, a row parks this one, and it is back when they close.
    covered: RowDrawer,
    /// The pane that had the keys as the Widgets took them, which has them again when they close.
    widgets_from: PaneFocus,
    maximized: bool,
    wide_preview: bool,
    help: Help,
    help_origin: Option<HelpOrigin>,
    help_start_pending: bool,
    help_peek_start_pending: bool,
}

#[derive(Default, Clone, Copy)]
pub(in crate::ui) struct LayoutGates {
    pub editing: bool, pub prompt: bool, pub picker: bool,
}
impl LayoutGates {
    fn reading(self, focus: PaneFocus) -> bool {
        !self.editing && !self.prompt && !self.picker
            && matches!(focus, PaneFocus::NavTree | PaneFocus::Preview)
    }
}

pub(in crate::ui) struct HelpKey<'a> {
    /// The pane a Help opened by this key gives the keys back to (`State::focus_beneath`).
    pub from: PaneFocus,
    pub logical_key: &'a Key, pub action: Option<Action>, pub repeat: bool,
    pub modifiers: Modifiers,
}
pub(in crate::ui) struct StartupRequests { peek: bool, drawer: bool }
pub(in crate::ui) trait StartupHelpPort { fn start_help_peek(&mut self); fn start_help_drawer(&mut self); }
pub(in crate::ui) fn start_pending(requests: StartupRequests, port: &mut impl StartupHelpPort) {
    if requests.peek { port.start_help_peek(); }
    if requests.drawer { port.start_help_drawer(); }
}

pub(in crate::ui) struct PeekInputs {
    pub context: Option<help::Context>, pub from: PaneFocus, pub width: u16, pub height: u16, pub now: Instant,
}
#[derive(Default)]
pub(in crate::ui) struct PeekPreparation {
    pub clear_spill: bool, pub layout: LayoutEffect, pub overlay: Option<PeekOverlay>,
}
pub(in crate::ui) struct PeekOverlay { pub lines: Vec<String>, pub opacity: f32 }

impl LayoutHelp {
    pub(in crate::ui) fn new(drawer: DrawerContent, maximized: bool, start_help: bool, start_peek: bool) -> Self {
        Self { drawer, full: false, card: false, covered: RowDrawer::default(), widgets_from: PaneFocus::NavTree, maximized, wide_preview: false, help: Help::default(), help_origin: None,
            help_start_pending: start_help, help_peek_start_pending: start_peek }
    }
    pub(in crate::ui) fn drawer(&self) -> DrawerContent { self.drawer }
    /// The Widgets drawer is over the whole window: what full height is for this tenant. It is shown
    /// while it has the keys, whatever the preset, and stands over the panes as a maximized pane does, so no terminal under it is
    /// resized. It never becomes another tenant's full height, nor another's becomes it, and a switch of row ends it.
    pub(in crate::ui) fn wall(&self) -> bool { self.drawer == DrawerContent::Widgets && self.full }
    /// The wall shows every session's widgets, or one of them in full that was opened there: the second step of the Widgets' key.
    pub(in crate::ui) fn every_session(&self) -> bool { self.wall() && !self.card }
    /// The wall shows the full card of one of the shown session's widgets, opened in the drawer, which is there again once it closes.
    pub(in crate::ui) fn card(&self) -> bool { self.wall() && self.card }
    /// The Widgets drawer shows one of its widgets in full, or its small cards again; also as Help covers it. A card opened among every
    /// session's changes nothing here.
    pub(in crate::ui) fn show_card(&mut self, shown: bool) {
        if self.row_drawer().content == DrawerContent::Widgets && (!self.full || self.card) { (self.full, self.card) = (shown, shown); }
    }
    /// The focus is on `to`, beneath the open Queue on the pane that gets it back: a pane under the wall, however the focus got
    /// there, ends it. A full card opened in the drawer leaves the drawer.
    pub(in crate::ui) fn focus_moved(&mut self, to: PaneFocus) {
        if to == PaneFocus::Repl { return; }
        if self.card() { self.show_card(false); } else if self.wall() { self.end_widgets(); }
    }
    /// The Widgets' key is pressed with the keys in `focus`: where they are not in the Widgets already, that pane has them again at
    /// the close; from Help, the one it took them from.
    pub(in crate::ui) fn widgets_take_keys_from(&mut self, focus: PaneFocus) {
        if self.row_drawer().content != DrawerContent::Widgets || focus != PaneFocus::Repl {
            let help = self.help_origin.filter(|_| self.drawer == DrawerContent::Help && focus == PaneFocus::Repl);
            self.widgets_from = help.map_or(focus, |origin| origin.focus);
        }
    }
    fn end_widgets(&mut self) {
        let own = std::mem::take(&mut self.covered);
        (self.drawer, self.full) = (own.content, own.full);
    }
    /// The Widgets close, the row's own drawer is as it was, and the keys go to the pane that had them.
    pub(in crate::ui) fn close_widgets(&mut self, base: &LayoutPreset) -> LayoutEffect {
        self.end_widgets();
        let (columns, drawer) = self.spatial_slots(base, self.widgets_from);
        let slot = self.widgets_from.slot();
        let to = if columns.contains(&slot) || drawer == Some(slot) { self.widgets_from } else { PaneFocus::NavTree };
        LayoutEffect { focus: Some(to), monitor_sync: true, redraw: true }
    }
    /// Every change of the drawer goes through here, so a drawer that closes leaves no full height behind. The Widgets cover the
    /// drawer they come over (the one Help covers, under it) and keep nothing of its height, nor another tenant of theirs.
    fn set_drawer(&mut self, drawer: DrawerContent) {
        let was = self.row_drawer();
        if (was.content == DrawerContent::Widgets) != (drawer == DrawerContent::Widgets) {
            self.covered = if drawer == DrawerContent::Widgets { was } else { RowDrawer::default() };
            self.full = false;
        }
        self.drawer = drawer;
        if !drawer.is_open() { self.full = false; }
    }
    /// Whether the drawer is drawn at full height. Only while a tenant (not Help) is shown, the preset has a full
    /// height (`LayoutPreset::full_span`) and the focus is on a pane that height leaves drawn: the drawer or a column
    /// right of it. Focus anywhere else, however it got there, shows the normal layout, so focus never rests on a
    /// pane that is not drawn.
    pub(in crate::ui) fn full_shown(&self, base: &LayoutPreset, focus: PaneFocus) -> bool {
        if !self.full || !self.drawer.is_open() || self.drawer == DrawerContent::Help || self.wall() { return false; }
        self.full_leaves_drawn(base, focus)
    }
    /// Whether the preset has a full height and `focus` is on a pane it leaves drawn: the drawer or a column right of
    /// the covered ones.
    fn full_leaves_drawn(&self, base: &LayoutPreset, focus: PaneFocus) -> bool {
        let preset = self.effective_preset(base);
        preset.full_span().is_some_and(|n| focus == PaneFocus::Repl || preset.columns[n..].iter().any(|c| c.slot == focus.slot()))
    }
    /// An answer that is the preview shows where the drawer covers it: whatever covers it ends, the full height (as any
    /// return to the drawer's height does; the next full height comes from the drawer's key) and maximize.
    pub(in crate::ui) fn uncover_preview(&mut self) { self.full = false; self.maximized = false; }
    /// What a frame lays out: the full height that is not shown is over first (the next one comes from the drawer's
    /// key), then the preset and whether the drawer is drawn full. The frame's only way to its layout.
    pub(in crate::ui) fn frame_layout(&mut self, base: &LayoutPreset, focus: PaneFocus) -> (LayoutPreset, bool) {
        self.settle(base, focus);
        (self.effective_preset(base), self.full_shown(base, focus))
    }
    /// A full height that is not shown is over. Help keeps it, for the drawer Help covers. Run by each frame
    /// (`frame_layout`) and at the start of the drawer's key.
    fn settle(&mut self, base: &LayoutPreset, focus: PaneFocus) {
        if self.wall() { return self.focus_moved(focus); }
        if self.drawer != DrawerContent::Help && !self.full_shown(base, focus) { self.full = false; }
    }
    /// Whether the chat is shown: the drawer is Chat, or Help whose saved origin is Chat. The origin survives the REPL
    /// opening over Help, but then the drawer is the REPL and the chat is not shown.
    pub(in crate::ui) fn chat_shown(&self) -> bool {
        self.drawer == DrawerContent::Chat
            || self.drawer == DrawerContent::Help && self.help_origin.is_some_and(|o| o.drawer == DrawerContent::Chat)
    }
    /// The drawer of the row being left, for its parked view: what the drawer shows, or under Help what Help covers,
    /// with its height (Help keeps the flag for the drawer it covers).
    pub(in crate::ui) fn row_drawer(&self) -> RowDrawer {
        let shown = if self.drawer == DrawerContent::Help { self.help_origin.map_or(DrawerContent::Closed, |o| o.drawer) } else { self.drawer };
        let content = if shown == DrawerContent::Help { DrawerContent::Closed } else { shown };
        RowDrawer { content, full: self.full }
    }
    /// What the row being left parks: the height that is shown, not a flag the focus has since made stale (`settle`, as
    /// the drawer's key runs it), so a row left with the focus on a pane the full height covers comes back at its own.
    /// Under the Widgets it is the drawer they cover.
    pub(in crate::ui) fn park_drawer(&mut self, base: &LayoutPreset, focus: PaneFocus) -> RowDrawer {
        self.settle(base, focus);
        let drawer = self.row_drawer();
        if drawer.content == DrawerContent::Widgets { self.covered } else { drawer }
    }
    /// The entered row's own drawer replaces the left row's, at the height it was left at. Help is the window's, not a
    /// row's: it closes, and the layout it hid comes back with the focus it took (focus still in Help goes to where
    /// Help was opened from). Focus in the drawer moves to the tree only when the entered row's drawer is closed; a
    /// full-height drawer that the focus would leave covered takes the focus instead (focus never rests on a pane that
    /// is not drawn, and the frame would otherwise end the full height at once), but only for a switch a person made
    /// (`person_driven`) and with no pane maximized: any other arrival, or one that has the person reading a pane alone,
    /// moves no focus and the frame ends the height, as it does for a focus that is on a covered pane by any path. The Widgets
    /// go along, over the entered row's drawer, a full card opened there closed; the wall ends, and the keys are where they were before it.
    pub(in crate::ui) fn enter_row_drawer(&mut self, row: RowDrawer, focus: PaneFocus, base: &LayoutPreset, person_driven: bool) -> LayoutEffect {
        debug_assert!(row.content != DrawerContent::Help, "Help is not a row's drawer");
        self.show_card(false);
        let shown = self.row_drawer();
        if shown.content == DrawerContent::Widgets && !shown.full {
            let help = self.drawer == DrawerContent::Help;
            let closed = if help { self.close_help() } else { LayoutEffect::default() };
            self.covered = row;
            return LayoutEffect { focus: closed.focus.filter(|_| focus == PaneFocus::Repl), monitor_sync: true, redraw: true };
        }
        let mut to = if self.wall() { self.widgets_from } else { focus };
        if self.drawer == DrawerContent::Help {
            if let Some(origin) = self.help_origin {
                self.maximized = origin.maximized;
                if focus == PaneFocus::Repl { to = origin.focus; }
            }
            self.help.peek = None;
        }
        self.help_origin = None;
        self.set_drawer(row.content);
        self.full = row.full && row.content.is_open();
        if person_driven && !self.maximized && self.full && self.effective_preset(base).full_span().is_some()
            && !self.full_leaves_drawn(base, to) { to = PaneFocus::Repl; }
        if to == PaneFocus::Repl && !row.content.is_open() { to = PaneFocus::NavTree; }
        LayoutEffect { focus: (to != focus).then_some(to), monitor_sync: true, redraw: true }
    }
    pub(in crate::ui) fn maximized(&self) -> bool { self.maximized }
    pub(in crate::ui) fn wide_preview(&self) -> bool { self.wide_preview }
    pub(in crate::ui) fn help(&self) -> &Help { &self.help }
    pub(in crate::ui) fn peek(&self) -> Option<&Peek> { self.help.peek.as_ref() }

    pub(in crate::ui) fn toggle_drawer(&mut self, tenant: DrawerContent, focus: PaneFocus) -> LayoutEffect {
        assert!(matches!(tenant, DrawerContent::Repl | DrawerContent::Terminal | DrawerContent::Monitor | DrawerContent::Chat | DrawerContent::Widgets));
        self.set_drawer(self.drawer.toggle(tenant));
        self.help_origin = None;
        LayoutEffect { focus: if self.drawer.is_open() { Some(PaneFocus::Repl) }
            else if focus == PaneFocus::Repl { Some(PaneFocus::NavTree) } else { None },
            monitor_sync: true, redraw: true }
    }
    /// Show `tenant`'s drawer: closed opens it, another tenant's is swapped for it with the height kept, and `tenant`'s own is
    /// left as it is, at the height it has. Focus goes into the drawer.
    pub(in crate::ui) fn show_drawer(&mut self, tenant: DrawerContent) -> LayoutEffect {
        assert!(matches!(tenant, DrawerContent::Repl | DrawerContent::Terminal | DrawerContent::Monitor | DrawerContent::Chat | DrawerContent::Widgets));
        if self.drawer != tenant { self.set_drawer(tenant); }
        self.help_origin = None;
        LayoutEffect { focus: Some(PaneFocus::Repl), monitor_sync: true, redraw: true }
    }
    /// A drawer's own key: closed opens it, open goes to full height, full closes it. Another tenant's key swaps and
    /// keeps the height. Callers that only close a drawer use `toggle_drawer`, one step whatever the height.
    /// A preset with no full height (`full_span` is `None`) goes from open to closed. The Widgets drawer's second step is every
    /// session's, in every preset, also from a full card opened in the drawer.
    pub(in crate::ui) fn cycle_drawer(&mut self, tenant: DrawerContent, focus: PaneFocus, base: &LayoutPreset) -> LayoutEffect {
        self.settle(base, focus);
        if tenant == DrawerContent::Widgets {
            if self.every_session() { return self.close_widgets(base); }
            self.widgets_take_keys_from(focus);
            if self.drawer == tenant {
                (self.full, self.card) = (true, false);
                return LayoutEffect { focus: Some(PaneFocus::Repl), redraw: true, ..Default::default() };
            }
        }
        if self.drawer != tenant || self.full || self.effective_preset(base).full_span().is_none() {
            return self.toggle_drawer(tenant, focus);
        }
        self.full = true;
        LayoutEffect { focus: Some(PaneFocus::Repl), redraw: true, ..Default::default() }
    }
    pub(in crate::ui) fn show_repl_automatically(&mut self, enabled: bool, base_has_drawer: bool) {
        if enabled && base_has_drawer && self.drawer != DrawerContent::Repl { self.set_drawer(DrawerContent::Repl); }
    }
    pub(in crate::ui) fn show_demo_repl(&mut self) {
        self.drawer = DrawerContent::Repl;
    }
    pub(in crate::ui) fn terminal_spawn_failed(&mut self) {
        self.set_drawer(DrawerContent::Closed);
    }
    pub(in crate::ui) fn restore_available(&self, focus: PaneFocus, gates: LayoutGates) -> bool {
        !self.wall() && (self.maximized() || self.wide_preview() && gates.reading(focus))
    }
    pub(in crate::ui) fn layout_action(&mut self, action: Option<Action>, context: &help::Context,
        focus: PaneFocus, gates: LayoutGates) -> Option<LayoutEffect> {
        let action = action.filter(|a| context.allows(*a))?;
        let mut effect = LayoutEffect { redraw: true, ..Default::default() };
        match action {
            // The wall and the Queue have the whole window: no key changes the layout beneath them, unseen.
            Action::MaximizePane | Action::ToggleWidePreview if self.wall() || context.queue => {}
            Action::MaximizePane => self.maximized = true,
            Action::RestoreLayout if self.maximized => self.maximized = false,
            Action::RestoreLayout if self.wide_preview && gates.reading(focus) => self.wide_preview = false,
            Action::ToggleWidePreview => {
                self.wide_preview = !self.wide_preview;
                if self.wide_preview && focus == PaneFocus::Llm { effect.focus = Some(PaneFocus::Preview); }
            }
            _ => return None,
        }
        Some(effect)
    }
    pub(in crate::ui) fn reveal_agent(&mut self) -> LayoutEffect {
        self.wide_preview = false;
        LayoutEffect { focus: Some(PaneFocus::Llm), ..Default::default() }
    }
    pub(in crate::ui) fn maximize_slot(&self, focus: PaneFocus, leave_line: bool) -> Option<Slot> {
        maximize_slot(self.maximized || self.wall() && focus == PaneFocus::Repl, focus, leave_line)
    }
    pub(in crate::ui) fn effective_preset(&self, base: &LayoutPreset) -> LayoutPreset {
        let mut preset = if self.wide_preview() { base.wide_preview() } else { base.clone() };
        if self.drawer == DrawerContent::Help && preset.drawer.is_none() { preset.drawer = Some(Slot::Repl); }
        preset
    }
    pub(in crate::ui) fn spatial_slots(&self, base: &LayoutPreset, focus: PaneFocus) -> (Vec<Slot>, Option<Slot>) {
        if self.wall() { return (vec![Slot::Repl], None); }
        let preset = self.effective_preset(base);
        let mut columns: Vec<Slot> = preset.columns.iter().map(|c| c.slot).collect();
        // At full height the drawer stands where the columns it covers were: the first column.
        if let (true, Some(slot), Some(n)) = (self.full_shown(base, focus), preset.drawer, preset.full_span()) {
            columns.splice(..n, [slot]);
            return (columns, None);
        }
        (columns, if self.drawer.is_open() { preset.drawer } else { None })
    }
    pub(in crate::ui) fn open_help(&mut self, context: help::Context, focus: PaneFocus) -> LayoutEffect {
        if self.help_origin.is_none() {
            self.help_origin = Some(HelpOrigin { focus, drawer: self.drawer, maximized: self.maximized });
        }
        self.help.open(context);
        self.drawer = DrawerContent::Help;
        self.maximized = false;
        LayoutEffect { focus: Some(PaneFocus::Repl), redraw: true, ..Default::default() }
    }
    pub(in crate::ui) fn close_help(&mut self) -> LayoutEffect {
        let focus = if let Some(origin) = self.help_origin {
            self.set_drawer(origin.drawer);
            self.help_origin = None;
            self.maximized = origin.maximized;
            origin.focus
        } else { self.set_drawer(DrawerContent::Closed); PaneFocus::NavTree };
        self.help.peek = None;
        LayoutEffect { focus: Some(focus), redraw: true, ..Default::default() }
    }
    pub(in crate::ui) fn move_help_selection(&mut self, delta: isize, bindings: &KeyBindings) {
        self.help.move_selection(delta, bindings);
    }
    /// Input is already converted to whole wheel rows by the pointer dispatcher.
    pub(in crate::ui) fn help_wheel(&mut self, rows: i32, focus: PaneFocus, bindings: &KeyBindings) -> Option<LayoutEffect> {
        if self.drawer != DrawerContent::Help || focus != PaneFocus::Repl { return None; }
        self.move_help_selection(-(rows as isize), bindings);
        Some(LayoutEffect { redraw: true, ..Default::default() })
    }
    pub(in crate::ui) fn start_peek(&mut self, context: help::Context, now: Instant) {
        self.help.peek = Some(Peek { context, started: now });
    }
    pub(in crate::ui) fn take_startup_requests(&mut self) -> StartupRequests {
        StartupRequests { peek: std::mem::take(&mut self.help_peek_start_pending),
            drawer: std::mem::take(&mut self.help_start_pending) }
    }
    pub(in crate::ui) fn expire_peek(&mut self, now: impl FnOnce() -> Instant) -> bool {
        if self.peek().is_some_and(|p| p.opacity(now()) <= 0.0) {
            self.help.peek = None;
            true
        } else { false }
    }
    pub(in crate::ui) fn peek_fading(&self, now: impl FnOnce() -> Instant) -> bool {
        self.peek().is_some_and(|p| now().saturating_duration_since(p.started()) >= PEEK_HOLD)
    }
    pub(in crate::ui) fn peek_deadline(&self) -> Option<Instant> { self.peek().map(|p| p.started() + PEEK_HOLD) }
    /// Called after chrome draw. A promotion changes the next frame's chrome, never the current one.
    pub(in crate::ui) fn prepare_peek(&mut self, dialog: bool, inputs: Option<PeekInputs>, bindings: &KeyBindings) -> PeekPreparation {
        if dialog { self.help.peek = None; return PeekPreparation { clear_spill: true, ..Default::default() }; }
        let Some(peek) = self.peek().cloned() else { return PeekPreparation::default(); };
        let inputs = inputs.expect("a live peek has preparation inputs");
        let opacity = peek.opacity(inputs.now);
        if opacity <= 0.0 || Some(&peek.context) != inputs.context.as_ref() {
            self.help.peek = None;
            return PeekPreparation::default();
        }
        let mut lines = help::peek_lines(&peek.context, bindings);
        if peek.context.overview {
            help::cut_to_the_page(&mut lines, inputs.width.saturating_sub(4) as usize, inputs.height.saturating_sub(2) as usize);
        }
        let longest = lines.iter().map(|s| unicode_width::UnicodeWidthStr::width(s.as_str())).max().unwrap_or(0);
        if (inputs.width.saturating_sub(4) as usize) < longest || inputs.height < lines.len() as u16 + 2 {
            let layout = self.open_help(peek.context, inputs.from);
            PeekPreparation { layout, ..Default::default() }
        } else { PeekPreparation { clear_spill: true, overlay: Some(PeekOverlay { lines, opacity }), ..Default::default() } }
    }
    pub(in crate::ui) fn help_key(&mut self, key: HelpKey<'_>, context: help::Context, focus: PaneFocus,
        bindings: &KeyBindings, now: impl FnOnce() -> Instant) -> HelpKeyEffect {
        let HelpKey { from, logical_key, action, repeat, modifiers } = key;
        let Modifiers { ctrl, super_, .. } = modifiers;
        let mut effect = HelpKeyEffect::default();
        if !repeat && action == Some(Action::ToggleHelpDrawer) {
            effect.layout = Some(if self.drawer == DrawerContent::Help && !context.queue { self.close_help() } else { self.open_help(context, from) });
            effect.consumed = true;
            return effect;
        }
        if action == Some(Action::ToggleHelp) {
            tracing::debug!(target: "sot::ui::input::global_keys", repeat, peek = self.help.peek.is_some(), ?context, "context help requested");
            effect.consumed = true;
            if repeat { return effect; }
            if self.drawer == DrawerContent::Help && focus == PaneFocus::Repl { effect.layout = Some(self.close_help()); }
            else if let Some(peek) = self.help.peek.take() { effect.layout = Some(self.open_help(peek.context, from)); }
            else {
                self.start_peek(context, now());
                effect.layout = Some(LayoutEffect { redraw: true, ..Default::default() });
            }
            return effect;
        }
        effect.dismissed_peek = self.help.peek.take().is_some();
        if effect.dismissed_peek && *logical_key == Key::Named(NamedKey::Escape) { effect.consumed = true; return effect; }
        if self.drawer != DrawerContent::Help || focus != PaneFocus::Repl
            || action.is_some_and(|a| matches!(a.spec().scope, Scope::Global | Scope::Workspace | Scope::Restore | Scope::Quit)) {
            return effect;
        }
        if let Some(logged) = crate::ui::input::keypress::key_texts(logical_key, modifiers).1 {
            tracing::debug!(target: "sot::ui::input::global_keys", { event.logical_key = %logged.key(), ?action }, "help drawer key");
        }
        match logical_key {
            _ if action == Some(Action::HelpClose) => effect.layout = Some(self.close_help()),
            _ if action == Some(Action::HelpUp) => self.move_help_selection(-1, bindings),
            _ if action == Some(Action::HelpDown) => self.move_help_selection(1, bindings),
            _ if action == Some(Action::HelpPageUp) => self.move_help_selection(-8, bindings),
            _ if action == Some(Action::HelpPageDown) => self.move_help_selection(8, bindings),
            _ if action == Some(Action::HelpScope) && !repeat => { self.help.all_panes = !self.help.all_panes; self.help.selected = 0; }
            Key::Named(NamedKey::Backspace) => { self.help.query.pop(); self.help.selected = 0; }
            _ if action == Some(Action::HelpManual) && !repeat => {
                effect.browser = self.help.selected_action(bindings).map(HelpBrowser::Manual);
            }
            _ if action == Some(Action::HelpCheatSheet) && !repeat => {
                effect.browser = Some(HelpBrowser::CheatSheet(help::cheat_sheet_html(bindings)));
            }
            Key::Character(c) if !ctrl && !super_ => { self.help.query.push_str(c); self.help.selected = 0; }
            Key::Named(NamedKey::Space) => { self.help.query.push(' '); self.help.selected = 0; }
            _ => {}
        }
        effect.consumed = true;
        effect.browsing_redraw = true;
        effect
    }
}
