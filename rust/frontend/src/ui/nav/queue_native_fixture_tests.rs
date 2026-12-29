//! The Queue's key on the window's real `State`, on the wiring of the overview's fixtures (`overview_wide`), whose view it is:
//! what each press tells the page, what closing puts back, what else closes it, and what the key says where the page cannot
//! show. A `State` exists only inside a native window; these run in the window_minimized target's fixtures child
//! (`ui/app/native_children.rs`).

use super::native_fixture_tests::{answer, A, B};
use super::overview_fixture_tests::{at, navigations};
use super::*;
use crate::net::transport::{ProjectsPageReply, SharedProjectsReply};
use crate::ui::control::FeCommand;
use crate::ui::home_drive::recorder::Call;
use crate::ui::input::keybindings::Modifiers;
use crate::ui::input::keypress::{page_chord, send_key};
use crate::ui::preview::web_drive::PaneView;
use anyhow::ensure;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

const CTRL: Modifiers = Modifiers { ctrl: true, alt: false, shift: false, super_: false };

/// What Help's own chord is held with.
const HELP: Modifiers = Modifiers { ctrl: !cfg!(target_os = "macos"), alt: false, shift: true, super_: cfg!(target_os = "macos") };

/// The fragment of the shown session's questions, `alpha`'s, which the fixtures list under this id.
const ALPHAS: &str = "queue=ws-alpha-0000&keys";

impl State {
    /// A press, or a held key's repeat, of the Queue's key, and the frame after it.
    fn press_queue(&mut self, event_loop: &ActiveEventLoop, repeat: bool) -> anyhow::Result<()> {
        send_key(self, event_loop, Key::Character("q".into()), CTRL, repeat);
        self.redraw()
    }

    /// A press on what the open Queue leaves of the window: a border, then the strip of sessions beneath the panes.
    fn press_beside_the_queue(&mut self, event_loop: &ActiveEventLoop) {
        for at in [(1.0, 1.0), (self.gpu.config().width as f32 / 2.0, self.gpu.config().height as f32 - 2.0)] {
            self.pointer.moved_to(at);
            for state in [winit::event::ElementState::Pressed, winit::event::ElementState::Released] {
                crate::ui::input::mouse::mouse_input(self, event_loop, state, winit::event::MouseButton::Left);
            }
        }
    }

    /// What closing the Queue has to put back.
    fn queue_beneath(&self) -> (Mode, PaneFocus, RowDrawer, bool, Option<(u16, u16)>, bool) {
        (self.nav.mode(), self.focus_prompts.focus(), self.layout_help.row_drawer(), self.layout_help.maximized(), self.agent_pane.size(), self.overview_shown())
    }

    /// `tenant`'s drawer, open with the keys in it, at its own height or at full height.
    fn drawer_beneath(&mut self, tenant: DrawerContent, full: bool) {
        let preset = self.settings.resolve_preset(self.monitor_aspect).clone();
        // the Widgets go along at a switch, so they are closed first
        let _ = self.layout_help.close_widgets(&preset);
        let _ = self.layout_help.enter_row_drawer(RowDrawer::default(), PaneFocus::NavTree, &preset, false);
        for _ in 0..if full { 2 } else { 1 } {
            let _ = self.layout_help.cycle_drawer(tenant, PaneFocus::Repl, &preset);
        }
        self.set_focus(PaneFocus::Repl);
    }

    /// `queue_beneath`, the cells of the panes as the last frame laid them out and the size of the Terminal drawer's shell.
    fn stands(&self) -> String {
        let (rects, shell) = (self.pane_rects, self.term_drawer.screen().map(|s| s.size()));
        format!("{:?}, the panes {:?}, the shell {shell:?}", self.queue_beneath(), [rects.nav, rects.preview, rects.llm, rects.repl])
    }

