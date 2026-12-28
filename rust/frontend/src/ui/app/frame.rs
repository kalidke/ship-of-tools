//! One frame of the window: `State::redraw`, the sequence of the whole frame, the per-frame upkeep that
//! opens it and the lease-line acks that close it.

use super::*;

impl State {
    pub(in crate::ui) fn redraw(&mut self) -> Result<()> {
        self.redraw_at(std::time::Instant::now())
    }

    pub(in crate::ui) fn redraw_at(&mut self, began: std::time::Instant) -> Result<()> {
        self.frame_upkeep();
        // The page fills the window: nothing is drawn, so nothing is presented or acknowledged as shown. The frame still
        // counts for the pacer, or its fast cadence would ask for frames without end.
        if self.home.shown() {
            self.pacer.drawn(std::time::Instant::now());
            return Ok(());
        }
        // The Projects tree lists the sessions, so its mode shows no session strip and the panes have the strip's rows.
        self.canvas.set_strip(self.nav.mode() != crate::ui::nav::Mode::Projects, self.gpu.config().width, self.gpu.config().height);
        let (preview_cells, repl_cells, repl_scrollback_cells, repl_window, llm_selection, owed, owed_line,
            owed_drawn, leaving_drawn, presentation_candidate) = self.draw_chrome()?;
        let (lines, border_rects_by_color, strip_logo_rects, mut cell_backs) = self.project_chrome()?;
        // Compute pixel rects from ratatui's cell rects, then letterbox each
        // image inside its rect.
        let cell_w = self.canvas.cell_w();
        let cell_h = self.canvas.cell_h();
        let ox = self.canvas.origin_x();
        let oy = self.canvas.origin_y();
        let cells_to_px = move |cells: ratatui::layout::Rect| ScreenRect {
            x: ox + cells.x as f32 * cell_w,
            y: oy + cells.y as f32 * cell_h,
            w: cells.width as f32 * cell_w,
            h: cells.height as f32 * cell_h,
        };
        // One pane rect for the file viewer. Priority cascade is just
        // PNG > markdown (or any text mime, rendered as markdown). The
        // concept annotation gets its own home once concept-mode-nav
        // lands — for now showing it here was overriding the actual
        // file content the user navigated to.
        let preview_rect = cells_to_px(preview_cells);
        // The pane is laid out and the edit buffer fitted to it before the pane decides what it shows: an edit that has
        // no shaped text yet (a row switched to under a full-height drawer) is shaped by now, so its first frame draws it.
        let held = self.frame_shows(preview_rect);
        // Under the overview the pane is laid out and scrolled as what it holds, and none of that is drawn.
        let crate::ui::preview::layout::PreviewShows { fatal: show_fatal, png: show_png, edit: show_edit, md: show_md, canvas: show_canvas, web: show_web, coming: _ } =
            if self.overview_wanted() { Default::default() } else { held };
        let (caption_draw, image_rect, png_rect) = self.layout_figure(preview_rect, show_png);
        let md_rect = self.layout_markdown(preview_rect, cell_w, cell_h);
        // The drawer's rectangles come back from its layout, so they are this frame's.
        cell_backs.extend(self.layout_drawer_px(cells_to_px, repl_scrollback_cells, repl_window, repl_cells));
        let cell_backs = self.brushes.prepare_backs(&cell_backs, &self.gpu)?;
        self.rebuild_fatal_if_shown(show_fatal);
        let preview_scroll_px = self.clamp_preview_scroll(held.edit, md_rect, preview_rect);
        // The edit's selection and its cursor are drawn under the glyphs, the bar over the bands.
        let (edit_bands, edit_bar) = if show_edit {
            (self.edit_selection_rects(preview_rect, preview_scroll_px), self.edit_cursor_rect(preview_rect, preview_scroll_px))
        } else {
            (Vec::new(), None)
        };
        let media_paint_targets = self.prepare_media(held.md, md_rect, preview_rect, preview_scroll_px);
        let (scalebar_draw, media_paint_targets) = self.prepare_preview_text(lines, media_paint_targets,
            preview_rect, image_rect, png_rect, md_rect, preview_scroll_px, show_md, show_edit, show_fatal, &caption_draw)?;
        let (help_overlay_rect, dialog_rect, overlay_lines) = self.prepare_overlays()?;
        let overview_rect = cells_to_px(self.overview_cells().0);
        self.place_views(show_web, preview_rect, overview_rect, dialog_rect.is_some(), help_overlay_rect);
        self.place_widgets_page(cells_to_px(repl_cells), dialog_rect.is_some(), help_overlay_rect);
        self.pdf_select.set_cover(help_overlay_rect);
        let covered = dialog_rect.is_some() || self.focus_prompts.prompt().is_some() || self.workspace_picker.is_some();
        self.check_returned_file(began, if covered { Default::default() } else { preview_cells });
        let prepared = std::time::Instant::now();
        let frame = self.gpu.acquire_frame()?;
        let drawable = std::time::Instant::now();

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .gpu.device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("sot-frame"),
            });

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear+preview+text"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.gpu.clear_color()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            self.paint_cell_backs(&mut rpass, &cell_backs)?;
            self.paint_preview_png(&mut rpass, png_rect, image_rect)?;
            self.paint_canvas(&mut rpass, show_canvas, image_rect)?;
            self.paint_figure_bands(&mut rpass, image_rect, preview_rect, &scalebar_draw, &caption_draw)?;
            self.paint_monitor_chart(&mut rpass)?;
            self.paint_repl_figures(&mut rpass)?;
            self.paint_chat_thumbs(&mut rpass)?;
            self.paint_widget_pictures(&mut rpass)?;
            self.paint_code_panels(&mut rpass, show_md, preview_rect, md_rect, preview_scroll_px)?;
            self.paint_text_selections(&mut rpass, llm_selection, show_md, show_png, edit_bands, edit_bar)?;
            self.paint_media_blocks(&mut rpass, preview_rect, media_paint_targets)?;
            self.paint_strike_lines(&mut rpass, show_md, preview_rect, md_rect, preview_scroll_px)?;
            self.paint_brand(&mut rpass, strip_logo_rects)?;
            self.paint_chrome_text(&mut rpass, border_rects_by_color)?;
            self.paint_overlays(&mut rpass, help_overlay_rect, dialog_rect, overlay_lines)?;
        }
        #[cfg(all(test, feature = "test-pane-timing"))]
        if presentation_candidate.is_some() && super::native_pane_tests::take_candidate_frame_failure() {
            return Err(anyhow::anyhow!("fixture: candidate frame failed before present"));
        }
        let (readback, capture_target, capture_now, selfie_target) = self.stage_frame_capture(&mut encoder, &frame);
        let encoded = std::time::Instant::now();
        self.gpu.queue().submit(std::iter::once(encoder.finish()));
        let submitted = std::time::Instant::now();
        frame.present();
        self.agent_pane.live_frame_presented(std::time::Instant::now());
        // A reply bar this frame laid out whole has now been shown: its wait before Enter begins here.
        self.reply_bar_presented(std::time::Instant::now());
        if let Some(candidate) = presentation_candidate {
            self.log_presentation(candidate, [began, prepared, drawable, encoded, submitted]);
        }
        self.acknowledge_presented_result();
        self.ack_presented_lines(owed_drawn, owed, owed_line, leaving_drawn);
        self.canvas.trim();
        self.finish_frame_capture(readback, capture_target, capture_now, selfie_target);
        self.capture.count_frame();
        self.pacer.drawn(std::time::Instant::now());
        Ok(())
    }

    pub(in crate::ui) fn frame_upkeep(&mut self) {
        let requests = self.layout_help.take_startup_requests();
        layout_help::start_pending(requests, self);

        self.drain_events();
        for url in self.drain_home_view() {
            crate::ui::home_drive::open_outside(&url);
        }
        self.drain_pane_view();
        for url in self.drain_overview_view() {
            crate::ui::home_drive::open_outside(&url);
        }
        self.drain_widgets_view();
        self.after_a_question();
        self.sync_pane_web();
        self.sync_overview();
        self.sync_widgets_page();
        self.settle_svg_draws();
        self.settle_widget_pictures();
        self.reconcile_selection_share();
        self.report_shown(std::time::Instant::now());
        // Prune finished status-change flashes; while any is still fading,
        // mark dirty so the frame loop keeps animating it (the fast-repaint
        // cadence is armed in `about_to_wait`).
        if self.prune_expired_flashes(std::time::Instant::now()) {
            self.pacer.mark_dirty();
        }
        self.reflow_markdown_preview();
        self.fire_settled_cursor();
        self.run_harness_one_shots();
        self.walk_start_path();
    }

    pub(in crate::ui) fn reflow_markdown_preview(&mut self) {
        // Coalesced reflow: one MathRendered (or a burst) sets
        // a reflow; we rebuild the shaped buffer here so the walk pulls
        // the freshly-cached SVG dims when sizing per-block placeholders.
        // Markdown-only by construction — non-markdown previews don't go
        // through the math walk.
        if self.md_media.take_reflow() {
            if let Some((mime, bytes)) = self.preview_source.source_copy() {
                if mime == "text/markdown" || mime == "text/x-markdown" {
                    self.render_preview(&mime, &bytes, true);
                }
            }
        }
    }

    fn fire_settled_cursor(&mut self) {
        // Debounce nav-driven backend round-trips on cursor-settle. User-
        // reported: hold-to-scroll generated hundreds of `preview.get` /
        // `concept.read` / `file.parse` requests per second, saturating
        // the SSH tunnel and pushing wgpu through enough rapid-fire
        // preview blob rasterisation that the AMD driver overlay fired.
        // Cascade: tunnel saturation → transport reconnect → hello-time
        // `tree.root` re-fire → cursor reset to row 0. The fires below
        // ship the cursor-driven traffic, so
        // suppressing them until the cursor sits still for
        // `NAV_FIRE_DEBOUNCE` makes hold-to-scroll free.
        let cursor_now = (self.nav.mode(), self.nav.tree().selected());
        if !self.nav_cursor.settled(cursor_now, NAV_FIRE_DEBOUNCE) {
            // Mark dirty so `about_to_wait` reschedules a redraw at the
            // frame boundary; on each subsequent redraw the elapsed
            // check passes once the user settles, then the fires go
            // through. ~10 cheap no-op redraws per settle, which is
            // dwarfed by the per-row backend traffic we're skipping.
            self.pacer.mark_dirty();
        } else {
            self.maybe_fire_concept_read();
            self.maybe_fire_preview();
        }
    }

    fn run_harness_one_shots(&mut self) {
        // Drive `--auto-expand` exactly once, after the initial selection
        // has been applied (i.e., the first TreeRoot landed).
        // We clear the flag whether or not the expansion request actually
        // queued — a no-op row (leaf or already expanded) doesn't deserve
        // a retry loop.
        let ready = self.nav_cursor.initial_selection_done() && !self.nav.tree().rows().is_empty();
        if self.startup.take_auto_expand(ready) {
            self.try_expand_selected();
        }
        // `--auto-pin`: drive C2 toggle once the cursor selection has
        // landed. Same gating as `--auto-expand`. Pinning a row whose
        // id doesn't start with `files:` is a `toggle_pin` no-op; the
        // flag still clears so we don't churn.
        if self.startup.take_auto_pin(ready) {
            self.toggle_pin();
        }
        // `--demo-repl-eval`: one-shot self-submit once the workspace is
        // live (same gating as the other harness one-shots). Replaces the
        // draft and submits without moving scroll, then shows the REPL
        // drawer so the capture includes it.
        if let Some(code) = self.startup.take_demo_repl_eval(ready) {
            self.submit_demo_repl_input(code);
            self.layout_help.show_demo_repl();
        }
        // `--demo-function-methods` chain: once the target function row
        // appears in the tree (after the col-2 splice has landed),
        // position cursor on it and fire the methods request. Single-fire
        // by clearing the pending tuple.
        if let Some(target_id) = self.startup.demo_function_target() {
            if let Some(idx) = self.nav.tree().rows().iter().position(|r| r.node.id == target_id) {
                self.nav.select(idx);
                self.try_expand_selected();
                self.startup.finish_demo_function();
            }
        }
    }

    fn walk_start_path(&mut self) {
        // `--start-path` walk (files mode): land the cursor on the target
        // file, expanding one collapsed ancestor directory per tree update
        // on the way down. Once the cursor is on the file row, the normal
        // cursor-tracking passes above (concept.read / preview / file.parse)
        // fire exactly as they would for a user host-2 — which is the
        // point: `--capture-preview` only fires preview.get, but the
        // concept panel and drift badge key off the cursored row.
        if let Some(path) = self.startup.start_path().map(str::to_owned) {
            let target_id = format!("files:{path}");
            if let Some(idx) = self.nav.tree().rows().iter().position(|r| r.node.id == target_id) {
                self.nav.select(idx);
                self.startup.finish_start_path();
            } else {
                // Deepest ancestor directory that exists in the tree but is
                // still collapsed. (Ancestors appear top-down, so the last
                // match is the frontier of the walk.)
                let mut prefix = String::new();
                let mut frontier: Option<usize> = None;
                for seg in path.split('/') {
                    if !prefix.is_empty() {
                        prefix.push('/');
                    }
                    prefix.push_str(seg);
                    if prefix == path {
                        break; // the file itself is handled above
                    }
                    let anc_id = format!("files:{prefix}");
                    if let Some(idx) = self
                        .nav.tree()
                        .rows()
                        .iter()
                        .position(|r| r.node.id == anc_id && !r.expanded)
                    {
                        frontier = Some(idx);
                    }
                }
                if let Some(idx) = frontier {
                    let anc_id = self.nav.tree().rows()[idx].node.id.clone();
                    // Fire once per frontier; `expanded` flips only when the
                    // children splice lands, so gate re-fires on the memo.
                    if self.startup.start_path_fired() != Some(anc_id.as_str()) {
                        self.nav.select(idx);
                        if self.try_expand_selected() {
                            self.startup.note_frontier_fired(anc_id);
                        } else {
                            // Not expandable (leaf / no children): the path
                            // can't be reached — stop walking rather than
                            // retry every redraw.
                            tracing::warn!(%path, %anc_id, "--start-path dead end — ancestor not expandable");
                            self.startup.finish_start_path();
                        }
                    }
                }
                // No ancestor row yet (root still loading): stay pending;
                // the next tree update re-enters this block.
            }
        }
    }

    fn ack_presented_lines(
        &mut self,
        owed_drawn: bool,
        owed: Vec<(HostKey, u32)>,
        owed_line: Option<String>,
        leaving_drawn: bool,
    ) {
        if owed_drawn {
            for (k, n) in &owed {
                self.leases.notice_seen(k, *n);
            }
            if self.leaving.is_none() {
                self.not_ended_shown = owed_line.map(|l| (l, std::time::Instant::now() + NOTIFY_STICKY));
            }
        }
        // The leaving line holds from the frame that presents it, and only
        // then are its counts acked.
        if leaving_drawn {
            if let Some(l) = self.leaving.as_mut() {
                for (h, n) in l.presented(std::time::Instant::now()) {
                    self.leases.notice_seen(&h, n);
                }
            }
        }
    }
}
