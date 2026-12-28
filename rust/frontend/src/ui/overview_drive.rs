//! The overview's glue to the window: the ask for its page at the hub's hello and the reply, the decider, the frame's placing of the three views, the fragment given at a cursor's
//! settle, the keys. The owner is `overview.rs`; the view is `PaneView`, the one the preview's page has.

use crate::net::transport::ProjectsPageReply;
use crate::ui::overview::{self, Effect, Page};
use crate::ui::preview::web_drive::{pane_page_bounds, pane_rect};
use crate::ui::*;

/// What keeps the overview, and the Queue with it, from showing.
enum Lack {
    /// The hub has not answered for its page, so whether there is one is not known: the overview says nothing of it.
    Unanswered,
    /// There is none, and why, in plain words.
    None(String),
    /// The view ended, in the engine's words.
    Ended(String),
}

impl State {
    /// The hub's hello: ask it for its release's own Projects page, where a view can be made at all, whatever the settings name. No
    /// other computer is asked. The hello is the one moment to ask: a window's grant ends when its daemon ends or forgets the
    /// window, and either is followed by a hello.
    pub(in crate::ui) fn ask_overview_page(&mut self, hello_host: &HostKey) {
        if !self.overview_page.available() || self.hub_host().as_ref() != Ok(hello_host) {
            return;
        }
        self.overview.asked();
        if let Err(e) = self.send_to(hello_host, OutgoingReq::ProjectsPage) {
            tracing::warn!(error = %e, "failed to dispatch the overview's projects.page");
        }
    }

    /// The answer for the page, taken from the hub alone and reached as any page a daemon serves is.
    pub(in crate::ui) fn on_projects_page(&mut self, event_host: &HostKey, reply: ProjectsPageReply) {
        if self.hub_host().as_ref() != Ok(event_host) {
            return;
        }
        let page = match reply {
            ProjectsPageReply::Granted(url) => self
                .ensure_proxy_for_url(event_host, &url, crate::ui::page_proxy::PageSource::Served)
                .map_or_else(|| Page::Refused("the page proxy to the hub is not open".to_string()), Page::Granted),
            ProjectsPageReply::Unsupported => Page::Older,
            ProjectsPageReply::Refused(words) => Page::Refused(format!("the hub gave no overview page: {words}")),
        };
        if let Some(Effect::Navigate(url)) = self.overview.told(page) {
            self.overview_page.navigate(&url);
        }
        self.window.request_redraw();
    }

    /// Why no overview can show, or `None`: after the view's end, where no view can be made on this window at all, and where the
    /// hub's daemon is older than the page, gave none or cannot be reached for it. Until the hub answers it is not known.
    fn overview_lack(&self) -> Option<Lack> {
        let none = |why: &str| Some(Lack::None(why.to_string()));
        if let Some(why) = self.overview_page.unavailable() {
            return none(why);
        }
        match self.overview.page() {
            Page::Granted(_) => None,
            Page::Awaited => Some(Lack::Unanswered),
            Page::Older => none("the hub's daemon is older than this window and has no overview page"),
            Page::Refused(words) => none(words),
            Page::Ended(_, words) => Some(Lack::Ended(words.clone())),
        }
    }

    /// The decider: in Projects mode, with an overview that can show, the right side shows it on every row but the shown
    /// session's own (each of them, where its project is listed in two places) and those of a place opened in it, where it
    /// shows the panes; and it never comes up over a pane that has the keys (`Overview::is_up`). The Queue its key opened
    /// shows in every mode.
    pub(in crate::ui) fn overview_wanted(&self) -> bool {
        if self.overview.queue_open() {
            return self.overview_lack().is_none();
        }
        // A layout with no preview (the agent pane maximized) counts as covered, so its end shows the panes from its first frame.
        let (cells, covers_agent) = self.overview_cells();
        self.nav.mode() == Mode::Projects
            && self.overview.is_up(self.focus_prompts.focus(), covers_agent || cells.width == 0)
            && self.overview_lack().is_none()
            && !self.cursor_on_shown_session()
            && !self.cursor_in_shown_place()
    }

    /// The overview's view shows now.
    pub(in crate::ui) fn overview_shown(&self) -> bool {
        self.overview_page.shown()
    }

