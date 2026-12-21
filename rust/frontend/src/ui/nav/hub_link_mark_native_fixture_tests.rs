use super::*;
use crate::net::transport::{IncomingEvt, OutgoingReq, ResolvedDial};
use sot_protocol::LinkDown;

impl State {
    /// The hub link's mark from the window's own event queue to the Sessions list. A connected daemon is asked for its
    /// state at once; one that says its own link is down gets the mark on its row and another that says nothing gets
    /// none; the same daemon saying nothing later takes the mark off, and the end of its connection and a reconnect
    /// leave none.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_hub_link_mark_is_drawn_for_a_computer_whose_link_is_down(&mut self) -> anyhow::Result<()> {
        let (far, quiet) = ("<link-far>".to_string(), "<link-quiet>".to_string());
        let (far_tx, mut far_rx) = tokio::sync::mpsc::unbounded_channel();
        let (quiet_tx, _quiet_rx) = tokio::sync::mpsc::unbounded_channel();
        let (events, receiver) = std::sync::mpsc::channel();
        let saved = (
            std::mem::replace(&mut self.conns, vec![(far.clone(), far_tx), (quiet.clone(), quiet_tx)]),
            std::mem::replace(&mut self.evt_rx, receiver),
            std::mem::take(&mut self.hub_link_marks),
        );
        let result = self.hub_link_mark_run(&far, &quiet, &events, &mut far_rx);
        (self.conns, self.evt_rx, self.hub_link_marks) = saved;
        result
    }

    fn hub_link_mark_run(
        &mut self,
        far: &HostKey,
        quiet: &HostKey,
        events: &std::sync::mpsc::Sender<(HostKey, IncomingEvt)>,
        far_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
    ) -> anyhow::Result<()> {
        let send = |host: &HostKey, evt: IncomingEvt| events.send((host.clone(), evt)).map_err(|_| anyhow::anyhow!("the fixture's event channel closed"));
        let hello = || IncomingEvt::Connected {
            session_id: "session".into(), revision: 0, host: None, project_root: None, proxy: false,
            resolved: ResolvedDial::Relay("/nonexistent/relay.sock".into()), backend_version: "test".into(), repl_running: Vec::new(),
            repl_text: Vec::new(), posts_as_person: true, keeps_page_slots: false, keeps_projects: false,
        };
        let label = |state: &mut Self, host: &HostKey| -> anyhow::Result<String> {
            state.drain_events();
            let (_, hosts) = state.build_sessions_tree();
            hosts.into_iter().find(|n| n.id == format!("sessions:host:{host}")).map(|n| n.label).ok_or_else(|| anyhow::anyhow!("no row for {host}"))
        };
        let mark = "[no hub link]";
        let says_down = || IncomingEvt::HubLink { down: Some(LinkDown { since: 1_766_239_380, tries: 2 }) };

        send(far, hello())?;
        send(quiet, hello())?;
        let before = label(self, far)?;
        anyhow::ensure!(!before.contains("no hub link"), "a mark before any word: {before:?}");
        let mut asked = 0;
        while let Ok(req) = far_rx.try_recv() {
            asked += usize::from(matches!(req, OutgoingReq::VersionQuery));
        }
        anyhow::ensure!(asked == 1, "a connected daemon was asked {asked} times for its link's state, not once");

        send(far, says_down())?;
        send(quiet, IncomingEvt::HubLink { down: None })?;
        let (down, silent) = (label(self, far)?, label(self, quiet)?);
        anyhow::ensure!(down.contains(mark), "a down link drew {down:?}");
        // The row as the default 36-column navigation pane draws it, `> > ` before the label: the whole tag is on screen.
        let width = 4 + unicode_width::UnicodeWidthStr::width(down.as_str());
        anyhow::ensure!(width <= 36, "the row is {width} columns wide at 36: {down:?}");
        anyhow::ensure!(!silent.contains("no hub link"), "a silent daemon drew {silent:?}");

        send(far, IncomingEvt::HubLink { down: None })?;
        let back = label(self, far)?;
        anyhow::ensure!(!back.contains("no hub link"), "the mark outlived the link's return: {back:?}");

        send(far, says_down())?;
        send(far, IncomingEvt::Disconnected { reason: "the connection ended".into(), refused: false })?;
        let gone = label(self, far)?;
        send(far, hello())?;
        let again = label(self, far)?;
        anyhow::ensure!(!gone.contains("no hub link") && !again.contains("no hub link"), "the mark outlived its connection: {gone:?}, then {again:?}");
        Ok(())
    }
}
