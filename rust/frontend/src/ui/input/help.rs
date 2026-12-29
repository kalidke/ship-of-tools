//! Contextual help is a view of the dispatch catalog, never a second shortcut list.
use crate::ui::nav::Mode;
use crate::ui::input::keybindings::{Action, ActionSpec, KeyBindings, Scope, ACTIONS};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
    Frame,
};
#[cfg(test)]
use std::time::Instant;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Nav,
    Preview,
    Repl,
    Terminal,
    Monitor,
    Chat,
    Widgets,
    Agent,
    Help,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Confirmation {
    #[default]
    None,
    Delete,
    ChatStart,
    PlaceOpen,
    Discard,
    Stale,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    pub pane: Pane,
    pub mode: Mode,
    pub file: Option<String>,
    pub image: bool,
    pub drawing: bool,
    pub canvas: bool,
    /// Words are selected on a PDF page: the copy chord copies them.
    pub pdf_text: bool,
    pub pages: bool,
    pub picker: bool,
    pub prompt: bool,
    pub editing: bool,
    pub editable: bool,
    pub confirmation: Confirmation,
    pub modal: bool,
    pub restore: bool,
    /// The tree's cursor is on a session's row or an ended chat's.
    pub session: bool,
    pub alternate_screen: bool,
    /// The Chat drawer shows a modal screen (the channel picker or the Connect step), whose own words name its keys.
    pub chat_picking: bool,
    /// A web page is the preview's content (`PreviewShows::web`, whether or not the view is out of the window at this moment:
    /// a box over the preview hides it, and a context that followed the view would change under the box that was started
    /// for it) and holds the keys while it is focused: of its keys only the window's own (Global and
    /// Quit) and the preview pane's Escape (Restore, then Reading) run, which is also what the view takes from the page
    /// (`web_chords`).
    pub web_page: bool,
    /// The overview has the keys, in the preview's place: a page's keys, under its own name.
    pub overview: bool,
    /// The overview's page is the Queue, opened by its key.
    pub queue: bool,
    /// The Projects mode holds a session for placing.
    pub placing: bool,
    /// The Widgets drawer shows every session's, over the whole window.
    pub wall: bool,
    /// It shows one widget in full, over the whole window.
    pub card: bool,
    /// It has no full cards, being drawn by the window itself or by the page of an older hub: Enter goes to the session at once.
    pub no_cards: bool,
}
/// Who the drawer's keys, paste, wheel and line scroll reach: the one decision every handler matches, with no
/// wildcard. Only `Repl` reaches the REPL's draft and scrollback; `Chat` reaches the chat's reading keys and its draft;
/// `Widgets` its mark, its scroll and Escape; an `Inert` tenant (Monitor, Help) takes nothing but Escape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerInput { Repl, Terminal, Chat, Widgets, Inert }
impl DrawerInput {
    pub fn of(drawer: crate::ui::DrawerContent) -> Self {
        use crate::ui::DrawerContent as D;
        match drawer {
            D::Closed | D::Repl => Self::Repl,
            D::Terminal => Self::Terminal,
            D::Chat => Self::Chat,
            D::Widgets => Self::Widgets,
            D::Monitor | D::Help => Self::Inert,
        }
    }
}
impl Pane {
    pub fn of_drawer(drawer: crate::ui::DrawerContent) -> Pane {
        use crate::ui::DrawerContent as D;
        match drawer {
            D::Closed | D::Repl => Pane::Repl,
            D::Terminal => Pane::Terminal,
            D::Monitor => Pane::Monitor,
            D::Help => Pane::Help,
            D::Chat => Pane::Chat,
            D::Widgets => Pane::Widgets,
        }
    }
}
impl Context {
    /// The page's context, which the view's chords are built from: the preview focused with a page in it and a layer to
    /// undo, so `pane.restore`'s own chords, whatever they are bound to, are taken with the window's other keys.
    pub fn web_chords() -> Self {
        Self { pane: Pane::Preview, web_page: true, restore: true, ..Self::default() }
    }
    /// `web_chords` of the overview's and the Queue's page, which does the session keys itself (`page_keys`).
    pub fn overview_chords() -> Self {
        Self { overview: true, ..Self::web_chords() }
    }
    /// `input.cancel` lets the held session go here, before `pane.restore` and the pane's own way back: in the navigation pane
    /// and the preview's, a page there included, and in any other pane but Help where a layer would be undone. A program's
    /// pane with nothing to undo, an editor, a prompt and the picker keep their own Escape.
    pub fn lets_go(&self) -> bool {
        self.placing && !(self.editing || self.prompt || self.picker)
            && (matches!(self.pane, Pane::Nav | Pane::Preview) || self.restore && self.pane != Pane::Help)
    }
    pub fn allows(&self, action: Action) -> bool {
        use Scope::*;
        // The two window keys with exceptions: a question, a prompt or the folder picker is about the tree or the edit it
        // stands over, so it keeps its own keys, and Help's cheat sheet has the Projects mode's chord there.
        let asked = self.confirmation != Confirmation::None || self.prompt || self.picker;
        if asked && action == Action::QueueToggle || (asked || self.pane == Pane::Help) && action == Action::ProjectsToggle {
            return false;
        }
        if self.confirmation != Confirmation::None {
            return match action.spec().scope {
                Global => true,
                Workspace => !self.editing,
                DeleteConfirm => self.confirmation == Confirmation::Delete,
                ChatStart => self.confirmation == Confirmation::ChatStart,
                PlaceOpen => self.confirmation == Confirmation::PlaceOpen,
                DiscardConfirm => self.confirmation == Confirmation::Discard,
                StaleEdit => self.confirmation == Confirmation::Stale,
                Modal => matches!(self.confirmation, Confirmation::Delete | Confirmation::ChatStart | Confirmation::PlaceOpen),
                _ => false,
            };
        }
        if self.lets_go() {
            match action {
                Action::Cancel => return true,
                Action::RestoreLayout | Action::ReturnNav => return false,
                _ => {}
            }
        }
        if self.web_page && self.pane == Pane::Preview && !matches!(action.spec().scope, Global | Quit | Restore | Reading)
            && (self.overview || action.spec().scope != Workspace) {
            return false;
        }
        let nav = self.pane == Pane::Nav && !self.picker && !self.prompt;
        let preview = self.pane == Pane::Preview && !self.editing;
        let text = preview && !self.image && !self.canvas;
        let repl = self.pane == Pane::Repl;
        let file = self.file.is_some();
        match action.spec().scope {
            Global => true,
            Workspace => !self.editing,
            Restore => self.restore && !self.modal,
            Scroll => !self.editing && (text || repl || self.pane == Pane::Chat),
            Text => text,
            CopyText => text || (preview && !self.canvas && self.pdf_text),
            HalfScroll => text || repl,
            Picker => self.pane == Pane::Nav && self.picker,
            Nav => nav,
            Quit => !self.editing && !self.picker && !self.prompt,
            FileNav => nav && file,
            Files => nav && self.mode == Mode::Files,
            Projects => nav && self.mode == Mode::Projects,
            FilesOrPicker => (nav && self.mode == Mode::Files) || (self.pane == Pane::Nav && self.picker),
            Navigation => nav || self.picker,
            Session => nav && matches!(self.mode, Mode::Sessions | Mode::Projects) && self.session,
            File => (nav || preview) && file,
            Quarto => (nav || preview) && self.file.as_ref().is_some_and(|p| p.ends_with(".qmd")),
            Julia => nav && self.file.as_ref().is_some_and(|p| p.ends_with(".jl")),
            Repl => repl,
            Pty => repl || matches!(self.pane, Pane::Terminal | Pane::Agent | Pane::Chat),
            Llm => self.pane == Pane::Agent,
            Pages => preview && self.pages && !self.canvas,
            Image => preview && self.image && !self.canvas,
            Drawing => preview && self.drawing,
            Preview => preview,
            Reading => preview || repl || matches!(self.pane, Pane::Chat | Pane::Widgets),
            Chat => self.pane == Pane::Chat,
            Widgets => self.pane == Pane::Widgets,
            PreviewFile => preview && self.editable && !self.canvas,
            PageScroll => {
                (text && !self.pages)
                    || repl
                    || matches!(self.pane, Pane::Chat | Pane::Widgets)
                    || matches!(self.pane, Pane::Agent | Pane::Terminal) && !self.alternate_screen
            }
            Edit => self.editing,
            Modal => self.editing || self.picker || self.prompt,
            Prompt => self.prompt,
            Help => self.pane == Pane::Help,
            DeleteConfirm | ChatStart | PlaceOpen | DiscardConfirm | StaleEdit => false,
            // the page's own: the window runs none of them
            Overview | Queue | QueuePage => false,
        }
    }
    /// Help lists the action here: the window runs it, or the page that has the keys may. The window does not know whether the page has its
    /// Queue open beside the overview, nor whether a decision page shows.
    pub fn lists(&self, action: Action) -> bool {
        match action.spec().scope {
            Scope::Overview => self.overview && !self.queue,
            Scope::Queue | Scope::QueuePage => self.overview,
            _ => self.allows(action),
        }
    }
    /// The keys Help shows for `action` here: only those it wins. Over the overview and the Queue a key the page takes is the page's.
    pub fn keys(&self, bindings: &KeyBindings, action: Action) -> Vec<String> {
        if !self.overview {
            return bindings.active_labels(action, self.literal_text(), |a| self.allows(a));
        }
        let scope = match action.spec().scope {
            page if page.in_title().is_some() => page,
            _ if self.queue => Scope::Queue,
            _ => Scope::Overview,
        };
        bindings.page_labels(action, scope, |a| self.allows(a))
    }
    /// Does the focused pane consume typed characters? Agent, terminal and
    /// Julia input, the editor, prompts, and Help's own search field. A chord
    /// that is just a printable key never dispatches here
    /// (`KeyBindings::resolve`'s `literal_text`).
    pub fn consumes_text(&self) -> bool {
        self.editing
            || self.prompt
            || matches!(self.pane, Pane::Agent | Pane::Terminal | Pane::Repl | Pane::Help | Pane::Chat)
    }
    /// Whether a bare printable chord stays typed text (`KeyBindings::resolve`'s `literal_text`): the pane consumes
    /// text, except while a one-line question stands. The question names its keys (`y`, `r`, `k`), which are bare
    /// printable chords bound only for it (`allows`), and every other key answers it, so none is text there. The
    /// pane's text is not reached either way: the editor and the nav prompt take every key at a question.
    pub fn literal_text(&self) -> bool {
        self.consumes_text() && self.confirmation == Confirmation::None
    }
    /// The action a key press resolves to in this context: the window's one resolution, which the key path and the
    /// tests both call.
    pub fn resolve(&self, bindings: &KeyBindings, key: &winit::keyboard::Key, base: Option<&winit::keyboard::Key>, m: crate::ui::Modifiers) -> Option<Action> {
        bindings.resolve(key, base, m, self.literal_text(), |a| self.allows(a))
    }
    pub fn title(&self) -> String {
        let pane = match self.pane {
            Pane::Nav => match self.mode {
                Mode::Files => "Files",
                Mode::Modules => "Modules",
                Mode::Sessions => "Sessions",
                Mode::Hosts => "Hosts",
                Mode::Projects => "Projects",
            },
            Pane::Preview if self.queue => "Queue",
            Pane::Preview if self.overview => "Overview",
            Pane::Preview if self.editing => "Editor",
            Pane::Preview if self.web_page => "Preview · web page",
            Pane::Preview if self.pages => "Preview · pages",
            Pane::Preview if self.image => "Preview · image",
            Pane::Preview => "Preview · text",
            Pane::Repl => "Julia",
            Pane::Terminal => "Terminal",
            Pane::Monitor => "Monitor",
            Pane::Chat => "Chat",
            Pane::Widgets => "Widgets",
            Pane::Agent => "Agent",
            Pane::Help => "Help",
        };
        if self.picker {
            format!("{pane} · choose a folder")
        } else if self.prompt {
            format!("{pane} · input")
        } else {
            pane.into()
        }
    }
    /// What `action` is called here and what it does, for the help box and the Help drawer: the catalog's words, but for the way
    /// back to the tree, which over the Queue or every session's widgets closes them and from a widget's full card leads to the small ones,
    /// and the widgets' own keys among them.
    pub fn words(&self, action: Action) -> (&'static str, &'static str) {
        if self.queue && action == Action::ReturnNav {
            return ("Close the decision page or the Queue", "Close the open decision page; with none open close the Queue and give the keys back to the pane that had them.");
        }
        match action {
            Action::ToggleWidgetsDrawer if self.pane == Pane::Widgets && !self.wall => ("Every session", "Show every session's widgets, over the whole window."),
            Action::ReturnNav if self.card => ("Back to the cards", "Close the full card and show the small ones, with the same one marked."),
            Action::WidgetsOpen if self.card || self.no_cards => ("Go to the session", "Show the widget's session, and of a picture its file in the preview."),
            Action::ToggleWidgetsDrawer | Action::ReturnNav if self.wall => ("Close", "Close the widgets and give the keys back to the pane that had them."),
            _ => (action.spec().label, action.spec().detail),
        }
    }
    pub fn note(&self) -> &'static str {
        match self.confirmation {
            Confirmation::Delete => return "Confirm the deletion the question names, or press another key to cancel.",
            Confirmation::ChatStart => return "Start the project's chat with the agent of your choice, or press another key to cancel.",
            Confirmation::PlaceOpen => return "Open the place whose whole address the question shows, or press another key to leave it unopened.",
            Confirmation::Discard => return "Confirm discarding unsaved edits, or press another key to keep editing.",
            Confirmation::Stale => return "The file changed on disk. Reload it or keep editing before other editor commands are available.",
            Confirmation::None => {}
        }
        match self.pane {
            Pane::Agent | Pane::Terminal => "These are SoT controls. The application inside the terminal owns its other shortcuts.",
            Pane::Monitor => "Monitor displays host resource charts. Use drawer or focus shortcuts to return to work.",
            Pane::Widgets => "Each widget is a small file a job writes in its session's folder. One that was not updated in time says so.",
            _ if self.editing => "Type to edit. Arrow keys move the cursor; Shift extends the selection. Save before closing to keep changes.",
            _ if self.prompt => "Type your value, confirm, or cancel. Navigation shortcuts are inactive while entering text.",
            _ => "Actions and shortcuts below use the current pane context and loaded keybindings.",
        }
    }
}

