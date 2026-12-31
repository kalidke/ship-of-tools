// server/mod.rs — listener orchestration + transport-agnostic per-connection task.
//
// Spawns the local-socket listener (interprocess) per the Opts the user
// passed. Each accepted stream gets split into AsyncRead/AsyncWrite halves
// and handed to a generic `handle_connection`. The daemon TCP listener (and
// its app-token gate) was removed in 0.4.0 — see ADR 0010's update block;
// the socket's boundary is OS ownership of its private parent path.
//
// Conventional socket strings:
//   Linux/Mac: filesystem path,  e.g. `/tmp/sot-spike.sock`
//   Windows:   named pipe,       e.g. `\\.\pipe\sot-spike`
// interprocess accepts both verbatim via `GenericFilePath::to_fs_name`.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use sot_protocol::{
    codec, op, FeCommandEvt, Frame, HostLatest, Kind, MonitorTickEvt,
};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::clients::Clients;
use crate::files::tree::FilesMode;
use crate::sidecars::mathjax::MathJax;
use crate::paths;
use crate::pages::start_page_servers;
use crate::sidecars::pluto::Pluto;
use crate::sidecars::repl::ReplFrameMsg;
use crate::session::Session;
use crate::files::watcher::{PreviewChanged, Watcher};
use crate::comm::mail::bus::AgentMessage;
use crate::rows::WorkspaceChanged;
use crate::rows::store;
use crate::rows::Workspaces;
use crate::Opts;
use tokio::sync::{broadcast, mpsc, Semaphore};
use tokio::task::JoinSet;

// Private: a service reaches the server through its handler's arguments, so a module that names `crate::server::`
// outside this folder does not compile. The two items the binary's entry needs are re-exported below.
mod conn;
mod context;
mod dispatch;
mod events;
mod hello;
mod listen;
mod reply;

#[cfg(unix)]
pub(crate) use listen::refuse_live_socket;
pub(crate) use listen::refusal_code;

use sot_protocol::reply::write_frame_to;
use context::Services;
use listen::{run_local, take_daemon_lock};
use crate::rows::anchor::seed_default_row;

