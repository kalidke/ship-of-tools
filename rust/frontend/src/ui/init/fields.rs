//! `State::from_parts`: the struct literal that gives every `State` field its first value, and the
//! `initial_<field>` rules for the fields whose first value depends on the command line or the resume file.

use super::*;

pub(super) struct StartupParts {
    pub(super) evt_rx:
        std::sync::mpsc::Receiver<(crate::net::dial::HostKey, crate::net::transport::IncomingEvt)>,
    pub(super) conns: Vec<(crate::net::dial::HostKey, tokio::sync::mpsc::UnboundedSender<OutgoingReq>)>,
    pub(super) leases: Arc<crate::lease::Leases>,
    pub(super) wake: MainWake,
    pub(super) launch: LaunchInputs,
    pub(super) window: MainWindow,
    pub(super) metrics: CellMetrics,
    pub(super) gpu: GpuSurface,
    pub(super) text_grid: TextGrid,
    pub(super) solid: SolidQuads,
    pub(super) logos: LogoQuads,
    pub(super) preview_png: Option<Quad>,
    pub(super) content: PreviewContent,
    pub(super) harness: bool,
    pub(super) want_terminal_init: bool,
}

impl State {
    #[allow(clippy::too_many_lines, reason = "unpacks the startup parts into the State's fields; predates the 100-line limit")]
    pub(super) fn from_parts(
        event_loop: &ActiveEventLoop,
        cli: &crate::cli::Cli,
        parts: StartupParts,
    ) -> Self {
        let StartupParts {
            evt_rx, conns, leases, wake, launch, window, metrics, gpu, text_grid, solid, logos,
            preview_png, content, harness, want_terminal_init,
        } = parts;
        let LaunchInputs {
            persisted_geom, active_host, resume_matches_last_host, monitor_hub, settings, ..
        } = launch;
        let CellMetrics { scale, cell_h, chrome_origin_x, chrome_origin_y } = metrics;
        let GpuSurface { surface, device, queue, config, surface_format } = gpu;
        let TextGrid { text, cell_w, terminal } = text_grid;
        let SolidQuads {
            quad_pipeline, selection_bg_quad, overlay_back_quad, code_bg_quad, code_border_quad,
            strike_line_quad, scalebar_bar_quad, scalebar_back_quad, caption_back_quad,
            canvas_quad, edit_selection_bg_quad, edit_bar_quad,
        } = solid;
        let LogoQuads { logo_quad, wordmark_quad } = logos;
        let PreviewContent {
            highlight_service, preview_md, md_rect_px, concept_rect_px,
        } = content;
        let (draws_wake, widgets_wake) = (wake.clone(), wake.clone());
        let home_view = crate::ui::home_drive::ViewHolder::of_window(&window, &wake);
        let pane_page = crate::ui::preview::web_drive::PaneView::of_window(&window, &wake, PaneFocus::Preview);
        let overview_page = crate::ui::preview::web_drive::PaneView::of_window(&window, &wake, PaneFocus::Preview);
        let widgets_page = crate::ui::preview::web_drive::PaneView::of_window(&window, &wake, PaneFocus::Repl);
        Self {
            window,
            wake,
            gpu: crate::ui::render::gpu::Gpu::new(surface, device, queue, config, initial_background(surface_format)),
            canvas: crate::ui::render::canvas::Canvas::new(text, terminal, scale, cell_w, cell_h, chrome_origin_x, chrome_origin_y),
            brushes: crate::ui::render::brushes::Brushes::new(
                quad_pipeline, selection_bg_quad, edit_selection_bg_quad, edit_bar_quad, overlay_back_quad, code_bg_quad, code_border_quad,
                strike_line_quad, scalebar_bar_quad, scalebar_back_quad, caption_back_quad, canvas_quad, logo_quad, wordmark_quad,
            ),
            raster: RasterView::new(preview_png),
            ink: Default::default(),
            pdf_select: Default::default(),
            preview_notice: Default::default(),
            shaped: ShapedPreview::new(preview_md, highlight_service, md_rect_px),
            monitor: crate::ui::drawer::monitor::MonitorPane::new(monitor_hub),
            widgets: crate::ui::drawer::widgets::WidgetsPane::new(move || widgets_wake.wake()),
            repl_presentation: ReplPresentation::default(),
            evt_rx,
            status: StatusLine::new("offline · no transport"),
            file_ops: FileOps::default(),
            nav: Navigation::new(initial_mode(
                cli.start_mode.as_deref(),
                persisted_geom.last_mode.as_deref(),
                harness,
            )),
            concept: ConceptSlot::new(concept_rect_px),
            reveal: RevealWalk::default(),
            pages: PageView::default(),
            // Default off; `--start-scalebar` arms it for the headless capture
            // harness (no `b` keypress). Still gated on a present scale at draw.
            overlays: FigureOverlays::new(cli.start_scalebar),
            agent_pane: AgentPane::new(
                initial_bl_pane_target(resume_matches_last_host, &persisted_geom, &active_host)),
            selected: SelectedRow::new(
                active_host,
                initial_active_workspace_id(cli, resume_matches_last_host, &persisted_geom),
            ),
            hosts: crate::net::hosts::HostTable {
                preview_links: Default::default(),
                host_connected: HashMap::new(),
                last_disconnect: HashMap::new(),
                // Filled by `resumed()` from the same `PendingTransport` list
                // `conns` came from, before that list is consumed spawning
                // each host's transport task — empty here only briefly.
                host_transports: HashMap::new(),
                host_resolved_dial: HashMap::new(),
                links: HashMap::new(),
                declared_host: HashMap::new(),
                reconnect_now: Arc::new(tokio::sync::Notify::new()),
            },
            row_directory: RowDirectory::default(),
            row_presentation: RowPresentation::default(),
            active_link: crate::ui::host_view::ActiveLink::new(),
            repl_model: ReplModel::default(),
            chat: drawer::chat::ChatDrawer::default(),
            selection_share: preview::share::SelectionShare::default(),
            shown: preview::shown::ShownReport::default(),
            result_ledger: ResultLedger::default(),
            contrast_dim: cli.contrast_mode == "dim",
            workspace_picker: None,
            parked_views: ParkedViews::default(),
            drift: DriftCheck::default(),
            nav_cursor: NavCursor::new(cli.start_selected, initial_pending_resume_nav(cli)),
            startup: crate::ui::app::startup::StartupScript::new(
                cli.auto_expand,
                cli.auto_pin,
                cli.demo_function_methods.clone(),
                cli.demo_repl_eval.clone(),
                cli.start_path.clone(),
            ),
            conns,
            leases,
            not_ended_shown: None,
            leaving: None,
            last_declared_sessions: None,
            capture: crate::ui::render::capture_run::CaptureRun::new(
                cli.capture.clone(),
                cli.capture_preview.clone(),
                cli.capture_delay_ms,
                cli.capture_cycle,
            ),
            ephemeral: cli.ephemeral || cli.capture.is_some(),
            should_exit: false,
            exit_deadline: ExitDeadline::new(),
            last_key: None,
            battery: BatteryGauge::default(),
            update_mark: UpdateMark::new(harness),
            hub_link_marks: Default::default(),
            projects: Default::default(),
            home: crate::ui::home::HomeBase::new(),
            home_view,
            pane_web: crate::ui::preview::web::PaneWeb::new(pane_page.available()),
            pane_page,
            overview: Default::default(),
            overview_page,
            widgets_web: Default::default(),
            widgets_page,
            post_counts: Default::default(),
            home_slot_hosts: Default::default(),
            pacer: crate::ui::app::pacing::FramePacer::new(),
            strip_motion: Default::default(),
            focus_prompts: FocusPrompts::new(initial_focus(cli)),
            typing_burst: Default::default(),
            held_press: Default::default(),
            md_media: MarkdownMedia::default(),
            pane_rects: PaneRects::default(),
            pointer: Default::default(),
            layout_help: LayoutHelp::new(initial_drawer(cli, want_terminal_init), cli.start_maximized, cli.start_help, cli.start_help_peek),
            nav_spill: NavSpill::default(),
            bindings: load_keybindings(),
            settings: settings.for_harness(harness),
            monitor_aspect: initial_monitor_aspect(event_loop),
            term_drawer: crate::ui::drawer::terminal::drawer::TerminalDrawer::new(),
            relaunch_flag: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            presence: Default::default(),
            control: ControlChannel::default(),
            reply_bar: ReplyBar::default(),
            #[cfg(all(test, feature = "test-window-progress"))]
            native_progress: native_progress_ledger(),
            editor: Editor::default(),
            hello_refused: Default::default(),
            figures: FigureStore::default(),
            svg_draws: preview::image::svg_draws::SvgDraws::new(
                preview::image::svg_draws::QUEUED_BYTES,
                move || draws_wake.wake(),
                Arc::new(preview::image::svg_run::draw_in_own_child),
            ),
            svg_preview: Default::default(),
            // ADR 0035: each host's `Connected` evt (remote + proxy) adds it
            // here; `resumed()` spawns the listener manager.
            proxies: crate::ui::proxy_arms::ProxyArms::default(),
            preview_source: Default::default(),
            preview_requests: preview::requests::PreviewRequests::default(),
        }
    }
}

