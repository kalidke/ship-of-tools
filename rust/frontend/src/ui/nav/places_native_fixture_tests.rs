//! A project's places on the window's real `State`, on the overview's wiring (`overview_wired`): opening one with
//! `Primary+Enter`, the keys on its row and beneath it, its listing, what the right side and the preview show, the cursor. A
//! `State` exists only inside a native window; these run in the window_minimized target's fixtures child
//! (`ui/app/native_children.rs`).

use super::native_fixture_tests::{Wired, A, B};
use super::*;
use crate::net::transport::{IncomingEvt, OpenPlaceReply, ProjectGoal, ProjectNode, ProjectPlace, ProjectTask, ProjectsRead, SharedProjectsReply};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::send_key;
use anyhow::ensure;
use std::collections::HashSet;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

const ATLAS: &str = "projects:t/atlas";
const DATA: &str = "projects:t/atlas#data";
const RUN3: &str = "projects:t/atlas#data/run3";
const GEAR: &str = "projects:t/atlas#code/gear";
const PAGE: &str = "projects:t/atlas#references/page";
/// The node the hub names for the opened folder place, and its two entries.
const NODE: &str = "files:data/run3-1a2b3c4d";
const NOTES: &str = "projects:t/atlas#data/run3/files:data%2Frun3-1a2b3c4d%2Fnotes.txt";
const RAW: &str = "projects:t/atlas#data/run3/files:data%2Frun3-1a2b3c4d%2Fraw";
const CHAT: &str = "ws-atlas-chat-0000";

fn place(pointer: &str, group: &str, kind: &str, address: &str) -> ProjectPlace {
    ProjectPlace { pointer: pointer.into(), group: group.into(), kind: kind.into(), address: address.into(), path: None, opens: kind != "url" }
}

/// A made-up answer: Atlas with the places given, and Beacon with none and no chat but one place of its own.
fn tree(places: Vec<ProjectPlace>) -> ProjectsRead {
    let node = |name: &str, places| ProjectNode { name: name.into(), kind: "project".into(), places, ..ProjectNode::default() };
    ProjectsRead {
        revision: 9,
        connected: true,
        workspace: "ws".into(),
        workspace_name: "Demo lab".into(),
        top: vec!["atlas".into(), "beacon".into()],
        nodes: [("atlas".into(), node("Atlas", places)), ("beacon".into(), node("Beacon", vec![place("run9", "data", "folder", "/srv/data/run9")]))].into(),
        ..ProjectsRead::default()
    }
}

fn opened(node_id: &str) -> OpenPlaceReply {
    OpenPlaceReply::Opened { workspace_id: CHAT.into(), node_id: node_id.into(), folder: "/srv/data/run3".into() }
}

/// What a listing holds: a file and a folder.
fn entries(node_id: &str) -> Vec<TreeNode> {
    vec![crate::ui::nav::node(&format!("{node_id}/notes.txt"), "notes.txt", false), crate::ui::nav::node(&format!("{node_id}/raw"), "raw", true)]
}

/// Every place request a computer was sent: `open <pointer> <address>`, with ` · ` and the path where it names one, and
/// `list <row id> <node id>`; the rest is left out.
fn asked(w: &mut Wired, host: usize) -> Vec<String> {
    let place = |request| match request {
        OutgoingReq::SharedOpenPlace { pointer, address, path, chat: _ } => Some(format!("open {pointer} {}", At { address, path }.shown())),
        OutgoingReq::PlaceChildren { workspace_id, node_id } => Some(format!("list {workspace_id} {node_id}")),
        _ => None,
    };
    State::projects_requests(&mut w.sent[host]).into_iter().filter_map(place).collect()
}

/// The previews a computer was asked for, by node id.
fn previews(w: &mut Wired) -> Vec<String> {
    State::projects_requests(&mut w.sent[0]).into_iter().filter_map(|r| if let OutgoingReq::PreviewGet { node_id, .. } = r { Some(node_id) } else { None }).collect()
}

impl State {
    /// The overview's wiring with the hub `host-a` listing Atlas's chat, `atlas-chat`, beside `alpha`, which is shown, and a tree
    /// whose Atlas, open with its groups, holds `places`. The cursor is on Atlas, no request is left unread, and the window
    /// shows after `body` the session it showed before.
    fn places_wired(&mut self, places: Vec<ProjectPlace>, body: impl FnOnce(&mut Self, &mut Wired) -> anyhow::Result<()>) -> anyhow::Result<()> {
        let held = (self.selected.host().clone(), self.selected.workspace_id().clone(), self.canvas.text_scale_mult());
        // The fixture's window is small: at half its size of text the navigation pane is about as wide as an ordinary window's.
        self.apply_text_scale(0.5);
        let result = self.overview_wired(|s, w, _| {
            let mut chat = crate::ui::nav::ws_info("atlas-chat", "atlas-chat-session");
            (chat.project_chat, chat.project) = (true, Some(sot_protocol::ProjectRef { workspace: "ws".into(), node: "atlas".into() }));
            s.on_workspaces(A.to_string(), vec![crate::ui::nav::ws_info("alpha", "alpha-session"), chat]);
            s.projects_told(w, A, SharedProjectsReply::Tree(tree(places)))?;
            for id in [ATLAS, "projects:t/atlas#code", DATA, "projects:t/atlas#references"] {
                s.nav.mark_expanded(id);
                s.rebuild_projects_tree();
            }
            s.overview_cursor(ATLAS)?;
            for sent in &mut w.sent {
                let _ = Self::projects_requests(sent);
            }
            let result = body(s, w);
            // The chat's trees and view are not kept for a later fixture.
            s.forget_destroyed_row_views(&A.to_string(), "atlas-chat");
            result
        });
        self.selected = crate::ui::session::SelectedRow::new(held.0, held.1);
        self.apply_text_scale(held.2);
        result
    }

    /// The folder place, the repository place and the web address of the done test.
    fn three_places() -> Vec<ProjectPlace> {
        vec![
            place("gear", "code", "repository", "forge.example/acme/gear"),
            place("run3", "data", "folder", "/srv/data/run3"),
            place("page", "references", "url", "https://forge.example/x"),
        ]
    }

    /// `Primary+Enter` on the frame a person reads: the tree as it is now, drawn, and then the key.
    fn places_chord(&mut self, event_loop: &ActiveEventLoop, repeat: bool) -> anyhow::Result<()> {
        self.redraw()?;
        self.places_chord_unseen(event_loop, repeat);
        Ok(())
    }

    /// `Primary+Enter` through the window's key path, with no frame since the last change.
    fn places_chord_unseen(&mut self, event_loop: &ActiveEventLoop, repeat: bool) {
        let primary = Modifiers { ctrl: !cfg!(target_os = "macos"), super_: cfg!(target_os = "macos"), ..Modifiers::default() };
        send_key(self, event_loop, Key::Named(NamedKey::Enter), primary, repeat);
    }

    fn places_event(&mut self, w: &Wired, host: &str, event: IncomingEvt) -> anyhow::Result<()> {
        w.events.send((host.to_string(), event)).map_err(|_| anyhow::anyhow!("the event queue closed"))?;
        self.drain_events();
        Ok(())
    }