/// The action is of a file's row or the Files tree, which the Projects mode does not have.
pub fn is_a_files_key(action: Action) -> bool {
    matches!(action.spec().scope, Scope::Files | Scope::FilesOrPicker | Scope::FileNav | Scope::File | Scope::Quarto | Scope::Julia)
}

pub use super::layout_help::Help;
#[cfg(test)]
use super::layout_help::{PEEK_FADE, PEEK_HOLD};

/// The hints that fit `width`, the help entry always among them, whole: `None` where even the help entry does not fit or no key opens
/// Help here, so a caller never shows a hint cut.
pub fn border(context: &Context, bindings: &KeyBindings, width: usize) -> Option<String> {
    let hints = border_hints(context, bindings, width);
    (!hints.is_empty() && unicode_width::UnicodeWidthStr::width(hints.as_str()) <= width).then_some(hints)
}

/// The hints that fit `width`, and the help entry always, so the text is wider than `width` only where the help entry alone is.
fn border_hints(context: &Context, bindings: &KeyBindings, width: usize) -> String {
    if context.pane == Pane::Help {
        return format!(
            "{} Return · {} Scope",
            bindings.first_label(Action::HelpClose),
            bindings.first_label(Action::HelpScope)
        );
    }
    // the first key that opens Help from here: a key that types is a program's or the page's
    let help = [Action::ToggleHelp, Action::ToggleHelpDrawer].into_iter().find_map(|a| context.keys(bindings, a).into_iter().next()).map(|key| format!("{key} Help"));
    let preferred: &[Action] = if context.picker {
        &[Action::SessionCreate, Action::SessionCreateCodex]
    } else if context.editing {
        &[Action::EditSave, Action::Cancel]
    } else {
        match context.pane {
            Pane::Preview if context.image => &[Action::PreviewPngZoomIn, Action::PreviewPngReset],
            Pane::Preview if context.pages => &[Action::PageNext, Action::PagePrev],
            Pane::Preview => &[Action::PreviewCopySelection, Action::EditFile, Action::CopyCode],
            Pane::Nav if context.file.as_ref().is_some_and(|p| p.ends_with(".jl")) => {
                &[Action::RunCurrent, Action::RunFresh]
            }
            Pane::Nav => &[Action::NavExpand, Action::NavOpen],
            Pane::Repl => &[Action::ReplSubmit, Action::ReplClear],
            Pane::Agent => &[Action::Paste, Action::CopySelection, Action::CopyOneLine],
            // While the channel picker is open, Enter picks and the draft's hints would mislead: only Help is named.
            Pane::Chat if context.chat_picking => &[],
            Pane::Chat => &[Action::ChatSend, Action::ChatNewline, Action::ChatPostFile, Action::ChatSetup, Action::ChatCopySelection],
            Pane::Widgets => &[Action::ToggleWidgetsDrawer, Action::WidgetsOpen],
            _ => &[],
        }
    };
    let mut hints = Vec::new();
    for &a in preferred.iter().filter(|a| context.allows(**a)) {
        let keys = context.keys(bindings, a);
        let Some(key) = keys.first() else {
            continue;
        };
        let hint = format!("{} {}", key, context.words(a).0);
        let candidate = hints.iter().chain(std::iter::once(&hint)).chain(&help).cloned().collect::<Vec<_>>().join(" · ");
        if unicode_width::UnicodeWidthStr::width(candidate.as_str()) <= width {
            hints.push(hint);
        }
    }
    hints.extend(help);
    hints.join(" · ")
}
pub fn truncate(s: &str, width: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > width {
            break;
        }
        out.push(c);
        used += w;
    }
    out
}

