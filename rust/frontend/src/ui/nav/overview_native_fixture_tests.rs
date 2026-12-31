//! The Projects mode's overview on the window's real `State`, on the wiring of the mode's own fixtures (`projects_wired`): the
//! decider, the address given at each settle, the three views' order, the keys, the select a page sends, the shown session. The
//! overview's view is the recorder of the `View` trait, except in the one test that runs it through the real helper. A `State`
//! exists only inside a native window; these run in the window_minimized target's fixtures child
//! (`ui/app/native_children.rs`).

use super::native_fixture_tests::{answer, Wired, A, B};
use super::*;
use crate::net::transport::{IncomingEvt, ProjectsPageReply, SharedProjectsReply};
use crate::ui::home_drive::{native_fixture::URL, recorder::{Call, Probe}, Made, ViewHolder};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::{page_chord, send_key};
use crate::ui::preview::web::{Event as PageEvent, Grant, PaneWeb};
use crate::ui::preview::web_drive::PaneView;
use anyhow::ensure;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

pub(super) type Views = std::rc::Rc<std::cell::RefCell<Vec<Made>>>;

/// The release's own Projects page, as the hub granted it: at the rights listener, and never the home page's address (`URL`).
pub(super) const OVERVIEW: &str = "http://127.0.0.1:1241/release/index.html";

/// The page of the preview's `a.html`, as the grant gave it.
const PAGE: &str = "http://127.0.0.1:1236/nonce/a.html";

/// Every address the view was sent, in order.
pub(super) fn navigations(probe: &Probe) -> Vec<String> {
    probe.calls().into_iter().filter_map(|c| if let Call::Navigate(url) = c { Some(url) } else { None }).collect()
}

pub(super) fn at(fragment: &str) -> String {
    address(OVERVIEW, fragment)
}

/// The page `base` told this window's keys and `fragment`.
fn address(base: &str, fragment: &str) -> String {
    let bindings = crate::ui::input::keybindings::KeyBindings::load_layered().page_bindings();
    format!("{base}?bindings={}#{fragment}", crate::ui::overview::escape(&bindings))
}

/// The calls but for the view's sizes: its pane has the session strip's rows in the mode alone, and a hidden view is given each.
pub(super) fn unsized_calls(calls: &[Call]) -> Vec<Call> {
    calls.iter().filter(|c| !matches!(c, Call::SetBounds(_))).cloned().collect()
}

pub(super) fn chord_of(made: &Views, key: sot_webview::ChordKey) -> Option<usize> {
    made.borrow()[0].chords.iter().position(|c| c.key == key && !c.ctrl && !c.alt && !c.shift && !c.super_)
}

impl State {
    /// Projects mode on `host-a`, the hub, with its Projects page granted, and a home page of another address, the tree's answer held, the cursor on the root row with
    /// the keys in the navigation pane, `alpha` of `host-a` the shown session and a recording view for the overview, which
    /// no frame has yet asked for. `body` runs and the window is put back as it was.
    pub(super) fn overview_wired(&mut self, body: impl FnOnce(&mut Self, &mut Wired, &Views) -> anyhow::Result<()>) -> anyhow::Result<()> {
        self.projects_wired(A, |s, w| {
            s.note_page_slots(&A.to_string(), true);
            s.home_event(crate::ui::home::Event::Granted(Ok(URL.to_string())));
            let (page, made) = PaneView::recording();
            (s.overview_page, s.overview) = (page, Default::default());
            s.overview_told(w, A, ProjectsPageReply::Granted(OVERVIEW.to_string()))?;
            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
            s.enter_mode(Mode::Projects);
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            s.nav.select(0);
            for sent in &mut w.sent {
                let _ = Self::projects_requests(sent);
            }
            let result = body(s, w, &made);
            (s.overview_page, s.overview) = (PaneView::recording().0, Default::default());
            result
        })
    }

    /// A computer's answer for its Projects page, through the window's own event queue.
    pub(super) fn overview_told(&mut self, wired: &Wired, host: &str, reply: ProjectsPageReply) -> anyhow::Result<()> {
        wired.tell(host, IncomingEvt::ProjectsPage { reply })?;
        self.drain_events();
        Ok(())
    }

    /// The cursor on the row with this id.
    pub(super) fn overview_cursor(&mut self, id: &str) -> anyhow::Result<()> {
        ensure!(
            self.projects_cursor_on_row(id),
            "no row {id}: {:?}",
            self.nav.tree().rows().iter().map(|r| r.node.id.clone()).collect::<Vec<_>>()
        );
        Ok(())
    }

    /// A frame after the cursor has sat still for the debounce: what is given at a settle is given now.
    pub(super) fn overview_settle(&mut self) -> anyhow::Result<()> {
        self.nav_cursor.settled((self.nav.mode(), self.nav.tree().selected()), std::time::Duration::ZERO);
        self.redraw()
    }

    /// The reads of the project tree the hub was sent, each with the revision it carried.
    pub(super) fn overview_reads(w: &mut Wired) -> Vec<Option<u64>> {
        Self::projects_reads(&mut w.sent[0])
    }

