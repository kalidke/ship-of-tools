//! Window-wide focus, prompts and close notices. No operation borrows State.

use super::*;

/// Immutable prompt observation; storage and editing belong to FocusPrompts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) enum NavPrompt {
    CreateFile { dir_node_id: String, input: String },
    ConfirmDelete { node_id: String, label: String },
    ConfirmQuit { keep: bool },
    /// Delete an ended chat of a computer, by its name: `line` is the question.
    DeleteChat { host: HostKey, chat: String, line: String },
    /// Start a project's chat: its answers are Claude and Codex, and `line` is the question with their keys.
    StartChat { start: ChatStart, line: String },
    /// Open a place whose row does not show its whole address: `line` is the question, which does.
    OpenPlace { open: PlaceOpen, line: String },
    /// The raw/original pixel size in nanometers, sent without conversion.
    ScaleEntry { node_id: String, input: String },
}

/// The chat a question asks to start: the hub, the project as it is told, its name (empty when it has none) and whether it is one
/// more chat, whatever runs already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ChatStart {
    pub(in crate::ui) hub: HostKey,
    pub(in crate::ui) project: sot_protocol::ProjectRef,
    pub(in crate::ui) name: String,
    pub(in crate::ui) another: bool,
}

/// The place a question asks to open: its project's node, its pointer, the address and path the question shows, and its row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct PlaceOpen {
    pub(in crate::ui) node: String,
    pub(in crate::ui) pointer: String,
    pub(in crate::ui) address: String,
    pub(in crate::ui) path: Option<String>,
    pub(in crate::ui) row: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct PromptEffect {
    pub(in crate::ui) status: Option<String>,
    pub(in crate::ui) redraw: bool,
}
impl PromptEffect {
    pub(in crate::ui) fn message(status: impl Into<String>) -> Self {
        Self { status: Some(status.into()), redraw: true }
    }
}

pub(in crate::ui) struct FocusPrompts {
    focus: PaneFocus,
    nav_prompt: Option<NavPrompt>,
    // Leave retains this even after removing the scale prompt.
    scale_entry_prior_focus: Option<PaneFocus>,
    /// What an answer or an event would have done with the keys while a question had them (`wait_for_the_question`).
    waiting: Option<BehindQuestion>,
    relaunch_stayed: bool,
}

/// A session's pane, or the Projects tree's cursor on its way to that session, waits for a question's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct BehindQuestion {
    /// The pane that had the keys: a person who has moved them meanwhile keeps them where they are.
    pub(in crate::ui) focus: PaneFocus,
    /// The session's pane was to take the keys by itself; without it only the tree's cursor waits.
    pub(in crate::ui) keys: bool,
}

impl FocusPrompts {
    pub(in crate::ui) fn new(focus: PaneFocus) -> Self {
        Self { focus, nav_prompt: None, scale_entry_prior_focus: None, waiting: None,
            relaunch_stayed: false }
    }
    pub(in crate::ui) fn focus(&self) -> PaneFocus { self.focus }
    pub(in crate::ui) fn prompt(&self) -> Option<&NavPrompt> { self.nav_prompt.as_ref() }
    pub(in crate::ui) fn quit_choice(&self) -> Option<bool> {
        match self.prompt() { Some(NavPrompt::ConfirmQuit { keep }) => Some(*keep), _ => None }
    }
    pub(in crate::ui) fn stayed(&self) -> bool { self.relaunch_stayed }
    /// A question has the keys, and what was about to move the cursor, or with `keys` the keys, waits until it has gone.
    pub(in crate::ui) fn wait_for_the_question(&mut self, keys: bool) {
        let keys = keys || self.waiting.is_some_and(|waiting| waiting.keys);
        self.waiting = Some(BehindQuestion { focus: self.focus, keys });
    }
    /// The question has gone: what waited for that, once.
    pub(in crate::ui) fn take_waiting(&mut self) -> Option<BehindQuestion> { self.waiting.take() }

