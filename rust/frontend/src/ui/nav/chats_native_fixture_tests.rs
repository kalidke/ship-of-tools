//! A project's ended chats on the window's real `State` and the wiring of the placing fixtures: which lists hold one. A
//! `State` exists only inside a native window; these run in the window_minimized target's fixtures child
//! (`ui/app/native_children.rs`).

use super::native_fixture_tests::{Wired, A, B};
use super::placing_fixture_tests::{in_project, session};
use super::*;
use crate::net::transport::{IncomingEvt, WorkspaceInfo};
use anyhow::ensure;
use sot_protocol::EndedChat;

const ATLAS: &str = "projects:t/atlas";
const CHATS: &str = "projects:t/atlas#chats";
/// Atlas's first chat and its second.
const FIRST: &str = "atlas-1a2b3c4d";
const SECOND: &str = "atlas-1a2b3c4d-2";

/// A chat's folder.
fn root(chat: &str) -> String {
    format!("/home/u/sot-projects/{chat}")
}

fn ended(chat: &str, node: &str, used_at: &str) -> EndedChat {
    EndedChat { chat: chat.into(), project_root: root(chat), agent: "claude".into(), project: in_project(node).expect("a project"), used_at: used_at.into() }
}

/// The row of a chat of `host` under Atlas's `Chats`.
fn row(host: &str, chat: &str) -> String {
    format!("{CHATS}/{host}/{}", segment(&root(chat)))
}

impl State {
    /// One list reply of a computer through the window's queue: its ended chats, then its sessions.
    fn chats_listed(&mut self, w: &Wired, host: &str, sessions: Vec<WorkspaceInfo>, chats: Vec<EndedChat>) -> anyhow::Result<()> {
        w.tell(host, IncomingEvt::EndedChats { chats })?;
        self.placing_told(w, host, IncomingEvt::Workspaces { workspaces: sessions })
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
}
