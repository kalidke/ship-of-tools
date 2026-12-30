//! The Widgets drawer's page: the Widgets page of the hub's own release, in a view of its own that fills the drawer, or on the wall the
//! window. The page draws every widget and asks the hub for them itself; the window says which view and which session, in the address's
//! fragment, and keeps its own keys. Where no page can show, the drawer is drawn by the window (`mod.rs`). What the window knows of the
//! page is in `ReleasePage`, and the view is `PaneView`, as the overview's are.

use std::time::{Duration, Instant};

use crate::net::transport::ProjectsPageReply;
use crate::ui::overview::KEYS;
use crate::ui::preview::web_drive::{pane_page_bounds, pane_rect};
use crate::ui::release_page::{escape, Effect, Page};
use crate::ui::*;
use super::body::Group;

/// The fragments: every session's widgets, and none, the drawer closed, at which the page takes its frame away; and what the page is told beside one session's
/// while the window gives it its whole room for one full card.
const ALL: &str = "all";
const CLOSED: &str = "closed";
const CARD: &str = "&card";
/// How the page's title begins while a full card shows (`sayTitle` in `widgets.js`).
const CARD_TITLE: &str = "Widgets: one card";
/// The beginning of every title of a page that has full cards. An older hub's page has `Widgets` alone.
const CARDS_TITLE: &str = "Widgets: ";
/// How high one row of the page's cards is with the room around it, in pixels of the page (`.card` and `#field` in `widgets.css`).
const ONE_ROW: f32 = 238.0;
/// While the page shows it is asked every so often whether it answers.
const ASK: Duration = Duration::from_secs(2);
/// The first ask it has not answered is this old when the drawer says so.
const LATE: Duration = Duration::from_secs(5);
/// A page whose drawer was closed has this long to say that its frame is gone, and is asked this often.
const LEAVE: Duration = Duration::from_millis(1500);
const ASK_LEAVING: Duration = Duration::from_millis(100);

/// Whether the page answers. A widget's own page runs in one process with it, so one whose script does not end stops the cards, and would
/// go on behind a closed drawer.
#[derive(Default)]
pub(super) struct Answers {
    asked: Option<Instant>,
    /// The first ask since its last answer.
    since: Option<Instant>,
    /// When the drawer was closed, until the page has said that its frame is gone.
    leaving: Option<Instant>,
}

impl Answers {
    /// Whether it is to be asked now, the page shown or leaving.
    fn due(&mut self, now: Instant) -> bool {
        let every = if self.leaving.is_some() { ASK_LEAVING } else { ASK };
        if self.asked.is_some_and(|at| now.saturating_duration_since(at) < every) {
            return false;
        }
        self.asked = Some(now);
        self.since.get_or_insert(now);
        true
    }

    /// The page answered. Where the drawer has been opened again meanwhile, any answer will do.
    fn answered(&mut self, framed: bool, open: bool) {
        self.since = None;
        if !framed || open {
            self.leaving = None;
        }
    }

    /// The drawer was closed, and the page is told so.
    fn leave(&mut self, now: Instant) {
        *self = Self { leaving: Some(now), ..Self::default() };
    }

    /// It has not said in time that its frame is gone.
    fn stuck(&self, now: Instant) -> bool {
        self.leaving.is_some_and(|at| now.saturating_duration_since(at) >= LEAVE)
    }

    /// When a frame is owed to one that leaves: its next ask, or its end.
    fn next(&self) -> Option<Instant> {
        let end = self.leaving? + LEAVE;
        Some(self.asked.map_or(end, |at| (at + ASK_LEAVING).min(end)))
    }

    #[cfg(test)]
    pub(super) fn asked_ago(age: Duration) -> Self {
        let at = Instant::now().checked_sub(age);
        Self { asked: Some(Instant::now()), since: at, leaving: None }
    }

    #[cfg(test)]
    pub(super) fn left_ago(&mut self, age: Duration) {
        self.leaving = Instant::now().checked_sub(age);
    }

    pub(super) fn late(&self, now: Instant) -> bool {
        self.since.is_some_and(|at| now.saturating_duration_since(at) >= LATE)
    }
}

impl State {
    /// The hub's hello: ask it for its release's own Widgets page, where a view can be made at all.
    pub(in crate::ui) fn ask_widgets_page(&mut self, hello_host: &HostKey) {
        if !self.widgets_page.available() || self.hub_host().as_ref() != Ok(hello_host) {
            return;
        }
        self.widgets.told = None;
        self.widgets_web.asked();
        if let Err(e) = self.send_to(hello_host, OutgoingReq::WidgetsPage) {
            tracing::warn!(error = %e, "failed to dispatch the drawer's widgets.page");
        }
    }

