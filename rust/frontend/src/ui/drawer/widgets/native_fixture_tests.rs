//! The Widgets drawer on the window's real `State`: its key, the list from the computers' lists, the mark, Enter, and the picture's
//! ask. Runs in the window_minimized target's fixtures child (`ui/app/native_children.rs`).

use super::*;
use crate::ui::home_drive::native_fixture::HUB;
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::send_key;
use sot_protocol::Widget;

const FAR: &str = "<host-far>";

fn widget(name: &str, form: WidgetForm) -> Widget {
    Widget::new(name, unix_now(), form)
}

fn row(slug: &str, widgets: Vec<Widget>) -> crate::net::transport::WorkspaceInfo {
    let mut row = crate::ui::nav::ws_info(slug, &format!("{slug}-session"));
    row.workspace_id = format!("id-{slug}");
    (row.is_default, row.widgets) = (false, widgets);
    row
}

impl State {
    fn widgets_text(&self) -> String {
        let lines = self.widgets.lines((200, self.pane_rects.repl.height as usize));
        lines.iter().map(|line| line.spans.iter().map(|span| span.content.as_ref()).collect::<String>().trim_end().to_string()).collect::<Vec<_>>().join("\n")
    }

    /// The key's three steps: the shown session's widgets, every session's over the window with no other pane laid out, closed with
    /// the keys where they were. The wall lists the sessions of every connected computer, a far one with its name, and of one that is
    /// down none; a list that comes shows in the next frame. Enter goes to the marked widget's session with the keys in its agent
    /// pane, or for a picture with its file in the preview and the keys there, and the wall is gone; each session has its own drawer again
    /// at a switch. A picture is asked of its computer once, by its session's folder, whichever view shows it, and one that does not
    /// come says so.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_widgets_key_shows_the_sessions_then_every_sessions(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let (mut sent, _) = self.home_fixture(None);
        let (far, mut far_sent) = tokio::sync::mpsc::unbounded_channel();
        self.conns.push((FAR.to_string(), far));
        self.hosts.host_connected.insert(FAR.to_string(), true);
        let press = |s: &mut State, key: Key, ctrl: bool| -> Result<()> {
            let primary = Modifiers { ctrl: ctrl && !cfg!(target_os = "macos"), super_: ctrl && cfg!(target_os = "macos"), ..Default::default() };
            s.last_key = Some(KeyCell::for_test("sentinel"));
            send_key(s, event_loop, key, primary, false);
            let cell = s.last_key.as_ref().map_or("", KeyCell::text);
            anyhow::ensure!(cell != "sentinel", "the last-key cell does not show a key the drawer took");
            s.redraw()
        };
        let toggle = |s: &mut State| press(s, Key::Character("w".into()), true);
        let shown = |s: &State| (s.active_ws_key(), s.focus_prompts.focus());
        let view = |s: &State| (s.layout_help.drawer(), s.layout_help.wall());
        let (closed, one, all) = ((DrawerContent::Closed, false), (DrawerContent::Widgets, false), (DrawerContent::Widgets, true));
        let named = |key: NamedKey| Key::Named(key);
        // The layout with the agent's column, whatever the display's shape.
        let preset = std::mem::replace(&mut self.settings.preset, crate::ui::persist::settings::PresetMode::Laptop);
        self.set_focus(PaneFocus::Llm);
        self.redraw()?;
        let agent = self.pane_rects.llm;
        for (want, says) in [(one, "This session has no widget"), (all, "No session has a widget")] {
            toggle(self)?;
            anyhow::ensure!(view(self) == want && self.widgets_text().contains(says), "{:?} said {:?}", view(self), self.widgets_text());
        }
        let r = self.pane_rects;
        anyhow::ensure!([r.nav, r.preview, r.llm].iter().all(|r| r.area() == 0) && r.repl.width > agent.width, "the wall left {r:?}");
        toggle(self)?;
        anyhow::ensure!((view(self), shown(self).1, self.pane_rects.llm) == (closed, PaneFocus::Llm, agent), "the third press: {:?} {:?}", view(self), shown(self).1);

