//! The glue of a project's places: opening one in its project's chat, listing its folders, and what the window shows beside
//! it. What the hub said and the rows it makes are `places.rs`'s. The window asks only the hub, and only by a pointer's id or
//! by a node id the hub gave: it makes no node id of its own and opens nothing at an address.

use super::*;
use crate::net::transport::{OpenPlaceReply, OutgoingReq};
use crate::ui::input::keybindings::Action;

impl State {
    /// What a place's words name of the hub: its name, whether it is connected, the sessions it lists and the nodes with a
    /// chat among them.
    pub(super) fn hub_facts(&self) -> HubFacts {
        let Ok(host) = self.hub_host() else { return HubFacts::default() };
        let listed = self.row_directory.rows(&host).unwrap_or_default();
        HubFacts {
            name: host_label(&self.hosts.declared_host, &host).to_string(),
            connected: self.hosts.host_connected.get(&host) == Some(&true),
            chord: self.bindings.first_label(Action::ProjectsChat),
            sessions: listed.iter().map(|w| w.workspace_id.clone()).collect(),
            chats: listed.iter().filter(|w| w.project_chat).filter_map(|w| w.project.as_ref()).filter(|p| Some(p.workspace.as_str()) == self.projects.workspace()).map(|p| p.node.clone()).collect(),
            host,
        }
    }

    /// The place the cursor's row is, by its node and its pointer.
    fn cursored_place(&self) -> Option<(&TreeNode, &str, &str)> {
        let node = &self.nav.tree().rows().get(self.nav.tree().selected())?.node;
        let field = |key| node.payload.get(key).and_then(|v| v.as_str());
        (node.kind == "place").then_some((node, field("node")?, field("pointer")?))
    }

    /// `projects.chat` on a place's row: the hub is asked, once at a time, to open the place in the project's chat. A place of
    /// a type that does not open is said on the status line and nothing is sent. False where the key is the project's and not
    /// the place's: on any other row, with the hub not connected and with no chat there yet.
    pub(super) fn open_place_key(&mut self) -> bool {
        let Some((row, node, pointer)) = self.cursored_place() else { return false };
        let (row, pointer) = (row.id.clone(), pointer.to_string());
        let facts = self.hub_facts();
        if !self.projects.place_opens(&pointer) {
            self.status.set("this place does not open as files");
        } else if !facts.connected || !facts.chats.contains(node) {
            return false;
        } else if self.projects.places().ask(&pointer, &row) {
            if let Err(e) = self.send_to(&facts.host, OutgoingReq::SharedOpenPlace { pointer }) {
                tracing::warn!(target: "sot::ui::nav::projects", error = %e, "drop shared.open_place request; channel closed");
            }
            self.rebuild_projects_tree();
        }
        self.window.request_redraw();
        true
    }

    /// The words the cursor's row says after its name, on a place's row or one beneath a place, for a pane too narrow to show
    /// them on the row.
    pub(in crate::ui) fn cursor_words(&self) -> Option<String> {
        let node = &self.nav.tree().rows().get(self.nav.tree().selected())?.node;
        matches!(node.kind.as_str(), "place" | "place_entry").then(|| node.payload.get("words")?.as_str().map(String::from)).flatten()
    }

    /// The hub's reply to an open. An opened place's row opens on its listing and the window shows the chat it is in, the
    /// cursor and the keys staying in the tree; a person who has left the mode meanwhile finds the place opened and is moved
    /// nowhere. A place the hub no longer lists has the tree read again.
    pub(in crate::ui) fn on_shared_open_place(&mut self, host: &HostKey, pointer: &str, reply: OpenPlaceReply) {
        if self.hub_host().as_ref() != Ok(host) {
            return;
        }
        let opened = if let OpenPlaceReply::Opened { workspace_id, node_id, .. } = &reply { Some((workspace_id.clone(), node_id.clone())) } else { None };
        let gone = matches!(&reply, OpenPlaceReply::Shut { why, .. } if why == "not_listed");
        let Some(row) = self.projects.places().told(pointer, reply) else { return };
        if gone {
            self.read_projects();
        }
        let listed = opened.filter(|(workspace_id, _)| self.nav.mode() == Mode::Projects && self.hub_facts().sessions.contains(workspace_id));
        let Some((workspace_id, node_id)) = listed else { return self.rebuild_projects_tree() };
        self.ask_place_listing(workspace_id.clone(), node_id);
        self.rebuild_projects_rows(&[row], None);
        if !self.shows_hub_session(host, &workspace_id) {
            match self.row_directory.resolve(host, &workspace_id) {
                Ok(target) => { self.switch_to_resolved_workspace(target, true); }
                Err(reason) => self.refuse_result(&reason),
            }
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
            self.rebuild_projects_tree();
        }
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
        if !self.projects.place_opens(pointer) {
            self.status.set("this place does not open as files");
        } else {
            let chord = self.bindings.first_label(Action::ProjectsChat);
            self.status.set(format!("{chord} opens this place in the project's chat"));
        }
        self.window.request_redraw();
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
