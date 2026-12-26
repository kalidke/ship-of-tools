//! A project's chats, running and ended, on the window's real `State` and the wiring of the placing fixtures: which lists hold
//! an ended chat, the keys that open one again, start one more, end one and delete one, and the cursor where a chat ends. A
//! `State` exists only inside a native window; these run in the window_minimized target's fixtures child
//! (`ui/app/native_children.rs`).

use super::native_fixture_tests::{Wired, A, B};
use super::placing_fixture_tests::{answer, in_project, primary, session};
use super::*;
use crate::net::transport::{IncomingEvt, ProjectGoal, ProjectTask, ProjectsRead, SharedProjectsReply, WorkspaceCreatedInfo, WorkspaceDestroyedInfo, WorkspaceInfo};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::send_key;
use anyhow::ensure;
use sot_protocol::{EndedChat, Reopened};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

const ATLAS: &str = "projects:t/atlas";
const CHATS: &str = "projects:t/atlas#chats";
/// Atlas's goals (`chats_goals_told`): their group, its own tasks' row, its goal and the goal's task.
const GOALS: &str = "projects:t/atlas#goals";
const NO_GOAL: &str = "projects:t/atlas#goals#none";
const DRIFT: &str = "projects:t/atlas#goals/drift";
const FIT: &str = "projects:t/atlas#goals/drift/fit";
/// Atlas's first chat and its second.
const FIRST: &str = "atlas-1a2b3c4d";
const SECOND: &str = "atlas-1a2b3c4d-2";

/// A chat's folder.
fn root(chat: &str) -> String {
    format!("/home/u/sot-projects/{chat}")
}

/// The session a running chat of `node` is.
fn running(chat: &str, node: &str) -> WorkspaceInfo {
    WorkspaceInfo { project_chat: true, project_root: root(chat), ..session(chat, Some(node)) }
}

fn ended(chat: &str, node: &str, used_at: &str) -> EndedChat {
    EndedChat { chat: chat.into(), project_root: root(chat), agent: "claude".into(), project: in_project(node).expect("a project"), used_at: used_at.into() }
}

/// The row of a chat of `host` under Atlas's `Chats`.
fn row(host: &str, chat: &str) -> String {
    format!("{CHATS}/{host}/{}", segment(&root(chat)))
}

/// What a computer was asked that starts, ends or deletes something, in order; the rest is left out.
fn asked(w: &mut Wired, host: usize) -> Vec<String> {
    let act = |request| match request {
        OutgoingReq::WorkspaceDestroy { workspace_id } => Some(format!("end {workspace_id}")),
        OutgoingReq::ReopenChat { chat } => Some(format!("open {chat}")),
        OutgoingReq::DeleteChat { chat } => Some(format!("delete {chat}")),
        OutgoingReq::WorkspaceCreate { agent, project, another, .. } => Some(format!("make {agent} {} another {another}", project.map(|p| p.node).unwrap_or_default())),
        OutgoingReq::WorkspacePlace { workspace_id, .. } => Some(format!("place {workspace_id}")),
        OutgoingReq::FileDelete { node_id, .. } => Some(format!("delete file {node_id}")),
        _ => None,
    };
    State::projects_requests(&mut w.sent[host]).into_iter().filter_map(act).collect()
}

impl State {
    /// One list reply of a computer through the window's queue: its ended chats, then its sessions.
    fn chats_listed(&mut self, w: &Wired, host: &str, sessions: Vec<WorkspaceInfo>, chats: Vec<EndedChat>) -> anyhow::Result<()> {
        w.tell(host, IncomingEvt::EndedChats { chats })?;
        self.placing_told(w, host, IncomingEvt::Workspaces { workspaces: sessions })
    }

    /// The hub's answer with a goal of one task in Atlas and a task of no goal, and every row of them opened.
    fn chats_goals_told(&mut self, w: &mut Wired) -> anyhow::Result<()> {
        let task = |id: &str| ProjectTask { id: id.into(), title: String::new(), state: "open".into() };
        let mut tree = ProjectsRead { revision: 10, goals_listed: "all".into(), ..answer() };
        let atlas = tree.nodes.get_mut("atlas").expect("Atlas");
        atlas.goals = vec![ProjectGoal { id: "drift".into(), title: "Resolve the drift".into(), state: "open".into(), tasks: vec![task("fit")] }];
        atlas.tasks = vec![task("filter")];
        self.projects_told(w, A, SharedProjectsReply::Tree(tree))?;
        self.placing_open(&[ATLAS, GOALS, NO_GOAL, DRIFT]);
        Ok(())
    }

    /// The key that ends a session, as pressed in the navigation pane.
    fn end_key(&mut self, event_loop: &ActiveEventLoop, repeat: bool) {
        send_key(self, event_loop, Key::Character("x".into()), Modifiers { shift: true, ..primary() }, repeat);
    }

    fn letter_key(&mut self, event_loop: &ActiveEventLoop, letter: &str, repeat: bool) {
        send_key(self, event_loop, Key::Character(letter.into()), Modifiers::default(), repeat);
    }

    /// The hub's answer to the end of the session `slug`.
    fn chat_ended(&mut self, w: &Wired, slug: &str, chat_kept: bool) -> anyhow::Result<()> {
        let info = WorkspaceDestroyedInfo { workspace_id: format!("ws-{slug}-0000"), slug: slug.into(), label: slug.into(), toml_removed: true, kept: None, chat_kept };
        self.placing_told(w, A, IncomingEvt::WorkspaceDestroyed { result: Ok(info) })
    }

    /// A computer's answer to a create or a reopening of `slug`, whose session is the new `workspace_id`.
    fn chat_created(&mut self, w: &Wired, host: &str, slug: &str, workspace_id: &str, reopened: Option<Reopened>) -> anyhow::Result<()> {
        let info = WorkspaceCreatedInfo {
            workspace_id: workspace_id.into(), slug: slug.into(), label: slug.into(), project_root: root(slug), session_name: format!("{slug}-session"), existed: false, reopened,
        };
        self.placing_told(w, host, IncomingEvt::WorkspaceCreated { result: Ok(info) })
    }

    fn chats_shown(&self) -> (&str, Option<&str>) {
        (self.selected.host().as_str(), self.selected.workspace_id().as_deref())
    }

    /// A computer's ended chats make no row when they are told and are listed under their project with the sessions that follow:
    /// in no other list, whatever the computer, and only where the tree lists their project. A computer that
    /// lists ended chats and no session has no row in the Sandbox and does not make it name computers. A second telling replaces
    /// the first.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn an_ended_chat_is_listed_under_its_project_and_in_no_other_list(&mut self) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let used = "2026-12-21T12:00:00Z";
            let holds = |rows: &[String]| rows.iter().filter(|r| r.contains("sot-projects") || r.contains("1a2b3c4d")).count();
            s.placing_open(&[ATLAS, CHATS, "projects:sandbox"]);
            let before = s.projects_rows();
            w.tell(A, IncomingEvt::EndedChats { chats: vec![ended(FIRST, "atlas", used)] })?;
            s.drain_events();
            ensure!(s.projects_rows() == before, "the telling alone changed the rows: {:?}", s.projects_rows());

            // the hub: one ended chat of Atlas, one of a node the tree does not list; the other computer: ended chats and no session
            let handled = || WorkspaceInfo { agent_handle: "alpha-a".into(), ..session("alpha", None) };
            let own = s.hosts.declared_host.insert(A.to_string(), frontend_identity().host.clone());
            let declared = s.last_declared_sessions.take();
            let _ = Self::projects_requests(&mut w.sent[1]);
            s.chats_listed(w, A, vec![handled()], vec![ended(FIRST, "atlas", used), ended("gone-1a2b3c4d", "gone", used)])?;
            s.chats_listed(w, B, Vec::new(), vec![ended(SECOND, "atlas", used)])?;
            let told: Vec<Vec<String>> = Self::projects_requests(&mut w.sent[1])
                .into_iter()
                .filter_map(|r| if let OutgoingReq::FeSessions(rows) = r { Some(rows.into_iter().map(|r| r.handle).collect()) } else { None })
                .collect();
            match own {
                Some(own) => s.hosts.declared_host.insert(A.to_string(), own),
                None => s.hosts.declared_host.remove(A),
            };
            s.last_declared_sessions = declared;
            ensure!(told == [["alpha-a"]], "the other computer was told {told:?}");
            s.placing_open(&[CHATS]);
            let chats: Vec<String> = s.nav.tree().rows().iter().filter(|r| r.node.kind == "chat_ended").map(|r| r.node.id.clone()).collect();
            ensure!(chats == [row(A, FIRST), row(B, SECOND)], "the ended chats: {:?}", s.projects_rows());
            let rows = s.projects_rows();
            let sandbox = rows.iter().position(|r| r == "  Sandbox").map(|at| rows[at + 1..].to_vec());
            ensure!(sandbox.as_ref().is_some_and(|rows| rows.len() == 1 && rows[0].starts_with("    alpha")), "the Sandbox names computers or lists a chat: {sandbox:?}");

