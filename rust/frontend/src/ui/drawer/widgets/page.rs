//! The Widgets drawer's page: the Widgets page of the hub's own release, in a view of its own that fills the drawer, or on the wall the
//! window. The page draws every widget and asks the hub for them itself; the window says which view and which session, in the address's
//! fragment, and keeps its own keys. Where no page can show, the drawer is drawn by the window (`mod.rs`). What the window knows of the
//! page is in `ReleasePage`, and the view is `PaneView`, as the overview's are; but this view ends as the drawer closes.

use std::time::{Duration, Instant};

use crate::net::transport::ProjectsPageReply;
use crate::ui::overview::KEYS;
use crate::ui::preview::web_drive::{pane_page_bounds, pane_rect};
use crate::ui::release_page::{escape, Effect, Page};
use crate::ui::*;
use super::body::Group;

/// The fragment for every session's widgets.
const ALL: &str = "all";
/// While the page shows it is asked every so often whether it answers.
const ASK: Duration = Duration::from_secs(2);
/// The first ask it has not answered is this old when the drawer says so.
const LATE: Duration = Duration::from_secs(5);

/// Whether the page answers. Every widget's page runs in one process with it, so one whose script does not end stops them all.
#[derive(Default)]
pub(super) struct Answers {
    asked: Option<Instant>,
    /// The first ask since its last answer.
    since: Option<Instant>,
}

impl Answers {
    /// Whether it is to be asked now, the page shown.
    fn due(&mut self, now: Instant) -> bool {
        if self.asked.is_some_and(|at| now.saturating_duration_since(at) < ASK) {
            return false;
        }
        self.asked = Some(now);
        self.since.get_or_insert(now);
        true
    }

    fn answered(&mut self) {
        self.since = None;
    }

    #[cfg(test)]
    pub(super) fn asked_ago(age: Duration) -> Self {
        let at = Instant::now().checked_sub(age);
        Self { asked: Some(Instant::now()), since: at }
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

    /// What the page is told to show, the wall or the shown session's widgets, and how often it was told to come back to its tiles.
    fn widgets_fragment(&self, keys: bool) -> String {
        let what = if self.layout_help.wall() {
            format!("{ALL}&order={}", self.widget_order())
        } else {
            format!("session={}", self.page_id(&self.active_ws_key()).unwrap_or_default())
        };
        format!("{what}{}&back={}", if keys { KEYS } else { "" }, self.widgets.back)
    }

    /// A session as the page knows it, escaped: its computer's name and its row's id there, with a `/` between.
    fn page_id(&self, (host, slug): &WsKey) -> Option<String> {
        let row = self.row_directory.rows(host)?.iter().find(|row| row.slug == *slug)?;
        Some(escape(&format!("{}/{}", host_label(&self.hosts.declared_host, host), row.workspace_id)))
    }

    /// The sessions that have widgets, in the strip's order.
    fn widget_order(&self) -> String {
        self.widget_groups(true).iter().filter_map(|group| self.page_id(&group.key)).collect::<Vec<_>>().join(",")
    }

    /// The hub is told the widgets of the other computers' sessions, which it cannot read, once at each change while the page draws them.
    fn tell_other_computers_widgets(&mut self) {
        let Ok(hub) = self.hub_host() else { return };
        let of = |group: Group| {
            let (host, slug) = &group.key;
            let row = self.row_directory.rows(host)?.iter().find(|row| row.slug == *slug)?;
            Some(sot_protocol::SessionWidgets {
                host: host_label(&self.hosts.declared_host, host).to_string(), row: row.workspace_id.clone(), handle: row.agent_handle.clone(),
                name: group.name, widgets: group.widgets,
            })
        };
        let mut others: Vec<_> = self.widget_groups(true).into_iter().filter(|group| group.key.0 != hub).filter_map(of).collect();
        sot_protocol::fit_widgets(&mut others.iter_mut().map(|session| &mut session.widgets).collect::<Vec<_>>());
        if self.widgets.told.as_deref().unwrap_or_default() != others && self.send_to(&hub, OutgoingReq::FeWidgets(others.clone())).is_ok() {
            self.widgets.told = Some(others);
        }
    }

    /// Run in the frame's upkeep: the view is made as the drawer opens, and the hub is told first what its page is to show; it ends as the
    /// drawer closes, with every page in it, whatever any of them does. Under the Queue, Help or a dialog the drawer is not closed.
    pub(in crate::ui) fn sync_widgets_page(&mut self) {
        if self.layout_help.row_drawer().content != DrawerContent::Widgets && self.widgets_web.ended() {
            self.widgets_page.ended();
        }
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

    /// Run in the frame after the other views are placed: the page fills `drawer`, over the whole window on the wall, or is hidden where a
    /// dialog or the help's box would be under it. It is told once what it shows and whether it has the keys, and asked whether it
    /// answers, while it shows: covered it is told nothing, so what a person typed in a widget's page is there after.
    pub(in crate::ui) fn place_widgets_page(&mut self, drawer: ScreenRect, dialog: bool, help: Option<ScreenRect>) {
        let paged = self.widgets_paged();
        let at = pane_page_bounds(paged, drawer, dialog, help);
        self.widgets_page.settle(if paged { pane_rect(drawer) } else { None }, at, self.focus_prompts.focus() == PaneFocus::Repl);
        if at.is_none() {
            self.widgets.answers = Answers::default();
        } else if self.widgets.answers.due(Instant::now()) {
            self.widgets_page.ask();
        }
        self.tell_widgets_page();
    }

    /// The key that would leave the drawer was pressed while a widget is large or its page has the keys, as the page's title says: the
    /// page comes back to its tiles. No widget's page has seen the key, nor can one give the keys back by itself.
    pub(in crate::ui) fn widgets_page_goes_back(&mut self) {
        self.widgets.back = self.widgets.back.wrapping_add(1);
        self.tell_widgets_page();
    }

    fn tell_widgets_page(&mut self) {
        if !self.widgets_page.shown() {
            return;
        }
        let fragment = self.widgets_fragment(self.widgets_page.keys());
        if let Some(Effect::Navigate(url)) = self.widgets_web.settled(&fragment) {
            self.widgets_page.navigate(&url);
        }
    }

    /// What the page's view said: its chords are kept to run (`run_page_chords`), its end has the window draw the drawer, and a person's
    /// click into the page gave it the keys. It opens no address outside its own.
    pub(in crate::ui) fn drain_widgets_view(&mut self) {
        let said = self.widgets_page.drain(false);
        if said.answered {
            self.widgets.answers.answered();
        }
        for words in said.ended {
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
