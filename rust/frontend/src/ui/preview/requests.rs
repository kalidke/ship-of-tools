//! Window-wide request clocks, the fired preview target and its page re-raster, concept follow commitment,
//! driven-preview suppression, and the crop, scale-save and `--roi` aim transactions.

use crate::net::transport::OutgoingReq;
use crate::ui::{Action, HostKey, WsKey};
use super::concept::{change_effect, ChangeEffect};
use super::image::view::RoiAim;

/// The window's preview read slot. A wire read keeps its generation across a row switch.
#[derive(Default)]
pub(in crate::ui) enum PreviewRead {
    #[default]
    Idle,
    Settling(std::time::Instant),
    Reading(HostKey, Option<String>),
    Checking,
}

#[derive(Default)]
pub(in crate::ui) struct PreviewRequests {
    /// The one return check on the wire: its host, row and generation, and a reader of that host's connection phase.
    /// Freed by its reply or failure, or, at the next return, by any change of the phase since it was sent.
    pub(in crate::ui) return_out: Option<(HostKey, Option<String>, u64, tokio::sync::watch::Receiver<crate::net::transport::PreviewLink>)>,
    /// Files with a scale save sent or failed and no preview reply since: a return does not check them.
    pub(in crate::ui) unconfirmed_scales: std::collections::HashSet<(HostKey, Option<String>, String)>,
    read: std::cell::Cell<PreviewRead>,
    preview_req_gen: u64,
    /// The request the tree's cursor made for another file than the pane shows: its reply is the person's opening of that file.
    opening: Option<u64>,
    concept_req_gen: u64,
    concept_target_fired: Option<String>,
    driven_preview_hold_cursor: Option<String>,
    /// The node the pane's latest preview request asked for; not the installed reply's node.
    preview_target_fired: Option<String>,
    /// The fired node the daemon refused, while the pane still shows what it showed before: the title says so.
    preview_refused: bool,
    /// `(page, zoom)` of an in-flight zoom re-raster of the shown page.
    page_raster_pending: Option<(u32, f32)>,
    page_target: Option<u32>,
    page_in_flight: Option<u32>,
    /// The host a crop was sent to; whichever crop reply lands first takes it.
    crop_host: Option<HostKey>,
    /// `(node_id, typed value)` of an in-flight `preview.set_scale`.
    scale_save: Option<(String, String)>,
    /// One armed `preview --roi` viewport aim, latest wins.
    roi_aim: Option<RoiAim>,
    /// The latest preview request re-fetches what the pane shows, unasked by the person (a watcher's change, a
    /// reconnect): what its reply raises goes to the preview's box alone.
    preview_unasked: bool,
    /// A request the person's own act made (a selection, a page turn, a zoom) has no answer yet: a re-fetch issued
    /// meanwhile outdates it, so that re-fetch's reply answers the person.
    person_waiting: bool,
}

/// A prepared change can be committed only by consuming its token after a successful send.
pub(in crate::ui) struct ConceptCommit {
    target: Option<String>,
}

pub(in crate::ui) struct ConceptFollow {
    change: Option<ConceptChange>,
}

struct ConceptChange {
    request: Option<OutgoingReq>,
    commit: ConceptCommit,
}

pub(in crate::ui) struct ClearConceptCaches;

impl PreviewRequests {
    pub(in crate::ui) fn issue_preview(&mut self) -> u64 {
        self.preview_unasked = false;
        self.person_waiting = true;
        self.clear_page_requests();
        self.advance_preview_generation()
    }

    /// `issue_preview` for a re-fetch of what the pane shows (a watcher's change, a reconnect): unasked by the person,
    /// unless a request of theirs still waits for its answer, which this one now carries.
    pub(in crate::ui) fn issue_refetch(&mut self) -> u64 {
        let waiting = self.person_waiting;
        let generation = self.issue_preview();
        self.person_waiting = waiting;
        self.preview_unasked = !waiting;
        generation
    }

    /// Whether the latest preview request was a re-fetch the person did not ask for, and none of theirs waits behind it.
    pub(in crate::ui) fn latest_is_unasked(&self) -> bool {
        self.preview_unasked
    }

    fn advance_preview_generation(&mut self) -> u64 {
        *self.read.get_mut() = PreviewRead::Idle;
        self.preview_req_gen += 1;
        self.preview_req_gen
    }

    pub(in crate::ui) fn issue_concept(&mut self) -> u64 {
        self.concept_req_gen += 1;
        self.concept_req_gen
    }

    pub(in crate::ui) fn issue_concept_reload(&mut self) -> u64 {
        self.issue_concept()
    }