    /// The done test. The overview shows on every row but the shown session's own, where the panes show; its view is made at the
    /// first need on the cursor's row; at each settle of the cursor, while it shows, it is sent the row's fragment, never
    /// while the cursor is still moving, never twice, and never while it is hidden; and no pane changes its rectangle.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_overview_follows_the_cursor_and_the_shown_sessions_row_shows_its_panes(&mut self) -> anyhow::Result<()> {
        self.overview_wired(|s, _w, made| {
            ensure!(made.borrow().is_empty(), "a view was made before a frame asked for one");
            s.redraw()?;
            ensure!(made.borrow().len() == 1 && made.borrow()[0].url == at("projects"), "the first view: {:?}", made.borrow().iter().map(|m| m.url.clone()).collect::<Vec<_>>());
            let probe = made.borrow()[0].probe.clone();
            ensure!(s.overview_shown() && probe.calls().last() == Some(&Call::Show), "the root row did not show the overview: {:?}", probe.calls());
            let panes = (s.pane_rects.preview, s.pane_rects.llm);
            ensure!(navigations(&probe).is_empty(), "the view was sent an address at its first show");

            // moving: nothing is given while the cursor settles, then the row's fragment once, and never again
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            ensure!(navigations(&probe).is_empty(), "an address was given while the cursor was settling: {:?}", navigations(&probe));
            s.overview_settle()?;
            s.overview_settle()?;
            ensure!(navigations(&probe) == [at("project=delta")], "the settled row's address: {:?}", navigations(&probe));
            ensure!(s.try_expand_projects_row(), "Delta did not open");
            s.overview_settle()?;
            s.overview_cursor("projects:sandbox")?;
            s.overview_settle()?;
            ensure!(
                navigations(&probe) == [at("project=delta"), at("project=delta&open"), at("sandbox")],
                "the addresses after Delta, Delta open and the Sandbox: {:?}",
                navigations(&probe)
            );

            // the shown session's row shows the panes: the overview is hidden, nothing is given while it is, no pane moves
            s.projects_follow_shown_session();
            s.redraw()?;
            ensure!(!s.overview_wanted() && !s.overview_shown() && probe.calls().last() == Some(&Call::Hide), "the shown session's row kept the overview: cursor {} shown {:?}/{:?}", s.projects_cursor(), s.selected.host(), s.selected.workspace_id());
            s.overview_settle()?;
            s.overview_settle()?;
            ensure!(navigations(&probe).len() == 3, "an address was given while the overview was hidden: {:?}", navigations(&probe));
            ensure!((s.pane_rects.preview, s.pane_rects.llm) == panes, "a pane changed its rectangle under the overview");

            // back on another row: shown at once with what it was given last, and the new row's address after the settle
            s.overview_cursor("projects:t/ember")?;
            s.redraw()?;
            ensure!(s.overview_shown() && probe.calls().last() == Some(&Call::Show) && navigations(&probe).len() == 3, "the return: {:?}", probe.calls());
            s.overview_settle()?;
            ensure!(navigations(&probe).last() == Some(&at("project=ember")), "after the return: {:?}", navigations(&probe));

            // another computer's row, and a session of its own beneath it, are not the shown session's: the overview shows with
            // the Sandbox's fragment, given once
            s.overview_cursor("projects:sandbox/host-b")?;
            s.overview_settle()?;
            ensure!(s.overview_shown() && navigations(&probe).last() == Some(&at("sandbox")), "another computer's row: {:?}", navigations(&probe));
            ensure!(s.try_expand_projects_row(), "the other computer's row did not open");
            s.overview_cursor("sessions:host-b:cobalt-session")?;
            let count = navigations(&probe).len();
            s.overview_settle()?;
            ensure!(s.overview_shown() && navigations(&probe).len() == count, "the other computer's session was given another address: {:?}", navigations(&probe));
            ensure!((s.pane_rects.preview, s.pane_rects.llm) == panes, "a pane changed its rectangle under the overview");
            Ok(())
        })
    }

    /// At most one of the home base's page, the preview's page and the overview shows, and whatever shows hides the others
    /// first: the overview over a preview page, the home key over the overview, the preview page after the overview.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn every_show_of_a_view_hides_the_other_two_first(&mut self) -> anyhow::Result<()> {
        self.overview_wired(|s, _w, overview| {
            let (pane, pane_made) = PaneView::recording();
            (s.pane_page, s.pane_web) = (pane, PaneWeb::new(true));
            let (home_view, home_made) = ViewHolder::recording(None);
            (s.home_view, s.home) = (home_view, crate::ui::home::HomeBase::new());
            s.home_event(crate::ui::home::Event::Granted(Ok(URL.to_string())));
            s.preview_source.install("text/html".into(), b"<p>a".to_vec(), Some("files:site/a.html".into()), None, None);
            // the preview's page shows on the shown session's row
            s.projects_follow_shown_session();
            s.sync_pane_web();
            s.pane_web_event(PageEvent::Granted(A.to_string(), Ok(Grant { url: PAGE.to_string(), stands: Some("as it was".into()) })));
            s.redraw()?;
            let page = pane_made.borrow().first().map(|m| m.probe.clone()).ok_or_else(|| anyhow::anyhow!("the grant made no page view"))?;
            ensure!(page.calls().last() == Some(&Call::Show) && overview.borrow().is_empty(), "the preview's page does not show alone: {:?}", page.calls());

            // the overview over it
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            let over = overview.borrow()[0].probe.clone();
            let (hid, shown) = (page.stamp_of(&Call::Hide), over.stamp_of(&Call::Show));
            ensure!(hid.is_some() && shown.is_some() && hid < shown, "the overview was shown before the preview's page was hidden: {:?} {:?}", page.calls(), over.calls());
            ensure!(page.calls().last() == Some(&Call::Hide), "the preview's page was not kept hidden under the overview");

            // the home key over the overview, and the cut back
            let home = home_made.borrow()[0].probe.clone();
            s.home_event(crate::ui::home::Event::Toggle);
            let (hid, shown) = (over.stamp_of(&Call::Hide), home.stamp_of(&Call::Show));
            ensure!(hid.is_some() && shown.is_some() && hid < shown, "the home base was shown before the overview was hidden: {:?} {:?}", over.calls(), home.calls());
            s.home_event(crate::ui::home::Event::Toggle);
            s.redraw()?;
            let (cut, shown) = (home.stamp_of(&Call::Hide), over.stamp_of(&Call::Show));
            ensure!(cut < shown && s.overview_shown(), "the overview was not shown again after the cut back: {:?} {:?}", home.calls(), over.calls());

            // the preview's page after the overview
            s.projects_follow_shown_session();
            s.redraw()?;
            let (hid, shown) = (over.stamp_of(&Call::Hide), page.stamp_of(&Call::Show));
            ensure!(hid > cut && hid < shown && page.calls().last() == Some(&Call::Show), "the preview's page was shown before the overview was hidden: {:?} {:?}", over.calls(), page.calls());
            Ok(())
        })
    }

    /// The hub alone is asked for its Projects page, at its hello, whatever the home page is, and by a window where a view can be
    /// made: another computer's hello asks nothing, and its answer is not read. Until the hub answers, and with an answer the
    /// window has already, the view is not touched; another address, after the hub's daemon was started again, sends the view that
    /// stands there with the fragment it was last given; and no view is made before a frame needs one.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_overviews_page_is_asked_of_the_hub_alone_at_its_hello(&mut self) -> anyhow::Result<()> {
        fn asks(w: &mut Wired) -> [usize; 2] {
            [0, 1].map(|i| State::projects_requests(&mut w.sent[i]).iter().filter(|r| matches!(r, OutgoingReq::ProjectsPage)).count())
        }
        self.overview_wired(|s, w, made| {
            s.enter_mode(Mode::Files);
            s.overview = Default::default();
            s.settings.home_page = None;
            let _ = asks(w);
            s.projects_connection(w, B, true)?;
            ensure!(asks(w) == [0, 0], "another computer's hello asked for the page");
            s.projects_connection(w, A, true)?;
            ensure!(asks(w) == [1, 0], "the hub's hello did not ask the hub once, with no home page set");
            let held = std::mem::replace(&mut s.monitor, crate::ui::drawer::monitor::MonitorPane::new(Some("elsewhere-hub".into())));
            s.projects_connection(w, A, true)?;
            s.monitor = held;
            ensure!(asks(w) == [0, 0], "a computer was asked while the declared hub is not dialed");
            let viewable = std::mem::replace(&mut s.overview_page, PaneView::recording_where_none_can_be_made("no view anywhere"));
            s.projects_connection(w, A, true)?;
            s.overview_page = viewable;
            ensure!(asks(w) == [0, 0], "the hub was asked for a page no view can show");

            // another computer's answer is not the hub's; the hub's is, and it makes no view by itself
            s.overview_told(w, B, ProjectsPageReply::Granted("http://127.0.0.1:1241/other/index.html".into()))?;
            s.enter_mode(Mode::Projects);
            s.nav.select(0);
            s.redraw()?;
            ensure!(!s.overview_wanted() && made.borrow().is_empty(), "another computer's page was taken for the hub's");
            s.enter_mode(Mode::Files);
            s.overview_told(w, A, ProjectsPageReply::Granted(OVERVIEW.to_string()))?;
            s.redraw()?;
            ensure!(made.borrow().is_empty(), "the answer made a view before the mode needed one");
            s.enter_mode(Mode::Projects);
            s.nav.select(0);
            s.redraw()?;
            ensure!(made.borrow().len() == 1 && made.borrow()[0].url == at("projects"), "the first need made {:?}", made.borrow().iter().map(|m| m.url.clone()).collect::<Vec<_>>());
            s.overview_cursor("projects:t/delta")?;
            s.overview_settle()?;

            // the hub's next hello asks again: the same address changes nothing, before the answer and after it
            let probe = made.borrow()[0].probe.clone();
            let before = probe.calls();
            s.projects_connection(w, A, true)?;
            ensure!(asks(w)[0] == 1 && s.overview_wanted(), "the hub's next hello, or the wait for its answer, took the overview away");
            s.overview_told(w, A, ProjectsPageReply::Granted(OVERVIEW.to_string()))?;
            s.redraw()?;
            ensure!(probe.calls() == before, "the same address again drove the view: {:?}", &probe.calls()[before.len()..]);
            // another address: the view that stands goes there, on the row it was last told
            let moved = "http://127.0.0.1:1241/started-again/index.html";
            s.overview_told(w, A, ProjectsPageReply::Granted(moved.to_string()))?;
            ensure!(probe.calls()[before.len()..] == [Call::Navigate(address(moved, "project=delta"))], "a new address: {:?}", &probe.calls()[before.len()..]);
            s.overview_settle()?;
            ensure!(made.borrow().len() == 1 && s.overview_shown() && probe.calls().len() == before.len() + 1, "the frame after it drove the view again: {:?}", &probe.calls()[before.len()..]);
            Ok(())
        })
    }

    /// The overview shows the release's page whatever the home page is: none set, one of another address, one the hub refused, and
    /// one a hub that keeps no place for it was never asked for; and what becomes of the home page does not touch it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_overview_shows_the_releases_page_whatever_the_home_page_is(&mut self) -> anyhow::Result<()> {
        type Home = (&'static str, fn(&mut State));
        let table: [Home; 4] = [
            ("no home page is set", |s| {
                s.settings.home_page = None;
                s.home = crate::ui::home::HomeBase::new();
            }),
            ("another home page is granted", |_| {}),
            ("the home page was refused", |s| {
                s.home = crate::ui::home::HomeBase::new();
                s.home_event(crate::ui::home::Event::Granted(Err("the page is outside every session".into())));
            }),
            ("the hub keeps no place for a home page", |s| s.note_page_slots(&A.to_string(), false)),
        ];
        for (what, home) in table {
            self.overview_wired(|s, _w, made| {
                home(s);
                s.status.set("before".to_string());
                s.redraw()?;
                ensure!(s.overview_shown() && made.borrow().len() == 1 && made.borrow()[0].url == at("projects"), "{what}: the view made {:?}", made.borrow().iter().map(|m| m.url.clone()).collect::<Vec<_>>());
                ensure!(s.status.text() == "before", "{what}: the status says {:?}", s.status.text());
                let before = made.borrow()[0].probe.calls();
                s.home_event(crate::ui::home::Event::Granted(Ok("http://127.0.0.1:1241/home-again/index.html".into())));
                s.redraw()?;
                ensure!(s.overview_shown() && made.borrow()[0].probe.calls() == before, "{what}: a home page's grant drove the overview: {:?}", made.borrow()[0].probe.calls());
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Where no overview can be made, on every row the panes show, and the status line says why, once at each entry to the mode; while
    /// the hub has not answered nothing is said.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn where_no_overview_can_be_shown_the_panes_show_on_every_row_and_the_status_says_why(&mut self) -> anyhow::Result<()> {
        type Cause = (&'static str, fn(&mut State, &Wired) -> anyhow::Result<()>, &'static str);
        let table: [Cause; 7] = [
            ("no view can be made on this window", |s, _| {
                s.overview_page = PaneView::recording_where_none_can_be_made("web views work only under X11 here");
                Ok(())
            }, "none, the panes show on every row: web views work only under X11 here"),
            ("the hub has not answered", |s, _| {
                s.overview = Default::default();
                Ok(())
            }, ""),
            ("the hub's daemon is older than the page", |s, w| s.overview_told(w, A, ProjectsPageReply::Unsupported),
                "none, the panes show on every row: the hub's daemon is older than this window and has no overview page"),
            ("the hub refused", |s, w| s.overview_told(w, A, ProjectsPageReply::Refused("this install has no Projects page".into())),
                "none, the panes show on every row: the hub gave no overview page: this install has no Projects page"),
            ("the page's proxy is not open", |s, w| {
                // a remote hub whose transport the window does not know: there is no dial to proxy the page through
                s.proxies.note_connected(&A.to_string(), true);
                let told = s.overview_told(w, A, ProjectsPageReply::Granted("http://127.0.0.1:1241/again/index.html".into()));
                s.proxies.note_connected(&A.to_string(), false);
                told
            }, "none, the panes show on every row: the page proxy to the hub is not open"),
            ("the view cannot be made", |s, _| {
                s.overview_page = PaneView::recording_unable("the engine would not start");
                Ok(())
            }, "the engine would not start"),
            ("the view ended", |_, _| Ok(()), "the engine ended"),
        ];
        for (what, cause, words) in table {
            self.overview_wired(|s, w, made| {
                cause(s, w)?;
                s.status.set(String::new());
                s.redraw()?;
                if what == "the view ended" {
                    ensure!(s.overview_shown(), "{what}: the view was not shown before it ended");
                    made.borrow()[0].events.push(sot_webview::Event::Gone("the engine ended".into()));
                    s.redraw()?;
                }
                for row in ["projects:", "projects:t/delta"] {
                    s.overview_cursor(row)?;
                    s.redraw()?;
                    ensure!(!s.overview_wanted() && !s.overview_shown(), "{what}: the overview showed on {row}");
                }
                let said = |s: &State| if words.is_empty() { s.status.text().is_empty() } else { s.status.text().contains(words) };
                ensure!(said(s), "{what}: the status says {:?}, not {words:?}", s.status.text());
                // said once: a later word stays
                s.status.set("later".to_string());
                s.redraw()?;
                ensure!(s.status.text() == "later", "{what}: said again in the same entry: {:?}", s.status.text());
                // and at the next entry
                s.enter_mode(Mode::Files);
                s.redraw()?;
                s.status.set(String::new());
                s.enter_mode(Mode::Projects);
                s.redraw()?;
                if what == "the view ended" {
                    ensure!(made.borrow().len() == 2 && s.overview_shown(), "{what}: the next entry did not build the view again");
                } else {
                    ensure!(said(s), "{what}: at the next entry the status says {:?}", s.status.text());
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// The view is made at the first need and never at the window's start; leaving the mode hides it and leaves its page as it is,
    /// with what is typed in it, and the next entry shows that page; a new grant's address reaches a hidden view at once, and the
    /// next show tells it its row; after the view's end it is made again at the next entry, and an end while another mode shows is
    /// not told there.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_overview_is_built_at_first_need_keeps_its_page_when_the_mode_is_left_and_is_built_again_after_its_end(&mut self) -> anyhow::Result<()> {
        self.overview_wired(|s, w, made| {
            s.enter_mode(Mode::Files);
            s.redraw()?;
            ensure!(made.borrow().is_empty(), "a view was made outside the mode");
            s.enter_mode(Mode::Projects);
            s.redraw()?;
            ensure!(made.borrow().len() == 1 && made.borrow()[0].url == at("projects"), "the first need made {:?}", made.borrow().iter().map(|m| m.url.clone()).collect::<Vec<_>>());
            let probe = made.borrow()[0].probe.clone();
            s.overview_cursor("projects:others")?;
            s.overview_settle()?;
            ensure!(navigations(&probe) == [at("others")], "the address of Others: {:?}", navigations(&probe));

            // the mode left and entered: the view is hidden and shown, and its page is sent nowhere
            let before = probe.calls().len();
            s.enter_mode(Mode::Files);
            s.redraw()?;
            s.redraw()?;
            s.enter_mode(Mode::Projects);
            s.redraw()?;
            s.overview_settle()?;
            let calls = unsized_calls(&probe.calls()[before..]);
            ensure!(made.borrow().len() == 1 && calls == [Call::Hide, Call::Show] && s.overview_shown(), "the mode left and entered: {calls:?}");

            // a new grant while it is hidden on the shown session's row: the page is loaded there, and the next show tells its row
            s.projects_follow_shown_session();
            s.redraw()?;
            ensure!(!s.overview_shown(), "the shown session's row kept the overview");
            let moved = "http://127.0.0.1:1241/started-again/index.html";
            s.overview_told(w, A, ProjectsPageReply::Granted(moved.to_string()))?;
            ensure!(navigations(&probe).last() == Some(&address(moved, "others")) && !s.overview_shown(), "the new grant, hidden: {:?}", navigations(&probe));
            s.overview_cursor("projects:t/delta")?;
            s.overview_settle()?;
            ensure!(navigations(&probe).last() == Some(&address(moved, "project=delta")) && s.overview_shown(), "the new grant at the next show: {:?}", navigations(&probe));

            // the view's end: the panes show, and the next entry makes another
            made.borrow()[0].events.push(sot_webview::Event::Gone("the engine ended".into()));
            s.redraw()?;
            ensure!(!s.overview_shown() && !s.overview_wanted() && probe.calls().last() == Some(&Call::Ended), "the view's end: {:?}", probe.calls());
            s.enter_mode(Mode::Files);
            s.redraw()?;
            s.enter_mode(Mode::Projects);
            s.redraw()?;
            ensure!(made.borrow().len() == 2 && made.borrow()[1].url.starts_with(moved), "the next entry after the end: {:?}", made.borrow().iter().map(|m| m.url.clone()).collect::<Vec<_>>());

            // an end outside the mode
            s.enter_mode(Mode::Files);
            s.redraw()?;
            made.borrow()[1].events.push(sot_webview::Event::Gone("the engine ended again".into()));
            s.redraw()?;
            ensure!(!s.status.text().contains("ended again"), "an end while another mode shows was told: {:?}", s.status.text());
            s.enter_mode(Mode::Projects);
            s.redraw()?;
            ensure!(made.borrow().len() == 3 && s.overview_shown(), "the entry after an end outside the mode made {} views", made.borrow().len());
            Ok(())
        })
    }

    /// The mode entered while the hub is down: the view ends because its page does not load, and the panes show. The hub's return,
    /// with the page's address of before or another, brings the overview back with no key pressed, and an end after that says why
    /// again.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_overview_is_back_when_the_hub_answers_after_the_views_end(&mut self) -> anyhow::Result<()> {
        self.overview_wired(|s, w, made| {
            for (n, base) in [OVERVIEW, "http://127.0.0.1:1241/started-again/index.html"].into_iter().enumerate() {
                s.status.set(String::new());
                s.redraw()?;
                ensure!(s.overview_shown() && made.borrow().len() == n + 1, "{base}: no overview before the end");
                made.borrow()[n].events.push(sot_webview::Event::Gone("the page did not load".into()));
                s.redraw()?;
                ensure!(!s.overview_shown() && s.status.text().contains("the page did not load"), "{base}: the end says {:?}", s.status.text());
                s.redraw()?;
                ensure!(made.borrow().len() == n + 1, "{base}: a view was made before the hub answered");
                s.ask_overview_page(&A.to_string());
                s.overview_told(w, A, ProjectsPageReply::Granted(base.to_string()))?;
                s.redraw()?;
                let url = made.borrow().last().map(|m| m.url.clone());
                ensure!(s.overview_shown() && url == Some(address(base, "projects")), "after the hub's return the overview shows: {}, on {url:?}", s.overview_shown());
                ensure!(!s.status.text().contains("the page did not load"), "the status still says {:?}", s.status.text());
            }
            Ok(())
        })
    }

    /// An address the overview's page asks to leave for is passed on while the overview shows and dropped while it does not, through
    /// the frame's own drain; one a page of the preview asks for is dropped though that page shows.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn an_address_outside_the_overview_is_passed_on_only_while_it_shows(&mut self) -> anyhow::Result<()> {
        const OUTSIDE: &str = "https://example.org/a";
        let outside = || sot_webview::Event::Outside(OUTSIDE.into());
        self.overview_wired(|s, _w, made| {
            s.redraw()?;
            let events = made.borrow()[0].events.clone();
            ensure!(s.overview_shown(), "the overview does not show");
            events.push(outside());
            ensure!(s.drain_overview_view() == [OUTSIDE], "the shown overview's address was not passed on");
            ensure!(s.drain_overview_view().is_empty(), "it was passed on twice");
            s.projects_follow_shown_session();
            s.redraw()?;
            ensure!(!s.overview_shown(), "the shown session's row kept the overview");
            events.push(outside());
            ensure!(s.drain_overview_view().is_empty(), "a hidden overview's address was passed on");
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            ensure!(s.overview_shown() && s.drain_overview_view().is_empty(), "an address asked for while it was hidden was kept for its next show");

            // a page in the preview pane, shown
            let (pane, pane_made) = PaneView::recording();
            (s.pane_page, s.pane_web) = (pane, PaneWeb::new(true));
            s.preview_source.install("text/html".into(), b"<p>a".to_vec(), Some("files:site/a.html".into()), None, None);
            s.projects_follow_shown_session();
            s.sync_pane_web();
            s.pane_web_event(PageEvent::Granted(A.to_string(), Ok(Grant { url: PAGE.to_string(), stands: Some("as it was".into()) })));
            s.redraw()?;
            ensure!(s.pane_page.shown(), "the preview's page does not show");
            pane_made.borrow()[0].events.push(outside());
            s.drain_pane_view();
            ensure!(s.drain_overview_view().is_empty(), "the preview page's address was passed on");
            pane_made.borrow()[0].events.push(outside());
            ensure!(s.pane_page.drain(false).outside.is_empty(), "the preview pane heard its page's address");
            Ok(())
        })
    }

    /// `Primary+ArrowRight` from the navigation pane gives the overview the keys, which the page is told in its address;
    /// `Primary+ArrowLeft` and Escape give them back, and the two panes under it are one step of the focus.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn primary_arrows_move_the_keys_between_the_tree_and_the_overview_and_escape_gives_them_back(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> anyhow::Result<()> {
        let primary = Modifiers { ctrl: true, ..Modifiers::default() };
        self.overview_wired(|s, _w, made| {
            s.redraw()?;
            let probe = made.borrow()[0].probe.clone();
            s.overview_settle()?;
            // to the page
            send_key(s, event_loop, Key::Named(NamedKey::ArrowRight), primary, false);
            ensure!(s.focus_prompts.focus() == PaneFocus::Preview, "the keys went to {:?}", s.focus_prompts.focus());
            s.redraw()?;
            ensure!(probe.calls().contains(&Call::FocusView), "the overview was not given the keys: {:?}", probe.calls());
            ensure!(navigations(&probe).last() == Some(&at("projects&keys")), "the keys' place was not told: {:?}", navigations(&probe));
            // back to the tree
            send_key(s, event_loop, Key::Named(NamedKey::ArrowLeft), primary, false);
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree, "the keys went to {:?}", s.focus_prompts.focus());
            s.redraw()?;
            ensure!(probe.calls().iter().rev().find(|c| matches!(c, Call::FocusView | Call::FocusParent)) == Some(&Call::FocusParent), "the window did not take the keys back");
            ensure!(navigations(&probe).last() == Some(&at("projects")) && navigations(&probe).len() == 2, "the keys' return was not told: {:?}", navigations(&probe));
            // with the agent pane under it the overview is one column: right gives it the keys, and left leaves it for the tree
            // (the fixture's window lays out no agent pane, so the rectangle beside the preview is set, and no frame follows)
            let preview = s.pane_rects.preview;
            s.pane_rects.llm = ratatui::layout::Rect { x: preview.x + preview.width + 1, width: 30, ..preview };
            send_key(s, event_loop, Key::Named(NamedKey::ArrowRight), primary, false);
            ensure!(s.focus_prompts.focus() == PaneFocus::Preview && s.overview_has_keys(), "the right arrow over the two panes went to {:?}", s.focus_prompts.focus());
            ensure!(s.help_context().web_page && s.help_context().pane == crate::ui::input::help::Pane::Preview, "the help context does not say a page has the keys");
            ensure!(s.help_context().title() == "Overview", "help names the overview {:?}", s.help_context().title());
            send_key(s, event_loop, Key::Named(NamedKey::ArrowRight), primary, false);
            ensure!(s.focus_prompts.focus() == PaneFocus::Preview, "the right arrow from the overview went to the pane under it: {:?}", s.focus_prompts.focus());
            send_key(s, event_loop, Key::Named(NamedKey::ArrowLeft), primary, false);
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree, "the left arrow from the overview went to {:?}", s.focus_prompts.focus());
            s.pane_rects.llm = ratatui::layout::Rect::default();
            // Escape told by the page, the keys in it
            s.set_focus(PaneFocus::Preview);
            s.redraw()?;
            let escape = chord_of(made, sot_webview::ChordKey::Escape).ok_or_else(|| anyhow::anyhow!("the view was not given Escape"))?;
            let told = |s: &mut State| {
                made.borrow()[0].events.push(sot_webview::Event::Chord(escape));
                let _ = s.drain_overview_view();
                s.run_page_chords(event_loop);
            };
            // as in the preview pane: a layer of the layout is undone first, one at a time, and then the keys go back
            while s.layout_help.restore_available(PaneFocus::Preview, s.layout_gates()) {
                told(s);
                ensure!(s.focus_prompts.focus() == PaneFocus::Preview, "Escape that undid a layer left the pane");
            }
            told(s);
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree, "Escape did not give the keys back: {:?}", s.focus_prompts.focus());
            Ok(())
        })
    }

    /// The overview's view passes the chords the preview's page passes but the session keys, which its page does itself, each run
    /// as if typed in the preview pane, and no other key: `Tab` is no chord, and the arrows with Shift alone are the page's.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_overview_passes_the_preview_pages_chords_and_tab_stays_the_pages(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wired(|s, _w, made| {
            s.redraw()?;
            let context = crate::ui::input::help::Context::web_chords();
            let session_key = |a: Action| a.spec().scope == crate::ui::input::keybindings::Scope::Workspace;
            let without = s.bindings.view_chords_where(|a| context.allows(a) && !session_key(a));
            let given = made.borrow()[0].chords.clone();
            ensure!(given == without && !given.is_empty(), "the overview was built with {} chords, the preview's page has {} without the session keys", given.len(), without.len());
            ensure!(made.borrow()[0].by_title == s.bindings.page_by_title(), "the overview's page may keep {:?} by its title", made.borrow()[0].by_title);
            ensure!(
                !given.iter().any(|c| c.shift && !c.ctrl && !c.alt && !c.super_ && matches!(c.key, sot_webview::ChordKey::Arrow(_))),
                "a Shift+Arrow chord is the window's"
            );
            // a chord told runs as typed in the preview pane: the text size key
            let up = given.iter().position(|c| Some(c) == s.bindings.view_chords(Action::FontScaleUp).first());
            let before = s.canvas.text_scale_mult();
            made.borrow()[0].events.push(sot_webview::Event::Chord(up.ok_or_else(|| anyhow::anyhow!("the view has no text size chord"))?));
            let _ = s.drain_overview_view();
            s.run_page_chords(event_loop);
            ensure!(s.canvas.text_scale_mult() > before && s.focus_prompts.focus() == PaneFocus::Preview, "the chord did not run as typed in the preview pane");
            s.set_focus(PaneFocus::NavTree);
            Ok(())
        })
    }

    /// The hub is read once, with the revision held, when the keys leave the overview and after each select the window applies.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_hub_is_read_when_the_keys_leave_the_overview_and_after_a_select(&mut self) -> anyhow::Result<()> {
        self.overview_wired(|s, w, _made| {
            s.redraw()?;
            s.set_focus(PaneFocus::Preview);
            s.redraw()?;
            s.redraw()?;
            ensure!(Self::overview_reads(w).is_empty(), "the hub was read when the keys came to the overview");
            s.set_focus(PaneFocus::NavTree);
            s.redraw()?;
            s.redraw()?;
            let reads = Self::overview_reads(w);
            ensure!(reads == [Some(7)], "the keys leaving read {reads:?}, not once after revision 7");
            s.redraw()?;
            ensure!(Self::overview_reads(w).is_empty(), "the hub was read again with no change");
            s.projects_told(w, A, SharedProjectsReply::Unchanged { revision: 7, suggested: vec![] })?;
            s.dispatch_fe_command(Some(&A.to_string()), FeCommand::ProjectsSelect { node: "ember".into(), open: false });
            let reads = Self::overview_reads(w);
            ensure!(reads == [Some(7)], "a select read {reads:?}");
            s.dispatch_fe_command(Some(&A.to_string()), FeCommand::ProjectsSelect { node: "nowhere".into(), open: false });
            ensure!(Self::overview_reads(w).is_empty(), "a select that moved nothing read the hub");
            Ok(())
        })
    }

    /// The command a page's select becomes moves the cursor of the window it is directed at and no other; a broadcast, a select
    /// outside the mode and one while the panes show move nothing; the focus does not move; a node is found by the first path
    /// to it and its row is opened or closed as asked.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_select_from_the_page_moves_the_cursor_of_its_own_window_only(&mut self) -> anyhow::Result<()> {
        use crate::net::identity::self_comm_handle;
        self.overview_wired(|s, w, _made| {
            s.redraw()?;
            let select = |target: Option<String>, node: &str, open: bool| sot_protocol::FeCommandEvt {
                v: 1,
                cmd: "projects_select".into(),
                args: serde_json::json!({ "node": node, "open": open }),
                target,
                target_serial: None,
            };
            let mut send = |s: &mut State, evt: sot_protocol::FeCommandEvt| -> anyhow::Result<()> {
                s.on_event(A.to_string(), sot_protocol::op::FE_COMMAND.to_string(), serde_json::to_value(&evt)?);
                Ok(())
            };
            // not this window's: another window's handle, a broadcast
            for (what, target) in [("another window's", Some("fe@elsewhere".to_string())), ("a broadcast", None)] {
                send(s, select(target, "atlas", true))?;
                ensure!(s.projects_cursor() == "projects:", "{what} select moved the cursor to {}", s.projects_cursor());
            }
            // this window's: the cursor goes to the node's row, open, and the focus stays
            send(s, select(Some(self_comm_handle()), "atlas", true))?;
            let row = s.nav.tree().rows().get(s.nav.tree().selected()).map(|r| (r.node.id.clone(), r.expanded));
            ensure!(row == Some(("projects:t/atlas".to_string(), true)), "the cursor is on {row:?}");
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree, "a select moved the focus");
            ensure!(Self::overview_reads(w) == [Some(7)], "the select did not read the hub");
            // a node part of two (Cinder, first under Delta), and a node with no parts, closed
            send(s, select(Some(self_comm_handle()), "cinder", true))?;
            ensure!(s.projects_cursor() == "projects:t/delta/cinder", "Cinder: the cursor is on {}", s.projects_cursor());
            ensure!(
                s.projects_rows().iter().any(|r| r == "      Cinder") && s.nav.tree().rows().iter().any(|r| r.node.id == "projects:t/delta#subprojects" && r.expanded),
                "Delta and its Subprojects were not opened: {:?}",
                s.projects_rows()
            );
            send(s, select(Some(self_comm_handle()), "ember", false))?;
            let row = s.nav.tree().rows().get(s.nav.tree().selected()).map(|r| (r.node.id.clone(), r.expanded));
            ensure!(row == Some(("projects:t/ember".to_string(), false)), "Ember: the cursor is on {row:?}");
            // an empty node is the root row, and a node nobody lists moves nothing
            send(s, select(Some(self_comm_handle()), "", false))?;
            ensure!(s.projects_cursor() == "projects:", "an empty node: the cursor is on {}", s.projects_cursor());
            send(s, select(Some(self_comm_handle()), "nowhere", true))?;
            ensure!(s.projects_cursor() == "projects:", "an unknown node moved the cursor to {}", s.projects_cursor());
            // while the panes show
            s.projects_follow_shown_session();
            s.redraw()?;
            let here = s.projects_cursor();
            ensure!(!s.overview_shown(), "the shown session's row kept the overview");
            send(s, select(Some(self_comm_handle()), "atlas", true))?;
            ensure!(s.projects_cursor() == here, "a select while the panes show moved the cursor to {}", s.projects_cursor());
            // outside the mode
            s.overview_cursor("projects:")?;
            s.enter_mode(Mode::Files);
            let was = s.nav.tree().selected();
            send(s, select(Some(self_comm_handle()), "atlas", true))?;
            ensure!(s.nav.mode() == Mode::Files && s.nav.tree().selected() == was, "a select outside the mode moved the Files cursor");
            Ok(())
        })
    }

    /// In this mode every change of the shown session puts the cursor on its row in the Sandbox, which opens, and so does the
    /// typing burst's move to the agent pane; where the tree lists no row for the session the cursor stays.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_switch_or_a_typing_burst_in_projects_mode_puts_the_cursor_on_the_shown_sessions_row(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wired(|s, _w, _made| {
            let row_of = |_: &State, id: &str| Some(id.to_string());
            // a switch, with the cursor elsewhere and the Sandbox shut
            s.overview_cursor("projects:t/delta")?;
            s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
            let want = row_of(s, "sessions:host-a:bravo-session");
            ensure!(want.is_some() && Some(s.projects_cursor()) == want, "after a switch the cursor is on {} ({:?})", s.projects_cursor(), want);
            // a session of the other computer
            s.switch_to_workspace(B.to_string(), Some("cobalt".into()), None, false);
            let want = row_of(s, "sessions:host-b:cobalt-session");
            ensure!(want.is_some() && Some(s.projects_cursor()) == want, "after a switch to the other computer the cursor is on {} ({:?})", s.projects_cursor(), want);
            // the typing burst from the tree, the cursor elsewhere
            s.overview_cursor("projects:t/delta")?;
            s.set_focus(PaneFocus::NavTree);
            s.typing_burst.person_acted();
            s.agent_pane.restore_snapshot_target(B.to_string(), Some("cobalt".into()));
            for c in "xyzz".chars() {
                page_chord(s, event_loop, sot_webview::Chord { ctrl: false, alt: false, shift: false, super_: false, key: sot_webview::ChordKey::Char(c) });
            }
            ensure!(s.focus_prompts.focus() == PaneFocus::Llm, "the burst did not reach the agent pane");
            ensure!(Some(s.projects_cursor()) == want, "after the burst the cursor is on {} ({:?})", s.projects_cursor(), want);
            // the window holds the shown session by its listed identity when it was reached so (a start-up restore, a switch from
            // a row): the row of that session is the shown one too
            s.switch_to_workspace(A.to_string(), Some("ws-bravo-0000".into()), Some("bravo-session".into()), false);
            ensure!(s.projects_cursor() == "sessions:host-a:bravo-session", "a switch by identity put the cursor on {}", s.projects_cursor());
            // the shown session's computer is not connected: its row is listed as before, and the cursor goes to it
            s.overview_cursor("projects:t/delta")?;
            s.hosts.host_connected.insert(B.to_string(), false);
            s.switch_to_workspace(B.to_string(), Some("cobalt".into()), None, false);
            ensure!(Some(s.projects_cursor()) == want, "with its computer away the cursor is on {}", s.projects_cursor());
            // a session its computer has not listed has no row: the cursor stays
            s.overview_cursor("projects:t/delta")?;
            s.switch_to_workspace(B.to_string(), Some("unlisted".into()), None, false);
            ensure!(s.projects_cursor() == "projects:t/delta", "a session with no row moved the cursor to {}", s.projects_cursor());
            Ok(())
        })
    }

    /// While the overview shows, `sot-fe shown` says the preview is covered, and the signature changes with it so it is reported.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_shown_report_is_covered_under_the_overview(&mut self) -> anyhow::Result<()> {
        self.overview_wired(|s, w, _made| {
            s.shown.connection(&A.to_string(), true);
            let row = s.selected.workspace_id().clone().unwrap_or_default();
            s.projects_follow_shown_session();
            s.redraw()?;
            let before = s.shown_signature_now(&row);
            let mut covered = |s: &mut State| -> anyhow::Result<bool> {
                let now = std::time::Instant::now();
                s.report_shown(now);
                s.report_shown(now + std::time::Duration::from_millis(600));
                let mut last = None;
                while let Ok(req) = w.sent[0].try_recv() {
                    if let OutgoingReq::FeShown(req) = req {
                        last = Some(req);
                    }
                }
                Ok(last.and_then(|r| r.row).ok_or_else(|| anyhow::anyhow!("nothing was reported"))?.covered)
            };
            let was_ephemeral = std::mem::replace(&mut s.ephemeral, false);
            ensure!(!covered(s)?, "the preview was reported covered while the panes show");
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            ensure!(s.overview_shown() && s.shown_signature_now(&row) != before, "the signature does not follow the overview");
            ensure!(covered(s)?, "the preview was reported as seen under the overview");
            s.ephemeral = was_ephemeral;
            Ok(())
        })
    }

    /// The overview through the real helper under X11: the page is loaded once and every move of the cursor, every change of the
    /// keys' place, reaches it as a new fragment of the same document (its script reports each `hashchange`); skipped where no
    /// helper is built beside this program, and a failure where `WEBVIEW_HELPER_REQUIRED` is set.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_overview_follows_the_cursor_through_the_helper_under_x11(&mut self) -> anyhow::Result<()> {
        #[cfg(target_os = "linux")]
        return self.overview_through_the_helper();
        #[cfg(not(target_os = "linux"))]
        Ok(())
    }

    /// `body` with the helper built before this test standing beside this program, where the window looks for it; skipped, saying
    /// so, where none is built, and a failure where `WEBVIEW_HELPER_REQUIRED` is set.
    #[cfg(target_os = "linux")]
    fn overview_beside_the_helper(&mut self, body: impl FnOnce(&mut Self) -> anyhow::Result<()>) -> anyhow::Result<()> {
        let exe = std::env::current_exe()?;
        let beside = exe.with_file_name("sot-webview");
        let _ = std::fs::remove_file(&beside);
        let built = exe.ancestors().skip(1).map(|dir| dir.join("sot-webview")).find(|p| p.is_file());
        let Some(built) = built else {
            ensure!(std::env::var_os("WEBVIEW_HELPER_REQUIRED").is_none(), "no sot-webview is built beside this test's target folder, and one is required");
            println!("SKIPPED: no sot-webview is built beside this test's target folder");
            return Ok(());
        };
        std::os::unix::fs::symlink(&built, &beside)?;
        let result = body(self);
        let _ = std::fs::remove_file(&beside);
        result
    }

    #[cfg(target_os = "linux")]
    fn overview_through_the_helper(&mut self) -> anyhow::Result<()> {
        use std::io::{Read, Write};
        use std::sync::{Arc, Mutex};
        self.overview_beside_the_helper(|this| {
            // a page server: the page asks `/seen` with its hash at its load and at each `hashchange`; every request is kept
            let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
            let port = listener.local_addr()?.port();
            let log: Arc<Mutex<Vec<String>>> = Arc::default();
            let kept = log.clone();
            std::thread::spawn(move || {
                for mut stream in listener.incoming().flatten() {
                    let mut head = [0u8; 4096];
                    let n = stream.read(&mut head).unwrap_or(0);
                    let line = String::from_utf8_lossy(&head[..n]).lines().next().unwrap_or_default().to_string();
                    kept.lock().unwrap().push(line.clone());
                    let body = if line.contains("/seen") {
                        String::new()
                    } else {
                        "<!doctype html><title>overview</title><body style=\"background:#06a\"><script>\
                         const tell = () => fetch('/seen?h=' + encodeURIComponent(location.hash));\
                         tell(); addEventListener('hashchange', tell);</script>overview"
                            .to_string()
                    };
                    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                }
            });
            let seen = |log: &Arc<Mutex<Vec<String>>>| -> Vec<String> {
                log.lock().unwrap().iter().filter_map(|l| l.split("/seen?h=").nth(1)?.split(' ').next().map(str::to_string)).collect()
            };
            let loads = |log: &Arc<Mutex<Vec<String>>>| log.lock().unwrap().iter().filter(|l| l.contains("/nonce/index.html")).count();
            this.overview_wired(|s, w, _made| {
                s.overview_page = PaneView::of_window(&s.window, &s.wake, PaneFocus::Preview);
                ensure!(s.overview_page.unavailable().is_none(), "the helper beside the program was not found: {:?}", s.overview_page.unavailable());
                s.overview_told(w, A, ProjectsPageReply::Granted(format!("http://127.0.0.1:{port}/nonce/index.html")))?;
                let wait = |what: &str, want: &[&str], s: &mut State| -> anyhow::Result<()> {
                    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
                    while seen(&log) != want {
                        ensure!(std::time::Instant::now() < end, "{what}: the page reported {:?}, not {want:?}", seen(&log));
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        s.redraw()?;
                    }
                    Ok(())
                };
                s.redraw()?;
                wait("the first show", &["%23projects"], s)?;
                s.overview_cursor("projects:t/delta")?;
                s.overview_settle()?;
                wait("Delta", &["%23projects", "%23project%3Ddelta"], s)?;
                ensure!(s.try_expand_projects_row(), "Delta did not open");
                s.overview_settle()?;
                wait("Delta open", &["%23projects", "%23project%3Ddelta", "%23project%3Ddelta%26open"], s)?;
                s.set_focus(PaneFocus::Preview);
                s.redraw()?;
                s.overview_settle()?;
                wait("the keys", &["%23projects", "%23project%3Ddelta", "%23project%3Ddelta%26open", "%23project%3Ddelta%26open%26keys"], s)?;
                // the mode left and entered: the same page, told that the keys left it and then the row of now
                s.enter_mode(Mode::Files);
                s.set_focus(PaneFocus::NavTree);
                s.redraw()?;
                let left = ["%23projects", "%23project%3Ddelta", "%23project%3Ddelta%26open", "%23project%3Ddelta%26open%26keys", "%23project%3Ddelta%26open"];
                wait("the mode left", &left, s)?;
                s.enter_mode(Mode::Projects);
                s.overview_cursor("projects:others")?;
                s.redraw()?;
                s.overview_settle()?;
                wait("the mode entered on Others", &[&left[..], &["%23others"]].concat(), s)?;
                ensure!(loads(&log) == 1, "the page was loaded {} times across the moves and the mode's end", loads(&log));
                Ok(())
            })
        })
    }

    /// The done test of the page that ships: the release's own Projects page in the window's own view. A small server gives the
    /// files of its folder and answers what the page posts from a made-up record, one project with one part. Every file is asked
    /// for and found, nothing is asked for at another address, the page reads the record, the projects and the sessions, and it
    /// goes on reading after the cursor moved to the project and opened it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_shipped_page_runs_in_the_overview_through_the_helper_under_x11(&mut self) -> anyhow::Result<()> {
        #[cfg(target_os = "linux")]
        return self.shipped_page_through_the_helper();
        #[cfg(not(target_os = "linux"))]
        Ok(())
    }

    /// The first click into the shipped page, the keys in the tree, does what was clicked. The window tells the page that it
    /// has the keys at the press, by the `&keys` of its address, and the page may draw again for it before the release: here the
    /// button is let go once the page has seen that address (well within the second the page holds a press for), and the link
    /// clicked is told to the window.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_first_click_into_the_shipped_page_from_the_tree_acts(&mut self) -> anyhow::Result<()> {
        #[cfg(target_os = "linux")]
        return self.first_click_into_the_shipped_page();
        #[cfg(not(target_os = "linux"))]
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn first_click_into_the_shipped_page(&mut self) -> anyhow::Result<()> {
        self.overview_beside_the_helper(|this| {
            let (port, log) = shipped_page::serve(sot_platform::host::paths::resource_dir("rust/backend/pages/projects"), true)?;
            this.overview_wired(|s, w, _made| {
                s.overview_page = PaneView::of_window(&s.window, &s.wake, PaneFocus::Preview);
                ensure!(s.overview_page.unavailable().is_none(), "the helper beside the program was not found: {:?}", s.overview_page.unavailable());
                s.overview_told(w, A, ProjectsPageReply::Granted(format!("http://127.0.0.1:{port}/nonce/index.html")))?;
                let last = |verb: &str| log.lock().unwrap().iter().rev().find(|a| a.verb.as_deref() == Some(verb)).map(|a| a.sent.clone());
                let hash = || last("probe.hash").and_then(|sent| sent["hash"].as_str().map(str::to_string)).unwrap_or_default();
                let wait = |what: &str, done: &dyn Fn() -> bool, s: &mut State| -> anyhow::Result<()> {
                    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
                    while !done() {
                        ensure!(std::time::Instant::now() < end, "{what} did not come: {:?}, the hub's answer {:?}", log.lock().unwrap(), s.overview.page());
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        s.redraw()?;
                    }
                    Ok(())
                };
                s.overview_cursor("projects:t/atlas")?;
                ensure!(s.try_expand_projects_row(), "Atlas did not open");
                s.overview_settle()?;
                // everything the page draws from has been answered, so the link lies where it was last told
                wait("a read after the first", &|| last("shared.read").is_some_and(|sent| !sent["after"].is_null()), s)?;
                wait("the sessions", &|| last("states").is_some(), s)?;
                wait("the link", &|| last("probe.link").is_some(), s)?;
                ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && !hash().contains("&keys"), "the keys are not in the tree: {}", hash());
                let link = last("probe.link").unwrap_or_default();
                let (cells, c) = (s.overview_cells().0, &s.canvas);
                let window = s.window.inner_position()?;
                let at = |origin: f32, cell: u16, size: f32, inside: &str| (origin + f32::from(cell) * size).ceil() as i32 + link[inside].as_f64().unwrap_or(-1.0) as i32;
                let (x, y) = (window.x + at(c.origin_x(), cells.x, c.cell_w(), "x"), window.y + at(c.origin_y(), cells.y, c.cell_h(), "y"));
                let pointer = shipped_page::Pointer::open()?;
                pointer.at(x, y);
                pointer.button(true);
                let told = wait("the keys in the page's address", &|| hash().ends_with("&open&keys"), s);
                pointer.button(false);
                told?;
                let acted = wait("the link's act", &|| last("select").is_some(), s);
                pointer.at(0, 0);
                acted?;
                let sent = last("select").unwrap_or_default();
                ensure!(sent["node"] == "beacon" && sent["open"] == true, "the link of Beacon told the window {sent}");
                Ok(())
            })
        })
    }

    #[cfg(target_os = "linux")]
    fn shipped_page_through_the_helper(&mut self) -> anyhow::Result<()> {
        use std::collections::BTreeSet;
        use std::sync::{Arc, Mutex};
        let folder = sot_platform::host::paths::resource_dir("rust/backend/pages/projects");
        let shipped = std::fs::read_dir(&folder)?.map(|e| Ok(e?.file_name().to_string_lossy().into_owned())).collect::<std::io::Result<BTreeSet<String>>>()?;
        self.overview_beside_the_helper(|this| {
            let (port, log) = shipped_page::serve(folder, false)?;
            let files = |log: &Arc<Mutex<Vec<shipped_page::Asked>>>| -> BTreeSet<String> { log.lock().unwrap().iter().filter(|a| a.verb.is_none()).map(|a| a.path.clone()).collect() };
            let reads = |log: &Arc<Mutex<Vec<shipped_page::Asked>>>, verb: &str, after: Option<u64>| {
                log.lock().unwrap().iter().filter(|a| a.verb.as_deref() == Some(verb) && (after.is_none() || a.after == after)).count()
            };
            this.overview_wired(|s, w, _made| {
                s.overview_page = PaneView::of_window(&s.window, &s.wake, PaneFocus::Preview);
                ensure!(s.overview_page.unavailable().is_none(), "the helper beside the program was not found: {:?}", s.overview_page.unavailable());
                s.overview_told(w, A, ProjectsPageReply::Granted(format!("http://127.0.0.1:{port}/nonce/index.html")))?;
                let wait = |what: &str, done: &dyn Fn() -> bool, s: &mut State| -> anyhow::Result<()> {
                    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
                    while !done() {
                        ensure!(std::time::Instant::now() < end, "{what} did not come: {:?}, the hub's answer {:?}", log.lock().unwrap(), s.overview.page());
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        s.redraw()?;
                    }
                    Ok(())
                };
                s.redraw()?;
                wait("every file of the page", &|| files(&log).is_superset(&shipped), s)?;
                for verb in ["shared.read", "shared.projects", "states"] {
                    wait(verb, &|| reads(&log, verb, None) > 0, s)?;
                }
                // a read that carries the record's revision is one made by a page that took the answer before it
                wait("a read after the first", &|| reads(&log, "shared.read", Some(shipped_page::REVISION)) > 0, s)?;
                s.overview_cursor("projects:t/atlas")?;
                s.overview_settle()?;
                ensure!(s.try_expand_projects_row(), "Atlas did not open");
                s.overview_settle()?;
                let before = reads(&log, "shared.read", Some(shipped_page::REVISION));
                wait("a read after the cursor opened Atlas", &|| reads(&log, "shared.read", Some(shipped_page::REVISION)) > before + 1, s)?;
                ensure!(s.overview_shown(), "the overview went");
                ensure!(files(&log) == shipped, "the files asked for are {:?}, not the page's {shipped:?}", files(&log));
                let asked = log.lock().unwrap();
                let strange: Vec<_> = asked.iter().filter(|a| !a.found || a.host != format!("127.0.0.1:{port}")).collect();
                ensure!(strange.is_empty(), "not found, or at another address: {strange:?}");
                Ok(())
            })
        })
    }
}

