//! A reply's pending entry, the guard that reports lost figure fetches, and `handle_response_frame`.

use super::*;

/// Internal bookkeeping so a response frame can be deserialized as the right
/// type. Inserted when the writer sends a request; consumed when the matching
/// reply id arrives.
#[derive(Debug)]
pub(super) enum PendingKind {
    ResultTree {
        attempt: ResultAttemptId,
        request: ResultTreeRequest,
    },
    TreeChildren {
        parent_id: String,
        workspace_id: Option<String>,
    },
    TreeRoot {
        workspace_id: Option<String>,
    },
    ProjectScan {
        workspace_id: Option<String>,
        generation: u64,
    },
    MarkdownTokenize {
        lang: String,
        source_hash: u64,
    },
    ConceptRead {
        target: String,
        /// Switch-latency Phase 1: the workspace this read was fired for,
        /// plus the request generation — both threaded straight through
        /// to `IncomingEvt::ConceptRead` unchanged. See that variant.
        workspace_id: Option<String>,
        generation: u64,
    },
    /// Its answer goes back with the session that asked and the text it sent (`ConceptWriteDone`).
    ConceptWrite {
        target: String,
        workspace_id: Option<String>,
        content: String,
    },
    FileRead {
        node_id: String,
    },
    /// As `ConceptWrite`.
    FileWrite {
        node_id: String,
        workspace_id: Option<String>,
        content: String,
    },
    FileDelete {
        node_id: String,
    },
    DirCreate {
        node_id: String,
    },
    MathRender {
        latex: String,
        display: bool,
    },
    ImageCrop {
        node_id: String,
        for_: CropFor,
    },
    FileParse {
        path: String,
        workspace_id: Option<String>,
    },
    FunctionMethods {
        module: String,
        name: String,
        workspace_id: Option<String>,
    },
    PreviewGet {
        node_id: String,
        workspace_id: Option<String>,
        /// Switch-latency Phase 1: preview-slot request generation, threaded
        /// straight through to `IncomingEvt::Preview`. See that variant.
        generation: u64,
    },
    /// Reply to a words request: `preview.get` with `words`, about THIS page of THIS file whatever the window shows by the
    /// time it lands.
    PageWords {
        node_id: String,
        workspace_id: Option<String>,
        page: u32,
        serial: u64,
    },
    /// Reply to `preview.set_scale`. Carries the SAME `PreviewGetRes` envelope
    /// as a normal preview, so it decodes with the existing type and surfaces
    /// as `IncomingEvt::Preview` — the chrome installs it through the one
    /// preview path it already has (ADR 0034 §5).
    SetScale {
        node_id: String,
        workspace_id: Option<String>,
        /// Same preview-slot generation as `PreviewGet` — set_scale and an
        /// ordinary preview.get share one consumer slot.
        generation: u64,
    },
    FigureGet {
        url: String,
    },
    ReplEval {
        eval_id: u64,
    },
    /// An eval the daemon accepted or announced (`repl.frame` `Started`), or one of the window's that the hello named
    /// still running (`HelloRes::repl_running`), and has not yet ended with its `done` frame, kept under the key
    /// `RUNNING_EVAL | eval_id` (`eval_running`) so `PendingGuard`'s `Drop` can end it when the connection does. No
    /// reply carries this key; only the frames of the eval's own stream touch it.
    EvalRunning {
        eval_id: u64,
    },
    /// ADR 0042 slice L1b fix 1: carries the `target` THIS request
    /// named (mirrors `PtyOpenReq.target`) — the reply (an ordinary
    /// size confirmation, or an `attach_direct` refusal) is always about
    /// THIS target, never whatever row happens to be selected by the
    /// time the reply lands.
    PtyOpen {
        target: Option<String>,
    },
    DirectoryList,
    WorkspaceCreate,
    WorkspacePlace,
    WorkspaceList,
    VersionQuery,
    AccountsList,
    WorkspaceDestroy,
    /// A `workspace.delete_chat`, with the chat it asked. No event when its connection ends: the next connection's list says.
    DeleteChat { chat: String },
    PlutoOpen,
    VideoOpen,
    /// A `docs.open`: the reply frame does not echo the slot, so the pending entry keeps the one the request named.
    DocsOpen {
        slot: sot_protocol::PageSlot,
    },
    /// A `page.reply`: the reply is about THIS handle, whatever the window shows by the time it lands.
    PageReply {
        handle: String,
    },
    QuartoOpen,
    SelectionSet {
        req: sot_protocol::ops::SelectionSetReq,
    },
    ChatResolve {
        row: String,
    },
    ChatWatch {
        target: sot_protocol::ops::ChatTarget,
    },
    ChatHistory {
        req: sot_protocol::ops::ChatHistoryReq,
    },
    /// A `chat.post`: its answer is about THIS request, and a connection that ends before it is the unknown outcome.
    ChatPost {
        req: sot_protocol::ops::ChatPostReq,
    },
    /// A `chat.post_file`: as a `chat.post`.
    ChatPostFile {
        req: sot_protocol::ops::ChatPostFileReq,
    },
    /// A `chat.file`: its reply carries the picture as the frame's blob. A read: no event when its connection ends.
    ChatFile {
        req: sot_protocol::ops::ChatFileReq,
    },
    /// A `chat.connect`: names nothing of its tokens. A connection that ends before the reply is the unknown outcome.
    ChatConnect,
    /// A `chat.workspaces`: a read.
    ChatWorkspaces,
    /// A `projects.page`: asking again answers the same page, so its owner asks at the next `Connected` and a connection's end
    /// gives no event.
    ProjectsPage,
    /// A `widgets.page`: the same.
    WidgetsPage,
    /// A `shared.projects`: a read.
    SharedProjects,
    /// A `shared.open_place`, with the pointer it asked. No event when its connection ends.
    SharedOpenPlace { pointer: String },
    PlaceChildren { workspace_id: String, node_id: String },
    /// A `chat.channels`, with the workspace it asked (none: `chat.toml`'s), so a refusal, which holds no list, still
    /// says which list it was.
    ChatChannels {
        workspace: Option<String>,
    },
    /// A `chat.pair`: its answer is about THIS row and channel (none: an unpair), and a connection that ends before it
    /// is the unknown outcome.
    ChatPair {
        row: String,
        channel: Option<sot_protocol::ops::ChatChannel>,
    },
    ReplRunFile {
        eval_id: u64,
        path: String,
        fresh: bool,
    },
    /// A `file.download` is streaming. The pending entry is re-inserted on
    /// each non-`eof` chunk (one request id, many response frames). `file` is
    /// lazily created on the first chunk so a backend error before any chunk
    /// leaves no empty file behind.
    FileDownload {
        dest: PathBuf,
        file: Option<std::fs::File>,
    },
    /// A `file.upload` chunk awaiting its ack. 1:1 — each chunk is its own
    /// request id, so no re-insert.
    FileUpload,
    /// A `monitor.subscribe` awaiting its cadence + roster reply (ADR 0020).
    MonitorSubscribe,
    /// A `monitor.history` awaiting its windowed per-host series (ADR 0020).
    MonitorHistory,
}