/// The transient list contains this pane's actions. Global controls remain in
/// the drawer so the short overlay stays readable at normal pane widths.
pub fn peek_lines(context: &Context, bindings: &KeyBindings) -> Vec<String> {
    let mut lines = vec![format!("{} · actions", context.title()), String::new()];
    for spec in ACTIONS.iter().filter(|s| {
        context.lists(s.action)
            && !matches!(s.scope, Scope::Global | Scope::Workspace | Scope::Restore)
    }) {
        let keys = context.keys(bindings, spec.action);
        if !keys.is_empty() {
            lines.push(format!("{}  ·  {}", keys.join(" / "), context.words(spec.action).0));
        }
    }
    if lines.len() == 2 {
        lines.push(context.note().into());
    }
    lines.push(String::new());
    let key = |action, words: &str| context.keys(bindings, action).first().map(|key| format!("{key}{words}: drawer · "));
    let drawer = key(Action::ToggleHelp, " again").or_else(|| key(Action::ToggleHelpDrawer, "")).unwrap_or_default();
    lines.push(format!("{drawer}{CLOSE}"));
    lines
}

/// How the help box's last line ends.
const CLOSE: &str = "Esc close";

/// The box's lines cut to `rows` and each to `width`: over the overview and the Queue the box never goes to the drawer for want of room,
/// since the drawer closes the Queue. The list gives up its last rows, and the last line counts them after the drawer and its key, which a
/// narrow box then cuts last.
pub(super) fn cut_to_the_page(lines: &mut Vec<String>, width: usize, rows: usize) {
    use unicode_width::UnicodeWidthStr;
    let (last, over) = (lines.len() - 1, lines.len().saturating_sub(rows));
    if over > 0 {
        // the blank row above the last line goes first; the title and the blank row beneath it are no actions
        let actions = (over - 1).min(last - 3);
        if actions > 0 {
            let end = lines[last].len() - CLOSE.len();
            lines[last].insert_str(end, &format!("{actions} more · "));
        }
        lines.drain(last.saturating_sub(over)..last);
    }
    for line in lines.iter_mut().filter(|line| line.width() > width) {
        crate::ui::preview::notice::ellipsize(line, width);
    }
}

