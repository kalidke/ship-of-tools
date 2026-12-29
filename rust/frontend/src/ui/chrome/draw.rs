//! The chrome draw: `draw_chrome` snapshots the frame's chrome inputs, lends them to the ratatui draw as a
//! `ChromeView` and copies its results back; the snapshot pieces it calls.

use super::*;
use super::view::{ChromeView, NavRow};

impl State {
    #[allow(clippy::too_many_lines, reason = "draws the whole chrome from one view; predates the 100-line limit")]
    pub(in crate::ui) fn draw_chrome(
        &mut self,
    ) -> Result<(
        ratatui::layout::Rect,
        ratatui::layout::Rect,
        ratatui::layout::Rect,
        (usize, usize),
        Option<((u16, u16), (u16, u16))>,
        Vec<(HostKey, u32)>,
        Option<String>,
        bool,
        bool,
        Option<PresentationCandidate>,
    )> {
        // Single preview pane rect that the preview-layer surface draws
        // into. The exact source (PNG quad / SVG quad / cosmic-text
        // markdown buffer / cosmic-text concept buffer) is picked below
        // via priority cascade so the pane "switches based on context"
        // as the layout is meant to work.
        let mut preview_cells = ratatui::layout::Rect::default();
        // Cell-rect of the bottom drawer (REPL/Terminal/Monitor share it),
        // carried out of the closure the same way as `preview_cells` so the
        // Ctrl+M monitor chart quad can be sized to the drawer rect after the
        // draw returns.
        let mut repl_cells = ratatui::layout::Rect::default();
        // Scrollback sub-rect + visible line window, exported for the
        // inline REPL image paint pass (same borrow pattern as repl_cells).
        let mut repl_scrollback_cells = ratatui::layout::Rect::default();
        let mut repl_window: (usize, usize) = (0, 0);
        // Cache the four pane content rects + clamped REPL scroll across
        // the closure. Same pattern as `preview_cells` — captured by
        // mutable borrow inside the draw closure, then written back to
        // self after `draw` returns.
        let mut new_pane_rects = self.pane_rects;
        let (mut new_repl_scroll, repl_rolling) =
            self.repl_model.frame_scroll(std::time::Instant::now(), self.pane_rects.repl.height as f32);
        if repl_rolling {
            self.pacer.mark_dirty();
        }
        // Nav-spill overlay rows collected by this draw (same captured-
        // local pattern as `preview_cells`); written to
        // the nav spill after `draw` returns for the render-
        // pass tail to paint.
        let mut nav_spill_segs_out: Vec<NavSpillSeg> = Vec::new();

        let (status, nav_prompt_line, owed, owed_line, nav_line) = self.nav_pinned_text();
        let mut owed_drawn = false;
        let mut leaving_drawn = false;
        let lease_notice = self.leases.notice();
        let (clock_now, battery, last_key, version_stamp, version_skew, update_mark) = self.chrome_labels();
        let mode = self.nav.mode();
        let focus = self.focus_prompts.focus();
        let help_context = self.help_context();
        let placing = self.placing_words();
        let cursor_row = self.projects_cursor_row();
        // What is beneath the open Queue is laid out as with the keys in the pane that gets them back; the Queue has the whole
        // window over it, as a maximized pane has.
        let beneath = self.focus_beneath();
        let leave_line = self.leaving.as_ref().and_then(|l| l.line()).is_some();
        let queue = maximize_slot(self.overview.queue_open(), PaneFocus::Preview, leave_line);
        let maximize_slot = self.layout_help.maximize_slot(beneath, leave_line);
        // State-nav selected-session contrast lever, snapshotted for the draw
        // closure (it mustn't borrow `self`).
        let contrast_dim = self.contrast_dim;
        // Decided (2026-09-06): the wordmark gets the nav pane's own first
        // row, top-left -- right-aligned on the first tree row it collided with
        // text on every non-ultrawide. Snapshotted here: the draw closure must
        // not borrow `self`.
        let nav_logo_row = self.brushes.wordmark_size().is_some();
        self.decode_repl_images();
        let repl_lines;
        (repl_lines, new_repl_scroll) = self.build_repl_view(new_repl_scroll);
        let built_repl_scroll = new_repl_scroll;
        let repl_input = self.repl_model.input().to_string();
        let repl_pkg_mode = self.repl_model.pkg_mode();
        // Mutable copy of the persistent scroll. The draw closure updates
        // this in place based on the cursor's viewport position; the
        // result is written back to the nav scroll after the draw.
        let mut nav_scroll = self.nav.scroll();
        self.fire_due_read_mark();
        self.report_presence(false);
        self.pump_pane_attach_term();
        self.pump_drawer_terminals();
        self.refresh_widgets();
        // Re-read after a possible spawn-failure close above; this is the
        // value the renderer branches on.
        let drawer = self.drawer_drawn();
        let (pane_screen, pane_overlay, pane_facts) = self.session_pane_view();
        let blank_pty_screen;
        let pty_screen = match self.agent_pane.painted_screen(pane_screen) {
            Some(s) => s,
            None => {
                let (cols, rows) = self.agent_pane.size().unwrap_or((80, 24));
                blank_pty_screen = blank_pane_screen(cols, rows);
                &blank_pty_screen
            }
        };
        let term_screen = if drawer == DrawerContent::Terminal {
            self.term_drawer.screen()
        } else {
            None
        };
        let overview = self.overview_frame();
        // For the local terminal drawer: the final drawer rect, captured
        // in the closure to resize the PTY to after it.
        let mut term_size_observed: (u16, u16) = (0, 0);
        let concept_status = self.concept_status_line();
        let selected_stale = self.selected_row_stale();
        let (tree_lines, tree_empty): (Vec<NavRow>, bool) = if let Some(p) = &self.workspace_picker
        {
            self.picker_nav_rows(p)
        } else {
            self.tree_nav_rows(selected_stale)
        };
        // Transient nav spill: a nav-cursor move (re)arms the timer; while
        // it runs, nav rows whose text overflows the nav column render
        // their FULL text as a floating overlay across the preview pane's
        // left edge (segment collection below in the draw closure; painted
        // by the overlay text layer at the end of the render pass — pane
        // geometry never moves). It vanishes `[nav] spill_ms` after the
        // last move. Detected here frame-side, by diffing the cursor
        // tuple, instead of in every input path — keys, wheel, mode and
        // workspace switches all trigger uniformly. The picker cursor
        // rides in the tuple so workspace-picker browsing spills too.
        let spill_cursor_now = (
            self.nav.mode(),
            self.selected.workspace_id().clone(),
            self.nav.tree().selected(),
            self.workspace_picker.as_ref().map(WorkspacePicker::selected),
            self.nav.tree().generation(),
        );
        self.nav_spill.observe(spill_cursor_now, self.settings.nav_spill_ms);
        let nav_spill_active = self.nav_spill.active();
        let base_preset = self.settings.resolve_preset(self.monitor_aspect);
        let (mut layout_preset, drawer_full) = self.layout_help.frame_layout(base_preset, beneath);
        if let Some(height) = self.widgets_drawer_height() { layout_preset.drawer_height = height; }
        // `drawer` was bound above (after the terminal lazy-spawn/close).
        let drawer_open = self.layout_help.drawer().is_open();
        let (preview_name, monitor_host_label, monitor_host_connected) = self.pane_title_inputs();
        // Borrowed LAST, after every `&mut self` pump above: the draw closure
        // captures these two references, so taking them any earlier spans
        // those mutations and fails the borrow check.
        let chat_title = self.chat.title();
        // Built once a frame, and only while the chat is shown.
        let chat_compose = (drawer == DrawerContent::Chat).then(|| self.chat.compose_text(focus == PaneFocus::Repl)).flatten();
        let chat_body = (drawer == DrawerContent::Chat).then(|| self.chat.body()).flatten();
        let help_state = self.layout_help.help();
        let help_bindings = &self.bindings;
        let mut view = ChromeView {
            layout_preset: &layout_preset, drawer_open, drawer_full, maximize_slot, queue, nav_logo_row, focus, overview, mode, placing: &placing, cursor_row: &cursor_row,
            nav_prompt_line: &nav_prompt_line, lease_notice, nav_line: &nav_line, owed_line: &owed_line,
            status: &status, status_held: self.status.is_held(std::time::Instant::now()), tree_empty, contrast_dim, concept_status: &concept_status,
            last_key: &last_key, nav_spill_active, preview_name: &preview_name,
            pinned_preview_node_id: self.nav_cursor.pinned(), drawer, chat_body: chat_body.as_ref(), chat_title: &chat_title, chat_compose: chat_compose.as_ref(), chat_foot: 0, chat_body_end: (0, 0),
            widgets: (drawer == DrawerContent::Widgets).then_some(&self.widgets), monitor_host_connected,
            monitor_host_label: &monitor_host_label, repl_input: &repl_input, repl_lines: &repl_lines,
            repl_pkg_mode, help_state, help_bindings, help_context: &help_context, clock_now,
            battery: &battery, version_stamp: &version_stamp, version_skew, update_mark: update_mark.as_ref(), new_posts: self.post_counts.total(self.chat.at_newest()), pty_screen,
            pane_overlay: &pane_overlay, term_screen, owed_drawn, leaving_drawn, nav_scroll, preview_cells,
            repl_cells, new_pane_rects, new_repl_scroll, repl_scrollback_cells, repl_window,
            term_size_observed, nav_drawn: Vec::new(), prompt_drawn: String::new(),
        };
        self.canvas
            .draw_chrome(|frame| {
                view.paint(frame, tree_lines, &mut nav_spill_segs_out);
            })
            .context("ratatui draw failed")?;
        let (chat_foot, chat_body_end): (u16, (u16, u16));
        let (nav_drawn, prompt_drawn);
        ChromeView {
            owed_drawn, leaving_drawn, nav_scroll, preview_cells, repl_cells, new_pane_rects, new_repl_scroll,
            repl_scrollback_cells, repl_window, term_size_observed, chat_foot, chat_body_end, nav_drawn, prompt_drawn, ..
        } = view;
        self.note_drawn_places(&nav_drawn, &prompt_drawn);
        // Persist the scroll the draw closure landed on so the next
        // frame starts from the same offset (sticky behaviour); the
        // closure can't write to the nav scroll directly because the
        // ratatui draw API takes a &mut self method, not self.
        self.nav.set_scroll(nav_scroll);
        self.repl_model.commit_rendered_scroll(built_repl_scroll, new_repl_scroll);
        let preview_px = (
            (new_pane_rects.preview.width as f32 * self.canvas.cell_w()) as u32,
            (new_pane_rects.preview.height as f32 * self.canvas.cell_h()) as u32,
        );
        self.pane_rects = PaneRects { preview_px, ..new_pane_rects };
        if drawer == DrawerContent::Chat {
            self.chat.set_foot(chat_foot);
            self.chat.set_body_end(chat_body_end.0, chat_body_end.1);
        }
        self.nav_spill.publish(nav_spill_segs_out);

        // An agent pane under the overview is not drawn, so its terminal keeps the size it was last drawn at; one never drawn
        // takes the pane's. Neither its screen nor its selection is drawn there.
        let pty_size_observed = (self.pane_rects.llm.width, self.pane_rects.llm.height);
        let covered = overview.is_some() && self.overview_cells().1;
        let llm_selection = self.agent_pane.selection().filter(|_| !covered);
        if !covered || self.agent_pane.size().is_none() {
            self.agent_pane.sync_size(pty_size_observed);
        }
        let candidate = pane_facts.and_then(|facts| self.agent_pane.painted_candidate(facts, pty_size_observed));

        self.sync_terminal_drawer_size(term_size_observed);
        Ok((preview_cells, repl_cells, repl_scrollback_cells, repl_window, llm_selection, owed, owed_line, owed_drawn, leaving_drawn, candidate))
    }

