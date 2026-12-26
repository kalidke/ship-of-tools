use super::*;

impl State {
    pub(in crate::ui) fn result_target_uses_host_and_listed_identity(&mut self) -> Result<()> {
        let (a, b, mut a_rx, mut b_rx) = self.prepare_result_probe();
        self.result_host_probe(&b, &mut a_rx)?;
        self.docs_host_probe(&a, &b, &mut a_rx, &mut b_rx)?;
        self.result_identity_probe(&b, &mut b_rx)?;
        self.result_entry_controls(&a, &b, &mut a_rx, &mut b_rx)?;
        self.result_caption_roi_probe(&a, &b, &mut a_rx, &mut b_rx)?;
        println!("result-routing host_and_identity=true ingress_controls=true caption_roi=true entered_bodies=1 completed_bodies=1");
        Ok(())
    }

    fn prepare_result_probe(
        &mut self,
    ) -> (
        HostKey,
        HostKey,
        tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
        tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
    ) {
        let a = "<host-a>".to_string();
        let b = "<host-b>".to_string();
        let (a_tx, mut a_rx) = tokio::sync::mpsc::unbounded_channel();
        let (b_tx, mut b_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx), (b.clone(), b_tx)];
        self.selected.select_for_test(a.clone(), Some("project".into()));
        let mut row_a = ws_info("project", "stored-a");
        row_a.workspace_id = "id-a".into();
        let mut row_b = ws_info("project", "stored-b");
        row_b.workspace_id = "id-b".into();
        let mut default_a = ws_info("base-a", "default-a");
        default_a.is_default = true;
        let mut default_b = ws_info("base-b", "default-b");
        default_b.is_default = true;
        self.on_workspaces(a.clone(), vec![row_a, default_a]);
        self.on_workspaces(b.clone(), vec![row_b, default_b]);
        while a_rx.try_recv().is_ok() {}
        while b_rx.try_recv().is_ok() {}
        (a, b, a_rx, b_rx)
    }

    fn result_host_probe(
        &mut self,
        b: &HostKey,
        a_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
    ) -> Result<()> {
        self.dispatch_fe_command(
            Some(&b),
            FeCommand::Preview {
                workspace: "project".into(),
                path: "same.png".into(),
                urgent: false,
                roi: Some(RoiRect {
                    x: 1,
                    y: 2,
                    w: 3,
                    h: 4,
                }),
                caption: Some("from b".into()),
            },
        );
        anyhow::ensure!(self.pending_result_path(b, "project").as_deref() == Some("same.png")
            && a_rx.try_recv().is_err(), "result_target_uses_host_and_listed_identity: another host's same slug rendered in the active view");
        Ok(())
    }

    /// `docs` goes to the daemon that sent it, not the one this window is viewing: only that daemon knows the path.
    fn docs_host_probe(
        &mut self,
        a: &HostKey,
        b: &HostKey,
        a_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
        b_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
    ) -> Result<()> {
        anyhow::ensure!(*self.selected.host() == *a, "docs probe: the window must view host a");
        for scope in [serde_json::json!({"scope": "none"}),
            serde_json::json!({"scope": "row", "workspace_id": "id-b"}), serde_json::json!({"scope": "all"})] {
            let evt = sot_protocol::FeCommandEvt {
                v: 1, cmd: "docs".into(),
                args: serde_json::json!({"workspace": "project", "path": "/site/page.html", "direct": scope}),
                target: None, target_serial: None,
            };
            let cmd = route_fe_command(&evt, "fe@test").expect("docs route");
            self.dispatch_fe_command(Some(b), cmd);
            let request = b_rx.try_recv()?;
            anyhow::ensure!(matches!(&request, OutgoingReq::DocsOpen { .. }) && a_rx.try_recv().is_err(),
                "docs went to the viewed host instead of the sending daemon");
            let (tx, _rx) = std::sync::mpsc::channel();
            let mut driver = crate::net::transport::ResultTreeTestDriver::new(b.clone(), &tx);
            let mut bytes = Vec::new();
            pollster::block_on(driver.send(&mut bytes, 42, request))?;
            let frame: sot_protocol::Frame = serde_json::from_slice(&bytes)?;
            anyhow::ensure!(frame.op == sot_protocol::op::DOCS_OPEN
                && frame.payload["path"] == "/site/page.html" && frame.payload["direct"] == scope,
                "docs lost its opener's scope before the encoded request: {:?}", frame.payload);
        }
        // The shared right goes only to the page `[home] page` names: any other is refused with words and nothing is sent.
        let shared = |path: &str| FeCommand::Docs {
            workspace: "project".into(), path: path.into(), direct: sot_protocol::ReplyScope::None, shared: true,
        };
        self.settings.home_page = None;
        self.dispatch_fe_command(Some(b), shared("/site/home.html"));
        anyhow::ensure!(b_rx.try_recv().is_err() && a_rx.try_recv().is_err() && self.status.text().contains("[home] page"),
            "a shared open with no home page set was sent or said nothing: {:?}", self.status.text());
        self.settings.home_page = Some("/site/home.html".into());
        self.dispatch_fe_command(Some(b), shared("/site/other.html"));
        anyhow::ensure!(b_rx.try_recv().is_err() && a_rx.try_recv().is_err(), "a session's page was opened with the shared right");
        self.dispatch_fe_command(Some(b), shared("/site/home.html"));
        anyhow::ensure!(matches!(b_rx.try_recv(), Ok(OutgoingReq::DocsOpen { shared: true, direct: sot_protocol::ReplyScope::None, .. })),
            "the home page was not opened with the shared right");
        self.settings.home_page = None;
        self.docs_open_external(b, "/site/ordinary.html".into());
        anyhow::ensure!(matches!(b_rx.try_recv(), Ok(OutgoingReq::DocsOpen { direct: sot_protocol::ReplyScope::None, shared: false, .. })),
            "an ordinary UI open requested direct replies");
        Ok(())
    }

    fn result_identity_probe(
        &mut self,
        b: &HostKey,
        b_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
    ) -> Result<()> {
        self.dispatch_fe_command(
            Some(&b),
            FeCommand::Reveal {
                workspace: "id-b".into(),
                path: "by-id.png".into(),
                urgent: false,
                roi: None,
                caption: None,
            },
        );
        anyhow::ensure!(
            self.pending_result_path(b, "project").as_deref() == Some("by-id.png")
                && !self.result_ledger.has_badge(&(b.clone(), "id-b".into())),
            "canonical spelling created a phantom strip key"
        );
        let before = (
            self.selected.host().clone(),
            self.selected.workspace_id().clone(),
            self.result_ledger.clone(),
        );
        self.dispatch_fe_command(
            Some(&b),
            FeCommand::Preview {
                workspace: "unknown".into(),
                path: "same.png".into(),
                urgent: true,
                roi: None,
                caption: Some("unknown".into()),
            },
        );
        anyhow::ensure!(
            before
                == (
                    self.selected.host().clone(),
                    self.selected.workspace_id().clone(),
                    self.result_ledger.clone()
                )
                && self.status.text().starts_with("result refused"),
            "unknown urgent target mutated result state"
        );
        for command in [
            FeCommand::Reveal {
                workspace: "unknown".into(),
                path: "same.png".into(),
                urgent: true,
                roi: None,
                caption: None,
            },
            FeCommand::Workspace {
                slug: Some("unknown".into()),
            },
        ] {
            self.dispatch_fe_command(Some(b), command);
            anyhow::ensure!(
                before
                    == (
                        self.selected.host().clone(),
                        self.selected.workspace_id().clone(),
                        self.result_ledger.clone()
                    ),
                "unknown goto or reveal mutated result state"
            );
        }
        self.dispatch_fe_command(
            Some(&b),
            FeCommand::Workspace {
                slug: Some("id-b".into()),
            },
        );
        let requests: Vec<_> = std::iter::from_fn(|| b_rx.try_recv().ok()).collect();
        anyhow::ensure!(*self.selected.host() == *b && self.selected.workspace_id().as_deref() == Some("project")
            && requests.iter().any(|r| matches!(r, OutgoingReq::PtyOpen { target: Some(name), .. } if name == "stored-b")),
            "stored attachment name was not used for the listed canonical row");
        Ok(())
    }

    fn result_entry_controls(
        &mut self,
        a: &HostKey,
        b: &HostKey,
        a_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
        b_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
    ) -> Result<()> {
        self.cycle_workspace(1, false);
        anyhow::ensure!(
            self.agent_pane.target().as_ref() == Some(&(b.clone(), "default-b".into())),
            "cycle derived an attachment name"
        );
        self.dispatch_fe_command(
            Some(a),
            FeCommand::Workspace {
                slug: Some("default".into()),
            },
        );
        anyhow::ensure!(
            *self.selected.host() == *a
                && self.selected.workspace_id().is_none()
                && self.row_presentation.default_slug() == Some("base-a"),
            "default resolved using another host's list"
        );
        let envelope = parse_nav_envelope(
            r#"{"sot_ui":{"v":1,"cmd":"nav.preview","workspace":"id-b","path":"envelope.png"}}"#,
        )
        .unwrap();
        self.handle_nav_envelope(b, &envelope);
        anyhow::ensure!(
            self.pending_result_path(b, "project").as_deref() == Some("envelope.png"),
            "envelope failed listed id resolution"
        );
        let mut selected = node("sessions:selected", "selected", false);
        selected.kind = "session".into();
        selected.payload = serde_json::json!({"host": b, "workspace_id":"id-b", "slug":"project", "name":"stored-b"}).as_object().unwrap().clone();
        self.nav
            .set_root(node("sessions:", "sessions", true), vec![selected]);
        self.nav.select(1);
        anyhow::ensure!(
            self.agent_pane.target().as_ref() != Some(&(b.clone(), "stored-b".into())),
            "Sessions-Enter needs a different departing attachment"
        );
        let _ = session::keys::session_enter_key(self);
        anyhow::ensure!(
            *self.selected.host() == *b
                && self.selected.workspace_id().as_deref() == Some("project")
                && self.agent_pane.target().as_ref() == Some(&(b.clone(), "stored-b".into())),
            "Sessions-Enter reversed a session name into a slug"
        );
        self.on_workspace_created(
            a.clone(),
            Ok(crate::net::transport::WorkspaceCreatedInfo {
                workspace_id: "new-id".into(),
                slug: "created".into(),
                label: "created".into(),
                project_root: "<root>".into(),
                session_name: "created-target".into(), existed: false, reopened: None,
            }),
        );
        anyhow::ensure!(std::iter::from_fn(|| a_rx.try_recv().ok()).any(|r|
            matches!(r, OutgoingReq::PtyOpen { target: Some(name), .. } if name == "created-target")), "create reply lost its supplied target");
        while b_rx.try_recv().is_ok() {}
        Ok(())
    }
    fn result_caption_roi_probe(
        &mut self,
        a: &HostKey,
        b: &HostKey,
        a_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
        b_rx: &mut tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>,
    ) -> Result<()> {
        self.switch_to_workspace(a.clone(), Some("project".into()), None, false);
        let command = |workspace: &str, caption: &str| FeCommand::Preview {
            workspace: workspace.into(),
            path: "same.png".into(),
            urgent: false,
            roi: Some(RoiRect {
                x: 1,
                y: 2,
                w: 3,
                h: 4,
            }),
            caption: Some(caption.into()),
        };
        self.dispatch_fe_command(Some(a), command("project", "caption a"));
        self.dispatch_fe_command(Some(b), command("id-b", "caption b"));
        let rect = ScreenRect {
            x: 0.0,
            y: 0.0,
            w: 320.0,
            h: 240.0,
        };
        self.preview_requests.record_fired("files:same.png".into());
        anyhow::ensure!(
            self.build_caption(rect).is_some()
                && self.overlays.caption_label().unwrap().buffer.lines[0].text() == "caption a",
            "host-qualified caption render read another host's same file"
        );
        self.install_result_probe_image(a);
        anyhow::ensure!(
            self.preview_requests.roi_aim().is_some_and(|aim| !aim.ready),
            "another host's same file certified ROI readiness"
        );
        while a_rx.try_recv().is_ok() {}
        self.paint_result_probe_image(rect)?;
        anyhow::ensure!(
            self.preview_requests.roi_aim().is_some() && a_rx.try_recv().is_err(),
            "another host's ROI was consumed or reported by the active renderer"
        );
        self.switch_to_workspace(b.clone(), Some("project".into()), None, false);
        self.dispatch_fe_command(Some(b), command("id-b", "caption b"));
        self.install_result_probe_image(b);
        anyhow::ensure!(
            self.preview_requests.roi_aim().is_some_and(|aim| aim.ready),
            "matching ROI was not certified ready"
        );
        anyhow::ensure!(
            self.build_caption(rect).is_some()
                && self.overlays.caption_label().unwrap().buffer.lines[0].text() == "caption b",
            "matching host caption did not reach its renderer"
        );
        while b_rx.try_recv().is_ok() {}
        self.paint_result_probe_image(rect)?;
        let reports: Vec<_> = std::iter::from_fn(|| b_rx.try_recv().ok())
            .filter_map(|req| {
                if let OutgoingReq::AgentSend { text, .. } = req {
                    serde_json::from_str::<serde_json::Value>(&text).ok()
                } else {
                    None
                }
            })
            .collect();
        anyhow::ensure!(
            self.preview_requests.roi_aim().is_none()
                && reports.len() == 1
                && reports[0]["evt"] == "preview_roi_applied"
                && reports[0]["ws"] == "id-b"
                && reports[0]["path"] == "same.png",
            "matching ROI did not apply once with its public workspace spelling"
        );
        Ok(())
    }

    fn install_result_probe_image(&mut self, host: &HostKey) {
        self.on_preview(
            host.clone(),
            Some("files:same.png".into()),
            self.selected.workspace_id().clone(),
            "image/png".into(),
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../logo.png")).to_vec(),
            None,
            self.preview_requests.preview_generation(),
        );
    }

    fn paint_result_probe_image(&mut self, rect: ScreenRect) -> Result<()> {
        let texture = self.gpu.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("result fixture"),
            size: wgpu::Extent3d {
                width: self.gpu.config().width,
                height: self.gpu.config().height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.gpu.config().format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .gpu.device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("result fixture"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("result fixture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            self.paint_preview_png(&mut pass, Some(rect), rect)?;
        }
        self.gpu.queue().submit([encoder.finish()]);
        Ok(())
    }
}

// ---- canonical result lifetime and attempt admission (ADR 0025) ----

type ProbeRx = tokio::sync::mpsc::UnboundedReceiver<OutgoingReq>;
type ProbeEvents = std::sync::mpsc::Sender<(HostKey, crate::net::transport::IncomingEvt)>;

/// How a probe answers the tree requests State sends.
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Nothing,
    Children,
    Everything,
}

