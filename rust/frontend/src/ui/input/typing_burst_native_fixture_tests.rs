//! The fast-typing redirect on the window's real `State`: keys go in through the window's own key path (`page_chord`, which
//! runs `prepare_keyboard_input` and `route_key` as `keyboard_input` does), so the wiring is what is tested. A `State`
//! exists only inside a native window; these run in the window_minimized target's fixtures child
//! (`ui/app/native_children.rs`).

use super::*;
use crate::ui::input::keypress::page_chord;
use crate::ui::nav::Mode;
use sot_webview::{Arrow, Chord, ChordKey};

const HUB: &str = crate::ui::home_drive::native_fixture::HUB;

fn chord(key: ChordKey) -> Chord { Chord { ctrl: false, alt: false, shift: false, super_: false, key } }

impl State {
    fn type_keys(&mut self, event_loop: &ActiveEventLoop, keys: &str) {
        for c in keys.chars() { page_chord(self, event_loop, chord(ChordKey::Char(c))); }
    }

    /// A hub with two listed sessions, the Sessions pane open with its cursor on the second row, the shown session named
    /// `slug` (its screen not yet attached, so typed keys are held), and the keys in the pane `focus`.
    fn burst_fixture(&mut self, slug: &str, focus: PaneFocus) -> Result<()> {
        let _ = self.pane_web_fixture(true);
        self.enter_mode(Mode::Sessions);
        self.nav.select_clamped(1);
        anyhow::ensure!(self.nav.tree().selected() == 1, "the fixture has no second row");
        self.agent_pane.restore_snapshot_target(HUB.to_string(), Some(slug.into()));
        self.set_focus(focus);
        self.typing_burst.person_acted();
        Ok(())
    }

    /// The held entries of the shown session, which the pane's overlay counts.
    fn held_overlay(&mut self) -> String {
        self.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held, not sent")).unwrap_or_default()
    }

    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn four_keys_in_a_pane_that_takes_no_text_go_to_the_agent_pane(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        // The nav pane: `m` is the first key and changes the mode, `f` is the fourth and would change it again.
        self.burst_fixture("burst-nav", PaneFocus::NavTree)?;
        self.type_keys(event_loop, "mxyf");
        anyhow::ensure!(self.nav.mode() == Mode::Sessions && self.nav.tree().selected() == 1,
            "the mode and its cursor row were not put back, or the fourth key ran its binding: {:?}", self.nav.mode());
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Llm, "the focus did not move to the agent pane");
        let held = self.held_overlay();
        anyhow::ensure!(held.starts_with("held, not sent (4 keys)"), "one held entry per key, said: {held:?}");
        // The preview pane.
        self.burst_fixture("burst-preview", PaneFocus::Preview)?;
        self.type_keys(event_loop, "qwxz");
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Llm && self.held_overlay().starts_with("held, not sent (4 keys)"),
            "four keys in the preview pane did not reach the agent pane");
        // A page in the preview, the nav pane focused.
        self.burst_fixture("burst-page", PaneFocus::NavTree)?;
        let _ = self.pane_page_shown()?;
        self.set_focus(PaneFocus::NavTree);
        self.enter_mode(Mode::Sessions);
        self.agent_pane.restore_snapshot_target(HUB.to_string(), Some("burst-page".into()));
        self.typing_burst.person_acted();
        self.type_keys(event_loop, "mxyz");
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Llm && self.nav.mode() == Mode::Sessions,
            "a page in the preview kept the burst from the nav pane");
        Ok(())
    }

    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn four_keys_that_are_not_a_sentence_run_their_bindings(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let stays = |s: &Self, what: &str| -> Result<()> {
            anyhow::ensure!(s.focus_prompts.focus() != PaneFocus::Llm, "{what} moved the focus to the agent pane");
            Ok(())
        };
        // Four bound keys: the mode keys.
        self.burst_fixture("bound", PaneFocus::NavTree)?;
        self.type_keys(event_loop, "fmsh");
        stays(self, "four bound keys")?;
        anyhow::ensure!(self.nav.mode() == Mode::Hosts, "the last mode key did not run");
        // Four of one key.
        self.burst_fixture("alike", PaneFocus::Preview)?;
        self.type_keys(event_loop, "xxxx");
        stays(self, "four of one key")?;
        // An arrow between the keys.
        self.burst_fixture("arrow", PaneFocus::NavTree)?;
        self.type_keys(event_loop, "xyz");
        page_chord(self, event_loop, chord(ChordKey::Arrow(Arrow::Down)));
        self.type_keys(event_loop, "w");
        stays(self, "an arrow between the keys")?;
        // A mouse press between the keys.
        self.burst_fixture("press", PaneFocus::NavTree)?;
        self.type_keys(event_loop, "xyz");
        crate::ui::input::mouse::mouse_input(self, event_loop, ElementState::Pressed, MouseButton::Left);
        self.set_focus(PaneFocus::NavTree);
        self.type_keys(event_loop, "w");
        stays(self, "a mouse press between the keys")?;
        // A row switch between the keys.
        self.burst_fixture("before", PaneFocus::NavTree)?;
        self.type_keys(event_loop, "xyz");
        self.agent_pane.restore_snapshot_target(HUB.to_string(), Some("after".into()));
        self.type_keys(event_loop, "w");
        stays(self, "a switch of the shown session between the keys")?;
        // More than a second from the first to the fourth.
        self.burst_fixture("slow", PaneFocus::NavTree)?;
        self.type_keys(event_loop, "xy");
        std::thread::sleep(std::time::Duration::from_millis(1100));
        self.type_keys(event_loop, "zw");
        stays(self, "four keys over more than a second")?;
        // In a pane that takes text: the Julia drawer.
        self.burst_fixture("text", PaneFocus::Repl)?;
        self.type_keys(event_loop, "mxyf");
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Repl, "a pane that takes text lost the focus");
        // With no session shown.
        self.burst_fixture("none", PaneFocus::NavTree)?;
        self.agent_pane.restore_snapshot_target(HUB.to_string(), None);
        self.type_keys(event_loop, "mxyz");
        stays(self, "four keys with no session shown")?;
        anyhow::ensure!(self.nav.mode() == Mode::Modules, "with no session shown the keys did not run");
        Ok(())
    }
}
