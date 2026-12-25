//! The Projects mode's keys that reach a daemon: placing a session in a project, and going to a project's chat, opening an ended
//! one again, asking to start one or to delete an ended one. What is held and which daemons keep projects are `projects.rs`'s.

use super::*;
use crate::net::transport::{WorkspaceInfo, WorkspacePlacedInfo};
use crate::ui::input::keypress::KeyPress;

/// The words where a chat's start is asked while another is out.
const STARTING: &str = "a chat is being started; it shows once its computer has made it";
/// The words where the place key finds no project to offer.
const NO_PROJECTS: &str = "no projects are listed to place it in";

impl State {
    /// The words over the navigation pane while a session is held for placing.
    pub(in crate::ui) fn placing_words(&self) -> Option<String> {
        self.projects.held().map(|held| format!("placing {}", held.label))
    }

    /// `projects.place`. On a session's row it holds that session; with one held, a project's row or a row inside it places it
    /// there, and the Sandbox takes it out of its project. Any other row says what the key takes and changes nothing.
    pub(in crate::ui) fn projects_place_key(&mut self) {
        let (rows, at) = (self.nav.tree().rows(), self.nav.tree().selected());
        let Some(row) = rows.get(at) else { return };
        if row.node.kind == "session" {
            let field = |key| row.node.payload.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string();
            return self.hold_session(field("host"), field("workspace_id"));
        }
        let project = match project_node(rows, at) {
            Some(node) => Some(node),
            None if row.node.kind == "projects_sandbox" => None,
            None => {
                let what = self.projects.held().map_or("put the cursor on a session to hold it for placing".to_string(), |held| {
                    format!("put the cursor on a project to place {} there, or on the Sandbox to take it out of its project", held.label)
                });
                return self.say(what);
            }
        };
        let project = match project.map(|node| self.projects.project(&self.projects_hub(), &node)) {
            Some(None) if self.projects.held().is_some() => return self.say(NO_PROJECTS),
            found => found.flatten().map(|(project, _)| project),
        };
        let Some(Held { host, workspace_id, label }) = self.projects.let_go() else { return self.say("put the cursor on a session to hold it for placing") };
        // Asked at the send, since the daemon's hello may have been told again since the session was held.
        if let Some(words) = self.keeps_no_project(&host) {
            return self.say(words);
        }
        // What was asked, in words that stay true if the connection ends before the answer.
        let computer = host_label(&self.hosts.declared_host, &host);
        let asked = match &project {
            Some(project) => format!("asked {computer} to place {label} in {}", self.projects.name_of(project)),
            None => format!("asked {computer} to take {label} out of its project"),
        };
        if let Err(e) = self.send_to(&host, OutgoingReq::WorkspacePlace { workspace_id, project }) {
            tracing::warn!(target: "sot::ui::nav::projects", error = %e, %host, "drop workspace.place request; channel closed");
            return self.say(format!("{label} was not placed · channel closed"));
        }
        self.say(asked);
    }

    /// A key the navigation pane has in another mode and not in this one: the status line says which mode has it, so it does not
    /// do nothing in silence. One that writes a file is refused on a place's row, and beneath one, in the words the hub refuses such a
    /// write with (files' `place_read_only`), naming where the row's file really is once the hub has said it. True where it was such a key.
    pub(in crate::ui) fn projects_key_of_another_mode(&mut self, key: KeyPress<'_>) -> bool {
        let KeyPress { event, action, ctrl, alt, shift, super_ } = key;
        if self.nav.mode() != Mode::Projects || self.workspace_picker.is_some() || action.is_some() || event.repeat {
            return false;
        }
        let held = Modifiers { ctrl, alt, shift, super_ };
        let has = |a| a == Action::SessionDestroy || help::is_a_files_key(a);
        let Some(action) = self.bindings.resolve(&event.logical_key, Some(&event.key_without_modifiers()), held, false, has) else { return false };
        // It is this mode's too, on a session's row and an ended chat's.
        if action == Action::SessionDestroy {
            self.say("put the cursor on a session to end it, or on an ended chat to delete it");
            return true;
        }
        let writes = matches!(action, Action::DeleteFile | Action::Upload);
        let row = self.nav.tree().rows().get(self.nav.tree().selected()).map(|r| r.node.clone());
        if let Some(row) = row.filter(|row| writes && matches!(row.kind.as_str(), "place" | "place_entry")) {
            let really = listed_as(&row).and_then(|(_, workspace_id, node_id)| self.projects.places().really(workspace_id, node_id));
            self.say(match really {
                Some(path) => format!("a place is read-only here; this is really {path}"),
                None => "a place is read-only here".to_string(),
            });
            return true;
        }
        let [chord, goes] = [action, Action::ModeFiles].map(|a| self.bindings.first_label(a));
        self.say(format!("{chord} ({}) works in Files mode; {goes} goes there", action.spec().label));
        true
    }