    /// With any drawer open, at its own height or at full height, and the keys in it or in the agent pane, in Files, Sessions
    /// and Projects mode: the open Queue has the whole window, the rectangle of every session's widgets, the navigation pane and the drawer
    /// are out of sight, and no terminal is sized nor the preview's or the agent pane's cells changed. Closed, all of it is as it was. It
    /// opens so in a layout with no preview pane too.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_queue_has_its_whole_place_over_any_drawer(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        for mode in [Mode::Files, Mode::Sessions, Mode::Projects] {
            self.overview_wide(|s, _w, made| {
                s.enter_mode(mode);
                if mode == Mode::Projects {
                    s.projects_follow_shown_session();
                }
                // the page's rectangle in the window, given as it is shown again
                let bounds = || made.borrow()[0].probe.calls().into_iter().rev().find(|c| matches!(c, Call::SetBounds(_)));
                s.drawer_beneath(DrawerContent::Widgets, true);
                s.redraw()?;
                let window = s.pane_rects.repl;
                let _ = s.layout_help.close_widgets(&s.settings.resolve_preset(s.monitor_aspect).clone());
                s.set_focus(PaneFocus::Llm);
                s.redraw()?;
                s.press_queue(event_loop, false)?;
                let whole = s.overview_cells();
                let (w, h) = (s.canvas.cell_w(), s.canvas.cell_h());
                let px = ScreenRect { x: s.canvas.origin_x() + f32::from(whole.0.x) * w, y: s.canvas.origin_y() + f32::from(whole.0.y) * h, w: f32::from(whole.0.width) * w, h: f32::from(whole.0.height) * h };
                let view = crate::ui::preview::web_drive::pane_rect(px).map(Call::SetBounds);
                ensure!(whole == (window, true) && window.width > s.pane_rects.llm.width, "{mode:?} mode, no drawer: the Queue has {whole:?}, and every session's widgets {window:?}");
                let _ = s.close_queue();
                for tenant in [DrawerContent::Repl, DrawerContent::Terminal, DrawerContent::Monitor, DrawerContent::Chat, DrawerContent::Widgets] {
                    for (full, keys) in [(false, PaneFocus::Repl), (false, PaneFocus::Llm), (true, PaneFocus::Repl), (true, PaneFocus::Llm)] {
                        // every session's widgets stand only while they have the keys
                        if tenant == DrawerContent::Widgets && full && keys != PaneFocus::Repl { continue; }
                        let what = format!("{mode:?} mode, {tenant:?}, full {full}, the keys in {keys:?}");
                        s.drawer_beneath(tenant, full);
                        s.set_focus(keys);
                        s.redraw()?;
                        s.redraw()?;
                        let (stood, beneath, panes) = (s.stands(), s.queue_beneath(), s.pane_rects);
                        ensure!(beneath.2 == RowDrawer { content: tenant, full } && panes.repl.height > 0, "{what}: setup gave {stood}");
                        let shell = s.term_drawer.screen().map(|t| t.size());
                        for press in ["the first press", "the second press"] {
                            s.press_queue(event_loop, false)?;
                            ensure!(s.overview_shown() && s.overview_cells() == whole && bounds() == view, "{what}, {press}: the Queue has {:?} and its page {:?}, not {whole:?} and {view:?}", s.overview_cells(), bounds());
                            ensure!((s.pane_rects.repl.area(), s.pane_rects.nav.area()) == (0, 0), "{what}, {press}: a drawer or the navigation pane is drawn");
                            ensure!((s.agent_pane.size(), s.term_drawer.screen().map(|t| t.size())) == (beneath.4, shell), "{what}, {press}: a terminal was sized");
                            ensure!((s.pane_rects.preview, s.pane_rects.llm) == (panes.preview, panes.llm), "{what}, {press}: the panes beneath are {:?} and {:?}", s.pane_rects.preview, s.pane_rects.llm);
                        }
                        s.press_queue(event_loop, false)?;
                        ensure!(!s.overview.queue_open() && s.stands() == stood, "{what}: closing left {}, not {stood}", s.stands());
                    }
                }
                let _ = s.layout_help.close_widgets(&s.settings.resolve_preset(s.monitor_aspect).clone());
                let _ = s.layout_help.enter_row_drawer(RowDrawer::default(), PaneFocus::NavTree, &s.settings.resolve_preset(s.monitor_aspect).clone(), false);
                s.set_focus(PaneFocus::NavTree);
                s.redraw()
            })?;
        }
        self.overview_wide(|s, _w, _made| {
            let saved = (s.settings.ultrawide.clone(), s.settings.laptop.clone(), s.settings.portrait.clone());
            for preset in [&mut s.settings.ultrawide, &mut s.settings.laptop, &mut s.settings.portrait] {
                preset.columns.retain(|c| c.slot != crate::ui::persist::settings::Slot::Preview);
            }
            s.enter_mode(Mode::Files);
            s.set_focus(PaneFocus::Llm);
            let looked = s.redraw().and_then(|()| {
                let (stood, agent) = (s.stands(), s.pane_rects.llm);
                s.press_queue(event_loop, false)?;
                let (cells, covers) = s.overview_cells();
                ensure!(s.overview_shown() && covers && cells.width > agent.width && s.pane_rects.nav.area() == 0, "with no preview pane the Queue has {cells:?}: {:?}", s.status.text());
                s.press_queue(event_loop, false)?;
                s.press_queue(event_loop, false)?;
                ensure!(!s.overview.queue_open() && s.stands() == stood, "with no preview pane closing left {}, not {stood}", s.stands());
                Ok(())
            });
            (s.settings.ultrawide, s.settings.laptop, s.settings.portrait) = saved;
            looked
        })
    }

    /// Whatever ends the Queue, the drawer beneath it is as it was: its own key shows it, at the height it stood at and no step
    /// further, another drawer's key keeps that height, Help opened over it gives it back, and so do the end of its page and a
    /// window made smaller meanwhile. Each session keeps its own: left by a go-to from the Queue, or by a switch beneath it, a
    /// drawer comes back as it was; and a switch to a session with a drawer at full height leaves the Queue open and whole.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_drawer_beneath_the_queue_is_back_as_it_was(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        type Drawer = (DrawerContent, bool, PaneFocus);
        self.overview_wide(|s, w, made| {
            let primary = Modifiers { ctrl: !cfg!(target_os = "macos"), super_: cfg!(target_os = "macos"), ..Modifiers::default() };
            let press = |s: &mut State, key: Key, m: Modifiers| -> anyhow::Result<()> {
                send_key(s, event_loop, key, m, false);
                s.redraw()
            };
            let shows = |s: &State| -> Drawer {
                let full = s.layout_help.full_shown(s.settings.resolve_preset(s.monitor_aspect), s.focus_prompts.focus());
                (s.layout_help.drawer(), full, s.focus_prompts.focus())
            };
            let expect = |s: &State, what: &str, open: bool, drawer: Drawer| -> anyhow::Result<()> {
                ensure!((s.overview.queue_open(), shows(s)) == (open, drawer), "{what}: the Queue open {}, the drawer {:?}, not {drawer:?}", s.overview.queue_open(), shows(s));
                Ok(())
            };
            s.enter_mode(Mode::Files);
            for full in [false, true] {
                for (tenant, key, what) in [(DrawerContent::Chat, "k", "its own key"), (DrawerContent::Repl, "j", "another drawer's key")] {
                    s.drawer_beneath(DrawerContent::Chat, full);
                    s.redraw()?;
                    s.press_queue(event_loop, false)?;
                    press(s, Key::Character(key.into()), primary)?;
                    expect(s, &format!("{what}, full {full}"), false, (tenant, full, PaneFocus::Repl))?;
                }
                s.drawer_beneath(DrawerContent::Chat, full);
                s.redraw()?;
                s.press_queue(event_loop, false)?;
                press(s, Key::Named(NamedKey::F1), Modifiers::default())?;
                expect(s, "Help's drawer", false, (DrawerContent::Help, false, PaneFocus::Repl))?;
                press(s, Key::Named(NamedKey::Escape), Modifiers::default())?;
                expect(s, "Help closed", false, (DrawerContent::Chat, full, PaneFocus::Repl))?;
                // Help's own drawer is out of sight too: its key shows it, about the Queue
                press(s, Key::Named(NamedKey::F1), Modifiers::default())?;
                s.press_queue(event_loop, false)?;
                press(s, Key::Named(NamedKey::F1), Modifiers::default())?;
                expect(s, "Help over a Queue over Help", false, (DrawerContent::Help, false, PaneFocus::Repl))?;
                ensure!(s.layout_help.help().context().title() == "Queue", "Help is about {}", s.layout_help.help().context().title());
                press(s, Key::Named(NamedKey::Escape), Modifiers::default())?;
                expect(s, "that Help closed", false, (DrawerContent::Chat, full, PaneFocus::Repl))?;

                // its page's end, and a window with fewer cells meanwhile
                s.press_queue(event_loop, false)?;
                let last = made.borrow().len() - 1;
                made.borrow()[last].events.push(sot_webview::Event::Gone("the engine ended".into()));
                s.redraw()?;
                expect(s, "its page's end", false, (DrawerContent::Chat, full, PaneFocus::Repl))?;
                s.press_queue(event_loop, false)?;
                let (size, before) = (s.window.inner_size(), s.overview_cells());
                s.canvas.resize(s.gpu.queue(), size.width * 4 / 5, size.height * 3 / 5);
                let smaller = s.redraw().and_then(|()| {
                    let now = s.overview_cells();
                    ensure!(now.1 && now.0.width < before.0.width && now.0.height < before.0.height && s.pane_rects.repl.height == 0, "a smaller window: the Queue has {now:?}, and had {before:?}");
                    let _ = s.close_queue();
                    s.redraw()?;
                    expect(s, "closed in a smaller window", false, (DrawerContent::Chat, full, PaneFocus::Repl))?;
                    ensure!(s.agent_pane.size() == Some((s.pane_rects.llm.width, s.pane_rects.llm.height)), "the agent's terminal has {:?} in {:?}", s.agent_pane.size(), s.pane_rects.llm);
                    Ok(())
                });
                s.canvas.resize(s.gpu.queue(), size.width, size.height);
                smaller?;
                // the hub's daemon started again
                s.press_queue(event_loop, false)?;
                s.overview_told(w, A, ProjectsPageReply::Granted("http://127.0.0.1:4/other".to_string()))?;
                s.redraw()?;
                ensure!(s.overview.queue_open() && s.overview_cells() == before, "a new address: the Queue open {}, at {:?}", s.overview.queue_open(), s.overview_cells());
                s.overview_told(w, A, ProjectsPageReply::Granted(super::overview_fixture_tests::OVERVIEW.to_string()))?;
                let _ = s.close_queue();
                s.redraw()?;
                expect(s, "after a new address", false, (DrawerContent::Chat, full, PaneFocus::Repl))?;

                // a go-to from the Queue, to a session with a drawer of its own, and back by another
                let go = |s: &mut State, slug: &str| {
                    s.dispatch_fe_command(Some(&A.to_string()), FeCommand::Workspace { slug: Some(slug.into()) });
                    s.redraw()
                };
                go(s, "bravo")?;
                s.drawer_beneath(DrawerContent::Monitor, !full);
                s.redraw()?;
                for (slug, drawer) in [("alpha", (DrawerContent::Chat, full, PaneFocus::Repl)), ("bravo", (DrawerContent::Monitor, !full, PaneFocus::Repl)), ("alpha", (DrawerContent::Chat, full, PaneFocus::Repl))] {
                    s.press_queue(event_loop, false)?;
                    go(s, slug)?;
                    expect(s, &format!("a go-to {slug}"), false, drawer)?;
                }
                // switches beneath the open Queue: another program's, and the person's own from a pane the drawer covers
                s.press_queue(event_loop, false)?;
                s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
                s.redraw()?;
                ensure!(s.overview.queue_open() && s.overview_cells() == before, "a switch beneath it: the Queue open {}, at {:?}", s.overview.queue_open(), s.overview_cells());
                let _ = s.close_queue();
                s.redraw()?;
                expect(s, "after a switch beneath it", false, (DrawerContent::Monitor, !full, PaneFocus::Repl))?;
                s.press_queue(event_loop, false)?;
                s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);
                let _ = s.close_queue();
                s.redraw()?;
                expect(s, "the session left beneath it", false, (DrawerContent::Chat, full, PaneFocus::Repl))?;
                s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
                s.set_focus(PaneFocus::NavTree);
                s.redraw()?;
                s.press_queue(event_loop, false)?;
                s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, true);
                s.redraw()?;
                ensure!(s.overview.queue_open() && s.overview_page.keys() && s.overview_cells() == before, "the person's switch beneath it: the Queue open {}, with the keys {}", s.overview.queue_open(), s.overview_page.keys());
                let _ = s.close_queue();
                s.redraw()?;
                expect(s, "after it", false, (DrawerContent::Chat, full, if full { PaneFocus::Repl } else { PaneFocus::NavTree }))?;
            }
            for slug in ["bravo", "alpha"] {
                s.switch_to_workspace(A.to_string(), Some(slug.into()), None, false);
                let _ = s.layout_help.enter_row_drawer(RowDrawer::default(), PaneFocus::NavTree, &s.settings.resolve_preset(s.monitor_aspect).clone(), false);
            }
            // the Widgets' key over the Queue: at their close the pane that had the keys before the Queue has them again
            s.set_focus(PaneFocus::Llm);
            s.redraw()?;
            s.press_queue(event_loop, false)?;
            for (drawer, wall) in [((DrawerContent::Widgets, false, PaneFocus::Repl), false), ((DrawerContent::Widgets, false, PaneFocus::Repl), true), ((DrawerContent::Closed, false, PaneFocus::Llm), false)] {
                press(s, Key::Character("w".into()), primary)?;
                expect(s, "the Widgets' key", false, drawer)?;
                ensure!(s.layout_help.wall() == wall, "the Widgets' key over the Queue: every session's {}, not {wall}", s.layout_help.wall());
            }
            s.set_focus(PaneFocus::NavTree);
            s.redraw()
        })
    }

    /// From every pane, in Files mode and in Projects mode: the first press shows the page with the keys and the shown session's
    /// questions, on the address the view is built on, so the page loads once; the second every session's, the third closes it, with the mode, the keys' pane, the drawer and its height, and
    /// the agent's terminal as they were; a held key acts once, and no program is handed the key.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_queues_key_shows_one_sessions_questions_then_every_sessions_then_closes(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        type Place = (&'static str, fn(&mut State));
        let places: [Place; 11] = [
            ("the tree", |s| s.set_focus(PaneFocus::NavTree)),
            ("the agent pane", |s| s.set_focus(PaneFocus::Llm)),
            ("the agent pane, maximized", |s| {
                s.set_focus(PaneFocus::Llm);
                let _ = s.layout_help.layout_action(Some(Action::MaximizePane), &help::Context::default(), PaneFocus::Llm, Default::default());
            }),
            ("the preview", |s| s.set_focus(PaneFocus::Preview)),
            ("the editor", |s| {
                s.overview_edit("one\ntwo");
                s.set_focus(PaneFocus::Preview);
            }),
            ("the Julia drawer", |s| s.drawer_beneath(DrawerContent::Repl, false)),
            ("the Julia drawer at full height", |s| s.drawer_beneath(DrawerContent::Repl, true)),
            ("the Monitor drawer", |s| s.drawer_beneath(DrawerContent::Monitor, false)),
            ("the Chat drawer at full height", |s| s.drawer_beneath(DrawerContent::Chat, true)),
            ("the Terminal drawer", |s| s.drawer_beneath(DrawerContent::Terminal, false)),
            ("the Help drawer", |s| {
                s.set_focus(PaneFocus::NavTree);
                s.open_help_drawer(help::Context::default());
            }),
        ];
        for mode in [Mode::Files, Mode::Projects] {
            for (what, place) in places {
                let what = format!("{what}, {mode:?} mode");
                self.overview_wide(|s, _w, made| {
                    s.enter_mode(mode);
                    if mode == Mode::Projects {
                        s.projects_follow_shown_session();
                    }
                    place(s);
                    s.redraw()?;
                    let (beneath, edited, to_program) = (s.queue_beneath(), s.editor.is_editing(), s.held_press.to_program);
                    ensure!(!beneath.5, "{what}: the overview showed before the key");

                    s.press_queue(event_loop, false)?;
                    let (built, probe) = made.borrow().first().map(|m| (m.url.clone(), m.probe.clone())).ok_or_else(|| anyhow::anyhow!("{what}: the first press made no view"))?;
                    let shows = |s: &State, press: &str, fragment: &str| -> anyhow::Result<()> {
                        ensure!(s.overview_shown() && s.overview_page.keys() && s.help_context().title() == "Queue", "{what}, {press}: shown {}, with the keys {}, titled {}", s.overview_shown(), s.overview_page.keys(), s.help_context().title());
                        ensure!(navigations(&probe).last().unwrap_or(&built) == &at(fragment), "{what}, {press}: built on {built}, the page was told {:?}", navigations(&probe));
                        ensure!(s.agent_pane.size() == beneath.4, "{what}, {press}: the agent's terminal was sized {:?}", s.agent_pane.size());
                        Ok(())
                    };
                    shows(s, "the first press", ALPHAS)?;
                    s.press_queue(event_loop, true)?;
                    shows(s, "a repeat of it", ALPHAS)?;
                    ensure!(navigations(&probe).is_empty(), "{what}: the page was sent on from the address it was built on: {:?}", navigations(&probe));
                    s.press_queue(event_loop, false)?;
                    shows(s, "the second press", "queue&keys")?;
                    s.press_queue(event_loop, false)?;
                    s.redraw()?;
                    ensure!(s.queue_beneath() == beneath, "{what}: closing left {:?}, not {beneath:?}", s.queue_beneath());
                    ensure!(s.editor.is_editing() == edited && !s.overview_page.keys(), "{what}: closing left the page the keys, or ended the edit");
                    ensure!(s.held_press.to_program == to_program, "{what}: a program was handed the key");
                    s.editor.close();
                    let _ = s.layout_help.enter_row_drawer(RowDrawer::default(), PaneFocus::NavTree, &s.settings.resolve_preset(s.monitor_aspect).clone(), false);
                    if s.layout_help.maximized() {
                        let _ = s.layout_help.layout_action(Some(Action::RestoreLayout), &help::Context { restore: true, ..help::Context::default() }, PaneFocus::NavTree, Default::default());
                    }
                    s.set_focus(PaneFocus::NavTree);
                    Ok(())
                })?;
            }
        }
        // built under a box that hides it, the page is told in the same frame that it has not the keys, and that it has once the box is gone
        self.overview_wide(|s, _w, made| {
            s.enter_mode(Mode::Files);
            s.queue_key();
            s.layout_help.start_peek(s.help_context(), std::time::Instant::now());
            s.redraw()?;
            let probe = made.borrow().first().map(|m| m.probe.clone()).ok_or_else(|| anyhow::anyhow!("under a box: no view was made"))?;
            ensure!(!s.overview_shown() && navigations(&probe) == [at("queue=ws-alpha-0000")], "under a box: shown {}, the page was told {:?}", s.overview_shown(), navigations(&probe));
            let _ = s.layout_help.expire_peek(|| std::time::Instant::now() + std::time::Duration::from_secs(60));
            s.redraw()?;
            ensure!(s.overview_page.keys() && navigations(&probe).last() == Some(&at(ALPHAS)), "the box gone: with the keys {}, the page was told {:?}", s.overview_page.keys(), navigations(&probe));
            // the box has the Queue's own width, however narrow the preview beneath it: it does not go to the drawer, which would close the Queue
            let laptop = s.settings.laptop.clone();
            for column in &mut s.settings.laptop.columns {
                column.width = if column.slot == crate::ui::persist::settings::Slot::Preview { 0.1 } else { 0.45 };
            }
            s.redraw()?;
            s.layout_help.start_peek(s.help_context(), std::time::Instant::now());
            let drawn = s.redraw();
            let (preview, boxed) = (s.pane_rects.preview.width, s.layout_help.peek().is_some());
            s.settings.laptop = laptop;
            drawn?;
            ensure!(boxed && s.overview.queue_open(), "over a preview {preview} cells wide the actions box went to the drawer, the Queue open: {}", s.overview.queue_open());
            Ok(())
        })
    }

    /// The Queue over the overview, which had the keys or not: closing tells the page the cursor's row again at once, the cursor
    /// settled or not, and the keys are the overview's where they were. Left hidden on the Queue by another mode, the page is told the
    /// row in the frame that shows it. The key comes from the page too, and another session's select moves no cursor.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_queue_over_the_overview_gives_it_back_its_row(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            s.redraw()?;
            s.overview_settle()?;
            let probe = made.borrow()[0].probe.clone();
            let last = || navigations(&probe).last().cloned();
            let index = made.borrow()[0].chords.iter().position(|c| c.key == sot_webview::ChordKey::Char('q') && c.ctrl && !c.shift);
            let chord = made.borrow()[0].chords[index.ok_or_else(|| anyhow::anyhow!("the page keeps the Queue's key"))?];
            for keys in [false, true] {
                s.set_focus(if keys { PaneFocus::Preview } else { PaneFocus::NavTree });
                s.redraw()?;
                ensure!(s.overview_page.keys() == keys, "the overview's keys: {}", s.overview_page.keys());
                s.press_queue(event_loop, false)?;
                ensure!(last() == Some(at(ALPHAS)), "over the overview: {:?}", last());
                let was = s.projects_cursor();
                s.projects_select("delta", false);
                ensure!(s.projects_cursor() == was, "a select moved the cursor under the Queue");
                for _ in 0..2 {
                    page_chord(s, event_loop, chord);
                    s.redraw()?;
                }
                let row = if keys { "projects&keys" } else { "projects" };
                ensure!(last() == Some(at(row)) && s.overview_shown() && s.overview_page.keys() == keys, "closed over the overview: {:?}, its keys {}", last(), s.overview_page.keys());
            }
            // over an overview that has the focus and whose keys a press on the tree took, the key gives them to the page
            s.set_focus(PaneFocus::Preview);
            s.redraw()?;
            s.press_the_tree(event_loop);
            s.redraw()?;
            ensure!(!s.overview_page.keys() && s.focus_prompts.focus() == PaneFocus::Preview, "the press on the tree: the focus on {:?}", s.focus_prompts.focus());
            s.press_queue(event_loop, false)?;
            ensure!(s.overview_page.keys(), "the key did not give the page the keys");
            let _ = s.close_queue();
            // over an overview a click took the keys to, a press on the window goes back to no pane
            s.set_focus(PaneFocus::NavTree);
            s.redraw()?;
            s.click_into_the_overview(made);
            s.press_queue(event_loop, false)?;
            s.press_beside_the_queue(event_loop);
            ensure!(s.overview.queue_open() && s.focus_prompts.focus() == PaneFocus::Preview, "a press beside the Queue closed it: the focus on {:?}", s.focus_prompts.focus());
            let _ = s.close_queue();
            s.set_focus(PaneFocus::NavTree);
            s.overview_cursor("projects:t/delta")?;
            s.press_queue(event_loop, false)?;
            ensure!(s.nav_cursor.is_settling() && last() == Some(at(ALPHAS)), "the Queue waited for the cursor: {:?}", last());
            let _ = s.close_queue();
            s.redraw()?;
            ensure!(last() == Some(at("project=delta")), "the row waited for the cursor: {:?}", last());

            s.enter_mode(Mode::Files);
            s.press_queue(event_loop, false)?;
            let _ = s.close_queue();
            s.redraw()?;
            ensure!(!s.overview_shown() && last() == Some(at("queue=ws-alpha-0000")), "closed in Files mode: {:?}", last());
            s.enter_mode(Mode::Projects);
            s.redraw()?;
            ensure!(s.overview_shown() && last() == Some(at("project=delta")), "the mode entered after it: {:?}", last());
            Ok(())
        })
    }

    /// Escape closes the Queue before it undoes a layer beneath it. A press on what is left of the window, the strip and the borders, leaves
    /// it open with the keys. An arrow the page leaves to the window moves nothing, and the maximize key leaves no pane maximized. A drawer's key ends it with the keys in the
    /// drawer, the Projects mode's key with the mode entered, and a go-to with its session shown. Another computer's session is named by its handle.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn what_closes_the_queue_and_what_leaves_it_open(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, made| {
            s.enter_mode(Mode::Files);
            s.set_focus(PaneFocus::Llm);
            let press = |s: &mut State, key: Key, m: Modifiers| -> anyhow::Result<()> {
                send_key(s, event_loop, key, m, false);
                s.redraw()
            };
            press(s, Key::Character("=".into()), Modifiers { alt: true, ..Modifiers::default() })?;
            s.press_queue(event_loop, false)?;
            let escape = made.borrow()[0].chords.iter().find(|c| c.key == sot_webview::ChordKey::Escape).copied();
            page_chord(s, event_loop, escape.ok_or_else(|| anyhow::anyhow!("the page keeps Escape"))?);
            s.redraw()?;
            ensure!(!s.overview_shown() && s.layout_help.maximized() && s.focus_prompts.focus() == PaneFocus::Llm, "Escape: shown {}, maximized {}, the focus on {:?}", s.overview_shown(), s.layout_help.maximized(), s.focus_prompts.focus());
            press(s, Key::Named(NamedKey::Escape), Modifiers::default())?;
            ensure!(!s.layout_help.maximized(), "the next Escape undid nothing");

            s.press_queue(event_loop, false)?;
            let probe = made.borrow()[0].probe.clone();
            let told = navigations(&probe).len();
            s.press_beside_the_queue(event_loop);
            s.redraw()?;
            ensure!(s.overview_shown() && s.overview_page.keys() && navigations(&probe).len() == told, "a press beside the Queue: shown {}, with the keys {}, told {:?}", s.overview_shown(), s.overview_page.keys(), navigations(&probe).last());
            press(s, Key::Character("=".into()), Modifiers { alt: true, ..Modifiers::default() })?;
            ensure!(s.overview_shown() && !s.layout_help.maximized(), "the maximize key over the Queue: shown {}", s.overview_shown());
            for arrow in [NamedKey::ArrowLeft, NamedKey::ArrowRight, NamedKey::ArrowUp, NamedKey::ArrowDown] {
                press(s, Key::Named(arrow), CTRL)?;
                ensure!(s.overview_shown() && s.focus_prompts.focus() == PaneFocus::Preview, "Ctrl with {arrow:?} moved the focus to {:?}", s.focus_prompts.focus());
            }
            press(s, Key::Character("j".into()), CTRL)?;
            ensure!(!s.overview_shown() && s.focus_prompts.focus() == PaneFocus::Repl && s.layout_help.drawer() == DrawerContent::Repl, "a drawer's key: shown {}, the focus on {:?}", s.overview_shown(), s.focus_prompts.focus());
            s.press_queue(event_loop, false)?;
            ensure!(navigations(&probe).last() == Some(&at(ALPHAS)), "the next opening began at {:?}", navigations(&probe).last());

            s.dispatch_fe_command(Some(&A.to_string()), FeCommand::Workspace { slug: Some("bravo".into()) });
            s.redraw()?;
            ensure!(!s.overview_shown() && s.selected.workspace_id().as_deref() == Some("bravo"), "a go-to: shown {}, the session {:?}", s.overview_shown(), s.selected.workspace_id());

            // a session of another computer is named by its handle, and one with none says why every session's show
            for (handle, first) in [("cobalt__boxb", "queue=cobalt__boxb&keys"), ("", "queue&keys")] {
                let mut row = crate::ui::nav::ws_info("cobalt", "cobalt-session");
                row.agent_handle = handle.to_string();
                s.on_workspaces(B.to_string(), vec![row]);
                s.switch_to_workspace(B.to_string(), Some("cobalt".into()), None, false);
                s.status.set(String::new());
                s.press_queue(event_loop, false)?;
                ensure!(navigations(&probe).last() == Some(&at(first)), "another computer's session, handle {handle:?}: {:?}", navigations(&probe).last());
                ensure!(s.status.text().contains("runs on another computer") == handle.is_empty(), "handle {handle:?}: the status says {:?}", s.status.text());
                let _ = s.close_queue();
            }
            s.switch_to_workspace(A.to_string(), Some("alpha".into()), None, false);

            s.set_focus(PaneFocus::Llm);
            s.press_queue(event_loop, false)?;
            press(s, Key::Character("p".into()), CTRL)?;
            ensure!(s.nav.mode() == Mode::Projects && s.focus_prompts.focus() == PaneFocus::NavTree && !s.overview.queue_open(), "the Projects mode's key: {:?}, the focus on {:?}", s.nav.mode(), s.focus_prompts.focus());
            press(s, Key::Character("p".into()), CTRL)?;
            ensure!(s.nav.mode() == Mode::Files && s.focus_prompts.focus() == PaneFocus::Llm, "the way out of the mode: {:?}, the focus on {:?}", s.nav.mode(), s.focus_prompts.focus());

            // the pane that had the keys went with another session's drawer
            press(s, Key::Character("j".into()), CTRL)?;
            s.press_queue(event_loop, false)?;
            s.switch_to_workspace(A.to_string(), Some("bravo".into()), None, false);
            s.redraw()?;
            ensure!(s.overview_shown() && !s.layout_help.drawer().is_open(), "another program's switch closed the Queue, or kept the drawer");
            let _ = s.close_queue();
            ensure!(s.focus_prompts.focus() == PaneFocus::NavTree, "the keys went to a drawer that is not there: {:?}", s.focus_prompts.focus());
            Ok(())
        })
    }

    /// Words that reach the window while the Queue is open, as those typed before its page has the keys do, were meant for the Queue: they reach
    /// no agent, change nothing in the tree and leave the Queue open.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn words_typed_over_the_queue_reach_no_agent(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, _made| {
            for mode in [Mode::Files, Mode::Projects] {
                s.enter_mode(mode);
                s.set_focus(PaneFocus::NavTree);
                s.redraw()?;
                s.agent_pane.restore_snapshot_target(A.to_string(), Some("alpha-session".into()));
                s.press_queue(event_loop, false)?;
                let to_program = s.held_press.to_program;
                for c in "yes,ship m".chars() {
                    let key = if c == ' ' { Key::Named(NamedKey::Space) } else { Key::Character(c.to_string().into()) };
                    send_key(s, event_loop, key, Modifiers::default(), false);
                }
                s.redraw()?;
                let held = s.agent_pane.view(None).1.into_iter().find(|l| l.starts_with("held, not sent"));
                ensure!(held.is_none() && s.held_press.to_program == to_program, "{mode:?} mode: the agent was given {held:?}, a program {}", s.held_press.to_program - to_program);
                ensure!(s.overview.queue_open() && s.overview_shown() && s.nav.mode() == mode, "{mode:?} mode: the words closed the Queue, or left {:?}", s.nav.mode());
                let _ = s.close_queue();
            }
            Ok(())
        })
    }

    /// Help over the Queue: its box says that Escape closes a decision page or the Queue, with a layer beneath it or none, and Escape at the box
    /// leaves the Queue open; its drawer, opened by its key or from the box, ends the Queue, and Escape there gives the keys back
    /// to the pane that had them before it.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn help_over_the_queue_gives_the_keys_back_to_the_pane_beneath_it(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        type Place = (&'static str, fn(&mut State));
        let places: [Place; 5] = [
            ("the tree", |s| s.set_focus(PaneFocus::NavTree)),
            ("the agent pane, maximized", |s| {
                s.set_focus(PaneFocus::Llm);
                let _ = s.layout_help.layout_action(Some(Action::MaximizePane), &help::Context::default(), PaneFocus::Llm, Default::default());
            }),
            ("the preview", |s| s.set_focus(PaneFocus::Preview)),
            ("the Chat drawer", |s| s.drawer_beneath(DrawerContent::Chat, false)),
            ("the Chat drawer at full height", |s| s.drawer_beneath(DrawerContent::Chat, true)),
        ];
        self.overview_wide(|s, _w, _made| {
            s.enter_mode(Mode::Files);
            let escape = |s: &mut State| -> anyhow::Result<()> {
                send_key(s, event_loop, Key::Named(NamedKey::Escape), Modifiers::default(), false);
                s.redraw()
            };
            for (what, place) in places {
                place(s);
                s.redraw()?;
                let beneath = s.queue_beneath();
                s.press_queue(event_loop, false)?;
                let says = help::peek_lines(&s.help_context(), &s.bindings);
                ensure!(says.iter().any(|l| l.contains("Close the decision page or the Queue")) && !says.iter().any(|l| l.contains("navigation")), "{what}: the box says {says:?}");
                s.layout_help.start_peek(s.help_context(), std::time::Instant::now());
                escape(s)?;
                ensure!(s.layout_help.peek().is_none() && s.overview.queue_open() && s.overview_page.keys(), "{what}: Escape at the box closed the Queue, or left it without the keys");
                for from_box in [false, true] {
                    if !s.overview.queue_open() {
                        s.press_queue(event_loop, false)?;
                    }
                    if from_box {
                        s.layout_help.start_peek(s.help_context(), std::time::Instant::now());
                    }
                    let (key, mods) = if from_box { (Key::Character("/".into()), HELP) } else { (Key::Named(NamedKey::F1), Modifiers::default()) };
                    send_key(s, event_loop, key, mods, false);
                    s.redraw()?;
                    ensure!(s.layout_help.drawer() == DrawerContent::Help && !s.overview.queue_open() && s.layout_help.help().context().title() == "Queue", "{what}: the drawer is {:?}, about {}", s.layout_help.drawer(), s.layout_help.help().context().title());
                    escape(s)?;
                    ensure!(s.queue_beneath() == beneath, "{what}, from the box {from_box}: Help left {:?}, not {beneath:?}", s.queue_beneath());
                }
                if s.layout_help.maximized() {
                    escape(s)?;
                }
                let _ = s.layout_help.enter_row_drawer(RowDrawer::default(), PaneFocus::NavTree, &s.settings.resolve_preset(s.monitor_aspect).clone(), false);
                s.set_focus(PaneFocus::NavTree);
            }
            Ok(())
        })
    }

    /// The help box over the overview and over the Queue stays a box where its list has too few rows: over the overview above an open
    /// drawer, as in a window of 1920 by 1080 at a text size of 1.5, and of 2, and over the Queue, which has the drawer's rows too, at
    /// a text size of 3. The drawer and the Queue stay as they were. Its key pressed again opens the Help drawer.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_help_box_over_the_page_stays_a_box(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, _made| {
            let size = s.window.inner_size();
            let looks = [("the overview", 1.5, false), ("the Queue", 1.5, true), ("the overview, its text larger", 2.0, false), ("the Queue, its text larger", 3.0, true)];
            let looked = looks.into_iter().try_for_each(|(what, scale, queue)| {
                // as many cells as that window has at that text size
                let px = |side: f64| (side * f64::from(s.canvas.text_scale_mult()) / scale).round() as u32;
                let (width, height) = (px(1920.0), px(1080.0));
                s.enter_mode(if queue { Mode::Files } else { Mode::Projects });
                // the canvas alone, since the X window cannot change inside one callback; after a frame, since the first one in a
                // mode gives the grid the window's size
                s.redraw()?;
                s.canvas.resize(s.gpu.queue(), width, height);
                s.nav.select(0);
                let _ = s.layout_help.show_drawer(DrawerContent::Repl);
                for focus in [PaneFocus::NavTree, PaneFocus::Preview] {
                    s.set_focus(focus);
                    s.redraw()?;
                }
                if queue {
                    s.press_queue(event_loop, false)?;
                }
                let help = |s: &mut State| {
                    send_key(s, event_loop, Key::Character("/".into()), HELP, false);
                    s.redraw()
                };
                let context = s.help_context();
                let (list, room) = (help::peek_lines(&context, &s.bindings).len() + 2, usize::from(s.overview_cells().0.height));
                ensure!(context.overview && context.queue == queue, "{what}: the keys are {}'s", context.title());
                ensure!(what == "the Queue" || list > room, "{what}: the whole list, {list} rows, fits the {room} there are");
                help(s)?;
                let stands = (s.layout_help.peek().is_some(), s.layout_help.drawer(), s.overview.queue_open());
                ensure!(stands == (true, DrawerContent::Repl, queue), "{what}: the box, the drawer and the Queue are {stands:?}, with a list of {list} rows in {room}");
                help(s)?;
                ensure!(s.layout_help.peek().is_none() && s.layout_help.drawer() == DrawerContent::Help, "{what}: the key again left the drawer {:?}", s.layout_help.drawer());
                send_key(s, event_loop, Key::Named(NamedKey::Escape), Modifiers::default(), false);
                s.redraw()
            });
            s.canvas.resize(s.gpu.queue(), size.width, size.height);
            looked
        })
    }

    /// Where the page cannot show, the key opens nothing, moves no focus and says why in the words the overview has: no view on
    /// this system, a hub older than the page, a refusal, a hub that is not dialed, not connected or has not answered. A view that
    /// ended is made again at the press, and one that ends or cannot be made under the Queue closes it with the words.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn where_the_queue_cannot_show_its_key_says_why(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        type Cause = (&'static str, fn(&mut State, &super::native_fixture_tests::Wired) -> anyhow::Result<()>);
        let table: [Cause; 6] = [
            ("web views work only under X11 here", |s, _| {
                s.overview_page = PaneView::recording_where_none_can_be_made("web views work only under X11 here");
                Ok(())
            }),
            ("the hub's daemon is older than this window and has no overview page", |s, w| s.overview_told(w, A, ProjectsPageReply::Unsupported)),
            ("this install has no Projects page", |s, w| s.overview_told(w, A, ProjectsPageReply::Refused("this install has no Projects page".into()))),
            ("the hub elsewhere-hub is not connected from this window", |s, _| {
                s.overview = Default::default();
                s.monitor = crate::ui::drawer::monitor::MonitorPane::new(Some("elsewhere-hub".into()));
                Ok(())
            }),
            ("host-a is not connected", |s, _| {
                s.overview = Default::default();
                s.hosts.host_connected.insert(A.to_string(), false);
                Ok(())
            }),
            ("the hub has not answered for its page yet", |s, _| {
                s.overview = Default::default();
                Ok(())
            }),
        ];
        for (words, cause) in table {
            self.overview_wide(|s, w, _made| {
                s.enter_mode(Mode::Files);
                s.set_focus(PaneFocus::Llm);
                cause(s, w)?;
                s.press_queue(event_loop, false)?;
                ensure!(!s.overview.queue_open() && !s.overview_shown() && s.focus_prompts.focus() == PaneFocus::Llm, "{words}: it opened, or the focus is on {:?}", s.focus_prompts.focus());
                ensure!(s.status.text() == format!("queue \u{b7} it cannot show: {words}") || s.status.text().ends_with(words) && s.status.text().starts_with("queue \u{b7} "), "{words}: the status says {:?}", s.status.text());
                Ok(())
            })?;
        }
        self.overview_wide(|s, w, made| {
            s.enter_mode(Mode::Files);
            s.set_focus(PaneFocus::Llm);
            for n in 0..2 {
                s.press_queue(event_loop, false)?;
                ensure!(s.overview_shown() && made.borrow().len() == n + 1, "press {n} made {} views", made.borrow().len());
                made.borrow()[n].events.push(sot_webview::Event::Gone("the engine ended".into()));
                s.redraw()?;
                ensure!(!s.overview.queue_open() && s.focus_prompts.focus() == PaneFocus::Llm && s.status.text().contains("the engine ended"), "its end: the focus on {:?}, the status {:?}", s.focus_prompts.focus(), s.status.text());
            }
            s.overview_page = PaneView::recording_unable("the engine would not start");
            s.press_queue(event_loop, false)?;
            ensure!(!s.overview.queue_open() && s.focus_prompts.focus() == PaneFocus::Llm && s.status.text().contains("would not start"), "no engine: the status {:?}", s.status.text());
            s.projects_told(w, A, SharedProjectsReply::Tree(answer(8)))
        })
    }

    /// The quit chord asks its question from a program's pane, which is handed nothing, as from any other.
    #[allow(dead_code, reason = "runs only inside the native App fixtures, which hold the event loop")]
    pub(in crate::ui) fn the_quit_chord_asks_from_a_programs_pane(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        self.overview_wide(|s, _w, _made| {
            s.enter_mode(Mode::Files);
            for focus in [PaneFocus::Llm, PaneFocus::NavTree, PaneFocus::Preview] {
                s.set_focus(focus);
                let to_program = s.held_press.to_program;
                send_key(s, event_loop, Key::Character("q".into()), Modifiers { shift: true, ..CTRL }, false);
                let asked = s.focus_prompts.quit_choice();
                let _ = s.focus_prompts.cancel();
                ensure!(asked == Some(false) && s.held_press.to_program == to_program, "{focus:?}: the question {asked:?}, the program handed {}", s.held_press.to_program - to_program);
            }
            Ok(())
        })
    }
}