    fn nav_pinned_text(
        &self,
    ) -> (String, Option<(String, String)>, Vec<(HostKey, u32)>, Option<String>, Option<String>) {
        // A NavTree prompt, the not-ended count or a leave's wait, and the lease
        // notice are pinned under the nav list (`nav_pinned_rows`), so no
        // scroll hides what Enter would confirm. A text prompt is the
        // input field the user types into; a block cursor (▏) marks the
        // insertion point.
        let status = self.status.text().to_string();
        let nav_prompt_line = match self.focus_prompts.prompt() {
            Some(NavPrompt::CreateFile { input, .. }) => Some((format!("new file or dir/: {input}▏"), String::new())),
            Some(NavPrompt::ConfirmDelete { label, .. }) => Some((format!("delete {label}? [y/N]"), String::new())),
            Some(NavPrompt::ScaleEntry { input, .. }) => Some((format!("pixel size (nm): {input}▏"), String::new())),
            Some(NavPrompt::ConfirmQuit { keep }) => Some(quit_prompt_line(*keep)),
            Some(NavPrompt::DeleteChat { line, .. } | NavPrompt::StartChat { line, .. } | NavPrompt::OpenPlace { line, .. }) => Some((line.clone(), String::new())),
            None => None,
        };
        // The counts owed, read once: this frame draws their sum, and the frame that
        // presents it whole acks exactly these; then the line holds as `not_ended_shown`.
        let owed = self.leases.owed();
        let owed_line = crate::lease::not_ended_line(owed.iter().map(|(_, n)| n).sum());
        let nav_line = self.leaving.as_ref().and_then(|l| l.line()).or_else(|| owed_line.clone()).or_else(|| {
            let now = std::time::Instant::now();
            self.not_ended_shown.as_ref().filter(|(_, until)| now < *until).map(|(l, _)| l.clone())
        });
        (status, nav_prompt_line, owed, owed_line, nav_line)
    }

