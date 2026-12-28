// sot-protocol
//
// Shared types for the JSON line protocol between frontend, backend, and kernel.
// Wire format: NDJSON envelopes — one JSON object per line, UTF-8, `\n`-terminated.
// Blob payloads are length-prefixed binary frames following an envelope whose
// payload contains `"blob": {"len": N, "mime": "…"}`. See docs/history/adr/0001.

pub mod annotation;
pub mod chat;
pub mod child_lines;
pub mod codec;
pub mod escapes;
pub mod ink;
pub mod ir;
pub mod ops;
pub mod page_reply;
pub mod page_url;
pub mod pipe;
pub mod physical_scale;
pub mod reply;
pub mod video_path;

pub use codec::{read_frame, write_frame};
pub use ir::{BlobDescriptor, PreviewPayload, TreeNode};
pub use ops::{
    op, AccountEntry, AccountsListReq, AccountsListRes,
    AgentJoinReq, AgentJoinRes, AgentSendReq, AgentSendRes, ClientVersion, CommFileReq, CommFileRes, ConceptListRes, ConceptReadReq, ConceptReadRes,
    ConceptWriteReq, ConceptWriteRes, DaemonVersion, DeclaredSession, DisconnectedBox, DirCreateReq, DirCreateRes, DirectoryEntry, EndedChat, Reopened,
    DirectoryListReq, DirectoryListRes, DocsOpenReq, DocsOpenRes, FeCommandEvt, FeCommandSendReq,
    FeCommandSendRes, PageReplyReq, PageReplyRes, PageSlot, ReplyScope,
    selection_digest, FePresenceReq, FePresenceRes, FeSessionsReq, FeSessionsRes, FeWidgetsReq, SessionWidgets, FileChunk, FileDeleteReq, FileDeleteRes, FileDownloadReq,
    FileReadReq, FileReadRes,
    FileUploadAck, FileUploadReq, FileWriteReq, FileWriteRes, GpuSample, HANDOFF_ROLE, HelloReq, LINK_ROLE, HelloRes,
    HostLatest, HostSeries, ImageCropReq, ImageCropRes, KernelRequestReq, LaneConnectReq,
    LaneConnectRes, MathRenderReq, MathRenderRes, MonitorHistoryReq, MonitorHistoryRes,
    MonitorSample, MonitorSubscribeReq,
    MonitorSubscribeRes, MonitorTickEvt, MonitorUnsubscribeReq, PingReq, PingRes, PlutoOpenReq, ProjectRef, MAX_PROJECT_ID, fit_widgets, is_ready_page, one_widget, Widget, WidgetForm, WidgetSize, WidgetState, HowFar, WIDGET_RUNS_SECS, WIDGET_EARLIER_SECS, MAX_WIDGET_NOW, MAX_WIDGETS, MAX_WIDGETS_BYTES, MAX_WIDGET_FILE, MAX_WIDGET_LABEL, MAX_WIDGET_NAME, MAX_WIDGET_POINTS, MAX_WIDGET_TEXT, MAX_WIDGET_UNIT, PlutoOpenRes,
    PreviewGetReq, PreviewGetRes, PreviewSetScaleReq, ProcSample, ProxyConnectReq, ProxyConnectRes,
    PtyCursor, PtyEnter, PtyEvt, PtyInputReq, PtyInputRes, PtyOpenReq, PtyOpenRes, PtyResizeReq,
    PtyScreenReq, PtyScreenRes, PtyScrollReq, PtyWriteReq, QuartoOpenReq, QuartoOpenRes,
    ReplErrorOut, ReplEvalReq, ReplEvalRes, ReplExecuteInput, ReplExecuteReq, ReplExecuteRes,
    ReplFrame, ReplFrameEvt, ReplRunFileReq, ReplRunFileRes, ReplValueOut, StackFrame,
    ToggleHiddenReq, ToggleHiddenRes, TreeChildrenReq, TreeChildrenRes, TreeRootReq, TreeRootRes,
    HubLink, LinkDown, Unlinked, Mark, MarkKind, UpdateApplyReq, UpdateApplyRes, UpdateCheckReq, UpdateCheckRes, UpdatePhase, UpdateState, VersionQueryReq,
    VersionQueryRes, VideoOpenReq, VideoOpenRes, WorkspaceActivateReq, WorkspaceActivateRes,
    WorkspaceCreateReq, WorkspaceCreateRes, WorkspaceDeleteChatReq, WorkspaceDeleteChatRes, WorkspaceDestroyReq, WorkspaceDestroyRes,
    WorkspaceListEntry, WorkspaceListReq, WorkspaceListRes, WorkspacePlaceReq, WorkspacePlaceRes, WorkspaceReauthReq,
    WorkspaceReauthRes, WorkspaceRestartReq, WorkspaceRestartRes,
};

use serde::{Deserialize, Serialize};

/// The wire protocol a hello must speak; the daemon's gate refuses any other with `protocol_mismatch`. 3 (ADR
/// 0049 `## User isolation`): every hello declares the host and the OS account it runs as, and a connection
/// that becomes a pipe or a lease says so in its hello. 4 (pass 6c-1a2): `lane.connect` pipes a row's own socket, so
/// its request is `{target, token}` and `DaemonVersion` no longer names a lane protocol. Every pre-0.6.6 client speaks 2
/// and so meets the gate; the last release speaks 3.
/// The shell client's hello carries the same number by hand; `the_shell_hello_is_this_protocols_hello` checks it.
pub const PROTOCOL_VERSION: u32 = 4;

mod version;
pub use version::{app_version, is_release_build, version_line};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Req,
    Res,
    Evt,
}

/// Wire envelope. Payload is left as `serde_json::Value` so the codec can
/// route on `op` and inspect `payload.blob` without baking every op into a
/// single enum — keeps the protocol crate small and lets new ops land
/// without churning shared structs.
///
/// `rev`, when set, carries the session revision the frame represents. Per
/// ADR 0010 the frontend tracks the highest seen revision and feeds it into
/// the next `hello` so the backend can replay events the client missed.
/// Events from the replay path always carry `rev`; bare control responses
/// may carry it too when the op mutated session state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frame {
    pub v: u32,
    pub id: u64,
    pub kind: Kind,
    pub op: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<u64>,
    pub payload: serde_json::Value,
}

impl Frame {
    pub fn req(id: u64, op: &str, payload: serde_json::Value) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            id,
            kind: Kind::Req,
            op: op.to_string(),
            rev: None,
            payload,
        }
    }
    pub fn res(id: u64, op: &str, payload: serde_json::Value) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            id,
            kind: Kind::Res,
            op: op.to_string(),
            rev: None,
            payload,
        }
    }
    pub fn evt(op: &str, payload: serde_json::Value) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            id: 0,
            kind: Kind::Evt,
            op: op.to_string(),
            rev: None,
            payload,
        }
    }
    /// Stamp this frame with the session revision it represents.
    pub fn with_rev(mut self, r: u64) -> Self {
        self.rev = Some(r);
        self
    }
}

#[cfg(test)]
#[path = "lib_client_wire_tests.rs"]
mod client_wire_tests;
