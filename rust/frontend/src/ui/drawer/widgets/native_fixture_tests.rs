//! The Widgets drawer on the window's real `State`: its key, the list from the computers' lists, the mark, Enter, and the picture's
//! ask. Runs in the window_minimized target's fixtures child (`ui/app/native_children.rs`).

use super::*;
use crate::ui::home_drive::native_fixture::HUB;
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::send_key;
use sot_protocol::Widget;

const FAR: &str = "<host-far>";

fn widget(name: &str, form: WidgetForm) -> Widget {
    Widget { name: name.into(), label: String::new(), at: unix_now(), state: None, form }
}

fn row(slug: &str, widgets: Vec<Widget>) -> crate::net::transport::WorkspaceInfo {
    let mut row = crate::ui::nav::ws_info(slug, &format!("{slug}-session"));
    row.workspace_id = format!("id-{slug}");
    (row.is_default, row.widgets) = (false, widgets);
    row
}

impl State {
    fn widgets_text(&self) -> String {
        let lines = self.widgets.lines((200, self.pane_rects.repl.height as usize));
        lines.iter().map(|line| line.spans.iter().map(|span| span.content.as_ref()).collect::<String>().trim_end().to_string()).collect::<Vec<_>>().join("\n")
    }

    /// The key steps the drawer open, full and closed. It lists the sessions of every connected computer, a far one with its
    /// name, and of a computer that is down none. A list that comes shows in the next frame. Down marks the next; Enter goes to
    /// its session with the keys in the agent pane, or for an image with its file in the preview and the keys there. A picture
    /// is asked of its computer once, by its session's folder, and one that does not come says so.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_widgets_drawer_lists_every_session_and_enter_goes_to_one(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let (mut sent, _) = self.home_fixture(None);
        let (far, mut far_sent) = tokio::sync::mpsc::unbounded_channel();
        self.conns.push((FAR.to_string(), far));
        self.hosts.host_connected.insert(FAR.to_string(), true);
        let press = |s: &mut State, key: Key, ctrl: bool| -> Result<()> {
            let primary = Modifiers { ctrl: ctrl && !cfg!(target_os = "macos"), super_: ctrl && cfg!(target_os = "macos"), ..Default::default() };
            s.last_key = Some(KeyCell::for_test("sentinel"));
            send_key(s, event_loop, key, primary, false);
            let cell = s.last_key.as_ref().map_or("", KeyCell::text);
            anyhow::ensure!(cell != "sentinel", "the last-key cell does not show a key the drawer took");
            s.redraw()
        };
        let toggle = |s: &mut State| press(s, Key::Character("w".into()), true);
        self.set_focus(PaneFocus::Llm);
        let mut steps = Vec::new();
        for _ in 0..3 {
            toggle(self)?;
            let base = self.settings.resolve_preset(self.monitor_aspect);
            steps.push((self.layout_help.drawer(), self.layout_help.full_shown(&base, self.focus_prompts.focus())));
        }
        anyhow::ensure!(steps == [(DrawerContent::Widgets, false), (DrawerContent::Widgets, true), (DrawerContent::Closed, false)], "the key stepped {steps:?}");
        toggle(self)?;
        toggle(self)?;
        anyhow::ensure!(self.widgets_text().contains("sot-fe widget progress"), "empty, it said {:?}", self.widgets_text());

        let (epoch, fit) = (|value| widget("epoch", WidgetForm::Progress { value, of: 10.0 }), || widget("fit", WidgetForm::Image { file: "out/fit.png".into() }));
        self.on_workspaces(HUB.to_string(), vec![row("project", vec![epoch(3.0)]), row("other", vec![])]);
        self.on_workspaces(FAR.to_string(), vec![row("distant", vec![fit(), widget("stage", WidgetForm::Value { text: "fitting".into(), unit: None })])]);
        self.redraw()?;
        let text = self.widgets_text();
        let at = |what: &str| text.find(what).ok_or_else(|| anyhow::anyhow!("no {what:?} in {text:?}"));
        anyhow::ensure!(at("project")? < at("3 of 10")? && at("3 of 10")? < at("distant  <host-far>")? && at("distant")? < at("fitting")? && !text.contains("other"), "listed {text:?}");
        self.on_workspaces(HUB.to_string(), vec![row("project", vec![epoch(4.0)]), row("other", vec![])]);
        self.redraw()?;
        anyhow::ensure!(self.widgets_text().contains("4 of 10"), "a new list did not show: {:?}", self.widgets_text());

        let mut asked = Vec::new();
        while let Ok(req) = far_sent.try_recv() {
            if let OutgoingReq::FigureGet { url, node_id, workspace_id } = req { asked.push((url, node_id, workspace_id)); }
        }
        let [(url, node, session)] = &asked[..] else { anyhow::bail!("the picture was asked for as {asked:?}") };
        anyhow::ensure!(node == "files:out/fit.png" && session.as_deref() == Some("distant"), "the picture was asked for as {asked:?}");
        self.on_figure_get_failed(url.clone());
        self.redraw()?;
        anyhow::ensure!(self.widgets_text().contains("out/fit.png cannot be read"), "the lost picture said {:?}", self.widgets_text());

        let shown = |s: &State| (s.active_ws_key(), s.focus_prompts.focus());
        let distant = (FAR.to_string(), "distant".to_string());
        let named = |key: NamedKey| Key::Named(key);
        press(self, named(NamedKey::ArrowDown), false)?;
        press(self, named(NamedKey::Enter), false)?;
        anyhow::ensure!(shown(self) == (distant.clone(), PaneFocus::Preview), "Enter on the image went to {:?}", shown(self));
        let mut opened = Vec::new();
        while let Ok(req) = far_sent.try_recv() {
            if let OutgoingReq::PreviewGet { node_id, .. } = req { opened.push(node_id); }
        }
        anyhow::ensure!(opened.iter().any(|node| node == "files:out/fit.png"), "the image was not opened: {opened:?}");

        // The entered session has its own drawer, closed; the mark is where it was.
        while self.layout_help.drawer() != DrawerContent::Widgets { toggle(self)?; }
        press(self, named(NamedKey::ArrowUp), false)?;
        press(self, named(NamedKey::Enter), false)?;
        anyhow::ensure!(shown(self) == ((HUB.to_string(), "project".into()), PaneFocus::Llm), "Enter on the bar went to {:?}", shown(self));
        while self.layout_help.drawer() != DrawerContent::Widgets || self.focus_prompts.focus() != PaneFocus::Repl { toggle(self)?; }
        press(self, named(NamedKey::Enter), false)?;
        anyhow::ensure!(shown(self).1 == PaneFocus::Llm, "Enter on the shown session's widget left the keys in {:?}", shown(self).1);

        self.hosts.host_connected.insert(FAR.to_string(), false);
        self.set_focus(PaneFocus::Repl);
        self.redraw()?;
        anyhow::ensure!(!self.widgets_text().contains("distant"), "a computer that is down is listed: {:?}", self.widgets_text());
        press(self, named(NamedKey::Escape), false)?;
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::NavTree, "Escape left the keys in {:?}", self.focus_prompts.focus());
        while sent.try_recv().is_ok() {}
        // What the next fixture finds: no far computer, and the drawer closed.
        self.conns.retain(|(host, _)| host != FAR);
        self.hosts.host_connected.remove(FAR);
        self.on_workspaces(FAR.to_string(), Vec::new());
        while self.layout_help.drawer().is_open() { toggle(self)?; }
        Ok(())
    }
}
