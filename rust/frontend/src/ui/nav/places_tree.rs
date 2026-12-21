//! The glue of a project's places. What the hub said of them and the rows it makes are `places.rs`'s.

use super::*;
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
}