/// A tree request State sent, written through the real sender and pending map.
#[derive(Debug)]
struct WiredTree {
    id: u64,
    op: String,
    node_id: Option<String>,
    /// Sent as a result's own request, so its reply is the result's to complete.
    owned: bool,
}

struct Served {
    held: Vec<WiredTree>,
    previews: Vec<(String, u64)>,
}

/// The real request sender and response dispatcher, kept across the steps of one probe.
struct TreeWire<'a> {
    runtime: tokio::runtime::Runtime,
    driver: crate::net::transport::ResultTreeTestDriver<'a>,
    next_id: u64,
}

fn tree_json(paths: &[&str], parent: &str) -> Vec<serde_json::Value> {
    let prefix = if parent.is_empty() {
        String::new()
    } else {
        format!("{parent}/")
    };
    let mut dirs = std::collections::BTreeSet::new();
    let mut files = std::collections::BTreeSet::new();
    for path in paths {
        if let Some(rest) = path.strip_prefix(&prefix) {
            match rest.split_once('/') {
                Some((dir, _)) => {
                    dirs.insert(dir.to_string());
                }
                None => {
                    files.insert(rest.to_string());
                }
            }
        }
    }
    let entry = |name: &str, has_children: bool| {
        serde_json::json!({
            "id": format!("files:{prefix}{name}"),
            "label": name,
            "kind": "files",
            "has_children": has_children,
        })
    };
    dirs.iter()
        .map(|name| entry(name, true))
        .chain(files.iter().map(|name| entry(name, false)))
        .collect()
}

impl<'a> TreeWire<'a> {
    fn new(host: &HostKey, events: &'a ProbeEvents) -> Result<Self> {
        Ok(Self {
            runtime: tokio::runtime::Builder::new_current_thread().build()?,
            driver: crate::net::transport::ResultTreeTestDriver::new(host.clone(), events),
            next_id: 100,
        })
    }

    /// Send a State-emitted tree request through the real sender; `None` for any other request.
    fn register(&mut self, request: OutgoingReq) -> Result<Option<WiredTree>> {
        let shape = format!("{request:?}");
        if !["ResultTree", "TreeRoot", "TreeChildren"]
            .iter()
            .any(|kind| shape.starts_with(kind))
        {
            return Ok(None);
        }
        self.next_id += 1;
        let id = self.next_id;
        let mut wire = Vec::new();
        self.runtime
            .block_on(self.driver.send(&mut wire, id, request))?;
        let (frame, _) = self.runtime.block_on(sot_protocol::codec::read_frame(
            &mut sot_protocol::codec::buffered(&wire[..]),
        ))?;
        Ok(Some(WiredTree {
            id,
            op: frame.op.clone(),
            node_id: frame
                .payload
                .get("node_id")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            owned: shape.starts_with("ResultTree"),
        }))
    }

    fn reply_with(&mut self, tree: &WiredTree, payload: serde_json::Value) {
        self.driver
            .reply(sot_protocol::Frame::res(tree.id, &tree.op, payload));
    }

