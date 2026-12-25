//! The glue of a project's places: opening one in its project's chat, listing its folders, and what the window shows beside
//! it. What the hub said and the rows it makes are `places.rs`'s. The window asks only the hub, and only by a pointer's id with
//! the address the person was shown, which the hub compares and never opens itself, or by a node id the hub gave: it makes no
//! node id of its own.

use super::*;
use crate::net::transport::{OpenPlaceReply, OutgoingReq};
use crate::ui::input::keybindings::Action;
use crate::ui::input::PlaceOpen;

/// The words of a key on a place whose open is out.
const OPENING: &str = "the hub is opening this place";

impl State {
    /// What a place's words name of the hub: its name, whether it is connected, the sessions it lists, and the nodes with a
    /// chat among them and with an ended one.
    pub(super) fn hub_facts(&self) -> HubFacts {
        let Ok(host) = self.hub_host() else { return HubFacts::default() };
        let listed = self.row_directory.rows(&host).unwrap_or_default();
        let here = |p: &&sot_protocol::ProjectRef| Some(p.workspace.as_str()) == self.projects.workspace();
        HubFacts {
            name: host_label(&self.hosts.declared_host, &host).to_string(),
            connected: self.hosts.host_connected.get(&host) == Some(&true),
            chord: self.bindings.first_label(Action::ProjectsChat),
            expand: self.bindings.first_label(Action::NavExpand),
            sessions: listed.iter().map(|w| w.workspace_id.clone()).collect(),
            chats: listed.iter().filter(|w| w.project_chat).filter_map(|w| w.project.as_ref()).filter(here).map(|p| p.node.clone()).collect(),
            ended: self.projects.ended_on(&host).iter().map(|c| &c.project).filter(here).map(|p| p.node.clone()).collect(),
            host,
        }
    }

    /// The place the cursor's row is, by its node and its pointer.
    fn cursored_place(&self) -> Option<(&TreeNode, &str, &str)> {
        let node = &self.nav.tree().rows().get(self.nav.tree().selected())?.node;
        let field = |key| node.payload.get(key).and_then(|v| v.as_str());
        (node.kind == "place").then_some((node, field("node")?, field("pointer")?))
    }

    /// `projects.chat` on a place's row: the hub is asked, once at a time, to open the place in the project's chat, where the
    /// last frame drew its whole address on the row; where the row was too narrow for it, a question shows it whole and asks. A
    /// place of a type that does not open is said on the status line and nothing is sent. False where the key is the project's
    /// and not the place's: on any other row, with the hub not connected and with no chat running there.
    pub(super) fn open_place_key(&mut self) -> bool {
        let Some((row, node, pointer)) = self.cursored_place() else { return false };
        let Some(place) = self.projects.place(pointer) else { return false };
        let (opens, at, node, pointer, row, facts) = (place.opens, At::of(place), node.to_string(), pointer.to_string(), row.id.clone(), self.hub_facts());
        if !opens {
            self.say_of_place("this place does not open as files");
        } else if !facts.connected || !facts.chats.contains(&node) {
            return false;
        } else if self.projects.places().was_drawn(&pointer, &at) {
            self.ask_open_place(PlaceOpen { node, pointer, address: at.address, path: at.path, row });
        } else if self.projects.places().is_out(&pointer) {
            self.say_of_place(OPENING);
        } else {
            let line = format!("open {} in the project's chat on {}? {}: open · any other key leaves it", at.shown(), facts.name, self.bindings.first_label(Action::ProjectsOpenPlace));
            self.focus_prompts.open_place(PlaceOpen { node, pointer, address: at.address, path: at.path, row }, line);
        }
        self.window.request_redraw();
        true
    }

    /// The status line's words about a place. They go when the next place is asked for and when the hub answers
    /// (`place_words_over`), so none stands beside a tree that shows otherwise.
    fn say_of_place(&mut self, words: impl Into<String>) {
        self.status.set(words);
        self.projects.places().note_said(self.status.text());
        self.window.request_redraw();
    }

    /// Takes the words last said of a place off the status line, where they still stand.
    fn place_words_over(&mut self) {
        if self.projects.places().take_said().as_deref() == Some(self.status.text()) {
            self.status.clear();
            self.rebuild_connection_status();
        }
    }

    /// Any answer to the question but yes.
    pub(in crate::ui) fn leave_place_unopened(&mut self) {
        self.cancel_nav_prompt();
        self.projects.places().note_said(self.status.text());
    }