            let strip = s.row_presentation.keys().iter().map(|(_, slug)| slug.clone()).collect::<Vec<_>>();
            ensure!(strip == ["alpha"], "the strip holds {strip:?}");
            s.enter_mode(Mode::Sessions);
            s.rebuild_and_install_sessions_tree();
            for host in [A, B] {
                s.nav.mark_expanded(&s.session_host_node(&host.to_string()).id);
            }
            s.rebuild_and_install_sessions_tree();
            let rows = s.projects_rows();
            ensure!(rows.iter().any(|r| r.contains("alpha")) && holds(&rows) == 0, "Sessions mode holds {rows:?}");
            s.enter_mode(Mode::Projects);
            ensure!(!s.go_to_strip_end(true, false) && s.chats_shown() == (A, Some("alpha")), "a session key went to {:?}", s.chats_shown());

            s.chats_listed(w, B, Vec::new(), Vec::new())?;
            ensure!(s.placing_label(&row(B, SECOND)).is_none(), "a second telling kept the first's: {:?}", s.projects_rows());
            Ok(())
        })
    }

    /// Enter on an ended chat's row asks its computer, and no other, to open it again: one request, whatever a held key repeats
    /// and Right does nothing but say so. The answer is every create's, on the chat's own row, and the line says whether its
    /// conversation came back; a refusal is said in the daemon's words and the row stays.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn enter_opens_an_ended_chat_again_and_says_whether_its_conversation_came_back(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let used = "2026-12-21T12:00:00Z";
            let why = "a Codex chat's conversation is not brought back yet: /resume in it lists the earlier ones";
            s.placing_open(&[ATLAS]);
            for (host, computer, chat, resumed) in [(A, 0, FIRST, true), (B, 1, SECOND, false)] {
                s.chats_listed(w, A, vec![session("alpha", None)], vec![ended(FIRST, "atlas", used)])?;
                s.chats_listed(w, B, vec![session("bravo", None)], vec![ended(SECOND, "atlas", used)])?;
                s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
                s.set_focus(PaneFocus::NavTree);
                s.placing_open(&[CHATS]);
                s.overview_cursor(&row(host, chat))?;
                for host in 0..2 {
                    let _ = Self::projects_requests(&mut w.sent[host]);
                }
                s.plain_key(event_loop, NamedKey::ArrowRight);
                let enter = s.bindings.first_label(Action::NavOpen);
                ensure!(s.status.text() == format!("{enter} opens this chat again"), "Right says {:?}", s.status.text());
                s.plain_key(event_loop, NamedKey::Enter);
                ensure!(s.status.text() == format!("opening {chat} again"), "Enter says {:?}", s.status.text());
                for _ in 0..3 {
                    send_key(s, event_loop, Key::Named(NamedKey::Enter), Modifiers::default(), true);
                }
                let mut sent = [0, 1].map(|host| Self::projects_requests(&mut w.sent[host]).iter().map(|r| format!("{r:?}")).collect::<Vec<_>>());
                ensure!(std::mem::take(&mut sent[computer]) == [format!("ReopenChat {{ chat: {chat:?} }}")] && sent == [[""; 0]; 2], "{chat}: besides its reopening {sent:?} was sent");
                // pressed again while it is on its way: nothing more is asked
                s.plain_key(event_loop, NamedKey::Enter);
                ensure!(asked(w, computer).is_empty() && s.status.text().starts_with("a chat is being started"), "a second Enter: {:?}", s.status.text());

                // refused, and asked again
                s.placing_told(w, host, IncomingEvt::WorkspaceCreated { result: Err("no ended chat has this name".into()) })?;
                ensure!(s.status.text() == "no ended chat has this name" && s.projects_cursor() == row(host, chat), "refused: {:?}, the cursor on {}", s.status.text(), s.projects_cursor());
                s.plain_key(event_loop, NamedKey::Enter);
                ensure!(asked(w, computer) == [format!("open {chat}")], "asked again after a refusal it sent something else");
                let again = Reopened { resumed, why: if resumed { String::new() } else { why.into() } };
                s.chat_created(w, host, chat, "ws-again-0000", Some(again))?;
                let words = if resumed { format!("{chat} is open again, in its conversation") } else { format!("{chat} is open again, in a new conversation: {why}") };
                ensure!(s.status.text() == words, "the answer says {:?}", s.status.text());
                s.chats_listed(w, host, vec![WorkspaceInfo { workspace_id: "ws-again-0000".into(), ..running(chat, "atlas") }], Vec::new())?;
                ensure!(s.chats_shown() == (host, Some(chat)) && s.projects_cursor() == row(host, chat) && s.focus_prompts.focus() == PaneFocus::Llm, "listed: {:?}, the cursor on {}, the keys in {:?}", s.chats_shown(), s.projects_cursor(), s.focus_prompts.focus());
                ensure!(s.status.text() == words, "the list took the words: {:?}", s.status.text());
            }
            Ok(())
        })
    }

    /// Which chat the key goes to, one line for each: the chats' own rows, the hub's or another computer's, name theirs; every
    /// other row of the project goes to the hub's chat the window shows, else its first, else its last used ended one, opened
    /// again, else asks.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn primary_enter_goes_to_the_chat_the_person_means(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            const THIRD: &str = "atlas-1a2b3c4d-3";
            const FOURTH: &str = "atlas-1a2b3c4d-4";
            const FAR: &str = "atlas-1a2b3c4d-8";
            const FAR_ENDED: &str = "atlas-1a2b3c4d-9";
            s.chats_goals_told(w)?;
            let golf = format!("{CHATS}/host-a/ws-golf-0000");
            let subprojects = format!("{ATLAS}#subprojects");
            let both = [FIRST, SECOND].as_slice();
            let all_ended = [THIRD, FOURTH].as_slice();
            // the hub's running chats and its ended ones, the last used first; what is shown; the row; what is shown then, or asked
            type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], (&'a str, &'a str), String, Result<(&'a str, &'a str), &'a str>);
            let table: Vec<Case<'_>> = vec![
                ("a running chat's row", both, all_ended, (A, "alpha"), row(A, SECOND), Ok((A, SECOND))),
                ("a running chat's row, another shown", both, all_ended, (A, SECOND), row(A, FIRST), Ok((A, FIRST))),
                ("another computer's running chat's row", both, all_ended, (A, "alpha"), row(B, FAR), Ok((B, FAR))),
                ("an ended chat's row", both, all_ended, (A, SECOND), row(A, FOURTH), Err("host-a open atlas-1a2b3c4d-4")),
                ("another computer's ended chat's row", both, all_ended, (A, "alpha"), row(B, FAR_ENDED), Err("host-b open atlas-1a2b3c4d-9")),
                ("the project's row, its second chat shown", both, all_ended, (A, SECOND), ATLAS.into(), Ok((A, SECOND))),
                ("a row inside it, its second chat shown", both, all_ended, (A, SECOND), subprojects.clone(), Ok((A, SECOND))),
                ("the project's row, another session shown", both, all_ended, (A, "alpha"), ATLAS.into(), Ok((A, FIRST))),
                ("a goal's row", both, all_ended, (A, "alpha"), DRIFT.into(), Ok((A, FIRST))),
                ("a goal's task's row, its second chat shown", both, all_ended, (A, SECOND), FIT.into(), Ok((A, SECOND))),
                ("a placed session's row", both, all_ended, (A, "alpha"), golf.clone(), Ok((A, FIRST))),
                ("the project's row, another computer's chat shown", both, all_ended, (B, FAR), CHATS.into(), Ok((A, FIRST))),
                ("none runs on the hub", &[], all_ended, (B, FAR), ATLAS.into(), Err("host-a open atlas-1a2b3c4d-3")),
                ("a goal's row, none runs on the hub", &[], all_ended, (A, "alpha"), DRIFT.into(), Err("host-a open atlas-1a2b3c4d-3")),
                ("none on the hub at all", &[], &[], (A, "alpha"), ATLAS.into(), Err("asks")),
                ("the row of the tasks of no goal, none on the hub at all", &[], &[], (A, "alpha"), NO_GOAL.into(), Err("asks")),
            ];
            let used = "2026-12-21T12:00:00Z";
            for (what, runs, ends, shown, on, want) in table {
                let hubs = [session("alpha", None), session("golf", Some("atlas"))].into_iter().chain(runs.iter().map(|chat| running(chat, "atlas")));
                // an ended chat of another project was used after them all
                let others = ended("beacon-5e6f7a8b", "beacon", "2026-12-24T12:00:00Z");
                s.chats_listed(w, A, hubs.collect(), std::iter::once(others).chain(ends.iter().map(|chat| ended(chat, "atlas", used))).collect())?;
                s.chats_listed(w, B, vec![session("bravo", None), running(FAR, "atlas")], vec![ended(FAR_ENDED, "atlas", "2026-12-23T12:00:00Z")])?;
                s.switch_to_workspace(shown.0.to_string(), Some(shown.1.into()), None, false);
                s.set_focus(PaneFocus::NavTree);
                s.placing_open(&[ATLAS, CHATS]);
                s.overview_cursor(&on)?;
                let _ = (asked(w, 0), asked(w, 1));
                s.chat_key(event_loop, false);
                let sent: Vec<String> = [A, B].iter().enumerate().flat_map(|(at, host)| asked(w, at).into_iter().map(move |act| format!("{host} {act}"))).collect();
                match want {
                    Ok(to) => ensure!(sent.is_empty() && s.chats_shown() == (to.0, Some(to.1)) && s.focus_prompts.focus() == PaneFocus::Llm, "{what}: sent {sent:?}, shows {:?}, the keys in {:?}", s.chats_shown(), s.focus_prompts.focus()),
                    Err("asks") => {
                        ensure!(sent.is_empty() && s.status.text().starts_with("start a chat for Atlas on host-a?"), "{what}: sent {sent:?}, says {:?}", s.status.text());
                        s.cancel_nav_prompt();
                    }
                    Err(act) => ensure!(sent == [act] && s.focus_prompts.prompt().is_none(), "{what}: sent {sent:?}, says {:?}", s.status.text()),
                }
                for host in [A, B] {
                    let _ = s.projects.start_over(&host.to_string());
                }
            }
            Ok(())
        })
    }

    /// `Primary+n` asks, on any row of a project, and its answer has the hub make one more chat, whatever runs: the question says
    /// so where the project has a chat, running or ended. Any other key sends nothing, nor does a held one. Where no chat can be
    /// started the key says why, and on a row of no project where to put the cursor. An older daemon answers the chat it has.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn primary_n_asks_and_starts_one_more_chat_whatever_runs(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let new = |s: &mut State, repeat: bool| send_key(s, event_loop, Key::Character("n".into()), primary(), repeat);
            let used = "2026-12-21T12:00:00Z";
            s.chats_goals_told(w)?;
            for (runs, ends, asks) in [(true, false, "start another chat"), (false, true, "start another chat"), (false, false, "start a chat")] {
                let hubs = [session("alpha", None)].into_iter().chain(runs.then(|| running(FIRST, "atlas")));
                s.chats_listed(w, A, hubs.collect(), ends.then(|| ended(SECOND, "atlas", used)).into_iter().collect())?;
                s.placing_open(&[CHATS]);
                let own = if runs { Some(row(A, FIRST)) } else { ends.then(|| row(A, SECOND)) };
                for on in [Some(ATLAS.to_string()), Some(format!("{ATLAS}#code")), Some(DRIFT.to_string()), own].into_iter().flatten() {
                    s.set_focus(PaneFocus::NavTree);
                    s.overview_cursor(&on)?;
                    let _ = (asked(w, 0), asked(w, 1));
                    new(s, false);
                    let [claude, codex] = [Action::ProjectsChatClaude, Action::ProjectsChatCodex].map(|a| s.bindings.first_label(a));
                    ensure!(s.status.text() == format!("{asks} for Atlas on host-a? {claude}: Claude · {codex}: Codex · any other key cancels"), "on {on}: {:?}", s.status.text());
                    new(s, true);
                    ensure!(s.focus_prompts.prompt().is_some(), "the held key answered its own question");
                    new(s, false);
                    ensure!(s.focus_prompts.prompt().is_none() && asked(w, 0).is_empty(), "the key again did not cancel alone");
                    for (codex, agent) in [(false, "claude"), (true, "codex")] {
                        new(s, false);
                        send_key(s, event_loop, Key::Named(NamedKey::Enter), if codex { primary() } else { Modifiers::default() }, false);
                        let sent = (asked(w, 0), asked(w, 1));
                        ensure!(sent == (vec![format!("make {agent} atlas another true")], vec![]), "on {on} it sent {sent:?}");
                        let _ = s.projects.start_over(&A.to_string());
                    }
                }
            }
            // an older daemon's answer
            s.placing_told(w, A, IncomingEvt::WorkspaceCreated { result: Ok(WorkspaceCreatedInfo {
                workspace_id: format!("ws-{FIRST}-0000"), slug: FIRST.into(), label: FIRST.into(), project_root: root(FIRST), session_name: format!("{FIRST}-session"), existed: true, reopened: None,
            }) })?;
            ensure!(s.chats_shown() == (A, Some(FIRST)) && s.status.text() == format!("the project's chat '{FIRST}' was already there; showing it"), "an older daemon: {:?}", s.status.text());

            // rows of no project, and a hub that makes none
            s.set_focus(PaneFocus::NavTree);
            s.placing_open(&["projects:sandbox", "projects:sandbox/host-a"]);
            for on in ["projects:", "projects:sandbox", "projects:sandbox/host-a", "sessions:host-a:alpha-session"] {
                s.overview_cursor(on)?;
                new(s, false);
                ensure!(s.focus_prompts.prompt().is_none() && s.status.text() == "put the cursor on a project to start a chat for it", "{on}: {:?}", s.status.text());
            }
            s.overview_cursor(ATLAS)?;
            s.projects.note_keeps(&A.to_string(), false);
            new(s, false);
            ensure!(s.status.text() == "the hub's daemon is older than this window and makes no project's chat", "an older hub: {:?}", s.status.text());
            s.projects_connection(w, A, false)?;
            s.overview_cursor(ATLAS)?;
            new(s, false);
            ensure!(s.status.text() == "the hub host-a is not connected" && s.focus_prompts.prompt().is_none(), "the hub away: {:?}", s.status.text());
            s.projects_connection(w, A, true)?;
            Ok(())
        })
    }

    /// The end key in this mode acts on every session's row, in the Sandbox too, as in Sessions mode: the first press sends
    /// nothing and says what the second does, any other key lets it go, and the second has the session's own computer end it, once. For
    /// a project's chat the words are of an end, and once it has ended its row stays, says so and opens it again.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn primary_shift_x_twice_ends_a_chat_and_its_row_stays_marked_ended(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            const FAR: &str = "atlas-1a2b3c4d-8";
            let [chord, enter] = [Action::SessionDestroy, Action::NavOpen].map(|a| s.bindings.first_label(a));
            s.chats_listed(w, A, vec![session("alpha", None), session("golf", Some("atlas")), running(FIRST, "atlas")], Vec::new())?;
            s.chats_listed(w, B, vec![session("bravo", None), running(FAR, "atlas")], Vec::new())?;
            s.placing_open(&[ATLAS, CHATS, "projects:sandbox", "projects:sandbox/host-a", "projects:sandbox/host-b"]);
            let destroys = |name: &str| (format!("press {chord} again to destroy '{name}' · any other key cancels"), format!("destroying '{name}'…"));
            let ends = |name: &str| (format!("press {chord} again to end {name}; it stays under its project · any other key cancels"), format!("ending {name}…"));
            for (on, at, id, (first, second)) in [
                (row(A, FIRST), 0, format!("ws-{FIRST}-0000"), ends(FIRST)),
                (row(B, FAR), 1, format!("ws-{FAR}-0000"), ends(FAR)),
                (format!("{CHATS}/host-a/ws-golf-0000"), 0, "ws-golf-0000".into(), destroys("golf")),
                ("sessions:host-b:bravo-session".into(), 1, "ws-bravo-0000".into(), destroys("bravo")),
            ] {
                s.overview_cursor(&on)?;
                let _ = (asked(w, 0), asked(w, 1));
                s.end_key(event_loop, false);
                ensure!(s.status.text() == first && asked(w, at).is_empty(), "one press on {on}: {:?}", s.status.text());
                // another key lets it go, and the held chord's repeats are no second press
                s.plain_key(event_loop, NamedKey::ArrowLeft);
                s.overview_cursor(&on)?;
                s.end_key(event_loop, false);
                for _ in 0..3 {
                    s.end_key(event_loop, true);
                }
                ensure!(asked(w, at).is_empty() && s.status.text() == first, "a held press on {on}: {:?}", s.status.text());
                s.plain_key(event_loop, NamedKey::ArrowLeft);
                s.overview_cursor(&on)?;
                s.end_key(event_loop, false);
                s.end_key(event_loop, false);
                let mut sent = [asked(w, 0), asked(w, 1)];
                ensure!(std::mem::take(&mut sent[at]) == [format!("end {id}")] && sent.iter().all(Vec::is_empty), "two presses on {on} sent, besides, {sent:?}");
                ensure!(s.status.text() == second, "two presses on {on} say {:?}", s.status.text());
            }
            s.chat_ended(w, FIRST, true)?;
            ensure!(s.status.text() == format!("ended {FIRST}; {enter} on its row opens it again"), "the end says {:?}", s.status.text());
            s.chats_listed(w, A, vec![session("alpha", None), session("golf", Some("atlas"))], vec![ended(FIRST, "atlas", "2026-12-21T12:00:00Z")])?;
            ensure!(s.placing_label(&row(A, FIRST)).is_some_and(|l| l.contains("ended Dec 21")), "its row: {:?}", s.placing_label(&row(A, FIRST)));
            s.chat_ended(w, "golf", false)?;
            ensure!(s.status.text() == "session ended · 'golf'", "another session's end says {:?}", s.status.text());
            // Where the tree has no row of it, Enter on one is not named: its project not listed, and another mode.
            for (chat, node, mode) in [("gone-1a2b3c4d", "gone", Mode::Projects), (SECOND, "atlas", Mode::Sessions)] {
                s.chats_listed(w, A, vec![session("alpha", None), running(chat, node)], Vec::new())?;
                s.enter_mode(mode);
                s.chat_ended(w, chat, true)?;
                ensure!(s.status.text() == format!("ended {chat}; it stays under its project"), "{chat} in {mode:?}: the end says {:?}", s.status.text());
            }
            Ok(())
        })
    }

    /// The line that asks for a second press of the end key goes with the press it promised: after any other key it is not there,
    /// nor on the line that says the connection ended, and what another action said meanwhile stands. The held chord's repeats are no other key.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_line_that_asks_for_a_second_press_goes_with_any_other_key(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let chord = s.bindings.first_label(Action::SessionDestroy);
            s.chats_listed(w, A, vec![session("alpha", None), running(FIRST, "atlas")], Vec::new())?;
            s.placing_open(&[ATLAS, CHATS, "projects:sandbox", "projects:sandbox/host-a"]);
            let ask = format!("press {chord} again to");
            for on in [row(A, FIRST), "sessions:host-a:alpha-session".into()] {
                let first = |s: &mut State| -> anyhow::Result<()> {
                    s.set_focus(PaneFocus::NavTree);
                    s.overview_cursor(&on)?;
                    s.end_key(event_loop, false);
                    ensure!(s.status.text().starts_with(&ask), "{on}: one press says {:?}", s.status.text());
                    Ok(())
                };
                type Other = fn(&mut State, &ActiveEventLoop);
                let others: [(&str, Other); 3] = [
                    ("Down", |s, e| s.plain_key(e, NamedKey::ArrowDown)),
                    ("a letter of no action", |s, e| s.letter_key(e, "z", false)),
                    ("the key that goes to the next pane", |s, e| send_key(s, e, Key::Named(NamedKey::ArrowRight), primary(), false)),
                ];
                for (key, press) in others {
                    first(s)?;
                    press(s, event_loop);
                    ensure!(s.status.text().starts_with("connected"), "{on}, {key}: the line says {:?}", s.status.text());
                }
                first(s)?;
                s.status.set("later");
                s.plain_key(event_loop, NamedKey::ArrowDown);
                ensure!(s.status.text() == "later", "{on}: what was said meanwhile went: {:?}", s.status.text());

                first(s)?;
                s.projects_connection(w, A, false)?;
                ensure!(s.status.text().contains(&ask), "{on}: the connection's end took the line: {:?}", s.status.text());
                s.plain_key(event_loop, NamedKey::ArrowDown);
                ensure!(s.status.text() == "disconnected \u{b7} the link ended", "{on}: with the connection ended the line says {:?}", s.status.text());
                s.projects_connection(w, A, true)?;

                first(s)?;
                let _ = asked(w, 0);
                for _ in 0..3 {
                    s.end_key(event_loop, true);
                }
                ensure!(s.status.text().starts_with(&ask) && asked(w, 0).is_empty(), "{on}: held, the line says {:?}", s.status.text());
                s.end_key(event_loop, false);
                ensure!(asked(w, 0).len() == 1, "{on}: the second press after a long first one ended nothing: {:?}", s.status.text());
                s.projects_connection(w, A, false)?;
                s.projects_connection(w, A, true)?;
            }
            Ok(())
        })
    }

    /// A computer that does not answer takes nothing away: its sessions and its ended chats stay listed as it last told them, what is open
    /// stays open and the cursor stays on its row, while it is away, when it is back and when it has listed them again. What only it can do is not asked of it
    /// meanwhile, and the line says why.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_computer_that_does_not_answer_keeps_its_rows_and_the_cursor(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let used = "2026-12-21T12:00:00Z";
            let shape = |s: &State| s.nav.tree().rows().iter().map(|r| (r.node.id.clone(), r.expanded)).collect::<Vec<_>>();
            for (host, at) in [(A, 0), (B, 1)] {
                let sessions = |slug: &str| vec![session(slug, None), running(FIRST, "atlas")];
                let list = |s: &mut State, w: &Wired| s.chats_listed(w, host, sessions(if host == A { "alpha" } else { "bravo" }), vec![ended(SECOND, "atlas", used)]);
                s.chats_listed(w, A, vec![session("alpha", None)], Vec::new())?;
                s.chats_listed(w, B, vec![session("bravo", None)], Vec::new())?;
                list(s, w)?;
                s.placing_open(&[ATLAS, CHATS, "projects:sandbox", "projects:sandbox/host-a", "projects:sandbox/host-b"]);
                s.set_focus(PaneFocus::NavTree);
                for on in [row(host, SECOND), row(host, FIRST)] {
                    s.overview_cursor(&on)?;
                    let before = shape(s);
                    let same = |s: &State, when: &str| -> anyhow::Result<()> {
                        ensure!(s.projects_cursor() == on, "{on}, {when}: the cursor is on {}", s.projects_cursor());
                        ensure!(shape(s) == before, "{on}, {when}: the rows are {:?}", s.projects_rows());
                        Ok(())
                    };
                    s.projects_connection(w, host, false)?;
                    same(s, "away")?;
                    let sandbox = s.placing_label(&format!("projects:sandbox/{host}")).unwrap_or_default();
                    ensure!(sandbox.contains("unreachable"), "{on}: its computer's row says {sandbox:?}");
                    let _ = (asked(w, 0), asked(w, 1));
                    let away = format!("{host} is not connected");
                    if on == row(host, SECOND) {
                        s.plain_key(event_loop, NamedKey::Enter);
                        ensure!(s.status.text() == away && !s.projects.starting(), "Enter on {on}: {:?}", s.status.text());
                        s.status.set("between");
                        s.end_key(event_loop, false);
                        ensure!(s.status.text() == away && s.focus_prompts.prompt().is_none(), "the end key on {on}: {:?}", s.status.text());
                    }
                    same(s, "after its keys")?;
                    let sent = (asked(w, 0), asked(w, 1));
                    ensure!(sent == (vec![], vec![]), "{on}: with host {at} away {sent:?} was asked");
                    s.projects_connection(w, host, true)?;
                    same(s, "back")?;
                    list(s, w)?;
                    same(s, "listed again")?;
                }

                // the question stands while its computer goes, and its yes sends nothing
                s.overview_cursor(&row(host, SECOND))?;
                s.end_key(event_loop, false);
                s.projects_connection(w, host, false)?;
                s.letter_key(event_loop, "y", false);
                ensure!(asked(w, at).is_empty() && s.status.text() == format!("{host} is not connected"), "{host}: the yes says {:?}", s.status.text());
                s.projects_connection(w, host, true)?;
            }
            Ok(())
        })
    }

    /// A chat that is not the shown one ends in another window with the cursor on its row: the row stays, now an ended chat's, and
    /// the status line says so as it does after this window's own end. With the cursor on another row, and for a chat that went
    /// with its folder, nothing is said.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_chat_ended_elsewhere_under_the_cursor_is_said(&mut self) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let enter = s.bindings.first_label(Action::NavOpen);
            for (host, on_it, kept) in [(A, true, true), (B, true, true), (A, false, true), (A, true, false)] {
                let own = session(if host == A { "alpha" } else { "bravo" }, None);
                s.chats_listed(w, host, vec![own.clone(), running(FIRST, "atlas")], Vec::new())?;
                s.placing_open(&[ATLAS, CHATS]);
                let at = if on_it { row(host, FIRST) } else { ATLAS.to_string() };
                s.overview_cursor(&at)?;
                s.status.set("before");
                s.chats_listed(w, host, vec![own], if kept { vec![ended(FIRST, "atlas", "2026-12-21T12:00:00Z")] } else { Vec::new() })?;
                let want = if on_it && kept { format!("ended {FIRST}; {enter} on its row opens it again") } else { "before".into() };
                ensure!(s.status.text() == want, "{host}, the cursor on {at}, kept {kept}: {:?}", s.status.text());
                ensure!(!kept || s.projects_cursor() == at, "{host}: the cursor went to {}", s.projects_cursor());
            }
            Ok(())
        })
    }

    /// The chat the cursor is on ends while the window shows it: the panes go to the next session, the cursor stays on the chat's
    /// row, which is then the ended chat's, and the overview is beside it. So it is whether the window's own end is answered before the
    /// computer's list or another window's end is seen first in the list. On another row, a goal's among them, and where the chat is not kept, the cursor
    /// follows the shown session, as at every other end.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_chat_that_ends_under_the_cursor_keeps_the_cursor(&mut self) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let used = "2026-12-21T12:00:00Z";
            s.chats_goals_told(w)?;
            let table = [(true, true, None), (false, true, None), (true, true, Some(ATLAS)), (false, true, Some(ATLAS)), (true, true, Some(DRIFT)), (false, true, Some(DRIFT)), (true, false, None), (false, false, None)];
            for (reply_first, kept, elsewhere) in table {
                let what = format!("the reply first: {reply_first}, kept: {kept}, the cursor elsewhere: {elsewhere:?}");
                s.chats_listed(w, A, vec![session("alpha", None), running(FIRST, "atlas")], Vec::new())?;
                s.switch_to_workspace(A.to_string(), Some(FIRST.into()), None, false);
                s.placing_open(&[ATLAS, CHATS]);
                s.set_focus(PaneFocus::NavTree);
                s.overview_cursor(&elsewhere.map_or_else(|| row(A, FIRST), String::from))?;
                let list = |s: &mut State| s.chats_listed(w, A, vec![session("alpha", None)], if kept { vec![ended(FIRST, "atlas", used)] } else { Vec::new() });
                if reply_first {
                    s.chat_ended(w, FIRST, kept)?;
                    ensure!(s.chats_shown().1 != Some(FIRST), "{what}: the reply left the ended chat shown");
                    if kept && elsewhere.is_none() {
                        ensure!(s.projects_cursor() == row(A, FIRST) && s.overview_wanted(), "{what}: after the reply the cursor is on {}", s.projects_cursor());
                    }
                    list(s)?;
                } else {
                    list(s)?;
                    s.chat_ended(w, FIRST, kept)?;
                }
                let shown = s.chats_shown().1.map(String::from);
                ensure!(shown.as_deref() != Some(FIRST), "{what}: the ended chat is still shown");
                if kept && elsewhere.is_none() {
                    let kind = s.nav.tree().rows().get(s.nav.tree().selected()).map(|r| r.node.kind.clone());
                    ensure!(s.projects_cursor() == row(A, FIRST) && kind.as_deref() == Some("chat_ended"), "{what}: the cursor is on {}, a {kind:?}", s.projects_cursor());
                    ensure!(s.overview_wanted() && s.focus_prompts.focus() == PaneFocus::NavTree, "{what}: the overview is not beside it");
                } else {
                    ensure!(s.nav.tree().rows().get(s.nav.tree().selected()).is_some_and(|r| s.is_shown_session(&r.node)), "{what}: the cursor is on {} with {shown:?} shown", s.projects_cursor());
                }
            }
            Ok(())
        })
    }

    /// The end key on an ended chat asks to delete it, on one line that names it and its files, and only `y` sends its computer the
    /// delete, once; every other key, Escape and the chord again among them, and a held key's repeats send nothing. On every
    /// other row it asks nothing of the kind. The answer says where the folder went, or the daemon's words, and the row goes with
    /// the list: the cursor to the ended chat that takes its place, else to the row before it, at last the group's.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn an_ended_chat_is_deleted_only_after_the_question_and_only_there(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            const THIRD: &str = "atlas-1a2b3c4d-3";
            const FAR: &str = "atlas-1a2b3c4d-9";
            let used = |day: u32| format!("2026-12-{day:02}T12:00:00Z");
            let (first, second, third) = (|| ended(FIRST, "atlas", &used(21)), || ended(SECOND, "atlas", &used(20)), || ended(THIRD, "atlas", &used(19)));
            let hubs = || vec![session("alpha", None), session("golf", Some("atlas")), running("atlas-1a2b3c4d-4", "atlas")];
            s.chats_listed(w, A, hubs(), vec![first(), second(), third()])?;
            s.chats_listed(w, B, vec![session("bravo", None)], vec![ended(FAR, "atlas", &used(1))])?;
            s.placing_open(&[ATLAS, CHATS, "projects:sandbox"]);
            let asks = |s: &State| matches!(s.focus_prompts.prompt(), Some(NavPrompt::DeleteChat { .. }));

            for on in [row(A, "atlas-1a2b3c4d-4"), format!("{CHATS}/host-a/ws-golf-0000"), ATLAS.into(), CHATS.into(), "projects:".into(), "projects:sandbox".into(), "projects:sandbox/host-a".into()] {
                s.overview_cursor(&on)?;
                s.end_key(event_loop, false);
                ensure!(s.focus_prompts.prompt().is_none(), "on {on} the key asked {:?}", s.focus_prompts.prompt());
                if !on.starts_with(&format!("{CHATS}/")) {
                    ensure!(s.status.text() == "put the cursor on a session to end it, or on an ended chat to delete it", "on {on}: {:?}", s.status.text());
                }
            }
            let _ = (asked(w, 0), asked(w, 1));

            s.overview_cursor(&row(A, SECOND))?;
            let yes = s.bindings.first_label(Action::DeleteConfirm);
            let line = format!("delete {SECOND} and the files in its folder? {yes}: to the trash · any other key cancels");
            let shift = Modifiers { shift: true, ..Modifiers::default() };
            type Press = (Key, Modifiers);
            let cancels: [Press; 6] = [
                (Key::Character("n".into()), Modifiers::default()), (Key::Named(NamedKey::Escape), Modifiers::default()), (Key::Named(NamedKey::Enter), Modifiers::default()),
                (Key::Named(NamedKey::ArrowDown), Modifiers::default()), (Key::Character("n".into()), shift), (Key::Character("x".into()), Modifiers { shift: true, ..primary() }),
            ];
            for (key, held) in cancels {
                s.end_key(event_loop, false);
                ensure!(asks(s) && s.status.text() == line, "the question: {:?}", s.status.text());
                for _ in 0..3 {
                    s.end_key(event_loop, true);
                }
                ensure!(asks(s), "the held key answered its own question");
                send_key(s, event_loop, key.clone(), held, false);
                ensure!(!asks(s) && s.projects_cursor() == row(A, SECOND) && s.status.text() == "delete · cancelled", "{key:?}: {:?}, the cursor on {}", s.status.text(), s.projects_cursor());
            }
            ensure!(asked(w, 0).is_empty() && asked(w, 1).is_empty(), "a cancel sent something");
            s.end_key(event_loop, false);
            s.letter_key(event_loop, "y", false);
            s.letter_key(event_loop, "y", true);
            let sent = (asked(w, 0), asked(w, 1));
            ensure!(sent == (vec![format!("delete {SECOND}")], vec![]) && s.status.text() == format!("deleting {SECOND}…"), "`y` sent {sent:?} and says {:?}", s.status.text());

            // the answers
            let answers = [(Ok(None), format!("deleted {SECOND}: its folder is in the trash")), (Ok(Some("/home/u/sot-projects/.sot-trash/1-x".to_string())), format!("deleted {SECOND}: its folder is in /home/u/sot-projects/.sot-trash/1-x")), (Err("a session runs in it".to_string()), "a session runs in it".to_string())];
            for (result, words) in answers {
                s.placing_told(w, A, IncomingEvt::ChatDeleted { chat: SECOND.into(), result })?;
                ensure!(s.status.text() == words && s.projects_cursor() == row(A, SECOND), "the answer says {:?}", s.status.text());
            }
            // the telling that follows names the chat and no session: it asks that computer, and no other, for its list
            for host in 0..2 {
                let _ = Self::projects_requests(&mut w.sent[host]);
            }
            s.placing_told(w, A, IncomingEvt::Event { op: sot_protocol::op::WORKSPACE_CHANGED.into(), payload: serde_json::json!({ "action": "chat_deleted", "slug": SECOND, "workspace_id": "" }) })?;
            let lists = [0, 1].map(|host| Self::projects_requests(&mut w.sent[host]).iter().filter(|r| matches!(r, OutgoingReq::WorkspaceList)).count());
            ensure!(lists == [1, 0], "the telling of a delete asked for {lists:?} lists");
            // the rows that go: the next ended chat, then the one before, then the row above them, and the group's
            s.chats_listed(w, A, hubs(), vec![first(), third()])?;
            ensure!(s.projects_cursor() == row(A, THIRD), "the second gone, the cursor is on {}", s.projects_cursor());
            s.chats_listed(w, A, hubs(), vec![first()])?;
            ensure!(s.projects_cursor() == row(B, FAR), "the third gone, the cursor is on {}", s.projects_cursor());
            s.end_key(event_loop, false);
            s.letter_key(event_loop, "y", false);
            let sent = (asked(w, 0), asked(w, 1));
            ensure!(sent == (vec![], vec![format!("delete {FAR}")]), "another computer's chat: {sent:?}");
            s.chats_listed(w, B, vec![session("bravo", None)], Vec::new())?;
            ensure!(s.projects_cursor() == row(A, FIRST), "the last of the group gone, the cursor is on {}", s.projects_cursor());
            s.chats_listed(w, A, vec![session("alpha", None)], vec![first()])?;
            s.chats_listed(w, A, vec![session("alpha", None)], Vec::new())?;
            ensure!(s.projects_cursor() == CHATS, "none left, the cursor is on {}", s.projects_cursor());
            Ok(())
        })
    }

    /// `words` typed a key at a time, a space among them, in the pane that has the keys.
    fn end_types(&mut self, event_loop: &ActiveEventLoop, words: &str) {
        for c in words.chars() {
            let key = if c == ' ' { Key::Named(NamedKey::Space) } else { Key::Character(c.to_string().into()) };
            send_key(self, event_loop, key, Modifiers::default(), false);
        }
    }

    /// This tenant's drawer open on the shown session with the keys in it, at its own height; `Closed` for none.
    fn end_drawer(&mut self, tenant: DrawerContent) {
        self.enter_row_drawer(RowDrawer::default(), false);
        if tenant != DrawerContent::Closed {
            let preset = self.settings.resolve_preset(self.monitor_aspect).clone();
            let _ = self.layout_help.cycle_drawer(tenant, PaneFocus::Repl, &preset);
            self.set_focus(PaneFocus::Repl);
        }
    }

    /// The shown session, Atlas's chat, ends while a person types for it, and the window goes on to `alpha`: the rest of the
    /// sentence, a deleted letter and its Enter reach no session, no draft and no key of the tree, whoever ended it and whichever pane had
    /// the keys, and the status line says why. The person's next act, an arrow, a chord or a click, ends that, and is itself what it
    /// always was. The Terminal drawer's shell is no session's: what is typed goes on to it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn what_is_typed_after_an_end_reaches_no_other_session(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        type Act = fn(&mut State, &ActiveEventLoop);
        let acts: [(&str, Act); 3] = [
            ("an arrow", |s, e| s.plain_key(e, NamedKey::ArrowDown)),
            ("a chord", |s, e| send_key(s, e, Key::Named(NamedKey::ArrowDown), Modifiers { ctrl: true, ..Modifiers::default() }, false)),
            ("a click", |s, e| crate::ui::input::mouse::mouse_input(s, e, winit::event::ElementState::Pressed, winit::event::MouseButton::Left)),
        ];
        // which way, the pane that has the keys, the drawer of both sessions, the pane that has them after
        let ways = [
            ("its key, from the tree", true, PaneFocus::NavTree, DrawerContent::Closed, PaneFocus::NavTree),
            ("another window, the keys in the agent pane", false, PaneFocus::Llm, DrawerContent::Closed, PaneFocus::NavTree),
            ("another window, the keys in the tree", false, PaneFocus::NavTree, DrawerContent::Closed, PaneFocus::NavTree),
            ("another window, the keys in the preview", false, PaneFocus::Preview, DrawerContent::Closed, PaneFocus::NavTree),
            ("another window, the keys in the Julia drawer", false, PaneFocus::Repl, DrawerContent::Repl, PaneFocus::Repl),
            ("another window, the keys in the Chat drawer", false, PaneFocus::Repl, DrawerContent::Chat, PaneFocus::Repl),
            ("another window, the keys in the Terminal drawer", false, PaneFocus::Repl, DrawerContent::Terminal, PaneFocus::Repl),
        ];
        let used = "2026-12-21T12:00:00Z";
        // The keys the agent pane holds for a session it is still attaching to.
        let held = |s: &mut State| s.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held")).unwrap_or_default();
        self.placing_wired(|s, w, _made| {
            s.chats_listed(w, B, Vec::new(), Vec::new())?;
            for mode in [Mode::Projects, Mode::Files] {
                for (way, by_key, focus, drawer, after) in ways.into_iter().filter(|(_, by_key, ..)| !by_key || mode == Mode::Projects) {
                    for (act, acts) in &acts {
                        let what = format!("{way}, {mode:?}, {act}");
                        s.typing_burst.person_acted();
                        s.chats_listed(w, A, vec![session("alpha", None), running(FIRST, "atlas")], Vec::new())?;
                        for slug in ["alpha", FIRST] {
                            s.switch_to_workspace(A.to_string(), Some(slug.into()), None, true);
                            s.enter_mode(mode);
                            s.end_drawer(drawer);
                        }
                        if mode == Mode::Projects {
                            s.placing_open(&[ATLAS, CHATS]);
                            s.overview_cursor(&row(A, FIRST))?;
                        }
                        s.set_focus(focus);
                        s.redraw()?;
                        let kept = vec![ended(FIRST, "atlas", used)];
                        if by_key {
                            s.end_key(event_loop, false);
                            s.end_key(event_loop, false);
                            s.chat_ended(w, FIRST, true)?;
                            let enter = s.bindings.first_label(Action::NavOpen);
                            ensure!(s.status.text() == format!("ended {FIRST}; {enter} on its row opens it again · alpha is shown now"), "{what}: the end says {:?}", s.status.text());
                            s.chats_listed(w, A, vec![session("alpha", None)], kept)?;
                        } else {
                            s.end_types(event_loop, "xy");
                            s.chats_listed(w, A, vec![session("alpha", None)], kept)?;
                            ensure!(s.status.text() == format!("{FIRST} has ended; alpha is shown now"), "{what}: the end says {:?}", s.status.text());
                        }
                        s.redraw()?;
                        ensure!(s.chats_shown() == (A, Some("alpha")) && s.focus_prompts.focus() == after, "{what}: {:?} is shown, the keys in {:?}", s.chats_shown(), s.focus_prompts.focus());
                        let _ = (asked(w, 0), Self::projects_requests(&mut w.sent[0]));
                        let holds = held(s);
                        let (at, cursor, program) = (s.nav.mode(), s.nav.tree().selected(), s.held_press.to_program);
                        s.end_types(event_loop, "end1 one two");
                        s.plain_key(event_loop, NamedKey::Backspace);
                        s.plain_key(event_loop, NamedKey::Enter);
                        s.redraw()?;
                        let to_program = s.held_press.to_program - program;
                        if drawer == DrawerContent::Terminal {
                            ensure!(to_program == 14, "{what}: {to_program} of 14 keys went on to the shell");
                            continue;
                        }
                        ensure!(to_program == 0 && held(s) == holds, "{what}: {to_program} keys went to a program, {:?} are held, {holds:?} before", held(s));
                        ensure!((s.nav.mode(), s.nav.tree().selected(), s.focus_prompts.focus()) == (at, cursor, after), "{what}: the keys ran the tree's: {:?}", (s.nav.mode(), s.nav.tree().selected(), s.focus_prompts.focus()));
                        ensure!(s.repl_model.input().is_empty(), "{what}: the Julia drawer's draft is {:?}", s.repl_model.input());
                        // what the window tells of itself on its own clock is no text
                        let own = ["WorkspaceList", "FePresence", "FeShown"];
                        let sent: Vec<String> = Self::projects_requests(&mut w.sent[0]).into_iter().map(|r| format!("{r:?}")).filter(|r| !own.iter().any(|o| r.starts_with(o))).collect();
                        ensure!(sent.is_empty(), "{what}: the hub was sent {sent:?}");
                        ensure!(s.status.text() == format!("{FIRST} has ended and alpha is shown now: what you type goes nowhere until you press an arrow or Escape, or click"), "{what}: the line says {:?}", s.status.text());

                        acts(s, event_loop);
                        ensure!(!s.status.text().contains("goes nowhere"), "{what}: after it the line says {:?}", s.status.text());
                        s.set_focus(PaneFocus::Llm);
                        let program = s.held_press.to_program;
                        s.end_types(event_loop, "abc");
                        ensure!(held(s) != holds || s.held_press.to_program == program + 3, "{what}: after it the agent pane takes no text");
                    }
                }
            }
            s.end_drawer(DrawerContent::Closed);
            Ok(())
        })
    }

    /// Fast typing goes to the shown session's agent only where its pane is in sight. Atlas's chat ends by its key while the window shows
    /// `alpha`, and a sentence typed at once in the tree, on the chat's row or its project's, reaches no agent and its Enter opens nothing, whichever of its
    /// letters is a mode's key; the tree stands as it did and the line says so, until the person acts. On the shown session's own row it goes to its agent.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_sentence_reaches_no_agent_that_is_out_of_sight(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let used = "2026-12-21T12:00:00Z";
        let own = "sessions:host-a:alpha-session";
        let taken = |s: &mut State| (s.held_press.to_program, s.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held")));
        self.placing_wired(|s, w, made| {
            // a text size at which the fixtures' small window has the columns for the preview and the agent pane side by side
            let scale = s.canvas.text_scale_mult();
            s.apply_text_scale(0.5);
            let result = (|| {
                s.chats_listed(w, B, Vec::new(), Vec::new())?;
                let chord = s.bindings.first_label(Action::ProjectsChat);
                let line = format!("no agent is in sight: what you type goes nowhere until you press an arrow or Escape, or click; {chord} goes to a project's chat");
                for words in ["words for the chat i ended", "for the chat i ended", "some more"] {
                    for on in [row(A, FIRST), ATLAS.to_string(), own.to_string()] {
                        let what = format!("{words:?} on {on}");
                        s.typing_burst.person_acted();
                        s.chats_listed(w, A, vec![session("alpha", None), running(FIRST, "atlas")], Vec::new())?;
                        s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, true);
                        s.enter_mode(Mode::Projects);
                        s.placing_open(&[ATLAS, CHATS, "projects:sandbox"]);
                        s.set_focus(PaneFocus::NavTree);
                        s.overview_cursor(&row(A, FIRST))?;
                        s.end_key(event_loop, false);
                        s.end_key(event_loop, false);
                        s.chat_ended(w, FIRST, true)?;
                        s.chats_listed(w, A, vec![session("alpha", None)], vec![ended(FIRST, "atlas", used)])?;
                        s.overview_cursor(&on)?;
                        s.redraw()?;
                        ensure!(s.overview_wanted() == (on != own) && s.overview_cells().1, "{what}: the overview is up: {}", s.overview_wanted());
                        let _ = asked(w, 0);
                        let before = taken(s);
                        for c in words.chars() {
                            s.end_types(event_loop, &c.to_string());
                            s.redraw()?;
                        }
                        if on == own {
                            ensure!(taken(s) != before && s.focus_prompts.focus() == PaneFocus::Llm && s.nav.mode() == Mode::Projects, "{what}: it did not reach the agent in sight, the keys in {:?}", s.focus_prompts.focus());
                            continue;
                        }
                        s.plain_key(event_loop, NamedKey::Enter);
                        s.redraw()?;
                        ensure!(taken(s) == before, "{what}: the agent out of sight got {:?}, {before:?} before", taken(s));
                        let sent = asked(w, 0);
                        ensure!(sent.is_empty() && s.chats_shown() == (A, Some("alpha")), "{what}: {sent:?} was asked, {:?} is shown", s.chats_shown());
                        ensure!((s.nav.mode(), s.focus_prompts.focus(), s.projects_cursor()) == (Mode::Projects, PaneFocus::NavTree, on.clone()), "{what}: {:?}, the keys in {:?}, the cursor on {}", s.nav.mode(), s.focus_prompts.focus(), s.projects_cursor());
                        ensure!(s.status.text() == line, "{what}: the line says {:?}", s.status.text());
                        // the person's act, a click into the overview's page among them, takes the line with it
                        let click = on == ATLAS;
                        if click {
                            made.borrow()[0].events.push(sot_webview::Event::TookKeys);
                            let _ = s.drain_overview_view();
                        } else {
                            s.plain_key(event_loop, NamedKey::ArrowDown);
                        }
                        ensure!(s.status.text().starts_with("connected"), "{what}: after the act the line says {:?}", s.status.text());
                        s.set_focus(PaneFocus::NavTree);
                        s.end_types(event_loop, "f");
                        ensure!(s.nav.mode() == Mode::Files, "{what}: after the act `f` did nothing in {:?}", s.nav.mode());
                    }
                }
                Ok(())
            })();
            s.apply_text_scale(scale);
            result
        })
    }

    /// Where an end, a computer that is away and the key's second press meet. A chat ended elsewhere under the cursor is said once: as
    /// the shown session's end where it was shown, and else as an ended chat, with typing as it was. A lost link ends no session:
    /// the shown one stays, typing goes on for it, and its end is told by the list that lacks it once its computer is back. A sentence typed
    /// after the first press takes the line away and ends nothing, nor does a second press after another window's end.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn an_end_an_absence_and_a_second_press_meet(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let used = "2026-12-21T12:00:00Z";
        self.placing_wired(|s, w, _made| {
            s.chats_listed(w, B, Vec::new(), Vec::new())?;
            let enter = s.bindings.first_label(Action::NavOpen);
            let ended_line = format!("{FIRST} has ended; alpha is shown now");
            // both sessions run, this one is shown, and the cursor is on the chat's row
            let start = |s: &mut State, w: &mut Wired, shown: &str| -> anyhow::Result<()> {
                s.chats_listed(w, A, vec![session("alpha", None), running(FIRST, "atlas")], Vec::new())?;
                s.switch_to_workspace(A.to_string(), Some(shown.into()), None, true);
                s.enter_mode(Mode::Projects);
                s.placing_open(&[ATLAS, CHATS]);
                s.set_focus(PaneFocus::NavTree);
                s.overview_cursor(&row(A, FIRST))?;
                s.status.set("before");
                let _ = asked(w, 0);
                Ok(())
            };
            let gone = |s: &mut State, w: &Wired| s.chats_listed(w, A, vec![session("alpha", None)], vec![ended(FIRST, "atlas", used)]);

            for shown in [FIRST, "alpha"] {
                start(s, w, shown)?;
                gone(s, w)?;
                let want = if shown == FIRST { ended_line.clone() } else { format!("ended {FIRST}; {enter} on its row opens it again") };
                ensure!(s.status.text() == want && s.projects_cursor() == row(A, FIRST), "{shown} shown: {:?}, the cursor on {}", s.status.text(), s.projects_cursor());
                s.end_types(event_loop, "f");
                let mode = if shown == FIRST { Mode::Projects } else { Mode::Files };
                ensure!(s.nav.mode() == mode, "{shown} shown: `f` after the end left {:?}", s.nav.mode());
            }

            start(s, w, FIRST)?;
            s.set_focus(PaneFocus::Llm);
            s.projects_connection(w, A, false)?;
            let taken = |s: &mut State| (s.held_press.to_program, s.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held")));
            let before = taken(s);
            s.end_types(event_loop, "abc");
            let after = taken(s);
            ensure!(s.chats_shown() == (A, Some(FIRST)) && s.focus_prompts.focus() == PaneFocus::Llm && after != before,
                "away: {:?} is shown, the keys in {:?}, typed {after:?} after {before:?}", s.chats_shown(), s.focus_prompts.focus());
            ensure!(!s.status.text().contains("has ended") && !s.status.text().contains("goes nowhere"), "away, the line says {:?}", s.status.text());
            s.projects_connection(w, A, true)?;
            ensure!(s.chats_shown() == (A, Some(FIRST)) && s.focus_prompts.focus() == PaneFocus::Llm, "back, before its list: {:?}", s.chats_shown());
            gone(s, w)?;
            ensure!(s.chats_shown() == (A, Some("alpha")) && s.focus_prompts.focus() == PaneFocus::NavTree && s.status.text() == ended_line,
                "back without it: {:?}, the keys in {:?}, {:?}", s.chats_shown(), s.focus_prompts.focus(), s.status.text());
            let before = taken(s);
            s.end_types(event_loop, "more words");
            s.plain_key(event_loop, NamedKey::Enter);
            ensure!(taken(s) == before && s.nav.mode() == Mode::Projects, "back without it, the sentence went on: {:?} after {before:?}", taken(s));

            for ends in [false, true] {
                start(s, w, FIRST)?;
                s.end_key(event_loop, false);
                let ask = s.status.text().to_string();
                ensure!(ask.starts_with("press ") && ask.contains(FIRST), "one press says {ask:?}");
                if ends {
                    gone(s, w)?;
                }
                s.end_types(event_loop, "xyz more");
                s.plain_key(event_loop, NamedKey::Enter);
                ensure!(!s.status.text().contains(&ask) && asked(w, 0).is_empty(), "ended meanwhile {ends}: after a sentence the line says {:?}", s.status.text());
            }

            // the first press was for the session that is gone: the next one asks, for what the cursor is on now
            start(s, w, FIRST)?;
            s.end_key(event_loop, false);
            s.chats_listed(w, A, vec![session("alpha", None)], Vec::new())?;
            s.end_key(event_loop, false);
            let sent = asked(w, 0);
            ensure!(sent.is_empty() && s.chats_shown() == (A, Some("alpha")), "a second press after another window's end sent {sent:?}");
            Ok(())
        })
    }

    /// An Enter ends a sentence only where text came since the person's last act: right after a chat was ended by its key it opens the
    /// chat again, as the status line says. A held key's repeats are no act, and a session the person chooses is one.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn an_enter_after_an_end_is_the_persons_act_where_no_text_came_before_it(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            s.chats_listed(w, B, Vec::new(), Vec::new())?;
            let used = "2026-12-21T12:00:00Z";
            for text in [false, true] {
                s.chats_listed(w, A, vec![session("alpha", None), running(FIRST, "atlas")], Vec::new())?;
                s.switch_to_workspace(A.to_string(), Some(FIRST.into()), None, true);
                s.placing_open(&[ATLAS, CHATS]);
                s.set_focus(PaneFocus::NavTree);
                s.overview_cursor(&row(A, FIRST))?;
                s.end_key(event_loop, false);
                s.end_key(event_loop, false);
                s.chat_ended(w, FIRST, true)?;
                s.chats_listed(w, A, vec![session("alpha", None)], vec![ended(FIRST, "atlas", used)])?;
                s.end_key(event_loop, true);
                if text {
                    s.end_types(event_loop, "x");
                }
                let _ = asked(w, 0);
                s.plain_key(event_loop, NamedKey::Enter);
                let sent = asked(w, 0);
                ensure!(sent == if text { vec![] } else { vec![format!("open {FIRST}")] }, "text first {text}: Enter sent {sent:?}");
                let _ = s.projects.start_over(&A.to_string());
            }
            // still held back, and the person goes to a session
            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
            s.end_types(event_loop, "f");
            ensure!(s.nav.mode() == Mode::Projects, "a switch nobody asked for let the text through");
            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, true);
            s.end_types(event_loop, "f");
            ensure!(s.nav.mode() == Mode::Files, "after the person's own switch `f` did nothing in {:?}", s.nav.mode());
            Ok(())
        })
    }

    /// What had the keys besides a session's pane when the session ended. A question about a file of its tree goes with it, since its
    /// answer would be sent for the next session; one about a chat stands and takes its answer. An edit open in the session shown next
    /// gets none of the text.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_question_or_an_edit_at_an_end_keeps_what_is_not_the_sessions(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        type Asks = fn(&mut State);
        let questions: [(&str, bool, Asks); 3] = [
            ("a file's delete", false, |s| drop(s.focus_prompts.open_delete("files:a.txt".into(), "a.txt".into()))),
            ("a new file's name", false, |s| drop(s.focus_prompts.open_create("files:".into()))),
            ("an ended chat's delete", true, |s| drop(s.focus_prompts.open_chat_delete(A.into(), SECOND.into(), "delete it?".into()))),
        ];
        self.placing_wired(|s, w, _made| {
            let start = |s: &mut State, w: &mut Wired| -> anyhow::Result<()> {
                s.chats_listed(w, A, vec![session("alpha", None), running(FIRST, "atlas")], Vec::new())?;
                s.switch_to_workspace(A.to_string(), Some(FIRST.into()), None, true);
                s.enter_mode(Mode::Files);
                s.set_focus(PaneFocus::NavTree);
                Ok(())
            };
            s.chats_listed(w, B, Vec::new(), Vec::new())?;
            for (question, stands, asks) in &questions {
                start(s, w)?;
                asks(s);
                s.chats_listed(w, A, vec![session("alpha", None)], Vec::new())?;
                let _ = asked(w, 0);
                ensure!(s.focus_prompts.prompt().is_some() == *stands, "{question}: {:?}", s.focus_prompts.prompt());
                s.end_types(event_loop, "y");
                s.plain_key(event_loop, NamedKey::Enter);
                let sent = asked(w, 0);
                ensure!(sent == if *stands { vec![format!("delete {SECOND}")] } else { vec![] }, "{question}: `y` sent {sent:?}");
            }

            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, true);
            s.overview_edit("alpha");
            let text = |s: &State| s.editor.shaped().map(|e| e.buffer.lines.iter().map(|l| l.text().to_string()).collect::<Vec<_>>()).unwrap_or_default();
            start(s, w)?;
            s.set_focus(PaneFocus::Preview);
            s.chats_listed(w, A, vec![session("alpha", None)], Vec::new())?;
            s.rebuild_edit_preview();
            let before = text(s);
            ensure!(s.editor.is_editing() && s.focus_prompts.focus() == PaneFocus::Preview && !before.is_empty(), "alpha's edit did not come back");
            s.end_types(event_loop, "more words");
            s.rebuild_edit_preview();
            ensure!(text(s) == before, "alpha's edit took the text: {:?}", text(s));
            s.plain_key(event_loop, NamedKey::ArrowRight);
            s.end_types(event_loop, "x");
            s.rebuild_edit_preview();
            ensure!(text(s) != before, "after an arrow the edit takes no text");
            s.editor.close();

            // no session is left and the computer has no default row: the move is refused, and nothing says the window went on
            start(s, w)?;
            s.set_focus(PaneFocus::Llm);
            s.status.clear();
            s.chats_listed(w, A, Vec::new(), Vec::new())?;
            ensure!(s.chats_shown() == (A, Some(FIRST)) && s.focus_prompts.focus() == PaneFocus::Llm && s.status.text() == "result refused · unknown workspace",
                "a refused move: {:?} is shown, the keys in {:?}, the line says {:?}", s.chats_shown(), s.focus_prompts.focus(), s.status.text());
            Ok(())
        })
    }

    /// A chat that finishes opening while a question stands about another leaves the question its keys and the cursor its row, so
    /// `y` is the question's answer; once that is given the cursor goes to the opened chat and its agent has the keys.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_chat_that_opens_takes_no_keys_from_a_question(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            for yes in [true, false] {
                let used = "2026-12-21T12:00:00Z";
                s.chats_listed(w, A, vec![session("alpha", None)], vec![ended(FIRST, "atlas", used), ended(SECOND, "atlas", used)])?;
                s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
                s.placing_open(&[ATLAS, CHATS]);
                s.set_focus(PaneFocus::NavTree);
                s.overview_cursor(&row(A, FIRST))?;
                s.plain_key(event_loop, NamedKey::Enter);
                s.overview_cursor(&row(A, SECOND))?;
                s.end_key(event_loop, false);
                ensure!(s.focus_prompts.prompt().is_some(), "the end key asked nothing: {:?}", s.status.text());
                let _ = (asked(w, 0), asked(w, 1));
                s.chat_created(w, A, FIRST, "ws-again-0000", Some(Reopened { resumed: true, why: String::new() }))?;
                s.chats_listed(w, A, vec![session("alpha", None), WorkspaceInfo { workspace_id: "ws-again-0000".into(), ..running(FIRST, "atlas") }], vec![ended(SECOND, "atlas", used)])?;
                s.redraw()?;
                ensure!(s.chats_shown() == (A, Some(FIRST)) && s.focus_prompts.prompt().is_some(), "the chat is not shown behind the question: {:?}", s.chats_shown());
                ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && s.projects_cursor() == row(A, SECOND), "the keys went to {:?}, the cursor to {}", s.focus_prompts.focus(), s.projects_cursor());
                s.letter_key(event_loop, if yes { "y" } else { "n" }, false);
                let sent = asked(w, 0);
                ensure!(sent == if yes { vec![format!("delete {SECOND}")] } else { vec![] }, "the answer sent {sent:?}");
                s.redraw()?;
                ensure!(s.focus_prompts.focus() == PaneFocus::Llm && s.projects_cursor() == row(A, FIRST), "answered: the keys are in {:?}, the cursor on {}", s.focus_prompts.focus(), s.projects_cursor());
            }
            Ok(())
        })
    }

    /// The done test. Atlas's `Chats` holds its running chat and, last, its ended one. The end key twice on the running one
    /// ends it on the hub, once; the cursor stays on its row, which the next list says is ended, with the overview beside it.
    /// Enter there opens it again: the same row is the running chat's, the window shows it and its agent has the keys. The end
    /// key on the other ended chat asks, and only `y` has the hub delete it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_projects_chat_is_ended_opened_again_and_deleted_from_its_row(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.placing_wired(|s, w, _made| {
            let (early, late) = ("2026-12-01T12:00:00Z", "2026-12-21T12:00:00Z");
            s.chats_listed(w, A, vec![session("alpha", None), running(FIRST, "atlas")], vec![ended(SECOND, "atlas", early)])?;
            s.placing_open(&[ATLAS, CHATS]);
            let chats = |s: &State| -> Vec<String> {
                s.nav.tree().rows().iter().filter(|r| r.node.id.starts_with(&format!("{CHATS}/"))).map(|r| r.node.id.clone()).collect()
            };
            ensure!(chats(s) == [row(A, FIRST), row(A, SECOND)], "Atlas's chats: {:?}", s.projects_rows());
            ensure!(s.placing_label(&row(A, SECOND)).is_some_and(|l| l.contains("ended Dec 1")), "the ended one says {:?}", s.placing_label(&row(A, SECOND)));

            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor(&row(A, FIRST))?;
            s.switch_to_workspace(A.to_string(), Some(FIRST.into()), None, false);
            let _ = asked(w, 0);
            s.end_key(event_loop, false);
            ensure!(asked(w, 0).is_empty(), "one press sent something");
            s.end_key(event_loop, false);
            let sent = (asked(w, 0), asked(w, 1));
            ensure!(sent == (vec![format!("end ws-{FIRST}-0000")], vec![]), "the second press sent {sent:?}");
            s.chat_ended(w, FIRST, true)?;
            s.chats_listed(w, A, vec![session("alpha", None)], vec![ended(FIRST, "atlas", late), ended(SECOND, "atlas", early)])?;
            ensure!(s.projects_cursor() == row(A, FIRST), "the chat ended and the cursor is on {}", s.projects_cursor());
            ensure!(s.placing_label(&row(A, FIRST)).is_some_and(|l| l.contains("ended Dec 21")), "its row says {:?}", s.placing_label(&row(A, FIRST)));
            ensure!(s.chats_shown().1 != Some(FIRST) && s.overview_wanted(), "the window shows {:?}, the overview wanted: {}", s.chats_shown(), s.overview_wanted());

            let _ = asked(w, 0);
            s.plain_key(event_loop, NamedKey::Enter);
            let sent = (asked(w, 0), asked(w, 1));
            ensure!(sent == (vec![format!("open {FIRST}")], vec![]), "Enter sent {sent:?}");
            s.chat_created(w, A, FIRST, "ws-again-0000", Some(Reopened { resumed: true, why: String::new() }))?;
            let again = WorkspaceInfo { workspace_id: "ws-again-0000".into(), ..running(FIRST, "atlas") };
            s.chats_listed(w, A, vec![session("alpha", None), again], vec![ended(SECOND, "atlas", early)])?;
            let kind = s.nav.tree().rows().iter().find(|r| r.node.id == row(A, FIRST)).map(|r| r.node.kind.clone());
            ensure!(kind.as_deref() == Some("session") && s.projects_cursor() == row(A, FIRST), "open again: a {kind:?} row, the cursor on {}", s.projects_cursor());
            ensure!(s.chats_shown() == (A, Some(FIRST)) && s.focus_prompts.focus() == PaneFocus::Llm, "it shows {:?}, the keys in {:?}", s.chats_shown(), s.focus_prompts.focus());

            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor(&row(A, SECOND))?;
            s.end_key(event_loop, false);
            ensure!(s.focus_prompts.prompt().is_some(), "the end key on an ended chat asked nothing: {:?}", s.status.text());
            s.letter_key(event_loop, "n", false);
            ensure!(s.focus_prompts.prompt().is_none() && asked(w, 0).is_empty(), "`n` did not only cancel");
            s.end_key(event_loop, false);
            s.letter_key(event_loop, "y", false);
            let sent = (asked(w, 0), asked(w, 1));
            ensure!(sent == (vec![format!("delete {SECOND}")], vec![]), "`y` sent {sent:?}");
            Ok(())
        })
    }
}
