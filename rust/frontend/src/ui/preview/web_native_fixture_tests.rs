//! The preview's web page's State fixtures: the ask for its grant, the reply and what the pane decides, driven on a native
//! State (a `State` exists only inside a native window; they run in the window_minimized target's fixtures child,
//! `ui/app/native_children.rs`).

use super::*;
use crate::ui::preview::web::PaneWeb;

const HUB: &str = crate::ui::home_drive::native_fixture::HUB;
const URL: &str = "http://127.0.0.1:1236/nonce/a.html";
/// The fixture's first row, whose project root the window knows.
const FILE: &str = "/projects/project/site/a.html";

type Sent = tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>;

/// The `docs.open` asks sent since the last call, in order; the window's other requests are not the glue's.
fn docs_asks(sent: &mut Sent) -> Vec<OutgoingReq> {
    std::iter::from_fn(|| sent.try_recv().ok()).filter(|req| matches!(req, OutgoingReq::DocsOpen { .. })).collect()
}

impl State {
    /// The window as a hub with two listed sessions, the first selected, an html file installed in its preview, and a
    /// pane page owner of the given kind.
    pub(in crate::ui) fn pane_web_fixture(&mut self, available: bool) -> Sent {
        let (sent, _made) = self.home_fixture(None);
        self.pane_web = PaneWeb::new(available);
        self.preview_source.install("text/html".into(), b"<p>a".to_vec(), Some("files:site/a.html".into()), None, None);
        sent
    }

    /// A new html file asks the `preview` slot's grant of its row's computer, with no reply scope and no shared right, once;
    /// the grant makes the pane decide on the page; another row's pane decides on none; a computer whose daemon keeps no page
    /// place is asked nothing.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_new_html_file_asks_the_preview_grant_on_its_rows_host(&mut self) -> Result<()> {
        let mut sent = self.pane_web_fixture(true);
        self.sync_pane_web();
        self.sync_pane_web();
        let asked = docs_asks(&mut sent);
        anyhow::ensure!(
            matches!(asked.as_slice(), [OutgoingReq::DocsOpen { path, direct: sot_protocol::ReplyScope::None, shared: false, slot: sot_protocol::PageSlot::Preview }] if path == FILE),
            "the asks were {asked:?}: one was due, for the file, with no scope and no shared right"
        );
        anyhow::ensure!(self.preview_shows().md && !self.preview_shows().web, "the text did not show until the grant");
        self.on_pane_opened(HUB.to_string(), Ok(URL.to_string()));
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
        let mut sent = self.pane_web_fixture(true);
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
        let mut sent = self.pane_web_fixture(false);
        self.sync_pane_web();
        anyhow::ensure!(docs_asks(&mut sent).is_empty(), "an html file asked for a grant where no view can be made");
        anyhow::ensure!(self.preview_shows().md && !self.preview_shows().web, "the text did not show");
        Ok(())
    }
}