    /// The tree's cursor is on the row of the session the window shows.
    fn cursor_on_shown_session(&self) -> bool {
        self.nav.tree().rows().get(self.nav.tree().selected()).is_some_and(|row| self.is_shown_session(&row.node))
    }

    /// A session's row, and the session is the one the window shows: the window holds the shown session by its slug or by its
    /// listed identity, according to how it was reached (a switch from a row, a goto, the start-up restore), so either spelling
    /// of the row names it.
    pub(in crate::ui) fn is_shown_session(&self, node: &TreeNode) -> bool {
        let field = |key| node.payload.get(key).and_then(|v| v.as_str());
        node.kind == "session" && field("host").is_some_and(|host| self.shows_session(host, ["slug", "workspace_id"].map(field)))
    }

    /// The window shows the session of `host` that either of `names`, its slug and its listed identity, names.
    pub(in crate::ui) fn shows_session(&self, host: &str, names: [Option<&str>; 2]) -> bool {
        let shown = self.current_workspace_key();
        host == self.selected.host() && names.into_iter().flatten().any(|name| self.reply_ws_key(Some(name)) == shown)
    }

    /// The preview's and the agent pane's cells as the last frame laid them out, joined as the overview fills them, and whether
    /// the agent pane is one of the panes it covers. The open Queue's are its own.
    pub(in crate::ui) fn overview_cells(&self) -> (ratatui::layout::Rect, bool) {
        if self.overview.queue_open() { self.pane_rects.queue } else { overview::overview_rect(self.pane_rects.preview, self.pane_rects.llm) }
    }

    /// The overview has the keys while the focus is on the preview's place, which is the overview's while it is up.
    pub(in crate::ui) fn overview_has_keys(&self) -> bool {
        self.focus_prompts.focus() == PaneFocus::Preview && self.overview_wanted()
    }

    /// A left press inside the overview's cells, which the window gets only where the page is not in it yet or a box hides it: the
    /// focus goes to the overview, and nothing in the panes beneath it is pressed. False elsewhere.
    pub(in crate::ui) fn press_overview(&mut self) -> bool {
        let up = self.overview_wanted();
        let (cells, (x, y)) = (self.overview_cells().0, self.pointer.at_px());
        let (x, y) = ((x - self.canvas.origin_x()) / self.canvas.cell_w().max(1.0), (y - self.canvas.origin_y()) / self.canvas.cell_h().max(1.0));
        let inside = x >= 0.0 && y >= 0.0 && cells.contains(ratatui::layout::Position { x: x as u16, y: y as u16 });
        if !up || !inside {
            return false;
        }
        self.overview.looked(up);
        self.set_focus(PaneFocus::Preview);
        self.window.request_redraw();
        true
    }

    /// For the chrome: `None` where the panes are drawn, else the overview is, as one pane, and the flag says whether it has the
    /// keys.
    pub(in crate::ui) fn overview_frame(&self) -> Option<bool> {
        self.overview_wanted().then(|| self.overview_has_keys())
    }

    /// The spatial columns as the focus moves over them: the panes the overview covers are one column, where the first of them
    /// stands, so the focus is on the preview's slot there. What is up as the focus moves is what a move to the preview finds.
    pub(in crate::ui) fn overview_columns(&mut self, mut columns: Vec<crate::ui::persist::settings::Slot>) -> Vec<crate::ui::persist::settings::Slot> {
        use crate::ui::persist::settings::Slot;
        let up = self.overview_wanted();
        self.overview.looked(up);
        if !up || !self.overview_cells().1 || !columns.contains(&Slot::Preview) {
            return columns;
        }
        let first = columns.iter().position(|s| matches!(s, Slot::Preview | Slot::Llm)).unwrap_or(0);
        columns.retain(|s| !matches!(s, Slot::Preview | Slot::Llm));
        columns.insert(first, Slot::Preview);
        columns
    }

    /// The fragment the open Queue or the cursor's row asks for, `keys` the keys' place.
    fn overview_fragment(&self, keys: bool) -> String {
        self.overview.queue_fragment(keys).unwrap_or_else(|| {
            let (rows, at) = (self.nav.tree().rows(), self.nav.tree().selected());
            overview::fragment(project_row(rows, at).or_else(|| rows.get(at)), keys)
        })
    }