/// The stand-in for the hub's page server in the shipped page's own tests, and the pointer that clicks in it.
#[cfg(target_os = "linux")]
mod shipped_page {
    use serde_json::{json, Value};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::sync::{Arc, Mutex};

    /// The made-up record's revision.
    pub(super) const REVISION: u64 = 7;

    /// One request: a file's name, or the verb a post to the page's own address carried with its `after`.
    #[derive(Debug, Clone)]
    pub(super) struct Asked {
        pub(super) path: String,
        pub(super) host: String,
        pub(super) verb: Option<String>,
        pub(super) after: Option<u64>,
        pub(super) sent: Value,
        pub(super) found: bool,
    }

    /// Added to the end of the page's last script where a test clicks in it: it posts the page's address at each change, once
    /// the page's own listener has run, and where Beacon's link lies, in the view's pixels, each time that changed; the link is
    /// scrolled into view first, as a person does in a window this small.
    const PROBE: &str = r#"
;(() => {
  const tell = (verb, more) => fetch(location.pathname + location.search, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ verb, ...more }) });
  addEventListener('hashchange', () => tell('probe.hash', { hash: location.hash }));
  let was = '';
  setInterval(() => {
    const link = [...document.querySelectorAll('.cd-ph-links .cd-ln')].find((b) => b.textContent.includes('Beacon'));
    if (!link) return;
    if (!was) link.scrollIntoView({ block: 'center' });
    const r = link.getBoundingClientRect(), at = { x: (r.x + r.width / 2) * devicePixelRatio, y: (r.y + r.height / 2) * devicePixelRatio };
    if (JSON.stringify(at) !== was) { was = JSON.stringify(at); tell('probe.link', at); }
  }, 50);
})();
"#;

    /// Serves the page's folder on a port of its own, with the probe where `probe` says so: the port, and every request.
    pub(super) fn serve(folder: std::path::PathBuf, probe: bool) -> std::io::Result<(u16, Arc<Mutex<Vec<Asked>>>)> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let log: Arc<Mutex<Vec<Asked>>> = Arc::default();
        let kept = log.clone();
        std::thread::spawn(move || {
            // a thread for each connection: a browser opens several, and one that sends nothing yet holds no other
            for stream in listener.incoming().flatten() {
                let (kept, folder) = (kept.clone(), folder.clone());
                std::thread::spawn(move || answer(stream, &folder, &kept, probe));
            }
        });
        Ok((port, log))
    }

    /// The pointer of the X server this window is on, moved and pressed as a mouse does it.
    pub(super) struct Pointer {
        xlib: x11_dl::xlib::Xlib,
        xtest: x11_dl::xtest::Xf86vmode,
        display: *mut x11_dl::xlib::Display,
    }

    impl Pointer {
        pub(super) fn open() -> anyhow::Result<Pointer> {
            let (xlib, xtest) = (x11_dl::xlib::Xlib::open()?, x11_dl::xtest::Xf86vmode::open()?);
            // SAFETY: a null name is the display of the environment; the answer is checked before any use.
            let display = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
            anyhow::ensure!(!display.is_null(), "the X display did not open");
            Ok(Pointer { xlib, xtest, display })
        }

        pub(super) fn at(&self, x: i32, y: i32) {
            // SAFETY: the display is open until this drops.
            unsafe {
                (self.xtest.XTestFakeMotionEvent)(self.display, -1, x, y, 0);
                (self.xlib.XSync)(self.display, 0);
            }
        }

        pub(super) fn button(&self, down: bool) {
            // SAFETY: as in `at`.
            unsafe {
                (self.xtest.XTestFakeButtonEvent)(self.display, 1, i32::from(down), 0);
                (self.xlib.XSync)(self.display, 0);
            }
        }
    }

    impl Drop for Pointer {
        fn drop(&mut self) {
            // SAFETY: opened in `open`, closed once.
            unsafe { (self.xlib.XCloseDisplay)(self.display) };
        }
    }

    /// Answers one connection's one request from the page's folder, or from the record, and keeps what was asked.
    fn answer(stream: std::net::TcpStream, folder: &std::path::Path, kept: &Mutex<Vec<Asked>>, probe: bool) {
        let mut stream = BufReader::new(stream);
        let (mut line, mut host, mut length) = (String::new(), String::new(), 0);
        if stream.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        loop {
            let mut head = String::new();
            if stream.read_line(&mut head).unwrap_or(0) == 0 || head.trim().is_empty() {
                break;
            }
            if let Some((name, value)) = head.split_once(':') {
                match name.to_ascii_lowercase().as_str() {
                    "host" => host = value.trim().to_string(),
                    "content-length" => length = value.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
        let mut words = line.split(' ');
        let (method, target) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        // the query, which is the window's word to the page, names no file
        let path = target.strip_prefix("/nonce/").unwrap_or(target).split('?').next().unwrap_or_default().to_string();
        let mut asked = Asked { path, host, verb: None, after: None, sent: Value::Null, found: false };
        let mut body = Vec::new();
        let mut kind = "application/json";
        if method == "POST" {
            let mut sent = vec![0; length];
            let _ = stream.read_exact(&mut sent);
            let sent: Value = serde_json::from_slice(&sent).unwrap_or_default();
            asked.verb = Some(sent["verb"].as_str().unwrap_or_default().to_string());
            asked.after = sent["after"].as_u64();
            if let Some(answer) = said(asked.verb.as_deref().unwrap_or_default(), asked.after) {
                (asked.found, body) = (asked.path == "index.html", answer.to_string().into_bytes());
            }
            asked.sent = sent;
        } else if let Some(file) = Some(folder.join(&asked.path)).filter(|_| !asked.path.contains('/')).and_then(|p| std::fs::read(p).ok()) {
            (asked.found, body) = (true, file);
            if probe && asked.path == "page.js" {
                body.extend_from_slice(PROBE.as_bytes());
            }
            kind = match asked.path.rsplit('.').next() {
                Some("html") => "text/html; charset=utf-8",
                Some("css") => "text/css; charset=utf-8",
                _ => "text/javascript; charset=utf-8",
            };
        }
        let status = if asked.found { "200 OK" } else { "404 Not Found" };
        kept.lock().unwrap().push(asked);
        let stream = stream.get_mut();
        let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        let _ = stream.write_all(&body);
    }

    /// The record's answer to a verb: the project Atlas, its part Beacon, a goal and a task; no session.
    fn said(verb: &str, after: Option<u64>) -> Option<Value> {
        let record = |kind: &str, id: &str, fields: Value| json!({ "kind": kind, "id": id, "fields": fields, "made": { "position": 10, "at": 1_900_000_000, "for": "m-a" }, "changed": {} });
        Some(match verb {
            "select" | "probe.hash" | "probe.link" => json!({ "ok": true }),
            "states" => json!({ "ok": true, "rows": [], "reply_scope": { "scope": "all" }, "shared": true, "replies": [] }),
            "shared.read" | "shared.projects" if after == Some(REVISION) => json!({ "ok": true, "revision": REVISION, "unchanged": true, "connected": true }),
            "shared.projects" => json!({
                "ok": true, "revision": REVISION, "server_revision": 10, "connected": true, "workspace": "ws", "chosen": true, "top": ["atlas"], "others": [],
                "nodes": { "atlas": { "name": "Atlas", "type": "project", "parts": ["beacon"] }, "beacon": { "name": "Beacon", "type": "project", "parts": [] } },
            }),
            "shared.read" => json!({
                "ok": true, "revision": REVISION, "server_revision": 10, "connected": true, "connection_changed_at": 1_900_000_000, "workspace": "ws",
                "me": { "member": "m-a", "name": "" }, "names": {}, "waiting": [], "conflicts": [], "refused": [],
                "settable": { "node": ["type", "name", "state"], "goal": ["node", "title", "state"], "task": ["node", "title", "goal", "state"], "link": ["node", "to", "type", "state"] },
                "records": [
                    record("node", "ws", json!({ "type": "workspace", "name": "Demo lab" })),
                    record("node", "atlas", json!({ "type": "project", "name": "Atlas" })),
                    record("right", "r-atlas", json!({ "node": "atlas", "holder": "m-a", "level": "manage" })),
                    record("node", "beacon", json!({ "type": "project", "name": "Beacon" })),
                    record("right", "r-beacon", json!({ "node": "beacon", "holder": "m-a", "level": "manage" })),
                    record("link", "l-beacon", json!({ "node": "beacon", "to": "atlas", "type": "part_of" })),
                    record("goal", "g-1", json!({ "node": "atlas", "title": "Chart the coast", "state": "open" })),
                    record("task", "t-1", json!({ "node": "atlas", "title": "Measure the first bay", "goal": "g-1", "state": "open" })),
                ],
            }),
            _ => return None,
        })
    }
}