    fn reply(&mut self, tree: &WiredTree, paths: &[&str]) {
        let payload = if tree.op == "tree.root" {
            serde_json::json!({
                "node": {"id": "files:", "label": "project", "kind": "files", "has_children": true},
                "children": tree_json(paths, ""),
            })
        } else {
            let parent = tree
                .node_id
                .as_deref()
                .and_then(|id| id.strip_prefix("files:"))
                .unwrap_or("");
            serde_json::json!({ "children": tree_json(paths, parent) })
        };
        self.reply_with(tree, payload);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum OldReply {
    Success,
    Error,
    Malformed,
}

/// One replacement case: the first and second result, whether a new result replaces the first, and how the first attempt's reply arrives.
struct AttemptCase {
    label: &'static str,
    first: &'static str,
    second: &'static str,
    replace: bool,
    old_reply: OldReply,
    parked: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Gone {
    Listing,
    Destroy,
    Replacement,
}

/// One removal case: how the row goes, whether an attempt is in flight when it goes, and the successor's result.
struct LifeCase {
    label: &'static str,
    gone: Gone,
    inflight: bool,
    successor: &'static str,
}

type WorkspaceInfoRow = crate::net::transport::WorkspaceInfo;

fn destroyed_info(id: &str) -> crate::net::transport::WorkspaceDestroyedInfo {
    crate::net::transport::WorkspaceDestroyedInfo {
        workspace_id: id.into(),
        slug: "project".into(),
        label: "project".into(),
        toml_removed: true,
        kept: None,
        chat_kept: false,
    }
}

fn probe_row(
    slug: &str,
    workspace_id: &str,
    default: bool,
) -> crate::net::transport::WorkspaceInfo {
    let mut row = ws_info(slug, &format!("{slug}-session"));
    row.workspace_id = workspace_id.into();
    row.is_default = default;
    row
}

fn show_command(path: &str) -> FeCommand {
    FeCommand::Preview {
        workspace: "project".into(),
        path: path.into(),
        urgent: false,
        roi: None,
        caption: None,
    }
}

fn goto_command(slug: &str) -> FeCommand {
    FeCommand::Workspace {
        slug: Some(slug.into()),
    }
}

impl State {
    /// A fresh host with a default row and a `project` row, routed through the fixture's own channels.
    fn prepare_lifetime_probe(
        &mut self,
        host: &str,
        project_id: &str,
    ) -> (HostKey, ProbeRx, ProbeEvents) {
        let host = host.to_string();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns.push((host.clone(), tx));
        let (events, receiver) = std::sync::mpsc::channel();
        self.evt_rx = receiver;
        self.selected.select_for_test(host.clone(), None);
        self.on_workspaces(
            host.clone(),
            vec![
                probe_row("base", &format!("id-base-{host}"), true),
                probe_row("project", project_id, false),
            ],
        );
        (host, rx, events)
    }

    /// Answer root requests at once; hold or answer the rest. Returns what is still held and the previews asked for.
    fn serve_result_requests(
        &mut self,
        wire: &mut TreeWire<'_>,
        rx: &mut ProbeRx,
        paths: &[&str],
        hold: Hold,
    ) -> Result<Served> {
        let mut served = Served {
            held: Vec::new(),
            previews: Vec::new(),
        };
        for _ in 0..8 {
            let requests: Vec<OutgoingReq> =
                std::iter::from_fn(|| rx.try_recv().ok()).collect();
            if requests.is_empty() {
                break;
            }
            for request in requests {
                if let OutgoingReq::PreviewGet {
                    node_id,
                    generation,
                    ..
                } = &request
                {
                    served.previews.push((node_id.clone(), *generation));
                    continue;
                }
                let Some(tree) = wire.register(request)? else {
                    continue;
                };
                let held = match hold {
                    Hold::Everything => true,
                    Hold::Children => tree.op == "tree.children",
                    Hold::Nothing => false,
                };
                if held {
                    served.held.push(tree);
                } else {
                    wire.reply(&tree, paths);
                }
            }
            self.drain_events();
        }
        Ok(served)
    }

    fn probe_sees_badge(&self, host: &HostKey) -> bool {
        self.badged_keys()
            .contains(&(host.clone(), "project".into()))
    }

    fn probe_selected_id(&self) -> Option<String> {
        self.nav.tree()
            .rows()
            .get(self.nav.tree().selected())
            .map(|row| row.node.id.clone())
    }

    fn probe_install_preview(&mut self, host: &HostKey, node_id: &str, generation: u64) {
        self.on_preview(
            host.clone(),
            Some(node_id.to_string()),
            self.selected.workspace_id().clone(),
            "text/plain".into(),
            b"fn shown() {}\n".to_vec(),
            None,
            generation,
        );
    }

    /// Everything an obsolete completion must leave alone.
    fn probe_effects(
        &self,
        host: &HostKey,
    ) -> (Vec<String>, usize, String, bool, bool, Option<String>, bool) {
        (
            self.nav.tree()
                .rows()
                .iter()
                .map(|row| row.node.id.clone())
                .collect(),
            self.nav.tree().selected(),
            self.status.text().to_string(),
            self.reveal.target().is_some(),
            self.reveal.root_target().is_some(),
            self.reveal.awaiting().map(str::to_owned),
            self.probe_sees_badge(host),
        )
    }

    fn parked_project_rows(&mut self, host: &HostKey) -> Vec<String> {
        let key: TreeKey = (
            Mode::Files,
            TreeScope::Workspace((host.clone(), "project".into())),
        );
        self.nav
            .parked(&key)
            .map(|view| view.rows().iter().map(|row| row.node.id.clone()).collect())
            .unwrap_or_default()
    }

    /// The newest attempt's preview arrives and a frame is presented: that clears the badge, and nothing earlier did.
    fn finish_probe_attempt(
        &mut self,
        label: &str,
        host: &HostKey,
        previews: &[(String, u64)],
        target_id: &str,
    ) -> Result<()> {
        let (node, generation) = previews
            .last()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("{label}: the replacement asked for no preview"))?;
        anyhow::ensure!(
            node == target_id,
            "{label}: the replacement previewed {node}"
        );
        self.probe_install_preview(host, &node, generation);
        anyhow::ensure!(
            self.probe_sees_badge(host),
            "{label}: the badge cleared before any presentation"
        );
        self.redraw()?;
        anyhow::ensure!(
            !self.probe_sees_badge(host),
            "{label}: the matching presentation did not clear the badge"
        );
        Ok(())
    }

    pub(in crate::ui) fn replaced_result_rejects_old_tree_attempt_before_effects(
        &mut self,
    ) -> Result<()> {
        println!("result-attempt phase=body-entered entered_bodies=1");
        let case = |label, first, second, replace, old_reply, parked| AttemptCase {
            label,
            first,
            second,
            replace,
            old_reply,
            parked,
        };
        for case in [
            case(
                "sibling",
                "src/a.rs",
                "src/b.rs",
                true,
                OldReply::Success,
                false,
            ),
            case(
                "same-node",
                "src/b.rs",
                "src/b.rs",
                true,
                OldReply::Success,
                false,
            ),
            case(
                "retry",
                "src/b.rs",
                "src/b.rs",
                false,
                OldReply::Success,
                false,
            ),
            case(
                "error",
                "src/a.rs",
                "src/b.rs",
                true,
                OldReply::Error,
                false,
            ),
            case(
                "malformed",
                "src/a.rs",
                "src/b.rs",
                true,
                OldReply::Malformed,
                false,
            ),
            case(
                "parked",
                "src/a.rs",
                "src/b.rs",
                true,
                OldReply::Success,
                true,
            ),
        ] {
            self.replacement_case(&case)?;
            println!(
                "result-attempt case={} admitted_once=true entered_bodies=1",
                case.label
            );
        }
        println!("result-attempt phase=completed ok=true entered_bodies=1 completed_bodies=1");
        Ok(())
    }

    /// The old attempt's reply arrives; whatever the replacement shows must not move.
    fn deliver_old_reply(
        &mut self,
        wire: &mut TreeWire<'_>,
        old: &WiredTree,
        case: &AttemptCase,
        paths: &[&str],
    ) {
        match case.old_reply {
            OldReply::Success => wire.reply(old, paths),
            OldReply::Error => wire.reply_with(
                old,
                serde_json::json!({"error": "old attempt failed", "code": "x"}),
            ),
            OldReply::Malformed => wire.reply_with(old, serde_json::json!({"nonsense": 1})),
        }
        self.drain_events();
    }

    fn replacement_case(&mut self, case: &AttemptCase) -> Result<()> {
        const REJECTED: &str =
            "obsolete result tree completion changed the replacement attempt before admission";
        let label = case.label;
        let paths = ["src/a.rs", "src/b.rs"];
        let (a, mut rx, events) =
            self.prepare_lifetime_probe(&format!("<host-attempt-{label}>"), "id-attempt");
        let mut wire = TreeWire::new(&a, &events)?;
        // The first attempt waits on the children of src.
        self.dispatch_fe_command(Some(&a), show_command(case.first));
        self.dispatch_fe_command(Some(&a), goto_command("project"));
        let mut first =
            self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Children)?;
        anyhow::ensure!(
            first.held.len() == 1 && first.held[0].node_id.as_deref() == Some("files:src"),
            "{label}: the first attempt did not wait on the children of src"
        );
        let old = first.held.remove(0);
        // The row is left, then shown again for the same or a replacing result, on the same parent.
        self.switch_to_workspace(a.clone(), None, None, false);
        self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Nothing)?;
        if case.replace {
            self.dispatch_fe_command(Some(&a), show_command(case.second));
        }
        if case.parked {
            let before = (
                self.parked_project_rows(&a),
                self.nav.tree().rows().len(),
                self.status.text().to_string(),
            );
            self.deliver_old_reply(&mut wire, &old, case, &paths);
            let after = (
                self.parked_project_rows(&a),
                self.nav.tree().rows().len(),
                self.status.text().to_string(),
            );
            anyhow::ensure!(before == after, "{REJECTED}");
        }
        self.dispatch_fe_command(Some(&a), goto_command("project"));
        let second = self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Children)?;
        let same_parent = |tree: &&WiredTree| tree.node_id.as_deref() == Some("files:src");
        anyhow::ensure!(
            second.held.iter().filter(same_parent).count() == 2
                && second.held.last().is_some_and(|tree| same_parent(&tree)),
            "{label}: the replacement did not ask for the same parent: {:?}",
            second.held
        );
        let (own, refreshes) = second.held.split_last().expect("held is not empty");
        let target_id = format!("files:{}", case.second);
        // The old completion arrives while the replacement waits on the same parent.
        if !case.parked {
            let before = self.probe_effects(&a);
            self.deliver_old_reply(&mut wire, &old, case, &paths);
            anyhow::ensure!(
                before == self.probe_effects(&a)
                    && std::iter::from_fn(|| rx.try_recv().ok()).next().is_none(),
                "{REJECTED}"
            );
        }
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "{label}: the badge was cleared when the attempt started"
        );
        // The ordinary refreshes of the revisited tree install their rows and finish nothing of the result's.
        for refresh in refreshes {
            wire.reply(refresh, &paths);
        }
        self.drain_events();
        anyhow::ensure!(
            self.probe_selected_id().as_deref() != Some(target_id.as_str())
                && self.probe_sees_badge(&a),
            "{label}: an ordinary tree reply completed a result-owned reveal"
        );
        // Only the replacement's own reply lands the cursor.
        wire.reply(own, &paths);
        self.drain_events();
        anyhow::ensure!(
            self.probe_selected_id().as_deref() == Some(target_id.as_str())
                && self.probe_sees_badge(&a),
            "{label}: the attempt's own reply did not land the cursor, or cleared the badge"
        );
        self.finish_probe_attempt(label, &a, &second.previews, &target_id)
    }

    /// The picker sends its selected account by name, wherever "default" sits in the list.
    #[allow(
        dead_code,
        reason = "runs only inside a native State, from the premise overlays; no libtest body can construct one"
    )]
    pub(in crate::ui) fn first_named_account_is_sent(&mut self) -> Result<()> {
        println!("account-choice phase=body-entered entered_bodies=1");
        let (a, mut rx, _events) = self.prepare_lifetime_probe("<host-account>", "id-account");
        while rx.try_recv().is_ok() {}
        // The selection is reached as a person reaches it, by the reply and Tab; an out-of-range index is
        // unreachable that way and is `session::picker::tests::selected_account_is_chosen_by_name_not_position`'s.
        let cases: [(&str, &[&str], usize, Option<&str>); 6] = [
            ("no default", &["team", "other"], 0, Some("team")),
            ("default first, default chosen", &["default", "team"], 0, None),
            ("default first, second chosen", &["default", "team"], 1, Some("team")),
            ("default later, first chosen", &["team", "default"], 0, Some("team")),
            ("default later, default chosen", &["team", "default"], 1, None),
            ("empty list", &[], 0, None),
        ];
        for (label, names, selected, want) in cases {
            self.begin_create_session(a.clone());
            let accounts = names
                .iter()
                .map(|name| crate::net::transport::AccountInfo {
                    name: name.to_string(),
                    kinds: Vec::new(),
                    logged_in: Default::default(),
                })
                .collect();
            anyhow::ensure!(self.workspace_picker.is_some(), "{label}: no picker");
            self.on_accounts_list(a.clone(), accounts);
            for _ in 0..selected {
                self.picker_cycle_account();
            }
            self.picker_confirm_selected("claude");
            self.picker_cancel();
            let sent = std::iter::from_fn(|| rx.try_recv().ok()).find_map(|request| match request {
                OutgoingReq::WorkspaceCreate { account, .. } => Some(account),
                _ => None,
            });
            anyhow::ensure!(
                sent == Some(want.map(str::to_string)),
                "first_named_account_is_sent: {label}: sent {sent:?}, wanted {want:?}"
            );
        }
        println!("account-choice phase=completed ok=true entered_bodies=1 completed_bodies=1");
        Ok(())
    }

    pub(in crate::ui) fn passing_a_result_row_keeps_its_badge(&mut self) -> Result<()> {
        println!("result-badge phase=body-entered entered_bodies=1");
        let (a, mut rx, events) = self.prepare_lifetime_probe("<host-badge>", "id-badge");
        let mut wire = TreeWire::new(&a, &events)?;
        let paths = ["top.rs", "other.rs"];
        // Preview first, cursor second: neither alone clears the badge. The badge comes as an agent sends one from
        // a build folder, `sub/../top.rs`, and must be the tree's `top.rs` for the watcher's event to refresh it.
        let evt = sot_protocol::ops::FeCommandEvt {
            v: 1,
            cmd: "preview".into(),
            args: serde_json::json!({"workspace": "project", "path": "sub/../top.rs"}),
            target: None,
            target_serial: None,
        };
        let routed = route_fe_command(&evt, "fe@host-a").ok_or_else(|| anyhow::anyhow!("a `..` path was not routed"))?;
        self.dispatch_fe_command(Some(&a), routed);
        self.dispatch_fe_command(Some(&a), goto_command("project"));
        let served =
            self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Everything)?;
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "passing_a_result_row_keeps_its_badge: the badge was cleared when the attempt started"
        );
        let (node, generation) = served
            .previews
            .last()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no preview asked for"))?;
        self.probe_install_preview(&a, &node, generation);
        self.redraw()?;
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "a matching preview without its cursor cleared the badge"
        );
        for tree in &served.held {
            wire.reply(tree, &paths);
        }
        self.drain_events();
        self.redraw()?;
        anyhow::ensure!(
            !self.probe_sees_badge(&a),
            "cursor and preview with a presentation did not clear the badge"
        );
        self.redraw()?;
        anyhow::ensure!(
            !self.probe_sees_badge(&a),
            "a later frame brought the badge back"
        );
        self.on_preview_changed(
            a.clone(),
            serde_json::json!({"workspace_id": self.selected.workspace_id(), "node_id": "files:top.rs", "kind": "modified"}),
        );
        // The badged file is rewritten: the watcher's event, in the tree's spelling, re-fetches it. It comes after the
        // presentation because one while the attempt's request is out is the ledger's own test (a newer reply counts).
        let refetch = std::iter::from_fn(|| rx.try_recv().ok()).find_map(|r| match r {
            OutgoingReq::PreviewGet { node_id, generation, .. } if node_id == "files:top.rs" => Some(generation),
            _ => None,
        });
        refetch.ok_or_else(|| anyhow::anyhow!("the watcher's change to the badged file did not re-fetch it"))?;
        // A failed preview, a stale generation and another row's frame keep the next attempt's badge.
        self.switch_to_workspace(a.clone(), None, None, false);
        self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Nothing)?;
        self.dispatch_fe_command(Some(&a), show_command("top.rs"));
        self.dispatch_fe_command(Some(&a), goto_command("project"));
        let served = self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Nothing)?;
        let (node, generation) = served
            .previews
            .last()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no preview asked for"))?;
        self.redraw()?;
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "a cursor without its preview cleared the badge"
        );
        self.on_preview_get_failed(
            a.clone(),
            Some(node.clone()),
            self.selected.workspace_id().clone(),
            generation,
            "kernel_unavailable".into(),
        );
        self.redraw()?;
        anyhow::ensure!(
            self.preview_pane_name().is_some_and(|name| name.contains("REFUSED")),
            "a refused preview of the fired node left the pane title unmarked"
        );
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "a failed preview cleared the badge"
        );
        self.probe_install_preview(&a, &node, generation.saturating_sub(1));
        self.redraw()?;
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "a stale preview generation cleared the badge"
        );
        self.switch_to_workspace(a.clone(), None, None, false);
        self.redraw()?;
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "another row's presented frame cleared the badge"
        );
        self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Nothing)?;
        // Returning retries with the replacing result and clears it once presented.
        self.dispatch_fe_command(Some(&a), show_command("other.rs"));
        self.dispatch_fe_command(Some(&a), goto_command("project"));
        let served = self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Nothing)?;
        let (node, generation) = served
            .previews
            .last()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no preview asked for"))?;
        anyhow::ensure!(
            node == "files:other.rs",
            "the retry previewed {node}, not the replacing result"
        );
        self.probe_install_preview(&a, &node, generation);
        self.redraw()?;
        anyhow::ensure!(
            !self.probe_sees_badge(&a),
            "the retry's presentation did not clear the badge"
        );
        // A refusal parks with the older bytes: leaving the row and coming back keeps it marked, and a reply clears it.
        let title_is_refused = |state: &State| state.preview_pane_name().is_some_and(|name| name.contains("REFUSED"));
        anyhow::ensure!(!title_is_refused(self), "a reply that installed left the title marked");
        self.on_preview_get_failed(
            a.clone(),
            Some(node.clone()),
            self.selected.workspace_id().clone(),
            generation,
            "kernel_unavailable".into(),
        );
        anyhow::ensure!(title_is_refused(self), "a refusal of the shown node did not mark it");
        self.switch_to_workspace(a.clone(), None, None, false);
        self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Nothing)?;
        self.dispatch_fe_command(Some(&a), goto_command("project"));
        self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Nothing)?;
        anyhow::ensure!(title_is_refused(self), "returning to the row restored the refused pair unmarked");
        self.probe_install_preview(&a, &node, generation);
        anyhow::ensure!(!title_is_refused(self), "a reply that installed left the title marked");
        // A relayed path that climbs out of the workspace is named on the status line.
        self.on_event(
            a.clone(),
            sot_protocol::op::FE_COMMAND.into(),
            serde_json::json!({"cmd": "preview", "args": {"workspace": "project", "path": "../x.pdf"}}),
        );
        anyhow::ensure!(
            self.status.text().contains("refused"),
            "a relayed path that leaves the workspace left no words: {}",
            self.status.text()
        );
        println!("result-badge phase=completed ok=true entered_bodies=1 completed_bodies=1");
        Ok(())
    }

    /// The successor's own completions acknowledge it once.
    fn finish_probe_successor(
        &mut self,
        label: &str,
        host: &HostKey,
        wire: &mut TreeWire<'_>,
        rx: &mut ProbeRx,
        paths: &[&str],
        new: &Served,
    ) -> Result<()> {
        for tree in &new.held {
            wire.reply(tree, paths);
        }
        self.drain_events();
        self.serve_result_requests(wire, rx, paths, Hold::Nothing)?;
        let (node, generation) = new
            .previews
            .last()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("{label}: no preview"))?;
        self.probe_install_preview(host, &node, generation);
        self.redraw()?;
        anyhow::ensure!(
            !self.probe_sees_badge(host),
            "{label}: the successor's presentation did not clear its result"
        );
        Ok(())
    }

    pub(in crate::ui) fn pending_result_dies_with_its_canonical_row(&mut self) -> Result<()> {
        println!("result-lifetime phase=body-entered entered_bodies=1");
        let case = |label, gone, inflight, successor| LifeCase {
            label,
            gone,
            inflight,
            successor,
        };
        for case in [
            case("listing", Gone::Listing, false, "other.rs"),
            case("replacement", Gone::Replacement, false, "other.rs"),
            case("listing-inflight", Gone::Listing, true, "other.rs"),
            case(
                "listing-inflight-same-path",
                Gone::Listing,
                true,
                "src/a.rs",
            ),
            case("destroy-inflight", Gone::Destroy, true, "other.rs"),
            case("replacement-inflight", Gone::Replacement, true, "src/a.rs"),
        ] {
            self.removal_case(&case)?;
            println!("result-lifetime case={} entered_bodies=1", case.label);
        }
        self.pending_result_controls()?;
        println!("result-lifetime phase=completed ok=true entered_bodies=1 completed_bodies=1");
        Ok(())
    }

    /// The row goes (by a list, a destroy or a same-slug replacement) with its result owed or in flight.
    fn remove_probe_row(
        &mut self,
        case: &LifeCase,
        host: &HostKey,
        base: &WorkspaceInfoRow,
    ) -> Result<()> {
        let label = case.label;
        match case.gone {
            Gone::Destroy => {
                self.on_workspace_destroyed(host.clone(), Err("refused".into()));
                anyhow::ensure!(
                    self.reveal.target().is_some() || self.reveal.root_target().is_some(),
                    "{label}: a failed destroy aborted the attempt"
                );
                self.on_workspace_destroyed(host.clone(), Ok(destroyed_info("old-id")));
            }
            Gone::Listing => self.on_workspaces(host.clone(), vec![base.clone()]),
            Gone::Replacement => self.on_workspaces(
                host.clone(),
                vec![base.clone(), probe_row("project", "new-id", false)],
            ),
        }
        let gone = "removed canonical row retained its pending result or same-slug successor inherited it";
        anyhow::ensure!(
            !self
                .badged_keys()
                .contains(&(host.clone(), "project".into()))
                && !(case.inflight
                    && (self.reveal.target().is_some() || self.reveal.root_target().is_some())),
            "{gone}"
        );
        // A successor row with the same slug is listed.
        if case.gone != Gone::Replacement {
            self.on_workspaces(
                host.clone(),
                vec![base.clone(), probe_row("project", "new-id", false)],
            );
        }
        anyhow::ensure!(!self.probe_sees_badge(host), "{gone}");
        Ok(())
    }

    fn removal_case(&mut self, case: &LifeCase) -> Result<()> {
        let label = case.label;
        let paths = ["src/a.rs", "other.rs"];
        let host = format!("<host-life-{label}>");
        let (a, mut rx, events) = self.prepare_lifetime_probe(&host, "old-id");
        let mut wire = TreeWire::new(&a, &events)?;
        let base = probe_row("base", &format!("id-base-{host}"), true);
        self.dispatch_fe_command(Some(&a), show_command("src/a.rs"));
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "{label}: the result was not owed"
        );
        let mut old = Served {
            held: Vec::new(),
            previews: Vec::new(),
        };
        if case.inflight {
            self.dispatch_fe_command(Some(&a), goto_command("project"));
            old = self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Everything)?;
            anyhow::ensure!(
                !old.held.is_empty(),
                "{label}: the first attempt did not start"
            );
        }
        self.remove_probe_row(case, &a, &base)?;
        self.switch_to_workspace(a.clone(), None, None, false);
        self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Nothing)?;
        self.dispatch_fe_command(Some(&a), show_command(case.successor));
        self.dispatch_fe_command(Some(&a), goto_command("project"));
        let new = self.serve_result_requests(&mut wire, &mut rx, &paths, Hold::Everything)?;
        anyhow::ensure!(
            self.probe_sees_badge(&a),
            "{label}: the successor's result was not owed"
        );
        // Everything the removed row's attempt still had in flight arrives now.
        let before = self.probe_effects(&a);
        for tree in old.held.iter().filter(|tree| tree.owned) {
            wire.reply(tree, &paths);
        }
        self.drain_events();
        if let Some((old_node, old_generation)) = old.previews.last() {
            self.probe_install_preview(&a, old_node, *old_generation);
        }
        self.redraw()?;
        let after = self.probe_effects(&a);
        anyhow::ensure!(
            before.0 == after.0
                && before.1 == after.1
                && self.probe_sees_badge(&a)
                && std::iter::from_fn(|| rx.try_recv().ok()).next().is_none(),
            "{label}: a late completion of the removed row changed its successor"
        );
        self.finish_probe_successor(label, &a, &mut wire, &mut rx, &paths, &new)
    }

    /// What leaves an owed result alone: an unchanged list, another host's row with the same id, a
    /// disconnect, a kept default row and a late destroy of a replaced id.
    fn pending_result_controls(&mut self) -> Result<()> {
        let (a, _rx_a, _events_a) =
            self.prepare_lifetime_probe("<host-control-a>", "shared-id");
        let (b, _rx_b, _events_b) =
            self.prepare_lifetime_probe("<host-control-b>", "shared-id");
        self.dispatch_fe_command(Some(&a), show_command("one.rs"));
        self.dispatch_fe_command(Some(&b), show_command("two.rs"));
        anyhow::ensure!(
            self.probe_sees_badge(&a) && self.probe_sees_badge(&b),
            "control: results were not owed"
        );
        let rows = |host: &str, id: &str| {
            vec![
                probe_row("base", &format!("id-base-{host}"), true),
                probe_row("project", id, false),
            ]
        };
        self.on_workspaces(a.clone(), rows("<host-control-a>", "shared-id"));
        self.on_disconnected(a.clone(), "link lost".into(), false);
        anyhow::ensure!(
            self.row_directory.resolve(&a, "shared-id").is_ok()
                && self.row_directory.resolve(&b, "shared-id").is_ok(),
            "control: a disconnect removed a directory listing"
        );
        let retained = self.row_directory.prepare_replace(a.clone(), rows("<host-control-a>", "shared-id"));
        anyhow::ensure!(retained.retired().is_empty(), "control: a disconnect retired a canonical identity");
        self.kept_default_preserves_its_result_and_view(&a, &b)?;
        anyhow::ensure!(
            self.probe_sees_badge(&a) && self.probe_sees_badge(&b),
            "control: an unchanged list, a disconnect or a kept default row removed an owed result"
        );
        // The same slug and id on one host is replaced; the other host's row keeps its result.
        self.on_workspaces(a.clone(), rows("<host-control-a>", "second-id"));
        anyhow::ensure!(
            !self.probe_sees_badge(&a) && self.probe_sees_badge(&b),
            "control: replacing a row on one host touched the other host's row with the same id"
        );
        self.dispatch_fe_command(Some(&a), show_command("three.rs"));
        self.on_workspace_destroyed(a.clone(), Ok(destroyed_info("shared-id")));
        anyhow::ensure!(
            self.probe_sees_badge(&a) && self.probe_sees_badge(&b),
            "control: a late destroy of the replaced id removed its successor's result"
        );
        println!("result-lifetime controls=true entered_bodies=1");
        Ok(())
    }

    /// A kept default retains its own owed result and its cached view; only its attachment is invalidated.
    fn kept_default_preserves_its_result_and_view(
        &mut self,
        kept_host: &HostKey,
        other_host: &HostKey,
    ) -> Result<()> {
        self.switch_to_workspace(kept_host.clone(), None, None, false);
        let default = self.active_result_workspace()
            .ok_or_else(|| anyhow::anyhow!("control: default row did not resolve"))?;
        let node_id = "files:kept-default.rs";
        let preview = ("text/plain".to_string(), b"kept default preview\n".to_vec());
        self.nav.set_mode(Mode::Files);
        self.nav.set_root(
            node("files:", "base", true),
            vec![node(node_id, "kept-default.rs", false)],
        );
        self.nav.select(1);
        self.preview_requests.record_fired(node_id.into());
        self.preview_source.install(preview.0.clone(), preview.1.clone(), Some(node_id.into()), None, None);
        self.repl_model.edit_draft(DraftEdit::Replace("kept_default_input = 42".into()));
        // Park through the real switch so the tree, preview and REPL use their normal snapshot keys.
        self.switch_to_workspace(other_host.clone(), None, None, false);
        self.dispatch_fe_command(Some(kept_host), FeCommand::Preview {
            workspace: default.identity().workspace_id.clone(),
            path: "kept-default.rs".into(),
            urgent: false,
            roi: None,
            caption: None,
        });
        anyhow::ensure!(
            self.pending_result_path(kept_host, "base").as_deref() == Some("kept-default.rs"),
            "control: the default row's own result was not owed"
        );
        let owed = self.result_ledger.clone();
        self.on_workspace_destroyed(kept_host.clone(), Ok(crate::net::transport::WorkspaceDestroyedInfo {
            workspace_id: default.identity().workspace_id.clone(),
            slug: default.row_key().1.clone(),
            label: "base".into(),
            toml_removed: false,
            kept: Some("run ended".into()),
            chat_kept: false,
        }));
        anyhow::ensure!(
            self.result_ledger == owed
                && self.pending_result_path(kept_host, "base").as_deref() == Some("kept-default.rs"),
            "control: keeping the default row removed or changed its own pending result"
        );
        // Check the parked cursor before result reveal can place it again on return.
        let tree_key = (Mode::Files, TreeScope::Workspace(default.view_key().clone()));
        let cached = self.nav.parked(&tree_key)
            .ok_or_else(|| anyhow::anyhow!("control: keeping the default row removed its cached tree"))?;
        let selected = cached.rows().get(cached.selected()).map(|row| row.node.id.clone());
        anyhow::ensure!(
            selected.as_deref() == Some(node_id),
            "control: keeping the default row reset its cached selection"
        );
        // No request is answered or frame presented here, so its badge must remain owed.
        self.switch_to_workspace(kept_host.clone(), None, None, false);
        anyhow::ensure!(
            self.active_ws_key() == *default.view_key()
                && self.nav.mode() == Mode::Files
                && self.nav.tree().selected() == 1
                && self.probe_selected_id().as_deref() == Some(node_id),
            "control: keeping the default row reset its cached tree or selection"
        );
        anyhow::ensure!(
            self.preview_source.source_copy().as_ref() == Some(&preview)
                && self.preview_source.node_id() == Some(node_id),
            "control: keeping the default row reset its cached preview"
        );
        anyhow::ensure!(
            self.repl_model.input() == "kept_default_input = 42",
            "control: keeping the default row reset its cached REPL input"
        );
        anyhow::ensure!(
            self.pending_result_path(kept_host, "base").as_deref() == Some("kept-default.rs"),
            "control: returning to the kept default cleared its result before presentation"
        );
        self.switch_to_workspace(other_host.clone(), None, None, false);
        Ok(())
    }
}