    /// The Queue's key (`queue.toggle`), from any pane and in any mode: the shown session's questions, then every session's, then
    /// closed. Each press gives the page the keys. Where the page cannot show, the next frame closes the Queue before it draws and
    /// the status line says why (`sync_overview`).
    pub(in crate::ui) fn queue_key(&mut self) {
        let opens = !self.overview.queue_open();
        if opens {
            // as at an entry to the mode, a view that ended is made again
            self.overview.entered();
        }
        // One the page does not know is not asked for: the Queue opens on every session's questions.
        let (elsewhere, session) = (self.hub_host().as_ref() != Ok(self.selected.host()), self.shown_session_for_page());
        if opens && elsewhere && session.is_none() {
            self.status.set("queue \u{b7} this session runs on another computer, so every session's questions are shown");
        }
        if self.overview.queue_step(session, self.focus_prompts.focus()) {
            self.overview_page.keys_again();
            self.set_focus(PaneFocus::Preview);
        } else {
            self.close_queue();
        }
        self.window.request_redraw();
    }

    /// The shown session as a page of the hub's knows it: one of the hub by its workspace id, and another computer's by its handle
    /// alone, `None` where it has none.
    pub(in crate::ui) fn shown_session_for_page(&self) -> Option<String> {
        let host = self.selected.host();
        let id = self.row_directory.resolve(host, self.selected.workspace_id().as_deref().unwrap_or("")).ok().map(|row| row.identity().workspace_id.clone());
        if self.hub_host().as_ref() == Ok(host) {
            return id;
        }
        let row = self.row_directory.rows(host).and_then(|rows| rows.iter().find(|row| Some(&row.workspace_id) == id.as_ref()));
        row.map(|row| row.agent_handle.clone()).filter(|handle| !handle.is_empty())
    }

    /// The Queue is closed, where it was open: the drawer is back as it was, and the keys where they were, in the tree where the
    /// layout has that pane no more.
    pub(in crate::ui) fn close_queue(&mut self) -> bool {
        let Some(pane) = self.overview.queue_close() else { return false };
        self.set_focus(if self.pane_laid_out(pane) { pane } else { PaneFocus::NavTree });
        self.window.request_redraw();
        true
    }

    /// Why the Queue cannot show, in the overview's words, or `None`.
    fn queue_lack(&self) -> Option<String> {
        let why = match self.overview_lack() {
            None if self.preview_possible() => return None,
            None => "this layout has no preview pane".to_string(),
            Some(Lack::None(why)) => why,
            Some(Lack::Ended(words)) => format!("its view ended: {words}"),
            Some(Lack::Unanswered) => match self.hub_host() {
                Err(words) => words,
                Ok(hub) if self.hosts.host_connected.get(&hub) != Some(&true) => format!("{} is not connected", host_label(&self.hosts.declared_host, &hub)),
                Ok(_) => "the hub has not answered for its page yet".to_string(),
            },
        };
        Some(format!("queue \u{b7} it cannot show: {why}"))
    }