    /// A hold ended without a drop: the status line, which told how to place the session, says so and `why`.
    pub(in crate::ui) fn say_let_go(&mut self, held: Option<Held>, why: &str) {
        if let Some(held) = held {
            self.say(format!("placing {} · let go{why}", held.label));
        }
    }

    /// Holds a listed session for placing and puts the cursor on the project it is suggested, else on its own; a refusal says
    /// why and leaves what was held.
    fn hold_session(&mut self, host: HostKey, workspace_id: String) {
        let computers = self.projects_computers();
        let Some((label, chat)) = self.listed_session(&host, &workspace_id).map(|w| (shown_name(w).to_string(), w.project_chat)) else { return };
        if let Some(words) = self.keeps_no_project(&host) {
            return self.say(words);
        }
        if chat {
            return self.say("a project's chat stays in its project");
        }
        let hub = self.projects_hub();
        if !self.projects.lists_projects(&hub) {
            return self.say(NO_PROJECTS);
        }
        let [place, let_go] = [Action::ProjectsPlace, Action::Cancel].map(|a| self.bindings.first_label(a));
        self.say(format!("placing {label}: {place} on a project places it there, on the Sandbox takes it out of its project; {let_go} lets it go"));
        if let Some(way) = self.projects.aim(&hub, &computers, &host, &workspace_id).and_then(|node| self.projects.select(&node, false)) {
            self.projects_open_to(&way);
        }
        self.projects.hold(Held { host, workspace_id, label });
    }

    /// Why nothing is asked of a computer for a row it listed, when it is away: it would do it whenever it came back.
    fn is_away(&self, host: &HostKey) -> Option<String> {
        (self.hosts.host_connected.get(host) != Some(&true)).then(|| format!("{} is not connected", host_label(&self.hosts.declared_host, host)))
    }

    /// Why this computer's daemon is sent no session's project, when it is not: it is away, or its last hello did not say it keeps them.
    fn keeps_no_project(&self, host: &HostKey) -> Option<String> {
        if let Some(words) = self.is_away(host) {
            return Some(words);
        }
        let computer = host_label(&self.hosts.declared_host, host);
        (!self.projects.keeps(host)).then(|| format!("{computer}'s daemon is older than this window and keeps no project for a session"))
    }

    /// The daemon's answer to a place: what was done, or its words. The session's row moves with the list its
    /// `workspace.changed` asks for.
    pub(in crate::ui) fn on_workspace_placed(&mut self, host: &HostKey, result: Result<WorkspacePlacedInfo, String>) {
        let info = match result {
            Ok(info) => info,
            Err(words) => return self.say(words),
        };
        let label = self.listed_session(host, &info.workspace_id).map_or(info.slug.clone(), |w| shown_name(w).to_string());
        self.say(match info.project {
            Some(project) => format!("placed {label} in {}", self.projects.name_of(&project)),
            None => format!("took {label} out of its project"),
        });
    }