    pub(in crate::ui) fn preview_generation(&self) -> u64 { self.preview_req_gen }
    pub(in crate::ui) fn concept_generation(&self) -> u64 { self.concept_req_gen }
    pub(in crate::ui) fn concept_target(&self) -> Option<&str> { self.concept_target_fired.as_deref() }

    pub(in crate::ui) fn admits_preview(
        &self, generation: u64, event_host: &HostKey, active_host: &HostKey,
        reply_workspace: &Option<String>, active_workspace: &Option<String>,
    ) -> bool {
        generation == self.preview_req_gen
            && Self::same_destination(event_host, active_host, reply_workspace, active_workspace)
    }

    fn admits_concept(
        &self, generation: u64, event_host: &HostKey, active_host: &HostKey,
        reply_workspace: &Option<String>, active_workspace: &Option<String>,
    ) -> bool {
        generation == self.concept_req_gen
            && Self::same_destination(event_host, active_host, reply_workspace, active_workspace)
    }

    fn same_destination(
        event_host: &HostKey, active_host: &HostKey,
        reply_workspace: &Option<String>, active_workspace: &Option<String>,
    ) -> bool {
        event_host == active_host && reply_workspace == active_workspace
    }

    pub(in crate::ui) fn prepare_concept_follow(
        &mut self, target: Option<String>, workspace_id: Option<String>,
    ) -> ConceptFollow {
        if self.concept_target_fired == target {
            return ConceptFollow { change: None };
        }
        let request = target.as_ref().map(|target| OutgoingReq::ConceptRead {
            target: target.clone(), workspace_id, generation: self.issue_concept(),
        });
        ConceptFollow { change: Some(ConceptChange { request, commit: ConceptCommit { target } }) }
    }

    pub(in crate::ui) fn commit_concept_follow(&mut self, commit: ConceptCommit) -> ClearConceptCaches {
        self.concept_target_fired = commit.target;
        ClearConceptCaches
    }

