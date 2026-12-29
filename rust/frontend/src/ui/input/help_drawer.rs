//! The help drawer's state: the context it opens for, and opening and closing it.

use super::*;

impl State {
    pub(in crate::ui) fn help_context(&self) -> help::Context {
        #[cfg(test)]
        if let Some(scope) = &self.held_press.scope { return scope.clone(); }
        // The overview's keys are a page's: the focus on a pane it covers is the preview pane with a page in it.
        let overview = self.overview_has_keys();
        let pane = match self.focus_prompts.focus() {
            _ if overview => help::Pane::Preview,
            PaneFocus::NavTree => help::Pane::Nav,
            PaneFocus::Preview => help::Pane::Preview,
            PaneFocus::Llm => help::Pane::Agent,
            PaneFocus::Repl => help::Pane::of_drawer(self.layout_help.drawer()),
        };
        let editing = pane == help::Pane::Preview && self.editing_shown();
        let prompt = self.focus_prompts.focus() == PaneFocus::NavTree && self.focus_prompts.prompt().is_some();
        let picker = self.focus_prompts.focus() == PaneFocus::NavTree && self.workspace_picker.is_some();
        let file = if overview { None } else if pane == help::Pane::Preview { self.previewed_files_path() }
            else if pane == help::Pane::Nav { self.cursored_files_path() } else { None };
        let shown = self.shown_ink_base();
        let canvas = shown == Some(sot_protocol::ops::InkBase::Canvas);
        help::Context {
            pane, mode: self.nav.mode(),
            file, image: self.raster.is_shown(), canvas, pdf_text: self.pdf_select.selected(),
            drawing: shown.is_some() && (self.ink.is_on() || canvas),
            pages: self.pages.page().is_some_and(|(_, count)| count > 1),
            editable: !self.raster.is_shown() && self.previewed_files_path().is_some()
                || self.concept.info().is_some_and(|c| c.exists() && self.preview_requests.concept_target() == Some(c.target())),
            confirmation: if matches!(self.focus_prompts.prompt(), Some(NavPrompt::ConfirmDelete { .. } | NavPrompt::DeleteChat { .. })) && prompt {
                help::Confirmation::Delete
            } else if matches!(self.focus_prompts.prompt(), Some(NavPrompt::StartChat { .. })) && prompt {
                help::Confirmation::ChatStart
            } else if matches!(self.focus_prompts.prompt(), Some(NavPrompt::OpenPlace { .. })) && prompt {
                help::Confirmation::PlaceOpen
            } else if editing && self.editor.confirming_discard() {
                help::Confirmation::Discard
            } else if editing && self.editor.stale() {
                help::Confirmation::Stale
            } else { help::Confirmation::None },
            placing: self.projects.held().is_some(),
            wall: self.layout_help.every_session() && !self.overview.queue_open(),
            card: self.widgets_card_open() && !self.overview.queue_open(),
            no_cards: !self.widgets_have_cards(),
            picker, prompt, editing, modal: editing || prompt || picker, web_page: self.preview_shows().web || overview, overview, queue: overview && self.overview.queue_open(), chat_picking: pane == help::Pane::Chat && (self.chat.picking() || self.chat.in_setup()),
            // Over the Queue no layer beneath is undone: Escape closes it first (`route_key_layers`).
            restore: !(overview && self.overview.queue_open()) && self.layout_help.restore_available(self.focus_prompts.focus(), self.layout_gates()),
            session: self.nav.tree().rows().get(self.nav.tree().selected()).is_some_and(|r| matches!(r.node.kind.as_str(), "session" | "chat_ended")),
            alternate_screen: match pane {
                help::Pane::Terminal => {
                    let screen = self.term_drawer.screen();
                    screen.is_some_and(|s| s.alternate_screen())
                }
                help::Pane::Agent => {
                    // A capsule row in alternate-screen mode receives the
                    // original key instead of having it consumed as a
                    // local-ring scrollback page.
                    self.agent_pane.alternate_screen()
                },
                _ => false,
            },
        }
    }

    /// An edit is open and the preview's place is not the overview's: under the overview the edit takes no key.
    fn editing_shown(&self) -> bool {
        self.editor.is_editing() && !self.overview_has_keys()
    }

    pub(in crate::ui) fn layout_gates(&self) -> layout_help::LayoutGates {
        layout_help::LayoutGates { editing: self.editing_shown(),
            prompt: self.focus_prompts.prompt().is_some(), picker: self.workspace_picker.is_some() }
    }

    pub(in crate::ui) fn open_help_drawer(&mut self, context: help::Context) {
        let effect = self.layout_help.open_help(context, self.focus_beneath());
        effect.apply(self, None);
    }

    /// The pane that has the keys, and under the open Queue the one it gives them back to: what is beneath the Queue is laid out
    /// and parked as if that pane had them, and a Help opened over it, which ends it, gives them back there.
    pub(in crate::ui) fn focus_beneath(&self) -> PaneFocus {
        self.overview.queue_pane().unwrap_or(self.focus_prompts.focus())
    }

    /// The drawer the frame draws: none under the open Queue, which covers the window. The drawer itself stays
    /// open (`LayoutHelp::drawer`), its tenant and its height as they were.
    pub(in crate::ui) fn drawer_drawn(&self) -> DrawerContent {
        if self.overview.queue_open() { DrawerContent::Closed } else { self.layout_help.drawer() }
    }
}

impl layout_help::LayoutPort for State {
    fn layout_focus(&mut self, focus: PaneFocus) { self.set_focus(focus); }
    fn layout_monitor_sync(&mut self) { self.sync_monitor_subscription(); }
    fn layout_label(&mut self, label: KeyCell) { self.last_key = Some(label); }
    fn layout_redraw(&mut self) { self.window.request_redraw(); }
}
impl layout_help::HelpBrowserPort for State {
    fn help_manual(&mut self, url: &str) -> std::result::Result<(), String> {
        crate::browser_open::spawn_opener(url).map(|_| ()).map_err(|e| e.to_string())
    }
    fn help_html(&mut self, html: &[u8]) -> std::result::Result<(), String> {
        open_html_in_browser(html).map(|_| ()).map_err(|e| e.to_string())
    }
    fn help_status(&mut self, status: String) { self.status.set(status); }
}
impl layout_help::AgentRevealPort for State {
    fn layout_paste(&mut self, bytes: &[u8]) { self.send_pane_input(bytes); }
}
impl layout_help::StartupHelpPort for State {
    fn start_help_peek(&mut self) {
        let context = self.help_context();
        self.layout_help.start_peek(context, std::time::Instant::now());
    }
    fn start_help_drawer(&mut self) {
        let context = self.help_context();
        self.open_help_drawer(context);
    }
}
