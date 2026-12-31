//! Switching the window to another session row: the cycle hotkey and the one switch every path goes through.

use super::*;

impl State {
    /// `switch_to_workspace` to a row already resolved, with its answer.
    pub(in crate::ui) fn switch_to_resolved_workspace(
        &mut self,
        target: ResolvedWorkspace,
        person_driven: bool,
    ) -> bool {
        let attachment = match target.attachment() {
            Ok(attachment) => attachment,
            Err(reason) => {
                self.refuse_result(&reason);
                return false;
            }
        };
        self.switch_to_workspace(
            target.row_key().0.clone(),
            target.slug(),
            attachment,
            person_driven,
        )
    }

    /// Cycle to the next or previous workspace in `workspace_slugs`
    /// order — the UNION across every connected host (ADR 0042 L2a), so
    /// cycling can cross hosts. `direction = +1` walks forward
    /// (Shift+Right), `-1` walks backward (Shift+Left). Wraps at both
    /// ends. Resolves the *current* position by matching BOTH
    /// `active_host` and the current slug (`active_workspace_id`, falling
    /// back to `default_workspace_slug` for "we're on the default
    /// workspace") — a bare-slug match alone would be ambiguous the
    /// moment two hosts share a slug. No-op until `workspace.list` has
    /// populated the cache, and a no-op when there's only one workspace
    /// registered (nothing to cycle to). Routes through
    /// `switch_to_workspace` so all the snapshot / repaint / BL-retarget
    /// machinery fires the same way it does for Sessions-Enter.
    ///
    /// `person_driven` is the caller's own provenance, carried through
    /// rather than assumed (2026-09-08 review, finding 3): the real
    /// Shift+Left/Right keyboard handler passes `true`; the FE
    /// command-file dispatch (`FeCommand::CycleWs`, someone else driving
    /// the view) and the `--capture-cycle` test/demo simulation both pass
    /// `false`. Previously this was hardcoded `true` below, so ANY caller
    /// — including the command file — could forge the ADR-0044 "a person
    /// stayed on this view" dwell signal.
    pub(in crate::ui) fn cycle_workspace(&mut self, direction: i32, person_driven: bool) {
        let Some((next_host, next_slug)) = self.row_presentation.next_row(
            direction, self.selected.host(), self.selected.workspace_id().as_deref(),
        ) else {
            return;
        };
        self.step_to_strip_row(&next_host, &next_slug, direction, person_driven);
    }

    /// The first-session and last-session keys: switch to the first or the last session, in the strip's shown order, of the
    /// shown session's computer's block; nothing when it is there already or when no session is shown. Never leaves the
    /// block. The switch is the cycle keys' (`step_to_strip_row`). Returns
    /// whether a row was named to go to; the key's label is shown only then.
    pub(in crate::ui) fn go_to_strip_end(&mut self, last: bool, person_driven: bool) -> bool {
        let Some((host, slug)) = self.row_presentation.end_row(
            last, self.selected.host(), self.selected.workspace_id().as_deref(),
        ) else {
            return false;
        };
        self.step_to_strip_row(&host, &slug, if last { 1 } else { -1 }, person_driven);
        true
    }

    /// The next-posts key: switch to the next session whose channel has new posts (`next_with_posts`), by the cycle's own
    /// step, and show its Chat drawer where the key was pressed (the caller's). With no count anywhere nothing is switched and
    /// the status line says so; a session whose row cannot be resolved or attached is refused with its reason on the status
    /// line and the key opens nothing. Returns whether the key went to a session (the shown one, or one it switched to); the
    /// key's label is shown only then.
    pub(in crate::ui) fn go_to_next_posts(&mut self, person_driven: bool) -> bool {
        let posts: Vec<u16> = self.strip_posts().iter().map(|p| p.posts).collect();
        let keys = self.row_presentation.keys();
        let shown = self.row_presentation.selected_key(self.selected.host(), self.selected.workspace_id().as_deref())
            .and_then(|key| keys.iter().position(|k| *k == key));
        let Some(at) = crate::ui::drawer::chat::next_with_posts(&posts, shown) else {
            self.status.set("no session has new Slack posts");
            self.window.request_redraw();
            return false;
        };
        if shown == Some(at) {
            return true;
        }
        let (host, slug) = keys[at].clone();
        self.step_to_strip_row(&host, &slug, 1, person_driven)
    }