    /// Run in the frame's upkeep, in the mode or with the Queue open: where the page is wanted its view is made at the first need,
    /// and a cause that keeps it from showing is said, once at each entry to the mode, and by the Queue as it closes for it.
    /// Leaving the mode hides the view (`place_views`) and leaves its page as it is, with what the person has typed into it.
    pub(in crate::ui) fn sync_overview(&mut self) {
        let up = self.overview_wanted();
        self.overview.looked(up);
        if self.nav.mode() == Mode::Projects {
            self.projects_waiting();
        } else if !self.overview.queue_open() {
            return;
        }
        if self.overview_wanted() {
            // The frame that shows the page gives it the keys where they are the overview's, so its address says so from the build on and
            // the page loads once; where something keeps it hidden, that frame says them away (`tell_overview`).
            let (fragment, bindings) = (self.overview_fragment(self.overview_has_keys()), &self.bindings);
            if let Some(Effect::Build(url)) = self.overview.wanted(&fragment, || bindings.page_bindings()) {
                let context = crate::ui::input::help::Context::overview_chords();
                let chords = self.bindings.view_chords_where(|a| context.allows(a));
                self.overview_page.set_chords(chords, self.bindings.page_by_title());
                if let Err(words) = self.overview_page.build(url) {
                    self.overview_gone(words);
                }
            }
        }
        if self.overview.queue_open() {
            if let Some(why) = self.queue_lack() {
                self.close_queue();
                self.status.set(why);
            }
            return;
        }
        let cause = match self.overview_lack() {
            Some(Lack::None(why)) => format!("overview \u{b7} none, the panes show on every row: {why}"),
            Some(Lack::Ended(words)) => format!("overview \u{b7} its view ended: {words}"),
            Some(Lack::Unanswered) => return,
            // an overview can show: the words that said why not are no longer true, so they leave the line
            None => {
                if let Some(words) = self.overview.unsaid() {
                    self.unsay(&words);
                }
                return;
            }
        };
        if let Some(words) = self.overview.say_once(cause) {
            self.status.set(words);
        }
    }

    /// The view could not be made or ended: the panes show on every row until the mode is entered or the hub answers again, and
    /// the frame says why where the mode shows.
    fn overview_gone(&mut self, words: String) {
        self.overview_page.ended();
        self.overview.gone(words);
    }

    /// Run once the frame's views are placed, and where the keys are taken outside a frame (a press on the window, the home key), so
    /// the page is told as the keys move: the hub is read where the keys left the overview, and the overview is given, once, the
    /// fragment of the row the cursor is on while it shows and the cursor has settled, else the row it holds with the keys' place.
    /// The Queue's fragment, and the row's after it, wait for no cursor.
    pub(in crate::ui) fn tell_overview(&mut self) {
        if self.overview.keys_left(self.overview_page.keys()) {
            self.read_projects();
        }
        let told = if self.overview_shown() && (!self.nav_cursor.is_settling() || self.overview.queue_told()) {
            self.overview.settled(&self.overview_fragment(self.overview_page.keys()))
        } else {
            self.overview.keys_are(self.overview_page.keys())
        };
        if let Some(Effect::Navigate(url)) = told {
            self.overview_page.navigate(&url);
        }
    }

    /// The frame's drain of what the overview's view said: a chord is one of the window's own keys pressed inside the page,
    /// which `run_page_chords` runs once the frame is done, its end is the cause of the panes showing again, and a person's
    /// click into the page gave it the keys: the focus goes to the preview's place, where the overview is up, and the page is told
    /// at once; it is not given the keys again. The addresses the page asked to leave for come back for the caller to open
    /// (`open_outside`), none from an overview that does not show.
    #[must_use]
    pub(in crate::ui) fn drain_overview_view(&mut self) -> Vec<String> {
        let said = self.overview_page.drain(true);
        for words in said.ended {
            self.overview_gone(words);
        }
        if said.took_keys && self.overview_page.clicked(self.focus_prompts.focus()) {
            // the click was in the shown overview, so it is the overview the focus finds in the preview's place (`Overview::is_up`)
            self.overview.looked(true);
            self.person_acted();
            self.set_focus(PaneFocus::Preview);
            self.tell_overview();
            self.window.request_redraw();
        }
        said.outside
    }

    /// Run in the frame after the overlays are prepared: the one place any view is placed. The overview fills the rectangle
    /// the preview and the agent pane share, or is hidden where the preview's page would be; a view that shows hides the
    /// others first, and the preview's page is placed nowhere, and kept, while the overview is wanted (the frame then shows
    /// nothing of the preview, its page included).
    pub(in crate::ui) fn place_views(&mut self, show_web: bool, preview: ScreenRect, overview: ScreenRect, dialog: bool, help: Option<ScreenRect>) {
        let wanted = self.overview_wanted();
        let at = pane_page_bounds(wanted, overview, dialog, help);
        if at.is_some() {
            self.pane_page.place(None);
        }
        self.overview_page.settle(pane_rect(overview), at, self.overview_has_keys());
        self.place_pane_page(show_web, preview, dialog, help);
        self.tell_overview();
    }
}