    fn chrome_labels(&mut self) -> (chrono::NaiveDateTime, Option<String>, Option<KeyCell>, String, bool, Option<sot_protocol::Mark>) {
        // Local wall-clock of the machine running the frontend, sampled once
        // per frame and turned into the top-right chrome clock text at the
        // paint site below (`clock_label`, which also prefixes the date
        // when there's room). `chrono::Local` is cross-platform (same
        // behaviour on Windows/macOS/Linux); the once-per-second repaint is
        // scheduled in `about_to_wait`, which also covers the date rolling
        // over at midnight — no separate timer needed.
        let clock_now = chrono::Local::now().naive_local();
        // Battery readout painted just left of the clock. The OS query isn't
        // free, so refresh the cache at most once per `BATTERY_QUERY_INTERVAL`
        // (the clock repaints ~1×/s and reuses the cached value between
        // refreshes). `None` => no battery / query failed => paint nothing.
        let battery = self.battery.label();
        let last_key = self.last_key.clone();
        // FE/BE version stamp for the bottom chrome edge. Snapshotted here
        // with the other draw locals because the draw closure can't borrow
        // `self` again.
        let (version_stamp, version_skew) = version_label(
            &sot_protocol::app_version(),
            self.active_link.backend_version(),
        );
        // The mark of this computer's update, snapshotted with the stamp it is drawn after.
        let update_mark = self.update_mark.mark(crate::selfupdate::state());
        (clock_now, battery, last_key, version_stamp, version_skew, update_mark)
    }