    /// The step both the cycle and the end keys take to a row of the strip: resolve it, flick the wheels toward it, and
    /// switch as every switch does. Whether it switched: a row that cannot be resolved or attached is refused, with its
    /// reason, and nothing changes.
    fn step_to_strip_row(&mut self, host: &HostKey, slug: &str, direction: i32, person_driven: bool) -> bool {
        let target = match self.row_directory.resolve(host, slug) {
            Ok(target) => target,
            Err(reason) => {
                self.refuse_result(&reason);
                return false;
            }
        };
        if let Err(reason) = target.attachment() {
            self.refuse_result(&reason);
            return false;
        }
        // Flick the brand wheels in the direction of travel (forward = CW). The
        // per-frame decay + redraw live in the bottom-strip block; nudge the
        // event loop so the spin animates even if nothing else is dirty.
        self.strip_motion.flick(direction);
        self.pacer.mark_dirty();
        self.window.request_redraw();
        self.switch_to_resolved_workspace(target, person_driven);
        true
    }

    /// Carry out `RowDirectory::leave`: switch, as any switch does, to the neighbor it names. With no neighbor, or one
    /// that cannot be attached, the view goes to the host's default row, which a destroy never removes; a default row
    /// with no attachment shows an empty pane (`retarget_workspace`). Not a person's choice: blue is left as-is. With
    /// `cursor_stays` the Projects tree's cursor is on the row of the project's chat that ended, which stays there as an ended
    /// one: this is the one change of the shown session the cursor does not follow. What the person goes on typing was for
    /// `ended`, the session that is gone: the keys leave the agent pane and the preview for
    /// the navigation pane, and until the person acts no text reaches the session shown now (`TypingBurst`), but where the pane
    /// that had the keys is not the session's own. Whether the window went on: a move that is refused says why, and is none.
    pub(in crate::ui) fn apply_leave(&mut self, host: HostKey, leave: Leave, cursor_stays: bool, ended: String) -> bool {
        let target = match leave {
            Leave::Stay => return false,
            Leave::To((h, slug)) => self.row_directory.resolve(&h, &slug).ok().filter(|t| t.attachment().is_ok()),
            Leave::NoSession => None,
        };
        self.focus_prompts.session_gone();
        let (before, setup) = (self.help_context(), self.chat.in_setup());
        // The gone row's screen is not held under the next row's chrome while its client attaches.
        self.agent_pane.show_no_attachment();
        let shown = match target {
            Some(target) => self.show_workspace(target.row_key().0.clone(), target.slug(), target.attachment().ok().flatten(), false),
            None => self.show_workspace(host, None, None, false),
        };
        if !shown {
            return false;
        }
        if cursor_stays {
            let _ = self.projects.end_wait();
        } else {
            self.projects_follow_shown_session();
        }
        let now = self.help_context();
        // What is not the session's goes on: the one shell of the Terminal drawer, a question that is not about the session's files
        // and the Chat's Connect step.
        let own = now.pane == before.pane && match now.pane {
            help::Pane::Terminal => true,
            help::Pane::Chat => setup && self.chat.in_setup(),
            _ => before.prompt && now.prompt,
        };
        if !own {
            // A page hears the typing itself, and the next session's, or the overview, can come up in the preview.
            let page = now.pane == help::Pane::Preview && !now.editing && !(before.overview && now.overview);
            if now.pane == help::Pane::Agent || page {
                self.set_focus(PaneFocus::NavTree);
            }
            self.typing_burst.session_ended(ended.clone());
        }
        self.status.set(format!("{ended} has ended; {}", self.shown_now()));
        true
    }