impl State {
    /// Drives the real wheel adapter on the isolated native State, including a sub-row step.
    pub(in crate::ui) fn a_wheel_step_reports_presence(&mut self) -> Result<()> {
        self.presence = PresenceClock::default();
        self.set_focus(PaneFocus::Llm);
        self.pointer.clear_residue();
        let fresh = self.presence;
        input::mouse::mouse_wheel(self, winit::keyboard::ModifiersState::empty(), MouseScrollDelta::LineDelta(0.0, 0.05));
        anyhow::ensure!(self.presence != fresh, "fractional wheel step did not advance presence");
        anyhow::ensure!(self.pointer.residue() > 0.0 && self.pointer.residue() < 1.0, "fractional control scrolled a whole row");
        let first = self.presence;
        input::mouse::mouse_wheel(self, winit::keyboard::ModifiersState::empty(), MouseScrollDelta::LineDelta(0.0, 1.0));
        anyhow::ensure!(self.presence != first, "whole wheel step did not advance presence");

        // Geometry stays with State: zero area refuses both a press and a clamped drag.
        let saved = self.pane_rects.llm;
        self.pane_rects.llm = ratatui::layout::Rect::new(0, 0, 0, 3);
        let empty = self.llm_cell_at_px((0.0, 0.0), true);
        anyhow::ensure!(empty.is_none() && self.llm_cell_at_px((0.0, 0.0), false).is_none(), "zero-area pane mapped a cell");
        self.agent_pane.press(empty);
        anyhow::ensure!(self.agent_pane.selection().is_none(), "zero-area press began a selection");
        self.pane_rects.llm = ratatui::layout::Rect::new(3, 4, 8, 3);
        // The window's own cell metrics: a point above and left of the chrome origin is outside any pane, and a
        // drag far past the pane's bottom right clamps to its last cell.
        anyhow::ensure!(self.llm_cell_at_px((-1.0, -1.0), true).is_none()
            && self.llm_cell_at_px((1.0e6, 1.0e6), false) == Some((2, 7)), "pane press/drag mapping lost rejection or clamping");
        self.pane_rects.llm = saved;
        Ok(())
    }
}

impl State {
    /// Drives the real State through both destroy paths: the window's own reply and a listing that lost the shown row.
    /// The view moves to the next session in the Sessions list, a destroy of another row leaves it, a refused destroy
    /// leaves it, and the last session leaves the empty pane.
    pub(in crate::ui) fn a_destroyed_session_moves_the_view_to_a_neighbor(&mut self) -> Result<()> {
        let (a, b) = ("<host-gone-a>".to_string(), "<host-gone-b>".to_string());
        let (a_tx, _a_rx) = tokio::sync::mpsc::unbounded_channel();
        let (b_tx, _b_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx), (b.clone(), b_tx)];
        let list = |slugs: &[&str]| {
            let mut default = ws_info("default", "attach-default");
            default.is_default = true;
            default.agent = "none".into();
            std::iter::once(default).chain(slugs.iter().map(|s| probe_row(s, &format!("id-{s}"), false))).collect::<Vec<_>>()
        };
        let destroyed = |slug: &str| crate::net::transport::WorkspaceDestroyedInfo {
            workspace_id: format!("id-{slug}"), slug: slug.into(), label: slug.into(), toml_removed: true, kept: None, chat_kept: false,
        };
        self.on_workspaces(a.clone(), list(&["s1", "s2", "s3"]));
        self.on_workspaces(b.clone(), list(&["t1"]));
        self.switch_to_workspace(a.clone(), Some("s2".into()), None, false);
        let at = |state: &Self, host: &HostKey, slug: Option<&str>| *state.selected.host() == *host && state.selected.workspace_id().as_deref() == slug;
        // The window's own destroy of the shown row: the reply moves the view below, and the pane follows.
        self.agent_pane.plant_held_screen();
        self.on_workspace_destroyed(a.clone(), Ok(destroyed("s2")));
        anyhow::ensure!(at(self, &a, Some("s3")) && self.agent_pane.target() == Some((a.clone(), "s3-session".into())),
            "own destroy of the shown row did not move the view to the session below");
        anyhow::ensure!(self.status.text() == "workspace destroyed · 's2' · s3 is shown now", "the destroy's words: {}", self.status.text());
        anyhow::ensure!(self.agent_pane.view(None).0 != PaneScreen::Hold,
            "the gone session's screen is held under its neighbor");
        // The listing that follows has the neighbor and moves nothing; a destroy of a row not shown moves nothing.
        self.on_workspaces(a.clone(), list(&["s1", "s3"]));
        self.on_workspace_destroyed(a.clone(), Ok(destroyed("s1")));
        anyhow::ensure!(at(self, &a, Some("s3")), "a destroy of another row moved the view");
        // A refused destroy, then a destroy of another row answered: the view stays on a living row.
        self.on_workspace_destroyed(a.clone(), Err("refused".into()));
        self.on_workspace_destroyed(a.clone(), Ok(destroyed("s1")));
        anyhow::ensure!(at(self, &a, Some("s3")), "a refused destroy then another's moved the view off a living session");
        // A destroy by another window: the listing lost the shown row; the view crosses to the next computer.
        self.on_workspaces(a.clone(), list(&[]));
        anyhow::ensure!(at(self, &b, Some("t1")) && self.agent_pane.target() == Some((b.clone(), "t1-session".into())),
            "a listing that lost the shown row did not move the view to the next computer's session");
        // Its destroy, with no session left anywhere: the no-session state shows an empty pane.
        self.on_workspaces(b.clone(), list(&[]));
        anyhow::ensure!(at(self, &b, None) && self.agent_pane.target().is_none() && self.agent_pane.view(None).0 == PaneScreen::Empty,
            "the last session's destroy did not leave the empty no-session state");
        Ok(())
    }
}