    /// The answer for the page, taken from the hub alone and reached as any page a daemon serves is.
    pub(in crate::ui) fn on_widgets_page(&mut self, event_host: &HostKey, reply: ProjectsPageReply) {
        if self.hub_host().as_ref() != Ok(event_host) {
            return;
        }
        let page = match reply {
            ProjectsPageReply::Granted(url) => self
                .ensure_proxy_for_url(event_host, &url, crate::ui::page_proxy::PageSource::Served)
                .map_or_else(|| Page::Refused("the page proxy to the hub is not open".to_string()), Page::Granted),
            ProjectsPageReply::Unsupported => Page::Older,
            ProjectsPageReply::Refused(words) => Page::Refused(words),
        };
        if let Page::Refused(words) = &page {
            tracing::warn!(%words, "the hub gave no Widgets page; the window draws the widgets itself");
        }
        if let Some(Effect::Navigate(url)) = self.widgets_web.told(page) {
            self.widgets_page.navigate(&url);
        }
        self.window.request_redraw();
    }

    /// The page draws the drawer, whether or not its view shows at this moment: the drawer is drawn, and there is a page.
    pub(super) fn widgets_paged(&self) -> bool {
        self.drawer_drawn() == DrawerContent::Widgets && matches!(self.widgets_web.page(), Page::Granted(_))
    }

    /// The drawer is open, also while the Queue, Help or a dialog covers it.
    fn widgets_open(&self) -> bool {
        self.layout_help.row_drawer().content == DrawerContent::Widgets
    }

    /// Whether what draws the drawer opens a full card at Enter, or goes to the session.
    pub(in crate::ui) fn widgets_have_cards(&self) -> bool {
        self.widgets_paged() && self.widgets.cards
    }

    /// The page shows one widget in full, as its title last said.
    pub(in crate::ui) fn widgets_card_open(&self) -> bool {
        self.widgets_paged() && self.widgets.card
    }

    /// The session whose drawer the page is for: the shown one's, or, where that has none, that of the one it drew last while it is away
    /// with its drawer open.
    fn widgets_page_of(&self) -> Option<WsKey> {
        let shown = self.active_ws_key();
        if self.widgets_open() {
            return Some(shown);
        }
        let away = |of: &&WsKey| **of != shown && self.parked_views.view(of).is_some_and(|view| view.drawer().content == DrawerContent::Widgets);
        self.widgets.of.as_ref().filter(away).cloned()
    }

    /// What the page is told to show, every session's widgets with the shown one, one session's or nothing, and how often it was told to go
    /// one level out.
    fn widgets_fragment(&self, keys: bool) -> String {
        let Some(of) = self.widgets_page_of() else { return CLOSED.to_string() };
        let what = if self.layout_help.every_session() {
            format!("{ALL}&shown={}", self.page_id(&of).unwrap_or_default())
        } else {
            let card = if self.layout_help.card() { CARD } else { "" };
            format!("session={}{card}", self.page_id(&of).unwrap_or_default())
        };
        format!("{what}{}&back={}", if keys { KEYS } else { "" }, self.widgets.back)
    }

    /// A session as the page knows it, escaped: its computer's name and its row's id there, with a `/` between.
    fn page_id(&self, (host, slug): &WsKey) -> Option<String> {
        let row = self.row_directory.rows(host)?.iter().find(|row| row.slug == *slug)?;
        Some(escape(&format!("{}/{}", host_label(&self.hosts.declared_host, host), row.workspace_id)))
    }

    /// The part of the window's height that the drawer takes while the page draws it: its line and one row of cards, whatever the preset
    /// gives another tenant's.
    pub(in crate::ui) fn widgets_drawer_height(&self) -> Option<f32> {
        let rows = self.canvas.grid_size().ok()?.height as f32;
        let cards = (ONE_ROW * self.window.scale_factor() as f32 / self.canvas.cell_h()).ceil();
        self.widgets_paged().then(|| ((cards + 1.0) / rows).min(0.8))
    }

    /// The hub is told the widgets of the other computers' sessions, which it cannot read, once at each change while the page draws them.
    fn tell_other_computers_widgets(&mut self) {
        let Ok(hub) = self.hub_host() else { return };
        let of = |group: Group| {
            let (host, slug) = &group.key;
            let row = self.row_directory.rows(host)?.iter().find(|row| row.slug == *slug)?;
            Some(sot_protocol::SessionWidgets {
                host: host_label(&self.hosts.declared_host, host).to_string(), row: row.workspace_id.clone(), handle: row.agent_handle.clone(),
                name: group.name, state: group.state, widgets: group.widgets, project: row.project.clone(), group: None,
            })
        };
        let mut others: Vec<_> = self.widget_groups(true).into_iter().filter(|group| group.key.0 != hub).filter_map(of).collect();
        sot_protocol::fit_widgets(&mut others.iter_mut().map(|session| &mut session.widgets).collect::<Vec<_>>());
        if self.widgets.told.as_deref().unwrap_or_default() != others && self.send_to(&hub, OutgoingReq::FeWidgets(others.clone())).is_ok() {
            self.widgets.told = Some(others);
        }
    }