    pub(in crate::ui) fn invalidate_changed<'a>(&mut self, node_id: &'a str) -> ChangeEffect<'a> {
        let effect = change_effect(node_id, self.concept_target());
        if effect == ChangeEffect::ReadAnnotationAgain {
            self.invalidate_annotation_latch();
        }
        effect
    }

    fn invalidate_annotation_latch(&mut self) {
        self.concept_target_fired = None;
    }

    pub(in crate::ui) fn reset_concept_follow(&mut self) {
        self.concept_target_fired = None;
    }

    pub(in crate::ui) fn arm_driven_hold(&mut self, cursor_row: Option<String>) {
        self.driven_preview_hold_cursor = cursor_row;
    }

    /// Compare the derived preview candidate at the existing follow point; never move the cursor.
    pub(in crate::ui) fn suppress_follow(&mut self, candidate: &str) -> bool {
        if let Some(held) = self.driven_preview_hold_cursor.as_deref() {
            if held == candidate { return true; }
            self.driven_preview_hold_cursor = None;
        }
        false
    }

    pub(in crate::ui) fn finish_reveal(&mut self) {
        self.driven_preview_hold_cursor = None;
    }

    pub(in crate::ui) fn abort_reveal(&mut self) {
        self.driven_preview_hold_cursor = None;
    }

    pub(in crate::ui) fn sent_get(&self, host: &HostKey, row: Option<String>) { self.read.set(PreviewRead::Reading(host.clone(), row)); }
    pub(in crate::ui) fn answered_get(&mut self, host: &HostKey, row: &Option<String>, generation: u64) {
        if self.return_out.as_ref().is_some_and(|(h, ws, g, _)| h == host && ws == row && *g == generation) { self.return_out = None; }
        if generation == self.preview_req_gen && matches!(self.read.get_mut(), PreviewRead::Reading(h, ws) if h == host && ws == row) {
            *self.read.get_mut() = PreviewRead::Idle;
        }
    }
    pub(in crate::ui) fn arm_return(&mut self) {
        // An unanswered check dies with its connection. Its non-replayable request cannot reach the next one.
        if self.return_out.as_ref().is_some_and(|(_, _, _, link)| link.has_changed().unwrap_or(true)) { self.return_out = None; }
        if matches!(self.read.get_mut(), PreviewRead::Idle) && self.scale_save.is_none() && self.return_out.is_none() {
            *self.read.get_mut() = PreviewRead::Settling(std::time::Instant::now());
        }
    }
    pub(in crate::ui) fn finish_return_reply(&mut self) -> bool {
        if !matches!(self.read.get_mut(), PreviewRead::Checking) { return false; }
        *self.read.get_mut() = PreviewRead::Idle;
        true
    }
    pub(in crate::ui) fn read(&mut self) -> &mut PreviewRead { self.read.get_mut() }

    pub(in crate::ui) fn leave_row(&mut self) {
        if self.finish_return_reply() { self.advance_preview_generation(); }
        if matches!(self.read.get_mut(), PreviewRead::Settling(_)) { *self.read.get_mut() = PreviewRead::Idle; }
        self.driven_preview_hold_cursor = None;
        self.clear_page_requests();
    }

    /// The node the latest preview request asked for: what a refetch (a reconnect, a `preview.changed`, a page turn) and a
    /// reply's own match read. A reader of what the pane shows reads `State::shown_target` instead.
    pub(in crate::ui) fn refetch_target(&self) -> Option<&str> { self.preview_target_fired.as_deref() }

    /// A preview request for `node_id` went out (or, for a capture, was asked for).
    pub(in crate::ui) fn record_fired(&mut self, node_id: String) {
        self.preview_target_fired = Some(node_id);
        self.preview_refused = false;
    }

    /// The latest request opens another file than the one shown, by the tree's cursor.
    pub(in crate::ui) fn is_opening(&mut self) {
        self.opening = Some(self.preview_req_gen);
    }

    pub(in crate::ui) fn opened_by(&self, generation: u64) -> bool {
        self.opening == Some(generation)
    }

    /// The daemon refused the request for `node_id`, which answers whoever waits for it: the pane keeps its old content,
    /// now marked while it is the fired target. A refusal of any other node leaves the mark as it was.
    pub(in crate::ui) fn refuse(&mut self, node_id: Option<&str>) {
        self.person_waiting = false;
        if node_id.is_some() && node_id == self.refetch_target() {
            self.preview_refused = true;
        }
    }

    /// A reply installed, so the pane shows what was asked for.
    pub(in crate::ui) fn clear_refusal(&mut self) {
        self.preview_refused = false;
        self.person_waiting = false;
    }

    pub(in crate::ui) fn fired_refused(&self) -> bool { self.preview_refused }

    /// Forget the fired target, so the next cursor follow fetches the cursored node again.
    pub(in crate::ui) fn forget_fired(&mut self) {
        self.preview_target_fired = None;
        self.preview_refused = false;
        self.clear_page_requests();
    }

    /// A row's snapshot restores the target it had fired when it was left, and the refusal parked with it: the pair of
    /// a refused node and the older bytes comes back marked.
    pub(in crate::ui) fn restore_fired(&mut self, node_id: Option<String>, refused: bool) {
        self.preview_refused = refused && node_id.is_some();
        self.person_waiting = false;
        self.preview_target_fired = node_id;
        self.clear_page_requests();
    }

    fn clear_page_requests(&mut self) {
        self.page_target = None;
        self.page_in_flight = None;
        self.page_raster_pending = None;
    }

    fn turn_page(&mut self, shown: u32, count: u32, next: bool) {
        let target = self.page_target.unwrap_or(shown);
        let page = if next { target.saturating_add(1) } else { target.saturating_sub(1) }.clamp(1, count);
        self.page_target = Some(page);
        if page != target { self.cancel_reraster(); }
    }

    fn next_page_request(&mut self, shown: u32) -> Option<(u32, u64)> {
        let target = self.page_target?;
        if self.page_in_flight.is_some() || target == shown {
            return None;
        }
        self.page_in_flight = Some(target);
        self.preview_unasked = false;
        self.person_waiting = true;
        Some((target, self.advance_preview_generation()))
    }

    pub(in crate::ui) fn page_request_pending(&self) -> bool { self.page_in_flight.is_some() }

    /// A failure releases the slot, but only a newer target may be tried automatically.
    pub(in crate::ui) fn fail_page_reply(&mut self) -> bool {
        self.page_raster_pending = None;
        self.page_in_flight.take().is_some_and(|page| self.page_target.is_some_and(|target| target != page))
    }

    /// A fetch of a new target or a page turn: a pending re-raster's reply must not be taken for it.
    pub(in crate::ui) fn cancel_reraster(&mut self) {
        self.page_raster_pending = None;
    }

    /// Called after the re-raster request was sent.
    pub(in crate::ui) fn arm_reraster(&mut self, page: u32, zoom: f32) {
        self.page_raster_pending = Some((page, zoom));
        self.page_in_flight = Some(page);
        self.page_target = Some(page);
    }

    /// An admitted preview reply ends any pending re-raster: its zoom when the reply shows the pending page, else
    /// `None`, a real navigation that resets the view.
    pub(in crate::ui) fn settle_page_reply(&mut self, shown_page: Option<(u32, u32)>) -> Option<f32> {
        self.page_in_flight = None;
        self.page_target = shown_page.filter(|(_, count)| *count > 0)
            .map(|(page, count)| self.page_target.unwrap_or(page).clamp(1, count));
        match (self.page_raster_pending.take(), shown_page.map(|(page, _)| page)) {
            (Some((pending, zoom)), Some(shown)) if pending == shown => Some(zoom),
            _ => None,
        }
    }

    /// Called after the crop request was sent to `host`.
    pub(in crate::ui) fn arm_crop(&mut self, host: HostKey) {
        self.crop_host = Some(host);
    }

    /// A crop reply takes the pin before comparing, so a reply from another host consumes it too.
    pub(in crate::ui) fn settle_crop(&mut self, event_host: &HostKey) -> bool {
        self.crop_host.take().as_ref() == Some(event_host)
    }

    /// Called after the `preview.set_scale` request was sent.
    pub(in crate::ui) fn arm_scale_save(&mut self, node_id: String, raw: String) {
        self.scale_save = Some((node_id, raw));
    }

    /// An admitted preview reply for the save's own target resolves it, returning the typed value.
    pub(in crate::ui) fn settle_scale_save(&mut self, node_id: Option<&str>) -> Option<String> {
        match self.scale_save.as_ref() {
            Some((target, _)) if node_id == Some(target.as_str()) => self.scale_save.take().map(|(_, raw)| raw),
            _ => None,
        }
    }

    /// A rejected save resolves whatever save is pending.
    pub(in crate::ui) fn fail_scale_save(&mut self) {
        self.scale_save = None;
    }

    pub(in crate::ui) fn arm_roi_aim(&mut self, aim: RoiAim) {
        self.roi_aim = Some(aim);
    }

    /// A preview without `--roi` for the aimed row and node retires that aim.
    pub(in crate::ui) fn drop_roi_aim_for(&mut self, row_key: &WsKey, node_id: &str) {
        if self.roi_aim.as_ref().is_some_and(|aim| &aim.row_key == row_key && aim.node_id == node_id) {
            self.roi_aim = None;
        }
    }

    /// An installed reply for the aim's row and node certifies it when a raster was installed, and otherwise retires
    /// it, returning the retired aim.
    pub(in crate::ui) fn certify_roi_aim(
        &mut self, row_key: Option<&WsKey>, node_id: Option<&str>, raster_installed: bool,
    ) -> Option<RoiAim> {
        let drop_aim = match self.roi_aim.as_mut() {
            Some(aim) if !aim.ready && row_key == Some(&aim.row_key) && node_id == Some(aim.node_id.as_str()) => {
                if raster_installed {
                    aim.ready = true;
                    false
                } else {
                    true
                }
            }
            _ => false,
        };
        if drop_aim { self.roi_aim.take() } else { None }
    }

    /// The render pass consumes a certified aim for the active row that is still the fired target.
    pub(in crate::ui) fn take_ready_roi_aim(&mut self, row_key: Option<&WsKey>) -> Option<RoiAim> {
        let fired = self.preview_target_fired.as_deref();
        if self.roi_aim.as_ref().is_some_and(|a| {
            a.ready && row_key == Some(&a.row_key) && Some(a.node_id.as_str()) == fired
        }) {
            self.roi_aim.take()
        } else {
            None
        }
    }

    #[cfg(all(test, feature = "test-window-progress"))]
    pub(in crate::ui) fn roi_aim(&self) -> Option<&RoiAim> { self.roi_aim.as_ref() }
}