impl State {
    /// Drives the real State through the window's own create while a listing arrives first: the listing holds the new
    /// session and places it behind the session the person is on, which is pinned in the first slot; the create's reply
    /// (`on_workspace_created`, with its real switch) puts the new session first, and the next listing keeps it there.
    /// The one call of `place_created` in the handler is what this holds.
    pub(in crate::ui) fn a_session_started_from_this_window_is_first_after_its_reply(&mut self) -> Result<()> {
        let a = "<host-new-a>".to_string();
        let (a_tx, _a_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx)];
        let was = self.row_presentation.order();
        let badged = self.badged_keys();
        self.row_presentation.set_order(crate::ui::session::StripOrder::Recent, badged);
        let list = |rows: &[(&str, &str)]| {
            let mut default = ws_info("default", "attach-default");
            default.is_default = true;
            default.agent = "none".into();
            std::iter::once(default)
                .chain(rows.iter().map(|(slug, active_at)| {
                    let mut row = probe_row(slug, &format!("id-{slug}"), false);
                    row.active_at = (*active_at).into();
                    row
                }))
                .collect::<Vec<_>>()
        };
        let keys = |state: &Self| state.row_presentation.keys().iter().map(|(_, slug)| slug.clone()).collect::<Vec<_>>();
        // The person is on `s`, which holds the first slot by its time; two newer sessions then leave it there, pinned.
        self.on_workspaces(a.clone(), list(&[("s", "2026-09-08T09:09:00Z")]));
        self.switch_to_workspace(a.clone(), Some("s".into()), None, false);
        let others = [("s", "2026-09-08T09:01:00Z"), ("a2", "2026-09-08T09:03:00Z"), ("a3", "2026-09-08T09:02:00Z")];
        self.on_workspaces(a.clone(), list(&others));
        anyhow::ensure!(keys(self) == ["s", "a2", "a3"], "setup: the session the person is on is not pinned first: {:?}", keys(self));
        // The listing that arrives while the create runs.
        let with_new = [others[0], others[1], others[2], ("n", "2026-09-08T09:10:00Z")];
        self.on_workspaces(a.clone(), list(&with_new));
        anyhow::ensure!(keys(self) == ["s", "n", "a2", "a3"], "setup: the listing during the create: {:?}", keys(self));
        // The create's reply.
        self.on_workspace_created(
            a.clone(),
            Ok(crate::net::transport::WorkspaceCreatedInfo {
                workspace_id: "id-n".into(),
                slug: "n".into(),
                label: "n".into(),
                project_root: "/projects/n".into(),
                session_name: "n-session".into(), existed: false, reopened: None,
            }),
        );
        let at_reply = keys(self);
        self.on_workspaces(a.clone(), list(&with_new));
        let after = keys(self);
        let on_new = *self.selected.host() == a && self.selected.workspace_id().as_deref() == Some("n");
        // The strip's order is the State's own: leave it as it was for the fixtures that follow.
        let badged = self.badged_keys();
        self.row_presentation.set_order(was, badged);
        anyhow::ensure!(on_new, "the create's reply did not move the view to the new session");
        anyhow::ensure!(at_reply == ["n", "a2", "a3", "s"], "a session started from this window is not first at its create reply: {at_reply:?}");
        anyhow::ensure!(after == ["n", "a2", "a3", "s"], "the new session did not stay first at the next listing: {after:?}");
        Ok(())
    }
}

impl State {
    /// The window's own calls around a destroy, on a real State: the request notes its row (two destroys in flight
    /// never move the view onto each other), a refusal and a lost link end the notes (the rows are alive), and a row
    /// a listing drops loses its parked view under its own computer's key, never another computer's default nor its own computer's.
    pub(in crate::ui) fn a_destroy_in_flight_and_a_dropped_row_are_handled_by_the_window(&mut self) -> Result<()> {
        let hosts: Vec<HostKey> = ["<host-q-a>", "<host-q-b>", "<host-q-c>"].map(String::from).into();
        let mut receivers = Vec::new();
        self.conns = hosts
            .iter()
            .map(|host| {
                let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
                receivers.push(rx);
                (host.clone(), tx)
            })
            .collect();
        let (a, b, c) = (hosts[0].clone(), hosts[1].clone(), hosts[2].clone());
        let list = |default: &str, slugs: &[&str]| {
            let mut default = ws_info(default, &format!("attach-{default}"));
            default.is_default = true;
            default.agent = "none".into();
            std::iter::once(default).chain(slugs.iter().map(|s| probe_row(s, &format!("id-{s}"), false))).collect::<Vec<_>>()
        };
        let destroyed = |slug: &str| crate::net::transport::WorkspaceDestroyedInfo {
            workspace_id: format!("id-{slug}"), slug: slug.into(), label: slug.into(), toml_removed: true, kept: None, chat_kept: false,
        };
        let at = |state: &Self, host: &HostKey, slug: Option<&str>| *state.selected.host() == *host && state.selected.workspace_id().as_deref() == slug;
        self.on_workspaces(a.clone(), list("base-a", &["s1", "s2", "s3"]));
        self.on_workspaces(b.clone(), list("base-b", &["t1"]));
        self.on_workspaces(c.clone(), list("base-c", &["u1", "u2", "u3"]));
        // Two destroys in flight, then the shown row's answer: neither is a place to go.
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        self.request_destroy(&a, "id-s2").map_err(anyhow::Error::msg)?;
        self.request_destroy(&a, "id-s3").map_err(anyhow::Error::msg)?;
        self.on_workspace_destroyed(a.clone(), Ok(destroyed("s1")));
        anyhow::ensure!(at(self, &b, Some("t1")), "a destroy answered moved the view onto a row being destroyed");
        // The link to a ends before those two answered: they are taken as alive.
        self.note_connection(&a, Err("eof"));
        self.on_workspaces(a.clone(), list("base-a", &["s1", "s2", "s3"]));
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        self.on_workspace_destroyed(a.clone(), Ok(destroyed("s1")));
        anyhow::ensure!(at(self, &a, Some("s2")), "a lost link left its destroys in flight, so a living session was skipped");
        // A refusal ends the notes of its computer.
        self.switch_to_workspace(c.clone(), Some("u1".into()), None, false);
        self.request_destroy(&c, "id-u2").map_err(anyhow::Error::msg)?;
        self.on_workspace_destroyed(c.clone(), Err("refused".into()));
        self.on_workspace_destroyed(c.clone(), Ok(destroyed("u1")));
        anyhow::ensure!(at(self, &c, Some("u2")), "a refused destroy left its row skipped as a neighbor");
        // A row a listing drops: its parked view goes under its own computer's key. Computer b has a session named
        // as the default row of computer a, and a default row of its own that was visited and left.
        self.on_workspaces(a.clone(), list("base-a", &["v1"]));
        self.on_workspaces(b.clone(), {
            let mut rows = list("base-b", &[]);
            rows.push(probe_row("base-a", "id-b-base-a", false));
            rows
        });
        self.switch_to_workspace(b.clone(), None, None, false);
        self.switch_to_workspace(a.clone(), None, None, false);
        self.switch_to_workspace(b.clone(), Some("base-a".into()), None, false);
        self.switch_to_workspace(a.clone(), None, None, false);
        self.switch_to_workspace(a.clone(), Some("v1".into()), None, false);
        let (twin, a_default, b_default) =
            ((b.clone(), "base-a".to_string()), (a.clone(), "<default>".to_string()), (b.clone(), "<default>".to_string()));
        anyhow::ensure!(self.parked_views.view(&twin).is_some(), "the twin row's view was not parked");
        anyhow::ensure!(self.parked_views.view(&b_default).is_some(), "computer b's default view was not parked");
        anyhow::ensure!(self.parked_views.view(&a_default).is_some(), "computer a's default view was not parked");
        self.on_workspaces(b.clone(), list("base-b", &[]));
        anyhow::ensure!(self.parked_views.view(&twin).is_none(), "a row a listing dropped kept its parked view");
        anyhow::ensure!(self.parked_views.view(&b_default).is_some(), "dropping a row purged its computer's default view");
        anyhow::ensure!(self.parked_views.view(&a_default).is_some(),
            "dropping another computer's row purged a default row's parked view");
        drop(receivers);
        Ok(())
    }
}

impl State {
    /// A row's drawing stays with its row through a first visit, a return and the window's destroy of the shown row.
    #[allow(dead_code, reason = "runs only inside a native State, from the premise overlays; no libtest body can construct one")]
    pub(in crate::ui) fn a_rows_drawing_stays_with_its_row(&mut self) -> Result<()> {
        let a = "<host-ink>".to_string();
        let (a_tx, _a_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx)];
        let list = |rows: &[(&str, &str)]| {
            let mut default = ws_info("default", "attach-default");
            default.is_default = true;
            default.agent = "none".into();
            std::iter::once(default).chain(rows.iter().map(|(s, id)| probe_row(s, id, false))).collect::<Vec<_>>()
        };
        let base = sot_protocol::ops::InkBase::Figure { node_id: "files:plots/fit.png".into(), page: None };
        let r = crate::ui::render::quad::ScreenRect { x: 0.0, y: 0.0, w: 400.0, h: 200.0 };
        let draw = |state: &mut Self, x: f32| {
            state.ink.press(Some(&base), (x, 100.0), &r, &r, (400, 200));
            state.ink.release();
        };
        self.on_workspaces(a.clone(), list(&[("s1", "id-s1"), ("s2", "id-s2")]));
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        self.ink.set_on(true);
        draw(self, 100.0);
        self.switch_to_workspace(a.clone(), Some("s2".into()), None, false);
        anyhow::ensure!(self.ink.strokes().is_empty() && !self.ink.is_on(), "a first visit showed the row just left's drawing");
        self.ink.set_on(true);
        draw(self, 300.0);
        draw(self, 350.0);
        self.ink.set_on(false);
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        anyhow::ensure!(self.ink.strokes().len() == 1 && self.ink.is_on(), "a return did not bring the row's own drawing");
        self.switch_to_workspace(a.clone(), Some("s2".into()), None, false);
        anyhow::ensure!(self.ink.strokes().len() == 2 && !self.ink.is_on(), "the other return did not bring its own");
        let destroyed = crate::net::transport::WorkspaceDestroyedInfo {
            workspace_id: "id-s1".into(), slug: "s1".into(), label: "s1".into(), toml_removed: true, kept: None, chat_kept: false,
        };
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        self.on_workspace_destroyed(a.clone(), Ok(destroyed));
        anyhow::ensure!(self.selected.workspace_id().as_deref() == Some("s2") && self.ink.strokes().len() == 2,
            "the destroy did not move the view to s2 with its drawing");
        self.on_workspaces(a.clone(), list(&[("s1", "id-s1-next"), ("s2", "id-s2")]));
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        anyhow::ensure!(self.ink.strokes().is_empty() && !self.ink.is_on(), "a destroyed row's drawing came back to its same-slug successor");
        Ok(())
    }
}

impl State {
    /// A preview message is on the status line and in the box over the preview pane, whichever call wrote it; a newer one
    /// replaces it; the box lies inside the pane at text scale 1 and 2; and a row switch drops it.
    #[allow(dead_code, reason = "runs only inside a native State, from the premise overlays; no libtest body can construct one")]
    pub(in crate::ui) fn a_preview_message_is_on_the_status_line_and_boxed_and_a_row_switch_drops_it(&mut self) -> Result<()> {
        let a = "<host-notice>".to_string();
        let (a_tx, _a_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx)];
        let mut default = ws_info("default", "attach-default");
        default.is_default = true;
        default.agent = "none".into();
        self.on_workspaces(a.clone(), vec![default, probe_row("s1", "id-s1", false), probe_row("s2", "id-s2", false)]);
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        self.raster.hide();
        // A real call site: a crop with no picture shown.
        self.capture_roi(crate::net::transport::CropFor::Agent);
        let said = "capture: no image ROI in preview (zoom an image first)";
        anyhow::ensure!(self.status.text() == said && self.preview_notice.text() == Some(said),
            "capture_roi wrote `{}` and the box `{:?}`", self.status.text(), self.preview_notice.text());
        self.preview_says("a newer message");
        anyhow::ensure!(self.status.text() == "a newer message" && self.preview_notice.text() == Some("a newer message"),
            "a newer message did not replace both");
        let mult = self.canvas.text_scale_mult();
        for scale in [1.0, 2.0] {
            self.apply_text_scale(scale);
            self.draw_chrome()?;
            let pane = self.pane_rects.preview;
            let b = self.preview_notice.boxed(pane, std::time::Instant::now()).ok_or_else(|| anyhow::anyhow!("no box at scale {scale}"))?;
            anyhow::ensure!(b.rect.x >= pane.x && b.rect.y >= pane.y && b.rect.x + b.rect.width <= pane.x + pane.width
                && b.rect.y + b.rect.height <= pane.y + pane.height, "at scale {scale} the box {:?} is not in the pane {pane:?}", b.rect);
        }
        self.apply_text_scale(mult);
        self.switch_to_workspace(a.clone(), Some("s2".into()), None, false);
        anyhow::ensure!(self.preview_notice.text().is_none(), "a row switch kept the notice about the row left");
        Ok(())
    }
}