        let (epoch, fit) = (|value| widget("epoch", WidgetForm::Progress { value, of: 10.0 }), || widget("fit", WidgetForm::Image { file: "out/fit.png".into() }));
        self.on_workspaces(HUB.to_string(), vec![row("project", vec![epoch(3.0)]), row("other", vec![])]);
        self.on_workspaces(FAR.to_string(), vec![row("distant", vec![fit(), widget("stage", WidgetForm::Value { text: "fitting".into(), unit: None })])]);
        toggle(self)?;
        let large = |s: &State| s.widgets.large.areas().len();
        anyhow::ensure!(self.widgets.title() == "project" && self.widgets_text().contains("epoch") && !self.widgets_text().contains("fit"), "the drawer: {:?}", self.widgets_text());
        anyhow::ensure!(large(self) == 1, "{} larger words", large(self));
        toggle(self)?;
        let text = self.widgets_text();
        let at = |what: &str| text.find(what).ok_or_else(|| anyhow::anyhow!("no {what:?} in {text:?}"));
        anyhow::ensure!(at("running")? < at("project")? && at("project")? < at("distant <host-far>")? && at("3 of 10")? > 0 && !text.contains("other"), "listed {text:?}");
        anyhow::ensure!(self.widgets.title() == "every session · 3 running" && large(self) == 1, "{:?}, {} larger words", self.widgets.title(), large(self));
        self.on_workspaces(HUB.to_string(), vec![row("project", vec![epoch(4.0)]), row("other", vec![])]);
        self.redraw()?;
        anyhow::ensure!(self.widgets_text().contains("4 of 10"), "a new list did not show: {:?}", self.widgets_text());

        let mut asks = |of: fn(OutgoingReq) -> Option<(String, String, Option<String>)>| {
            let mut all = Vec::new();
            while let Ok(req) = far_sent.try_recv() { all.extend(of(req)); }
            all
        };
        let figure = |req| if let OutgoingReq::FigureGet { url, node_id, workspace_id } = req { Some((url, node_id, workspace_id)) } else { None };
        let preview = |req| if let OutgoingReq::PreviewGet { node_id, .. } = req { Some((String::new(), node_id, None)) } else { None };
        let asked = asks(figure);
        let [(url, node, session)] = &asked[..] else { anyhow::bail!("the picture was asked for as {asked:?}") };
        anyhow::ensure!(node == "files:out/fit.png" && session.as_deref() == Some("distant"), "the picture was asked for as {asked:?}");
        self.on_figure_get_failed(url.clone());
        self.redraw()?;
        anyhow::ensure!(self.widgets_text().contains("out/fit.png cannot be read"), "the lost picture said {:?}", self.widgets_text());

        // Enter on the picture of another computer's session, from the wall.
        let (project, distant) = ((HUB.to_string(), "project".to_string()), (FAR.to_string(), "distant".to_string()));
        press(self, named(NamedKey::ArrowRight), false)?;
        press(self, named(NamedKey::Enter), false)?;
        anyhow::ensure!((shown(self), view(self)) == ((distant.clone(), PaneFocus::Preview), closed), "Enter on the image went to {:?}, {:?}", shown(self), view(self));
        anyhow::ensure!(self.pane_rects.preview.area() > 0, "the wall was left standing");
        let opened = asks(preview);
        anyhow::ensure!(opened.iter().any(|(_, node, _)| node == "files:out/fit.png"), "the image was not opened: {opened:?}");