fn initial_background(surface_format: wgpu::TextureFormat) -> wgpu::Color {
    clear_color_for_surface(SURFACE_SRGB, surface_format.is_srgb())
}

fn initial_bl_pane_target(
    resume_matches_last_host: bool,
    persisted_geom: &crate::ui::persist::resume::GlobalState,
    active_host: &HostKey,
) -> Option<(HostKey, String)> {
    // Restored BL target so the first pty.open re-attaches to
    // wherever the last session left off. None → DEFAULT (sot-llm).
    // Only restored when we actually resumed onto the host it was
    // saved for (`resume_matches_last_host`, ADR 0042 L2a codex
    // review item H) -- a session name saved for a DIFFERENT host
    // (G's fallback kicked in) could collide with an unrelated
    // same-named session on this one.
    if resume_matches_last_host {
        persisted_geom
            .last_bl_target
            .clone()
            .map(|t| (active_host.clone(), t))
    } else {
        None
    }
}

fn initial_active_workspace_id(
    cli: &crate::cli::Cli,
    resume_matches_last_host: bool,
    persisted_geom: &crate::ui::persist::resume::GlobalState,
) -> Option<String> {
    // Harness runs (capture or --ephemeral) skip the restore: a
    // persisted workspace switch re-fires tree.root + a root preview
    // after --capture-preview's one-shot, clobbering the captured
    // node with whatever the live session was parked on. Harness
    // runs must be deterministic. Also gated on
    // `resume_matches_last_host` -- see bl_pane_target above.
    if cli.capture.is_some()
        || cli.ephemeral
        || !resume_matches_last_host
    {
        None
    } else {
        persisted_geom.last_workspace_id.clone()
    }
}