impl State {
    /// A row's drawer stays with its row: the row shown at start keeps what it has, a first visit is closed, a return brings the
    /// row's own tenant, Help closes on a switch, and a destroyed row's drawer does not reach its same-slug successor.
    #[allow(dead_code, reason = "runs only inside a native State, from the premise overlays; no libtest body can construct one")]
    pub(in crate::ui) fn a_rows_drawer_stays_with_its_row(&mut self) -> Result<()> {
        let a = "<host-drawer>".to_string();
        let (a_tx, _a_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx)];
        let mut default = ws_info("default", "attach-default");
        default.is_default = true;
        default.agent = "none".into();
        let rows = vec![default, probe_row("s1", "id-s1", false), probe_row("s2", "id-s2", false)];
        self.on_workspaces(a.clone(), rows.clone());
        // The row shown at start has no switch behind it: whatever drawer the window has is its own.
        let (start_host, start_row) = (self.selected.host().clone(), self.selected.workspace_id().clone());
        let focus = self.focus_prompts.focus();
        let effect = self.layout_help.toggle_drawer(DrawerContent::Repl, focus);
        effect.apply(self, None);
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        anyhow::ensure!(self.layout_help.drawer() == DrawerContent::Closed, "a first visit showed the start row's drawer");
        let focus = self.focus_prompts.focus();
        let effect = self.layout_help.toggle_drawer(DrawerContent::Chat, focus);
        effect.apply(self, None);
        self.switch_to_workspace(a.clone(), Some("s2".into()), None, false);
        anyhow::ensure!(self.layout_help.drawer() == DrawerContent::Closed, "a first visit showed the row just left's drawer");
        let effect = self.layout_help.toggle_drawer(DrawerContent::Monitor, self.focus_prompts.focus());
        effect.apply(self, None);
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        anyhow::ensure!(self.layout_help.drawer() == DrawerContent::Chat && self.layout_help.chat_shown(), "a return lost the row's Chat");
        anyhow::ensure!(!self.monitor.subscribed(), "the left row's Monitor kept its subscription");
        self.switch_to_workspace(a.clone(), Some("s2".into()), None, false);
        anyhow::ensure!(self.layout_help.drawer() == DrawerContent::Monitor && self.monitor.subscribed(),
            "the other return lost the row's Monitor or its subscription");
        let context = help::Context::default();
        self.open_help_drawer(context);
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        anyhow::ensure!(self.layout_help.drawer() == DrawerContent::Chat, "a switch under Help did not show the entered row's drawer");
        self.switch_to_workspace(start_host, start_row, None, false);
        anyhow::ensure!(self.layout_help.drawer() == DrawerContent::Repl, "a return to the start row lost the drawer it had");
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        let destroyed = crate::net::transport::WorkspaceDestroyedInfo {
            workspace_id: "id-s1".into(), slug: "s1".into(), label: "s1".into(), toml_removed: true, kept: None, chat_kept: false,
        };
        self.on_workspace_destroyed(a.clone(), Ok(destroyed));
        let mut next = rows;
        next[1] = probe_row("s1", "id-s1-next", false);
        self.on_workspaces(a.clone(), next);
        self.switch_to_workspace(a.clone(), Some("s2".into()), None, false);
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        anyhow::ensure!(self.layout_help.drawer() == DrawerContent::Closed, "a destroyed row's drawer came back to its same-slug successor");
        Ok(())
    }
}

impl State {
    /// A frame, and what it drew of the drawer: its tenant, and whether it stands at full height (it covers the preview).
    fn probe_drawer_frame(&mut self) -> Result<(DrawerContent, bool)> {
        self.redraw()?;
        Ok((self.layout_help.drawer(), self.preview_covered() && self.pane_rects.repl.height > 0))
    }

    /// The drawer's own key pressed `presses` times, as the key handler presses it.
    fn probe_press_drawer_key(&mut self, tenant: DrawerContent, presses: usize) {
        for _ in 0..presses { crate::ui::input::global_keys::step_drawer(self, tenant, None); }
    }

    fn probe_expect_frame(&mut self, want: (DrawerContent, bool), what: &str) -> Result<()> {
        let got = self.probe_drawer_frame()?;
        anyhow::ensure!(got == want, "{what}: the frame drew {got:?} (tenant, full height), not {want:?}");
        Ok(())
    }

    /// A row keeps its drawer's whole state: the tenant and whether it stands at its own height or at full height. A row
    /// first visited shows none, a row left at full height comes back at full height whichever row it was left for and
    /// whatever the other row's drawer was, and every way of changing the shown row reaches the one save and restore.
    #[allow(dead_code, reason = "runs only inside a native State, from the premise overlays; no libtest body can construct one")]
    pub(in crate::ui) fn a_rows_drawer_height_stays_with_its_row(&mut self) -> Result<()> {
        let a = "<host-height>".to_string();
        let (a_tx, _a_rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx)];
        let mut default = ws_info("default", "attach-default");
        default.is_default = true;
        default.agent = "none".into();
        let rows = vec![default, probe_row("s1", "id-s1", false), probe_row("s2", "id-s2", false)];
        self.on_workspaces(a.clone(), rows);
        // A person's step, and a switch nobody at the window asked for.
        let go = |s: &mut State, slug: &str| s.switch_to_workspace(a.clone(), Some(slug.into()), None, true);
        let unasked = |s: &mut State, slug: &str| s.switch_to_workspace(a.clone(), Some(slug.into()), None, false);
        let (own, full) = (|t| (t, false), |t| (t, true));
        // s1's REPL at full height; the layout must have one for the rest to mean anything.
        go(self, "s1");
        self.probe_press_drawer_key(DrawerContent::Repl, 2);
        self.probe_expect_frame(full(DrawerContent::Repl), "the REPL's key twice, in this window's layout")?;
        // s2, never visited, has none; back, s1 is full again with the focus in its drawer.
        go(self, "s2");
        self.probe_expect_frame(own(DrawerContent::Closed), "a first visit")?;
        go(self, "s1");
        self.probe_expect_frame(full(DrawerContent::Repl), "the return to the row left full, from a row with no drawer")?;
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Repl, "the full drawer was entered with the focus on {:?}, a pane it covers", self.focus_prompts.focus());
        // s2 with the Chat at its own height: each row shows its own, in both orders.
        go(self, "s2");
        self.probe_press_drawer_key(DrawerContent::Chat, 1);
        self.probe_expect_frame(own(DrawerContent::Chat), "s2's own height")?;
        go(self, "s1");
        self.probe_expect_frame(full(DrawerContent::Repl), "the return, from a row with a drawer open")?;
        go(self, "s2");
        self.probe_expect_frame(own(DrawerContent::Chat), "s2 kept its own height beside a full s1")?;
        // The ways of changing the shown row, each from s2 to s1 and back: the one every way ends in saves and restores.
        let host = a.clone();
        let ways: Vec<(&str, bool, Box<dyn Fn(&mut State, &str) -> Result<()>>)> = vec![
            ("the cycle keys", true, Box::new({ let host = host.clone(); move |s, slug| {
                let here = s.selected.workspace_id().clone();
                let dir = [1, -1].into_iter()
                    .find(|d| s.row_presentation.next_row(*d, &host, here.as_deref()).is_some_and(|(h, w)| h == host && w == slug))
                    .ok_or_else(|| anyhow::anyhow!("no cycle step reaches {slug}"))?;
                s.cycle_workspace(dir, true);
                Ok(())
            } })),
            ("the nav pane's Enter", true, Box::new({ let host = host.clone(); move |s, slug| {
                // The Sessions list with the row under the cursor, and the handler the Enter key calls.
                let mut row = node(&format!("sessions:{slug}"), slug, false);
                row.kind = "session".into();
                row.payload = serde_json::json!({"host": host, "workspace_id": format!("id-{slug}"), "slug": slug,
                    "name": format!("{slug}-session")}).as_object().unwrap().clone();
                s.nav.set_root(node("sessions:", "sessions", true), vec![row]);
                s.nav.select(1);
                let _ = session::keys::session_enter_key(s);
                Ok(())
            } })),
            ("goto, the control command", false, Box::new({ let host = host.clone(); move |s, slug| {
                s.dispatch_fe_command(Some(&host), FeCommand::Workspace { slug: Some(slug.into()) });
                Ok(())
            } })),
            ("a row that closed, the move to its neighbor", false, Box::new({ let host = host.clone(); move |s, slug| {
                s.apply_leave(host.clone(), Leave::To((host.clone(), slug.into())), false, "a row that closed".into());
                Ok(())
            } })),
        ];
        for (name, person, way) in &ways {
            // The focus is in s2's open drawer, a pane full height leaves drawn, so every way finds the height.
            way(self, "s1")?;
            self.probe_expect_frame(full(DrawerContent::Repl), &format!("{name}: the arrival at the full row"))?;
            anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Repl, "{name} (person {person}): the focus left the drawer");
            way(self, "s2")?;
            self.probe_expect_frame(own(DrawerContent::Chat), &format!("{name}: the arrival at the row at its own height"))?;
        }
        // The person's own example: s1 full with the keys in its drawer, a step to s2 with no drawer (the keys go to the nav
        // pane), a step back. A person's step finds s1 full with the keys in its drawer; a request nobody at the window
        // made leaves the keys where they were and shows s1 at its own height (the frame ends the height).
        go(self, "s2");
        self.probe_press_drawer_key(DrawerContent::Chat, 2);
        for (name, person, way) in &ways {
            go(self, "s1");
            self.probe_expect_frame(full(DrawerContent::Repl), &format!("{name}: s1 full before the step away"))?;
            go(self, "s2");
            self.probe_expect_frame(own(DrawerContent::Closed), &format!("{name}: s2 has no drawer"))?;
            self.focus_prompts.set_focus(PaneFocus::NavTree);
            way(self, "s1")?;
            if *person {
                self.probe_expect_frame(full(DrawerContent::Repl), &format!("{name}: a step from the nav pane to the full row"))?;
                anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Repl, "{name}: the keys did not go to the full drawer: {:?}", self.focus_prompts.focus());
            } else {
                self.probe_expect_frame(own(DrawerContent::Repl), &format!("{name}: a request nobody made, with the keys on the nav pane"))?;
                anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::NavTree, "{name}: a request nobody made moved the keys to {:?}", self.focus_prompts.focus());
                self.probe_press_drawer_key(DrawerContent::Repl, 1);
            }
        }
        go(self, "s2");
        self.probe_press_drawer_key(DrawerContent::Chat, 1);
        // The default row, which a destroy with no neighbor shows, keeps its own: full while it is left, shown again
        // by the leave that has no neighbor.
        go(self, "default");
        self.probe_press_drawer_key(DrawerContent::Chat, 2);
        self.probe_expect_frame(full(DrawerContent::Chat), "the default row at full height")?;
        go(self, "s2");
        self.apply_leave(a.clone(), Leave::NoSession, false, "s2".into());
        self.probe_expect_frame(full(DrawerContent::Chat), "the leave with no neighbor")?;
        // A row created while s1 is shown is a first visit, and s1 is as it was left.
        go(self, "s1");
        self.on_workspace_created(a.clone(), Ok(crate::net::transport::WorkspaceCreatedInfo {
            workspace_id: "id-s3".into(), slug: "s3".into(), label: "s3".into(), project_root: "/tmp/s3".into(),
            session_name: "s3-session".into(), existed: false, reopened: None,
        }));
        self.probe_expect_frame(own(DrawerContent::Closed), "the row just created")?;
        go(self, "s1");
        self.probe_expect_frame(full(DrawerContent::Repl), "the return from a created row")?;
        // An edit open on the arriving row is shaped before the frame decides what the pane shows, from a full
        // drawer and under one: s2 is left with no drawer and its edit, s1 at full height with its own.
        go(self, "s2");
        self.probe_press_drawer_key(DrawerContent::Chat, 2);
        self.editor.arm_file("files:two.txt".into());
        self.editor.open_file("files:two.txt", true, "alpha\nbeta".into(), "v".into());
        go(self, "s1");
        self.editor.arm_file("files:one.txt".into());
        self.editor.open_file("files:one.txt", true, "alpha\nbeta".into(), "v".into());
        go(self, "s2");
        self.probe_expect_frame(own(DrawerContent::Closed), "s2 after its drawer closed")?;
        anyhow::ensure!(self.editor.is_editing() && self.editor.shaped().is_some() && !self.editor.needs_reshape(),
            "the arrival at an edit from a full drawer left it unshaped after the first frame");
        go(self, "s1");
        self.probe_expect_frame(full(DrawerContent::Repl), "s1 with an edit open")?;
        self.layout_help.uncover_preview();
        self.probe_expect_frame(own(DrawerContent::Repl), "an answer that is the preview ends the full height")?;
        anyhow::ensure!(self.editor.is_editing() && self.editor.shaped().is_some() && !self.editor.needs_reshape(),
            "the edit was not shaped when the pane's width came back");
        // A switch nobody asked for, with the focus on the nav pane or the preview, moves no focus and shows s1 at its own
        // height (the frame ends the height a covered focus cannot keep); the chat's draft gets no key.
        for focus in [PaneFocus::NavTree, PaneFocus::Preview] {
            self.probe_press_drawer_key(DrawerContent::Repl, 1);
            self.probe_expect_frame(full(DrawerContent::Repl), "s1 made full again")?;
            go(self, "s2");
            self.focus_prompts.set_focus(focus);
            unasked(self, "s1");
            anyhow::ensure!(self.focus_prompts.focus() == focus, "a switch nobody asked for moved the focus from {focus:?} to {:?}", self.focus_prompts.focus());
            self.probe_expect_frame(own(DrawerContent::Repl), &format!("the arrival nobody asked for, focus on {focus:?}"))?;
            anyhow::ensure!(self.focus_prompts.focus() == focus, "the frame moved the focus from {focus:?}");
        }
        // A person's step with a pane maximized: the maximize and the focus stay, and the drawer is not made the pane.
        self.probe_press_drawer_key(DrawerContent::Repl, 1);
        self.probe_expect_frame(full(DrawerContent::Repl), "s1 made full once more")?;
        go(self, "s2");
        self.focus_prompts.set_focus(PaneFocus::Preview);
        let (context, gates) = (self.help_context(), self.layout_gates());
        self.layout_help.layout_action(Some(crate::ui::input::keybindings::Action::MaximizePane), &context, PaneFocus::Preview, gates);
        go(self, "s1");
        anyhow::ensure!(self.focus_prompts.focus() == PaneFocus::Preview && self.layout_help.maximized(),
            "a step with the preview maximized moved the focus to {:?} (maximized {})", self.focus_prompts.focus(), self.layout_help.maximized());
        // The next fixture meets the window whole.
        self.layout_help.uncover_preview();
        anyhow::ensure!(!self.layout_help.maximized(), "the maximize was not restored");
        Ok(())
    }
}