    /// The session `slug` of `host` as it is listed: its label, else its slug.
    pub(in crate::ui) fn listed_name(&self, host: &HostKey, slug: &str) -> String {
        let row = self.row_directory.rows(host).into_iter().flatten().find(|w| w.slug == slug || w.workspace_id == slug);
        row.map(|w| w.label.clone()).filter(|label| !label.is_empty()).unwrap_or_else(|| slug.to_string())
    }

    /// Which session the window shows, in the words of the status line.
    pub(in crate::ui) fn shown_now(&self) -> String {
        match self.selected.workspace_id() {
            Some(slug) => format!("{} is shown now", self.listed_name(self.selected.host(), slug)),
            None => "no session is shown now".to_string(),
        }
    }

    /// Clean up per-workspace snapshot maps so a recreated workspace with the same slug doesn't inherit stale
    /// UI/REPL state; the tree slots, the web pages it showed last and row metadata go with them. The key is `(host, slug)` as given: a row that is
    /// destroyed is never a default row, and collapsing its slug against the selected computer's default slug would
    /// purge another computer's default row.
    pub(in crate::ui) fn forget_destroyed_row_views(&mut self, host: &HostKey, slug: &str) {
        let ws_key: WsKey = (host.clone(), slug.to_string());
        self.parked_views.forget(&ws_key);
        self.repl_model.forget_destroyed_row(&ws_key);
        self.nav.purge_workspace(&ws_key);
        self.pane_web_event(crate::ui::preview::web::Event::Closed(ws_key.clone()));
        self.row_presentation.forget_destroyed_metadata(&ws_key);
    }

    /// Single entry point for "switch the chrome's active workspace".
    /// Drives the full snapshot/restore dance from one place so the
    /// Sessions-Enter handler, the workspace-create handler, and the
    /// future cycle-hotkey all behave identically.
    ///
    /// Steps:
    /// 1. Snapshot the *leaving* workspace's UI so a switch-back is
    ///    instant.
    /// 2. Set `active_workspace_id` to the new slug (`None` = default).
    /// 3. Retarget the BL pty to the new workspace's tmux session.
    /// 4. Try to restore from the entering workspace's snapshot —
    ///    if hit, the chrome repaints from cached state and no wire
    ///    request fires.
    /// 5. Otherwise: clear transient view state (so the leaving
    ///    workspace's preview doesn't bleed), fire `tree.root` against
    ///    the new workspace, and refresh `workspace.list` so the
    ///    Sessions row's `kernel_running` badge stays current.
    /// 6. Persist `last_workspace_id` (and the resumed mode/target)
    ///    for the next launch.
    ///
    /// A listed row is attached by its session_name from workspace.list; neither a slug nor a session name is derived from the other.
    /// A create reply can supply its stored name before the next list arrives.
    /// Without a supplied name, resolve the host's current list before switching.
    ///
    /// `host` (ADR 0042 L2a) is the row/event's own connection — set as
    /// `active_host` FIRST, before anything below fires a request, so
    /// every `self.send(...)` in this function and in the
    /// `attach_session_to_bl` it calls already routes to the NEW host.
    /// This is the one choke point: callers don't need `send_to`.
    ///
    /// `read` is `true` only for the two person-driven switches
    /// (Sessions-Enter, Shift+Left/Right cycling) — it rides the
    /// `workspace.activate` signal below and tells the daemon a person
    /// looked at this workspace, clearing a `done` row's blue (ADR 0044).
    /// Every other caller (agent-driven `switch`, cross-workspace
    /// `--urgent` preview, `workspace.create`'s auto-switch, the move off a
    /// destroyed row) passes `false`.
    ///
    /// Whether the window now shows the row: one that cannot be resolved or
    /// attached is refused with its reason and nothing changes, so a caller
    /// that goes on to give the shown session's agent the keys asks first.
    pub(in crate::ui) fn switch_to_workspace(
        &mut self,
        host: HostKey,
        slug: Option<String>,
        session_name: Option<String>,
        person_driven: bool,
    ) -> bool {
        let shown = self.show_workspace(host, slug, session_name, person_driven);
        if shown {
            self.projects_follow_shown_session();
        }
        shown
    }

