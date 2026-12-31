//! The home base's State fixtures: the glue between the owner, the view and the window, driven on a native State with the
//! recorder of the view (a `State` exists only inside a native window; they run in the window_minimized target's
//! fixtures child, `ui/app/native_children.rs`).

use super::*;
use crate::net::transport::IncomingEvt;
use home_drive::recorder::Call;

pub(in crate::ui) const HUB: &str = "<home-hub>";
const PAGE: &str = "/site/home.html";
pub(in crate::ui) const URL: &str = "http://127.0.0.1:1236/nonce/index.html";

type Sent = tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>;

fn goto(slug: &str) -> FeCommand {
    FeCommand::Workspace { slug: Some(slug.into()) }
}

impl State {
    /// The window as a hub with two listed sessions, the first selected, a home page set, and a recording view.
    pub(in crate::ui) fn home_fixture(&mut self, unavailable: Option<&'static str>) -> (Sent, std::rc::Rc<std::cell::RefCell<Vec<home_drive::Made>>>) {
        self.home_fixture_with(home_drive::ViewHolder::recording(unavailable))
    }

    fn home_fixture_with(
        &mut self,
        (view, made): (home_drive::ViewHolder, std::rc::Rc<std::cell::RefCell<Vec<home_drive::Made>>>),
    ) -> (Sent, std::rc::Rc<std::cell::RefCell<Vec<home_drive::Made>>>) {
        let (tx, mut sent) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(HUB.to_string(), tx)];
        self.hosts.host_connected.insert(HUB.to_string(), true);
        self.note_page_slots(&HUB.to_string(), true);
        self.settings.home_page = Some(PAGE.to_string());
        let mut rows = ["project", "other"].map(|slug| {
            let mut row = crate::ui::nav::ws_info(slug, &format!("{slug}-session"));
            row.workspace_id = format!("id-{slug}");
            row
        });
        rows[0].is_default = false;
        self.on_workspaces(HUB.to_string(), rows.to_vec());
        self.switch_to_workspace(HUB.to_string(), Some("project".into()), None, false);
        self.home = home::HomeBase::new();
        self.home_view = view;
        while sent.try_recv().is_ok() {}
        (sent, made)
    }

    /// The hub's hello asks for the page's grant for the home slot and no other computer's does; a refusal is said at the
    /// press; a grant builds the view hidden; the key shows it then gives it the keys; a go-to cuts in (the window's keys,
    /// then the view hidden) and switches as the person's switch; a refused one cuts in with its words; the key again shows
    /// the page as it was left; a go-to with the page hidden is not a person's; a view that ended is built again.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn home_base_round_trip(&mut self) -> Result<()> {
        let (mut sent, made) = self.home_fixture(None);
        self.ask_home_grant(&"<elsewhere>".to_string());
        anyhow::ensure!(sent.try_recv().is_err(), "another computer's hello asked for the grant");
        self.ask_home_grant(&HUB.to_string());
        let asked = sent.try_recv().map_err(|_| anyhow::anyhow!("the hub's hello asked for nothing"))?;
        anyhow::ensure!(
            matches!(&asked, OutgoingReq::DocsOpen { path, direct: sot_protocol::ReplyScope::All, shared: true, slot: sot_protocol::PageSlot::HomeBase, .. } if path == PAGE),
            "the ask was {asked:?}"
        );
        self.on_home_opened(HUB.to_string(), Err("the page is outside every session".into()));
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(
            self.status.text().contains(HUB) && self.status.text().contains("did not grant it") && !self.home.shown(),
            "a refused grant was not said at the press: {:?}",
            self.status.text()
        );
        self.on_home_opened(HUB.to_string(), Ok(URL.to_string()));
        let probe = made.borrow().first().map(|m| m.probe.clone()).ok_or_else(|| anyhow::anyhow!("the grant built no view"))?;
        anyhow::ensure!(probe.calls() == [Call::SetZoom(self.window.scale_factor())], "the grant did more than build: {:?}", probe.calls());
        // The home page's view takes the home key alone: any other chord told from it would cut back, and its Escape is the page's.
        let built = made.borrow()[0].chords.clone();
        anyhow::ensure!(built == self.bindings.view_chords(Action::HomeToggle), "the home view was built with {built:?}, not the home key's chords alone");
        anyhow::ensure!(made.borrow()[0].by_title.is_empty(), "the home page's title may keep the window's keys");
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(self.home.shown() && probe.calls()[1..] == [Call::Show, Call::FocusView], "the press: {:?}", probe.calls());
        // Nothing is drawn while the page shows, so the last frame, seen until the page has come, holds the words with the bound key.
        let words = format!("The home page has not come yet. {} goes back.", self.bindings.first_label(Action::HomeToggle));
        let drawn = |state: &Self| state.canvas.chrome().project_lines(0.0, 0.0, 1.0, 1.0).into_iter().map(|line| line.text).collect::<Vec<_>>().join(" ");
        self.redraw()?;
        anyhow::ensure!(words.contains("+h") && drawn(self).contains(&words), "the last frame does not say that the page has not come: {:?}", drawn(self));
        self.home_event(home::Event::Toggle);
        self.redraw()?;
        anyhow::ensure!(!drawn(self).contains("has not come"), "the words stand after the way back");
        self.home_event(home::Event::Toggle);

        let (shown_calls, in_window) = (probe.calls().len(), self.selected.workspace_id().clone());
        self.dispatch_fe_command(Some(&HUB.to_string()), goto("id-other"));
        anyhow::ensure!(
            probe.calls()[shown_calls..] == [Call::FocusParent, Call::Hide] && !self.home.shown(),
            "a go-to did not cut in: {:?}",
            probe.calls()
        );
        anyhow::ensure!(
            in_window.as_deref() == Some("project") && self.selected.workspace_id().as_deref() == Some("other"),
            "the go-to did not switch: {:?}",
            self.selected.workspace_id()
        );
        let later = std::time::Instant::now() + std::time::Duration::from_secs(3600);
        anyhow::ensure!(self.selected.take_due_read_mark(later).is_some(), "the switch from the home page was not the person's");

        self.home_event(home::Event::Toggle);
        anyhow::ensure!(made.borrow().len() == 1 && probe.calls().ends_with(&[Call::Show, Call::FocusView]), "the page was not shown as left");
        let shown_calls = probe.calls().len();
        self.dispatch_fe_command(Some(&HUB.to_string()), goto("unknown"));
        anyhow::ensure!(
            probe.calls()[shown_calls..] == [Call::FocusParent, Call::Hide]
                && self.selected.workspace_id().as_deref() == Some("other")
                && self.status.text().starts_with("result refused"),
            "a refused go-to: {:?} {:?}",
            probe.calls(),
            self.status.text()
        );

        self.dispatch_fe_command(Some(&HUB.to_string()), goto("id-project"));
        anyhow::ensure!(
            self.selected.workspace_id().as_deref() == Some("project") && self.selected.take_due_read_mark(later).is_none(),
            "a go-to with the page hidden counted as the person's"
        );
        // A view that ends is built again at the next press.
        made.borrow()[0].events.push(sot_webview::Event::Gone("the engine ended".into()));
        self.redraw()?;
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(made.borrow().len() == 2 && self.home.shown(), "the next press after the view's end built no new view");
        self.home_event(home::Event::Toggle);
        println!("home-base round_trip=true");
        Ok(())
    }

    /// The window's own size reaches the view, shown or hidden.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_resize_sets_the_bounds_shown_or_hidden_in_the_window(&mut self) -> Result<()> {
        let (_sent, made) = self.home_fixture(None);
        self.home_event(home::Event::Granted(Ok(URL.to_string())));
        let probe = made.borrow()[0].probe.clone();
        let size = self.window.inner_size();
        let bounds = sot_webview::Bounds { x: 0, y: 0, width: size.width, height: size.height };
        let tail = |s: &Self| s.window.scale_factor();
        for shown in [false, true] {
            if shown {
                self.home_event(home::Event::Toggle);
            }
            let before = probe.calls().len();
            self.resize(size);
            anyhow::ensure!(
                probe.calls()[before..] == [Call::SetBounds(bounds), Call::SetZoom(tail(self))],
                "a resize (shown {shown}): {:?}",
                probe.calls()
            );
        }
        Ok(())
    }

    /// With no view to make, the press opens the page as an ordinary grant, which the reply opens in the browser, and says
    /// why; the page is not shown.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn an_unavailable_view_opens_the_home_page_in_the_browser(&mut self) -> Result<()> {
        let (mut sent, _made) = self.home_fixture(Some("no view in this fixture"));
        self.home_event(home::Event::Granted(Ok(URL.to_string())));
        anyhow::ensure!(sent.try_recv().is_err(), "the grant alone opened a page");
        self.home_event(home::Event::Toggle);
        let asked = sent.try_recv().map_err(|_| anyhow::anyhow!("the press asked for no page"))?;
        anyhow::ensure!(
            matches!(&asked, OutgoingReq::DocsOpen { path, direct: sot_protocol::ReplyScope::All, shared: true, slot: sot_protocol::PageSlot::None, .. } if path == PAGE),
            "the ask was {asked:?}"
        );
        anyhow::ensure!(
            !self.home.shown() && self.status.text().contains("browser") && self.status.text().contains("no view in this fixture"),
            "the words: {:?}",
            self.status.text()
        );
        Ok(())
    }

    /// While the page fills the window no frame is drawn or counted, yet the frame's upkeep runs: a daemon event and the
    /// page's own chord are applied, and the chord's cut in draws at once.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn no_frame_is_presented_while_the_home_base_shows(&mut self) -> Result<()> {
        let (_sent, made) = self.home_fixture(None);
        self.home_event(home::Event::Granted(Ok(URL.to_string())));
        self.home_event(home::Event::Toggle);
        let (probe, events) = (made.borrow()[0].probe.clone(), made.borrow()[0].events.clone());
        let frames = self.capture.frames();
        self.pacer = crate::ui::app::pacing::FramePacer::new();
        for _ in 0..3 {
            self.redraw()?;
        }
        anyhow::ensure!(self.capture.frames() == frames, "a frame was drawn under the page");
        // The pacer was told a frame was made, or its fast cadence would ask for frames without end.
        self.pacer.mark_dirty();
        anyhow::ensure!(
            matches!(self.pacer.due(), crate::ui::app::pacing::FrameDue::At(_)),
            "the pacer was not told a frame was made"
        );
        let (events_in, receiver) = std::sync::mpsc::channel();
        self.evt_rx = receiver;
        let moved = "http://127.0.0.1:1236/restarted/index.html";
        events_in
            .send((HUB.to_string(), IncomingEvt::DocsSlotOpened { slot: sot_protocol::PageSlot::HomeBase, result: Ok(sot_protocol::DocsOpenRes { url: moved.into(), stands: None }) }))
            .map_err(|_| anyhow::anyhow!("the fixture's event channel closed"))?;
        self.redraw()?;
        anyhow::ensure!(
            probe.calls().ends_with(&[Call::Navigate(moved.into())]) && self.capture.frames() == frames,
            "an event sent while the page shows was not applied: {:?}",
            probe.calls()
        );
        events.push(sot_webview::Event::Chord(0));
        self.redraw()?;
        anyhow::ensure!(
            !self.home.shown() && probe.calls().ends_with(&[Call::FocusParent, Call::Hide]) && self.capture.frames() == frames + 1,
            "the page's chord did not cut in and draw: {:?} frames {}",
            probe.calls(),
            self.capture.frames()
        );
        Ok(())
    }

    /// A mark armed before the page showed, and due while the person was away on it, is dropped at the press: the cut
    /// back fires nothing, where a mark left standing would fire at the first frame after it. The press that brings the
    /// window back arms a new one, so the session shown is marked read after the wait as after a switch.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_home_key_drops_an_unfired_read_mark_and_arms_one_on_the_way_back(&mut self) -> Result<()> {
        let (_sent, _made) = self.home_fixture(None);
        self.home_event(home::Event::Granted(Ok(URL.to_string())));
        let long_ago = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(20)).unwrap_or_else(std::time::Instant::now);
        self.selected.arm_read_mark(true, long_ago);
        self.home_event(home::Event::Toggle);
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(!self.home.shown(), "the page did not cut in");
        anyhow::ensure!(
            self.selected.take_due_read_mark(std::time::Instant::now()).is_none(),
            "a mark armed before the page showed fired after the cut back"
        );
        let now = std::time::Instant::now();
        anyhow::ensure!(self.selected.take_due_read_mark(now).is_none(), "the cut back's new mark was due at once");
        anyhow::ensure!(
            self.selected.take_due_read_mark(now + std::time::Duration::from_secs(11)).is_some(),
            "the press that brought the window back armed no read mark"
        );
        Ok(())
    }

    /// While the page fills the window the preview is not seen: the report to the daemon says it is covered, and the
    /// signature changes with it, so the change is reported.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_shown_report_is_covered_under_the_home_base(&mut self) -> Result<()> {
        let (mut sent, _made) = self.home_fixture(None);
        self.shown.connection(&HUB.to_string(), true);
        self.home_event(home::Event::Granted(Ok(URL.to_string())));
        let row = "id-project";
        let before = self.shown_signature_now(row);
        let covered = |state: &mut State, sent: &mut Sent| -> Result<bool> {
            let now = std::time::Instant::now();
            state.report_shown(now);
            state.report_shown(now + std::time::Duration::from_millis(600));
            let mut last = None;
            while let Ok(req) = sent.try_recv() {
                if let OutgoingReq::FeShown(req) = req {
                    last = Some(req);
                }
            }
            Ok(last.and_then(|r| r.row).ok_or_else(|| anyhow::anyhow!("nothing was reported"))?.covered)
        };
        let was_ephemeral = std::mem::replace(&mut self.ephemeral, false);
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(self.shown_signature_now(row) != before, "the signature does not follow the page");
        anyhow::ensure!(covered(self, &mut sent)?, "the preview was reported as seen under the page");
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(!covered(self, &mut sent)?, "the preview was reported covered after the cut back");
        self.ephemeral = was_ephemeral;
        Ok(())
    }

    /// A key that reaches the window natively while the page shows is the page's, not any pane's: the keys go back to it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_native_key_under_the_home_base_goes_back_to_the_page(&mut self) -> Result<()> {
        let (_sent, made) = self.home_fixture(None);
        self.home_event(home::Event::Granted(Ok(URL.to_string())));
        anyhow::ensure!(!self.home_native_key(false), "a key was taken with the page hidden");
        self.home_event(home::Event::Toggle);
        let probe = made.borrow()[0].probe.clone();
        let before = probe.calls().len();
        anyhow::ensure!(self.home_native_key(false) && self.home.shown(), "the key was not taken under the page");
        anyhow::ensure!(probe.calls()[before..] == [Call::FocusView], "the keys did not go back to the page: {:?}", probe.calls());
        // The home key is not the page's: it passes the guard, and its binding brings the window back.
        let chord = crate::ui::input::keybindings::Modifiers { ctrl: true, ..Default::default() };
        let key = winit::keyboard::Key::Character("h".into());
        anyhow::ensure!(self.is_home_key(&key, None, chord), "the home key was not recognized");
        anyhow::ensure!(!self.is_home_key(&winit::keyboard::Key::Character("j".into()), None, chord), "another key was taken for the home key");
        anyhow::ensure!(!self.home_native_key(true) && self.home.shown(), "the home key did not pass the guard");
        self.home_event(home::Event::Toggle);
        Ok(())
    }

    /// Where no view can be made at all the hello asks for no grant, and the press asks the hub for the page as it is
    /// opened in the browser, with no grant first, and says why. A press with no page set says how to set one, one
    /// while the hub is down says so and asks for nothing, and a declared hub this window does not dial is named.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn where_no_view_can_be_made_the_press_asks_the_browser_and_nothing_before(&mut self) -> Result<()> {
        let (mut sent, made) = self.home_fixture_with(home_drive::ViewHolder::recording_where_none_can_be_made("no view anywhere"));
        self.ask_home_grant(&HUB.to_string());
        anyhow::ensure!(sent.try_recv().is_err() && made.borrow().is_empty(), "the hello asked for a grant no view can use");
        self.home_event(home::Event::Toggle);
        let asked = sent.try_recv().map_err(|_| anyhow::anyhow!("the press asked for no page"))?;
        anyhow::ensure!(
            matches!(&asked, OutgoingReq::DocsOpen { path, direct: sot_protocol::ReplyScope::All, shared: true, slot: sot_protocol::PageSlot::None, .. } if path == PAGE),
            "the ask was {asked:?}"
        );
        anyhow::ensure!(
            self.status.text().contains("opening it in the browser") && self.status.text().contains("no view anywhere") && !self.home.shown(),
            "the words: {:?}",
            self.status.text()
        );
        self.hosts.host_connected.insert(HUB.to_string(), false);
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(
            sent.try_recv().is_err() && self.status.text().contains("not connected"),
            "a press while the hub is down queued a page or said nothing: {:?}",
            self.status.text()
        );
        self.hosts.host_connected.insert(HUB.to_string(), true);
        let held = std::mem::replace(&mut self.monitor, crate::ui::drawer::monitor::MonitorPane::new(Some("elsewhere-hub".into())));
        self.home_event(home::Event::Toggle);
        self.monitor = held;
        anyhow::ensure!(
            sent.try_recv().is_err() && self.status.text().contains("elsewhere-hub") && self.status.text().contains("not connected"),
            "a declared hub this window does not dial: {:?}",
            self.status.text()
        );
        let page = self.settings.home_page.take();
        self.home_event(home::Event::Toggle);
        self.settings.home_page = page;
        anyhow::ensure!(sent.try_recv().is_err() && self.status.text() == home::NO_PAGE, "no page set: {:?}", self.status.text());
        Ok(())
    }

    /// A hub whose daemon keeps no page place (its hello did not say so) is asked for no grant at its hello, which would
    /// spend one of the window's eight at each reconnect, and the press asks it for the page as it is opened in the
    /// browser and says why; the same hub after a hello that says so is asked for the home slot.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_hub_that_keeps_no_page_place_is_asked_nothing_and_the_press_takes_the_browser(&mut self) -> Result<()> {
        let (mut sent, made) = self.home_fixture(None);
        self.note_page_slots(&HUB.to_string(), false);
        self.ask_home_grant(&HUB.to_string());
        anyhow::ensure!(sent.try_recv().is_err() && made.borrow().is_empty(), "an older daemon's hello asked for a grant");
        self.home_event(home::Event::Toggle);
        let asked = sent.try_recv().map_err(|_| anyhow::anyhow!("the press asked for no page"))?;
        anyhow::ensure!(
            matches!(&asked, OutgoingReq::DocsOpen { slot: sot_protocol::PageSlot::None, .. }),
            "the press asked for {asked:?}"
        );
        anyhow::ensure!(
            self.status.text().contains("opening it in the browser") && self.status.text().contains("older") && !self.home.shown(),
            "the words: {:?}",
            self.status.text()
        );
        self.note_page_slots(&HUB.to_string(), true);
        self.ask_home_grant(&HUB.to_string());
        let asked = sent.try_recv().map_err(|_| anyhow::anyhow!("a daemon that keeps places was asked nothing"))?;
        anyhow::ensure!(matches!(&asked, OutgoingReq::DocsOpen { slot: sot_protocol::PageSlot::HomeBase, .. }), "the ask was {asked:?}");
        Ok(())
    }

    /// Only the declared hub is asked, at its hello; a declared hub this window does not dial leaves every computer
    /// unasked. A press before the hub has answered says so, and one with no page set says how to set it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn only_the_declared_hub_is_asked_for_the_home_page(&mut self) -> Result<()> {
        let (mut sent, _made) = self.home_fixture(None);
        let held = std::mem::replace(&mut self.monitor, crate::ui::drawer::monitor::MonitorPane::new(Some("elsewhere-hub".into())));
        self.ask_home_grant(&HUB.to_string());
        let asked_elsewhere = sent.try_recv().is_ok();
        self.monitor = crate::ui::drawer::monitor::MonitorPane::new(Some(HUB.to_string()));
        self.ask_home_grant(&"<elsewhere>".to_string());
        let asked_other = sent.try_recv().is_ok();
        self.ask_home_grant(&HUB.to_string());
        let asked_hub = sent.try_recv().is_ok();
        self.monitor = held;
        anyhow::ensure!(!asked_elsewhere, "a computer was asked while the declared hub is not dialed");
        anyhow::ensure!(!asked_other && asked_hub, "the declared hub's hello alone asks (other {asked_other}, hub {asked_hub})");
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(self.status.text().contains("has not granted it yet") && !self.home.shown(), "a press before the grant: {:?}", self.status.text());
        let page = self.settings.home_page.take();
        self.home_event(home::Event::Toggle);
        self.settings.home_page = page;
        anyhow::ensure!(self.status.text() == home::NO_PAGE, "no page set: {:?}", self.status.text());
        Ok(())
    }

    /// An address the page asks to leave for is passed on while the page shows and dropped while it does not, through the
    /// frame's own drain.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn an_address_outside_the_page_is_passed_on_only_while_the_page_shows(&mut self) -> Result<()> {
        let (_sent, made) = self.home_fixture(None);
        self.home_event(home::Event::Granted(Ok(URL.to_string())));
        let events = made.borrow()[0].events.clone();
        let outside = || sot_webview::Event::Outside("https://example.org/a".into());
        events.push(outside());
        anyhow::ensure!(self.drain_home_view().is_empty(), "a hidden page's address was passed on");
        self.home_event(home::Event::Toggle);
        events.push(outside());
        anyhow::ensure!(self.drain_home_view() == ["https://example.org/a"], "a shown page's address was not passed on");
        self.home_event(home::Event::Toggle);
        Ok(())
    }

    /// A click into the home page, which has the keys while it shows, is nothing to the window: the page stays, the view is told
    /// nothing, and the pane that has the focus under it keeps it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_click_into_the_home_page_moves_no_focus(&mut self) -> Result<()> {
        let (_sent, made) = self.home_fixture(None);
        self.set_focus(PaneFocus::NavTree);
        self.home_event(home::Event::Granted(Ok(URL.to_string())));
        self.home_event(home::Event::Toggle);
        let (events, probe) = (made.borrow()[0].events.clone(), made.borrow()[0].probe.clone());
        let before = probe.calls();
        events.push(sot_webview::Event::TookKeys);
        anyhow::ensure!(self.drain_home_view().is_empty() && self.home.shown(), "the click ended the home page");
        anyhow::ensure!(probe.calls() == before, "the click told the view something: {:?}", probe.calls());
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::NavTree, "the click moved the focus to {:?}", self.focus_prompts.focus());
        self.home_event(home::Event::Toggle);
        Ok(())
    }

    /// On Linux under X11 with the helper built beside this program's target folder, the home base runs through the real
    /// helper: a press starts it and loads the granted page, the cut hides it, the view's end (the helper killed) is told and
    /// the next press starts another, and dropping the view ends the helper. Skipped, saying so, where no helper is built, unless `WEBVIEW_HELPER_REQUIRED` is set, which the hosted job sets after it builds the helper: then a missing helper fails it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_home_page_shows_through_the_helper_under_x11(&mut self) -> Result<()> {
        #[cfg(target_os = "linux")]
        return self.home_page_through_the_helper();
        #[cfg(not(target_os = "linux"))]
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn home_page_through_the_helper(&mut self) -> Result<()> {
        use std::io::{Read, Write};
        // A link a killed run left beside this program goes first; the helper built before the test is in the profile's
        // folder, the nearest above this program that holds it, wherever Cargo puts the program itself.
        let exe = std::env::current_exe()?;
        let beside = exe.with_file_name("sot-webview");
        let _ = std::fs::remove_file(&beside);
        let built = exe.ancestors().skip(1).map(|dir| dir.join("sot-webview")).find(|p| p.is_file());
        let Some(built) = built else {
            anyhow::ensure!(std::env::var_os("WEBVIEW_HELPER_REQUIRED").is_none(), "no sot-webview is built beside this test's target folder, and one is required");
            println!("SKIPPED: no sot-webview is built beside this test's target folder");
            return Ok(());
        };
        std::os::unix::fs::symlink(&built, &beside)?;
        let result = (|| {
            // a page server: every request is kept, every answer is a small page
            let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
            let port = listener.local_addr()?.port();
            let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let counted = asked.clone();
            std::thread::spawn(move || {
                for mut stream in listener.incoming().flatten() {
                    let mut head = [0u8; 2048];
                    let _ = stream.read(&mut head);
                    counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let body = "<!doctype html><title>home</title><body style=\"background:#0a0\">home";
                    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                }
            });
            let helpers = || -> Vec<u32> {
                let me = std::process::id();
                let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
                dir.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok())
                    .filter(|pid| {
                        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
                        let after = stat.rsplit_once(") ").map(|(_, rest)| rest.to_string()).unwrap_or_default();
                        stat.contains("(sot-webview)") && after.split(' ').nth(1).and_then(|p| p.parse::<u32>().ok()) == Some(me)
                    })
                    .collect()
            };
            let wait = |what: &str, done: &mut dyn FnMut(&mut Self) -> bool, this: &mut Self| -> Result<()> {
                let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
                while !done(this) {
                    anyhow::ensure!(std::time::Instant::now() < end, "{what} did not come in 30 s");
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    this.redraw()?;
                }
                Ok(())
            };

            let (_sent, _made) = self.home_fixture(None);
            self.home_view = home_drive::ViewHolder::of_window(&self.window, &self.wake);
            anyhow::ensure!(self.home_view.unavailable().is_none(), "the helper beside the program was not found: {:?}", self.home_view.unavailable());
            self.home_event(home::Event::Granted(Ok(format!("http://127.0.0.1:{port}/nonce/index.html"))));
            anyhow::ensure!(helpers().len() == 1, "the grant did not start one helper: {:?}", helpers());
            self.home_event(home::Event::Toggle);
            anyhow::ensure!(self.home.shown(), "the press did not show the page: {:?}", self.status.text());
            wait("the page's request", &mut |_| asked.load(std::sync::atomic::Ordering::SeqCst) > 0, self)?;
            self.home_event(home::Event::Toggle);
            anyhow::ensure!(!self.home.shown(), "the second press did not cut in");
            self.home_event(home::Event::Toggle);
            anyhow::ensure!(self.home.shown(), "the third press did not show the page again");

            // the helper killed while the page shows: the end is told at the next frame, with its words, and cuts in; the
            // press after it starts another helper
            let first = helpers()[0];
            #[allow(clippy::disallowed_methods, reason = "the fixture ends the helper it started, by its pid, as a crash would")]
            std::process::Command::new("kill").args(["-9", &first.to_string()]).status()?;
            wait("the view's end", &mut |s| !s.home.shown() && s.status.text().contains("ended"), self)?;
            self.home_event(home::Event::Toggle);
            anyhow::ensure!(self.home.shown(), "the press after the end built no view: {:?}", self.status.text());
            anyhow::ensure!(helpers().len() == 1 && helpers()[0] != first, "a second helper was not started: {:?}", helpers());
            self.home_event(home::Event::Toggle);
            self.home_view = home_drive::ViewHolder::recording(None).0;
            anyhow::ensure!(helpers().is_empty(), "a helper outlived its view: {:?}", helpers());
            println!("home-base through the helper=true");
            Ok(())
        })();
        let _ = std::fs::remove_file(&beside);
        result
    }
}
