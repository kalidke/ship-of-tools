//! The overview and the panes it stands over, on the wiring of its own fixtures (`overview_wired`), most of them in a layout
//! that has an agent pane beside the preview: what the overview covers and what it never comes up over, whose keys are whose,
//! what the panes beneath it draw, what the page is told and when. A `State` exists only inside a native window; these run in
//! the window_minimized target's fixtures child (`ui/app/native_children.rs`).

use super::native_fixture_tests::{answer, Wired, A, B};
use super::overview_fixture_tests::{at, chord_of, navigations, unsized_calls, Views, OVERVIEW};
use super::*;
use crate::net::transport::{IncomingEvt, ProjectsPageReply, SharedProjectsReply};
use crate::ui::home::Event as HomeEvent;
use crate::ui::home_drive::recorder::{Call, Probe};
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::{page_chord, send_key};
use crate::ui::persist::settings::PresetMode;
use anyhow::ensure;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

const PRIMARY: Modifiers = Modifiers { ctrl: true, alt: false, shift: false, super_: false };

/// The keys were given to the page at some point.
fn given(probe: &Probe) -> bool {
    probe.calls().contains(&Call::FocusView)
}

/// The first view's calls, or none where no view was made.
fn probe_of(made: &Views) -> Option<Probe> {
    made.borrow().first().map(|m| m.probe.clone())
}

impl State {
    /// `overview_wired` in a layout with the navigation pane, the preview and the agent pane side by side: the laptop preset at
    /// half the text size, which the fixtures' small window has the columns for.
    pub(super) fn overview_wide(&mut self, body: impl FnOnce(&mut Self, &mut Wired, &Views) -> anyhow::Result<()>) -> anyhow::Result<()> {
        self.overview_wired(|s, w, made| {
            let (preset, scale) = (s.settings.preset, s.canvas.text_scale_mult());
            s.settings.preset = PresetMode::Laptop;
            s.apply_text_scale(0.5);
            s.projects_follow_shown_session();
            let laid = s.redraw().and_then(|()| {
                let (preview, llm) = (s.pane_rects.preview, s.pane_rects.llm);
                ensure!(preview.width > 0 && llm.width > 0 && preview.x + preview.width + 1 == llm.x, "no agent pane beside the preview: {preview:?} {llm:?}");
                ensure!(made.borrow().is_empty(), "the shown session's row made the overview's view");
                Ok(())
            });
            s.nav.select(0);
            let result = laid.and_then(|()| body(s, w, made));
            s.settings.preset = preset;
            s.apply_text_scale(scale);
            result
        })
    }

    /// One row of the chrome's text as the last frame drew it.
    fn chrome_row(&self, row: u16) -> String {
        let mut cells: Vec<(usize, String)> =
            self.canvas.chrome().project_lines(0.0, 0.0, 1.0, 1.0).into_iter().filter(|l| l.y == f32::from(row)).map(|l| (l.x as usize, l.text)).collect();
        cells.sort();
        let mut text = String::new();
        for (x, words) in cells {
            let have = text.chars().count();
            text.push_str(&" ".repeat(x.saturating_sub(have)));
            text.push_str(&words);
        }
        text
    }

    /// A press of a window key through the window's key path.
    fn overview_key(&mut self, event_loop: &ActiveEventLoop, key: NamedKey) {
        send_key(self, event_loop, Key::Named(key), PRIMARY, false);
    }

    /// The row's file open in edit mode, with `text` in the buffer.
    pub(super) fn overview_edit(&mut self, text: &str) {
        self.editor.arm_file("files:notes.txt".into());
        let _ = self.editor.open_file("files:notes.txt", true, text.into(), "v".into());
        self.rebuild_edit_preview();
    }