    /// `switch_to_workspace` but for the Projects tree's cursor, which is left where it is.
    fn show_workspace(&mut self, host: HostKey, slug: Option<String>, session_name: Option<String>, person_driven: bool) -> bool {
        let (slug, session_name) = match session_name {
            Some(name) if !name.is_empty() => (slug, Some(name)),
            Some(_) => {
                self.refuse_result("listed workspace has no attachment target");
                return false;
            }
            None => {
                let target = match self.row_directory.resolve(
                    &host,
                    slug.as_deref().unwrap_or(""),
                ) {
                    Ok(target) => target,
                    Err(reason) => {
                        self.refuse_result(&reason);
                        return false;
                    }
                };
                let attachment = match target.attachment() {
                    Ok(attachment) => attachment,
                    Err(reason) => {
                        self.refuse_result(&reason);
                        return false;
                    }
                };
                (target.slug(), attachment)
            }
        };
        if person_driven {
            self.person_acted();
        }
        let previous = self.active_ws_key();
        let old_tree_key = self.retarget_workspace(host, slug, session_name, person_driven);
        let restored = self.restore_entering_workspace(person_driven);
        // The Projects tree is the window's, with the shown session's own row in it: a switch made there stays there, whatever
        // mode the entered session was left in, and the caller moves the cursor to its row (`projects_follow_shown_session`).
        if old_tree_key.0 == Mode::Projects {
            self.nav.set_mode(Mode::Projects);
        }
        if restored && previous != self.active_ws_key() && self.shown_return_file().is_some() { self.preview_requests.arm_return(); }
        self.md_media.defer_next();
        self.load_entering_tree(old_tree_key);
        // Refresh the workspace list so kernel_running / new rows stay
        // current — cheap and not user-facing if Sessions mode isn't
        // visible. The reply just updates the cached registry view.
        let _ = self.send(crate::net::transport::OutgoingReq::WorkspaceList);
        // Update the connection status now so the chrome reflects the
        // new workspace immediately. The attach_session_to_bl call above
        // briefly sets a transient "attached · …" message; rebuild
        // *after* that so the persistent label wins. The next workspace
        // .list response will refresh it again (kernel_running may flip).
        self.rebuild_connection_status();
        self.persist_resume_state();
        self.consume_pending_nav_badge(restored);
        self.window.request_redraw();
        true
    }