/// The window supplies the shown page and transport; the request owner holds the target and the one occupied slot.
pub(in crate::ui) trait PageRequestContext {
    fn page_requests(&mut self) -> &mut PreviewRequests;
    fn shown_page(&self) -> Option<(u32, u32)>;
    fn send_page_request(&mut self, page: u32, generation: u64) -> Result<(), String>;
}

pub(in crate::ui) fn continue_page_key(cx: &mut impl PageRequestContext, action: Option<Action>) -> bool {
    let Some((page, count)) = cx.shown_page().filter(|(_, count)| *count > 1) else { return false };
    let next = match action {
        Some(Action::PageNext) => true,
        Some(Action::PagePrev) => false,
        _ => return false,
    };
    cx.page_requests().turn_page(page, count, next);
    continue_page_request(cx);
    true
}

pub(in crate::ui) fn continue_page_request(cx: &mut impl PageRequestContext) {
    let Some((shown, _)) = cx.shown_page() else { return };
    let Some((page, generation)) = cx.page_requests().next_page_request(shown) else { return };
    if let Err(e) = cx.send_page_request(page, generation) {
        cx.page_requests().fail_page_reply();
        tracing::warn!(error = %e, "drop page-turn preview.get — channel closed");
    }
}

/// The coordinator supplies transport and drift caches; no owner operation takes State.
pub(in crate::ui) trait ConceptRequestContext {
    fn send_request(&mut self, request: OutgoingReq) -> Result<(), String>;
    fn commit_follow(&mut self, commit: ConceptCommit);
    fn take_drift_parse(&mut self, path: &str) -> bool;
    fn forget_drift_fire(&mut self, path: &str);
}