    /// `projects.chat`: to the chat the person means, its agent pane taking the keys. On a chat's own row that one, an ended one
    /// opened again. On any other row of a project or inside one, of the hub's chats of it: the one the window shows, else the first
    /// that runs, else the last used of the ended ones, opened again, else the question that starts one; on a place's row, where a
    /// chat runs, the place opened in it (`open_place_key`).
    pub(in crate::ui) fn projects_chat_key(&mut self) {
        if self.open_place_key() {
            return;
        }
        if let Some((host, chat)) = self.cursored_ended_chat() {
            return self.reopen_chat(host, chat);
        }
        let Some(node) = project_node(self.nav.tree().rows(), self.nav.tree().selected()) else {
            return self.say("put the cursor on a project to go to its chat");
        };
        if let Some((host, id)) = self.cursored_chat() {
            return self.go_to_chat(&host, &id);
        }
        let state = self.projects_hub();
        if let (Hub::Up, Ok(hub), Some((project, _))) = (&state, self.hub_host(), self.projects.project(&state, &node)) {
            let first = || self.row_directory.rows(&hub)?.iter().find(|w| is_chat_of(w, &project));
            if let Some(id) = self.shown_chat(&hub, &project).or_else(first).map(|w| w.workspace_id.clone()) {
                return self.go_to_chat(&hub, &id);
            }
            if let Some(chat) = self.projects.ended_on(&hub).iter().find(|c| c.project == project).map(|c| c.chat.clone()) {
                return self.reopen_chat(hub, chat);
            }
        }
        self.ask_chat_start(&node, false);
    }

    /// `projects.chat_new`: the question that starts one more chat of the project the cursor is on or inside, whatever runs.
    pub(in crate::ui) fn projects_chat_new_key(&mut self) {
        match project_node(self.nav.tree().rows(), self.nav.tree().selected()) {
            Some(node) => self.ask_chat_start(&node, true),
            None => self.say("put the cursor on a project to start a chat for it"),
        }
    }

    /// Asks whether to start a chat of the node on the hub, and with which agent, or says why none can be started. `another` asks
    /// for one more beside those it has, which the question then says. While a start is out it asks for no second one: the hub makes the
    /// chats of one project in turn, and its refusal of the second would end the wait for the first (`ProjectsView::starting`).
    fn ask_chat_start(&mut self, node: &str, another: bool) {
        let state = self.projects_hub();
        let (Ok(hub), Some((project, name))) = (self.hub_host(), self.projects.project(&state, node)) else {
            return self.say(self.projects.no_chat(&state, None).unwrap_or_default());
        };
        if let Some(words) = self.projects.no_chat(&state, Some(&hub)) {
            return self.say(words);
        }
        if self.projects.starting() {
            return self.say(STARTING);
        }
        let has_one = self.projects_computers().iter().any(|c| {
            self.row_directory.rows(&c.host).unwrap_or_default().iter().any(|w| is_chat_of(w, &project)) || self.projects.ended_on(&c.host).iter().any(|e| e.project == project)
        });
        let [claude, codex] = [Action::ProjectsChatClaude, Action::ProjectsChatCodex].map(|a| self.bindings.first_label(a));
        let line = format!(
            "start {} chat for {} on {}? {claude}: Claude · {codex}: Codex · any other key cancels",
            if another && has_one { "another" } else { "a" },
            if name.is_empty() { node } else { &name },
            host_label(&self.hosts.declared_host, &hub),
        );
        let effect = self.focus_prompts.open_chat_start(ChatStart { hub, project, name, another }, line);
        self.apply_prompt_effect(effect);
    }

    /// The window shows this running chat and its agent has the keys, where it can be attached.
    fn go_to_chat(&mut self, host: &HostKey, workspace_id: &str) {
        match self.row_directory.resolve(host, workspace_id) {
            Ok(target) => {
                if self.switch_to_resolved_workspace(target, true) {
                    self.give_shown_agent_the_keys();
                }
            }
            Err(reason) => self.refuse_result(&reason),
        }
    }

    /// The folder of the chat the cursor's row is, where that is the session `slug` of `host`, listed under its project: the row stays
    /// when the chat ends. Asked while the computer's list still has the session.
    pub(in crate::ui) fn projects_cursor_on_chat(&self, host: &HostKey, slug: &str) -> Option<String> {
        project_node(self.nav.tree().rows(), self.nav.tree().selected())?;
        let (on, id) = self.cursored_chat()?;
        self.listed_session(&on, &id).filter(|w| on == *host && w.slug == slug).map(|w| w.project_root.clone())
    }