    /// Run in the frame's upkeep: the view is made at the drawer's first need of it, and the hub is told first what its page is to show.
    pub(in crate::ui) fn sync_widgets_page(&mut self) {
        if !self.widgets_paged() {
            return;
        }
        self.tell_other_computers_widgets();
        let (fragment, bindings) = (self.widgets_fragment(self.focus_prompts.focus() == PaneFocus::Repl), &self.bindings);
        let Some(Effect::Build(url)) = self.widgets_web.wanted(&fragment, || bindings.widget_bindings()) else { return };
        let context = crate::ui::input::help::Context::web_chords();
        self.widgets_page.set_chords(bindings.view_chords_where(|a| context.allows(a)), bindings.widgets_by_title(), true);
        if let Err(words) = self.widgets_page.build(url) {
            self.widgets_page.ended();
            self.widgets_web.gone(words);
        }
    }

    /// Run in the frame after the other views are placed: the page fills `drawer`, on the wall the whole window, or is hidden where a
    /// dialog or the help's box would be under it. It is told once what it shows and whether it has the keys, and asked whether it
    /// answers, while it shows: covered it is told nothing, so what a person typed in a widget's page is there after, and as another session is shown only
    /// that its card is closed. Its own drawer closed, it is told to take its frame away.
    pub(in crate::ui) fn place_widgets_page(&mut self, drawer: ScreenRect, dialog: bool, help: Option<ScreenRect>) {
        let paged = self.widgets_paged();
        let at = pane_page_bounds(paged, drawer, dialog, help);
        self.widgets_page.settle(if paged { pane_rect(drawer) } else { None }, at, self.focus_prompts.focus() == PaneFocus::Repl);
        self.tell_widgets_page();
        let now = Instant::now();
        if self.widgets.answers.stuck(now) {
            self.end_unanswered_widgets_page();
        } else if at.is_none() && self.widgets.answers.leaving.is_none() {
            self.widgets.answers = Answers::default();
        } else if self.widgets.answers.due(now) {
            self.widgets_page.ask();
        }
    }

    /// Ends the view of a page that was to leave with its drawer and has not said that it did, whatever its frame does; the drawer's next
    /// frame, or its next opening, makes another.
    pub(in crate::ui) fn end_unanswered_widgets_page(&mut self) {
        if self.widgets.answers.leaving.is_some() && self.widgets_web.ended() {
            tracing::warn!("a widget's page did not end with its drawer; the drawer's view is ended");
            self.widgets_page.ended();
            self.widgets.answers = Answers::default();
            self.window.request_redraw();
        }
    }

    /// When a frame is owed to a page that leaves (`Answers::next`).
    pub(in crate::ui) fn widgets_page_due(&self) -> Option<Instant> {
        self.widgets.answers.next()
    }

    /// The key that would leave the drawer was pressed while a full card shows, as the page's title says: the page goes one level out, from a
    /// widget's own page that has the keys to its card, else to the small cards. No widget's page has seen the key.
    pub(in crate::ui) fn widgets_page_goes_back(&mut self) {
        self.widgets.back = self.widgets.back.wrapping_add(1);
        self.tell_widgets_page();
    }

    fn tell_widgets_page(&mut self) {
        if self.widgets_open() {
            if !self.widgets_page.shown() {
                return;
            }
            self.widgets.of = Some(self.active_ws_key());
        }
        let fragment = self.widgets_fragment(self.widgets_page.keys());
        if let Some(Effect::Navigate(url)) = self.widgets_web.settled(&fragment) {
            if fragment == CLOSED {
                self.widgets.answers.leave(Instant::now());
            }
            self.widgets_page.navigate(&url);
        }
    }

    /// What the page's view said: its chords are kept to run (`run_page_chords`), its title that a full card opened or closed, which has the
    /// whole window while it shows, its end has the window draw the drawer, and a person's
    /// click into the page gave it the keys. It opens no address outside its own.
    pub(in crate::ui) fn drain_widgets_view(&mut self) {
        let said = self.widgets_page.drain(false);
        if let Some(framed) = said.answered {
            let open = self.widgets_open();
            self.widgets.answers.answered(framed, open);
        }
        if let Some(title) = said.titled {
            (self.widgets.card, self.widgets.cards) = (title.starts_with(CARD_TITLE), title.starts_with(CARDS_TITLE));
            self.layout_help.show_card(self.widgets.card);
            self.window.request_redraw();
        }
        for words in said.ended {
            self.widgets.answers = Answers::default();
            (self.widgets.card, self.widgets.cards) = (false, false);
            self.layout_help.show_card(false);
            self.widgets_page.ended();
            self.widgets_web.gone(words);
        }
        if said.took_keys && self.widgets_page.clicked(self.focus_prompts.focus()) {
            self.person_acted();
            self.set_focus(PaneFocus::Repl);
            self.tell_widgets_page();
            self.window.request_redraw();
        }
    }
}