pub(in crate::ui) fn continue_concept_follow(
    cx: &mut impl ConceptRequestContext, follow: ConceptFollow,
    files_path: Option<String>, node_label: String, workspace_id: Option<String>,
) {
    if let Some(ConceptChange { request, commit }) = follow.change {
        if let Some(request) = request {
            let t = match &request {
                OutgoingReq::ConceptRead { target, .. } => target.clone(),
                _ => unreachable!("concept follow prepares only concept.read"),
            };
            if let Err(e) = cx.send_request(request) {
                tracing::warn!(target: "sot::ui::preview::concept", error = %e, target = %t, "drop concept.read request — channel closed");
                // A failed send consumes its generation, but cannot commit or parse drift.
                return;
            }
        }
        cx.commit_follow(commit);
    }
    if let Some(path) = files_path {
        if cx.take_drift_parse(&path) {
            tracing::debug!(target: "sot::ui::preview::concept", %path, label = %node_label, "→ file.parse for drift check");
            if let Err(e) = cx.send_request(OutgoingReq::FileParse { path: path.clone(), workspace_id }) {
                tracing::warn!(target: "sot::ui::preview::concept", error = %e, %path, "drop file.parse request — channel closed");
                cx.forget_drift_fire(&path);
            }
        }
    }
}

/// Shared admission-and-continuation seam for the real reply entries and portable recorders.
pub(in crate::ui) trait RequestReplyContext {
    type Preview;
    type Concept;
    type Failure;
    fn requests(&self) -> &PreviewRequests;
    fn active_host(&self) -> &HostKey;
    fn active_workspace(&self) -> &Option<String>;
    fn install_preview(&mut self, payload: Self::Preview);
    fn stale_editor_target(&self) -> Option<&str>;
    fn reload_editor(&mut self, payload: &Self::Concept);
    fn install_concept(&mut self, target: String, payload: Self::Concept);
    fn preview_failed(&mut self, payload: Self::Failure);
}

pub(in crate::ui) fn continue_preview_reply<C: RequestReplyContext>(
    cx: &mut C, event_host: HostKey, workspace_id: Option<String>, generation: u64, payload: C::Preview,
) {
    if !cx.requests().admits_preview(generation, &event_host, cx.active_host(), &workspace_id, cx.active_workspace()) {
        tracing::debug!(target: "sot::ui::preview::replies", ?workspace_id, generation, latest = cx.requests().preview_generation(),
            %event_host, active_host = %cx.active_host(), "drop stale preview.get/set_scale reply");
        return;
    }
    cx.install_preview(payload);
}

pub(in crate::ui) fn continue_concept_reply<C: RequestReplyContext>(
    cx: &mut C, event_host: HostKey, workspace_id: Option<String>, generation: u64, target: String, payload: C::Concept,
) {
    if !cx.requests().admits_concept(generation, &event_host, cx.active_host(), &workspace_id, cx.active_workspace()) {
        tracing::debug!(target: "sot::ui::preview::replies", %target, ?workspace_id, generation,
            latest = cx.requests().concept_generation(), %event_host, active_host = %cx.active_host(),
            "concept.read reply dropped — stale generation or non-active (host, workspace)");
        return;
    }
    if cx.stale_editor_target() == Some(target.as_str()) {
        cx.reload_editor(&payload);
    }
    if cx.requests().concept_target() == Some(target.as_str()) {
        cx.install_concept(target, payload);
    }
}

pub(in crate::ui) fn continue_preview_failure<C: RequestReplyContext>(
    cx: &mut C, event_host: HostKey, workspace_id: Option<String>, generation: u64, payload: C::Failure,
) {
    if !cx.requests().admits_preview(generation, &event_host, cx.active_host(), &workspace_id, cx.active_workspace()) {
        tracing::debug!(target: "sot::ui::preview::replies", ?workspace_id, generation, latest = cx.requests().preview_generation(),
            %event_host, active_host = %cx.active_host(), "drop stale preview.get failure");
        return;
    }
    cx.preview_failed(payload);
}

#[cfg(test)]
#[path = "requests_tests.rs"]
mod tests;
