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
        let (tx, mut sent) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(HUB.to_string(), tx)];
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
        let (view, made) = home_drive::HomeView::recording(unavailable);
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
            matches!(&asked, OutgoingReq::DocsOpen { path, direct: sot_protocol::ReplyScope::All, shared: true, slot: sot_protocol::PageSlot::HomeBase } if path == PAGE),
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
        self.home_event(home::Event::Toggle);
        anyhow::ensure!(self.home.shown() && probe.calls()[1..] == [Call::Show, Call::FocusView], "the press: {:?}", probe.calls());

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
            matches!(&asked, OutgoingReq::DocsOpen { path, direct: sot_protocol::ReplyScope::All, shared: true, slot: sot_protocol::PageSlot::None } if path == PAGE),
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
            .send((HUB.to_string(), IncomingEvt::DocsSlotOpened { slot: sot_protocol::PageSlot::HomeBase, result: Ok(moved.into()) }))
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
    /// back fires nothing, where a mark left standing would fire at the first frame after it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_cut_back_drops_an_unfired_read_mark(&mut self) -> Result<()> {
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
        anyhow::ensure!(!self.home_native_key(), "a key was taken with the page hidden");
        self.home_event(home::Event::Toggle);
        let probe = made.borrow()[0].probe.clone();
        let before = probe.calls().len();
        anyhow::ensure!(self.home_native_key() && self.home.shown(), "the key was not taken under the page");
        anyhow::ensure!(probe.calls()[before..] == [Call::FocusView], "the keys did not go back to the page: {:?}", probe.calls());
        self.home_event(home::Event::Toggle);
        Ok(())
    }
}