pub async fn run(opts: Opts) -> Result<()> {
    // Lock first: one daemon per state root, held until this process ends
    // (a kill included), so a successor never reads the registry while its
    // predecessor is still shutting down. With no state root there is no
    // record to fence, the same posture as the resume skip below.
    let _daemon_lock = take_daemon_lock(&opts).await?;
    crate::sidecars::repl::host::mark_serving();

    // Only the daemon that holds the lock refreshes the hub's relay units: a `sotd.service` start that waits out another
    // holder and exits is not restarted into a reload of the user manager.
    #[cfg(target_os = "linux")]
    crate::topology::relay_units::spawn_refresh_at_start();

    // A daemon that ended without its terminal (a crash, a SIGKILL) left its Julia children's temporary folders.
    crate::sidecars::child::sweep_gone();

    // ADR 0046 decision 1: resolve this daemon's declared host at boot,
    // fatal if it can't be named, so the failure is a boot error rather
    // than a per-hello one. Pin the (bare, S4) own-listener endpoint from
    // `opts.socket` before it's consumed by value below; it is read by
    // `pty::awareness_env` for every pane/capsule this daemon ever spawns
    // (SOT_SOCKET only — the declared host is never pinned into a spawned
    // child's env; see `awareness_env`'s own doc).
    let _ = crate::rows::store::declared_host();
    if let Some(path) = opts.socket.as_deref() {
        crate::agents::awareness::set_own_endpoint(path);
    }

    let session = Session::new();
    let (sid, _) = session.snapshot().await;
    tracing::info!(session_id = %sid, "session ready");

    let files_mode = Arc::new(FilesMode::new(opts.project_root.clone())?);
    tracing::info!(project_root = ?files_mode.root_path(), "files-mode ready");

    // Workspace registry (ADR 0014). Read every persisted workspace off
    // disk, then synthesize and register the *default* workspace (the
    // one this daemon was launched with, rooted at `--project-root`).
    // The default-id resolves to whichever workspace_id matches; for a
    // fresh first-launch we generate one and persist it so subsequent
    // runs see the same id.
    let workspaces = Workspaces::new();
    // A plain "no toml found" is already fail-soft inside `scan_disk`
    // (`Ok(0)`, never `Err`) — the only realistic source of an `Err` here
    // is the Windows legacy-config-dir migration's refuse-and-record path
    // (`rows::store::migrate::migrate_legacy_windows_config_dir`'s doc): a rename
    // that fails partway leaves the registry split across the old and new
    // roots, and continuing with whatever landed at the new root (empty or
    // partial) would silently seed a fresh registry beside a stranded one.
    // So this is a boot error, not a warning.
    let n = store::scan_disk(&workspaces, opts.adopt_legacy_registry)
        .context("scanning the workspace registry")?;
    tracing::info!(count = n, "workspaces scanned from disk");
    // The daemon holds the link to the hub and files for its own comm folder
    // (0031 Part 3); a box with no such link returns at once. The same table holds the daemons linked to this one
    // (`link`-role connections): `comm.file` offers them what this folder does not list.
    let links = crate::comm::mail::links::Links::default();
    tokio::spawn(crate::comm::mail::hub_link::run(links.clone()));
    // The registry alone holds the row: a same-slug create that replaces it frees this one's watcher and children.
    seed_default_row(&opts, &files_mode, &workspaces);


    // Lazily-spawned MathJax sidecar. Cheap to construct (no child process
    // until the first math.render call); cloning the handle is cheap.
    let mathjax = MathJax::new(MathJax::default_script_path(), sot_containment::process());

    // Lazily-spawned Pluto sidecar. One shared Pluto server per backend,
    // preferring 127.0.0.1:1234 (ephemeral fallback when taken — the daemon
    // learns the actual port from the READY line); spawned on the first
    // `pluto.open`.
    let pluto = Pluto::new(Pluto::default_project_dir(), Pluto::default_start_script());

    crate::sidecars::ports::install(std::sync::Arc::new(crate::pages::proxy::PagesGrants));

    // Streamed REPL frame bus (Option B): every eval's frames are fanned out
    // here off the per-workspace REPL supervisor; each connection subscribes
    // and writes a `repl.frame` evt frame (mirror of the agent-relay bus,
    // minus a client→daemon publish leg — the publisher is the supervisor).
    // Created before the per-workspace REPLs so it can be installed into the
    // registry (`set_repl_frame_tx`).
    let (repl_frame_tx, _repl_frame_rx) = broadcast::channel::<ReplFrameMsg>(256);
    workspaces.set_repl_frame_tx(repl_frame_tx.clone());

    // Shared preview.changed bus (2026-07-10 multiwatch): ONE broadcast
    // channel every connection subscribes to, fed by ONE file watcher for each
    // workspace that a connection shows (`Workspace::watch`, at its activate).
    // Events carry the workspace slug; each connection filters on it (and on
    // path-under-root) at write time — `preview_changed_visible` below. Not
    // paired with `session` (the ring handle): `preview.changed` no longer
    // touches the session ring at all — see `watcher.rs`'s header comment.
    let (preview_changed_tx, _preview_changed_rx) =
        broadcast::channel::<PreviewChanged>(256);

    // Workspace lifecycle bus: parallel to the file watcher's broadcast, but
    // typed `WorkspaceChanged`. Handlers publish on a successful create/
    // destroy; each connection subscribes and writes a `workspace.changed`
    // evt frame so the Sessions strip refreshes live (mirror preview.changed).
    let (ws_events_tx, _ws_events_rx) = broadcast::channel::<WorkspaceChanged>(64);

    // The start (ADR 0042 slice L1a's resume, now behind `held.json`):
    // resume every registered capsule row, or end them all without a
    // resume (`startup::begin`). Here because a Cleanup's ends publish on
    // the workspace bus, and before any listener binds, so the record is
    // in the leases before the first grant.
    let (leases, resumes) = crate::lifecycle::startup::begin(sot_platform::host::state_dir::sot_state_dir(), &workspaces, &ws_events_tx);
    tokio::spawn(crate::lifecycle::lease::ticker(leases.clone()));

    // Topology write path (plan §B "Editing the master list"): one store
    // per daemon holding the last successfully parsed `hosts.toml`, and a
    // broadcast bus parallel to the workspace one, typed `TopologyChanged`.
    // `topology.set` publishes here after a successful write; `version.query`
    // (and every `topology.*` op) re-reads the file on-demand and publishes
    // the same way when it notices a hand edit nobody else already announced
    // — never a file watcher (the file can live on a network filesystem).
    let topology_store = std::sync::Arc::new(crate::topology::store::TopologyStore::new(
        sot_topology::locate().unwrap_or_else(|| PathBuf::from("hosts.toml")),
    ));
    let (topo_changed_tx, _topo_changed_rx) = broadcast::channel::<crate::topology::store::TopologyChanged>(16);

    // Rows' work-state poll: a `workspace.changed` whenever what a row shows changes, so the window re-lists; and the
    // liveness stamp of the handles of the rows that run.
    tokio::spawn(crate::rows::work_state::poll::run(workspaces.clone(), ws_events_tx.clone()));
    tokio::spawn(crate::rows::handle::liveness(workspaces.clone()));


    // Comm wake (0031 B3): types the unread-mail line into rows at a free
    // prompt. Needs the comm home and this machine's capsule state root.
    if let (Some(comm_home), Some(state_root)) =
        (crate::comm::sot_comm_home(), sot_platform::host::state_dir::sot_state_dir())
    {
        // Rows' dialog tick: a Claude row whose screen shows a dialog that waits on a person reads red.
        let (home, root) = (comm_home.clone(), state_root.clone());
        tokio::spawn(crate::rows::work_state::dialog::run(home, root, workspaces.clone(), crate::rows::work_state::dialog::DIALOG_EVERY));
        tokio::spawn(crate::comm::wake::run(comm_home, state_root, workspaces.clone(), crate::comm::wake::tick()));
    }

    // UI notification bus: `agent.send` publishes an empty-target notification here (the nav envelope, the ROI
    // echo); each connection subscribes and writes it as an `agent.message` evt frame. It never carries mail.
    let (agent_events_tx, _agent_events_rx) = broadcast::channel::<AgentMessage>(256);

    // FE-command bus (ADR 0025): parallel to the agent-relay bus, typed
    // `FeCommandEvt`. `fe.command.send` publishes here; each connection
    // subscribes and writes an `fe.command` evt frame so an imperative UI
    // command (preview/reveal/goto/notify) reaches every connected frontend
    // instantly over the SSH-forwarded socket. Mirror of the agent_events_tx
    // wiring, plus the same client→daemon publish leg. Broadcast to ALL
    // connections; the FE self-filters on `target`.
    let (fe_command_tx, _fe_command_rx) = broadcast::channel::<FeCommandEvt>(256);

    // Server-monitoring data plane (ADR 0020): always-on samplers (one per
    // host) feeding a tiered ring + the `monitor.tick` broadcast bus. Stored on
    // the registry (mirrors `set_repl_frame_tx`) so every connection can
    // subscribe and the `monitor.*` ops can reach it. Sampling runs for the
    // life of the backend so the drawer shows real history the moment it opens;
    // per-connection tick delivery is gated by `monitor.subscribe`.
    let monitor_hub = crate::sidecars::monitor::MonitorHub::start(crate::sidecars::monitor::load_hosts());
    workspaces.set_monitor_hub(monitor_hub);

    // Connected-frontend registry (ADR 0010/0013 multi-frontend). Shared
    // across both listeners so the live count spans transports; each
    // connection registers on hello and deregisters on drop.
    let clients = Clients::new();
    // Rows' looks at the widgets of its running sessions' folders, while a window is connected: a page is a window's too.
    let watching = clients.clone();
    tokio::spawn(crate::rows::look_at_widgets(workspaces.clone(), ws_events_tx.clone(), move || watching.has_window()));
    // A run a REPL's host carried over a restart goes back to the window that numbered it (`numbers::adopt`).
    let windows = clients.clone();
    crate::sidecars::repl::numbers::install_windows(move |host, instance| windows.window_numbers(host, instance));

    // The shared workspace: its joined folder is started before the page verbs, which are always given its operations, and
    // it retires with the daemon's other in-process services.
    let shared_ws = crate::shared_service::SharedService::boot(sot_platform::host::state_dir::daemon_state_dir().join("shared")).await;
    crate::lifecycle::retire::participants().register(shared_ws.clone());

    // Page verbs receive only the facts and command route they use, after the roster and bus exist.
    let states_rows = workspaces.clone();
    let handle_rows = workspaces.clone();
    let reply_rows = workspaces.clone();
    let page_windows = clients.clone();
    let declaring_windows = clients.clone();
    let (widget_rows, whole_rows, widget_windows, widget_groups) = (workspaces.clone(), workspaces.clone(), clients.clone(), shared_ws.clone());
    start_page_servers(Arc::new(crate::pages::site::verbs::PageVerbs::new(
        Arc::new(move || {
            let agents = crate::comm::registry::registry::try_read_comm_agents().map_err(anyhow::Error::msg)?;
            Ok(crate::rows::work_state::states(&states_rows.list(), &agents, &store::declared_host(), &declaring_windows.declared_sessions()))
        }),
        Arc::new(move |handle| {
            let agents = serde_json::Value::Object(crate::comm::registry::registry::try_read_comm_agents()?);
            crate::rows::handle::row_of_handle(&handle_rows.list(), handle, Some(&agents), &store::declared_host())
        }),
        Arc::new(move |owner| page_windows.window_connection(owner)),
        fe_command_tx.clone(),
    ).with_shared(shared_ws.ops(workspaces.clone())).with_widgets(crate::pages::site::verbs::WidgetOps {
        list: Arc::new(move |page, shown| {
            let host = store::declared_host();
            let agents = crate::comm::registry::registry::try_read_comm_agents().ok().map(serde_json::Value::Object);
            let mut sessions = crate::rows::widget_sessions(&widget_rows.list(), agents.as_ref(), &host, widget_windows.declared_widgets(page), shown.unwrap_or_default());
            // the groups are every session's alone, whose page says which session is shown
            if shown.is_some() {
                tokio::runtime::Handle::current().block_on(widget_groups.group_widgets(&mut sessions, &host, &widget_rows));
            }
            (sessions, host)
        }),
        one: Arc::new(move |row, name, page| crate::rows::whole_widget(&whole_rows.list(), row, name, page)),
    }).with_direct(
        Arc::new(move |workspace_id: String, handle: String, line: String, request_id: String, asked: crate::pages::site::verbs::Asked| -> crate::pages::site::verbs::DirectReply {
            let rows = reply_rows.clone();
            Box::pin(async move {
                let receipt = crate::rows::ops::page_reply::submit(rows, request_id, workspace_id, handle, line, asked).await?;
                Ok(serde_json::to_value(receipt)?)
            })
        }),
        Arc::new(|| serde_json::to_value(crate::rows::ops::page_reply::receipts()).unwrap_or_else(|_| serde_json::json!([]))),
    ))).await;

    // Auto-updater (ADR 0030 §4, Phase C): daily check that, on a newer
    // release, pushes an `fe.command` `notify` over the bus above and runs
    // the stage → prepare → arm pipeline. In `auto` mode it may also exit
    // for the apply owner when no clients are attached (hence the roster
    // handle). A source build, a `+` in its version (the whole fleet), disables it at the hard
    // guard inside `spawn_periodic`, which logs the disabled state and
    // returns without spawning anything.
    // The owner of the update's state is made here and read by `version.query` and `update.check`; it begins its own
    // first reading of the armed pointer, in a task of its own.
    let update = crate::update::boot_status();
    let roster = clients.clone();
    crate::update::spawn_periodic(update.clone(), fe_command_tx.clone(), move || roster.count(), leases.clone());

    // The project chat: the hub fact decides before any chat file is opened; a daemon that is not the hub holds none.
    // It retires with the daemon's other in-process services (lifecycle's terminal).
    let chat = crate::chat::Chat::boot(
        &sot_platform::host::env::Env::process(),
        &workspaces,
        &sot_chat::config::read_file,
        crate::lifecycle::retire::participants(),
        crate::chat::start_service(),
        crate::chat::setup::Verifier::product(),
        crate::chat::HUB_CHECK,
        sot_chat::delivery::Timing::PRODUCT,
    );
    // The counts of new posts the windows are told: made again at a change of a count and at each session made or removed.
    chat.start_counts(workspaces.clone(), ws_events_tx.subscribe());

    // A resumed start reaches its rows' live REPLs before the listener binds, so a window's first hello finds each as
    // its child is (`rows::run::repls`, bounded).
    if resumes {
        crate::rows::run::repls::attach_live_repls(&workspaces).await;
    }

    let label = Arc::new(opts.label);
    let mut tasks: Vec<tokio::task::JoinHandle<Result<()>>> = Vec::new();

    if let Some(path) = opts.socket {
        let services = Services {
            session, mathjax, pluto, files_mode, preview_changed_tx, label, workspaces, ws_events_tx, agent_events_tx,
            links, fe_command_tx, repl_frame_tx, clients, topology_store, topo_changed_tx, leases, chat, shared_ws, update,
            state_root: sot_platform::host::state_dir::sot_state_dir(),
        };
        tasks.push(tokio::spawn(run_local(path, services)));
    }

    if tasks.is_empty() {
        anyhow::bail!("no listener configured");
    }

    // Wait for whichever listener errors first; on a clean run they loop
    // forever, so this only returns on a real failure.
    let (res, _idx, _rest) = futures_util::future::select_all(tasks).await;
    res.context("listener task panicked")??;
    Ok(())
}