    pub(in crate::ui) fn set_focus(&mut self, to: PaneFocus) {
        self.focus = to;
    }
    pub(in crate::ui) fn move_focus(&mut self, dir: SpatialDir,
        columns: &[crate::ui::persist::settings::Slot], drawer: Option<crate::ui::persist::settings::Slot>) {
        self.set_focus(self.focus.move_in(dir, columns, drawer));
    }
    pub(in crate::ui) fn open_create(&mut self, dir_node_id: String) -> PromptEffect {
        self.nav_prompt = Some(NavPrompt::CreateFile { dir_node_id, input: String::new() });
        PromptEffect::message("new file or dir/: ")
    }
    pub(in crate::ui) fn open_delete(&mut self, node_id: String, label: String) -> PromptEffect {
        let effect = PromptEffect::message(format!("delete {label}? [y/N]"));
        self.nav_prompt = Some(NavPrompt::ConfirmDelete { node_id, label });
        effect
    }
    pub(in crate::ui) fn open_chat_delete(&mut self, host: HostKey, chat: String, line: String) -> PromptEffect {
        let effect = PromptEffect::message(line.clone());
        self.nav_prompt = Some(NavPrompt::DeleteChat { host, chat, line });
        effect
    }
    /// The computer and the name of the chat the standing question asks to delete, the question closed.
    pub(in crate::ui) fn take_chat_delete(&mut self) -> Option<(HostKey, String)> {
        match self.nav_prompt.take_if(|p| matches!(p, NavPrompt::DeleteChat { .. })) {
            Some(NavPrompt::DeleteChat { host, chat, .. }) => Some((host, chat)),
            _ => None,
        }
    }
    pub(in crate::ui) fn open_chat_start(&mut self, start: ChatStart, line: String) -> PromptEffect {
        let effect = PromptEffect::message(line.clone());
        self.nav_prompt = Some(NavPrompt::StartChat { start, line });
        effect
    }
    /// The chat the standing question asks to start, the question closed.
    pub(in crate::ui) fn take_chat_start(&mut self) -> Option<ChatStart> {
        match self.nav_prompt.take_if(|p| matches!(p, NavPrompt::StartChat { .. })) {
            Some(NavPrompt::StartChat { start, .. }) => Some(start),
            _ => None,
        }
    }
    pub(in crate::ui) fn open_place(&mut self, open: PlaceOpen, line: String) {
        self.nav_prompt = Some(NavPrompt::OpenPlace { open, line });
    }
    /// The place the standing question asks to open, the question closed.
    pub(in crate::ui) fn take_place_open(&mut self) -> Option<PlaceOpen> {
        match self.nav_prompt.take_if(|p| matches!(p, NavPrompt::OpenPlace { .. })) {
            Some(NavPrompt::OpenPlace { open, .. }) => Some(open),
            _ => None,
        }
    }
    pub(in crate::ui) fn push_char(&mut self, c: char) -> bool {
        match self.nav_prompt.as_mut() {
            Some(NavPrompt::CreateFile { input, .. }) => {
                if !name_char_allowed(input, c) { return false; }
                input.push(c);
                true
            }
            Some(NavPrompt::ScaleEntry { input, .. }) => {
                if c.is_ascii_digit() || (c == '.' && !input.contains('.')) {
                    input.push(c);
                    true
                } else { false }
            }
            _ => false,
        }
    }
    pub(in crate::ui) fn backspace(&mut self) -> bool {
        match self.nav_prompt.as_mut() {
            Some(NavPrompt::CreateFile { input, .. }) | Some(NavPrompt::ScaleEntry { input, .. }) => {
                input.pop();
                true
            }
            _ => false,
        }
    }
    pub(in crate::ui) fn create_draft(&self) -> Option<(String, String)> {
        match self.prompt() {
            Some(NavPrompt::CreateFile { dir_node_id, input }) => Some((dir_node_id.clone(), input.trim().to_string())),
            _ => None,
        }
    }
    pub(in crate::ui) fn delete_target(&self) -> Option<(String, String)> {
        match self.prompt() {
            Some(NavPrompt::ConfirmDelete { node_id, label }) => Some((node_id.clone(), label.clone())),
            _ => None,
        }
    }
    pub(in crate::ui) fn scale_draft(&self) -> Option<(String, String)> {
        match self.prompt() {
            Some(NavPrompt::ScaleEntry { node_id, input }) => Some((node_id.clone(), input.trim().to_string())),
            _ => None,
        }
    }
    pub(in crate::ui) fn complete_create(&mut self, sent: bool) {
        if sent { self.nav_prompt = None; }
    }
    pub(in crate::ui) fn complete_delete(&mut self) {
        self.nav_prompt = None;
    }
    pub(in crate::ui) fn begin_scale(&mut self, node_id: String) -> PromptEffect {
        self.nav_prompt = Some(NavPrompt::ScaleEntry { node_id, input: String::new() });
        self.scale_entry_prior_focus = Some(self.focus);
        self.set_focus(PaneFocus::NavTree);
        PromptEffect::message("pixel size (nm): ")
    }
    /// Success closes before the save marker; restoration follows it.
    pub(in crate::ui) fn complete_scale(&mut self) {
        self.nav_prompt = None;
    }
    pub(in crate::ui) fn restore_scale_focus(&mut self) {
        if let Some(prior) = self.scale_entry_prior_focus.take() { self.set_focus(prior); }
    }
    /// The session the window showed is gone: a question about a file of its tree goes with it, since its answer would be sent for
    /// the session shown next. One about a project, a chat or the window stands.
    pub(in crate::ui) fn session_gone(&mut self) {
        if matches!(self.prompt(), Some(NavPrompt::CreateFile { .. } | NavPrompt::ConfirmDelete { .. } | NavPrompt::ScaleEntry { .. })) {
            let _ = self.cancel();
        }
    }
    pub(in crate::ui) fn cancel(&mut self) -> PromptEffect {
        let status = match self.prompt() {
            Some(NavPrompt::ConfirmDelete { .. } | NavPrompt::DeleteChat { .. }) => "delete · cancelled",
            Some(NavPrompt::ConfirmQuit { .. }) => "quit · cancelled",
            Some(NavPrompt::ScaleEntry { .. }) => "pixel size · cancelled",
            Some(NavPrompt::StartChat { .. }) => "project's chat · cancelled",
            Some(NavPrompt::OpenPlace { .. }) => "the place was not opened",
            _ => "new file · cancelled",
        };
        self.nav_prompt = None;
        self.restore_scale_focus();
        PromptEffect::message(status)
    }
    pub(in crate::ui) fn ask_quit(&mut self, keep: bool) -> bool {
        if matches!(self.prompt(), Some(p) if !matches!(p, NavPrompt::ConfirmQuit { .. })) {
            tracing::info!(target: "sot::ui::app::exit", "quit prompt: refused, another prompt is open");
            return false;
        }
        self.nav_prompt = Some(NavPrompt::ConfirmQuit { keep });
        tracing::info!(target: "sot::ui::app::exit", keep, "quit prompt: open");
        true
    }
    pub(in crate::ui) fn answer_quit(&mut self, step: QuitPromptStep) -> (PromptEffect, Option<LeaveIntent>) {
        match step {
            QuitPromptStep::Stay { keep } => {
                self.nav_prompt = Some(NavPrompt::ConfirmQuit { keep });
                (PromptEffect { redraw: true, ..Default::default() }, None)
            }
            QuitPromptStep::Cancel => (self.cancel(), None),
            QuitPromptStep::Leave(intent) => (PromptEffect::default(), Some(intent)),
            QuitPromptStep::Ignore => (PromptEffect::default(), None),
        }
    }
    pub(in crate::ui) fn begin_leave(&mut self) {
        self.nav_prompt = None;
        self.relaunch_stayed = false;
    }
    /// After lease stay succeeds.
    pub(in crate::ui) fn record_stay(&mut self, intent: LeaveIntent) {
        if intent == LeaveIntent::Keep { let _ = self.ask_quit(true); }
        self.relaunch_stayed = intent == LeaveIntent::Handover;
    }
    pub(in crate::ui) fn dismiss_stay_key(&mut self, consumes_text: bool) -> Option<bool> {
        std::mem::take(&mut self.relaunch_stayed).then_some(!consumes_text)
    }
    pub(in crate::ui) fn dismiss_stay_press(&mut self) -> bool {
        std::mem::take(&mut self.relaunch_stayed)
    }
}

fn name_char_allowed(buf: &str, c: char) -> bool {
    if c == '\\' { return false; }
    if c == '/' { return !buf.is_empty() && !buf.ends_with('/'); }
    !buf.ends_with('/')
}