        // The drawer is each session's own, as the other drawers are, and the wall no session's: `project` was left with the wall over its
        // drawer and has the drawer; `distant`, where it is opened, has it beside a Terminal of `project`'s.
        toggle(self)?;
        anyhow::ensure!(self.widgets.title() == "distant" && !self.widgets_text().contains("epoch"), "the drawer: {:?}", self.widgets_text());
        anyhow::ensure!(asks(figure).is_empty(), "the picture was asked for again within its pause");
        self.switch_to_workspace(HUB.to_string(), Some("project".into()), None, true);
        self.redraw()?;
        anyhow::ensure!((shown(self), view(self)) == ((project.clone(), PaneFocus::Repl), one) && self.widgets.title() == "project", "a switch with the drawer: {:?}, {:?}", shown(self), view(self));
        press(self, Key::Character("t".into()), true)?;
        for _ in 0..2 {
            self.switch_to_workspace(FAR.to_string(), Some("distant".into()), None, true);
            self.redraw()?;
            anyhow::ensure!((shown(self), view(self)) == ((distant.clone(), PaneFocus::Repl), one), "its own drawer: {:?}, {:?}", shown(self), view(self));
            self.switch_to_workspace(HUB.to_string(), Some("project".into()), None, true);
            self.redraw()?;
            anyhow::ensure!((shown(self).0, self.layout_help.drawer()) == (project.clone(), DrawerContent::Terminal), "the Terminal's session: {:?}, {:?}", shown(self), view(self));
        }
        self.switch_to_workspace(FAR.to_string(), Some("distant".into()), None, true);
        toggle(self)?;
        anyhow::ensure!(view(self) == all, "the drawer's second step: {:?}", view(self));
        press(self, named(NamedKey::Enter), false)?;
        anyhow::ensure!((shown(self), self.layout_help.drawer()) == ((project.clone(), PaneFocus::Llm), DrawerContent::Terminal), "Enter on the bar went to {:?}, {:?}", shown(self), view(self));
        self.switch_to_workspace(FAR.to_string(), Some("distant".into()), None, true);
        self.redraw()?;
        anyhow::ensure!((shown(self), view(self)) == ((distant, PaneFocus::Llm), one), "a session left from the wall: {:?}, {:?}", shown(self), view(self));
        while self.layout_help.drawer().is_open() { toggle(self)?; }
        self.switch_to_workspace(HUB.to_string(), Some("project".into()), None, true);
        while self.layout_help.drawer().is_open() { press(self, Key::Character("t".into()), true)?; }
        self.set_focus(PaneFocus::Llm);

        // The time left as the bar's daemon told it; one that ended says none.
        let ends = Some(unix_now() + 302);
        self.on_workspaces(HUB.to_string(), vec![row("project", vec![Widget { ends, ..epoch(7.0) }]), row("other", vec![])]);
        toggle(self)?;
        anyhow::ensure!(self.widgets_text().contains("about 5 min left"), "a bar that moves said {:?}", self.widgets_text());
        self.on_workspaces(HUB.to_string(), vec![row("project", vec![Widget { state: Some(sot_protocol::WidgetState::Failed), ends, ..epoch(7.0) }]), row("other", vec![])]);
        self.redraw()?;
        anyhow::ensure!(self.widgets_text().contains("failed") && !self.widgets_text().contains("left"), "a bar that failed said {:?}", self.widgets_text());
        toggle(self)?;
        toggle(self)?;