    /// The edit's text as the window shaped it.
    fn overview_edited(&self) -> String {
        self.editor.shaped().map(|s| s.buffer.lines.iter().map(|l| l.text().to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()
    }

    /// The overview never comes up over a pane that has the keys: with the focus on the agent pane, or on the preview with a file
    /// being edited in it, the panes stay and no page is given the keys, when the connection of the shown session's computer (the hub, or
    /// another) ends and comes back, which leaves the cursor on the session's row, and when the page's grant arrives with the cursor on a
    /// project's row. The keys back in the tree bring the overview up, without them.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_overview_never_comes_up_over_a_pane_that_has_the_keys(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        for (what, host, slug, focus) in [
            ("the hub's own session, the agent pane", A, "alpha", PaneFocus::Llm),
            ("another computer's session, the agent pane", B, "cobalt", PaneFocus::Llm),
            ("an edit in the preview", A, "alpha", PaneFocus::Preview),
        ] {
            self.overview_wide(|s, w, made| {
                s.switch_to_workspace(host.to_string(), Some(slug.into()), None, false);
                s.enter_mode(Mode::Projects);
                s.projects_follow_shown_session();
                if focus == PaneFocus::Preview {
                    s.overview_edit("one\ntwo");
                }
                s.set_focus(focus);
                s.redraw()?;
                ensure!(!s.overview_shown(), "{what}: the shown session's row showed the overview");
                let own = s.projects_cursor();
                let mut still = |s: &mut State, when: &str| -> anyhow::Result<()> {
                    s.redraw()?;
                    s.redraw()?;
                    ensure!(!s.overview_shown() && s.focus_prompts.focus() == focus, "{what}, {when}: the overview came up, the focus on {:?}", s.focus_prompts.focus());
                    ensure!(!probe_of(made).is_some_and(|p| given(&p)), "{what}, {when}: a page was given the keys");
                    ensure!(!s.chrome_row(0).contains("overview"), "{what}, {when}: the panes are titled {:?}", s.chrome_row(0));
                    Ok(())
                };
                s.projects_connection(w, host, false)?;
                ensure!(s.projects_cursor() == own, "{what}: the connection's end moved the cursor from {own} to {}", s.projects_cursor());
                still(s, "the connection down")?;
                s.projects_connection(w, host, true)?;
                still(s, "the connection back")?;
                s.editor.close();
                s.set_focus(PaneFocus::NavTree);
                s.overview_cursor("projects:t/delta")?;
                s.redraw()?;
                ensure!(s.overview_shown() && !probe_of(made).is_some_and(|p| given(&p)), "{what}: the keys back in the tree did not bring the overview up without them");
                Ok(())
            })?;
        }
        // the grant arriving while the person types to the agent, the cursor on a project's row
        self.overview_wide(|s, w, made| {
            s.overview = Default::default();
            s.overview_cursor("projects:t/delta")?;
            s.set_focus(PaneFocus::Llm);
            s.redraw()?;
            s.overview_told(w, A, ProjectsPageReply::Granted(OVERVIEW.to_string()))?;
            s.redraw()?;
            s.redraw()?;
            ensure!(!s.overview_shown() && !probe_of(made).is_some_and(|p| given(&p)), "the grant brought the overview up over the agent pane");
            // from the agent pane to the preview beside it, which stays, and to the tree, where the overview comes up
            s.overview_key(event_loop, NamedKey::ArrowLeft);
            s.redraw()?;
            ensure!(s.focus_prompts.focus() == PaneFocus::Preview && !s.overview_shown(), "the move to the preview put the overview over it: {:?}", s.focus_prompts.focus());
            s.overview_key(event_loop, NamedKey::ArrowLeft);
            s.redraw()?;
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && s.overview_shown(), "the tree's focus did not bring the overview up: {:?}", s.focus_prompts.focus());
            // the keys given to it are its own, in the frame that moves them and after
            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            s.redraw()?;
            ensure!(s.overview_shown() && s.overview_has_keys() && s.focus_prompts.focus() == PaneFocus::Preview, "the overview went when it was given the keys");
            Ok(())
        })
    }

    /// With the `Projects` row closed, a switch of session opens the way to the shown session's row as it does with it open, and
    /// the panes show. A sentence typed under the overview goes to no agent, and the row stays closed.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn with_the_projects_row_closed_a_switch_reaches_the_shown_session_and_a_sentence_no_agent(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            for slug in ["bravo", "alpha"] {
                s.switch_to_workspace(A.to_string(), Some(slug.into()), None, false);
                s.enter_mode(Mode::Projects);
            }
            let shut = |s: &mut State| -> anyhow::Result<()> {
                s.nav.select(0);
                ensure!(s.nav.collapse_selected() && s.nav.tree().rows().len() == 1, "the root did not close: {:?}", s.projects_rows());
                s.redraw()
            };
            shut(s)?;
            s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
            s.redraw()?;
            ensure!(s.projects_cursor() == "sessions:host-a:bravo-session" && !s.overview_shown(), "after a switch the cursor is on {}", s.projects_cursor());

            shut(s)?;
            s.agent_pane.restore_snapshot_target(A.to_string(), Some("bravo-session".into()));
            s.typing_burst.person_acted();
            s.held_press.to_program = 0;
            for c in "xyzzwvu".chars() {
                page_chord(s, event_loop, sot_webview::Chord { ctrl: false, alt: false, shift: false, super_: false, key: sot_webview::ChordKey::Char(c) });
                s.redraw()?;
            }
            ensure!(s.held_press.to_program == 0, "{} of the letters after the burst went to the agent", s.held_press.to_program);
            ensure!(s.projects_cursor() == "projects:" && s.nav.tree().rows().len() == 1, "after the sentence the cursor is on {}", s.projects_cursor());
            ensure!(s.overview_shown() && !probe_of(made).is_some_and(|p| given(&p)), "the overview went at the sentence, or was given the keys");
            Ok(())
        })
    }

    /// A window that starts in the mode says nothing of the overview until the hub has answered for its page, before its hello and
    /// between the ask and the answer: the words then are true of what the hub answered, each cause once, and they leave the line
    /// when the overview shows.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_window_that_starts_in_the_mode_says_nothing_until_the_hub_answers(&mut self) -> anyhow::Result<()> {
        for refused in [false, true] {
            self.overview_wired(|s, w, _made| {
                s.hosts.host_connected.remove(A);
                s.overview = Default::default();
                s.status.set("before".to_string());
                s.redraw()?;
                s.redraw()?;
                ensure!(s.status.text() == "before" && !s.overview_wanted(), "before the hub's hello the status says {:?}", s.status.text());
                s.projects_connection(w, A, true)?;
                s.redraw()?;
                ensure!(!s.status.text().contains("overview") && !s.overview_wanted(), "between the ask and its answer the status says {:?}", s.status.text());
                s.overview_told(w, A, ProjectsPageReply::Unsupported)?;
                s.redraw()?;
                ensure!(s.status.text().contains("older than this window"), "an older hub's answer: the status says {:?}", s.status.text());
                if refused {
                    s.overview_told(w, A, ProjectsPageReply::Refused("this install has no Projects page".into()))?;
                    s.redraw()?;
                    ensure!(s.status.text().contains("this install has no Projects page"), "the refusal's own cause was not said: {:?}", s.status.text());
                    s.status.set("later".to_string());
                    s.redraw()?;
                    ensure!(s.status.text() == "later", "the cause was said again: {:?}", s.status.text());
                } else {
                    s.overview_told(w, A, ProjectsPageReply::Granted(OVERVIEW.to_string()))?;
                    s.redraw()?;
                    ensure!(s.overview_shown() && !s.status.text().contains("overview"), "the overview shows and the status still says {:?}", s.status.text());
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// One frame does both: the frame that gives the page the keys or takes them back tells it so in its address and, at their
    /// leaving, reads the hub; the frame that shows the overview again tells it the row the cursor went to meanwhile; and a
    /// press on the window, which takes the keys between frames, tells the page itself.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_page_is_told_where_the_keys_are_in_the_frame_that_moves_them(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wired(|s, w, made| {
            s.redraw()?;
            s.overview_settle()?;
            let probe = made.borrow()[0].probe.clone();
            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            ensure!(probe.calls().ends_with(&[Call::FocusView, Call::Navigate(at("projects&keys"))]), "the frame that gave the keys: {:?}", probe.calls());
            let _ = Self::overview_reads(w);
            s.overview_key(event_loop, NamedKey::ArrowLeft);
            s.redraw()?;
            ensure!(probe.calls().ends_with(&[Call::FocusParent, Call::Navigate(at("projects"))]), "the frame that took the keys: {:?}", probe.calls());
            ensure!(Self::overview_reads(w) == [Some(7)], "the frame that took the keys did not read the hub");

            // a press on the window: the keys go at once, and the page is told at once, with no frame
            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            s.pointer.moved_to((1.0, 1.0));
            crate::ui::input::mouse::mouse_input(s, event_loop, winit::event::ElementState::Pressed, winit::event::MouseButton::Left);
            ensure!(navigations(&probe).last() == Some(&at("projects")), "the page still reads that it has the keys: {:?}", navigations(&probe));
            s.set_focus(PaneFocus::NavTree);
            s.redraw()?;

            // the home page over it, the cursor moved and settled there: the frame that shows the overview again tells the row
            s.home_event(HomeEvent::Toggle);
            s.overview_cursor("projects:t/ember")?;
            s.overview_settle()?;
            s.home_event(HomeEvent::Toggle);
            s.redraw()?;
            ensure!(s.overview_shown() && navigations(&probe).last() == Some(&at("project=ember")), "the frame that shows it again told {:?}", navigations(&probe).last());
            Ok(())
        })
    }

    /// The address says `keys` exactly while the page has them, whatever takes them: a move of the focus while the cursor is still
    /// settling, a switch of session that puts the panes in the overview's place, the home page over it, a box over it. The row it names
    /// is the one last given, since a row is given only at a settle; and the next show begins with an address that is true.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_address_says_keys_exactly_while_the_page_has_them(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            s.redraw()?;
            s.overview_settle()?;
            let probe = made.borrow()[0].probe.clone();
            let says = |s: &State, what: &str, keys: bool| -> anyhow::Result<()> {
                let last = navigations(&probe).last().cloned().unwrap_or_else(|| made.borrow()[0].url.clone());
                ensure!(s.overview_page.keys() == keys && last.ends_with("&keys") == keys, "{what}: the page has the keys: {}, its address {last}", s.overview_page.keys());
                ensure!(!keys || (s.overview_shown() && s.focus_prompts.focus() == PaneFocus::Preview), "{what}: the keys are in a page that does not show, or the focus is on {:?}", s.focus_prompts.focus());
                Ok(())
            };
            let give = |s: &mut State| -> anyhow::Result<()> {
                s.overview_key(event_loop, NamedKey::ArrowRight);
                s.redraw()?;
                says(s, "the window's key to the page", true)
            };
            says(s, "the tree's focus", false)?;
            // the keys taken while the cursor settles
            give(s)?;
            s.overview_cursor("projects:t/ember")?;
            s.overview_key(event_loop, NamedKey::ArrowLeft);
            s.redraw()?;
            ensure!(s.nav_cursor.is_settling(), "the cursor had settled, so nothing is tried");
            says(s, "the window's key back, the cursor settling", false)?;
            ensure!(navigations(&probe).last() == Some(&at("projects")), "a row was given before the settle: {:?}", navigations(&probe));
            s.overview_settle()?;
            ensure!(navigations(&probe).last() == Some(&at("project=ember")), "the settled row: {:?}", navigations(&probe));
            // a switch from the page: the panes take the overview's place, and typing goes to them
            give(s)?;
            s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
            s.redraw()?;
            ensure!(!s.overview_shown(), "the entered session's row kept the overview");
            says(s, "a switch from the page", false)?;
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            ensure!(s.overview_shown(), "Delta's row did not bring the overview back");
            says(s, "the first frame of the return", false)?;
            // the home page over it, told at the key: no frame is drawn while it shows
            give(s)?;
            s.home_event(HomeEvent::Toggle);
            says(s, "the home page over it", false)?;
            s.home_event(HomeEvent::Toggle);
            s.redraw()?;
            says(s, "the home page gone", true)?;
            // the help box over it, and gone
            s.layout_help.start_peek(s.help_context(), std::time::Instant::now());
            s.redraw()?;
            ensure!(!s.overview_shown(), "the help box did not hide the overview");
            says(s, "the help box over it", false)?;
            let _ = s.layout_help.expire_peek(|| std::time::Instant::now() + std::time::Duration::from_secs(60));
            s.redraw()?;
            says(s, "the help box gone", true)
        })
    }

    /// What the overview's view tells of a person's click into its page, heard as the frame hears it.
    pub(super) fn click_into_the_overview(&mut self, made: &Views) {
        made.borrow()[0].events.push(sot_webview::Event::TookKeys);
        let _ = self.drain_overview_view();
    }

    /// A left press on the first cell of the navigation pane, through the window's own handler.
    pub(super) fn press_the_tree(&mut self, event_loop: &ActiveEventLoop) {
        let nav = self.pane_rects.nav;
        self.pointer.moved_to((self.canvas.origin_x() + (f32::from(nav.x) + 0.5) * self.canvas.cell_w(), self.canvas.origin_y() + (f32::from(nav.y) + 0.5) * self.canvas.cell_h()));
        for state in [winit::event::ElementState::Pressed, winit::event::ElementState::Released] {
            crate::ui::input::mouse::mouse_input(self, event_loop, state, winit::event::MouseButton::Left);
        }
    }

    /// A click into the overview's page, which gave it the keys by itself: the focus and the record of the keys are the overview's at
    /// once and its address says so, it stays up and is not given the keys again; a second click changes nothing; a press on
    /// the window gives the keys back, the focus with them to the pane the click took it from, and the address says that. A
    /// click that came before the press is heard before it, and one told by a view that no longer shows moves nothing.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_click_into_the_overview_gives_it_the_keys_and_the_address_says_so(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            s.redraw()?;
            s.overview_settle()?;
            let probe = made.borrow()[0].probe.clone();
            for click in 1..=2 {
                s.click_into_the_overview(made);
                ensure!(s.focus_prompts.focus() == PaneFocus::Preview && s.overview_page.keys(), "after click {click} the focus is on {:?}", s.focus_prompts.focus());
                ensure!(navigations(&probe) == [at("projects&keys")], "after click {click} the page was told {:?}", navigations(&probe));
                s.redraw()?;
                ensure!(s.overview_shown() && s.overview_has_keys() && s.help_context().web_page, "after click {click} the overview is not up with the keys");
            }
            ensure!(!given(&probe), "the page, which took the keys itself, was given them: {:?}", probe.calls());
            ensure!(s.wheel_pane() == PaneFocus::NavTree, "the wheel over the window scrolls {:?}, not the pane the click left", s.wheel_pane());
            s.press_the_tree(event_loop);
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && !s.overview_page.keys(), "a press on the tree left the focus on {:?}", s.focus_prompts.focus());
            ensure!(navigations(&probe).last() == Some(&at("projects")) && probe.calls().contains(&Call::FocusParent), "the press was not told: {:?}", probe.calls());
            s.redraw()?;
            ensure!(s.overview_shown() && !given(&probe), "after the press the overview is not up without the keys: {:?}", probe.calls());

            // the click and the press before one frame
            made.borrow()[0].events.push(sot_webview::Event::TookKeys);
            s.press_the_tree(event_loop);
            s.redraw()?;
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && !s.overview_page.keys(), "a click heard after the press that followed it: {:?}", s.focus_prompts.focus());

            // the panes show: a late word of the hidden view moves nothing
            s.projects_follow_shown_session();
            s.redraw()?;
            s.click_into_the_overview(made);
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && !s.overview_page.keys(), "a view that does not show moved the focus to {:?}", s.focus_prompts.focus());
            Ok(())
        })
    }

    /// The mode left with the keys in the overview (a command does it, or the page's own go-to): the window has the keys again before
    /// the view hides, and an entry with the focus in the tree shows the page without them, so the next arrow key is the tree's.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_mode_left_with_the_keys_in_the_overview_gives_them_back(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        for by in ["the window's key", "a click"] {
            self.overview_wired(|s, _w, made| {
                s.redraw()?;
                s.overview_settle()?;
                let probe = made.borrow()[0].probe.clone();
                if by == "a click" {
                    s.click_into_the_overview(made);
                } else {
                    s.overview_key(event_loop, NamedKey::ArrowRight);
                }
                s.redraw()?;
                ensure!(s.overview_page.keys(), "{by} did not give the overview the keys");
                let before = probe.calls().len();
                s.enter_mode(Mode::Files);
                s.redraw()?;
                let left = unsized_calls(&probe.calls()[before..]);
                ensure!(left == [Call::FocusParent, Call::Hide, Call::Navigate(at("projects"))], "{by}, then the mode left: {left:?}");
                s.set_focus(PaneFocus::NavTree);
                let before = probe.calls().len();
                s.enter_mode(Mode::Projects);
                s.redraw()?;
                s.redraw()?;
                let entered = probe.calls()[before..].to_vec();
                ensure!(s.overview_shown() && !entered.contains(&Call::FocusView) && !s.overview_page.keys(), "{by}, then the mode entered: {entered:?}");
                let was = s.projects_cursor();
                send_key(s, event_loop, Key::Named(NamedKey::ArrowDown), Modifiers::default(), false);
                ensure!(s.projects_cursor() != was, "the arrow key moved no cursor from {was}");
                Ok(())
            })?;
        }
        Ok(())
    }

    /// With the focus in the tree the overview shows on every row but the shown session's own as the cursor walks them all, down and
    /// up, and is never given the keys.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_overview_shows_while_the_cursor_walks_the_tree(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            for id in ["projects:t/delta", "projects:t/delta#subprojects", "projects:others", "projects:sandbox", "projects:sandbox/host-a", "projects:sandbox/host-b"] {
                s.overview_cursor(id)?;
                let _ = s.try_expand_projects_row();
            }
            s.nav.select(0);
            let count = s.nav.tree().rows().len();
            let mut own = 0;
            for step in 0..2 * count {
                s.redraw()?;
                let on_own = s.projects_cursor() == "sessions:host-a:alpha-session";
                own += usize::from(on_own);
                ensure!(s.overview_shown() != on_own, "step {step}, on {}: the overview shows: {}", s.projects_cursor(), s.overview_shown());
                ensure!(s.focus_prompts.focus() == PaneFocus::NavTree && !probe_of(made).is_some_and(|p| given(&p)), "step {step}: the walk gave the page the keys");
                let key = if step < count { NamedKey::ArrowDown } else { NamedKey::ArrowUp };
                send_key(s, event_loop, Key::Named(key), Modifiers::default(), false);
            }
            ensure!(count >= 12 && own == 2, "the walk crossed {count} rows and the shown session's {own} times");
            Ok(())
        })
    }

    /// Over the overview, as over a page of the preview's, the hidden preview's message goes to the status line and no box hides
    /// the page; and no row of the tree is drawn out over it, so a long name ends at the pane's edge with its mark.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn over_the_overview_the_previews_message_goes_to_the_status_line_and_no_row_spills(&mut self) -> anyhow::Result<()> {
        self.overview_wide(|s, w, _made| {
            let mut long = answer(8);
            long.nodes.get_mut("delta").expect("delta").name = "Calibration of the long instrument ".repeat(6);
            s.projects_told(w, A, SharedProjectsReply::Tree(long))?;
            s.redraw()?;
            s.set_focus(PaneFocus::Preview);
            s.redraw()?;
            ensure!(s.overview_shown() && s.overview_has_keys(), "the overview has not the keys");
            s.preview_notice.show("the figure could not be drawn".into(), std::time::Instant::now());
            s.redraw()?;
            ensure!(s.overview_shown() && s.overview_has_keys(), "the hidden preview's message took the overview away");
            ensure!(s.status.text() == "the figure could not be drawn", "the message is not on the status line: {:?}", s.status.text());
            s.set_focus(PaneFocus::NavTree);
            s.redraw()?;
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            ensure!(s.nav_spill.segments().is_empty(), "the cursor's row is drawn out under the page");
            // The name is read whole under the status, above the tree, so the row is the last line that begins with it.
            let row = (0..40).rev().map(|y| s.chrome_row(y)).find(|r| r.contains("Calibration")).unwrap_or_default();
            let inside: String = row.chars().take((s.pane_rects.nav.x + s.pane_rects.nav.width) as usize).collect();
            ensure!(inside.trim_end().ends_with('\u{2026}'), "the long name ends with no mark: {inside:?}");
            // on the shown session's row the panes show, and the message has its box again
            s.projects_follow_shown_session();
            s.preview_notice.show("another".into(), std::time::Instant::now());
            s.redraw()?;
            ensure!(s.preview_notice.text() == Some("another"), "with the panes showing the message left its box");
            Ok(())
        })
    }

    /// With a file open in edit mode in the hidden preview, Escape from the page gives the keys back to the tree; with the
    /// keys taken from the page by a press on the window, a key typed there reaches neither the hidden edit nor the hidden agent.
    /// The edit is there as it was on the shown session's row.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn under_the_overview_no_key_reaches_the_hidden_edit_or_the_hidden_agent(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            s.overview_edit("one\ntwo");
            s.redraw()?;
            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            ensure!(s.overview_shown() && s.overview_has_keys(), "the overview has not the keys");
            let escape = chord_of(made, sot_webview::ChordKey::Escape).ok_or_else(|| anyhow::anyhow!("the view was not given Escape"))?;
            made.borrow()[0].events.push(sot_webview::Event::Chord(escape));
            let _ = s.drain_overview_view();
            s.run_page_chords(event_loop);
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree, "Escape left the keys in {:?}", s.focus_prompts.focus());

            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            // a press on the window's frame, and presses in the overview's own pane where the page has not drawn yet
            let (preview, llm) = (s.pane_rects.preview, s.pane_rects.llm);
            let cell = |s: &State, x: u16, y: u16| (s.canvas.origin_x() + (f32::from(x) + 0.5) * s.canvas.cell_w(), s.canvas.origin_y() + (f32::from(y) + 0.5) * s.canvas.cell_h());
            for (what, (x, y)) in [("the frame", (1, 0)), ("the preview's cells", (preview.x + 2, preview.y + 2)), ("the agent pane's cells", (llm.x + 2, llm.y + 2))] {
                let at_px = cell(s, x, y);
                s.pointer.moved_to(at_px);
                for state in [winit::event::ElementState::Pressed, winit::event::ElementState::Released] {
                    crate::ui::input::mouse::mouse_input(s, event_loop, state, winit::event::MouseButton::Left);
                }
                s.typing_burst.person_acted();
                s.held_press.to_program = 0;
                for key in [Key::Character("X".into()), Key::Named(NamedKey::Backspace), Key::Named(NamedKey::Enter)] {
                    send_key(s, event_loop, key, Modifiers::default(), false);
                }
                ensure!(s.overview_edited().starts_with("one"), "a press on {what}, then keys: the hidden file holds {:?}", s.overview_edited());
                ensure!(s.held_press.to_program == 0, "a press on {what}, then keys: {} reached the hidden agent", s.held_press.to_program);
                s.redraw()?;
                ensure!(s.overview_shown() && s.overview_has_keys(), "a press on {what} took the overview away: {:?}", s.focus_prompts.focus());
            }
            // a sentence typed there was meant for the page: it goes to no agent, and the overview stays
            s.agent_pane.restore_snapshot_target(A.to_string(), Some("alpha-session".into()));
            s.typing_burst.person_acted();
            for c in ["w", "x", "y", "z"] {
                send_key(s, event_loop, Key::Character(c.into()), Modifiers::default(), false);
            }
            s.redraw()?;
            let held = s.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held, not sent")).unwrap_or_default();
            ensure!(held.is_empty() && s.overview_shown() && s.overview_has_keys(), "the sentence: {held:?}, the focus on {:?}", s.focus_prompts.focus());
            ensure!(s.overview_edited().starts_with("one"), "the sentence reached the hidden file: {:?}", s.overview_edited());
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            // Escape typed on the window is the same key
            send_key(s, event_loop, Key::Named(NamedKey::Escape), Modifiers::default(), false);
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree, "Escape on the window left the keys in {:?}", s.focus_prompts.focus());
            s.projects_follow_shown_session();
            s.redraw()?;
            ensure!(s.preview_shows().edit && s.overview_edited().starts_with("one\ntwo"), "the edit is not as it was: {:?}", s.overview_edited());
            Ok(())
        })
    }

    /// Until the page draws, the overview's pane is blank: a frame's pixels inside its rectangle are one color, with a text file
    /// in the preview and words in the agent pane beneath it; on the shown session's row both are drawn.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn until_the_page_draws_the_overviews_pane_is_blank(&mut self) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, _made| {
            s.preview_source.install("text/plain".into(), b"alpha beta gamma\ndelta\n".to_vec(), Some("files:notes.txt".into()), None, None);
            s.render_preview_source("text/plain", b"alpha beta gamma\ndelta\n");
            // keys typed to a session that is still attaching are counted in the agent pane's own overlay
            s.agent_pane.restore_snapshot_target(A.to_string(), Some("alpha-session".into()));
            s.send_pane_input(b"x");
            let dir = std::env::temp_dir().join(format!("overview-blank-{}", std::process::id()));
            std::fs::create_dir_all(&dir)?;
            let shot = |s: &mut State, name: &str| -> anyhow::Result<[usize; 2]> {
                let path = dir.join(name);
                s.capture.request_selfie(path.clone());
                s.redraw()?;
                let picture = image::open(&path)?.to_rgba8();
                let colors = |cells: ratatui::layout::Rect| {
                    let (cw, ch) = (s.canvas.cell_w(), s.canvas.cell_h());
                    let (x0, y0) = (s.canvas.origin_x() + f32::from(cells.x) * cw, s.canvas.origin_y() + f32::from(cells.y) * ch);
                    let (x1, y1) = (x0 + f32::from(cells.width) * cw, y0 + f32::from(cells.height) * ch);
                    let mut seen = std::collections::HashSet::new();
                    for (x, y, p) in picture.enumerate_pixels() {
                        let (x, y) = (x as f32, y as f32);
                        if x >= x0 + 1.0 && x < x1 - 1.0 && y >= y0 + 1.0 && y < y1 - 1.0 {
                            seen.insert(p.0);
                        }
                    }
                    seen.len()
                };
                Ok([colors(s.pane_rects.preview), colors(s.pane_rects.llm)])
            };
            s.projects_follow_shown_session();
            let panes = shot(s, "panes.png")?;
            ensure!(!s.overview_shown() && panes.iter().all(|&n| n > 1), "the panes drew nothing to hide: {panes:?} colors");
            s.overview_cursor("projects:t/delta")?;
            let covered = shot(s, "overview.png")?;
            ensure!(s.overview_shown() && covered == [1, 1], "under the overview the panes were drawn: {covered:?} colors");
            // A page that comes meanwhile has its formulas, in the text and in a cell, drawn for the uncover and none of it shown.
            let page = b"in text $c$\n\n| a |\n|---|\n| $c$ |\n";
            s.preview_source.install("text/markdown".into(), page.to_vec(), Some("files:notes.md".into()), None, None);
            s.render_preview_source("text/markdown", page);
            let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="6ex" height="2ex" viewBox="0 0 6 2" style="vertical-align: 0ex;"><rect width="6" height="2" fill="#ffffff"/></svg>"##;
            s.on_math_rendered("c".into(), svg.to_vec(), 8.0, false);
            let begun = std::time::Instant::now();
            while s.md_media.math(&("c".into(), false)).is_none_or(|formula| formula.rasterised.is_none()) {
                ensure!(begun.elapsed() < std::time::Duration::from_secs(20), "under the overview the page's formula was not drawn");
                s.redraw()?;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let covered = shot(s, "formula.png")?;
            std::fs::remove_dir_all(&dir)?;
            ensure!(s.overview_shown() && covered == [1, 1], "under the overview the page's formulas were drawn: {covered:?} colors");
            Ok(())
        })
    }

    /// A return to the mode tells the page the cursor's row and the keys' own place: left with the keys in the
    /// page and entered with the keys in the tree, it is not told that it has them; entered on another row, it is told that row.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_return_to_the_mode_tells_the_page_the_address_that_is_true(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wired(|s, _w, made| {
            s.redraw()?;
            s.overview_settle()?;
            let probe = made.borrow()[0].probe.clone();
            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            s.redraw()?;
            ensure!(navigations(&probe).last() == Some(&at("projects&keys")), "the keys were not told: {:?}", navigations(&probe));
            s.enter_mode(Mode::Files);
            s.redraw()?;
            s.set_focus(PaneFocus::NavTree);
            let sent = navigations(&probe).len();
            s.enter_mode(Mode::Projects);
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            s.overview_settle()?;
            s.overview_settle()?;
            ensure!(navigations(&probe)[sent..] == [at("project=delta")], "the return told {:?}", &navigations(&probe)[sent..]);
            Ok(())
        })
    }

    /// Every switch of session made in the mode keeps it, whatever made the switch and whatever mode the entered session was left in
    /// (here Files): the cursor is on the entered session's row and its panes show. A switch made in another mode restores the
    /// entered session's own mode, as before, which is never this one.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_switch_of_session_in_the_mode_keeps_it(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        type Switch = fn(&mut State, &ActiveEventLoop) -> anyhow::Result<()>;
        fn go_to(s: &mut State, target: Option<String>) -> anyhow::Result<()> {
            let evt = sot_protocol::FeCommandEvt { v: 1, cmd: "goto_workspace".into(), args: serde_json::json!({ "workspace": "bravo" }), target, target_serial: None };
            s.on_event(A.to_string(), sot_protocol::op::FE_COMMAND.to_string(), serde_json::to_value(&evt)?);
            Ok(())
        }
        let table: [(&str, Switch); 7] = [
            ("Enter on its row", |s, l| {
                s.overview_cursor("sessions:host-a:bravo-session")?;
                send_key(s, l, Key::Named(NamedKey::Enter), Modifiers::default(), false);
                Ok(())
            }),
            ("the page's go-to", |s, _| go_to(s, Some(crate::net::identity::self_comm_handle()))),
            ("a session's own request", |s, _| go_to(s, None)),
            ("the strip's next-session key", |s, l| {
                send_key(s, l, Key::Named(NamedKey::ArrowRight), Modifiers { shift: true, ..Modifiers::default() }, false);
                Ok(())
            }),
            ("the strip's previous-session key", |s, l| {
                send_key(s, l, Key::Named(NamedKey::ArrowLeft), Modifiers { shift: true, ..Modifiers::default() }, false);
                Ok(())
            }),
            ("the strip's end key", |s, l| {
                // the shown session stands at one end of its computer's block, so one of the two moves
                let was = s.selected.workspace_id().clone();
                for key in [NamedKey::ArrowRight, NamedKey::ArrowLeft] {
                    if *s.selected.workspace_id() != was {
                        break;
                    }
                    send_key(s, l, Key::Named(key), Modifiers { ctrl: true, alt: true, ..Modifiers::default() }, false);
                }
                Ok(())
            }),
            ("the shown session's end", |s, _| {
                s.on_workspaces(A.to_string(), vec![crate::ui::nav::ws_info("bravo", "bravo-session")]);
                Ok(())
            }),
        ];
        for (what, switch) in table {
            self.overview_wired(|s, _w, _made| {
                // every session is left in Files, then alpha is shown in the mode with the cursor on its row
                s.enter_mode(Mode::Files);
                for (host, slug) in [(A, "bravo"), (B, "cobalt"), (B, "alpha"), (A, "alpha")] {
                    s.switch_to_workspace(host.to_string(), Some(slug.into()), None, false);
                    s.enter_mode(Mode::Files);
                }
                s.enter_mode(Mode::Projects);
                s.projects_follow_shown_session();
                s.redraw()?;
                let was = (s.selected.host().clone(), s.selected.workspace_id().clone());
                switch(s, event_loop)?;
                s.redraw()?;
                ensure!((s.selected.host().clone(), s.selected.workspace_id().clone()) != was, "{what} switched to no session");
                ensure!(s.nav.mode() == Mode::Projects, "{what} left the mode for {:?}", s.nav.mode());
                let on = s.nav.tree().rows().get(s.nav.tree().selected()).is_some_and(|r| s.is_shown_session(&r.node));
                ensure!(on && !s.overview_shown(), "{what}: the cursor is on {}, the shown session {:?}", s.projects_cursor(), s.selected.workspace_id());
                Ok(())
            })?;
        }
        self.overview_wired(|s, _w, _made| {
            for (mode, own) in [(Mode::Projects, Mode::Files), (Mode::Modules, Mode::Modules)] {
                s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
                s.enter_mode(mode);
                s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
                s.enter_mode(Mode::Files);
                s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
                ensure!(s.nav.mode() == own, "a switch from Files came to a session left in {mode:?} in {:?}", s.nav.mode());
            }
            Ok(())
        })
    }

    /// In a layout with the agent pane beside the preview, the overview's view fills both and the divider between them, and the
    /// window draws them as one pane: one title, `overview`, and no divider; no pane's rectangle changes. The shown
    /// session's row shows the two panes with their own titles and the divider.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_overview_fills_the_preview_and_the_agent_pane_as_one(&mut self) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            let (preview, llm) = (s.pane_rects.preview, s.pane_rects.llm);
            let divides = |s: &State| {
                let (x, y) = (f32::from(llm.x - 1) * 10.0, f32::from(preview.y + 2) * 10.0);
                s.canvas.chrome().project_border_quads(0.0, 0.0, 10.0, 10.0, 1.0).iter().any(|q| q.x > x && q.x < x + 10.0 && q.y >= y && q.y < y + 10.0)
            };
            s.projects_follow_shown_session();
            s.redraw()?;
            ensure!(divides(s) && !s.chrome_row(0).contains("overview"), "the shown session's panes: {:?}", s.chrome_row(0));
            s.overview_cursor("projects:t/delta")?;
            s.redraw()?;
            let title = s.chrome_row(0);
            ensure!(title.matches("overview").count() == 1 && !title.contains("preview"), "the one pane's title: {title:?}");
            ensure!(!divides(s), "a divider is drawn through the overview");
            ensure!((s.pane_rects.preview, s.pane_rects.llm) == (preview, llm), "a pane changed its rectangle");
            let bounds = made.borrow()[0].probe.calls().into_iter().filter_map(|c| if let Call::SetBounds(b) = c { Some(b) } else { None }).last().unwrap_or(made.borrow()[0].bounds);
            let (cw, ox) = (s.canvas.cell_w(), s.canvas.origin_x());
            let (left, right) = (ox + f32::from(preview.x) * cw, ox + f32::from(llm.x + llm.width) * cw);
            ensure!(
                (bounds.x as f32 - left).abs() <= 1.0 && ((bounds.x as f32 + bounds.width as f32) - right).abs() <= 1.0,
                "the view stands at {bounds:?}, not from {left} to {right}"
            );
            Ok(())
        })
    }

    /// The overview's keys as the preview's page has them: a press on the window takes them back, and they stay with the window
    /// until the focus moves; the window regaining the system's focus gives them to the page where it had them, and not where
    /// a press had taken them.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_press_takes_the_overviews_keys_and_the_windows_focus_gives_them_back(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wired(|s, _w, made| {
            s.redraw()?;
            let probe = made.borrow()[0].probe.clone();
            let times = |call: Call| probe.calls().iter().filter(|c| **c == call).count();
            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            ensure!(times(Call::FocusView) == 1, "the overview was not given the keys: {:?}", probe.calls());
            crate::ui::app::window_focused(s);
            ensure!(times(Call::FocusView) == 2, "the window's focus back did not give the page its keys: {:?}", probe.calls());
            let taken = times(Call::FocusParent);
            s.pointer.moved_to((1.0, 1.0));
            crate::ui::input::mouse::mouse_input(s, event_loop, winit::event::ElementState::Pressed, winit::event::MouseButton::Left);
            ensure!(times(Call::FocusParent) == taken + 1, "a press on the window did not take the keys back: {:?}", probe.calls());
            s.redraw()?;
            crate::ui::app::window_focused(s);
            ensure!(times(Call::FocusView) == 2, "the keys went back to the page after a press had taken them: {:?}", probe.calls());
            Ok(())
        })
    }

    /// `Primary+p` as a press, or a held key's repeat of it.
    fn toggle_key(&mut self, event_loop: &ActiveEventLoop, repeat: bool) -> anyhow::Result<()> {
        send_key(self, event_loop, Key::Character("p".into()), PRIMARY, repeat);
        self.redraw()
    }

    /// `Primary+p` goes into Projects mode and out of it again, from the tree, the agent pane, a drawer and the overview with the
    /// keys: in, the keys are the tree's; out, the shown session is in the mode it was in, a session shown meanwhile in its own,
    /// and the keys are in the pane that had them where it is still shown, else in the tree. Held, it acts once, and it reaches
    /// no program, no draft and no question's prompt.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn primary_p_goes_into_the_projects_mode_and_out_of_it_from_every_pane(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            let is = |s: &State, what: &str, mode: Mode, focus: PaneFocus| -> anyhow::Result<()> {
                let now = (s.nav.mode(), s.focus_prompts.focus());
                ensure!(now == (mode, focus), "{what}: {now:?}, not {:?}", (mode, focus));
                ensure!(s.overview_shown() == (mode == Mode::Projects), "{what}: the overview shows: {}", s.overview_shown());
                Ok(())
            };
            s.enter_mode(Mode::Modules);
            let to_program = s.held_press.to_program;
            for pane in [PaneFocus::NavTree, PaneFocus::Llm, PaneFocus::Preview] {
                s.set_focus(pane);
                s.redraw()?;
                s.toggle_key(event_loop, false)?;
                is(s, "in", Mode::Projects, PaneFocus::NavTree)?;
                s.toggle_key(event_loop, true)?;
                is(s, "in, the key held", Mode::Projects, PaneFocus::NavTree)?;
                s.toggle_key(event_loop, false)?;
                is(s, "out", Mode::Modules, pane)?;
                s.toggle_key(event_loop, true)?;
                is(s, "out, the key held", Mode::Modules, pane)?;
            }
            // from the page, which tells the chord to the window
            s.set_focus(PaneFocus::Llm);
            s.toggle_key(event_loop, false)?;
            s.overview_key(event_loop, NamedKey::ArrowRight);
            s.redraw()?;
            ensure!(s.overview_has_keys(), "the overview has not the keys");
            let chord = made.borrow()[0].chords.iter().find(|c| c.key == sot_webview::ChordKey::Char('p') && c.ctrl && !c.shift).copied();
            page_chord(s, event_loop, chord.ok_or_else(|| anyhow::anyhow!("the page keeps the chord"))?);
            s.redraw()?;
            is(s, "out, from the page", Mode::Modules, PaneFocus::Llm)?;
            // a session shown in the mode comes back in its own mode, and the one left in the mode it had
            s.toggle_key(event_loop, false)?;
            s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
            s.redraw()?;
            s.toggle_key(event_loop, false)?;
            is(s, "out, over another session", Mode::Files, PaneFocus::Llm)?;
            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
            is(s, "the session left in the mode", Mode::Modules, PaneFocus::Llm)?;
            // another mode's key leaves as before, and the chord enters again
            s.toggle_key(event_loop, false)?;
            send_key(s, event_loop, Key::Character("s".into()), Modifiers::default(), false);
            s.redraw()?;
            is(s, "another mode's key", Mode::Sessions, PaneFocus::NavTree)?;
            s.toggle_key(event_loop, false)?;
            s.toggle_key(event_loop, false)?;
            is(s, "in and out after it", Mode::Sessions, PaneFocus::NavTree)?;
            // a drawer, and one closed or changed in the mode
            for (closed, back) in [(None, PaneFocus::Repl), (Some(DrawerContent::Repl), PaneFocus::NavTree), (Some(DrawerContent::Chat), PaneFocus::NavTree)] {
                let _ = s.layout_help.show_drawer(DrawerContent::Repl);
                s.set_focus(PaneFocus::Repl);
                s.toggle_key(event_loop, false)?;
                is(s, "in, from the drawer", Mode::Projects, PaneFocus::NavTree)?;
                if let Some(tenant) = closed {
                    let _ = s.layout_help.toggle_drawer(tenant, PaneFocus::NavTree);
                }
                s.toggle_key(event_loop, false)?;
                is(s, "out, to the drawer", Mode::Sessions, back)?;
                ensure!(s.repl_model.input().is_empty(), "the chord typed {:?}", s.repl_model.input());
            }
            let _ = s.layout_help.toggle_drawer(DrawerContent::Chat, PaneFocus::NavTree);
            // a pane the layout no longer shows
            s.set_focus(PaneFocus::Llm);
            s.toggle_key(event_loop, false)?;
            let wide = |s: &mut State| s.layout_help.layout_action(Some(Action::ToggleWidePreview), &help::Context::default(), PaneFocus::NavTree, Default::default());
            let _ = wide(s);
            s.redraw()?;
            s.toggle_key(event_loop, false)?;
            is(s, "out, the agent pane not shown", Mode::Sessions, PaneFocus::NavTree)?;
            let _ = wide(s);
            // a question keeps its own keys, and one left standing takes the keys back
            let _ = s.focus_prompts.open_delete("files:a.txt".into(), "a.txt".into());
            s.set_focus(PaneFocus::Llm);
            s.toggle_key(event_loop, false)?;
            is(s, "a question under the tree", Mode::Sessions, PaneFocus::NavTree)?;
            ensure!(s.focus_prompts.prompt().is_some(), "the question went unanswered");
            s.toggle_key(event_loop, false)?;
            is(s, "at the question", Mode::Sessions, PaneFocus::NavTree)?;
            ensure!(s.focus_prompts.prompt().is_none(), "another key than its own did not answer the question");
            ensure!(s.held_press.to_program == to_program, "a program was sent the chord");
            Ok(())
        })
    }

    /// A sentence typed in the tree reaches the agent in sight, on the shown session's row, and none under the overview; its first letters, which are
    /// the tree's mode keys, change nothing of the way out of the mode either way: `Primary+p` then leaves to the mode the shown session was in and to the pane that had the keys.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn a_sentence_typed_in_the_tree_leaves_the_way_out_of_the_mode_as_it_was(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, _made| {
            let table = [("more", Mode::Files), ("hello", Mode::Files), ("some", Mode::Modules), ("mpxy", Mode::Files)];
            for ((words, mode), covered) in table.into_iter().flat_map(|row| [(row, false), (row, true)]) {
                s.enter_mode(mode);
                s.set_focus(PaneFocus::Preview);
                s.toggle_key(event_loop, false)?;
                if covered { s.overview_cursor("projects:t/delta")? } else { s.projects_follow_shown_session() }
                s.redraw()?;
                s.agent_pane.restore_snapshot_target(A.to_string(), Some("alpha".into()));
                s.typing_burst.person_acted();
                for c in words.chars() {
                    send_key(s, event_loop, Key::Character(c.to_string().into()), Modifiers::default(), false);
                }
                let pane = if covered { PaneFocus::NavTree } else { PaneFocus::Llm };
                ensure!((s.nav.mode(), s.focus_prompts.focus()) == (Mode::Projects, pane), "{words:?}, covered {covered}: the keys are in {:?} in {:?}", s.focus_prompts.focus(), s.nav.mode());
                s.set_focus(PaneFocus::NavTree);
                s.toggle_key(event_loop, false)?;
                let out = (s.nav.mode(), s.focus_prompts.focus());
                ensure!(out == (mode, PaneFocus::Preview), "after {words:?} the key left to {out:?}, not to {mode:?} and the preview");
            }
            Ok(())
        })
    }

    /// A session first shown from Projects mode has a preview, as one first shown elsewhere has: its Files tree is read beneath the
    /// mode and the row it opens on, its README or else its folder, is previewed once; its Files mode then opens on that row and
    /// asks for no other.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_session_first_shown_from_projects_mode_previews_its_folder(&mut self) -> anyhow::Result<()> {
        fn asked(w: &mut Wired) -> (Vec<Option<String>>, Vec<String>) {
            let (mut roots, mut previews) = (Vec::new(), Vec::new());
            for request in State::projects_requests(&mut w.sent[0]) {
                match request {
                    OutgoingReq::TreeRoot { workspace_id, .. } => roots.push(workspace_id),
                    OutgoingReq::PreviewGet { node_id, .. } => previews.push(node_id),
                    _ => {}
                }
            }
            (roots, previews)
        }
        let file = |id: &str, label: &str| sot_protocol::TreeNode { id: id.into(), label: label.into(), kind: "file".into(), has_children: false, badges: Vec::new(), payload: Default::default() };
        self.overview_wide(|s, w, _made| {
            for (slug, files, want) in [("with-readme", vec!["a.txt", "README.md"], "files:README.md"), ("without", vec!["a.txt"], "files:")] {
                let listed = ["alpha", "bravo", slug].map(|slug| crate::ui::nav::ws_info(slug, &format!("{slug}-session"))).to_vec();
                s.on_workspaces(A.to_string(), listed);
                let _ = asked(w);
                s.switch_to_workspace(A.to_string(), Some(slug.into()), None, false);
                s.overview_settle()?;
                let sent = asked(w);
                ensure!(sent == (vec![Some(slug.to_string())], vec![]), "{slug}: its first show asked {sent:?}");
                let children = files.iter().map(|name| file(&format!("files:{name}"), name)).collect();
                w.tell(A, IncomingEvt::TreeRoot { workspace_id: Some(slug.into()), root: file("files:", slug), children })?;
                s.drain_events();
                s.overview_settle()?;
                let sent = asked(w);
                ensure!(s.nav.mode() == Mode::Projects && sent == (vec![], vec![want.to_string()]), "{slug}: its files' reply asked {sent:?}");
                s.overview_cursor("projects:t/delta")?;
                s.overview_settle()?;
                s.enter_mode(Mode::Files);
                s.overview_settle()?;
                ensure!(s.projects_cursor() == want, "{slug}: Files mode opened on {}", s.projects_cursor());
                let sent = asked(w);
                ensure!(sent.1.is_empty(), "{slug}: a row of the mode or Files mode asked for {sent:?}");
                s.enter_mode(Mode::Projects);
            }
            Ok(())
        })
    }

    /// The session strip's text lines: those the chrome draws beneath its grid.
    fn strip_words(&mut self) -> anyhow::Result<Vec<String>> {
        let (lines, ..) = self.project_chrome()?;
        let foot = self.canvas.origin_y() + f32::from(self.canvas.chrome().rows()) * self.canvas.cell_h();
        // The active name is lifted a little into the air above the band.
        Ok(lines.into_iter().filter(|l| l.y > foot - self.canvas.cell_h() * 0.75).map(|l| l.text).collect())
    }

    /// Projects mode has no session strip: its rows are the panes', a click in the last of them lands in the pane there, and each
    /// way out of the mode brings the strip back with its scroll. An agent pane under the overview is not drawn, so its terminal
    /// keeps its size over an in and an out; one that is drawn takes the pane's new height.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_projects_mode_gives_the_session_strips_rows_to_the_panes(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, _made| {
            s.enter_mode(Mode::Files);
            for focus in [PaneFocus::Llm, PaneFocus::NavTree] {
                s.set_focus(focus);
                s.redraw()?;
                s.redraw()?;
                let at_rest = |s: &mut State| -> anyhow::Result<_> { Ok((s.canvas.grid_size()?, s.pane_rects.nav, s.pane_rects.llm, s.agent_pane.size(), s.strip_words()?, s.strip_motion.scroll_or(-1.0))) };
                let before = at_rest(s)?;
                ensure!(before.4.iter().any(|w| w.contains("alpha")) && before.3 == Some((before.2.width, before.2.height)), "outside the mode: {before:?}");
                let ways: [(&str, fn(&mut State, &ActiveEventLoop)); 4] = [
                    ("the key", |s, el| send_key(s, el, Key::Character("p".into()), PRIMARY, false)),
                    ("another mode's key", |s, el| send_key(s, el, Key::Character("f".into()), Modifiers::default(), false)),
                    ("a command", |s, _| s.enter_mode(Mode::Files)),
                    ("a file shown", |s, _| s.force_files_mode()),
                ];
                for (way, leave) in ways {
                    s.set_focus(focus);
                    s.toggle_key(event_loop, false)?;
                    let held = strip_reserved(s);
                    ensure!(held > 0 && s.canvas.grid_size()?.height == before.0.height + held, "in: the grid has {:?} rows, {held} more than {:?}", s.canvas.grid_size()?, before.0);
                    ensure!(s.pane_rects.nav.height == before.1.height + held && s.pane_rects.llm.height == before.2.height + held, "in: the panes did not take the rows: {:?}", s.pane_rects);
                    ensure!(s.strip_words()?.is_empty(), "in: the strip is drawn: {:?}", s.strip_words()?);
                    ensure!(s.overview_shown() && s.agent_pane.size() == before.3, "in: the covered terminal was given {:?}, not {:?}", s.agent_pane.size(), before.3);
                    // the last row, which was the border's: a click there is the overview's
                    let last = s.pane_rects.llm.y + s.pane_rects.llm.height - 1;
                    ensure!(last >= before.2.y + before.2.height, "the last row was a pane's before");
                    s.pointer.moved_to((
                        s.canvas.origin_x() + (f32::from(s.pane_rects.llm.x) + 2.5) * s.canvas.cell_w(),
                        s.canvas.origin_y() + (f32::from(last) + 0.5) * s.canvas.cell_h(),
                    ));
                    ensure!(s.press_overview() && s.focus_prompts.focus() == PaneFocus::Preview, "a click in the last row reached no pane: {:?}", s.focus_prompts.focus());
                    s.set_focus(PaneFocus::NavTree);
                    s.redraw()?;
                    leave(s, event_loop);
                    s.set_focus(focus);
                    s.redraw()?;
                    let after = at_rest(s)?;
                    ensure!(after == before, "out by {way}: {after:?}, not {before:?}");
                }
            }
            // on the shown session's row the panes are drawn, and the terminal is the pane's size
            s.enter_mode(Mode::Projects);
            s.projects_follow_shown_session();
            s.set_focus(PaneFocus::Llm);
            s.redraw()?;
            ensure!(!s.overview_shown() && s.agent_pane.size() == Some((s.pane_rects.llm.width, s.pane_rects.llm.height)), "drawn in the mode: {:?} in {:?}", s.agent_pane.size(), s.pane_rects.llm);
            Ok(())
        })
    }
}

/// The rows the session strip's band takes from the grid at the window's text size.
fn strip_reserved(s: &State) -> u16 {
    crate::ui::chrome::strip_reserved_rows(s.canvas.cell_h(), s.canvas.origin_y())
}