    fn retarget_workspace(
        &mut self,
        host: HostKey,
        slug: Option<String>,
        session_name: Option<String>,
        person_driven: bool,
    ) -> TreeKey {
        self.shaped.clear_selection();
        self.snapshot_current_workspace_ui();
        self.snapshot_current_workspace_repl();
        // The departing tree's key, computed while (mode, workspace) still
        // describe what `self.tree` holds. The swap itself runs after the
        // snapshot-restore below has settled the entering mode.
        let old_tree_key = self.active_tree_key();
        // A disconnect line carried for the computer left describes no row shown now.
        if host != *self.selected.host() {
            self.status.end_carry();
        }
        self.status.end_session_words();
        self.selected.select(host, slug.clone());
        self.row_presentation.select_host_default(&self.row_directory, self.selected.host());
        // (round 2, finding 14): project the declaration
        // into the status line HERE too, not only in `drain_events`'s own
        // `Connected` handling — switching to a host that is ALREADY
        // connected fires no new `Connected` event, so without this
        // the status line kept showing whatever the PREVIOUSLY active host
        // had declared until its own next reconnect.
        self.active_link.relabel(host_label(&self.hosts.declared_host, self.selected.host()).to_string());
        // ADR 0042 L2a: preview_fatal is a lazily-rebuilt PROJECTION of
        // hello_refused for whichever host is active (rebuild_fatal_overlay
        // only refills it when it's None) -- an active-host switch must
        // invalidate it, or a stale overlay built for the DEPARTING host
        // could keep showing (or a real refusal on the ENTERING host could
        // stay hidden behind an empty cached buffer) until something else
        // happens to clear it.
        self.shaped.clear_fatal();
        // `workspace.activate`, fired UNCONDITIONALLY before the cache-dependent work below (a fully cached restore,
        // or a switch to the default row, sends nothing else): the one signal the daemon's `preview.changed` filter
        // can count on (Codex review). The selected host is already the new one, so a cross-host switch reaches it.
        if let Err(e) = self.send(crate::net::transport::OutgoingReq::WorkspaceActivate {
            workspace_id: slug.clone(),
            read: false,
        }) {
            tracing::warn!(error = %e, "drop workspace.activate on switch — channel closed");
        }
        // ADR 0044 dwell: a PERSON's switch arms a 10 s read mark for this
        // exact view; any switch (person or not) replaces it, so only a row
        // the user stayed on gets `read: true` (sent from `fire_due_read_mark`).
        self.selected.arm_read_mark(person_driven, std::time::Instant::now());
        // A workspace change invalidates any one-shot reveal armed for the
        // PREVIOUS workspace. Its `tree.root` reply is dropped by the TreeRoot
        // workspace guard WITHOUT consuming `pending_switch_reveal`, so a stale
        // target would otherwise be picked up by the NEW workspace's root reply
        // and drive the cursor/preview to a same-relative-path file in the
        // wrong project (Codex review 2026-07-15). The first-visit badge-consume
        // below re-arms it for the new workspace when one is pending.
        self.reveal.cancel_root();
        // The in-flight deep-reveal bookkeeping is likewise the DEPARTING
        // workspace's: its awaited parent_id names a row in the departing
        // tree, and a same-string parent in the entering tree is a different
        // node. Clearing here is also what lets the TreeChildren park branch
        // skip abort logic entirely — an armed reveal's awaited parent always
        // belongs to the ACTIVE key.
        self.reveal.abort();
        // Leaving abandons the result attempt that owned the reveal; coming back starts a new one.
        self.result_ledger.release_reveal();
        // The preview-follow hold is the departing reveal's too: it names a
        // node id in the OLD workspace's tree, and the same id exists in
        // most projects (files:README.md) — left armed, it would suppress
        // the ENTERING workspace's cursor-follow preview until the user
        // moved the cursor (blank preview on switch).
        self.preview_requests.leave_row();
        // A notice is about the row left.
        self.preview_notice.clear();
        if let Some(target) = session_name {
            // The selected host was just set to `host` above, before
            // anything in this function fired a request — correct BY
            // CONSTRUCTION, not a default (see `attach_session_to_bl`'s
            // own doc).
            self.attach_session_to_bl(self.selected.host().clone(), target);
        } else {
            // A row with no attachment shows an empty pane, never the row just left.
            self.agent_pane.show_no_attachment();
        }
        old_tree_key
    }

    fn restore_entering_workspace(&mut self, person_driven: bool) -> bool {
        let key = self.active_ws_key();
        // Restore REPL state independently of the UI snapshot — they
        // travel in parallel and either may be missing (e.g. a first
        // visit to a workspace whose UI is already cached has no REPL
        // snapshot yet).
        let _ = self.restore_workspace_repl(&key);
        // A row with no installed preview shows no text: the row left never shows under this row's title, whether
        // this is a first visit, a restore without bytes, or bytes that fail to render.
        self.clear_preview_text();
        let restored = self.restore_workspace_ui(&key, person_driven);
        if !restored {
            // First visit — start from a clean slate.
            self.nav.set_mode(Mode::Files);
            self.preview_requests.forget_fired();
            self.nav_cursor.restore_pin(None);
            // Same invariant as the snapshot restore: a first-visited
            // workspace must not inherit the departing workspace's source,
            // its node, its calibration (a stale nm/px until the next wire
            // reply) or its markdown origin (THIS workspace's first figure
            // fetch resolved against the WRONG project) — nor its
            // figure_failed, which would collapse figures that are
            // perfectly healthy here.
            self.preview_source = Default::default();
            self.pages.set_page(None);
            self.figures.clear_failed();
            self.raster.hide();
            self.concept.clear();
            self.preview_requests.reset_concept_follow();
            self.drift.clear();
            self.editor.close();
            self.ink.restore(Default::default());
            self.pdf_select.forget();
            self.enter_row_drawer(RowDrawer::default(), person_driven);
        }
        restored
    }