        // Escape: of the wall it leaves the session's drawer, and the agent has the keys again; of the drawer, the keys go to the tree.
        toggle(self)?;
        toggle(self)?;
        self.hosts.host_connected.insert(FAR.to_string(), false);
        self.redraw()?;
        anyhow::ensure!(!self.widgets_text().contains("distant"), "a computer that is down is listed: {:?}", self.widgets_text());
        press(self, named(NamedKey::Escape), false)?;
        anyhow::ensure!((shown(self).1, view(self)) == (PaneFocus::Llm, one), "Escape on the wall: {:?}, {:?}", shown(self).1, view(self));
        self.set_focus(PaneFocus::Repl);
        press(self, named(NamedKey::Escape), false)?;
        anyhow::ensure!((shown(self).1, view(self)) == (PaneFocus::NavTree, one), "Escape in the drawer: {:?}, {:?}", shown(self).1, view(self));
        while sent.try_recv().is_ok() {}
        // What the next fixture finds: no far computer, and the drawer closed.
        self.settings.preset = preset;
        self.conns.retain(|(host, _)| host != FAR);
        self.hosts.host_connected.remove(FAR);
        self.on_workspaces(FAR.to_string(), Vec::new());
        while self.layout_help.drawer().is_open() { toggle(self)?; }
        Ok(())
    }

    /// Where the hub gives its page and a view can be made, that page is the drawer and the wall: made at the drawer's first need, told by
    /// its fragment the shown session, or all of them with the shown one, each by its computer and its row there, whether it has the keys, and
    /// to go one level out at the key its title names, which then does not leave the drawer; given the whole window while its title says that a
    /// full card shows, and told so; told to take its frame away as the drawer
    /// closes, and ended where it does not say in time that it did; and told nothing while something covers it. One that does not answer is
    /// said to, with what to do. The hub is told the widgets of the other computers' sessions once at each
    /// change and only while the page draws. The window draws nothing itself then, and again where the page's view ends, until the
    /// next press of the drawer's key. The page's go to a widget goes to its session, by the computer's name and the row's id.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_widgets_drawer_is_the_hubs_page_where_it_gives_one(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        use crate::net::transport::ProjectsPageReply;
        use crate::ui::home_drive::recorder::Call;
        use crate::ui::preview::web_drive::PaneView;
        const URL: &str = "http://127.0.0.1:1241/widgets/index.html";
        let (mut sent, _) = self.home_fixture(None);
        let (far, mut far_sent) = tokio::sync::mpsc::unbounded_channel();
        self.conns.push((FAR.to_string(), far));
        self.hosts.host_connected.insert(FAR.to_string(), true);
        let (view, made) = PaneView::recording_in(PaneFocus::Repl);
        let real = (std::mem::replace(&mut self.widgets_page, view), std::mem::take(&mut self.widgets_web));
        let preset = std::mem::replace(&mut self.settings.preset, crate::ui::persist::settings::PresetMode::Laptop);
        let toggle = |s: &mut State| -> Result<()> {
            let primary = Modifiers { ctrl: !cfg!(target_os = "macos"), super_: cfg!(target_os = "macos"), ..Default::default() };
            send_key(s, event_loop, Key::Character("w".into()), primary, false);
            s.redraw()
        };
        // written once, so that a list that comes again a second later is the same one
        let written = unix_now();
        let stage = |text: &str| Widget { at: written, ..widget("stage", WidgetForm::Value { text: text.into(), unit: None }) };
        let run = || Widget { page: Some("run.html".into()), made: Some(5), ..widget("run", WidgetForm::Page) };
        let (own, other) = (|| vec![row("project", vec![run()]), row("other", vec![])], |text: &str| vec![row("distant", vec![stage(text)]), row("bare", vec![])]);
        let id = |host: &str, slug: &str| crate::ui::release_page::escape(&format!("{host}/id-{slug}"));
        let (project, distant) = (id(HUB, "project"), id(FAR, "distant"));
        self.on_workspaces(HUB.to_string(), own());
        self.on_workspaces(FAR.to_string(), other("one"));
        self.ask_widgets_page(&FAR.to_string());
        self.ask_widgets_page(&HUB.to_string());
        let mut hub_heard = || {
            let (mut asked, mut told) = (0, Vec::new());
            while let Ok(req) = sent.try_recv() {
                match req { OutgoingReq::WidgetsPage => asked += 1, OutgoingReq::FeWidgets(sessions) => told.push(sessions), _ => {} }
            }
            (asked, told)
        };
        self.on_widgets_page(&FAR.to_string(), ProjectsPageReply::Granted("http://127.0.0.1:1241/far/index.html".into()));
        self.on_widgets_page(&HUB.to_string(), ProjectsPageReply::Granted(URL.into()));
        self.redraw()?;
        anyhow::ensure!(hub_heard() == (1, Vec::new()) && made.borrow().is_empty(), "with the drawer closed a view was made, or the hub told of widgets");
        while let Ok(req) = far_sent.try_recv() { anyhow::ensure!(!matches!(req, OutgoingReq::WidgetsPage), "another computer was asked for the page"); }

        let bindings = crate::ui::release_page::escape(&self.bindings.widget_bindings());
        let at = |fragment: &str| format!("{URL}?bindings={bindings}#{fragment}");
        let last = |made: &std::cell::RefCell<Vec<crate::ui::home_drive::Made>>| {
            let made = made.borrow();
            let view = made.last().expect("a view");
            view.probe.calls().into_iter().rev().find_map(|call| if let Call::Navigate(url) = call { Some(url) } else { None }).unwrap_or_else(|| view.url.clone())
        };
        let session = |text: &str| sot_protocol::SessionWidgets {
            host: FAR.into(), row: "id-distant".into(), handle: String::new(), name: "distant".into(), state: String::new(), widgets: vec![stage(text)], project: None, group: None,
        };
        let known = |told: Vec<Vec<sot_protocol::SessionWidgets>>| -> Vec<Vec<sot_protocol::SessionWidgets>> {
            told.into_iter().map(|of| of.into_iter().map(|mut s| { for w in &mut s.widgets { w.at = 0; } s }).collect()).collect()
        };
        let want = |text: &str| { let mut s = session(text); for w in &mut s.widgets { w.at = 0; } vec![vec![s]] };
        toggle(self)?;
        self.redraw()?;
        anyhow::ensure!(made.borrow().len() == 1 && last(&made) == at(&format!("session={project}&keys&back=0")), "the drawer's page is at {}", last(&made));
        anyhow::ensure!(made.borrow()[0].by_title == self.bindings.widgets_by_title() && made.borrow()[0].named_are_told, "the page names {:?} by its title", made.borrow()[0].by_title);
        let calls = made.borrow()[0].probe.calls();
        anyhow::ensure!(calls.contains(&Call::Show) && calls.contains(&Call::FocusView), "the page is not shown with the keys: {calls:?}");
        anyhow::ensure!(self.widgets_text().is_empty() && self.widgets.large.areas().is_empty(), "the window draws the widgets too: {:?}", self.widgets_text());
        let (_, told) = hub_heard();
        anyhow::ensure!(known(told.clone()) == want("one"), "the hub was told {told:?}");

        let back = made.borrow()[0].by_title[0].1[0];
        let index = made.borrow()[0].chords.iter().position(|chord| *chord == back).expect("the view takes the way back");
        made.borrow()[0].events.push(sot_webview::Event::Named(index));
        self.redraw()?;
        self.run_page_chords(event_loop);
        self.redraw()?;
        anyhow::ensure!(last(&made) == at(&format!("session={project}&keys&back=1")) && self.focus_prompts.focus() == PaneFocus::Repl, "the way back told the page {}", last(&made));
        let titled = |s: &mut State, title: &str| -> Result<()> {
            made.borrow()[0].events.push(sot_webview::Event::Titled(title.into()));
            s.drain_widgets_view();
            s.redraw()
        };
        let whole = |s: &State| (s.layout_help.wall(), s.pane_rects.nav.width == 0, s.widgets_page.shown());
        let (high, row) = (self.pane_rects.repl.height as f32 * self.canvas.cell_h(), 238.0 * self.window.scale_factor() as f32);
        anyhow::ensure!(high >= row && high < row + 2.0 * self.canvas.cell_h(), "the drawer is {high} high, one row of cards {row}");
        titled(self, "Widgets: one card (keys: back)")?;
        anyhow::ensure!(whole(self) == (true, true, true) && last(&made) == at(&format!("session={project}&card&keys&back=1")), "a full card: {:?}, {}", whole(self), last(&made));
        titled(self, "Widgets: small cards")?;
        anyhow::ensure!(whole(self) == (false, false, true) && last(&made) == at(&format!("session={project}&keys&back=1")), "a full card closed: {:?}, {}", whole(self), last(&made));
        let heard = made.borrow()[0].probe.calls().len();
        self.open_help_drawer(crate::ui::input::help::Context::default());
        self.redraw()?;
        self.redraw()?;
        let calls = made.borrow()[0].probe.calls()[heard..].to_vec();
        anyhow::ensure!(calls.contains(&Call::Hide) && !calls.iter().any(|call| matches!(call, Call::Navigate(_) | Call::Ended | Call::Ask)), "under Help the page was told {calls:?}");
        send_key(self, event_loop, Key::Named(NamedKey::Escape), Modifiers::default(), false);
        self.redraw()?;
        self.redraw()?;
        anyhow::ensure!(made.borrow().len() == 1 && last(&made) == at(&format!("session={project}&keys&back=1")) && self.widgets_page.shown(), "after Help the page is at {}", last(&made));

        let words = |s: &State| s.widgets.title();
        let normal = words(self);
        let ages = |s: &mut State, secs: u64| s.widgets.answers = page::Answers::asked_ago(std::time::Duration::from_secs(secs));
        ages(self, 4);
        self.redraw()?;
        anyhow::ensure!(words(self) == normal, "a page asked 4 s ago is said to hold up the others: {:?}", words(self));
        ages(self, 6);
        self.redraw()?;
        anyhow::ensure!(words(self).contains("close this with") && made.borrow()[0].probe.calls().contains(&Call::Ask), "a page that does not answer: {:?}", words(self));
        made.borrow()[0].events.push(sot_webview::Event::Answered { framed: true });
        self.drain_widgets_view();
        self.redraw()?;
        anyhow::ensure!(words(self) == normal, "a page that answered again: {:?}", words(self));
        toggle(self)?;
        anyhow::ensure!(last(&made) == at(&format!("all&shown={project}&keys&back=1")), "the wall's page is at {}", last(&made));
        for (text, heard) in [("one", false), ("two", true), ("two", false)] {
            self.on_workspaces(FAR.to_string(), other(text));
            self.redraw()?;
            let (_, told) = hub_heard();
            anyhow::ensure!(if heard { known(told.clone()) == want(text) } else { told.is_empty() }, "at a list with {text}: {told:?}");
        }

        self.go_to_paged_widget(FAR, "id-project", "run");
        anyhow::ensure!(self.layout_help.wall(), "a widget of no session there moved the window");
        self.go_to_paged_widget(FAR, "id-distant", "stage");
        self.redraw()?;
        anyhow::ensure!((self.active_ws_key(), self.focus_prompts.focus()) == ((FAR.to_string(), "distant".to_string()), PaneFocus::Llm), "the page's go to went to {:?}", self.active_ws_key());
        // Its session is away and its drawer is not closed: the page puts the card away and is asked nothing, so what was typed in a widget's page
        // is there at the return, in the same view and at the same address. It is told that the drawer is closed once that session has ended.
        let away = at(&format!("session={project}&back=1"));
        let asks = || made.borrow()[0].probe.calls().iter().filter(|call| matches!(call, Call::Ask)).count();
        let asked = asks();
        self.redraw()?;
        anyhow::ensure!(last(&made) == away && asks() == asked && self.widgets_page_due().is_none() && !self.widgets_page.shown(), "the page of a session that is away is at {}", last(&made));
        for (host, slug) in [(HUB, "project"), (FAR, "distant")] {
            self.switch_to_workspace(host.to_string(), Some(slug.into()), None, true);
            self.redraw()?;
            anyhow::ensure!(last(&made) == away && made.borrow().len() == 1 && self.widgets_page.shown() == (slug == "project"), "in {slug} the page is at {}", last(&made));
        }
        self.parked_views.forget(&(HUB.to_string(), "project".to_string()));
        self.redraw()?;
        anyhow::ensure!(last(&made) == at("closed") && made.borrow()[0].probe.calls().last() == Some(&Call::Ask), "the closed drawer's page got {:?}", made.borrow()[0].probe.calls().last());
        let answer = |s: &mut State, framed: bool| -> Result<bool> {
            made.borrow().last().expect("a view").events.push(sot_webview::Event::Answered { framed });
            s.drain_widgets_view();
            s.redraw()?;
            Ok(s.widgets_page_due().is_none())
        };
        anyhow::ensure!(!answer(self, true)? && answer(self, false)?, "a page that has its frames left, or one that has none did not");
        self.on_workspaces(FAR.to_string(), other("three"));
        self.redraw()?;
        anyhow::ensure!(hub_heard().1.is_empty(), "the hub was told of a change with the drawer closed");
        toggle(self)?;
        let (_, told) = hub_heard();
        anyhow::ensure!(known(told.clone()) == want("three") && made.borrow().len() == 1 && last(&made) == at(&format!("session={distant}&keys&back=1")), "the drawer again: {told:?}, {}", last(&made));
        let shut = |s: &mut State| -> Result<()> { while s.layout_help.drawer().is_open() { toggle(s)?; } Ok(()) };
        let waited = |s: &mut State, ms: u64| s.widgets.answers.left_ago(std::time::Duration::from_millis(ms));
        // opened again before it has said so: any answer shows that it lives
        shut(self)?;
        toggle(self)?;
        anyhow::ensure!(answer(self, true)?, "a page that answers in the opened drawer is waited for");
        // one that says nothing is ended after its time, and not before; the next opening makes another
        shut(self)?;
        waited(self, 1000);
        self.redraw()?;
        anyhow::ensure!(!made.borrow()[0].probe.calls().contains(&Call::Ended), "a page was ended a second after its drawer closed");
        waited(self, 1600);
        self.redraw()?;
        anyhow::ensure!(made.borrow()[0].probe.calls().last() == Some(&Call::Ended) && self.widgets_page_due().is_none(), "a page that did not say it left got {:?}", made.borrow()[0].probe.calls().last());
        toggle(self)?;
        self.redraw()?;
        anyhow::ensure!(made.borrow().len() == 2 && last(&made) == at(&format!("session={distant}&keys&back=1")), "the next opening is at {}", last(&made));
        // and one that is stuck still when the drawer is open again is ended there, and made anew
        shut(self)?;
        toggle(self)?;
        waited(self, 1600);
        self.redraw()?;
        self.redraw()?;
        anyhow::ensure!(made.borrow().len() == 3 && made.borrow()[1].probe.calls().last() == Some(&Call::Ended), "a stuck page in the opened drawer: {} views", made.borrow().len());

        // the height of one row of cards is the Widgets drawer's, in the session that has it open, and no other drawer's
        let height = |s: &mut State, (host, slug): (&str, &str)| -> Result<(DrawerContent, u16)> {
            s.switch_to_workspace(host.to_string(), Some(slug.into()), None, true);
            s.redraw()?;
            Ok((s.layout_help.drawer(), s.pane_rects.repl.height))
        };
        let (here, there) = ((HUB, "project"), (FAR, "distant"));
        let low = height(self, there)?;
        height(self, here)?;
        toggle(self)?;
        anyhow::ensure!(height(self, here)? == low && low.0 == DrawerContent::Widgets, "two sessions with the drawer: {low:?}");
        send_key(self, event_loop, Key::Character("t".into()), Modifiers { ctrl: !cfg!(target_os = "macos"), super_: cfg!(target_os = "macos"), ..Default::default() }, false);
        let terminal = height(self, here)?;
        anyhow::ensure!(terminal.0 == DrawerContent::Terminal && terminal.1 != low.1, "the Terminal beside {low:?}: {terminal:?}");
        for _ in 0..2 {
            anyhow::ensure!((height(self, there)?, height(self, here)?) == (low, terminal), "each at its own height");
        }
        toggle(self)?;
        height(self, there)?;
        self.hosts.host_connected.insert(FAR.to_string(), false);
        self.redraw()?;
        anyhow::ensure!(hub_heard().1 == [Vec::new()], "a computer that is down is told as it was");
        self.switch_to_workspace(HUB.to_string(), Some("project".into()), None, true);
        made.borrow()[2].events.push(sot_webview::Event::Gone("the engine ended".into()));
        self.drain_widgets_view();
        self.redraw()?;
        anyhow::ensure!(self.widgets_text().contains("this window cannot show it") && made.borrow().len() == 3, "with the page's view gone the drawer says {:?}", self.widgets_text());
        toggle(self)?;
        self.redraw()?;
        anyhow::ensure!(made.borrow().len() == 4 && self.widgets_text().is_empty(), "the next press of its key made no view: {}", made.borrow().len());
        // What the next fixture finds.
        while self.layout_help.drawer().is_open() { toggle(self)?; }
        (self.widgets_page, self.widgets_web) = real;
        self.settings.preset = preset;
        self.conns.retain(|(host, _)| host != FAR);
        self.hosts.host_connected.remove(FAR);
        self.on_workspaces(FAR.to_string(), Vec::new());
        Ok(())
    }
}