    /// The question's yes. It opens the place at the address it showed, and nothing where the pane was too small to draw that
    /// address whole or the hub has gone since.
    pub(in crate::ui) fn open_place_answer(&mut self) {
        let Some(open) = self.focus_prompts.take_place_open() else { return };
        let (at, facts) = (At { address: open.address.clone(), path: open.path.clone() }, self.hub_facts());
        if !facts.connected {
            self.say_of_place(format!("the hub {} is not connected; the place was not opened", facts.name));
        } else if self.projects.places().was_drawn(&open.pointer, &at) {
            self.ask_open_place(open);
        } else {
            self.say_of_place("this pane is too small to show the place's whole address, so it was not opened");
        }
        self.window.request_redraw();
    }

    /// Asks the hub to open the place at the address the person was shown, in the chat they are in where that is one of its project's:
    /// the hub opens it in the first that runs otherwise.
    fn ask_open_place(&mut self, open: PlaceOpen) {
        let PlaceOpen { node, pointer, address, path, row } = open;
        let Ok(hub) = self.hub_host() else { return };
        self.place_words_over();
        if self.projects.places().ask(&pointer, At { address: address.clone(), path: path.clone() }, &row) {
            let project = self.projects.project(&self.projects_hub(), &node);
            let chat = project.and_then(|(project, _)| self.shown_chat(&hub, &project)).map(|w| w.workspace_id.clone());
            if let Err(e) = self.send_to(&hub, OutgoingReq::SharedOpenPlace { pointer, address, path, chat }) {
                tracing::warn!(target: "sot::ui::nav::projects", error = %e, "drop shared.open_place request; channel closed");
            }
            self.rebuild_projects_tree();
        } else {
            self.say_of_place(OPENING);
        }
    }

    /// What the frame just drawn showed whole of the places: `rows` is the text drawn on each row of the tree in view, by its
    /// place in the tree, and `prompt` the lines of the question. Text that was cut, or that a cell cannot show as it is, is
    /// not the address, so it never counts.
    pub(in crate::ui) fn note_drawn_places(&mut self, rows: &[(usize, String)], prompt: &str) {
        let mut whole = std::collections::HashMap::new();
        if self.nav.mode() == Mode::Projects {
            for (at, drawn) in rows {
                let pointer = self.nav.tree().rows().get(*at).filter(|r| r.node.kind == "place").and_then(|r| r.node.payload.get("pointer")?.as_str());
                let Some(place) = pointer.and_then(|pointer| self.projects.place(pointer)) else { continue };
                let shown = At::of(place).shown();
                if drawn.split_once(&shown).is_some_and(|(_, after)| after.is_empty() || after.starts_with(" · ")) {
                    whole.insert(place.pointer.clone(), At::of(place));
                }
            }
            if let Some(NavPrompt::OpenPlace { open, .. }) = self.focus_prompts.prompt() {
                // A wrapped line drops the space it breaks at.
                let tight = |text: &str| text.split_whitespace().collect::<String>();
                let at = At { address: open.address.clone(), path: open.path.clone() };
                if tight(prompt).contains(&tight(&at.shown())) {
                    whole.insert(open.pointer.clone(), at);
                }
            }
        }
        self.projects.places().drew(whole);
    }

    /// The hub's reply to an open. Where the person has done nothing since the key, with the cursor and the keys still on the
    /// place, its row opens on its listing and the window shows the chat it is in, the cursor and the keys staying in the tree.
    /// Otherwise, and where the window cannot show the chat, the reply changes what the row says and nothing else, since a switch
    /// would give what the person types next to another agent. A place the hub no longer lists, or lists at another address, has the tree read again.
    pub(in crate::ui) fn on_shared_open_place(&mut self, host: &HostKey, pointer: &str, reply: OpenPlaceReply) {
        if self.hub_host().as_ref() != Ok(host) {
            return;
        }
        let opened = if let OpenPlaceReply::Opened { workspace_id, node_id, .. } = &reply { Some((workspace_id.clone(), node_id.clone())) } else { None };
        let gone = matches!(&reply, OpenPlaceReply::Shut { why, .. } if why == "not_listed");
        let moved = if let OpenPlaceReply::Changed { address, path } = &reply { Some(At { address: address.clone(), path: path.clone() }) } else { None };
        let Some(Told { row, awaited }) = self.projects.places().told(pointer, reply) else { return };
        self.place_words_over();
        if let Some(at) = &moved {
            self.projects.place_moved(pointer, at);
        }
        if gone || moved.is_some() {
            self.read_projects();
        }
        let here = awaited && self.focus_prompts.focus() == PaneFocus::NavTree && self.cursored_place().is_some_and(|(node, ..)| node.id == row);
        let listed = opened.filter(|(workspace_id, _)| here && self.hub_facts().sessions.contains(workspace_id));
        self.rebuild_projects_tree();
        let Some((workspace_id, node_id)) = listed else { return };
        // A chat the window cannot show is refused with its reason, and the row stays closed, saying which key lists it.
        let shown = self.shows_hub_session(host, &workspace_id)
            || match self.row_directory.resolve(host, &workspace_id) {
                Ok(target) => self.switch_to_resolved_workspace(target, true),
                Err(reason) => {
                    self.refuse_result(&reason);
                    false
                }
            };
        if shown {
            self.ask_place_listing(workspace_id, node_id);
            self.rebuild_projects_rows(&[row], None);
        }
    }