/// The key bit of a running eval's pending entry. Request ids count up from 1 per connection (`take_id`) and never
/// reach it.
const RUNNING_EVAL: u64 = 1 << 63;

/// Keeps `eval_id` as a run this connection waits on (`PendingKind::EvalRunning`): its `done` frame ends the wait, and
/// so does the connection's end, with one error frame (`PendingGuard`).
pub(super) fn eval_running(pending: &mut HashMap<u64, PendingKind>, eval_id: u64) {
    pending.insert(RUNNING_EVAL | eval_id, PendingKind::EvalRunning { eval_id });
}

/// RAII wrapper around `run_protocol`'s per-connection reply-correlation
/// map. `run_protocol` can exit through many paths — a bad read/write via
/// `?`, hello rejection, the outer reconnect loop tearing the task down —
/// and every one of them used to just drop the map in place, silently
/// discarding whatever requests were still in flight. For most
/// `PendingKind`s that's harmless (the UI re-fires on the next user
/// action), but a lost `FigureGet` has no such recovery: the GPU side's
/// `figure_pending` has no way to learn the reply is never coming, so
/// `dispatch_pending_figures` treats the url as "still in flight" forever
/// (field report round 2). `Drop` is the one place that runs on every exit
/// path without needing to touch each of them, so it carries the
/// invariant here: every fired `figure.get` terminates in exactly one of
/// `FigureLoaded` / `FigureGetFailed`, connection loss included.
///
/// `Deref`/`DerefMut` to the inner map so every existing `pending.insert`
/// / `&mut pending` call site in `run_protocol` needs no change.
pub(super) struct PendingGuard<'a> {
    pub(super) map: HashMap<u64, PendingKind>,
    pub(super) evt_tx: &'a StdSender<(HostKey, IncomingEvt)>,
    /// ADR 0042 L2a: which connection this guard belongs to, so its Drop
    /// tags the `FigureGetFailed` flush the same way every other send on
    /// this connection is tagged.
    pub(super) host: HostKey,
}

