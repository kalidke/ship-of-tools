//! The Projects mode on the window's real `State`: the mode's rows from the hub's answer and every connected computer's
//! sessions, its status words, its keys. A `State` exists only inside a native window; these run in the window_minimized
//! target's fixtures child (`ui/app/native_children.rs`). The hub's answers and the computers' replies go in through the
//! window's own event queue, and the keys through its own key path.

use super::*;
use crate::net::transport::{IncomingEvt, ProjectNode, ProjectsRead, SharedProjectsReply};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::send_key;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

type Events = std::sync::mpsc::Sender<(HostKey, IncomingEvt)>;
type Sent = tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>;

pub(super) const A: &str = "host-a";
pub(super) const B: &str = "host-b";

fn part(name: &str, kind: &str, parts: &[&str]) -> ProjectNode {
    ProjectNode { name: name.to_string(), kind: kind.to_string(), parts: parts.iter().map(|p| p.to_string()).collect(), ..ProjectNode::default() }
}

/// A made-up answer: the person's top level is Delta, Atlas and Ember (a paper); Atlas and Beacon are parts of each other (a
/// cycle); Cinder is a part of Atlas and of Delta; Flint is listed under Others.
pub(super) fn answer(revision: u64) -> ProjectsRead {
    ProjectsRead {
        revision,
        server_revision: Some(10),
        connected: true,
        workspace: "7f3a9c01d5e24b68a0c3f1e9b2d47a56".to_string(),
        workspace_name: "Demo lab".to_string(),
        chosen: true,
        top: ["delta", "atlas", "ember"].map(String::from).to_vec(),
        others: vec!["flint".to_string()],
        suggested: vec![],
        nodes: [
            ("atlas", part("Atlas", "project", &["beacon", "cinder"])),
            ("beacon", part("Beacon", "project", &["atlas"])),
            ("cinder", part("Cinder", "project", &[])),
            ("delta", part("Delta", "project", &["cinder"])),
            ("ember", part("Ember", "paper", &[])),
            ("flint", part("Flint", "project", &["beacon"])),
        ]
        .into_iter()
        .map(|(id, node)| (id.to_string(), node))
        .collect(),
        ..ProjectsRead::default()
    }
}

/// The two made-up computers, their requests and the window's event queue, with what the fixture replaced.
pub(super) struct Wired {
    pub(super) sent: [Sent; 2],
    pub(super) events: Events,
    saved: (Vec<(HostKey, tokio::sync::mpsc::UnboundedSender<OutgoingReq>)>, std::sync::mpsc::Receiver<(HostKey, IncomingEvt)>, crate::ui::drawer::monitor::MonitorPane),
}

impl Wired {
    /// An event of a computer into the window's queue, for the next drain.
    pub(super) fn tell(&self, host: &str, event: IncomingEvt) -> anyhow::Result<()> {
        self.events.send((host.to_string(), event)).map_err(|_| anyhow::anyhow!("the event queue closed"))
    }
}

impl State {
    /// Two connected computers, `host-a` listing two sessions and `host-b` two, one labelled as one of `host-a`'s, the declared hub `hub` (a computer the
    /// window dials or not), the navigation pane holding the keys; `body` runs and the window is put back as it was.
    pub(super) fn projects_wired(&mut self, hub: &str, body: impl FnOnce(&mut Self, &mut Wired) -> anyhow::Result<()>) -> anyhow::Result<()> {
        // A window in a known state: a hub, no page shown, the keys the navigation pane's.
        let _ = self.pane_web_fixture(true);
        self.forget_projects_tree();
        let ((tx_a, rx_a), (tx_b, rx_b)) = (tokio::sync::mpsc::unbounded_channel(), tokio::sync::mpsc::unbounded_channel());
        let (events, receiver) = std::sync::mpsc::channel();
        let saved = (
            std::mem::replace(&mut self.conns, vec![(A.to_string(), tx_a), (B.to_string(), tx_b)]),
            std::mem::replace(&mut self.evt_rx, receiver),
            std::mem::replace(&mut self.monitor, crate::ui::drawer::monitor::MonitorPane::new(Some(hub.to_string()))),
        );
        let mut wired = Wired { sent: [rx_a, rx_b], events, saved };
        for host in [A, B] {
            self.hosts.host_connected.insert(host.to_string(), true);
        }
        let (a, b) = (
            ["alpha", "bravo"].map(|slug| crate::ui::nav::ws_info(slug, &format!("{slug}-session"))).to_vec(),
            // The second computer lists a session labelled as one of the first's.
            vec![crate::ui::nav::ws_info("cobalt", "cobalt-session"), crate::ui::nav::ws_info("alpha", "alpha-session")],
        );
        self.on_workspaces(A.to_string(), a);
        self.on_workspaces(B.to_string(), b);
        // An earlier fixture's prompt would take the keys.
        let _ = self.focus_prompts.cancel();
        self.set_focus(PaneFocus::NavTree);
        self.typing_burst.person_acted();
        let result = body(self, &mut wired);
        self.projects = Default::default();
        for host in [A, B] {
            self.on_workspaces(host.to_string(), Vec::new());
            self.hosts.host_connected.remove(host);
        }
        self.forget_projects_tree();
        (self.conns, self.evt_rx, self.monitor) = wired.saved;
        result
    }