/// The `preview.get`s the window wrote, as `(node, row, generation)`.
fn previews_asked(rx: &mut ProbeRx) -> Vec<(String, Option<String>, u64)> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|request| match request {
            OutgoingReq::PreviewGet { node_id, workspace_id, generation, .. } | OutgoingReq::ReturnPreview { node_id, workspace_id, generation, .. } => Some((node_id, workspace_id, generation)),
            _ => None,
        })
        .collect()
}

impl State {
    /// The preview pane's flowed text.
    fn probe_preview_text(&self) -> String {
        self.shaped.md().buffer.lines.iter().map(|line| line.text()).collect::<Vec<_>>().join("\n")
    }

    /// Show `slug`, answer its tree requests and let its cursor's follow fire: the generation of its README's request.
    fn probe_follow_visit(&mut self, host: &HostKey, slug: &str, wire: &mut TreeWire<'_>, rx: &mut ProbeRx) -> Result<u64> {
        self.switch_to_workspace(host.clone(), Some(slug.into()), None, false);
        self.serve_result_requests(wire, rx, &["README.md"], Hold::Nothing)?;
        self.maybe_fire_preview();
        let asked = previews_asked(rx);
        asked
            .iter()
            .find(|(node, row, _)| node == "files:README.md" && row.as_deref() == Some(slug))
            .map(|(_, _, generation)| *generation)
            .ok_or_else(|| anyhow::anyhow!("{slug}: the cursor's follow asked for no README: {asked:?}"))
    }

    fn probe_answer_readme(&mut self, host: &HostKey, slug: &str, words: &str, generation: u64) {
        self.on_preview(host.clone(), Some("files:README.md".into()), Some(slug.into()), "text/plain".into(),
            format!("{words}\n").into_bytes(), None, generation);
    }

    /// A row left before its preview came back shows its own file when the person returns: the cursor's follow asks
    /// for it again, and the text of another row is in its pane neither at its first visit nor on its return.
    #[allow(dead_code, reason = "runs only inside a native State, from the premise overlays; no libtest body can construct one")]
    pub(in crate::ui) fn a_row_left_before_its_preview_came_back_shows_its_own(&mut self) -> Result<()> {
        let (a, mut rx, events) = self.prepare_lifetime_probe("<host-follow>", "id-follow");
        self.on_workspaces(a.clone(), vec![
            probe_row("base", &format!("id-base-{a}"), true),
            probe_row("project", "id-follow", false),
            probe_row("other", "id-other", false),
            probe_row("answered", "id-answered", false),
            probe_row("refused", "id-refused", false),
            probe_row("pending", "id-pending", false),
        ]);
        let mut wire = TreeWire::new(&a, &events)?;
        let other_words = "the other row's words";
        let other = self.probe_follow_visit(&a, "other", &mut wire, &mut rx)?;
        self.probe_answer_readme(&a, "other", other_words, other);
        anyhow::ensure!(self.probe_preview_text().contains(other_words), "the other row's README was not shown");
        // The project row's first visit asks for its README; the person goes back to the other row before it comes
        // back, and the reply, arriving while another row is shown, is dropped.
        let project = self.probe_follow_visit(&a, "project", &mut wire, &mut rx)?;
        let first_visit_leaked = self.probe_preview_text().contains(other_words);
        self.switch_to_workspace(a.clone(), Some("other".into()), None, false);
        self.serve_result_requests(&mut wire, &mut rx, &["README.md"], Hold::Nothing)?;
        self.probe_answer_readme(&a, "project", "the project's own words", project);
        // Back to the project row, its cursor still on its README.
        self.switch_to_workspace(a.clone(), Some("project".into()), None, false);
        self.serve_result_requests(&mut wire, &mut rx, &["README.md"], Hold::Nothing)?;
        self.maybe_fire_preview();
        let again = previews_asked(&mut rx)
            .into_iter()
            .find(|(node, row, _)| node == "files:README.md" && row.as_deref() == Some("project"))
            .map(|(_, _, generation)| generation);
        let return_leaked = self.probe_preview_text().contains(other_words);
        anyhow::ensure!(
            !first_visit_leaked && again.is_some() && !return_leaked,
            "a row left before its preview came back: another row's text in its pane at its first visit: \
             {first_visit_leaked}; its README asked for again on return: {}; another row's text in its pane on return: \
             {return_leaked}",
            again.is_some()
        );
        self.probe_answer_readme(&a, "project", "the project's own words", again.unwrap_or_default());
        anyhow::ensure!(self.probe_preview_text().contains("the project's own words"), "the project row's own README did not show");

        // The keep side: a row whose bytes answered its request, and a row the daemon refused, ask nothing on any
        // return; a row never answered asks once per return and stops once answered.
        let answered = self.probe_follow_visit(&a, "answered", &mut wire, &mut rx)?;
        self.probe_answer_readme(&a, "answered", "the answered row's words", answered);
        let refused = self.probe_follow_visit(&a, "refused", &mut wire, &mut rx)?;
        self.on_preview_get_failed(a.clone(), Some("files:README.md".into()), Some("refused".into()), refused,
            "kernel_unavailable".into());
        self.probe_follow_visit(&a, "pending", &mut wire, &mut rx)?;
        let mut asks = Vec::new();
        for _ in 0..3 {
            let (answered_asks, answered_text) = self.probe_return(&a, "answered", &mut wire, &mut rx, other_words)?;
            let (refused_asks, refused_text) = self.probe_return(&a, "refused", &mut wire, &mut rx, other_words)?;
            anyhow::ensure!(
                answered_asks.is_empty() && answered_text.0 && !answered_text.1,
                "an answered row returned to asked {answered_asks:?}; its own words shown {}, another row's {}",
                answered_text.0, answered_text.1
            );
            anyhow::ensure!(
                refused_asks.is_empty() && !refused_text.1 && self.preview_requests.fired_refused(),
                "a refused row returned to asked {refused_asks:?}; another row's text shown {}; still marked refused {}",
                refused_text.1, self.preview_requests.fired_refused()
            );
            asks.push(self.probe_return(&a, "pending", &mut wire, &mut rx, other_words)?.0);
        }
        anyhow::ensure!(
            asks.iter().all(|asked| asked.len() == 1),
            "a row never answered must ask exactly once per return: {asks:?}"
        );
        let last = asks[2][0];
        self.probe_answer_readme(&a, "pending", "the pending row's words", last);
        for _ in 0..3 {
            let (again, text) = self.probe_return(&a, "pending", &mut wire, &mut rx, other_words)?;
            anyhow::ensure!(again.is_empty() && text.0, "a row answered after its returns asked {again:?} (own words {})", text.0);
        }
        Ok(())
    }

    /// Leave for the other row and come back to `slug`: the generations of the README requests the return asked
    /// for, and whether its pane shows `(its own answer, the other row's words)`.
    fn probe_return(
        &mut self,
        host: &HostKey,
        slug: &str,
        wire: &mut TreeWire<'_>,
        rx: &mut ProbeRx,
        other_words: &str,
    ) -> Result<(Vec<u64>, (bool, bool))> {
        self.switch_to_workspace(host.clone(), Some("other".into()), None, false);
        self.serve_result_requests(wire, rx, &["README.md"], Hold::Nothing)?;
        self.maybe_fire_preview();
        let _ = previews_asked(rx);
        self.switch_to_workspace(host.clone(), Some(slug.into()), None, false);
        self.serve_result_requests(wire, rx, &["README.md"], Hold::Nothing)?;
        self.maybe_fire_preview();
        let asks = previews_asked(rx)
            .into_iter()
            .filter(|(node, row, _)| node == "files:README.md" && row.as_deref() == Some(slug))
            .map(|(_, _, generation)| generation)
            .collect();
        let text = self.probe_preview_text();
        Ok((asks, (text.contains(&format!("the {slug} row's words")), text.contains(other_words))))
    }
}

impl State {
    /// The connection line never says `connected` for the selected computer while its link is down. The links' events come
    /// through the window's own queue: the drop is shown at once, and a word written then, the end of its hold, another
    /// computer's re-list and a switch to a row on the down computer all leave its disconnect's words; its own reconnect
    /// brings `connected` back.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn the_connection_line_never_says_connected_for_a_computer_whose_link_is_down(&mut self) -> Result<()> {
        let (near, far) = ("<host-link-near>".to_string(), "<host-link-far>".to_string());
        let (near_tx, _near_rx) = tokio::sync::mpsc::unbounded_channel();
        let (far_tx, _far_rx) = tokio::sync::mpsc::unbounded_channel();
        let (events, receiver) = std::sync::mpsc::channel();
        let saved = (
            std::mem::replace(&mut self.conns, vec![(near.clone(), near_tx), (far.clone(), far_tx)]),
            std::mem::replace(&mut self.evt_rx, receiver),
            (self.selected.host().clone(), self.selected.workspace_id().clone()),
        );
        let result = self.connection_line_run(&near, &far, &events);
        let (conns, evt_rx, (host, row)) = saved;
        (self.conns, self.evt_rx) = (conns, evt_rx);
        self.selected.select_for_test(host, row);
        result
    }

    fn connection_line_run(&mut self, near: &HostKey, far: &HostKey, events: &std::sync::mpsc::Sender<(HostKey, crate::net::transport::IncomingEvt)>) -> Result<()> {
        use crate::net::transport::IncomingEvt;
        let send = |host: &HostKey, evt: IncomingEvt| events.send((host.clone(), evt)).map_err(|_| anyhow::anyhow!("the fixture's event channel closed"));
        let hello = || IncomingEvt::Connected {
            session_id: "session".into(), revision: 0, host: None, project_root: None, proxy: false,
            resolved: crate::net::transport::ResolvedDial::Local, backend_version: "test".into(), repl_running: Vec::new(), repl_text: Vec::new(),
            posts_as_person: true,
                keeps_page_slots: false, keeps_projects: false,
        };
        let listing = |slug: &str| IncomingEvt::Workspaces { workspaces: vec![ws_info(slug, &format!("attach-{slug}"))] };
        // A switch's own words (if any) end with their hold, and the line is what the rebuild writes.
        let settle = |state: &mut Self| { let _ = state.expire_status_hold(std::time::Instant::now() + crate::ui::chrome::NOTIFY_STICKY); };
        send(near, hello())?;
        send(far, hello())?;
        send(near, listing("here"))?;
        send(far, listing("there"))?;
        self.drain_events();
        self.switch_to_workspace(far.clone(), Some("there".into()), None, false);
        settle(self);
        let up = self.status.text().to_string();
        anyhow::ensure!(up.starts_with("connected · "), "with both links up the line says {up:?}");
        // The far computer's link drops: shown at once.
        send(far, IncomingEvt::Disconnected { reason: "dial failed".into(), refused: false })?;
        self.drain_events();
        let down = self.status.text().to_string();
        anyhow::ensure!(down == "disconnected · dial failed", "the drop shows {down:?}");
        // A word written while it is down; its hold ends.
        self.status.set("pinned · files:a.txt");
        anyhow::ensure!(self.expire_status_hold(std::time::Instant::now() + crate::ui::chrome::NOTIFY_STICKY), "the word held nothing");
        let after_hold = self.status.text().to_string();
        // The near computer's re-list.
        send(near, listing("here"))?;
        self.drain_events();
        let after_relist = self.status.text().to_string();
        // A switch to the near computer's row, then back to the row on the far one.
        self.switch_to_workspace(near.clone(), Some("here".into()), None, false);
        settle(self);
        let on_near = self.status.text().to_string();
        self.switch_to_workspace(far.clone(), Some("there".into()), None, false);
        settle(self);
        let back_on_far = self.status.text().to_string();
        // The far computer's own reconnect.
        send(far, hello())?;
        self.drain_events();
        settle(self);
        let reconnected = self.status.text().to_string();
        println!("connection-line down={down:?} after_hold={after_hold:?} after_relist={after_relist:?} on_near={on_near:?} back_on_far={back_on_far:?} reconnected={reconnected:?}");
        anyhow::ensure!(after_hold == down, "at the hold's end the line says {after_hold:?}, not {down:?}");
        anyhow::ensure!(after_relist == down, "after the near computer's re-list the line says {after_relist:?}, not {down:?}");
        anyhow::ensure!(on_near.starts_with("connected · "), "on the near computer's row the line says {on_near:?}");
        anyhow::ensure!(back_on_far == down, "back on the far computer's row the line says {back_on_far:?}, not {down:?}");
        anyhow::ensure!(reconnected.starts_with("connected · "), "after the far computer's reconnect the line says {reconnected:?}");
        Ok(())
    }
}

