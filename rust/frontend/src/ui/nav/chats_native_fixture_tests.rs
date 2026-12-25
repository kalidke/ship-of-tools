//! A project's chats, running and ended, on the window's real `State` and the wiring of the placing fixtures: which lists hold
//! an ended chat, and the keys that open one again and start one more. A
//! `State` exists only inside a native window; these run in the window_minimized target's fixtures child
//! (`ui/app/native_children.rs`).

use super::native_fixture_tests::{Wired, A, B};
use super::placing_fixture_tests::{in_project, primary, session};
use super::*;
use crate::net::transport::{IncomingEvt, WorkspaceCreatedInfo, WorkspaceInfo};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::send_key;
use anyhow::ensure;
use sot_protocol::{EndedChat, Reopened};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

const ATLAS: &str = "projects:t/atlas";
const CHATS: &str = "projects:t/atlas#chats";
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
    /// in no other list, whatever the computer, and only while it is connected and the tree lists their project. A computer that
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

            // only while the computer is connected
            s.projects_connection(w, B, false)?;
            ensure!(s.placing_label(&row(B, SECOND)).is_none() && s.placing_label(&row(A, FIRST)).is_some(), "with host-b away: {:?}", s.projects_rows());
            s.projects_connection(w, B, true)?;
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
                ("a placed session's row", both, all_ended, (A, "alpha"), golf.clone(), Ok((A, FIRST))),
                ("the project's row, another computer's chat shown", both, all_ended, (B, FAR), CHATS.into(), Ok((A, FIRST))),
                ("none runs on the hub", &[], all_ended, (B, FAR), ATLAS.into(), Err("host-a open atlas-1a2b3c4d-3")),
                ("none on the hub at all", &[], &[], (A, "alpha"), ATLAS.into(), Err("asks")),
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
            s.placing_open(&[ATLAS]);
            for (runs, ends, asks) in [(true, false, "start another chat"), (false, true, "start another chat"), (false, false, "start a chat")] {
                let hubs = [session("alpha", None)].into_iter().chain(runs.then(|| running(FIRST, "atlas")));
                s.chats_listed(w, A, hubs.collect(), ends.then(|| ended(SECOND, "atlas", used)).into_iter().collect())?;
                s.placing_open(&[CHATS]);
                let own = if runs { Some(row(A, FIRST)) } else { ends.then(|| row(A, SECOND)) };
                for on in [Some(ATLAS.to_string()), Some(format!("{ATLAS}#code")), own].into_iter().flatten() {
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
}
