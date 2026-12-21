//! The overview's glue to the window: the decider, the frame's placing of the three views, the fragment given at a cursor's
//! settle, the keys. The owner is `overview.rs`; the view is `PaneView`, the one the preview's page has.

use crate::ui::overview::{self, Effect};
use crate::ui::preview::web_drive::{pane_page_bounds, pane_rect};
use crate::ui::*;

/// What keeps the overview from showing.
enum Lack {
    /// The hub has not answered the window's hello, so whether it can show one is not known: nothing is said of it.
    Unanswered,
    /// A cause, in plain words.
    Says(String),
}

impl State {
    /// The home base's address without a fragment, which the overview loads.
    fn overview_base(&self) -> Option<String> {
        self.home.address().map(|url| url.split('#').next().unwrap_or(url).to_string())
    }

    /// Why no overview can show, or `None`: where no view can be made at all, where the hub's daemon keeps no place for a page,
    /// where no `[home] page` is set or its grant is refused or not given, and after the view's end.
    fn overview_lack(&self) -> Option<Lack> {
        if let Some(words) = self.overview.ended() {
            return Some(Lack::Says(format!("overview \u{b7} its view ended: {words}")));
        }
        if self.settings.home_page.is_none() {
            return Some(Lack::Says("overview \u{b7} none: set [home] page in settings.toml, and the panes show on every row".to_string()));
        }
        if let Some(why) = self.home_view_unavailable() {
            // what the hub's daemon keeps is known from its hello alone
            let connected = |hub: HostKey| self.hosts.host_connected.get(&hub) == Some(&true);
            if self.home_view.unavailable().is_none() && !self.hub_host().is_ok_and(connected) {
                return Some(Lack::Unanswered);
            }
            return Some(Lack::Says(format!("overview \u{b7} none, the panes show on every row: {why}")));
        }
        self.overview_base().is_none().then(|| {
            Lack::Says(match self.home.refusal() {
                Some(words) => format!("overview \u{b7} none, the panes show on every row: {words}"),
                None => "overview \u{b7} none yet: the hub has not granted the home page".to_string(),
            })
        })
    }

    /// The decider: in Projects mode, with an overview that can show, the right side shows it on every row but the shown
    /// session's own (each of them, where its project is listed in two places) and those of a place opened in it, where it
    /// shows the panes; and it never comes up over a pane that has the keys (`Overview::is_up`).
    pub(in crate::ui) fn overview_wanted(&self) -> bool {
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
    /// the agent pane is one of the panes it covers.
    pub(in crate::ui) fn overview_cells(&self) -> (ratatui::layout::Rect, bool) {
        overview::overview_rect(self.pane_rects.preview, self.pane_rects.llm)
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

    /// The fragment the cursor's row asks for, with the keys' place.
    fn overview_fragment(&self) -> String {
        let (rows, at) = (self.nav.tree().rows(), self.nav.tree().selected());
        overview::fragment(project_row(rows, at).or_else(|| rows.get(at)), self.overview_page.keys())
    }

    /// Run in the frame's upkeep: the overview's view follows the mode. Leaving the mode hides and empties it; in the mode
    /// a cause that keeps it from showing is said once at each entry; where it is wanted its view is made at the first
    /// need, or sent to the home base's address when that is another than the one it holds.
    pub(in crate::ui) fn sync_overview(&mut self) {
        let up = self.overview_wanted();
        self.overview.looked(up);
        if self.nav.mode() != Mode::Projects {
            if self.overview.left() {
                self.overview_page.blank();
            }
            return;
        }
        self.projects_waiting();
        match self.overview_lack() {
            Some(Lack::Says(cause)) => {
                if let Some(words) = self.overview.say_once(cause) {
                    self.status.set(words);
                }
            }
            Some(Lack::Unanswered) => {}
            // an overview can show: the words that said why not are no longer true, so they leave the line
            None if self.overview.said() == Some(self.status.text()) => {
                self.status.clear();
                self.rebuild_connection_status();
            }
            None => {}
        }
        let (Some(base), true) = (self.overview_base(), self.overview_wanted()) else { return };
        match self.overview.wanted(&base, &self.overview_fragment()) {
            Some(Effect::Build(url)) => {
                let context = crate::ui::input::help::Context::web_chords();
                let chords = self.bindings.view_chords_where(|a| context.allows(a));
                self.overview_page.set_chords(chords);
                if let Err(words) = self.overview_page.build(url) {
                    self.overview_gone(words);
                }
            }
            Some(Effect::Navigate(url)) => self.overview_page.navigate(&url),
            None => {}
        }
    }

    /// The view could not be made or ended: the panes show on every row until the mode is entered again.
    fn overview_gone(&mut self, words: String) {
        self.overview_page.ended();
        self.status.set(format!("overview \u{b7} its view ended: {words}"));
        self.overview.gone(words);
    }

    /// Run once the frame's views are placed, and where the keys are taken outside a frame (a press on the window, the home key), so
    /// the page is told as the keys move: the hub is read where the keys left the overview, and the overview is given, once, the
    /// fragment of the row the cursor is on while it shows and the cursor has settled, else the row it holds with the keys' place.
    pub(in crate::ui) fn tell_overview(&mut self) {
        if self.overview.keys_left(self.overview_page.keys()) {
            self.read_projects();
        }
        let told = if self.overview_shown() && !self.nav_cursor.is_settling() {
            self.overview.settled(&self.overview_fragment())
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
    /// at once; it is not given the keys again.
    pub(in crate::ui) fn drain_overview_view(&mut self) {
        let (ended, took_keys) = self.overview_page.drain();
        for words in ended {
            self.overview_gone(words);
        }
        if took_keys && self.overview_page.clicked(self.focus_prompts.focus()) {
            // the click was in the shown overview, so it is the overview the focus finds in the preview's place (`Overview::is_up`)
            self.overview.looked(true);
            self.set_focus(PaneFocus::Preview);
            self.tell_overview();
            self.window.request_redraw();
        }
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