    /// Says that the chat the cursor's row is ended in another window, where it is among the sessions the computer's new list has `dropped`
    /// and that list told it ended, in the words this window's own end has. Asked while the computer's old list is held.
    pub(in crate::ui) fn say_chat_ended_under_the_cursor(&mut self, host: &HostKey, dropped: &[String]) {
        let ended = |slug: &&String| self.projects_cursor_on_chat(host, slug).is_some_and(|folder| self.projects.ended_on(host).iter().any(|c| c.project_root == folder));
        let Some(slug) = dropped.iter().find(ended) else { return };
        let label = self.row_directory.rows(host).into_iter().flatten().find(|w| w.slug == *slug).map_or(slug.as_str(), shown_name);
        self.say(format!("ended {label}; {} on its row opens it again", self.bindings.first_label(Action::NavOpen)));
    }

    /// The session `slug` of `host` has a row under its project in the tree that shows, which its chat keeps when it ends. Asked while
    /// the computer's list still has the session.
    pub(in crate::ui) fn projects_lists_chat(&self, host: &HostKey, slug: &str) -> bool {
        let rows = self.nav.tree().rows();
        let id = self.row_directory.rows(host).into_iter().flatten().find(|w| w.slug == slug).map(|w| w.workspace_id.as_str());
        let field = |node: &TreeNode, key: &str| node.payload.get(key).and_then(|v| v.as_str()).map(String::from);
        let its = |node: &TreeNode| node.kind == "session" && field(node, "host").as_deref() == Some(host) && id.is_some() && field(node, "workspace_id").as_deref() == id;
        rows.iter().enumerate().any(|(at, row)| its(&row.node) && project_node(rows, at).is_some())
    }

    /// The running chat the cursor's row is, by its computer and its workspace id.
    pub(in crate::ui) fn cursored_chat(&self) -> Option<(HostKey, String)> {
        let node = &self.nav.tree().rows().get(self.nav.tree().selected()).filter(|r| r.node.kind == "session")?.node;
        let field = |key| node.payload.get(key).and_then(|v| v.as_str()).map(String::from);
        let (host, id) = (field("host")?, field("workspace_id")?);
        self.listed_session(&host, &id).is_some_and(|w| w.project_chat).then_some((host, id))
    }

    /// The ended chat the cursor's row is, by its computer and its name.
    pub(in crate::ui) fn cursored_ended_chat(&self) -> Option<(HostKey, String)> {
        let node = &self.nav.tree().rows().get(self.nav.tree().selected()).filter(|r| r.node.kind == "chat_ended")?.node;
        let field = |key| node.payload.get(key).and_then(|v| v.as_str()).map(String::from);
        Some((field("host")?, field("chat")?))
    }

    /// The session the window shows, where it is a running chat of the project on the hub.
    pub(super) fn shown_chat(&self, hub: &HostKey, project: &sot_protocol::ProjectRef) -> Option<&WorkspaceInfo> {
        self.row_directory.rows(hub)?.iter().find(|w| is_chat_of(w, project) && self.shows_session(hub, [Some(w.slug.as_str()), Some(w.workspace_id.as_str())]))
    }

    /// Asks an ended chat's computer to start it again. The answer is every create's; no second one is asked while a start is out,
    /// since the chat is then on its way.
    pub(super) fn reopen_chat(&mut self, host: HostKey, chat: String) {
        if let Some(words) = self.is_away(&host) {
            return self.say(words);
        }
        if self.projects.starting() {
            return self.say(STARTING);
        }
        if let Err(e) = self.send_to(&host, OutgoingReq::ReopenChat { chat: chat.clone() }) {
            tracing::warn!(target: "sot::ui::nav::projects", error = %e, %host, "drop workspace.create request for an ended chat; channel closed");
            return self.say(format!("{chat} was not opened · channel closed"));
        }
        self.selected.note_create_requested(std::time::Instant::now());
        self.projects.start_asked(host, self.focus_prompts.focus(), None);
        self.say(format!("opening {chat} again"));
    }