impl std::ops::Deref for PendingGuard<'_> {
    type Target = HashMap<u64, PendingKind>;
    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

impl std::ops::DerefMut for PendingGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.map
    }
}

impl Drop for PendingGuard<'_> {
    fn drop(&mut self) {
        for (_, kind) in self.map.drain() {
            let event = match kind {
                PendingKind::FigureGet { url } => IncomingEvt::FigureGetFailed { url },
                PendingKind::ResultTree { attempt, request } => IncomingEvt::ResultTree {
                    attempt,
                    reply: ResultTreeReply::Failed {
                        request,
                        error: "connection ended before result tree completion".into(),
                    },
                },
                PendingKind::MathRender { latex, display } => IncomingEvt::MathRenderFailed {
                    latex,
                    display,
                    message: "the connection ended before the render's reply".into(),
                },
                // Exactly what an error reply already produces: no spans, so the block keeps its base highlighting.
                PendingKind::MarkdownTokenize { lang, source_hash } => {
                    IncomingEvt::MarkdownTokens { lang, source_hash, spans: Vec::new() }
                }
                // An eval or `r`/`R` run whose ack had not come is ended too: its request may or may not have reached
                // the daemon, and if its REPL accepted it before the next hello and the run still goes on, that hello
                // names it (a REPL start that outlasts the redial accepts it later: the daemon's repl page).
                PendingKind::ReplEval { eval_id }
                | PendingKind::ReplRunFile { eval_id, .. }
                | PendingKind::EvalRunning { eval_id } => IncomingEvt::ReplEvalDone {
                    eval_id,
                    elapsed_ms: 0,
                    frames: vec![ReplFrame::Error {
                        message: "the connection to the daemon ended before this eval's end".into(),
                        stacktrace: Vec::new(),
                    }],
                },
                // A confirmed reply is never retried, and the daemon may have typed it before the connection ended:
                // the person is told its delivery is unknown, never that it failed.
                PendingKind::PageReply { handle } => IncomingEvt::PageReplied {
                    handle,
                    outcome: "unknown".into(),
                    detail: "the connection to the daemon ended before it answered".into(),
                },
                // Posted once and never resent, and the daemon may have sent it before the connection ended.
                PendingKind::ChatPost { req } => IncomingEvt::Chat(ChatEvt::Posted {
                    req,
                    reply: ChatReply::Done(sot_protocol::ops::ChatPostRes::Unknown),
                }),
                PendingKind::ChatPostFile { req } => IncomingEvt::Chat(ChatEvt::FilePosted {
                    req,
                    reply: ChatReply::Done(sot_protocol::ops::ChatPostFileRes::Unknown),
                }),
                // Written once and never again, and the daemon may have saved it before the connection ended.
                PendingKind::ChatConnect => IncomingEvt::Chat(ChatEvt::ConnectUnknown),
                PendingKind::ChatPair { row, channel } => IncomingEvt::Chat(ChatEvt::PairUnknown { row, channel }),
                // Not replayable: the window's share sets its state again after a reconnect.
                PendingKind::SelectionSet { req } => IncomingEvt::Selection { req, reply: SelectionReply::Ended },
                // A read: the window asks again, for the page it shows then, on the next connection.
                PendingKind::PageWords { node_id, workspace_id, page, serial } => {
                    IncomingEvt::PageWords { node_id, workspace_id, page, serial, reply: PageWordsReply::Ended }
                }
                _ => continue,
            };
            let _ = self.evt_tx.send((self.host.clone(), event));
        }
    }
}