    fn concept_status_line(&self) -> String {
        // Annotation snapshot for the chrome status line. `fired` is what
        // we asked the backend about; `cached` matches when the response
        // is in hand for the current cursor. Three states: no target
        // (None/None), loading (Some/None or mismatched), and ready
        // (Some/Some with the same target).
        let concept_target = self.preview_requests.concept_target().map(str::to_owned);
        let concept_status: String = match (&concept_target, self.concept.info()) {
            (None, _) => "annotation: (no target for this row)".to_string(),
            (Some(t), Some(info)) if info.target() == t.as_str() => {
                if info.exists() {
                    let drift = match (
                        info.synced_against(),
                        info.target().strip_prefix("files/"),
                    ) {
                        (Some(synced), Some(path)) => match self.drift.status(path, synced) {
                            DriftStatus::InSync => " · in sync",
                            DriftStatus::Stale => " · STALE (file ast_hash differs from synced_against)",
                            DriftStatus::Unavailable => " · drift check unavailable (file.parse failing)",
                            DriftStatus::Checking => " · checking…",
                        },
                        (Some(_), None) => " · sync check N/A",
                        (None, _) => " · no synced_against frontmatter",
                    };
                    format!("annotation: present — {t}{drift}")
                } else {
                    format!("annotation: (none) — {t}")
                }
            }
            (Some(t), _) => format!("annotation: loading — {t}"),
        };
        concept_status
    }