    fn load_entering_tree(&mut self, old_tree_key: TreeKey) {
        // Swap the nav tree through the store now that the entering mode is
        // settled (snapshot-restored, Files for a first visit, or Projects kept). The
        // departing view parks under its own key; the entering (mode, ws)
        // slot — if one was parked — comes back. A slot can only hold its
        // own key's tree, so the old foreign-tree detect-and-refire dance
        // (Codex R5/R6) has nothing left to detect.
        let new_tree_key = self.active_tree_key();
        self.swap_active_tree(old_tree_key, new_tree_key);
        // First visit to this (mode, workspace) — nothing parked — so fire
        // the mode's loader to fill the empty view.
        if self.nav.tree().rows().is_empty() {
            match self.nav.mode() {
                Mode::Files => {
                    self.ask_files_root("workspace switch (empty Files slot)");
                }
                Mode::Modules => {
                    tracing::info!("project.scan requested: workspace switch (empty Modules slot)");
                    let generation = self
                        .next_project_scan_gen(self.selected.host().clone(), self.selected.workspace_id().clone());
                    if let Err(e) = self.send(crate::net::transport::OutgoingReq::ProjectScan {
                        workspace_id: self.selected.workspace_id().clone(),
                        generation,
                    }) {
                        tracing::warn!(error = %e, "drop project.scan after workspace switch");
                    }
                }
                // Global scopes don't depend on the workspace; an empty view
                // here just means they were never loaded this session.
                // ADR 0042 L2a codex review, item A: same fan-out as
                // enter_mode's Sessions arm — the tree spans every host.
                Mode::Sessions => {
                    for (host, _) in &self.conns {
                        let _ = self.send_to(host, crate::net::transport::OutgoingReq::WorkspaceList);
                    }
                }
                Mode::Hosts => {
                    self.populate_hosts_tree();
                    self.select_active_host();
                }
                // Only a switch made in it ends in it, and its rows were made when it was entered.
                Mode::Projects => {}
            }
        } else if self.nav.mode() == Mode::Files {
            // Revisit: the parked Files tree came back as it was left, and
            // nothing could have updated it meanwhile (watcher refreshes
            // reach only the active view). Re-list its open dirs so files
            // created in this workspace while it was parked appear — same
            // shape as the mode-return refresh in `enter_mode`.
            self.refresh_restored_files_tree();
        }
        self.read_unpreviewed_files();
    }

    fn consume_pending_nav_badge(&mut self, restored: bool) {
        // Badge floor (ADR 0025 §1): if we just switched to a workspace that
        // has an owed `nav.preview` result, start an attempt at showing it.
        // The owed entry stays until the cursor, the installed preview and a
        // successful presentation of that file have all arrived.
        let Some(target) = self.active_result_workspace() else {
            return;
        };
        // Starting a matching result attempt keeps the badge until presentation acknowledges it.
        let Some(AttemptStart {
            id: attempt,
            node_id,
            preview_gen: generation,
        }) = self.begin_result_attempt(&target) else {
            return;
        };
        // Through the store seam: a restored Modules view parks and its Files slot comes in.
        self.force_files_mode();
        let (fit_w, fit_h) = self.preview_fit_px();
        if let Err(e) = self.send(crate::net::transport::OutgoingReq::PreviewGet {
            node_id: node_id.clone(),
            workspace_id: self.selected.workspace_id().clone(),
            page: None,
            fit_w,
            fit_h,
            generation,
        }) {
            tracing::warn!(error = %e, %node_id,
                "pending nav.preview: drop preview.get on switch — channel closed, keeping badge");
            self.abandon_result_attempt(&attempt);
            return;
        }
        let path = node_id
            .strip_prefix("files:")
            .unwrap_or(&node_id)
            .to_string();
        self.drive_result_reveal(attempt, node_id, path, target.row_key().1.clone(), restored);
    }
}