    /// One listing of a folder of an opened place, asked of the hub in the chat's session.
    pub(super) fn ask_place_listing(&mut self, workspace_id: String, node_id: String) {
        let Ok(hub) = self.hub_host() else { return };
        self.projects.places().list(&workspace_id, &node_id);
        if let Err(e) = self.send_to(&hub, OutgoingReq::PlaceChildren { workspace_id, node_id }) {
            tracing::warn!(target: "sot::ui::nav::projects", error = %e, "drop tree.children request for a place; channel closed");
        }
    }

    /// The hub's listing of a folder whose row is open.
    pub(in crate::ui) fn on_place_children(&mut self, host: &HostKey, workspace_id: String, node_id: String, reply: Result<Vec<TreeNode>, String>) {
        if self.hub_host().as_ref() == Ok(host) && self.projects.places().listed(workspace_id, node_id, reply) {
            self.place_words_over();
            self.rebuild_projects_tree();
        }
    }

    /// Right and Enter on a row with nothing beneath it to go into.
    pub(super) fn say_nothing_beneath(&mut self) {
        let folder = self.nav.tree().rows().get(self.nav.tree().selected()).and_then(|r| listed_as(&r.node)).map(|(_, workspace_id, node_id)| (workspace_id.to_string(), node_id.to_string()));
        let awaited = folder.is_some_and(|(workspace_id, node_id)| self.projects.places().awaits_listing(&workspace_id, &node_id));
        self.say_of_place(if awaited { "the hub has not listed this folder yet" } else { "nothing opens under this row" });
    }

    /// The hub's link ended: nothing it opened is held, and the next open finds the link it already made.
    pub(in crate::ui) fn places_link_ended(&mut self, host: &HostKey) {
        if self.hub_host().as_ref() == Ok(host) {
            self.projects.places().ended();
        }
    }

    /// Right and Enter on a place that is not opened send nothing: the status line says which key opens it, or that none does.
    pub(super) fn say_how_a_place_opens(&mut self) -> bool {
        let Some((_, _, pointer)) = self.cursored_place().filter(|(row, ..)| !row.has_children) else { return false };
        let pointer = pointer.to_string();
        if self.projects.place(&pointer).is_some_and(|place| !place.opens) {
            self.say_of_place("this place does not open as files");
        } else if self.projects.places().is_out(&pointer) {
            self.say_of_place(OPENING);
        } else {
            let chord = self.bindings.first_label(Action::ProjectsChat);
            self.say_of_place(format!("{chord} opens this place in the project's chat"));
        }
        true
    }

    /// The window shows the session of `host` whose row id is `workspace_id`.
    fn shows_hub_session(&self, host: &str, workspace_id: &str) -> bool {
        let slug = self.row_directory.rows(host).unwrap_or_default().iter().find(|w| w.workspace_id == workspace_id).map(|w| w.slug.as_str());
        self.shows_session(host, [slug, Some(workspace_id)])
    }

    /// The node id of an opened place's row, or of a row beneath one, while the window shows the session the place is open in.
    pub(in crate::ui) fn shown_place_node<'a>(&self, node: &'a TreeNode) -> Option<&'a str> {
        listed_as(node).filter(|(host, workspace_id, _)| self.shows_hub_session(host, workspace_id)).map(|(_, _, node_id)| node_id)
    }

    /// The tree's cursor is on an opened place, or beneath one, and the window shows the session it is open in.
    pub(in crate::ui) fn cursor_in_shown_place(&self) -> bool {
        self.nav.tree().rows().get(self.nav.tree().selected()).is_some_and(|row| self.shown_place_node(&row.node).is_some())
    }
}