    fn selected_row_stale(&self) -> bool {
        // Drift detection for the cursored row: we have both pieces of
        // information cached only for the selection (concept.read fires on
        // cursor move; file.parse fires once per visited path). Stale when
        // the annotation parses a `synced_against` AND the file's
        // `ast_hash` differs. Expanding to non-cursored rows needs a
        // per-row concept cache — phase 2.
        let selected_stale: bool = match (self.nav.tree().rows().get(self.nav.tree().selected()), self.concept.info()) {
            (Some(row), Some(info)) if info.exists() => {
                if let (Some(synced), Some(path)) = (
                    info.synced_against(),
                    row.node.id.strip_prefix("files:"),
                ) {
                    self.drift.is_stale(path, synced)
                } else {
                    false
                }
            }
            _ => false,
        };
        selected_stale
    }

    fn picker_nav_rows(&self, p: &WorkspacePicker) -> (Vec<NavRow>, bool) {
        let mut rows: Vec<NavRow> = Vec::with_capacity(p.entries().len() + 4);
        rows.push((
            format!("workspace picker · {}", p.current_path()),
            false,
            false,
            false,
            None,
            0.0,
            false,
            false,
            None,
            false,
        ));
        // Two footer rows: NAVIGATION first (→ is how you descend into
        // a folder — Enter does NOT, it creates), then the create keys.
        // Splitting them stops the common muscle-memory error of hitting
        // Enter to open a folder and instead spawning a session.
        rows.push((
            format!("  {} into · {} up · {} move · {} cancel",
                self.bindings.first_label(Action::NavExpand), self.bindings.first_label(Action::NavCollapse),
                self.bindings.first_label(Action::NavDown), self.bindings.first_label(Action::Cancel)),
            false,
            false,
            false,
            None,
            0.0,
            false,
            false,
            None,
            false,
        ));
        rows.push((
            format!("  {} Claude · {} bare · {} Codex", self.bindings.first_label(Action::SessionCreate),
                self.bindings.first_label(Action::SessionCreateBare), self.bindings.first_label(Action::SessionCreateCodex)),
            false,
            false,
            false,
            None,
            0.0,
            false,
            false,
            None,
            false,
        ));
        // Per-session accounts:
        // hidden entirely when the daemon reports only "default" (or
        // never answered `accounts.list` — same empty state). A
        // never-logged-in folder is a NORMAL choice, not an error —
        // the row's own pane runs the login on first start — so it's
        // still selectable, just marked; this row renders with the
        // same dim treatment as the two footer rows above (no
        // agent/pinned/stale/selected tone applies to it).
        if let Some(acct) = p.shown_account() {
            let marker = if acct.any_logged_in() { "" } else { " (not logged in)" };
            rows.push((
                format!("  account: {}{marker} · {} next", acct.name,
                    self.bindings.first_label(Action::SessionAccountNext)),
                false,
                false,
                false,
                None,
                0.0,
                false,
                // The only picker row naming a key you must press
                // BEFORE Enter: Enter commits the default account
                // immediately, so a dim hint here is one a user reads
                // past — reported from the field, 2026-09-15.
                true,
                None,
                false,
            ));
        }
        for (i, e) in p.entries().iter().enumerate() {
            let selected = i == p.selected();
            let caret = if selected { ">" } else { " " };
            let disclosure = if e.has_children { "▸" } else { "·" };
            rows.push((
                format!("{caret} {disclosure} {}/", e.name),
                selected,
                false,
                false,
                None,
                0.0,
                false,
                false,
                None,
                false,
            ));
        }
        let empty = p.entries().is_empty();
        (rows, empty)
    }