    /// Files mode, with no tree of the Projects mode parked: a fixture's openings, or those of one that pressed every key.
    fn forget_projects_tree(&mut self) {
        self.enter_mode(Mode::Projects);
        self.nav.clear_active();
        self.enter_mode(Mode::Files);
    }

    /// The hub's answer, or a computer's, through the window's own event queue.
    pub(super) fn projects_told(&mut self, wired: &Wired, host: &str, reply: SharedProjectsReply) -> anyhow::Result<()> {
        wired.events.send((host.to_string(), IncomingEvt::SharedProjects { reply })).map_err(|_| anyhow::anyhow!("the event queue closed"))?;
        self.drain_events();
        Ok(())
    }

    /// The rows the pane holds, one string each: two spaces for each level, then the label.
    pub(super) fn projects_rows(&self) -> Vec<String> {
        self.nav.tree().rows().iter().map(|r| format!("{}{}", "  ".repeat(r.depth), r.node.label)).collect()
    }

    /// The cursor on the row with this identity.
    fn projects_cursor_on(&mut self, id: &str) -> anyhow::Result<()> {
        let at = self.nav.tree().rows().iter().position(|r| r.node.id == id);
        let at = at.ok_or_else(|| anyhow::anyhow!("no row {id}: {:?}", self.nav.tree().rows().iter().map(|r| r.node.id.clone()).collect::<Vec<_>>()))?;
        self.nav.select(at);
        Ok(())
    }

    /// The identity of the row the cursor is on.
    pub(super) fn projects_cursor(&self) -> String {
        self.nav.tree().rows().get(self.nav.tree().selected()).map(|r| r.node.id.clone()).unwrap_or_default()
    }

    /// Everything the hub's connection was sent, in order, left unread by no one, but for the window's presence, which goes out on a clock of
    /// its own.
    pub(super) fn projects_requests(sent: &mut Sent) -> Vec<OutgoingReq> {
        std::iter::from_fn(|| sent.try_recv().ok()).filter(|r| !matches!(r, OutgoingReq::FePresence)).collect()
    }

    /// The reads of the project tree among a computer's requests, each with the revision it carried.
    pub(super) fn projects_reads(sent: &mut Sent) -> Vec<Option<u64>> {
        Self::projects_requests(sent).into_iter().filter_map(|r| if let OutgoingReq::SharedProjects { after } = r { Some(after) } else { None }).collect()
    }

    /// The key as the window's key path takes it.
    fn projects_press(&mut self, event_loop: &ActiveEventLoop, key: Key, shift: bool) {
        send_key(self, event_loop, key, Modifiers { shift, ..Modifiers::default() }, false);
    }

    pub(super) fn projects_arrow(&mut self, event_loop: &ActiveEventLoop, key: NamedKey) {
        self.projects_press(event_loop, Key::Named(key), false);
    }