#[cfg(all(test, feature = "test-window-progress"))]
static NATIVE_OBSERVER: std::sync::Mutex<
    Option<std::sync::Arc<std::sync::Mutex<crate::ui::NativeProgressLedger>>>,
> = std::sync::Mutex::new(None);

#[cfg(all(test, feature = "test-window-progress"))]
pub(crate) struct NativeFanInObservation(
    Option<std::sync::Arc<std::sync::Mutex<crate::ui::NativeProgressLedger>>>,
);

#[cfg(all(test, feature = "test-window-progress"))]
impl Drop for NativeFanInObservation {
    fn drop(&mut self) {
        *NATIVE_OBSERVER.lock().expect("native observer") = self.0.take();
    }
}

#[cfg(all(test, feature = "test-window-progress"))]
pub(crate) fn observe_native_fan_in(
    ledger: std::sync::Arc<std::sync::Mutex<crate::ui::NativeProgressLedger>>,
) -> NativeFanInObservation {
    NativeFanInObservation(
        NATIVE_OBSERVER
            .lock()
            .expect("native observer")
            .replace(ledger),
    )
}

/// Route a frame to the right `IncomingEvt`. Replies look up `id` in the
/// pending map to decide how to deserialize; everything else falls through
/// to the catch-all `Event` evt so the GPU thread can at least see it.
pub(super) fn handle_response_frame(
    frame: Frame,
    blob: Option<Vec<u8>>,
    pending: &mut HashMap<u64, PendingKind>,
    evt_tx: &StdSender<(HostKey, IncomingEvt)>,
    host: &HostKey,
) {
    // Same tag-at-the-send pattern as `run_protocol`'s own `emit` — this
    // function carries essentially all of a connection's inbound sends, so
    // it needs its own copy rather than threading `run_protocol`'s closure
    // across a function boundary.
    let emit = |ev: IncomingEvt| {
        #[cfg(all(test, feature = "test-window-progress"))]
        {
            let ledger = NATIVE_OBSERVER.lock().expect("native observer").clone();
            if let Some(ledger) = ledger {
                let mut ledger = ledger.lock().expect("native progress ledger");
                let tag = ledger.tag(host, &ev);
                if evt_tx.send((host.clone(), ev)).is_err() {
                    // The proof's fan-in must outlive its transport. A send that fails is a broken proof, named at
                    // the first failed send rather than read later as no event sent.
                    drop(ledger);
                    panic!("native fan-in: the fan-in receiver is gone");
                }
                ledger.accepted(tag);
                return;
            }
        }
        let _ = evt_tx.send((host.clone(), ev));
    };
    if let Some(kind) = pending.remove(&frame.id) {
        match kind {
            PendingKind::ResultTree { attempt, request } => {
                on_result_tree(frame, &emit, attempt, request)
            }
            PendingKind::TreeChildren {
                parent_id,
                workspace_id,
            } => on_tree_children(frame, &emit, parent_id, workspace_id),
            PendingKind::TreeRoot { workspace_id } => on_tree_root(frame, &emit, workspace_id),
            PendingKind::ProjectScan { workspace_id, generation } => on_project_scan(frame, &emit, workspace_id, generation),
            PendingKind::MarkdownTokenize { lang, source_hash } => on_markdown_tokenize(frame, &emit, lang, source_hash),
            PendingKind::ConceptRead { target, workspace_id, generation } => on_concept_read(frame, &emit, target, workspace_id, generation),
            PendingKind::MathRender { latex, display } => on_math_render(frame, blob, &emit, latex, display),
            PendingKind::ImageCrop { node_id, for_ } => on_image_crop(frame, &emit, node_id, for_),
            PendingKind::ConceptWrite { target, workspace_id, content } => on_concept_write(frame, &emit, target, workspace_id, content),
            PendingKind::FileRead { node_id } => on_file_read(frame, &emit, node_id),
            PendingKind::FileWrite { node_id, workspace_id, content } => on_file_write(frame, &emit, node_id, workspace_id, content),
            PendingKind::FileDelete { node_id } => on_file_delete(frame, &emit, node_id),
            PendingKind::DirCreate { node_id } => on_dir_create(frame, &emit, node_id),
            PendingKind::FileParse { path, workspace_id } => on_file_parse(frame, &emit, path, workspace_id),
            PendingKind::PreviewGet { node_id, workspace_id, generation } => on_preview_get(frame, blob, &emit, node_id, workspace_id, generation),
            PendingKind::SetScale { node_id, workspace_id, generation } => on_set_scale(frame, blob, &emit, node_id, workspace_id, generation),
            PendingKind::FigureGet { url } => on_figure_get(frame, blob, &emit, url),
            PendingKind::FunctionMethods { module, name, workspace_id } => on_function_methods(frame, &emit, module, name, workspace_id),
            PendingKind::ReplEval { eval_id } => {
                if frame.payload.get("accepted").and_then(|v| v.as_bool()) == Some(true) {
                    eval_running(pending, eval_id);
                }
                on_repl_eval(frame, &emit, eval_id)
            }
            // Only the eval's own stream touches this entry, never a reply id (`RUNNING_EVAL`).
            PendingKind::EvalRunning { .. } => {}
            PendingKind::PtyOpen { target } => on_pty_open(frame, &emit, target),
            PendingKind::DirectoryList => on_directory_list(frame, &emit),
            PendingKind::WorkspaceCreate => on_workspace_create(frame, &emit),
            PendingKind::WorkspacePlace => on_workspace_place(frame, &emit),
            PendingKind::WorkspaceList => on_workspace_list(frame, &emit),
            PendingKind::VersionQuery => on_version_query(frame, &emit),
            PendingKind::AccountsList => on_accounts_list(frame, &emit),
            PendingKind::WorkspaceDestroy => on_workspace_destroy(frame, &emit),
            PendingKind::DeleteChat { chat } => on_delete_chat(frame, &emit, chat),
            PendingKind::PlutoOpen => on_pluto_open(frame, &emit),
            PendingKind::VideoOpen => on_video_open(frame, &emit),
            PendingKind::DocsOpen { slot } => on_docs_open(frame, &emit, slot),
            PendingKind::ProjectsPage => emit(IncomingEvt::ProjectsPage { reply: release_page_reply(frame) }),
            PendingKind::WidgetsPage => emit(IncomingEvt::WidgetsPage { reply: release_page_reply(frame) }),
            PendingKind::PageReply { handle } => on_page_reply(frame, &emit, handle),
            PendingKind::QuartoOpen => on_quarto_open(frame, blob, &emit),
            PendingKind::SelectionSet { req } => on_selection_set(frame, &emit, req),
            PendingKind::PageWords { node_id, workspace_id, page, serial } => on_page_words(frame, blob, &emit, node_id, workspace_id, page, serial),
            PendingKind::ChatResolve { row } => on_chat_resolve(frame, &emit, row),
            PendingKind::ChatWatch { target } => on_chat_watch(frame, &emit, target),
            PendingKind::ChatHistory { req } => on_chat_history(frame, &emit, req),
            PendingKind::ChatPost { req } => on_chat_post(frame, &emit, req),
            PendingKind::ChatPostFile { req } => on_chat_post_file(frame, &emit, req),
            PendingKind::ChatFile { req } => on_chat_file(frame, blob, &emit, req),
            PendingKind::ChatConnect => on_chat_connect(frame, &emit),
            PendingKind::ChatWorkspaces => on_chat_workspaces(frame, &emit),
            PendingKind::SharedProjects => on_shared_projects(frame, &emit),
            PendingKind::SharedOpenPlace { pointer } => on_shared_open_place(frame, &emit, pointer),
            PendingKind::PlaceChildren { workspace_id, node_id } => on_place_children(frame, &emit, workspace_id, node_id),
            PendingKind::ChatChannels { workspace } => on_chat_channels(frame, &emit, workspace),
            PendingKind::ChatPair { row, channel } => on_chat_pair(frame, &emit, row, channel),
            PendingKind::ReplRunFile { eval_id, path, fresh } => {
                if frame.payload.get("frames").is_some() {
                    eval_running(pending, eval_id);
                }
                on_repl_run_file(frame, &emit, eval_id, path, fresh)
            }
            PendingKind::FileDownload { dest, file } => on_file_download(frame, blob, pending, &emit, dest, file),
            PendingKind::FileUpload => on_file_upload(frame, &emit),
            PendingKind::MonitorSubscribe => on_monitor_subscribe(frame, &emit),
            PendingKind::MonitorHistory => on_monitor_history(frame, &emit),
        }
        let _ = blob; // remaining ops carry no blob (download took its own)
        return;
    }
    if frame.kind == sot_protocol::Kind::Evt && frame.op == op::REPL_FRAME {
        on_repl_frame(frame, pending, &emit);
        return;
    }
    // Live server-metrics tick (`monitor.tick` evt, ADR 0020). One sample per
    // host at the subscribed cadence; the consumer appends each to its ring.
    if frame.kind == sot_protocol::Kind::Evt && frame.op == op::MONITOR_TICK {
        match serde_json::from_value::<MonitorTickEvt>(frame.payload) {
            Ok(ev) => {
                emit(IncomingEvt::MonitorTick { hosts: ev.hosts });
            }
            Err(e) => tracing::warn!(error = %e, "monitor.tick evt parse failed"),
        }
        return;
    }
    if frame.kind == sot_protocol::Kind::Evt && frame.op == op::BUS_LOST {
        match serde_json::from_value::<sot_protocol::ops::BusLostEvt>(frame.payload) {
            Ok(ev) => emit(IncomingEvt::BusLost { bus: ev.bus, skipped: ev.skipped }),
            Err(e) => tracing::warn!(error = %e, "bus.lost evt parse failed"),
        }
        return;
    }
    if frame.kind == sot_protocol::Kind::Evt && frame.op == op::UPDATE_STATE {
        match serde_json::from_value::<sot_protocol::UpdateState>(frame.payload) {
            Ok(state) => emit(IncomingEvt::Update { state }),
            Err(e) => tracing::warn!(error = %e, "update.state evt parse failed"),
        }
        return;
    }
    if frame.kind == sot_protocol::Kind::Evt && frame.op == op::SHARED_CHANGED {
        emit(IncomingEvt::SharedChanged);
        return;
    }
    if frame.kind == sot_protocol::Kind::Evt && frame.op == op::CHAT_COUNTS {
        match serde_json::from_value::<sot_protocol::ops::ChatCounts>(frame.payload) {
            Ok(counts) => emit(IncomingEvt::ChatCounts(counts)),
            Err(e) => tracing::warn!(error = %e, "chat.counts evt parse failed"),
        }
        return;
    }
    if frame.kind == sot_protocol::Kind::Evt && (frame.op == op::CHAT_CHANGED || frame.op == op::CHAT_STATUS) {
        on_chat_event(frame, &emit);
        return;
    }
    emit(IncomingEvt::Event {
        op: frame.op,
        payload: frame.payload,
    });
    if blob.is_some() {
        // Spike handlers don't emit unsolicited blobs; drop and move on.
    }
}

/// A streamed REPL output frame (`repl.frame` evt, ADR 0009 phase-2). One frame, pushed as produced; the consumer
/// appends it to the in-flight scrollback entry live (`Done` is terminal). The stream also keeps the eval's pending
/// entry: `Started` opens it and `Done` closes it (`PendingKind::EvalRunning`).
fn on_repl_frame(frame: Frame, pending: &mut HashMap<u64, PendingKind>, emit: &impl Fn(IncomingEvt)) {
    match serde_json::from_value::<ReplFrameEvt>(frame.payload) {
        Ok(ev) => {
            match &ev.frame {
                ReplFrame::Started { .. } => eval_running(pending, ev.eval_id),
                ReplFrame::Done { .. } => {
                    pending.remove(&(RUNNING_EVAL | ev.eval_id));
                }
                _ => {}
            }
            emit(IncomingEvt::ReplFrameStreamed { eval_id: ev.eval_id, workspace_id: ev.workspace_id, frame: ev.frame });
        }
        Err(e) => tracing::warn!(error = %e, "repl.frame evt parse failed"),
    }
}

#[cfg(test)]
#[path = "reply_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "reply_wait_end_tests.rs"]
mod wait_end_tests;