    fn tree_nav_rows(&self, selected_stale: bool) -> (Vec<NavRow>, bool) {
        let pinned_id = self.nav_cursor.pinned().as_deref();
        let now = chrono::Utc::now();
        let flash_now = std::time::Instant::now();
        let rows: Vec<NavRow> = self
            .nav.tree()
            .rows()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let selected = i == self.nav.tree().selected();
                // ADR 0030 §8 decision 31c: a capsule row held by a
                // foreign build folds into the SAME "stale" colour
                // slot as annotation drift (both are cross-cutting
                // yellow, never mode-specific) — these two conditions
                // never both hold in practice (concept-annotation
                // staleness is computed only for `files:`-prefixed
                // rows, `is_foreign` only for `kind == "session"`
                // ones), so sharing the flag adds no new ambiguity.
                let is_foreign = capsule_row_is_foreign(
                    &r.node.kind,
                    r.node.payload.get("phase").and_then(|v| v.as_str()),
                );
                let stale = (selected && selected_stale) || is_foreign;
                let pinned = pinned_id == Some(r.node.id.as_str());
                // Agent tone + status-change flash only on Sessions
                // rows (kind "session"), keyed by the row's slug so it
                // matches the bottom strip. `pending` (badge floor, ADR
                // 0025 §1) is set when that workspace has a pending
                // nav.preview result waiting, keyed by the row's own
                // (host, slug) — ADR 0042 L2a codex review item E: a
                // slug-only check couldn't tell this host's row apart
                // from another host's same-slug pending badge.
                let (agent, flash, pending, count) = if r.node.kind == "session" {
                    let slug = r.node.payload.get("slug").and_then(|v| v.as_str());
                    let host = r.node.payload.get("host").and_then(|v| v.as_str());
                    let flash = host
                        .zip(slug)
                        .map(|(h, s)| self.flash_factor_for(h, s, flash_now))
                        .unwrap_or(0.0);
                    let pending = host
                        .zip(slug)
                        .map(|(h, s)| {
                            self.result_ledger
                                .has_badge(&(h.to_string(), s.to_string()))
                        })
                        .unwrap_or(false);
                    // The session's count of new chat posts, which the hub names by the session's workspace id.
                    let count = host
                        .zip(r.node.payload.get("workspace_id").and_then(|v| v.as_str()))
                        .map(|(h, id)| strip_count(self.post_counts.new_posts_drawn(&h.to_string(), id, self.chat.at_newest())))
                        .filter(|c| !c.is_empty())
                        .and_then(|c| Some((session_name_end(&r.node, &format_tree_row(r, selected, pinned), pinned)?, c)));
                    (agent_tone_for(&r.node.payload, now), flash, pending, count)
                } else {
                    (None, 0.0, false, None)
                };
                (
                    format_tree_row(r, selected, pinned),
                    selected,
                    stale,
                    pinned,
                    agent,
                    flash,
                    pending,
                    // No nav tree row is an attention row: the slot
                    // exists for picker affordances, not for content.
                    false,
                    count,
                    is_finished(&r.node),
                )
            })
            .collect();
        let empty = self.nav.tree().rows().is_empty();
        (rows, empty)
    }

    fn pane_title_inputs(&self) -> (Option<String>, HostKey, bool) {
        // T1: full path of the file the preview is showing, snapshotted here
        // so the draw closure doesn't borrow `self`.
        let preview_name = self.preview_pane_name();
        // 4.3: the monitor tab label's source, snapshotted here (String +
        // bool) for the same reason as `preview_name` above — the draw
        // closure must not borrow `self`.
        let monitor_host_label = self.monitor_host();
        let monitor_host_connected = self.conns.iter().any(|(h, _)| h == &monitor_host_label);
        // Sessions create-legend gate: is the workspace picker open? Snapshotted
        // here (Copy bool) so the header inside the draw closure can decide
        // whether to show the standalone three-key create legend without
        // borrowing `self`. Suppressed while the picker is open — the picker's
        // own footer already carries the legend inline.

        (preview_name, monitor_host_label, monitor_host_connected)
    }
}

#[cfg(test)]
#[path = "update_mark_native_fixture_tests.rs"]
mod update_mark_native_fixture_tests;

#[cfg(test)]
#[path = "spill_native_fixture_tests.rs"]
mod spill_native_fixture_tests;
