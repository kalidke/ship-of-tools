//! The preview's web page's State fixtures: the ask for its grant, the reply and what the pane decides, driven on a native
//! State (a `State` exists only inside a native window; they run in the window_minimized target's fixtures child,
//! `ui/app/native_children.rs`).

use super::*;
use crate::ui::home_drive::{recorder::Call, ViewHolder};
use sot_protocol::ops::{FileView, ShownPreview};
use crate::ui::preview::web::PaneWeb;
use crate::ui::preview::web_drive::{pane_page_bounds, PaneView};

const HUB: &str = crate::ui::home_drive::native_fixture::HUB;
const URL: &str = "http://127.0.0.1:1236/nonce/a.html";
/// The fixture's first row, whose project root the window knows.
const FILE: &str = "/projects/project/site/a.html";

type Sent = tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>;
type Made = std::rc::Rc<std::cell::RefCell<Vec<crate::ui::home_drive::Made>>>;

/// The daemon's answer for a page whose file stands as it did at every other answer.
fn granted(url: &str) -> Result<sot_protocol::DocsOpenRes, String> {
    changed(url, "as it was")
}

fn changed(url: &str, stands: &str) -> Result<sot_protocol::DocsOpenRes, String> {
    Ok(sot_protocol::DocsOpenRes { url: url.into(), stands: Some(stands.into()) })
}

/// The `docs.open` asks sent since the last call, in order; the window's other requests are not the glue's.
fn docs_asks(sent: &mut Sent) -> Vec<OutgoingReq> {
    std::iter::from_fn(|| sent.try_recv().ok()).filter(|req| matches!(req, OutgoingReq::DocsOpen { .. })).collect()
}

impl State {
    /// The window as a hub with two listed sessions, the first selected, an html file installed in its preview, a pane
    /// page owner of the given kind and a recording view for the page.
    pub(in crate::ui) fn pane_web_fixture(&mut self, available: bool) -> (Sent, Made) {
        let (sent, _made) = self.home_fixture(None);
        let (page, made) = PaneView::recording();
        (self.pane_page, self.pane_web) = (page, PaneWeb::new(available));
        self.preview_source.install("text/html".into(), b"<p>a".to_vec(), Some("files:site/a.html".into()), None, None);
        // the keys are the window's until a fixture focuses the preview (`follow_focus`), so the calls it counts are the page's own
        self.focus_prompts.set_focus(PaneFocus::NavTree);
        (sent, made)
    }

    /// The page asked for, granted and drawn once: the view stands and has been placed.
    pub(in crate::ui) fn pane_page_shown(&mut self) -> Result<(Sent, Made, home_drive::recorder::Probe)> {
        let (mut sent, made) = self.pane_web_fixture(true);
        self.sync_pane_web();
        let _ = docs_asks(&mut sent);
        self.on_pane_opened(HUB.to_string(), granted(URL));
        let probe = made.borrow().first().map(|m| m.probe.clone()).ok_or_else(|| anyhow::anyhow!("the grant built no view"))?;
        self.redraw()?;
        Ok((sent, made, probe))
    }

    /// The preview's rectangle in physical pixels, as the frame computes it from the chrome's cells.
    fn preview_rect_px(&self) -> ScreenRect {
        let (cells, c) = (self.pane_rects.preview, &self.canvas);
        ScreenRect {
            x: c.origin_x() + cells.x as f32 * c.cell_w(),
            y: c.origin_y() + cells.y as f32 * c.cell_h(),
            w: cells.width as f32 * c.cell_w(),
            h: cells.height as f32 * c.cell_h(),
        }
    }

    /// A new html file asks the `preview` slot's grant of its row's computer, with no reply scope and no shared right, once;
    /// the grant makes the pane decide on the page; another row's pane decides on none; a computer whose daemon keeps no page
    /// place is asked nothing.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_new_html_file_asks_the_preview_grant_on_its_rows_host(&mut self) -> Result<()> {
        let (mut sent, _made) = self.pane_web_fixture(true);
        self.sync_pane_web();
        self.sync_pane_web();
        let asked = docs_asks(&mut sent);
        anyhow::ensure!(
            matches!(asked.as_slice(), [OutgoingReq::DocsOpen { path, direct: sot_protocol::ReplyScope::None, shared: false, slot: sot_protocol::PageSlot::Preview, keeps }] if path == FILE && keeps.is_empty()),
            "the asks were {asked:?}: one was due, for the file, with no scope and no shared right"
        );
        anyhow::ensure!(
            !self.preview_shows().md && !self.preview_shows().web && self.preview_shows().coming,
            "the pane held the file's text or the page before the grant: {:?}",
            self.preview_shows()
        );
        self.on_pane_opened(HUB.to_string(), granted(URL));
        anyhow::ensure!(self.preview_shows().web && !self.preview_shows().md, "the grant did not make the pane decide on the page");
        self.switch_to_workspace(HUB.to_string(), Some("other".into()), None, false);
        self.sync_pane_web();
        anyhow::ensure!(!self.preview_shows().web && docs_asks(&mut sent).is_empty(), "another row's pane decided on the page");
        self.preview_source.install("text/html".into(), b"<p>a".to_vec(), Some("files:site/a.html".into()), None, None);
        self.sync_pane_web();
        let asked = docs_asks(&mut sent);
        anyhow::ensure!(
            matches!(asked.as_slice(), [OutgoingReq::DocsOpen { path, slot: sot_protocol::PageSlot::Preview, .. }] if path == "/projects/other/site/a.html"),
            "the other row asked {asked:?}"
        );