    /// The done test. The person presses `p` in the navigation pane: the hub is asked once with no revision and no other
    /// computer is asked; until it answers the root says so and the Sandbox is there; its answer lists the person's top
    /// level in the answer's order, then Others, then the Sandbox, which opens onto every connected computer's
    /// sessions (the Sessions tree's own rows); another computer's answer is not the hub's and changes nothing.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_projects_mode_lists_the_persons_top_level_then_other_projects_then_every_session_in_the_sandbox(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> anyhow::Result<()> {
        self.projects_wired(A, |s, w| {
            s.projects_press(event_loop, Key::Character("p".into()), false);
            anyhow::ensure!(s.nav.mode() == Mode::Projects, "p did not enter the mode: {:?}", s.nav.mode());
            let reads = (Self::projects_reads(&mut w.sent[0]), Self::projects_reads(&mut w.sent[1]));
            anyhow::ensure!(reads == (vec![None], vec![]), "the reads were {reads:?}, not one to the hub with no revision");
            let waiting = s.projects_rows();
            anyhow::ensure!(waiting == ["Projects · reading the hub", "  Sandbox"], "before the answer: {waiting:?}");

            s.projects_told(w, B, SharedProjectsReply::Tree(ProjectsRead { top: vec!["ember".into()], ..answer(3) }))?;
            anyhow::ensure!(s.projects_rows() == waiting, "a computer that is not the hub changed the rows: {:?}", s.projects_rows());
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            let listed = s.projects_rows();
            anyhow::ensure!(
                listed == ["Projects · Demo lab", "  Delta", "  Atlas", "  Ember · paper", "  Others", "  Sandbox"],
                "the answer's rows: {listed:?}"
            );
            anyhow::ensure!(s.nav.tree().rows()[0].expanded, "the root is not open");

            for _ in 0..5 {
                s.projects_arrow(event_loop, NamedKey::ArrowDown);
            }
            anyhow::ensure!(s.projects_cursor() == "projects:sandbox", "the cursor is on {}", s.projects_cursor());
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            // Two computers list sessions, two of them labelled alike: the Sandbox lists the computers, each as the Sessions
            // tree draws it, and a session is beneath its computer once that is open.
            let (host_a, host_b) = (s.session_host_node(&A.to_string()).label, s.session_host_node(&B.to_string()).label);
            let computers = s.projects_rows();
            anyhow::ensure!(
                computers[5..] == ["  Sandbox".to_string(), format!("    {host_a}"), format!("    {host_b}")],
                "the Sandbox holds {:?}, not the two computers",
                &computers[5..]
            );
            s.projects_arrow(event_loop, NamedKey::ArrowDown);
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            for _ in 0..3 {
                s.projects_arrow(event_loop, NamedKey::ArrowDown);
            }
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            let with_sessions = s.projects_rows();
            anyhow::ensure!(
                with_sessions[5..]
                    == ["  Sandbox", &format!("    {host_a}"), "      alpha", "      bravo", &format!("    {host_b}"), "      cobalt", "      alpha"].map(String::from),
                "the Sandbox holds {:?}, not every computer's sessions",
                &with_sessions[5..]
            );
            let own: Vec<String> = [A, B].iter().flat_map(|h| session_rows(&h.to_string(), s.row_directory.rows(h).unwrap_or_default())).map(|n| n.id).collect();
            let held: Vec<String> = s.nav.tree().rows().iter().filter(|r| r.node.kind == "session").map(|r| r.node.id.clone()).collect();
            anyhow::ensure!(held == own && own.len() == 4, "the Sandbox's rows {held:?} are not the Sessions tree's own {own:?}");
            anyhow::ensure!(
                s.nav.tree().rows().iter().filter(|r| r.node.kind == "session").all(|r| r.node.payload.get("host").is_some()),
                "the Sandbox's rows are not the Sessions tree's own session rows"
            );
            Ok(())
        })
    }

    /// The status words: a declared hub the window does not dial says so on the root and is asked nothing, the Sandbox still
    /// listing the sessions; the hub's answers say what each kind is, in words; `unchanged` keeps the rows and a later entry
    /// carries the held revision.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_root_row_says_why_the_hub_gave_no_tree_and_unchanged_keeps_the_rows(&mut self) -> anyhow::Result<()> {
        self.projects_wired("hub-z", |s, w| {
            s.enter_mode(Mode::Projects);
            let rows = s.projects_rows();
            anyhow::ensure!(rows == ["Projects · the hub hub-z is not connected from this window", "  Sandbox"], "a hub not dialed: {rows:?}");
            anyhow::ensure!(s.nav.tree().rows()[1].node.has_children, "the Sandbox lists no sessions");
            let asked = (Self::projects_reads(&mut w.sent[0]), Self::projects_reads(&mut w.sent[1]));
            anyhow::ensure!(asked == (vec![], vec![]), "a computer was asked for the tree while the hub is not dialed: {asked:?}");
            Ok(())
        })?;
        self.projects_wired(A, |s, w| {
            s.enter_mode(Mode::Projects);
            let _ = Self::projects_requests(&mut w.sent[0]);
            for (reply, words, tree) in [
                (SharedProjectsReply::Unsupported, "Projects · the hub's daemon is older than this mode", false),
                (SharedProjectsReply::NotJoined("no shared workspace is joined here;\nrun `sotd shared join`".into()), "Projects · no shared workspace is joined here; run `sotd shared join`", false),
                (SharedProjectsReply::Refused("the server refused the read".into()), "Projects · the server refused the read", false),
                (SharedProjectsReply::Tree(ProjectsRead { connected: false, ..answer(5) }), "Projects · Demo lab · the hub's link to the server is down; this may be out of date", true),
                (SharedProjectsReply::Tree(answer(7)), "Projects · Demo lab", true),
            ] {
                s.projects_told(w, A, reply)?;
                let rows = s.projects_rows();
                anyhow::ensure!(rows[0] == words, "the root says {:?}, not {words:?}", rows[0]);
                anyhow::ensure!((rows.len() > 2) == tree, "the rows beneath {words:?}: {rows:?}");
                anyhow::ensure!(rows.last().map(String::as_str) == Some("  Sandbox"), "no Sandbox beneath {words:?}: {rows:?}");
            }
            let held = s.projects_rows();
            // Another mode, then the mode again: the read carries the revision held, and `unchanged` keeps every row.
            s.enter_mode(Mode::Sessions);
            let _ = Self::projects_requests(&mut w.sent[0]);
            s.enter_mode(Mode::Projects);
            let reads = Self::projects_reads(&mut w.sent[0]);
            anyhow::ensure!(reads == [Some(7)], "the second entry read {reads:?}, not once after revision 7");
            s.projects_told(w, A, SharedProjectsReply::Unchanged { revision: 7, suggested: vec![] })?;
            anyhow::ensure!(s.projects_rows() == held, "unchanged changed the rows: {:?}", s.projects_rows());
            // The hub's connection coming up asks again, as a read a connection's end left unanswered gives no event.
            let _ = Self::projects_requests(&mut w.sent[0]);
            s.read_projects_of(&A.to_string());
            let again = Self::projects_reads(&mut w.sent[0]);
            anyhow::ensure!(again == [Some(7)], "the hub's reconnect read {again:?}");
            Ok(())
        })
    }

    /// A computer's connection going down or coming up, through the window's own event queue.
    pub(super) fn projects_connection(&mut self, wired: &Wired, host: &str, up: bool) -> anyhow::Result<()> {
        let event = if up {
            IncomingEvt::Connected {
                session_id: "session".into(),
                revision: 0,
                host: None,
                project_root: None,
                proxy: false,
                resolved: crate::net::transport::ResolvedDial::Local,
                backend_version: "test".into(),
                repl_running: Vec::new(),
                repl_text: Vec::new(),
                posts_as_person: false,
                keeps_page_slots: true,
                keeps_projects: false,
            }
        } else {
            IncomingEvt::Disconnected { reason: "the link ended".into(), refused: false }
        };
        wired.events.send((host.to_string(), event)).map_err(|_| anyhow::anyhow!("the event queue closed"))?;
        self.drain_events();
        Ok(())
    }

    /// The hub's connection down: with a tree held the rows stay as last read and the root row says the hub is not connected
    /// and the tree may be out of date; with no answer held the root says only that and the Sandbox is beneath it. The
    /// hub's connection back: the window reads again with the revision it holds, and the root row is the answer's again.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_hubs_connection_down_keeps_a_held_tree_and_says_so_and_its_return_reads_again(&mut self, _event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.projects_wired(A, |s, w| {
            s.enter_mode(Mode::Projects);
            let _ = Self::projects_requests(&mut w.sent[0]);
            // No answer held.
            s.projects_connection(w, A, false)?;
            let rows = s.projects_rows();
            anyhow::ensure!(rows[0] == "Projects · the hub host-a is not connected", "the root says {:?}", rows[0]);
            anyhow::ensure!(rows.len() == 2 && rows[1] == "  Sandbox", "no answer held, and the rows are {rows:?}");
            s.projects_connection(w, A, true)?;
            let _ = Self::projects_requests(&mut w.sent[0]);
            // A tree held.
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            let held = s.projects_rows();
            anyhow::ensure!(held[0] == "Projects · Demo lab" && held.len() > 4, "the tree held: {held:?}");
            s.projects_connection(w, A, false)?;
            let down = s.projects_rows();
            anyhow::ensure!(down[0] == "Projects · Demo lab · the hub host-a is not connected; this tree may be out of date", "the root says {:?}", down[0]);
            anyhow::ensure!(down[1..] == held[1..], "the tree changed with the connection: {down:?} against {held:?}");
            s.projects_connection(w, A, true)?;
            let again = Self::projects_reads(&mut w.sent[0]);
            anyhow::ensure!(again == [Some(7)], "the reconnect read {again:?}, not once with revision 7");
            anyhow::ensure!(s.projects_rows() == held, "the connection back left the root as {:?}", s.projects_rows()[0]);
            Ok(())
        })
    }

    /// The hub's daemon started while the workspace's server was away, so the tree read then says the link is down and has
    /// Flint at the top level. The hub tells the window that what it answers changed: the tree is read again, with no key
    /// pressed, and the answer replaces both, the cursor and the open rows where they were. A reason in place of a tree
    /// follows the same way. Another computer's telling, and the hub's while another mode shows, read nothing.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_tree_follows_what_the_hub_tells_with_no_key_pressed(&mut self, _event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.projects_wired(A, |s, w| {
            let tell = |s: &mut Self, w: &Wired, host: &str| -> anyhow::Result<()> {
                w.tell(host, IncomingEvt::SharedChanged)?;
                s.drain_events();
                Ok(())
            };
            s.enter_mode(Mode::Projects);
            let early = ["flint", "delta", "atlas", "ember"].map(String::from).to_vec();
            s.projects_told(w, A, SharedProjectsReply::Tree(ProjectsRead { connected: false, server_revision: None, top: early, others: vec![], ..answer(5) }))?;
            s.projects_cursor_on("projects:t/atlas")?;
            s.nav.mark_expanded("projects:t/atlas");
            s.rebuild_projects_tree();
            let early = s.projects_rows();
            anyhow::ensure!(early[0].contains("link to the server is down") && early.contains(&"  Flint".to_string()), "the tree read with the server away: {early:?}");
            let _ = Self::projects_requests(&mut w.sent[0]);
            tell(s, w, B)?;
            let read = (Self::projects_reads(&mut w.sent[0]), Self::projects_reads(&mut w.sent[1]));
            anyhow::ensure!(read == (vec![], vec![]), "another computer's telling read {read:?}");
            tell(s, w, A)?;
            let read = Self::projects_reads(&mut w.sent[0]);
            anyhow::ensure!(read == [Some(5)], "the hub's telling read {read:?}, not once after revision 5");
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            let rows = s.projects_rows();
            anyhow::ensure!(rows[0] == "Projects · Demo lab" && !rows.contains(&"  Flint".to_string()), "after the read: {rows:?}");
            anyhow::ensure!(s.projects_cursor() == "projects:t/atlas" && rows.contains(&"    Subprojects (2)".to_string()), "the cursor is on {} in {rows:?}", s.projects_cursor());
            // A reason in place of a tree: the workspace is joined while the row says none is.
            s.projects_told(w, A, SharedProjectsReply::NotJoined("no shared workspace is joined here".into()))?;
            tell(s, w, A)?;
            let read = Self::projects_reads(&mut w.sent[0]);
            anyhow::ensure!(read == [None], "with no tree held the telling read {read:?}");
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(8)))?;
            anyhow::ensure!(s.projects_rows()[0] == "Projects · Demo lab", "the root says {:?}", s.projects_rows()[0]);
            s.enter_mode(Mode::Files);
            let _ = Self::projects_requests(&mut w.sent[0]);
            tell(s, w, A)?;
            let read = Self::projects_reads(&mut w.sent[0]);
            anyhow::ensure!(read.is_empty(), "outside the mode the telling read {read:?}");
            Ok(())
        })
    }

    /// The window never has two reads of the tree out: what asks for one while one is out is answered by one more, sent at the
    /// reply. A read whose connection ended is out no more, and none is sent while the hub is not connected, since its return
    /// reads.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn one_read_of_the_tree_is_out_at_a_time(&mut self, _event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.projects_wired(A, |s, w| {
            let mut reads = |s: &mut Self, w: &mut Wired, what: &str, want: &[Option<u64>]| -> anyhow::Result<()> {
                s.drain_events();
                let read = Self::projects_reads(&mut w.sent[0]);
                anyhow::ensure!(read == want, "{what}: read {read:?}, not {want:?}");
                Ok(())
            };
            s.enter_mode(Mode::Projects);
            reads(s, w, "the entry", &[None])?;
            for _ in 0..3 {
                w.tell(A, IncomingEvt::SharedChanged)?;
            }
            reads(s, w, "three tellings while the entry's read is out", &[])?;
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(5)))?;
            reads(s, w, "the reply", &[Some(5)])?;
            s.projects_told(w, A, SharedProjectsReply::Unchanged { revision: 5, suggested: vec![] })?;
            reads(s, w, "the last reply, nothing asked meanwhile", &[])?;
            // Asked again while one is out, and the mode left before the reply: the next entry reads.
            w.tell(A, IncomingEvt::SharedChanged)?;
            w.tell(A, IncomingEvt::SharedChanged)?;
            reads(s, w, "a telling", &[Some(5)])?;
            s.enter_mode(Mode::Files);
            s.projects_told(w, A, SharedProjectsReply::Unchanged { revision: 5, suggested: vec![] })?;
            reads(s, w, "a reply after the mode was left", &[])?;
            s.enter_mode(Mode::Projects);
            reads(s, w, "the next entry", &[Some(5)])?;
            // The connection ends with that read out; the mode entered again meanwhile sends nothing to a hub that is away.
            s.projects_connection(w, A, false)?;
            s.enter_mode(Mode::Files);
            s.enter_mode(Mode::Projects);
            reads(s, w, "an entry while the hub is away", &[])?;
            s.projects_connection(w, A, true)?;
            reads(s, w, "the hub's return", &[Some(5)])
        })
    }

    /// A cycle in the answer is opened by key presses, one level at a time: Atlas, its Subprojects, Beacon, its Subprojects
    /// and Atlas again are three levels deep, and the second Atlas is closed; nothing the window does by itself opens it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_cycle_is_opened_by_key_presses_and_no_further_by_itself(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.projects_wired(A, |s, w| {
            s.enter_mode(Mode::Projects);
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            s.projects_cursor_on("projects:t/atlas")?;
            // Right opens a closed row and goes into an open one: open, in, open, in, open, in, open, in, open.
            for (press, row) in [
                (1, "Atlas"), (2, "Subprojects (2)"), (3, "Subprojects (2)"), (4, "Beacon"), (5, "Beacon"), (6, "Subprojects (1)"), (7, "Subprojects (1)"), (8, "Atlas"),
            ] {
                s.projects_arrow(event_loop, NamedKey::ArrowRight);
                let on = s.nav.tree().rows().get(s.nav.tree().selected()).map(|r| r.node.label.trim_end_matches(" · paper").to_string());
                anyhow::ensure!(on.as_deref() == Some(row), "after {press} presses the cursor is on {on:?}, not {row:?}");
            }
            let cycled = "projects:t/atlas/beacon/atlas";
            anyhow::ensure!(s.projects_cursor() == cycled, "the cursor is on {}", s.projects_cursor());
            let (rows, count) = (s.nav.tree().rows(), s.nav.tree().rows().len());
            anyhow::ensure!(rows.last().map(|r| r.node.id.as_str()) == Some("projects:sandbox"), "the Sandbox is not last");
            let at = s.nav.tree().selected();
            anyhow::ensure!(!rows[at].expanded && rows[at].node.has_children, "the cycle's second Atlas opened by itself");
            anyhow::ensure!(rows[at + 1].depth <= rows[at].depth, "a row is under the cycle's Atlas: {}", rows[at + 1].node.id);
            // Rebuilds the window makes by itself: a computer's list, the hub saying the same, the hub saying it again.
            s.on_workspaces(B.to_string(), vec![crate::ui::nav::ws_info("cobalt", "cobalt-session")]);
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            s.projects_told(w, A, SharedProjectsReply::Tree(ProjectsRead { revision: 8, ..answer(7) }))?;
            anyhow::ensure!(s.nav.tree().rows().len() == count && !s.nav.tree().rows()[at].expanded, "the window opened the cycle further: {} rows, was {count}", s.nav.tree().rows().len());
            // Left on a closed row goes to its parent.
            s.projects_arrow(event_loop, NamedKey::ArrowLeft);
            anyhow::ensure!(s.nav.tree().selected() < at, "Left on a closed row did not go to its parent");
            Ok(())
        })
    }

    /// `p` enters the mode and Shift+p is the pin: in the Files tree it pins the cursor's row and unpins it, and in the
    /// Projects tree it does not enter or leave the mode and pins nothing.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn p_enters_the_projects_mode_and_shift_p_pins(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.projects_wired(A, |s, _w| {
            s.enter_mode(Mode::Files);
            s.nav.set_root(crate::ui::nav::node("files:site", "site", true), vec![crate::ui::nav::node("files:site/a.txt", "a.txt", false)]);
            s.nav.select(1);
            s.projects_press(event_loop, Key::Character("p".into()), true);
            anyhow::ensure!(s.nav.mode() == Mode::Files && s.status.text() == "pinned · files:site/a.txt", "Shift+p: {:?}, {:?}", s.nav.mode(), s.status.text());
            s.projects_press(event_loop, Key::Character("p".into()), true);
            anyhow::ensure!(s.status.text() == "unpinned · files:site/a.txt", "Shift+p again: {:?}", s.status.text());
            s.projects_press(event_loop, Key::Character("p".into()), false);
            anyhow::ensure!(s.nav.mode() == Mode::Projects, "p in the Files tree: {:?}", s.nav.mode());
            anyhow::ensure!(s.nav_cursor.take_pin().is_none(), "p pinned a row");
            // Four letters within a second, not all alike, are a sentence for the agent: this press comes later.
            s.typing_burst.person_acted();
            s.projects_press(event_loop, Key::Character("p".into()), true);
            anyhow::ensure!(s.nav.mode() == Mode::Projects && s.nav_cursor.take_pin().is_none(), "Shift+p in the Projects tree: {:?}", s.nav.mode());
            Ok(())
        })
    }

    /// Shift+Left and Shift+Right in the Projects tree: the cursor moves over one sequence in the tree's order, the top
    /// level's rows and then those under Others while it is open, a row inside a node counting as the node, and stays at
    /// either end. On the root, Others, the Sandbox and a session they are the session cycle: the Projects tree takes none
    /// of them. Outside the mode, and with another pane holding the keys, it takes none.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn shift_arrows_choose_a_top_level_project_in_the_projects_tree(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.projects_wired(A, |s, w| {
            s.enter_mode(Mode::Projects);
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            for id in [
                "projects:t/atlas", "projects:t/atlas#subprojects", "projects:t/atlas/beacon", "projects:t/atlas/beacon#subprojects",
                "projects:others", "projects:o/flint", "projects:o/flint#subprojects", "projects:sandbox", "projects:sandbox/host-a",
            ] {
                s.nav.mark_expanded(id);
                s.rebuild_projects_tree();
            }
            let shift = |s: &mut Self, from: &str, forward: bool| -> anyhow::Result<String> {
                s.projects_cursor_on(from)?;
                s.projects_press(event_loop, Key::Named(if forward { NamedKey::ArrowRight } else { NamedKey::ArrowLeft }), true);
                Ok(s.projects_cursor())
            };
            for (from, previous, next) in [
                ("projects:t/delta", "projects:t/delta", "projects:t/atlas"),
                ("projects:t/atlas", "projects:t/delta", "projects:t/ember"),
                ("projects:t/atlas/beacon", "projects:t/delta", "projects:t/ember"),
                ("projects:t/atlas/beacon/atlas", "projects:t/delta", "projects:t/ember"),
                ("projects:t/atlas#subprojects", "projects:t/delta", "projects:t/ember"),
                ("projects:t/ember", "projects:t/atlas", "projects:o/flint"),
                ("projects:o/flint", "projects:t/ember", "projects:o/flint"),
                ("projects:o/flint/beacon", "projects:t/ember", "projects:o/flint/beacon"),
            ] {
                let got = (shift(s, from, false)?, shift(s, from, true)?);
                anyhow::ensure!(got == (previous.to_string(), next.to_string()), "from {from}: previous {}, next {}; wanted {previous}, {next}", got.0, got.1);
            }
            anyhow::ensure!(s.nav.mode() == Mode::Projects, "a key left the mode");
            for id in ["projects:", "projects:others", "projects:sandbox", "projects:sandbox/host-a", "sessions:host-a:alpha-session"] {
                let row = s.nav.tree().rows().iter().position(|r| r.node.id == id);
                if let Some(row) = row {
                    s.nav.select(row);
                }
                anyhow::ensure!(!s.projects_cycle_key(true) && !s.projects_cycle_key(false), "the tree took the cycle on {id}");
            }
            s.projects_cursor_on("projects:t/atlas")?;
            s.set_focus(PaneFocus::Preview);
            anyhow::ensure!(!s.projects_cycle_key(true), "the tree took the cycle while the preview had the keys");
            s.set_focus(PaneFocus::NavTree);
            s.enter_mode(Mode::Sessions);
            anyhow::ensure!(!s.projects_cycle_key(true), "the tree took the cycle in another mode");
            Ok(())
        })
    }

    /// A cursor on a row asks no daemon for anything: with the tree open down to the Sandbox's sessions, the cursor walks every
    /// row, down and back up, and Right and Left are pressed on each, and no computer is sent a request. Only Enter on a session
    /// shows it (`enter_on_a_sandbox_session_shows_it`).
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_cursor_on_a_projects_row_asks_the_daemon_for_nothing(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.projects_wired(A, |s, w| {
            s.enter_mode(Mode::Projects);
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            for id in ["projects:t/atlas", "projects:t/atlas#subprojects", "projects:others", "projects:sandbox", "projects:sandbox/host-a", "projects:sandbox/host-b"] {
                s.nav.mark_expanded(id);
                s.rebuild_projects_tree();
            }
            let rows = s.nav.tree().rows().len();
            anyhow::ensure!(rows > 8 && s.nav.tree().rows().iter().any(|r| r.node.kind == "session"), "too few rows to walk: {:?}", s.projects_rows());
            for sent in &mut w.sent {
                let _ = Self::projects_requests(sent);
            }
            s.nav.select(0);
            for key in std::iter::repeat(NamedKey::ArrowDown).take(rows).chain(std::iter::repeat(NamedKey::ArrowUp).take(rows)) {
                s.projects_arrow(event_loop, key);
                s.projects_arrow(event_loop, NamedKey::ArrowLeft);
                s.projects_arrow(event_loop, NamedKey::ArrowRight);
            }
            let asked: Vec<Vec<String>> = w.sent.iter_mut().map(|sent| Self::projects_requests(sent).iter().map(|r| format!("{r:?}")).collect()).collect();
            anyhow::ensure!(asked.iter().all(Vec::is_empty), "walking the rows sent {asked:?}");
            Ok(())
        })
    }

    /// Enter on a session in the Sandbox does what Enter does in Sessions mode: the window shows that session.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn enter_on_a_sandbox_session_shows_it(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let held = (self.selected.host().clone(), self.selected.workspace_id().clone());
        let result = self.projects_wired(A, |s, w| {
            s.enter_mode(Mode::Projects);
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(7)))?;
            for id in ["projects:sandbox", "projects:sandbox/host-a"] {
                s.nav.mark_expanded(id);
                s.rebuild_projects_tree();
            }
            s.projects_cursor_on("sessions:host-a:bravo-session").or_else(|_| {
                let at = s.nav.tree().rows().iter().position(|r| r.node.label == "bravo");
                at.map(|at| s.nav.select(at)).ok_or_else(|| anyhow::anyhow!("no bravo row in {:?}", s.projects_rows()))
            })?;
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            anyhow::ensure!(s.selected.workspace_id().as_deref() != Some("bravo"), "Right on a session switched to it");
            let kept = |s: &Self| {
                let tree = s.nav.tree();
                (s.nav.mode(), s.projects_cursor(), tree.rows().iter().filter(|r| r.expanded).map(|r| r.node.id.clone()).collect::<Vec<_>>())
            };
            let before = kept(s);
            anyhow::ensure!(before.2.len() >= 3, "too little open to show it kept: {before:?}");
            s.projects_arrow(event_loop, NamedKey::Enter);
            anyhow::ensure!(
                s.selected.host() == A && s.selected.workspace_id().as_deref() == Some("bravo"),
                "Enter showed {:?} on {:?}, not bravo on {A}",
                s.selected.workspace_id(),
                s.selected.host()
            );
            // The tree is the person's, not the session's: the mode stays, and another mode and this one again leave it as it
            // was, its cursor and what is open kept whatever session is shown.
            anyhow::ensure!(kept(s) == before, "Enter on a session changed the mode or the tree: {before:?} then {:?}", kept(s));
            s.enter_mode(Mode::Files);
            s.enter_mode(Mode::Projects);
            let after = kept(s);
            anyhow::ensure!(after == before, "another mode and back changed the tree: {before:?} then {after:?}");
            Ok(())
        });
        self.selected = crate::ui::session::SelectedRow::new(held.0, held.1);
        result
    }
}