    fn places_told(&mut self, w: &Wired, pointer: &str, reply: OpenPlaceReply) -> anyhow::Result<()> {
        self.places_event(w, A, IncomingEvt::SharedOpenPlace { pointer: pointer.into(), reply })
    }

    fn places_listed(&mut self, w: &Wired, node_id: &str, reply: Result<Vec<TreeNode>, String>) -> anyhow::Result<()> {
        self.places_event(w, A, IncomingEvt::PlaceChildren { workspace_id: CHAT.into(), node_id: node_id.into(), reply })
    }

    /// The folder place opened from its row and listed: `notes.txt` and `raw` are beneath it.
    fn places_open_run3(&mut self, w: &mut Wired, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_cursor(RUN3)?;
        self.places_chord(event_loop, false)?;
        self.places_told(w, "run3", opened(NODE))?;
        self.places_listed(w, NODE, Ok(entries(NODE)))?;
        for sent in &mut w.sent {
            let _ = Self::projects_requests(sent);
        }
        Ok(())
    }

    /// The label of the row with this id, or what rows there are.
    fn places_label(&self, id: &str) -> String {
        self.nav.tree().rows().iter().find(|r| r.node.id == id).map_or_else(|| format!("no row {id}: {:?}", self.projects_rows()), |r| r.node.label.clone())
    }