impl State {
    /// A word, then the selected computer's link drops (the disconnect line carries the word and holds the line), then the
    /// link comes back: the reconnect's connection line replaces the disconnect line at once, and re-lists keep it. A switch
    /// to another computer's row also ends such a line.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_reconnect_ends_a_disconnect_line_that_carried_a_word(&mut self) -> Result<()> {
        let (near, far) = ("<host-carry-near>".to_string(), "<host-carry-far>".to_string());
        let (near_tx, _near_rx) = tokio::sync::mpsc::unbounded_channel();
        let (far_tx, _far_rx) = tokio::sync::mpsc::unbounded_channel();
        let (events, receiver) = std::sync::mpsc::channel();
        let saved = (
            std::mem::replace(&mut self.conns, vec![(near.clone(), near_tx), (far.clone(), far_tx)]),
            std::mem::replace(&mut self.evt_rx, receiver),
            (self.selected.host().clone(), self.selected.workspace_id().clone()),
        );
        let result = self.carried_reconnect_run(&near, &far, &events);
        let (conns, evt_rx, (host, row)) = saved;
        (self.conns, self.evt_rx) = (conns, evt_rx);
        self.selected.select_for_test(host, row);
        result
    }

    fn carried_reconnect_run(&mut self, near: &HostKey, far: &HostKey, events: &std::sync::mpsc::Sender<(HostKey, crate::net::transport::IncomingEvt)>) -> Result<()> {
        use crate::net::transport::IncomingEvt;
        let send = |host: &HostKey, evt: IncomingEvt| events.send((host.clone(), evt)).map_err(|_| anyhow::anyhow!("the fixture's event channel closed"));
        let hello = || IncomingEvt::Connected {
            session_id: "session".into(), revision: 0, host: None, project_root: None, proxy: false,
            resolved: crate::net::transport::ResolvedDial::Local, backend_version: "test".into(), repl_running: Vec::new(), repl_text: Vec::new(),
            posts_as_person: true,
                keeps_page_slots: false, keeps_projects: false,
        };
        let listing = |slug: &str| IncomingEvt::Workspaces { workspaces: vec![ws_info(slug, &format!("attach-{slug}"))] };
        send(near, hello())?;
        send(far, hello())?;
        send(near, listing("here"))?;
        send(far, listing("there"))?;
        self.drain_events();
        self.switch_to_workspace(far.clone(), Some("there".into()), None, false);
        let _ = self.expire_status_hold(std::time::Instant::now() + crate::ui::chrome::NOTIFY_STICKY);
        // A word, then the far link drops: the drop carries it.
        self.status.set("pinned · files:a.txt");
        send(far, IncomingEvt::Disconnected { reason: "eof — retry in 250ms (F5 to retry now)".into(), refused: false })?;
        self.drain_events();
        let dropped = self.status.text().to_string();
        // The far link comes back, and both computers re-list.
        send(far, hello())?;
        self.drain_events();
        let reconnected = self.status.text().to_string();
        send(near, listing("here"))?;
        send(far, listing("there"))?;
        self.drain_events();
        let relisted = self.status.text().to_string();
        println!("carried-reconnect dropped={dropped:?} reconnected={reconnected:?} relisted={relisted:?}");
        anyhow::ensure!(dropped.starts_with("disconnected") && dropped.ends_with("pinned · files:a.txt"), "the drop shows {dropped:?}");
        anyhow::ensure!(reconnected.starts_with("connected · "), "with the far link up again the line says {reconnected:?}");
        anyhow::ensure!(relisted.starts_with("connected · "), "after the re-lists the line says {relisted:?}");
        // A word, the far link drops again, and the person switches to the near computer's row: the carried line, about a
        // computer no row shown is on, gives way to the near computer's connection line.
        self.status.set("pinned · files:b.txt");
        send(far, IncomingEvt::Disconnected { reason: "eof".into(), refused: false })?;
        self.drain_events();
        let dropped_again = self.status.text().to_string();
        self.switch_to_workspace(near.clone(), Some("here".into()), None, false);
        let switched = self.status.text().to_string();
        println!("carried-switch dropped={dropped_again:?} switched_to_near={switched:?}");
        anyhow::ensure!(dropped_again.starts_with("disconnected") && dropped_again.ends_with("pinned · files:b.txt"), "the drop shows {dropped_again:?}");
        anyhow::ensure!(!switched.starts_with("disconnected"), "on the near computer's row the line says {switched:?}");
        Ok(())
    }
}

impl State {
    /// A fetch's failure is said on the status line when it answers the person's own request, and in the preview's box
    /// alone when it answers a re-fetch that no request of theirs waits behind: after a reconnect and after a watcher's
    /// change, each with the person's selection unanswered and answered. The pane the box leaves behind is still marked
    /// stale in its title once the box is gone. An upload says what it sends when it starts, before any progress line.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_refetch_failure_is_said_by_whose_request_it_answers(&mut self) -> Result<()> {
        let a = "<host-refetch>".to_string();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let (events, receiver) = std::sync::mpsc::channel();
        let saved = (
            std::mem::replace(&mut self.conns, vec![(a.clone(), tx)]),
            std::mem::replace(&mut self.evt_rx, receiver),
            (self.selected.host().clone(), self.selected.workspace_id().clone()),
        );
        let result = self.refetch_failure_run(&a, &mut rx, &events);
        let (conns, evt_rx, (host, row)) = saved;
        (self.conns, self.evt_rx) = (conns, evt_rx);
        self.selected.select_for_test(host, row);
        self.preview_requests.forget_fired();
        self.preview_notice.clear();
        self.file_ops.abort_upload();
        result
    }

    fn refetch_failure_run(
        &mut self, a: &HostKey, rx: &mut ProbeRx, events: &std::sync::mpsc::Sender<(HostKey, crate::net::transport::IncomingEvt)>,
    ) -> Result<()> {
        use crate::net::transport::IncomingEvt;
        let node = "files:out/run.h5".to_string();
        let hello = || IncomingEvt::Connected {
            session_id: "session".into(), revision: 0, host: None, project_root: None, proxy: false,
            resolved: crate::net::transport::ResolvedDial::Local, backend_version: "test".into(), repl_running: Vec::new(), repl_text: Vec::new(),
            posts_as_person: true,
                keeps_page_slots: false, keeps_projects: false,
        };
        let mut default = ws_info("default", "attach-default");
        default.is_default = true;
        default.agent = "none".into();
        self.on_workspaces(a.clone(), vec![default, probe_row("s1", "id-s1", false)]);
        self.switch_to_workspace(a.clone(), Some("s1".into()), None, false);
        let _ = previews_asked(rx);
        let changed = |state: &mut State| {
            let row = state.selected.workspace_id().clone();
            state.on_preview_changed(a.clone(), serde_json::json!({ "kind": "modified", "workspace_id": row, "node_id": node }));
        };
        let reconnected = |state: &mut State| -> Result<()> {
            events.send((a.clone(), hello())).map_err(|_| anyhow::anyhow!("the fixture's event channel closed"))?;
            state.drain_events();
            Ok(())
        };
        // For each way a re-fetch is issued, the person's selection first unanswered and then answered: the re-fetch it
        // sends, failed, with what the status line and the box then say.
        let mut said = Vec::new();
        for (way, issue) in [("a reconnect", &reconnected as &dyn Fn(&mut State) -> Result<()>), ("a watcher's change", &|state: &mut State| { changed(state); Ok(()) })] {
            for answered in [false, true] {
                self.status.clear();
                self.preview_notice.clear();
                self.preview_requests.record_fired(node.clone());
                let selection = self.next_preview_gen();
                if answered {
                    self.probe_install_preview(a, &node, selection);
                }
                issue(self)?;
                let (_, _, generation) = previews_asked(rx)
                    .into_iter()
                    .rev()
                    .find(|(asked, _, _)| *asked == node)
                    .ok_or_else(|| anyhow::anyhow!("{way} sent no re-fetch of {node}"))?;
                self.on_preview_get_failed(a.clone(), Some(node.clone()), self.selected.workspace_id().clone(), generation, "kernel_unavailable".into());
                let on_line = self.status.text().contains("preview failed");
                let in_box = self.preview_notice.text().is_some_and(|text| text.contains("preview failed"));
                println!("refetch-failure way={way:?} selection_answered={answered} on_the_line={on_line} in_the_box={in_box}");
                said.push((way, answered, on_line, in_box));
                if answered {
                    // The box fades and is gone; the pane is still the old content, and its title says it was refused.
                    self.preview_notice.clear();
                    let title = self.preview_pane_name().unwrap_or_default();
                    anyhow::ensure!(title.contains("REFUSED"), "after {way}'s failure and the box gone the title reads {title:?}");
                }
            }
        }
        for (way, answered, on_line, in_box) in said {
            // Unanswered: the failure answers the person, who is told on the line. Answered: another program's, the box alone.
            anyhow::ensure!(in_box && on_line == !answered, "{way}, selection answered {answered}: on the line {on_line}, in the box {in_box}");
        }
        // The upload's start words are on the line right after the start; a progress line waits behind them.
        let file = std::env::temp_dir().join(format!("sot-fixture-upload-{}.txt", std::process::id()));
        std::fs::write(&file, b"x")?;
        self.status.clear();
        self.begin_uploads([file.clone()].into(), "/data/run".into(), "files:run".into());
        let after_start = self.status.text().to_string();
        let _ = std::fs::remove_file(&file);
        println!("upload-start line={after_start:?}");
        anyhow::ensure!(
            after_start == format!("upload · {} → /data/run", file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            "an upload's start said {after_start:?}"
        );
        Ok(())
    }
}

#[path = "preview_return_tests.rs"]
mod preview_return_tests;

impl State {
    /// The words of a file a session's command showed: pending while the switch to that session waits for it, the shown
    /// file's words once it is installed (a return to a session that shows the same bytes too), and none of them over
    /// another session, whether the file had shown or not.
    pub(in crate::ui) fn a_held_files_words_end_when_it_shows_and_stay_with_their_session(&mut self) -> Result<()> {
        let a = "<host-held>".to_string();
        let (a_tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(a.clone(), a_tx)];
        let mut default = ws_info("default", "attach-default");
        default.is_default = true;
        default.agent = "none".into();
        let rows = ["s1", "s2", "s3", "s4"].map(|slug| probe_row(slug, &format!("id-{slug}"), false));
        self.on_workspaces(a.clone(), std::iter::once(default).chain(rows).collect());
        self.status.clear();
        self.switch_to_workspace(a.clone(), Some("s3".into()), None, true);
        let mut lines: Vec<(&str, String)> = Vec::new();
        for (turn, slug, path, shows) in [
            ("shown", "s2", "notes.txt", true),
            ("left before it shows", "s1", "late.txt", false),
            ("the same file again", "s2", "notes.txt", true),
        ] {
            self.mark_pending_nav(a.clone(), slug.into(), path.into());
            previews_asked(&mut rx);
            self.switch_to_workspace(a.clone(), Some(slug.into()), None, true);
            lines.push((turn, self.status.text().into()));
            let node = format!("files:{path}");
            let asked = previews_asked(&mut rx);
            let generation = asked.iter().rev().find(|(id, _, _)| *id == node).map(|(_, _, generation)| *generation)
                .ok_or_else(|| anyhow::anyhow!("{turn}: the switch asked for no {node}: {asked:?}"))?;
            if shows {
                self.probe_install_preview(&a, &node, generation);
                lines.push((turn, self.status.text().into()));
            }
            self.switch_to_workspace(a.clone(), Some("s3".into()), None, true);
            lines.push((turn, self.status.text().into()));
        }
        // The other words for a shown file: the session on screen had its own command show one.
        let command = r#"{"sot_ui":{"v":1,"cmd":"nav.preview","workspace":"s3","mode":"files","path":"here.txt"}}"#;
        let envelope = parse_nav_envelope(command).ok_or_else(|| anyhow::anyhow!("no envelope"))?;
        self.handle_nav_envelope(&a, &envelope);
        lines.push(("in its own session", self.status.text().into()));
        self.switch_to_workspace(a.clone(), Some("s4".into()), None, true);
        lines.push(("in its own session", self.status.text().into()));
        self.status.clear();
        let none = "no word of it";
        let seen: Vec<(&str, &str)> = lines.iter().map(|(turn, line)| (*turn, if line.contains(".txt") { line.as_str() } else { none })).collect();
        let want = [
            ("shown", "nav ← agent (pending) · notes.txt"),
            ("shown", "nav ← agent · notes.txt"),
            ("shown", none),
            ("left before it shows", "nav ← agent (pending) · late.txt"),
            ("left before it shows", none),
            ("the same file again", "nav ← agent (pending) · notes.txt"),
            ("the same file again", "nav ← agent · notes.txt"),
            ("the same file again", none),
            ("in its own session", "nav ← agent · here.txt"),
            ("in its own session", none),
        ];
        anyhow::ensure!(seen == want, "the status line: {seen:?}, not {want:?}");
        Ok(())
    }
}