fn initial_pending_resume_nav(cli: &crate::cli::Cli) -> Option<(String, u16)> {
    if cli.capture.is_some() || cli.ephemeral {
        // Same determinism rule as active_workspace_id above.
        None
    } else {
        let p = crate::ui::persist::resume::load();
        p.nav_selected_id.map(|id| (id, p.nav_scroll.unwrap_or(0)))
    }
}

fn initial_focus(cli: &crate::cli::Cli) -> PaneFocus {
    match cli.start_focus.as_str() {
        "preview" => PaneFocus::Preview,
        "llm" => PaneFocus::Llm,
        "repl" => PaneFocus::Repl,
        _ => PaneFocus::NavTree,
    }
}

fn initial_monitor_aspect(event_loop: &ActiveEventLoop) -> f32 {
    // Aspect of the primary monitor (or 1.6 = 16:10 fallback
    // when no monitor handle is available — headless capture
    // doesn't have one). Locked for the session: no in-session reflow.
    event_loop
        .primary_monitor()
        .map(|m| {
            let s = m.size();
            if s.height > 0 {
                s.width as f32 / s.height as f32
            } else {
                1.6
            }
        })
        .unwrap_or(1.6)
}

fn initial_drawer(cli: &crate::cli::Cli, want_terminal_init: bool) -> DrawerContent {
    // Open straight into the Terminal drawer on a self-relaunch —
    // see `want_terminal_init` above.
    if cli.start_monitor {
        // `--start-monitor` (capture harness) wins over the
        // relaunch terminal default: an explicit capture ask beats
        // the relaunch convenience. The drawer holds its subscription
        // from construction (`State::hold_monitor_subscription`), and
        // the monitor host's first Connected sends it with the history
        // prefill (`State::resubscribe_monitor`).
        DrawerContent::Monitor
    } else if want_terminal_init {
        DrawerContent::Terminal
    } else {
        DrawerContent::Closed
    }
}