    /// The done test. From Atlas's row a person opens its `Data` group and presses `Primary+Enter` on the folder: the hub, and no
    /// other computer, is asked once to open it. Its answer shows the project's chat with its agent in the agent pane, the keys
    /// and the cursor staying on the place, whose row opens on the hub's listing of it; the panes show beside it; the cursor
    /// on a file previews it once it settles; the chat's own Files tree never sees the listing; a web address opens nothing; and the key on a place of a project
    /// with no chat asks to start one.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_place_opens_as_its_files_with_the_projects_chat_in_the_agent_pane(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            s.overview_cursor(RUN3)?;
            ensure!(s.places_label(RUN3) == "/srv/data/run3", "the place says {:?}", s.places_label(RUN3));
            s.places_chord(event_loop, false)?;
            s.places_chord(event_loop, true)?;
            s.places_chord(event_loop, false)?;
            let sent: Vec<String> = Self::projects_requests(&mut w.sent[0]).iter().map(|r| format!("{r:?}")).collect();
            ensure!(sent == [r#"SharedOpenPlace { pointer: "run3", address: "/srv/data/run3", path: None, chat: None }"#], "the hub was sent {sent:?}");
            ensure!(Self::projects_requests(&mut w.sent[1]).is_empty(), "another computer was asked");
            ensure!(s.places_label(RUN3) == "/srv/data/run3 · opening", "while the open is out the place says {:?}", s.places_label(RUN3));
            ensure!(s.selected.workspace_id().as_deref() == Some("alpha"), "the ask switched the window");

            s.places_told(w, "run3", opened(NODE))?;
            ensure!((s.selected.host().as_str(), s.selected.workspace_id().as_deref()) == (A, Some("atlas-chat")), "the window shows {:?}", s.selected.workspace_id());
            ensure!(s.agent_pane.target() == Some((A.to_string(), "atlas-chat-session".to_string())), "the agent pane holds {:?}", s.agent_pane.target());
            ensure!(s.nav.mode() == Mode::Projects && s.focus_prompts.focus() == PaneFocus::NavTree, "the keys left the tree: {:?} {:?}", s.nav.mode(), s.focus_prompts.focus());
            ensure!(s.projects_cursor() == RUN3, "the cursor is on {}", s.projects_cursor());
            let sent = asked(w, 0);
            ensure!(sent == [format!("list {CHAT} {NODE}")], "after the open the hub was asked {sent:?}");
            s.places_listed(w, NODE, Ok(entries(NODE)))?;
            let rows = s.projects_rows();
            let at = s.nav.tree().selected();
            ensure!(rows[at..at + 3] == ["      /srv/data/run3", "        notes.txt", "        raw"], "the place and beneath it: {rows:?}");
            s.redraw()?;
            ensure!(!s.overview_wanted() && !s.overview_shown(), "the overview covers the chat's panes");

            // The cursor onto the file: its preview is asked of the hub once, when the cursor settles.
            s.projects_arrow(event_loop, NamedKey::ArrowDown);
            ensure!(s.projects_cursor() == NOTES, "Down went to {}", s.projects_cursor());
            let _ = previews(w);
            s.overview_settle()?;
            s.overview_settle()?;
            let sent = previews(w);
            ensure!(sent == [format!("{NODE}/notes.txt")], "the settled file previewed {sent:?}");

            // A web address opens nothing and says so.
            s.overview_cursor(PAGE)?;
            s.places_chord(event_loop, false)?;
            let sent = (asked(w, 0), asked(w, 1));
            ensure!(sent == (vec![], vec![]) && s.status.text() == "this place does not open as files", "the web address sent {sent:?} and said {:?}", s.status.text());

            // A project with no chat on the hub: the key asks to start one, as on any row of the project, and opens nothing.
            s.projects.note_keeps(&A.to_string(), true);
            for id in ["projects:t/beacon", "projects:t/beacon#data"] {
                s.nav.mark_expanded(id);
                s.rebuild_projects_tree();
            }
            let run9 = "projects:t/beacon#data/run9";
            let chord = s.bindings.first_label(crate::ui::input::keybindings::Action::ProjectsChat);
            ensure!(s.places_label(run9) == format!("/srv/data/run9 · no chat yet; {chord} starts one"), "the place says {:?}", s.places_label(run9));
            s.overview_cursor(run9)?;
            s.places_chord(event_loop, false)?;
            let question = s.focus_prompts.take_chat_start().map(|ask| (ask.hub, ask.name));
            ensure!(question == Some((A.to_string(), "Beacon".to_string())), "the key asked {question:?}");
            let _ = s.focus_prompts.cancel();
            ensure!(Self::projects_requests(&mut w.sent[0]).iter().all(|r| !matches!(r, OutgoingReq::SharedOpenPlace { .. } | OutgoingReq::WorkspaceCreate { .. })), "the key on a project with no chat sent a request");

            s.enter_mode(Mode::Files);
            ensure!(!s.projects_rows().iter().any(|r| r.contains("notes.txt")), "the chat's Files tree holds the listing: {:?}", s.projects_rows());
            s.enter_mode(Mode::Projects);
            Ok(())
        })
    }

    /// Right and Enter on a place not opened send nothing and say which key opens it, or on one of a type that does not open that it does not. On an opened one Left closes its row, Right opens it on a new listing and then goes in; Enter
    /// is Right on a place and on a folder beneath it, and does nothing on a file, as in the Files tree.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn right_on_an_opened_place_lists_it_again_and_on_one_not_opened_says_how_to_open_it(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            let how = format!("{} opens this place in the project's chat", s.bindings.first_label(crate::ui::input::keybindings::Action::ProjectsChat));
            for (id, how) in [(RUN3, how.as_str()), (GEAR, how.as_str()), (PAGE, "this place does not open as files")] {
                for key in [NamedKey::ArrowRight, NamedKey::Enter] {
                    s.overview_cursor(id)?;
                    s.status.set("before");
                    s.projects_arrow(event_loop, key);
                    ensure!(s.status.text() == how && s.projects_cursor() == id, "{key:?} on {id}: {:?}, the cursor on {}", s.status.text(), s.projects_cursor());
                    let sent = (Self::projects_requests(&mut w.sent[0]).len(), Self::projects_requests(&mut w.sent[1]).len());
                    ensure!(sent == (0, 0), "{key:?} on {id} sent {sent:?} requests");
                }
            }
            s.places_open_run3(w, event_loop)?;
            let list = |node: &str| vec![format!("list {CHAT} {node}")];
            for key in [NamedKey::ArrowRight, NamedKey::Enter] {
                s.overview_cursor(RUN3)?;
                s.projects_arrow(event_loop, NamedKey::ArrowLeft);
                ensure!(!s.projects_rows().iter().any(|r| r.contains("notes.txt")), "Left left the listing: {:?}", s.projects_rows());
                let right = s.bindings.first_label(crate::ui::input::keybindings::Action::NavExpand);
                ensure!(s.places_label(RUN3) == format!("/srv/data/run3 · opened; {right} lists it"), "the closed place says {:?}", s.places_label(RUN3));
                ensure!(asked(w, 0).is_empty(), "Left asked the hub");
                s.projects_arrow(event_loop, key);
                let sent = asked(w, 0);
                ensure!(sent == list(NODE) && s.projects_cursor() == RUN3, "{key:?} on the closed place asked {sent:?}");
                s.places_listed(w, NODE, Ok(entries(NODE)))?;
                s.projects_arrow(event_loop, key);
                ensure!(s.projects_cursor() == NOTES && asked(w, 0).is_empty(), "{key:?} on the open place went to {}", s.projects_cursor());
                // A file: nothing is asked and the cursor stays.
                s.projects_arrow(event_loop, NamedKey::Enter);
                ensure!(s.projects_cursor() == NOTES && asked(w, 0).is_empty(), "Enter on a file went to {}", s.projects_cursor());
                s.overview_cursor(RAW)?;
                s.projects_arrow(event_loop, key);
                let sent = asked(w, 0);
                ensure!(sent == list(&format!("{NODE}/raw")), "{key:?} on a folder asked {sent:?}");
                s.projects_arrow(event_loop, NamedKey::ArrowLeft);
                s.projects_arrow(event_loop, NamedKey::ArrowLeft);
                ensure!(s.projects_cursor() == RUN3, "Left twice on the folder went to {}", s.projects_cursor());
            }
            Ok(())
        })
    }

    /// A folder beneath a place is listed at each open of its row, by its own request, and its entries are held while the row is
    /// open: a reply that comes after a close is dropped, and a refusal is said on the folder's row. The chat's Files tree, here
    /// loaded with the same folder open, takes none of it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_places_folders_open_by_their_own_listing_and_leave_the_files_tree_alone(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            s.places_open_run3(w, event_loop)?;
            // The chat's Files tree, loaded, with the place's own folder and the folder in it open, the second empty.
            s.enter_mode(Mode::Files);
            s.nav.set_root(crate::ui::nav::node("files:", "atlas-chat", true), vec![crate::ui::nav::node(NODE, "run3", true)]);
            s.nav.mark_expanded(NODE);
            s.nav.apply_children(NODE, vec![crate::ui::nav::node(&format!("{NODE}/raw"), "raw", true)]);
            s.nav.mark_expanded(&format!("{NODE}/raw"));
            let files = s.projects_rows();
            s.enter_mode(Mode::Projects);
            ensure!(s.places_label(NOTES) == "notes.txt", "the mode again: {}", s.places_label(NOTES));

            let raw = format!("{NODE}/raw");
            let deep = || Ok(vec![crate::ui::nav::node(&format!("{NODE}/raw/a#1.txt"), "a#1.txt", false)]);
            s.overview_cursor(RAW)?;
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            s.places_listed(w, &raw, deep())?;
            let deep_row = format!("{RAW}/files:data%2Frun3-1a2b3c4d%2Fraw%2Fa%231.txt");
            ensure!(s.places_label(&deep_row) == "a#1.txt", "beneath the folder: {}", s.places_label(&deep_row));
            // Closed, then a late reply: nothing is held, and the next open starts empty.
            s.projects_arrow(event_loop, NamedKey::ArrowLeft);
            s.places_listed(w, &raw, deep())?;
            ensure!(!s.projects_rows().iter().any(|r| r.contains("a#1.txt")), "a closed folder shows its listing: {:?}", s.projects_rows());
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            ensure!(!s.projects_rows().iter().any(|r| r.contains("a#1.txt")), "the earlier listing was kept: {:?}", s.projects_rows());
            s.places_listed(w, &raw, Err("the folder is gone".into()))?;
            ensure!(s.places_label(RAW) == "raw · could not be read: the folder is gone", "the refused folder says {:?}", s.places_label(RAW));
            s.overview_cursor(RAW)?;
            s.projects_arrow(event_loop, NamedKey::ArrowLeft);
            ensure!(s.places_label(RAW) == "raw", "the refused folder closed says {:?}", s.places_label(RAW));
            // A place's listing asks nothing the Files tree asks, and the Files tree is as it was.
            s.enter_mode(Mode::Files);
            ensure!(s.projects_rows() == files, "the chat's Files tree changed: {files:?} then {:?}", s.projects_rows());
            s.enter_mode(Mode::Projects);
            Ok(())
        })
    }

    /// The window's side of the boundary: whatever a place's address names, another computer or a web page among them, only the
    /// hub is asked, by the pointer's id with the address its row showed; a listing is asked only by a node id the hub gave, in the session its open
    /// answered; another computer's replies are not read; and with the hub down nothing is asked of anyone.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_place_is_opened_only_through_the_hub_and_read_only_by_the_node_ids_the_hub_gave(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let addresses = ["host-b:/srv/x", "//host-b/x", "/srv/data/run3", "https://forge.example/x"];
        let places = addresses.iter().enumerate().map(|(i, address)| place(&format!("p{i}"), "data", "folder", address)).collect();
        self.places_wired(places, |s, w| {
            let mut given = Vec::new();
            for i in 0..addresses.len() {
                let (row, node) = (format!("{DATA}/p{i}"), format!("files:data/x{i}"));
                s.overview_cursor(&row)?;
                s.places_chord(event_loop, false)?;
                let sent = asked(w, 0);
                ensure!(sent == [format!("open p{i} {}", addresses[i])], "{} was opened by {sent:?}", addresses[i]);
                // Another computer's word is not the hub's.
                s.places_event(w, B, IncomingEvt::SharedOpenPlace { pointer: format!("p{i}"), reply: opened("files:elsewhere") })?;
                ensure!(asked(w, 0).is_empty() && s.places_label(&row).ends_with(" · opening"), "another computer's reply was read: {:?}", s.places_label(&row));
                s.places_told(w, &format!("p{i}"), opened(&node))?;
                let forged = vec![crate::ui::nav::node(&format!("{node}/forged.txt"), "forged.txt", false)];
                s.places_event(w, B, IncomingEvt::PlaceChildren { workspace_id: CHAT.into(), node_id: node.clone(), reply: Ok(forged) })?;
                ensure!(!s.projects_rows().iter().any(|r| r.contains("forged.txt")), "another computer's listing was read: {:?}", s.projects_rows());
                s.places_listed(w, &node, Ok(entries(&node)))?;
                given.extend([node.clone(), format!("{node}/raw")]);
                s.overview_cursor(&format!("{row}/{}", segment(&format!("{node}/raw"))))?;
                s.projects_arrow(event_loop, NamedKey::ArrowRight);
                let sent = asked(w, 0);
                let want: Vec<String> = given[given.len() - 2..].iter().map(|node| format!("list {CHAT} {node}")).collect();
                ensure!(sent == want, "{} was listed by {sent:?}, not {want:?}", addresses[i]);
            }
            ensure!(asked(w, 1).is_empty(), "host-b was asked");

            // The link ends with the cursor on a folder of the last place, whose rows go: the cursor is on the place.
            s.projects_connection(w, A, false)?;
            let last = format!("{DATA}/p{}", addresses.len() - 1);
            ensure!(s.projects_cursor() == last, "the rows beneath {last} went and the cursor is on {}", s.projects_cursor());
            for i in 0..addresses.len() {
                let row = format!("{DATA}/p{i}");
                let label = s.places_label(&row);
                ensure!(label == format!("{} · opens on the hub {A}, which is not connected", addresses[i]), "with the hub down the place says {label:?}");
                s.overview_cursor(&row)?;
                s.places_chord(event_loop, false)?;
                ensure!(s.status.text() == format!("the hub {A} is not connected"), "with the hub down the key said {:?}", s.status.text());
                s.projects_arrow(event_loop, NamedKey::ArrowRight);
                s.projects_arrow(event_loop, NamedKey::Enter);
            }
            let sent = (asked(w, 0), asked(w, 1));
            ensure!(sent == (vec![], vec![]), "with the hub down {sent:?} was asked");
            // Nothing of the opens is held when the hub is back.
            s.projects_connection(w, A, true)?;
            ensure!(!s.nav.tree().rows().iter().any(|r| r.node.kind == "place" && r.node.has_children), "an open outlived the connection: {:?}", s.projects_rows());
            s.projects_told(w, A, SharedProjectsReply::Unchanged { revision: 9, suggested: vec![] })?;
            // A place the hub lists no more has the tree read again, with the revision held.
            let _ = Self::projects_requests(&mut w.sent[0]);
            s.overview_cursor(&format!("{DATA}/p2"))?;
            s.places_chord(event_loop, false)?;
            s.places_told(w, "p2", OpenPlaceReply::Shut { why: "not_listed".into(), words: String::new() })?;
            let reads = Self::projects_reads(&mut w.sent[0]);
            ensure!(reads == [Some(9)], "a place not listed read the tree {reads:?}");
            Ok(())
        })
    }

    /// Beside a place's row and every row beneath it the panes show while the window shows the chat the place is open in, and the
    /// overview while it shows another session; beside a place not opened and a group's row the overview shows always.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn inside_a_place_the_panes_show_while_its_chat_is_shown_and_the_overview_otherwise(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            s.places_open_run3(w, event_loop)?;
            let mut wanted = |s: &mut Self, shown: &str| -> anyhow::Result<Vec<bool>> {
                [RUN3, NOTES, RAW, DATA, GEAR, PAGE, "projects:t/atlas#results", ATLAS]
                    .into_iter()
                    .map(|id| {
                        s.overview_cursor(id)?;
                        s.redraw()?;
                        ensure!(s.overview_wanted() == s.overview_shown(), "{id} with {shown} shown: wanted {} and shown {}", s.overview_wanted(), s.overview_shown());
                        Ok(s.overview_wanted())
                    })
                    .collect()
            };
            let (panes, over) = (false, true);
            let got = wanted(s, "the chat")?;
            ensure!(got == [panes, panes, panes, over, over, over, over, over], "with the chat shown the overview is wanted {got:?}");
            // The chat held by its listed identity is the same session.
            s.selected = crate::ui::session::SelectedRow::new(A.to_string(), Some(CHAT.to_string()));
            let got = wanted(s, "the chat by its identity")?;
            ensure!(got[..3] == [panes; 3], "with the chat held by its identity the overview is wanted {got:?}");
            // Another session, and one of another computer.
            for (host, slug) in [(A, "alpha"), (B, "alpha")] {
                s.selected = crate::ui::session::SelectedRow::new(host.to_string(), Some(slug.to_string()));
                let got = wanted(s, slug)?;
                ensure!(got == [over; 8], "with {slug} of {host} shown the overview is wanted {got:?}");
            }
            Ok(())
        })
    }

    /// The preview follows the cursor onto a place's row and the rows beneath it by the hub's node ids while the window shows the
    /// chat the place is open in; while it shows another session, and on every other row of the mode, nothing is previewed.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_preview_follows_the_cursor_onto_a_places_file_only_while_its_chat_is_shown(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            s.places_open_run3(w, event_loop)?;
            for (id, node) in [(NOTES, Some("/notes.txt")), (RAW, Some("/raw")), (RUN3, Some("")), (DATA, None), (GEAR, None), (PAGE, None), (ATLAS, None)] {
                s.overview_cursor(id)?;
                s.overview_settle()?;
                let sent = previews(w);
                let want: Vec<String> = node.map(|n| format!("{NODE}{n}")).into_iter().collect();
                ensure!(sent == want, "settled on {id}: {sent:?}, not {want:?}");
            }
            s.selected = crate::ui::session::SelectedRow::new(A.to_string(), Some("alpha".to_string()));
            for id in [NOTES, RAW, RUN3] {
                s.overview_cursor(id)?;
                s.overview_settle()?;
                let sent = previews(w);
                ensure!(sent.is_empty(), "with alpha shown, {id} previewed {sent:?}");
            }
            Ok(())
        })
    }

    /// Opening a place shows its project's chat and leaves the cursor on the place; a later move to that chat leaves it on a file
    /// beneath the place too; a move to another session takes the cursor to that session's row. An open whose reply finds the
    /// person in another mode switches nothing.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn opening_a_place_shows_its_chat_and_leaves_the_cursor_on_the_place(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            s.overview_cursor(GEAR)?;
            s.places_chord(event_loop, false)?;
            s.enter_mode(Mode::Files);
            s.places_told(w, "gear", opened("files:code/gear"))?;
            ensure!((s.nav.mode(), s.selected.workspace_id().as_deref()) == (Mode::Files, Some("alpha")), "a reply moved a person who had left the mode");
            s.enter_mode(Mode::Projects);

            s.places_open_run3(w, event_loop)?;
            ensure!((s.projects_cursor().as_str(), s.selected.workspace_id().as_deref()) == (RUN3, Some("atlas-chat")), "after the open: {} with {:?}", s.projects_cursor(), s.selected.workspace_id());
            s.overview_cursor(NOTES)?;
            s.projects_follow_shown_session();
            ensure!(s.projects_cursor() == NOTES, "the follow moved the cursor to {}", s.projects_cursor());
            s.switch_to_workspace(A.to_string(), Some("atlas-chat".into()), None, false);
            ensure!(s.projects_cursor() == NOTES, "a switch to the chat moved the cursor to {}", s.projects_cursor());
            s.selected = crate::ui::session::SelectedRow::new(A.to_string(), Some("alpha".to_string()));
            s.projects_follow_shown_session();
            ensure!(s.projects_cursor() == "sessions:host-a:alpha-session", "with alpha shown the cursor is on {}", s.projects_cursor());
            Ok(())
        })
    }
    /// A place opens only once a frame has drawn its whole address. Its row is too narrow for a long one, so the key asks on
    /// the question, which shows it whole: any other key leaves it unopened, and `y` opens it, at that address, once a frame has
    /// drawn the question and not before; an address no question in this pane can hold opens nothing. An address a tree read
    /// has just changed is one no frame has drawn, so the key asks for it too.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_place_opens_only_once_its_whole_address_was_drawn(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let long = format!("/mnt/storage/lab/Projects/atlas/{}/run3", "2026/".repeat(40));
        let endless = format!("/srv/{}", "deep/".repeat(4000));
        let mut keys = place("keys", "code", "repository", "forge.example/acme/gear");
        keys.path = Some("analysis/private/keys/".repeat(12));
        let shown = At::of(&keys).shown();
        let places = vec![place("run3", "data", "folder", &long), place("deep", "data", "folder", &endless), keys, place("run4", "data", "folder", "/srv/data/run4")];
        self.places_wired(places, |s, w| {
            let y = |s: &mut Self| send_key(s, event_loop, Key::Character("y".into()), Modifiers::default(), false);
            let keys_row = "projects:t/atlas#code/keys";
            for (row, asked_for, words) in [(RUN3, format!("open run3 {long}"), long.as_str()), (keys_row, format!("open keys {shown}"), shown.as_str())] {
                s.overview_cursor(row)?;
                s.places_chord(event_loop, false)?;
                let Some(NavPrompt::OpenPlace { line, .. }) = s.focus_prompts.prompt() else { anyhow::bail!("no question for {row}: {:?}", s.focus_prompts.prompt()) };
                ensure!(line.contains(words), "the question is {line:?}");
                // The held key's repeat answers nothing; Enter leaves it unopened.
                s.places_chord_unseen(event_loop, true);
                ensure!(s.focus_prompts.prompt().is_some(), "a repeat answered the question");
                s.projects_arrow(event_loop, NamedKey::Enter);
                ensure!(s.focus_prompts.prompt().is_none() && s.status.text() == "the place was not opened", "Enter: {:?} {:?}", s.focus_prompts.prompt(), s.status.text());
                // Answered before a frame drew it, and then after.
                s.places_chord(event_loop, false)?;
                y(s);
                ensure!(s.focus_prompts.prompt().is_none() && asked(w, 0).is_empty(), "opened with the question not drawn");
                s.places_chord(event_loop, false)?;
                s.redraw()?;
                y(s);
                let sent = asked(w, 0);
                ensure!(sent == [asked_for], "`y` sent {sent:?}");
                ensure!(!s.status.text().contains("not opened"), "with the place asked for the line says {:?}", s.status.text());
            }
            // No question in this pane holds this one.
            let deep = "projects:t/atlas#data/deep";
            s.overview_cursor(deep)?;
            s.places_chord(event_loop, false)?;
            s.redraw()?;
            y(s);
            let sent = asked(w, 0);
            ensure!(sent.is_empty() && s.status.text() == "this pane is too small to show the place's whole address, so it was not opened", "sent {sent:?}, said {:?}", s.status.text());

            // The row showed run4's address whole; a read then changes it, and the key comes before the next frame.
            let run4 = "projects:t/atlas#data/run4";
            s.overview_cursor(run4)?;
            s.redraw()?;
            s.projects_told(w, A, SharedProjectsReply::Tree(ProjectsRead { revision: 10, ..tree(vec![place("run4", "data", "folder", "/srv/private/run4")]) }))?;
            s.overview_cursor(run4)?;
            s.places_chord_unseen(event_loop, false);
            let asks = matches!(s.focus_prompts.prompt(), Some(NavPrompt::OpenPlace { open, .. }) if open.address == "/srv/private/run4");
            ensure!(asks && asked(w, 0).is_empty(), "an address nobody was shown: {:?}", s.focus_prompts.prompt());
            // The hub goes while the question stands.
            s.redraw()?;
            s.projects_connection(w, A, false)?;
            y(s);
            ensure!(asked(w, 0).is_empty() && s.status.text() == "the hub host-a is not connected; the place was not opened", "with the hub gone: {:?}", s.status.text());
            s.projects_connection(w, A, true)?;
            Ok(())
        })
    }

    /// The hub answers that the place is at another address than the row showed: nothing is opened, listed or switched, the row
    /// shows the new address and says why, the tree is read again, and the key then opens it at the new address.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_place_whose_address_changed_is_not_opened_and_its_row_says_so(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            s.overview_cursor(RUN3)?;
            s.places_chord(event_loop, false)?;
            let _ = asked(w, 0);
            s.places_told(w, "run3", OpenPlaceReply::Changed { address: "/srv/new/run3".into(), path: None })?;
            let words = format!("its address changed, so it was not opened; {} opens the one shown now", s.bindings.first_label(crate::ui::input::keybindings::Action::ProjectsChat));
            ensure!(s.places_label(RUN3) == format!("/srv/new/run3 · {words}"), "the row says {:?}", s.places_label(RUN3));
            ensure!(s.projects_cursor_row() == Some(format!("/srv/new/run3 · {words}")), "the pane is given {:?}", s.projects_cursor_row());
            let sent = Self::projects_requests(&mut w.sent[0]);
            ensure!(matches!(sent.as_slice(), [OutgoingReq::SharedProjects { after: Some(9) }]), "after the answer the hub was sent {sent:?}");
            ensure!(s.selected.workspace_id().as_deref() == Some("alpha") && s.projects_cursor() == RUN3, "the window shows {:?}", s.selected.workspace_id());
            // The read that follows lists the new address, and the words stand.
            let mut places = Self::three_places();
            places[1].address = "/srv/new/run3".into();
            s.projects_told(w, A, SharedProjectsReply::Tree(ProjectsRead { revision: 10, ..tree(places) }))?;
            ensure!(s.places_label(RUN3) == format!("/srv/new/run3 · {words}"), "after the read the row says {:?}", s.places_label(RUN3));
            s.places_chord(event_loop, false)?;
            let sent = asked(w, 0);
            ensure!(sent == ["open run3 /srv/new/run3"], "the key then sent {sent:?}");
            Ok(())
        })
    }

    /// On a row of every kind the mode has, each key the navigation pane has in Files mode says so, the end key says what it takes on
    /// a row of neither a session nor an ended chat, and one that
    /// writes a file is refused on a place and beneath it, naming where the file really is once the place is open; nothing is sent, and
    /// the cursor and the mode stay. Right and Enter say so where nothing opens under the row, and the mode's own key where it shows.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn every_key_of_the_navigation_pane_answers_on_every_kind_of_row(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        use crate::ui::input::keybindings::{Action, ACTIONS};
        let mut places = Self::three_places();
        places[0].path = Some("src".into());
        self.places_wired(places.clone(), |s, w| {
            let mut goals = tree(places);
            goals.goals_listed = "all".into();
            let task = ProjectTask { id: "fit".into(), title: "Check the fit".into(), state: "ready".into() };
            let drift = ProjectGoal { id: "drift".into(), title: "Resolve the drift".into(), state: "open".into(), tasks: vec![task] };
            goals.nodes.get_mut("atlas").expect("Atlas").goals = vec![drift, ProjectGoal { id: "write".into(), title: "Write it up".into(), state: "met".into(), tasks: vec![] }];
            s.projects_told(w, A, SharedProjectsReply::Tree(goals))?;
            let old = sot_protocol::EndedChat { chat: "atlas-2".into(), project_root: "/projects/atlas-2".into(), agent: "claude".into(), project: sot_protocol::ProjectRef { workspace: "ws".into(), node: "atlas".into() }, used_at: String::new() };
            s.places_event(w, B, IncomingEvt::EndedChats { chats: vec![old] })?;
            s.on_workspaces(B.to_string(), vec![crate::ui::nav::ws_info("echo", "echo-session")]);
            for id in ["projects:t/atlas#goals", "projects:t/atlas#goals/drift", "projects:t/atlas#chats", "projects:sandbox"] {
                s.nav.mark_expanded(id);
                s.rebuild_projects_tree();
            }
            s.places_open_run3(w, event_loop)?;
            let gear = OpenPlaceReply::Opened { workspace_id: CHAT.into(), node_id: "files:code/gear-5e6f7a8b/src".into(), folder: "/home/u/gear".into() };
            s.overview_cursor(GEAR)?;
            s.places_chord(event_loop, false)?;
            s.places_told(w, "gear", gear)?;
            s.places_listed(w, "files:code/gear-5e6f7a8b/src", Ok(vec![crate::ui::nav::node("files:code/gear-5e6f7a8b/src/lib.jl", "lib.jl", false)]))?;
            let really = |label: &str| match label.split(" · ").next().unwrap_or_default() {
                "/srv/data/run3" => Some("/srv/data/run3"),
                "notes.txt" => Some("/srv/data/run3/notes.txt"),
                "raw" => Some("/srv/data/run3/raw"),
                "forge.example/acme/gear" => Some("/home/u/gear/src"),
                "lib.jl" => Some("/home/u/gear/src/lib.jl"),
                _ => None,
            };
            let [files, enter] = [Action::ModeFiles, Action::NavOpen].map(|a| s.bindings.first_label(a));
            let others: Vec<Action> = ACTIONS.iter().map(|spec| spec.action).filter(|a| help::is_a_files_key(*a)).collect();
            // The chord that makes a file is this mode's own key to a new chat.
            let others: Vec<Action> = others.into_iter().filter(|a| *a != Action::NewFile).collect();
            ensure!([Action::DeleteFile, Action::Upload, Action::Download, Action::CopyPath, Action::RunFresh].iter().all(|a| others.contains(a)), "the keys of other modes: {others:?}");
            let rows: Vec<(String, String, String, bool)> = s.nav.tree().rows().iter().map(|r| (r.node.id.clone(), r.node.kind.clone(), r.node.label.clone(), r.node.has_children)).collect();
            let kinds: HashSet<&str> = rows.iter().map(|r| r.1.as_str()).collect();
            ensure!(kinds.len() == 11, "the tree has rows of {kinds:?} alone");
            for sent in &mut w.sent {
                let _ = Self::projects_requests(sent);
            }
            for (at, (id, kind, label, opens)) in rows.iter().enumerate() {
                let press = |s: &mut State, action: Action| {
                    s.nav.select(at);
                    s.status.set("before");
                    let (key, held) = s.bindings.presses_of(action).remove(0);
                    send_key(s, event_loop, key, held, false);
                    (s.status.text().to_string(), s.projects_cursor(), s.nav.mode())
                };
                for &action in &others {
                    let writes = matches!(action, Action::DeleteFile | Action::Upload) && matches!(kind.as_str(), "place" | "place_entry");
                    let want = if writes {
                        format!("a place is read-only here{}", really(label).map(|path| format!("; this is really {path}")).unwrap_or_default())
                    } else {
                        format!("{} ({}) works in Files mode; {files} goes there", s.bindings.first_label(action), action.spec().label)
                    };
                    let got = press(s, action);
                    ensure!(got == (want.clone(), id.clone(), Mode::Projects), "{action:?} on {label:?}: {got:?}, not {want:?}");
                }
                let got = press(s, Action::ModeProjects).0;
                ensure!(got == "Projects mode shows now", "the mode's key on {label:?} says {got:?}");
                if !matches!(kind.as_str(), "session" | "chat_ended") {
                    let got = press(s, Action::SessionDestroy).0;
                    ensure!(got == "put the cursor on a session to end it, or on an ended chat to delete it", "the end key on {label:?} says {got:?}");
                }
                let ends = !opens && !matches!(kind.as_str(), "place" | "chat_ended");
                for action in [Action::NavExpand, Action::NavOpen].into_iter().filter(|a| ends && !(kind == "session" && *a == Action::NavOpen)) {
                    let want = if kind == "session" { format!("{enter} shows this session") } else { "nothing opens under this row".to_string() };
                    let got = press(s, action).0;
                    ensure!(got == want, "{action:?} on {label:?} says {got:?}, not {want:?}");
                }
                let sent = (Self::projects_requests(&mut w.sent[0]).len(), Self::projects_requests(&mut w.sent[1]).len());
                ensure!(sent == (0, 0), "on {label:?} the keys sent {sent:?} requests");
            }
            // A folder whose listing is out, and a place whose open is.
            s.overview_cursor(RAW)?;
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            ensure!(s.status.text() == "the hub has not listed this folder yet", "Right on a folder not listed yet says {:?}", s.status.text());
            s.places_listed(w, &format!("{NODE}/raw"), Ok(Vec::new()))?;
            ensure!(!s.status.text().contains("not listed"), "the folder listed, the line says {:?}", s.status.text());
            let mut again = Self::three_places();
            again.push(place("run4", "data", "folder", "/srv/data/run4"));
            s.projects_told(w, A, SharedProjectsReply::Tree(ProjectsRead { revision: 10, ..tree(again) }))?;
            s.overview_cursor("projects:t/atlas#data/run4")?;
            s.places_chord(event_loop, false)?;
            for key in ["the chord", "Right"] {
                s.status.set("before");
                if key == "Right" { s.projects_arrow(event_loop, NamedKey::ArrowRight) } else { s.places_chord(event_loop, false)? }
                ensure!(s.status.text() == "the hub is opening this place", "{key} while the open is out says {:?}", s.status.text());
            }
            Ok(())
        })
    }

    /// The words the status line has about a place go at once when a place is asked for, and when the hub answers: the refusal at
    /// the question, answered `y` the next time, and the key that Right names, pressed meanwhile or before. Words another action
    /// said stand.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_status_lines_words_about_a_place_go_when_it_opens(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let long = format!("/mnt/storage/lab/Projects/atlas/{}/run3", "2026/".repeat(40));
        let places = vec![place("run3", "data", "folder", &long), place("run4", "data", "folder", "/srv/data/run4")];
        self.places_wired(places, |s, w| {
            let how = format!("{} opens this place in the project's chat", s.bindings.first_label(crate::ui::input::keybindings::Action::ProjectsChat));
            s.overview_cursor(RUN3)?;
            s.places_chord(event_loop, false)?;
            s.projects_arrow(event_loop, NamedKey::Enter);
            ensure!(s.status.text() == "the place was not opened", "the refused question says {:?}", s.status.text());
            s.places_chord(event_loop, false)?;
            s.redraw()?;
            send_key(s, event_loop, Key::Character("y".into()), Modifiers::default(), false);
            ensure!(!s.status.text().contains("not opened"), "asked for, the line says {:?}", s.status.text());
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            s.places_told(w, "run3", opened(NODE))?;
            ensure!(!s.status.text().contains("opens this place"), "opened, the line says {:?}", s.status.text());

            let run4 = "projects:t/atlas#data/run4";
            s.overview_cursor(run4)?;
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            ensure!(s.status.text() == how, "Right says {:?}", s.status.text());
            s.places_chord(event_loop, false)?;
            ensure!(s.status.text() != how, "asked for, the line says {:?}", s.status.text());
            s.status.set("another action's words");
            s.places_told(w, "run4", opened("files:data/run4-1a2b3c4d"))?;
            ensure!(s.status.text() == "another action's words", "the reply took another action's words: {:?}", s.status.text());
            Ok(())
        })
    }

    /// A reply changes what is shown only for a person who has done nothing since the key. With a key pressed or the mouse, or
    /// the cursor or the keys moved by something else, it changes the row's words alone: the shown session, the agent pane's
    /// target, the cursor and the keys stay, and no listing is asked until the row is opened.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_late_reply_changes_the_rows_words_and_nothing_else(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        type Act = fn(&mut State, &ActiveEventLoop) -> anyhow::Result<()>;
        let acts: [(&str, Act); 5] = [
            ("the cursor moved", |s, e| {
                s.projects_arrow(e, NamedKey::ArrowUp);
                Ok(())
            }),
            ("the cursor moved and back", |s, e| {
                s.projects_arrow(e, NamedKey::ArrowUp);
                s.projects_arrow(e, NamedKey::ArrowDown);
                Ok(())
            }),
            ("typing in the agent pane", |s, e| {
                s.set_focus(PaneFocus::Llm);
                send_key(s, e, Key::Character("k".into()), Modifiers::default(), false);
                Ok(())
            }),
            ("the keys given to another pane by a page", |s, _| {
                s.set_focus(PaneFocus::Llm);
                Ok(())
            }),
            ("the cursor moved by a page", |s, _| s.overview_cursor(ATLAS)),
        ];
        for (what, act) in acts {
            self.places_wired(Self::three_places(), |s, w| {
                s.overview_cursor(RUN3)?;
                s.places_chord(event_loop, false)?;
                act(s, event_loop)?;
                let before = (s.selected.workspace_id().clone(), s.agent_pane.target(), s.focus_prompts.focus(), s.projects_cursor());
                let _ = asked(w, 0);
                s.places_told(w, "run3", opened(NODE))?;
                let after = (s.selected.workspace_id().clone(), s.agent_pane.target(), s.focus_prompts.focus(), s.projects_cursor());
                ensure!(after == before, "{what}: {before:?} became {after:?}");
                let sent = asked(w, 0);
                let right = s.bindings.first_label(crate::ui::input::keybindings::Action::NavExpand);
                ensure!(sent.is_empty() && s.places_label(RUN3) == format!("/srv/data/run3 · opened; {right} lists it"), "{what}: sent {sent:?}, the row says {:?}", s.places_label(RUN3));
                // The person's own key on the row lists it, and shows no other session.
                s.set_focus(PaneFocus::NavTree);
                s.overview_cursor(RUN3)?;
                s.projects_arrow(event_loop, NamedKey::ArrowRight);
                let sent = asked(w, 0);
                ensure!(sent == [format!("list {CHAT} {NODE}")] && s.selected.workspace_id().as_deref() == Some("alpha"), "{what}: Right sent {sent:?}");
                Ok(())
            })?;
        }
        Ok(())
    }

    /// A chat the window cannot attach is not shown, and the reply that opened a place in it lists nothing: the status line says
    /// why, the place's row stays closed and says which key lists it, and the shown session, the cursor and the keys stay.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_place_in_a_chat_that_cannot_be_shown_stays_closed_and_the_reason_is_said(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            let mut listed = s.row_directory.rows(A).unwrap_or_default().to_vec();
            for row in listed.iter_mut().filter(|row| row.workspace_id == CHAT) {
                row.session_name.clear();
            }
            s.on_workspaces(A.to_string(), listed);
            s.overview_cursor(RUN3)?;
            s.places_chord(event_loop, false)?;
            let sent = asked(w, 0);
            ensure!(sent == ["open run3 /srv/data/run3"], "the key sent {sent:?}");
            let before = (s.selected.workspace_id().clone(), s.agent_pane.target(), s.focus_prompts.focus(), s.projects_cursor());
            s.places_told(w, "run3", opened(NODE))?;
            let after = (s.selected.workspace_id().clone(), s.agent_pane.target(), s.focus_prompts.focus(), s.projects_cursor());
            ensure!(after == before && s.status.text().contains("no attachment target"), "{before:?} became {after:?}, and the line says {:?}", s.status.text());
            let (sent, right) = (asked(w, 0), s.bindings.first_label(crate::ui::input::keybindings::Action::NavExpand));
            ensure!(sent.is_empty() && s.places_label(RUN3) == format!("/srv/data/run3 · opened; {right} lists it"), "sent {sent:?}, the row says {:?}", s.places_label(RUN3));
            Ok(())
        })
    }

    /// What the cursor's row says is given to the pane whole, which shows it where the row is too narrow, on a row of every kind the
    /// mode has, the `Projects` row that names the command to join a workspace among them, and in no other mode; and the row that
    /// says what a long listing left out is no file: nothing is previewed on it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_cursors_row_is_read_whole_whatever_it_is_of_and_a_cut_listings_last_row_previews_nothing(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            s.places_open_run3(w, event_loop)?;
            let mut listed = entries(NODE);
            listed.push(crate::ui::nav::node("left_out:data/run3-1a2b3c4d/x.txt", "7 of 9 entries are not listed, those after raw/", false));
            s.projects_arrow(event_loop, NamedKey::ArrowLeft);
            s.projects_arrow(event_loop, NamedKey::ArrowRight);
            s.places_listed(w, NODE, Ok(listed))?;
            s.overview_cursor(&format!("{RUN3}/left_out:data%2Frun3-1a2b3c4d%2Fx.txt"))?;
            let _ = previews(w);
            s.overview_settle()?;
            s.overview_settle()?;
            let sent = previews(w);
            ensure!(sent.is_empty() && !s.overview_wanted(), "on the last row {sent:?} was previewed, the overview wanted: {}", s.overview_wanted());

            // Two computers list a session each, so the Sandbox has a row for each computer, and one an ended chat.
            let old = sot_protocol::EndedChat { chat: "atlas-2".into(), project_root: "/projects/atlas-2".into(), agent: "claude".into(), project: sot_protocol::ProjectRef { workspace: "ws".into(), node: "atlas".into() }, used_at: String::new() };
            s.places_event(w, B, IncomingEvt::EndedChats { chats: vec![old] })?;
            s.on_workspaces(B.to_string(), vec![crate::ui::nav::ws_info("echo", "echo-session")]);
            for id in ["projects:t/atlas#chats", "projects:sandbox"] {
                s.nav.mark_expanded(id);
                s.rebuild_projects_tree();
            }
            let each_row = |s: &mut State| -> anyhow::Result<HashSet<String>> {
                let rows: Vec<(String, String)> = s.nav.tree().rows().iter().map(|r| (r.node.kind.clone(), r.node.label.clone())).collect();
                for (at, (kind, says)) in rows.iter().enumerate() {
                    s.nav.select(at);
                    ensure!(s.projects_cursor_row().as_ref() == Some(says), "on the {kind} row the pane is given {:?}, not {says:?}", s.projects_cursor_row());
                }
                Ok(rows.into_iter().map(|(kind, _)| kind).collect())
            };
            let kinds = each_row(s)?;
            let every = ["projects", "project", "project_group", "chat_ended", "place", "place_entry", "projects_sandbox", "projects_computer", "session"];
            ensure!(every.iter().all(|kind| kinds.contains(*kind)), "the tree has rows of {kinds:?} alone");
            let words = "this daemon has joined no shared workspace; join one with `sotd shared join`, giving the invitation on standard input";
            s.projects_told(w, A, SharedProjectsReply::NotJoined(words.into()))?;
            each_row(s)?;
            s.nav.select(0);
            ensure!(s.projects_cursor_row() == Some(format!("Projects · {words}")), "nothing joined: {:?}", s.projects_cursor_row());
            s.enter_mode(Mode::Files);
            ensure!(s.projects_cursor_row().is_none(), "in Files mode the pane is given {:?}", s.projects_cursor_row());
            s.enter_mode(Mode::Projects);
            Ok(())
        })
    }
    /// A place opens in the chat of its project the window shows, on the hub, and in the one the hub picks where it shows none. One
    /// open in a session the hub lists no more is not opened. Where the project's chats have all ended the row says so, and the key
    /// opens the last one again.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_place_opens_in_the_shown_chat_and_says_when_its_chats_have_ended(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            let of = |node: &str| Some(sot_protocol::ProjectRef { workspace: "ws".into(), node: node.into() });
            let chat = |slug: &str, node: &str| {
                let mut chat = crate::ui::nav::ws_info(slug, &format!("{slug}-session"));
                (chat.project_chat, chat.project) = (true, of(node));
                chat
            };
            let alpha = || crate::ui::nav::ws_info("alpha", "alpha-session");
            let ended = |name: &str| sot_protocol::EndedChat { chat: name.into(), project_root: format!("/projects/{name}"), agent: "claude".into(), project: of("atlas").unwrap(), used_at: "2026-12-21T12:00:00Z".into() };
            let lists = |s: &mut State, w: &Wired, host: &str, sessions: Vec<crate::net::transport::WorkspaceInfo>, chats: Vec<sot_protocol::EndedChat>| -> anyhow::Result<()> {
                s.places_event(w, host, IncomingEvt::EndedChats { chats })?;
                s.places_event(w, host, IncomingEvt::Workspaces { workspaces: sessions })
            };
            lists(s, w, A, vec![alpha(), chat("atlas-chat", "atlas"), chat("atlas-2", "atlas"), chat("beacon-1", "beacon")], Vec::new())?;
            lists(s, w, B, vec![chat("atlas-9", "atlas")], Vec::new())?;
            for (host, slug, named) in [(A, "atlas-2", Some("ws-atlas-2-0000")), (A, "atlas-chat", Some(CHAT)), (A, "alpha", None), (A, "beacon-1", None), (B, "atlas-9", None)] {
                s.switch_to_workspace(host.to_string(), Some(slug.into()), None, false);
                s.set_focus(PaneFocus::NavTree);
                s.overview_cursor(GEAR)?;
                s.places_chord(event_loop, false)?;
                let sent: Vec<_> = Self::projects_requests(&mut w.sent[0]).into_iter().filter_map(|r| if let OutgoingReq::SharedOpenPlace { pointer, chat, .. } = r { Some((pointer, chat)) } else { None }).collect();
                ensure!(sent == [("gear".to_string(), named.map(String::from))], "with {slug} of {host} shown the hub was sent {sent:?}");
                s.places_told(w, "gear", OpenPlaceReply::Shut { why: "slow".into(), words: String::new() })?;
            }

            // open in the second chat, which then ends, the first with it
            let second = "ws-atlas-2-0000";
            s.switch_to_workspace(A.to_string(), Some("atlas-2".into()), None, false);
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor(RUN3)?;
            s.places_chord(event_loop, false)?;
            s.places_told(w, "run3", OpenPlaceReply::Opened { workspace_id: second.into(), node_id: NODE.into(), folder: "/srv/data/run3".into() })?;
            s.places_event(w, A, IncomingEvt::PlaceChildren { workspace_id: second.into(), node_id: NODE.into(), reply: Ok(entries(NODE)) })?;
            ensure!(s.places_label(NOTES) == "notes.txt", "in the second chat: {}", s.places_label(NOTES));
            lists(s, w, A, vec![alpha(), chat("atlas-chat", "atlas")], vec![ended("atlas-2")])?;
            ensure!(s.places_label(RUN3) == "/srv/data/run3" && !s.projects_rows().iter().any(|r| r.contains("notes.txt")), "its chat ended and the place says {:?} in {:?}", s.places_label(RUN3), s.projects_rows());
            lists(s, w, A, vec![alpha()], vec![ended("atlas-chat"), ended("atlas-2")])?;
            let chord = s.bindings.first_label(crate::ui::input::keybindings::Action::ProjectsChat);
            ensure!(s.places_label(RUN3) == format!("/srv/data/run3 · no chat runs; {chord} opens the last one again"), "with every chat ended the place says {:?}", s.places_label(RUN3));
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor(RUN3)?;
            let _ = Self::projects_requests(&mut w.sent[0]);
            s.places_chord(event_loop, false)?;
            let sent: Vec<String> = Self::projects_requests(&mut w.sent[0]).iter().map(|r| format!("{r:?}")).collect();
            ensure!(sent == [r#"ReopenChat { chat: "atlas-chat" }"#], "the key sent {sent:?}");
            for slug in ["atlas-2", "atlas-9", "beacon-1"] {
                s.forget_destroyed_row_views(&(if slug == "atlas-9" { B } else { A }).to_string(), slug);
            }
            Ok(())
        })
    }

    /// Where the window shows the project's chat already, an open switches to nothing: the hub is told of no session shown and
    /// is asked for the listing alone.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_chat_already_shown_is_not_switched_to_again(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.places_wired(Self::three_places(), |s, w| {
            s.switch_to_workspace(A.to_string(), Some("atlas-chat".into()), None, false);
            s.overview_cursor(RUN3)?;
            s.places_chord(event_loop, false)?;
            let _ = Self::projects_requests(&mut w.sent[0]);
            s.places_told(w, "run3", opened(NODE))?;
            let sent = Self::projects_requests(&mut w.sent[0]);
            ensure!(matches!(sent.as_slice(), [OutgoingReq::PlaceChildren { .. }]), "the hub was sent {sent:?}");
            Ok(())
        })
    }
}