    /// The question's answer: the hub is asked to make the project's chat with this agent, in a folder it names itself, so the
    /// request carries no folder and no label. What the key checked is checked again, since the hub may have gone meanwhile.
    pub(in crate::ui) fn start_projects_chat(&mut self, agent: &str) {
        let Some(ChatStart { hub, project, name, another }) = self.focus_prompts.take_chat_start() else { return };
        if let Some(words) = self.projects.no_chat(&self.projects_hub(), Some(&hub)) {
            return self.say(words);
        }
        let shown = if name.is_empty() { project.node.clone() } else { name.clone() };
        let sent = self.send_to(
            &hub,
            OutgoingReq::WorkspaceCreate {
                label: String::new(),
                project_root: String::new(),
                autostart_claude: agent == "claude",
                agent: agent.to_string(),
                account: None,
                project: Some(project),
                project_chat: true,
                project_name: name,
                another,
            },
        );
        if let Err(e) = sent {
            tracing::warn!(target: "sot::ui::nav::projects", error = %e, %hub, "drop workspace.create request; channel closed");
            return self.say("create failed · channel closed");
        }
        self.selected.note_create_requested(std::time::Instant::now());
        self.say(format!("starting the chat for {shown} on {}…", host_label(&self.hosts.declared_host, &hub)));
        self.projects.start_asked(hub, self.focus_prompts.focus(), Some(shown));
    }

    /// `session.destroy` on an ended chat's row: asks, on one line, whether to delete it.
    pub(in crate::ui) fn ask_chat_delete(&mut self, host: HostKey, chat: String) {
        if let Some(words) = self.is_away(&host) {
            return self.say(words);
        }
        let line = format!("delete {chat} and the files in its folder? {}: to the trash · any other key cancels", self.bindings.first_label(Action::DeleteConfirm));
        let effect = self.focus_prompts.open_chat_delete(host, chat, line);
        self.apply_prompt_effect(effect);
    }

    /// The question's yes: the chat's computer is asked, once, to move its folder to the trash.
    pub(in crate::ui) fn delete_ended_chat(&mut self) {
        let Some((host, chat)) = self.focus_prompts.take_chat_delete() else { return };
        if let Some(words) = self.is_away(&host) {
            return self.say(words);
        }
        if let Err(e) = self.send_to(&host, OutgoingReq::DeleteChat { chat: chat.clone() }) {
            tracing::warn!(target: "sot::ui::nav::projects", error = %e, %host, "drop workspace.delete_chat request; channel closed");
            return self.say(format!("{chat} was not deleted · channel closed"));
        }
        self.say(format!("deleting {chat}…"));
    }

    /// The daemon's answer to a delete: where the folder went, or its words. The row goes with the list its `workspace.changed` asks for.
    pub(in crate::ui) fn on_chat_deleted(&mut self, chat: &str, result: Result<Option<String>, String>) {
        self.say(match result {
            Ok(None) => format!("deleted {chat}: its folder is in the trash"),
            Ok(Some(path)) => format!("deleted {chat}: its folder is in {path}"),
            Err(words) => words,
        });
    }

    /// The session a computer lists by this id.
    fn listed_session(&self, host: &HostKey, workspace_id: &str) -> Option<&WorkspaceInfo> {
        self.row_directory.rows(host)?.iter().find(|w| w.workspace_id == workspace_id)
    }

    fn say(&mut self, words: impl Into<String>) {
        self.status.set(words.into());
        self.window.request_redraw();
    }
}

/// The session is a chat of the project.
fn is_chat_of(w: &WorkspaceInfo, project: &sot_protocol::ProjectRef) -> bool {
    w.project_chat && w.project.as_ref() == Some(project)
}

/// The name a session is said by: its label, or its slug when it has none.
fn shown_name(w: &WorkspaceInfo) -> &str {
    if w.label.is_empty() { &w.slug } else { &w.label }
}