        self.note_page_slots(&HUB.to_string(), false);
        self.preview_source.install("text/html".into(), b"<p>b".to_vec(), Some("files:site/b.html".into()), None, None);
        self.sync_pane_web();
        anyhow::ensure!(docs_asks(&mut sent).is_empty(), "a daemon that keeps no page place was asked for a grant");
        Ok(())
    }

    /// A refused page leaves the text, with the refusal's words in the preview's box; a file that is not html asks nothing;
    /// with no view available nothing is asked and the text shows.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_refused_page_falls_back_to_the_text_preview_with_its_words(&mut self) -> Result<()> {
        let (mut sent, _made) = self.pane_web_fixture(true);
        self.sync_pane_web();
        let _ = docs_asks(&mut sent);
        self.on_pane_opened(HUB.to_string(), Err("root_relative_links".into()));
        anyhow::ensure!(
            self.preview_shows().md && !self.preview_shows().web && self.preview_notice.text() == Some("root_relative_links"),
            "a refused page did not leave the text with its words: {:?}",
            self.preview_notice.text()
        );
        self.sync_pane_web();
        anyhow::ensure!(docs_asks(&mut sent).is_empty(), "a refused page was asked for again at the next frame");

        self.preview_source.install("text/plain".into(), b"a".to_vec(), Some("files:site/a.txt".into()), None, None);
        self.sync_pane_web();
        anyhow::ensure!(docs_asks(&mut sent).is_empty(), "a text file asked for a page");
        Ok(())
    }

    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn no_view_keeps_todays_text_preview_in_the_window(&mut self) -> Result<()> {
        let (mut sent, made) = self.pane_web_fixture(false);
        self.sync_pane_web();
        anyhow::ensure!(docs_asks(&mut sent).is_empty(), "an html file asked for a grant where no view can be made");
        anyhow::ensure!(self.preview_shows().md && !self.preview_shows().web, "the text did not show");
        anyhow::ensure!(made.borrow().is_empty(), "a view was made");
        Ok(())
    }

    /// The step 2 done test. An `.html` file in the preview shows its page in the pane's rectangle (the view built
    /// hidden at the grant, then placed and shown by the frame); the close dialog and a help box over the preview hide it
    /// and their end shows it again; a change of the file loads it again; a cut back to the home base hides it first and the cut in shows it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn html_preview_shows_live(&mut self) -> Result<()> {
        let (_sent, _made, probe) = self.pane_page_shown()?;
        let want = pane_page_bounds(true, self.preview_rect_px(), false, None).ok_or_else(|| anyhow::anyhow!("the preview has no rectangle"))?;
        anyhow::ensure!(
            probe.calls()[1..] == [Call::SetBounds(want), Call::Show],
            "the page was not shown in the pane's rectangle {want:?}: {:?}",
            probe.calls()
        );
        // the close dialog hides it through the frame, and its end shows it again
        anyhow::ensure!(self.focus_prompts.ask_quit(true), "no close dialog");
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::Hide), "the close dialog did not hide the page: {:?}", probe.calls());
        self.focus_prompts.cancel();
        self.redraw()?;
        anyhow::ensure!(probe.calls().ends_with(&[Call::Hide, Call::Show]), "the page did not return: {:?}", probe.calls());
        // a help box over the preview hides it, and one over another pane does not. The peek's own box needs 27 rows, which
        // this fixture's window (640 by 480) has no pane for, so the box's rectangle is handed to the frame's placement.
        let preview = self.preview_rect_px();
        self.place_pane_page(true, preview, false, Some(preview));
        anyhow::ensure!(probe.calls().last() == Some(&Call::Hide), "a help box over the preview did not hide the page: {:?}", probe.calls());
        self.place_pane_page(true, preview, false, Some(ScreenRect { x: 0.0, y: 0.0, w: preview.x - 1.0, h: 100.0 }));
        anyhow::ensure!(probe.calls().ends_with(&[Call::Hide, Call::Show]), "a help box over another pane hid the page: {:?}", probe.calls());
        // a change of the file loads the page again
        self.preview_source.install("text/html".into(), b"<p>changed".to_vec(), Some("files:site/a.html".into()), None, None);
        self.redraw()?;
        self.on_pane_opened(HUB.to_string(), changed(URL, "changed"));
        anyhow::ensure!(probe.calls().last() == Some(&Call::Navigate(URL.into())), "the change did not reload the page: {:?}", probe.calls());
        // a cut back hides it before the full view shows
        self.the_cut_back_hides_the_page_first(&probe, want)?;
        println!("html-preview shows_live=true");
        Ok(())
    }

    /// The press that brings the home base back hides the page in the preview first (a view above the full view stays above
    /// it where child views stack by their making), and the cut in shows it again.
    fn the_cut_back_hides_the_page_first(&mut self, probe: &home_drive::recorder::Probe, want: sot_webview::Bounds) -> Result<()> {
        let (home, home_made) = ViewHolder::recording(None);
        self.home_view = home;
        self.home_event(home::Event::Granted(Ok("http://127.0.0.1:1236/nonce/index.html".into())));
        self.home_event(home::Event::Toggle);
        let home_probe = home_made.borrow().first().map(|m| m.probe.clone()).ok_or_else(|| anyhow::anyhow!("the home page built no view"))?;
        let (hidden, shown) = (probe.stamp_of(&Call::Hide), home_probe.stamp_of(&Call::Show));
        anyhow::ensure!(hidden.is_some() && hidden < shown, "the page did not hide before the home base showed: {hidden:?} {shown:?}");
        self.home_event(home::Event::Toggle);
        self.redraw()?;
        anyhow::ensure!(probe.calls().ends_with(&[Call::Hide, Call::Show]), "the cut in did not show the page again: {:?}", probe.calls());
        Ok(())
    }

    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_pane_page_hides_before_the_home_base_shows(&mut self) -> Result<()> {
        let (_sent, _made, probe) = self.pane_page_shown()?;
        let want = pane_page_bounds(true, self.preview_rect_px(), false, None).ok_or_else(|| anyhow::anyhow!("the preview has no rectangle"))?;
        self.the_cut_back_hides_the_page_first(&probe, want)
    }

    /// Sessions with a page each: the switch hides the page of the one left in its own view, quiet, and the return shows it in the first
    /// frame, with nothing loaded and no text of the file, and asks the daemon once whether the file stands as it did. Where it does not
    /// the view is emptied before the page loads again.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_return_to_a_page_shows_it_as_it_was_left(&mut self) -> Result<()> {
        let (mut sent, made, probe) = self.pane_page_shown()?;
        let _ = docs_asks(&mut sent);
        self.switch_to_workspace(HUB.to_string(), Some("other".into()), None, false);
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::Hide) && made.borrow()[0].quiet, "the switch did not hide the page, quiet: {:?}", probe.calls());
        self.preview_source.install("text/html".into(), b"<p>b".to_vec(), Some("files:site/b.html".into()), None, None);
        self.redraw()?;
        anyhow::ensure!(
            matches!(docs_asks(&mut sent).as_slice(), [OutgoingReq::DocsOpen { keeps, .. }] if *keeps == ["nonce"]),
            "the ask for the other session's page did not name the one kept"
        );
        let (second, moved) = ("http://127.0.0.1:1236/second/b.html", sot_webview::Bounds { x: 7, y: 8, width: 90, height: 60 });
        self.on_pane_opened(HUB.to_string(), granted(second));
        self.redraw()?;
        anyhow::ensure!(made.borrow().len() == 2 && made.borrow()[1].url == second && self.preview_shows().web, "the other session's page has no view of its own");
        self.pane_page.pane_is(Some(moved));
        anyhow::ensure!(probe.calls().last() == Some(&Call::Hide), "a page behind the shown one was laid out anew: {:?}", probe.calls());
        made.borrow()[0].events.push(sot_webview::Event::Chord(0));
        self.drain_pane_view();
        anyhow::ensure!(self.pane_page.told.is_empty(), "a chord of a page that is not shown was kept to run");

        let before = probe.calls().len();
        self.switch_to_workspace(HUB.to_string(), Some("project".into()), None, false);
        self.redraw()?;
        let shows = self.preview_shows();
        anyhow::ensure!(shows.web && !shows.md && !shows.coming && self.shown_seen_is_a_page_now(), "the first frame of the return did not hold the page: {shows:?}");
        anyhow::ensure!(docs_asks(&mut sent).len() == 1, "the return did not ask the daemon once");
        self.on_pane_opened(HUB.to_string(), granted(URL));
        self.redraw()?;
        let calls = probe.calls().split_off(before);
        anyhow::ensure!(calls == [Call::Show], "the return did more than show the page: {calls:?}");
        let other = made.borrow()[1].probe.clone();
        anyhow::ensure!(other.stamp_of(&Call::Hide) < probe.stamp_of(&Call::Show) && other.stamp_of(&Call::Show) < other.stamp_of(&Call::Hide), "the other page was not hidden before this one showed: {:?}", other.calls());
        anyhow::ensure!(made.borrow().len() == 2, "a view was built for a page kept");

        // the file changed while its session was off screen
        self.switch_to_workspace(HUB.to_string(), Some("other".into()), None, false);
        self.redraw()?;
        self.switch_to_workspace(HUB.to_string(), Some("project".into()), None, false);
        self.redraw()?;
        self.on_pane_opened(HUB.to_string(), changed(URL, "changed"));
        self.redraw()?;
        let blank = Call::Navigate(sot_webview::BLANK.into());
        anyhow::ensure!(
            probe.calls().ends_with(&[Call::Show, Call::Hide, blank, Call::Navigate(URL.into()), Call::Show]),
            "the changed page was not emptied and loaded again: {:?}",
            probe.calls()
        );
        // a session closed ends its page
        self.forget_destroyed_row_views(&HUB.to_string(), "other");
        anyhow::ensure!(made.borrow()[1].probe.calls().last() == Some(&Call::Ended), "the page of a closed session stands: {:?}", made.borrow()[1].probe.calls());

        // a refused page leaves the text, with no wait
        self.pane_web_event(crate::ui::preview::web::Event::Reconnected(HUB.to_string()));
        self.on_pane_opened(HUB.to_string(), Err("root_relative_links".into()));
        anyhow::ensure!(self.preview_shows().md && !self.preview_shows().coming, "a refused page did not leave the text");
        Ok(())
    }

    /// A page the tree's cursor comes to from another file loads again, though the window keeps it; one a session has the window show does not.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_page_opened_in_the_tree_loads_again(&mut self) -> Result<()> {
        let (mut sent, _made, probe) = self.pane_page_shown()?;
        let shown = |s: &mut Self, node: &str, by_hand: bool| -> Result<()> {
            let generation = s.next_preview_gen();
            if by_hand {
                s.preview_requests.is_opening();
            }
            let (workspace_id, mime) = (s.selected.workspace_id().clone(), if node.ends_with("html") { "text/html" } else { "text/plain" });
            s.on_preview(HUB.to_string(), Some(node.into()), workspace_id, mime.into(), b"<p>a".to_vec(), None, generation);
            s.redraw()?;
            s.on_pane_opened(HUB.to_string(), granted(URL));
            s.redraw()
        };
        let _ = docs_asks(&mut sent);
        let loads = || probe.calls().iter().filter(|c| **c == Call::Navigate(URL.into())).count();
        for (by_hand, loaded) in [(false, 0), (true, 1), (false, 1)] {
            shown(self, "files:site/notes.txt", true)?;
            anyhow::ensure!(probe.calls().last() == Some(&Call::Hide), "the page was not hidden behind the text: {:?}", probe.calls());
            shown(self, "files:site/a.html", by_hand)?;
            anyhow::ensure!(loads() == loaded && self.preview_shows().web, "by hand {by_hand}: the page was loaded again {} times", loads());
        }
        Ok(())
    }

    /// A page whose ask is never answered (a daemon that answers pings and nothing else) does not leave its file blank for
    /// longer than the bound: the frame that draws the file's text is asked for, for the first file and for a second one
    /// that waits behind the unanswered ask, and the late answers still bring the pages.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_page_never_granted_shows_its_text_after_the_bound(&mut self) -> Result<()> {
        let (mut sent, _made) = self.pane_web_fixture(true);
        let bound = std::time::Duration::from_millis(600);
        self.pane_web.set_bound(bound);
        let wait_it_out = |s: &mut Self| -> Result<()> {
            // the idle loop sleeps to the earliest instant a part owes a frame at, which is this one or an earlier one
            let due = s.pane_web.due().ok_or_else(|| anyhow::anyhow!("the wait has no end owed"))?;
            let owed = crate::ui::app::owed_frame_due(s).ok_or_else(|| anyhow::anyhow!("no frame is owed, so an idle window would never draw the text"))?;
            anyhow::ensure!(owed <= due && due <= std::time::Instant::now() + bound, "the frame is owed later than the bound");
            std::thread::sleep(due.saturating_duration_since(std::time::Instant::now()) + std::time::Duration::from_millis(30));
            s.redraw()
        };
        self.sync_pane_web();
        self.redraw()?;
        anyhow::ensure!(docs_asks(&mut sent).len() == 1, "the file's page was not asked once");
        anyhow::ensure!(self.preview_shows().coming && !self.preview_shows().md, "inside the bound the pane held the text: {:?}", self.preview_shows());
        wait_it_out(self)?;
        anyhow::ensure!(
            self.preview_shows().md && !self.preview_shows().coming && !self.preview_shows().web,
            "the bound passed with no answer and the text did not come back: {:?}",
            self.preview_shows()
        );
        anyhow::ensure!(self.pane_web.due().is_none(), "a frame is still owed once the wait is over");
        // a second page file, wanted while the first ask is still out: no ask is sent for it, and it has its own bound
        self.preview_source.install("text/html".into(), b"<p>b".to_vec(), Some("files:site/b.html".into()), None, None);
        self.redraw()?;
        anyhow::ensure!(docs_asks(&mut sent).is_empty(), "a second ask left while the first was out");
        anyhow::ensure!(self.preview_shows().coming && !self.preview_shows().md, "the second file did not wait afresh: {:?}", self.preview_shows());
        wait_it_out(self)?;
        anyhow::ensure!(self.preview_shows().md && !self.preview_shows().coming, "the second file's text did not come back after its bound");
        // the first ask's late answer is for a file left: the one wanted is asked, and its grant brings the page
        self.on_pane_opened(HUB.to_string(), granted(URL));
        self.redraw()?;
        anyhow::ensure!(docs_asks(&mut sent).len() == 1, "the file now wanted was not asked when the late answer came");
        self.on_pane_opened(HUB.to_string(), granted(URL));
        self.redraw()?;
        anyhow::ensure!(self.preview_shows().web && !self.preview_shows().md, "the late grant did not bring the page: {:?}", self.preview_shows());
        Ok(())
    }

    /// A page file the daemon refused keeps showing its text while the changed file's page is asked again, in every frame
    /// of three changes; only a grant replaces the text.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_refused_page_that_changes_keeps_its_text_in_every_frame(&mut self) -> Result<()> {
        let (mut sent, _made) = self.pane_web_fixture(true);
        self.sync_pane_web();
        self.redraw()?;
        let _ = docs_asks(&mut sent);
        self.on_pane_opened(HUB.to_string(), Err("root_relative_links".into()));
        self.redraw()?;
        anyhow::ensure!(self.preview_shows().md && !self.preview_shows().coming, "a refused page did not leave the text");
        let mut asks = 0;
        for change in 0..3 {
            self.preview_source.install("text/html".into(), format!("<p>a{change}").into_bytes(), Some("files:site/a.html".into()), None, None);
            for frame in 0..2 {
                self.redraw()?;
                let shows = self.preview_shows();
                anyhow::ensure!(shows.md && !shows.web && !shows.coming, "change {change}, frame {frame}: the text was not drawn: {shows:?}");
            }
            asks += docs_asks(&mut sent).len();
        }
        anyhow::ensure!(asks == 1, "the changed file was asked {asks} times while its ask was in flight, not once");
        self.on_pane_opened(HUB.to_string(), granted(URL));
        self.redraw()?;
        anyhow::ensure!(self.preview_shows().web && !self.preview_shows().md, "the grant did not replace the text: {:?}", self.preview_shows());
        Ok(())
    }

    /// The home base hides the page and leaves it as it is, and the cut back shows it again with nothing loaded.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_pane_page_is_kept_under_the_home_base(&mut self) -> Result<()> {
        let (mut sent, made, probe) = self.pane_page_shown()?;
        let _ = docs_asks(&mut sent);
        let (home, _home_made) = ViewHolder::recording(None);
        self.home_view = home;
        self.home_event(home::Event::Granted(Ok("http://127.0.0.1:1236/nonce/index.html".into())));
        self.home_event(home::Event::Toggle);
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::Hide), "the home base did not leave the page hidden as it was: {:?}", probe.calls());
        self.home_event(home::Event::Toggle);
        self.redraw()?;
        anyhow::ensure!(docs_asks(&mut sent).len() == 1, "the cut back did not ask how the file stands");
        self.on_pane_opened(HUB.to_string(), granted(URL));
        self.redraw()?;
        anyhow::ensure!(made.borrow().len() == 1 && probe.calls().ends_with(&[Call::Hide, Call::Show]) && self.preview_shows().web, "the cut back did not show the page as it was: {:?}", probe.calls());
        Ok(())
    }

    /// A reply of another computer is not the answer to this one's ask: the page is not shown, and the ask stays.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_reply_of_another_computer_is_dropped(&mut self) -> Result<()> {
        let (mut sent, made) = self.pane_web_fixture(true);
        self.sync_pane_web();
        let _ = docs_asks(&mut sent);
        self.on_pane_opened("far".to_string(), granted("http://127.0.0.1:1236/far/b.html"));
        anyhow::ensure!(made.borrow().is_empty() && !self.preview_shows().web, "another computer's reply built or showed a page");
        self.sync_pane_web();
        anyhow::ensure!(docs_asks(&mut sent).is_empty(), "the ask that was still in flight was asked again");
        self.on_pane_opened(HUB.to_string(), granted(URL));
        anyhow::ensure!(self.preview_shows().web && made.borrow().len() == 1, "the computer's own reply did not show the page");
        Ok(())
    }

    /// A link that ended loses what it was asked: nothing is asked of the computer until it is back, and then the file
    /// now wanted is asked, whatever was asked of the old connection.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_link_that_ended_loses_its_ask_and_the_return_asks_the_file_now_wanted(&mut self) -> Result<()> {
        let (mut sent, _made) = self.pane_web_fixture(true);
        self.sync_pane_web();
        anyhow::ensure!(docs_asks(&mut sent).len() == 1, "the file was not asked");
        self.on_disconnected(HUB.to_string(), "the link ended".into(), false);
        self.preview_source.install("text/html".into(), b"<p>c".to_vec(), Some("files:site/c.html".into()), None, None);
        self.sync_pane_web();
        anyhow::ensure!(docs_asks(&mut sent).is_empty(), "a computer whose link is down was asked");
        self.pane_web_event(crate::ui::preview::web::Event::Reconnected(HUB.to_string()));
        let asked = docs_asks(&mut sent);
        anyhow::ensure!(
            matches!(asked.as_slice(), [OutgoingReq::DocsOpen { path, .. }] if path == "/projects/project/site/c.html"),
            "the return asked {asked:?}"
        );
        Ok(())
    }

    /// What a page in the preview says to the window: a window key pressed inside it is kept for the frame's end, and its end
    /// leaves the text with the engine's words and no view; an address it would leave for opens nothing (the browser is only
    /// for `o`).
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_pane_view_tells_the_window_its_key_and_its_end(&mut self) -> Result<()> {
        let (_sent, made, probe) = self.pane_page_shown()?;
        let events = made.borrow()[0].events.clone();
        events.push(sot_webview::Event::Outside("https://example.org/".into()));
        events.push(sot_webview::Event::Chord(0));
        self.drain_pane_view();
        anyhow::ensure!(self.pane_page.told == [(0, false)] && !self.home.shown(), "the key was not kept for the frame's end: {:?}", self.pane_page.told);
        events.push(sot_webview::Event::Gone("the web process ended".into()));
        self.drain_pane_view();
        anyhow::ensure!(probe.calls().last() == Some(&Call::Ended), "a view that ended was kept: {:?}", probe.calls());
        anyhow::ensure!(
            !self.preview_shows().web && self.preview_notice.text() == Some("the web process ended"),
            "the end did not leave the text with its words"
        );
        Ok(())
    }

    /// The page's pane is focused and the page shown: the page has the keys; the focus moving to another pane gives them to
    /// the window, and back gives them to the page again.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn focus_onto_a_page_pane_gives_the_page_the_keys(&mut self) -> Result<()> {
        let (_sent, _made, probe) = self.pane_page_shown()?;
        self.focus_prompts.set_focus(PaneFocus::NavTree);
        self.redraw()?;
        anyhow::ensure!(!probe.calls().contains(&Call::FocusView), "the page took the keys with another pane focused: {:?}", probe.calls());
        self.focus_prompts.set_focus(PaneFocus::Preview);
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::FocusView), "the focus on the page's pane did not give the page the keys: {:?}", probe.calls());
        self.focus_prompts.set_focus(PaneFocus::NavTree);
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::FocusParent), "the focus leaving did not give the window the keys: {:?}", probe.calls());
        Ok(())
    }

    /// A person's click into the page gives it the keys, and the view tells the window (`TookKeys`): the focus moves to the
    /// preview pane at once, the help context with it, and the page is not given the keys a second time. A press on the window
    /// takes the keys back and the focus with them: to the pane the click took it from, and to the agent pane where the press
    /// is in it. The event from a view that is not shown changes nothing.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_click_into_the_page_moves_the_focus_to_its_pane_and_a_click_outside_moves_it_back(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<()> {
        let (_sent, made, probe) = self.pane_page_shown()?;
        self.set_focus(PaneFocus::NavTree);
        self.redraw()?;
        let given = || probe.calls().iter().filter(|c| **c == Call::FocusView).count();
        let before = given();
        // a second click, with the keys there already, changes nothing
        for click in 1..=2 {
            self.click_into_the_page(&made);
            anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview, "after click {click} into the page the focus is on {:?}", self.focus_prompts.focus());
            anyhow::ensure!(self.help_context().pane == crate::ui::input::help::Pane::Preview, "the help context did not follow click {click}");
            self.redraw()?;
        }
        anyhow::ensure!(given() == before, "the page, which took the keys itself, was given them again: {:?}", probe.calls());
        // a press on the navigation pane, which starts nothing of its own
        self.press_on(event_loop, self.pane_rects.nav);
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::NavTree, "a click outside left the focus on {:?}", self.focus_prompts.focus());
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::FocusParent) && given() == before, "a click outside did not give the window the keys: {:?}", probe.calls());
        // a press in the agent pane, which takes the focus at any press
        self.click_into_the_page(&made);
        self.redraw()?;
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview, "a later click into the page left the focus on {:?}", self.focus_prompts.focus());
        self.pane_rects.llm = self.pane_rects.repl; // this window's layout has no agent pane: the press finds one where the drawer is
        self.press_on(event_loop, self.pane_rects.llm);
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Llm, "a click in the agent pane left the focus on {:?}", self.focus_prompts.focus());
        // a view that is not shown tells nothing the window follows
        self.pane_page.place(None);
        self.click_into_the_page(&made);
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Llm, "a view that is not shown moved the focus to {:?}", self.focus_prompts.focus());
        // the press in the agent pane selected there: one elsewhere leaves the next fixture none
        self.press_on(event_loop, self.pane_rects.nav);
        Ok(())
    }

    /// What the view tells of a person's click into the page, heard as the frame hears it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    fn click_into_the_page(&mut self, made: &Made) {
        made.borrow()[0].events.push(sot_webview::Event::TookKeys);
        self.drain_pane_view();
    }

    /// A left click in the middle of `pane`, through the window's own handler.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    fn press_on(&mut self, event_loop: &winit::event_loop::ActiveEventLoop, pane: ratatui::layout::Rect) {
        let (x, y) = (pane.x as f32 + pane.width as f32 / 2.0, pane.y as f32 + pane.height as f32 / 2.0);
        self.pointer.moved_to((self.canvas.origin_x() + x * self.canvas.cell_w(), self.canvas.origin_y() + y * self.canvas.cell_h()));
        for state in [winit::event::ElementState::Pressed, winit::event::ElementState::Released] {
            crate::ui::input::mouse::mouse_input(self, event_loop, state, winit::event::MouseButton::Left);
        }
    }

    /// The page hidden and shown again after a click into it (another page shown in its place, the close question come and
    /// gone) leaves the record of the pane the click took the focus from: a press outside gives that pane the focus back.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_click_outside_gives_the_focus_back_after_the_page_was_hidden(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<()> {
        let (_sent, made, probe) = self.pane_page_shown()?;
        let hides = || probe.calls().iter().filter(|c| **c == Call::Hide).count();
        for hidden_by in ["the close question", "another page"] {
            self.set_focus(PaneFocus::NavTree);
            self.redraw()?;
            self.click_into_the_page(&made);
            self.redraw()?;
            let before = hides();
            if hidden_by == "another page" {
                self.preview_source.install("text/html".into(), b"<p>b".to_vec(), Some("files:site/b.html".into()), None, None);
                self.sync_pane_web();
                self.redraw()?;
                self.on_pane_opened(HUB.to_string(), granted(URL));
            } else {
                anyhow::ensure!(self.focus_prompts.ask_quit(true), "no close question");
                self.redraw()?;
                let _ = self.focus_prompts.cancel();
            }
            self.redraw()?;
            anyhow::ensure!(hides() > before && self.pane_page.shown(), "{hidden_by} did not hide the page and show one again: {:?}", probe.calls());
            anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview, "{hidden_by} moved the focus to {:?}", self.focus_prompts.focus());
            self.press_on(event_loop, self.pane_rects.nav);
            anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::NavTree, "after {hidden_by} a click outside left the focus on {:?}", self.focus_prompts.focus());
        }
        Ok(())
    }

    /// The pane a click into the page took the focus from is forgotten once the focus has moved away from the page, and it is
    /// given nothing where it is no longer drawn: a press on the navigation pane then leaves the focus on the preview.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_pane_a_click_left_is_forgotten_when_the_focus_moves_and_unused_when_not_drawn(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<()> {
        let (_sent, made, _probe) = self.pane_page_shown()?;
        self.set_focus(PaneFocus::NavTree);
        self.redraw()?;
        self.click_into_the_page(&made);
        self.redraw()?;
        for to in [PaneFocus::NavTree, PaneFocus::Preview] {
            self.set_focus(to);
            self.redraw()?;
        }
        self.press_on(event_loop, self.pane_rects.nav);
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview, "a pane the focus had left since was given it back: {:?}", self.focus_prompts.focus());
        // from the drawer, closed while the page has the keys
        if !self.layout_help.drawer().is_open() {
            let _ = self.layout_help.toggle_drawer(DrawerContent::Repl, PaneFocus::Preview);
        }
        self.set_focus(PaneFocus::Repl);
        self.redraw()?;
        self.click_into_the_page(&made);
        let drawer = self.layout_help.drawer();
        anyhow::ensure!(drawer.is_open() && self.pane_rects.repl.height > 0, "no drawer was drawn: {drawer:?}");
        let _ = self.layout_help.toggle_drawer(drawer, PaneFocus::Preview);
        self.redraw()?;
        anyhow::ensure!(self.pane_rects.repl.height == 0, "the closed drawer is still drawn: {:?}", self.pane_rects);
        self.press_on(event_loop, self.pane_rects.nav);
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview, "a pane that is not drawn was given the focus: {:?}", self.focus_prompts.focus());
        Ok(())
    }

    /// A click into the page and then one on the window, both before the next frame: the press hears the click's event first, so
    /// the window ends with the keys and the focus on the pane the click took it from.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_click_into_the_page_is_heard_before_the_press_that_follows_it(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<()> {
        let (_sent, made, probe) = self.pane_page_shown()?;
        self.set_focus(PaneFocus::NavTree);
        self.redraw()?;
        made.borrow()[0].events.push(sot_webview::Event::TookKeys);
        self.press_on(event_loop, self.pane_rects.nav);
        self.drain_pane_view();
        self.redraw()?;
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::NavTree, "the click heard after the press left the focus on {:?}", self.focus_prompts.focus());
        anyhow::ensure!(!self.pane_page.keys && probe.calls().last() == Some(&Call::FocusParent), "the window did not end with the keys: {:?}", probe.calls());
        Ok(())
    }

    /// The wheel over the window goes on scrolling the pane a click into the page took the focus from (the Julia drawer here), and
    /// once the focus is on the page by a key it scrolls none.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_wheel_scrolls_the_pane_a_click_into_the_page_left(&mut self) -> Result<()> {
        let (_sent, made, _probe) = self.pane_page_shown()?;
        self.a_long_repl_log()?;
        let mut turned = |s: &mut Self| -> Result<u16> {
            let before = s.repl_model.scroll();
            s.pointer.clear_residue();
            crate::ui::input::mouse::mouse_wheel(s, winit::keyboard::ModifiersState::empty(), winit::event::MouseScrollDelta::LineDelta(0.0, 1.0));
            for _ in 0..3 {
                s.redraw()?;
            }
            Ok(s.repl_model.scroll() - before)
        };
        let rows = turned(self)?;
        anyhow::ensure!(rows > 0, "the wheel does not scroll the focused drawer");
        self.click_into_the_page(&made);
        self.redraw()?;
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview, "the click left the focus on {:?}", self.focus_prompts.focus());
        anyhow::ensure!(turned(self)? == rows, "after a click into the page the wheel no longer scrolled the drawer");
        for to in [PaneFocus::NavTree, PaneFocus::Preview] {
            self.set_focus(to);
            self.redraw()?;
        }
        anyhow::ensure!(turned(self)? == 0, "with the page focused by a key the wheel scrolled the drawer");
        Ok(())
    }

    /// A press on the window takes the keys from the page and the focus stays on its pane: the keys are not given back until
    /// the focus has moved away and returned, and the window's regained OS focus gives the page none it does not hold.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_click_on_the_window_takes_the_keys_back(&mut self) -> Result<()> {
        let (_sent, _made, probe) = self.pane_page_shown()?;
        self.focus_prompts.set_focus(PaneFocus::Preview);
        self.redraw()?;
        self.pane_page.took_back();
        self.redraw()?;
        self.pane_page.focus_regained();
        anyhow::ensure!(probe.calls().ends_with(&[Call::FocusView, Call::FocusParent]), "the press did not take the keys back: {:?}", probe.calls());
        self.focus_prompts.set_focus(PaneFocus::NavTree);
        self.redraw()?;
        self.focus_prompts.set_focus(PaneFocus::Preview);
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::FocusView), "a return of the focus did not give the page the keys: {:?}", probe.calls());
        // a person's click into the page gave it the keys and the window has not heard of it yet: a press on the window takes them
        self.focus_prompts.set_focus(PaneFocus::NavTree);
        self.redraw()?;
        self.pane_page.took_back();
        anyhow::ensure!(probe.calls().last() == Some(&Call::FocusParent), "a press did not take back keys the page was given by a click: {:?}", probe.calls());
        Ok(())
    }

    /// Where the page's view holds the first chord of `action`.
    pub(in crate::ui) fn pane_chord_of(&self, action: Action) -> Option<usize> {
        self.pane_page.chords.iter().position(|c| Some(c) == self.bindings.view_chords(action).first())
    }

    /// The help chord pressed with the keys on a page: the page tells it, the window starts the pane's actions box over the
    /// preview, and the box stays while the page is out of the way (the page, hidden for it, is not the context the box was
    /// started for). Escape then closes the box and the page is back with the keys; a second start and a second press, which
    /// the page can no longer tell (it is hidden) and the window takes as its own key, opens the Help drawer, as it does from
    /// any pane.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_help_chord_told_from_a_page_shows_the_actions_box_over_it(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<()> {
        use crate::ui::input::keybindings::Modifiers;
        use crate::ui::input::keypress::send_key;
        let (_sent, made, probe) = self.pane_page_shown()?;
        self.focus_prompts.set_focus(PaneFocus::Preview);
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::FocusView), "the page did not have the keys: {:?}", probe.calls());
        let help = self.pane_chord_of(Action::ToggleHelp).ok_or_else(|| anyhow::anyhow!("the view was not given the help chord"))?;
        let (help_key, help_mods) = self.bindings.presses_of(Action::ToggleHelp).into_iter().next().ok_or_else(|| anyhow::anyhow!("the help action has no key"))?;
        let from_the_page = |s: &mut Self| -> Result<()> {
            made.borrow()[0].events.push(sot_webview::Event::Chord(help));
            s.drain_pane_view();
            s.run_page_chords(event_loop);
            Ok(())
        };
        let drawer = self.layout_help.drawer();
        from_the_page(self)?;
        anyhow::ensure!(self.layout_help.peek().is_some(), "the help chord from the page started no box");
        for frame in 0..3 {
            self.redraw()?;
            anyhow::ensure!(self.layout_help.peek().is_some(), "the box was gone after frame {frame}: the page's hiding changed its context");
        }
        anyhow::ensure!(probe.calls().last() == Some(&Call::Hide), "the box did not take the page's place: {:?}", probe.calls());
        // Escape closes the box, and the page is shown again with the keys
        let escape = (winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape), Modifiers { ctrl: false, alt: false, shift: false, super_: false });
        send_key(self, event_loop, escape.0, escape.1, false);
        self.redraw()?;
        anyhow::ensure!(self.layout_help.peek().is_none() && self.layout_help.drawer() == drawer, "Escape did not close the box, or changed the drawer: {} {:?}", self.layout_help.peek().is_some(), self.layout_help.drawer());
        let calls = probe.calls();
        anyhow::ensure!(
            self.preview_shows().web && calls[calls.len() - 2..] == [Call::Show, Call::FocusView],
            "the page was not shown again with the keys after Escape: {calls:?}"
        );
        // the box again, then the help key as the window's own key opens the Help drawer
        from_the_page(self)?;
        self.redraw()?;
        anyhow::ensure!(self.layout_help.peek().is_some(), "the help chord from the page did not start the box again");
        send_key(self, event_loop, help_key, help_mods, false);
        self.redraw()?;
        anyhow::ensure!(self.layout_help.drawer() == DrawerContent::Help, "the second press did not open the Help drawer");
        Ok(())
    }

    /// A page hidden and shown again (the home key twice, a blank canvas) while the preview pane keeps the window's focus has
    /// the keys again, where the hide had taken them.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_page_hidden_and_shown_again_gets_the_keys_back(&mut self) -> Result<()> {
        let (_sent, _made, probe) = self.pane_page_shown()?;
        self.focus_prompts.set_focus(PaneFocus::Preview);
        self.redraw()?;
        self.pane_page.place(None);
        self.redraw()?;
        anyhow::ensure!(probe.calls().last() == Some(&Call::FocusView) && probe.calls().contains(&Call::Hide), "the page shown again had no keys: {:?}", probe.calls());
        Ok(())
    }

    /// A window key told by the page runs its action as if typed in the preview pane: the text size, then the home key, which
    /// cuts the page out; run where the loop's handle is, as the frame's end runs it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_window_chord_from_the_page_runs_its_action(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<()> {
        let (_sent, made, _probe) = self.pane_page_shown()?;
        let index_of = |s: &Self, action| s.pane_page.chords.iter().position(|c| Some(c) == s.bindings.view_chords(action).first());
        self.focus_prompts.set_focus(PaneFocus::NavTree);
        let (up, home) = (index_of(self, Action::FontScaleUp), index_of(self, Action::HomeToggle));
        anyhow::ensure!(up.is_some() && home.is_some(), "the view was not given the window's chords: {:?}", made.borrow()[0].chords.len());
        anyhow::ensure!(made.borrow()[0].by_title.is_empty(), "the title of a page in the preview may keep the window's keys");
        let before = self.canvas.text_scale_mult();
        made.borrow()[0].events.push(sot_webview::Event::Chord(up.unwrap_or(0)));
        self.drain_pane_view();
        self.run_page_chords(event_loop);
        anyhow::ensure!(self.canvas.text_scale_mult() > before, "the text size key did nothing: {} -> {}", before, self.canvas.text_scale_mult());
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview, "the key did not run as typed in the preview pane");
        let reset = index_of(self, Action::FontScaleReset).unwrap_or(0);
        made.borrow()[0].events.push(sot_webview::Event::Chord(reset));
        made.borrow()[0].events.push(sot_webview::Event::Chord(home.unwrap_or(0)));
        let (home_view, _home_made) = ViewHolder::recording(None);
        self.home_view = home_view;
        self.home_event(home::Event::Granted(Ok("http://127.0.0.1:1236/nonce/index.html".into())));
        self.drain_pane_view();
        self.run_page_chords(event_loop);
        anyhow::ensure!(self.canvas.text_scale_mult() == 1.0, "the reset key did nothing");
        anyhow::ensure!(self.home.shown(), "the home key pressed inside the page did not show the home base");
        Ok(())
    }

    /// Escape told by a page in the preview does what Escape does typed in the preview pane: it undoes the maximized pane, then
    /// the wide preview, one layer at a time, and with nothing to undo it leaves the pane for the navigation tree. Run where the
    /// loop's handle is, as the frame's end runs it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn an_escape_from_the_page_undoes_the_maximized_pane_then_the_wide_preview(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<()> {
        let (_sent, made, _probe) = self.pane_page_shown()?;
        let told = |s: &mut Self, index: Option<usize>| -> Result<()> {
            made.borrow()[0].events.push(sot_webview::Event::Chord(index.ok_or_else(|| anyhow::anyhow!("the view was not given the chord"))?));
            s.drain_pane_view();
            s.run_page_chords(event_loop);
            Ok(())
        };
        let escape = self.pane_page.chords.iter().position(|c| c.key == sot_webview::ChordKey::Escape);
        let (maximize, wide) = (self.pane_chord_of(Action::MaximizePane), self.pane_chord_of(Action::ToggleWidePreview));
        self.focus_prompts.set_focus(PaneFocus::Preview);
        told(self, maximize)?;
        told(self, wide)?;
        anyhow::ensure!(self.layout_help.maximized() && self.layout_help.wide_preview(), "the layout keys told from the page did nothing");
        told(self, escape)?;
        anyhow::ensure!(!self.layout_help.maximized() && self.layout_help.wide_preview(), "Escape from the page did not undo the maximized pane alone");
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview, "Escape that undid a layer left the pane");
        told(self, escape)?;
        anyhow::ensure!(!self.layout_help.wide_preview(), "Escape from the page did not undo the wide preview");
        told(self, escape)?;
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::NavTree, "Escape with nothing to undo did not leave the preview pane");
        Ok(())
    }

    /// `sot-fe shown` while a page shows: the file, drawn as a page, and no lines, since the page has no source lines in
    /// view; once its view ended, the text with the view's words of why.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_shown_page_reports_its_file_and_no_lines(&mut self) -> Result<()> {
        let (_sent, _made, _probe) = self.pane_page_shown()?;
        self.shaped.scroll_by(0, std::time::Instant::now(), std::time::Duration::ZERO);
        let ShownPreview::File { node_id, view, web_page, .. } = self.shown_preview_now() else {
            anyhow::bail!("a shown page was not reported as a file: {:?}", self.shown_preview_now());
        };
        anyhow::ensure!(node_id == "files:site/a.html" && view == FileView::Text, "the page was reported as {view:?} of {node_id}");
        let drawn = |drawn, why: Option<&str>| Some(sot_protocol::ops::ShownWebPage { drawn, why: why.map(Into::into) });
        anyhow::ensure!(web_page == drawn(true, None), "the drawn page was reported as {web_page:?}");
        let before = self.shown_signature_now("r");
        self.pane_web_event(Event::Gone(1, "the view ended".into()));
        let ShownPreview::File { web_page, .. } = self.shown_preview_now() else {
            anyhow::bail!("the page's text was not reported as a file: {:?}", self.shown_preview_now());
        };
        anyhow::ensure!(web_page == drawn(false, Some("the view ended")), "the text in place of the page was reported as {web_page:?}");
        anyhow::ensure!(before != self.shown_signature_now("r"), "a page that gave way to its text was no change to report");
        Ok(())
    }

    /// Over a page the preview's message is on the status line and the box that would be hidden under the view is not
    /// made; with no page it is the box.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn preview_notices_go_to_the_status_line_over_a_page(&mut self) -> Result<()> {
        let (_sent, _made, _probe) = self.pane_page_shown()?;
        let now = std::time::Instant::now();
        self.preview_notice.show("a refetch failed".into(), now);
        let (boxed, _, _) = self.prepare_overlays()?;
        anyhow::ensure!(
            boxed.is_none() && self.status.text() == "a refetch failed" && self.preview_notice.text().is_none(),
            "over a page the notice was boxed or not on the status line: {:?}",
            self.status.text()
        );
        self.pane_web = PaneWeb::new(true);
        self.preview_notice.show("another one".into(), now);
        let (boxed, _, _) = self.prepare_overlays()?;
        anyhow::ensure!(boxed.is_some() && self.status.text() == "a refetch failed", "with no page the notice was not boxed");
        Ok(())
    }

    /// The nav pane's long rows are not drawn over a page, and are over the text.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_nav_spill_is_not_drawn_over_a_shown_page(&mut self) -> Result<()> {
        let (_sent, _made, _probe) = self.pane_page_shown()?;
        let spill = || crate::ui::chrome::NavSpillSeg { x: 1, row: 3, text: "a long row of the nav pane".into(), width_cells: 26, color: None, bold: false, dim: false };
        self.nav_spill.publish(vec![spill()]);
        self.prepare_overlays()?;
        anyhow::ensure!(self.nav_spill.segments().is_empty(), "the spill was kept over a page");
        self.pane_web = PaneWeb::new(true);
        self.nav_spill.publish(vec![spill()]);
        self.prepare_overlays()?;
        anyhow::ensure!(self.nav_spill.segments().len() == 1, "the spill was dropped over the text");
        Ok(())
    }
}