#[allow(clippy::too_many_lines, reason = "renders the Help drawer; predates the 100-line limit")]
pub fn render(frame: &mut Frame<'_>, rect: Rect, help: &Help, bindings: &KeyBindings) {
    if rect.width < 4 || rect.height < 3 {
        return;
    }
    let width = rect.width as usize;
    let actions = help.actions(bindings);
    let selected = help.selected().min(actions.len().saturating_sub(1));
    let detail_rows = if rect.height >= 11 { 4 } else { 0 };
    let list_rows = (rect.height as usize)
        .saturating_sub(3 + detail_rows)
        .max(1);
    let first = selected.saturating_sub(list_rows - 1);
    let mut lines = vec![
        Line::from(Span::styled(
            truncate(
                &format!(
                    "About: {}   ·   {}",
                    help.context().title(),
                    if help.all_panes() {
                        "All panes"
                    } else {
                        "This pane"
                    }
                ),
                width,
            ),
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(truncate(&format!("Search: {}▏", help.query()), width)),
    ];
    for (i, a) in actions.iter().enumerate().skip(first).take(list_rows) {
        let keys = help.context().keys(bindings, *a);
        let key_label = if help.all_panes() && !help.context().lists(*a) {
            bindings.labels(*a)
        } else if keys.is_empty() {
            "binding shadowed".into()
        } else {
            keys.join(" / ")
        };
        let label = format!(
            "{} {}  ·  {}",
            if i == selected { "›" } else { " " },
            help.context().words(*a).0,
            key_label
        );
        lines.push(Line::from(Span::styled(
            truncate(&label, width),
            if i == selected {
                Style::default()
                    .fg(Color::LightCyan)
                    .bg(Color::Rgb(22, 48, 65))
            } else {
                Style::default().fg(Color::Gray)
            },
        )));
    }
    if actions.is_empty() {
        lines.push(Line::from("No matching actions."));
    }
    let list_rect = Rect {
        height: rect.height.saturating_sub(detail_rows as u16 + 1),
        ..rect
    };
    frame.render_widget(Paragraph::new(lines), list_rect);
    if detail_rows > 0 {
        let a = actions.get(selected);
        let detail = a
            .map(|a| {
                format!(
                    "{} · {}\n{}\n{}",
                    a.spec().group,
                    a.spec().name,
                    help.context().words(*a).1,
                    if help.all_panes() && !help.context().lists(*a) {
                        "Available in another pane or context."
                    } else {
                        help.context().note()
                    }
                )
            })
            .unwrap_or_else(|| help.context().note().into());
        frame.render_widget(
            Paragraph::new(detail)
                .wrap(Wrap { trim: true })
                .style(Style::default().fg(Color::Rgb(167, 194, 212))),
            Rect {
                y: rect.y + rect.height - detail_rows as u16 - 1,
                height: detail_rows as u16,
                ..rect
            },
        );
    }
    frame.render_widget(
        Paragraph::new(truncate(
            &format!(
                "{} Select · {} Scope · {} Manual · {} Cheat sheet · {} Return",
                bindings.first_label(Action::HelpDown),
                bindings.first_label(Action::HelpScope),
                bindings.first_label(Action::HelpManual),
                bindings.first_label(Action::HelpCheatSheet),
                bindings.first_label(Action::HelpClose)
            ),
            width,
        ))
        .style(Style::default().fg(Color::DarkGray)),
        Rect {
            y: rect.y + rect.height - 1,
            height: 1,
            ..rect
        },
    );
}

pub fn manual_url(action: Action) -> &'static str {
    // The chat screens send a person to the setup page from this action, so Enter on it opens that page.
    if action == Action::ChatSetup {
        return "https://kalidke.github.io/ship-of-tools/dev/guide/chat-setup/";
    }
    match action.spec().group {
        "Image" | "Text" | "Pages" => "https://kalidke.github.io/ship-of-tools/dev/guide/previews/",
        "Julia" => "https://kalidke.github.io/ship-of-tools/dev/guide/repl/",
        "Navigation" | "Files" | "Sessions" | "Picker" | "Overview" | "Queue" => {
            "https://kalidke.github.io/ship-of-tools/dev/guide/modes/"
        }
        _ => "https://kalidke.github.io/ship-of-tools/dev/ref/keybindings/",
    }
}

/// Escape the five HTML-special characters. No new crate for five `match` arms.
fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// A standalone, printable page of every listed action and its loaded
/// shortcuts (user overrides included, via `bindings.labels`), one table
/// per Help group in table-definition order. No fs source for this page
/// -- it's synthesized fresh from `bindings` -- so the caller opens it
/// the same way the Quarto quick-render and sourceless-preview `o` do:
/// write it to a temp file and hand that to the OS browser, whose own
/// Print / Save-as-PDF is the export path (no PDF library here).
pub fn cheat_sheet_html(bindings: &KeyBindings) -> String {
    let mut groups: Vec<(&'static str, Vec<&'static ActionSpec>)> = Vec::new();
    for spec in ACTIONS.iter() {
        match groups.iter_mut().find(|(group, _)| *group == spec.group) {
            Some((_, specs)) => specs.push(spec),
            None => groups.push((spec.group, vec![spec])),
        }
    }

    let mut tables = String::new();
    for (group, specs) in &groups {
        tables.push_str(&format!("<h2>{}</h2>\n<table>\n", html_escape(group)));
        tables.push_str("<tr><th>Shortcut(s)</th><th>Action</th><th>What it does</th></tr>\n");
        for spec in specs {
            // `id` carries the dotted action name -- not shown, but a
            // find-in-page/deep-link hook, and how the test below tells
            // one row from another without depending on label wording.
            tables.push_str(&format!(
                "<tr id=\"{}\"><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                spec.name,
                html_escape(&bindings.labels(spec.action)),
                html_escape(spec.label),
                html_escape(spec.detail),
            ));
        }
        tables.push_str("</table>\n");
    }

    format!(
        "<!doctype html>\n\
         <html><head><meta charset=\"utf-8\">\n\
         <title>Ship of Tools keybindings</title>\n\
         <style>\n\
         body {{ font-family: system-ui, sans-serif; font-size: 13px; margin: 16px; columns: 2; column-gap: 24px; }}\n\
         h2 {{ column-span: none; font-size: 14px; margin: 14px 0 4px; }}\n\
         table {{ border-collapse: collapse; width: 100%; margin-bottom: 8px; }}\n\
         td, th {{ padding: 2px 6px; text-align: left; border-bottom: 1px solid #ccc; font-size: 12px; }}\n\
         @media print {{ @page {{ margin: 12mm }} h2 {{ page-break-after: avoid }} tr {{ page-break-inside: avoid }} }}\n\
         </style></head><body>\n\
         <p>Ship of Tools v{version} keybindings &mdash; {date}</p>\n\
         {tables}\
         </body></html>\n",
        version = env!("CARGO_PKG_VERSION"),
        date = chrono::Local::now().format("%Y-%m-%d"),
        tables = tables,
    )
}

#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;
