//! The window's selection share: a reconcile that keeps the daemon's published selection for a row equal to what the
//! view shows selected, the preview's released text, the released words on a PDF page or the drawing over the shown base. It holds privately what the daemon holds for the row from this window, the wanted share that was refused, and the one request in flight, and returns the
//! request to send; it sends nothing itself. The request is never replayed (fe-net), so a lost connection is answered by
//! sending the state again after `Connected`.

use std::collections::HashSet;

use crate::net::dial::HostKey;
use crate::net::transport::{OutgoingReq, SelectionReply};
use crate::ui::preview::image::ink::InkLayer;
use crate::ui::preview::image::words_select::PdfSelect;
use sot_protocol::ops::{selection_code, Drawing, InkBase, SelectedText, SelectedWords, SelectionSetReq, SelectionState, TextPos};
use sot_protocol::ops::{selection_digest, MAX_SELECTION_LEN};

/// What is shared: the selected text of one node, the selected words of a PDF page, or the drawing on a base,
/// identified by the owner's revision (the strokes travel only in the request).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum Share {
    Text(SelectedText),
    Words(SelectedWords),
    Ink { base: InkBase, revision: u64 },
}

/// What the view wants the daemon to hold, for one row on one host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct Want {
    pub host: HostKey,
    pub workspace_id: String,
    pub share: Share,
}

impl Want {
    /// The released range `((line, byte), (line, byte))` and the text it covers, as the daemon is told of it. `None` for
    /// text the wire cannot describe (empty, over the daemon's read, or a position past `u32`).
    pub(in crate::ui) fn new(
        host: HostKey, workspace_id: String, node_id: String, range: ((usize, usize), (usize, usize)), text: &str,
    ) -> Option<Self> {
        let pos = |(line, byte): (usize, usize)| Some(TextPos { line: u32::try_from(line).ok()?, byte: u32::try_from(byte).ok()? });
        let selection = SelectedText { node_id, start: pos(range.0)?, end: pos(range.1)?, len: wire_len(text)?, digest: selection_digest(text) };
        Some(Self { host, workspace_id, share: Share::Text(selection) })
    }

    /// The released words `first..=last` of page `page` and their text as wire's one join gives it (`PageWords::text`),
    /// as the daemon is told of them. `None` for text the wire cannot describe, as `new`.
    pub(in crate::ui) fn words(
        host: HostKey, workspace_id: String, node_id: String, page: u32, (first, last): (usize, usize), text: &str,
    ) -> Option<Self> {
        let (first, last) = (u32::try_from(first).ok()?, u32::try_from(last).ok()?);
        let words = SelectedWords { node_id, page, first, last, len: wire_len(text)?, digest: selection_digest(text) };
        Some(Self { host, workspace_id, share: Share::Words(words) })
    }
}

/// The length the wire carries for a selection's text: 1 to `MAX_SELECTION_LEN` bytes, else none.
fn wire_len(text: &str) -> Option<u32> {
    u32::try_from(text.len()).ok().filter(|n| (1..=MAX_SELECTION_LEN).contains(n))
}

/// The one request waiting for its reply.
struct Flight {
    host: HostKey,
    req: SelectionSetReq,
    /// The share `req` asks the daemon to hold; none for a clear.
    want: Option<Want>,
}

/// The refusal codes after which the daemon holds nothing for the row: `agents/selection.rs` answers each of them only
/// after it has withdrawn the row's selection. Any other refusal left the row as it was (not a window, an unknown row,
/// a request it could not read) or does not say what the row holds (`publish_failed`: the old file may be there still).
const WITHDRAWN: [&str; 5] = [
    selection_code::NOT_FILE_TEXT, selection_code::BAD_NODE_ID, selection_code::NO_AGENT, selection_code::NOT_AN_IMAGE,
    selection_code::TOO_LARGE,
];

#[derive(Default)]
pub(in crate::ui) struct SelectionShare {
    /// Hosts whose connection is up; nothing is sent to another.
    up: HashSet<HostKey>,
    /// What the daemon holds for the row from this window, by its replies: the share of the last request it accepted;
    /// none after a clear, a refusal that withdrew the row's selection (`WITHDRAWN`) or its link's end; unchanged by a
    /// request it never took (one fe-net answered for, or a refusal that left the row as it was) and by an answer that
    /// does not say what the row holds (`publish_failed` to a share, a done state this window does not know, a reply
    /// it cannot read), after which the row may hold this or nothing. A request in flight has not changed it yet. A
    /// clear is taken as done whatever its answer (docs/defects.md: SHARE-CLEAR-FAILURE-NOT-TOLD).
    held: Option<Want>,
    flight: Option<Flight>,
    /// The wanted share that was refused, by the daemon or by fe-net: while the view still wants it, it is passed over
    /// and not asked again. Dropped as soon as the view no longer wants it among its candidates, also while a request is
    /// in flight, or its link ends.
    refused: Option<Want>,
}

impl SelectionShare {
    /// Hands `send` the next request toward the desired share: the first of `wanted` (the view's candidates, in order of
    /// precedence) that was not refused. Nothing when the daemon already holds it, a request waits for its reply or the
    /// host that must be told is down. A row switch is a clear to the row that held the share, then the new row's share.
    /// A send that fails is as a connection's end: the host reads as down and its share is forgotten. A refused share
    /// (`refused`) is passed over, so the next candidate is desired, and with none what the row still holds after the
    /// refusal is cleared once, as any share that stops being wanted.
    pub(in crate::ui) fn reconcile<E>(
        &mut self, wanted: impl IntoIterator<Item = Want>, strokes: &[Vec<[u16; 2]>],
        send: impl FnOnce(&HostKey, OutgoingReq) -> Result<(), E>,
    ) {
        let wanted: Vec<Want> = wanted.into_iter().collect();
        self.refused.take_if(|r| !wanted.contains(r));
        if self.flight.is_some() {
            return;
        }
        let desired = wanted.into_iter().find(|w| self.refused.as_ref() != Some(w));
        if self.held == desired {
            return;
        }
        let same_row = |a: &Want, b: &Want| a.host == b.host && a.workspace_id == b.workspace_id;
        // The row to tell: the one that holds a share we will not replace in place, else the desired row.
        let (host, workspace_id, next) = match (&self.held, desired) {
            (Some(held), want) if want.as_ref().is_none_or(|w| !same_row(held, w)) => (held.host.clone(), held.workspace_id.clone(), None),
            (_, Some(w)) => (w.host.clone(), w.workspace_id.clone(), Some(w)),
            (_, None) => return,
        };
        if !self.up.contains(&host) {
            return;
        }
        let (selection, drawing, words) = match next.as_ref().map(|w| &w.share) {
            Some(Share::Text(t)) => (Some(t.clone()), None, None),
            Some(Share::Words(w)) => (None, None, Some(w.clone())),
            Some(Share::Ink { base, .. }) => (None, Some(Drawing { base: base.clone(), strokes: strokes.to_vec() }), None),
            None => (None, None, None),
        };
        let req = SelectionSetReq { workspace_id, selection, drawing, words };
        self.flight = Some(Flight { host: host.clone(), req: req.clone(), want: next });
        if send(&host, OutgoingReq::SelectionSet { req }).is_err() {
            self.on_connection(&host, false);
        }
    }

    /// A link came or went. A going link forgets what the daemon held for that host (it withdraws a connection's
    /// selection at its end) and the request waiting on it, whose end reply then matches nothing.
    pub(in crate::ui) fn on_connection(&mut self, host: &HostKey, up: bool) {
        if up {
            self.up.insert(host.clone());
            return;
        }
        self.up.remove(host);
        self.held.take_if(|w| &w.host == host);
        self.flight.take_if(|f| &f.host == host);
        self.refused.take_if(|w| &w.host == host);
    }

    /// A reply: the status line it earns, if any. A reply that does not answer the request in flight on that host (one from
    /// a connection that ended) is dropped. An ended reply shows nothing; the reconcile sends again after `Connected`.
    /// The reply says what the daemon did with the request, which is what it now holds (`held`) and, for a share it did
    /// not take, what is not asked again (`refused`).
    pub(in crate::ui) fn on_reply(&mut self, host: &HostKey, req: &SelectionSetReq, reply: SelectionReply) -> Option<String> {
        let flight = self.flight.take_if(|f| &f.host == host && &f.req == req)?;
        match (&reply, flight.want) {
            // The daemon withdrew everything at the connection's end; the host reads as down until `Connected`.
            (SelectionReply::Ended, _) => self.held = None,
            (_, None) => self.held = None,
            (SelectionReply::Done(SelectionState::Shared | SelectionState::Held), took) => self.held = took,
            (SelectionReply::Refused { code: Some(code), .. }, want) if WITHDRAWN.contains(&code.as_str()) => {
                (self.held, self.refused) = (None, want);
            }
            // Never taken (fe-net answered for it and wrote nothing, or the daemon left the row as it was), or an
            // answer that does not say what the row holds: `held` stays, so what it names is cleared.
            (_, want) => self.refused = want,
        }
        // A clear is not announced, and a refused one leaves nothing to retry.
        let share = req.selection.is_some() || req.words.is_some();
        match reply {
            SelectionReply::Ended => {
                self.up.remove(host);
                None
            }
            reply if req.drawing.is_some() => {
                drawing_line(reply, req.drawing.as_ref().is_some_and(|d| matches!(d.base, InkBase::Figure { page: Some(_), .. })))
            }
            // A daemon whose hello did not say it takes a page's words is never sent them (fe-net answers unsupported).
            SelectionReply::Unsupported if req.words.is_some() => {
                Some("selection not shared: this daemon cannot share text from a PDF page; update it".into())
            }
            SelectionReply::Refused { code: Some(code), .. } if req.words.is_some() && code == selection_code::NOT_FILE_TEXT => {
                Some("selection not shared: the page's text changed or could not be read".into())
            }
            SelectionReply::Done(SelectionState::Shared) => share.then(|| "selection shared: the agent sees it at its next prompt".into()),
            SelectionReply::Done(SelectionState::Held) => {
                share.then(|| held_line("selection"))
            }
            SelectionReply::Done(SelectionState::Other) => share.then(|| "selection not shared: unknown answer".into()),
            SelectionReply::Unsupported => share.then(|| "selection not shared: this host's daemon does not take selections".into()),
            SelectionReply::Refused { code, error } => share.then(|| match code.as_deref() {
                Some(selection_code::NOT_FILE_TEXT) => "selection not shared: this view is not the file's text".into(),
                Some(selection_code::NO_AGENT) => "selection not shared: this row's agent takes none".into(),
                _ => format!("selection not shared: {}", code.as_deref().unwrap_or(&error)),
            }),
        }
    }
}

// The same reply covers a Windows Codex run awaiting its first binding and older sessions without a hook.
fn held_line(kind: &str) -> String {
    format!("{kind} held: in Windows Codex, send a prompt. For other sessions, restart the row.")
}

/// The status line a reply to a shared drawing earns; `page` is whether it was drawn on a page. A daemon that draws no
/// pages is never sent one (fe-net answers unsupported), so `not_an_image` on a page is a current daemon's answer: its
/// kernel did not draw the page, or the file or the page is gone.
fn drawing_line(reply: SelectionReply, page: bool) -> Option<String> {
    Some(match reply {
        SelectionReply::Done(SelectionState::Shared) => "drawing shared: the agent sees it at its next prompt".into(),
        SelectionReply::Done(SelectionState::Held) => held_line("drawing"),
        SelectionReply::Done(SelectionState::Other) => "drawing not shared: unknown answer".into(),
        SelectionReply::Unsupported if page => "drawing not shared: this daemon cannot draw on a PDF page; update it".into(),
        SelectionReply::Unsupported => "drawing not shared: this daemon cannot take a drawing; update it".into(),
        SelectionReply::Refused { code, error } => match code.as_deref() {
            Some(selection_code::TOO_LARGE) => "drawing not shared: the image is over 40 megapixels".into(),
            Some(selection_code::NOT_AN_IMAGE) if page => "drawing not shared: the daemon could not render this page".into(),
            Some(selection_code::NOT_AN_IMAGE) => "drawing not shared: the daemon cannot read this image".into(),
            Some(selection_code::NO_AGENT) => "drawing not shared: this row's agent takes none".into(),
            _ => format!("drawing not shared: {}", code.as_deref().unwrap_or(&error)),
        },
        SelectionReply::Ended => return None,
    })
}

/// What the view wants the daemon to hold: the released text selection (its range and text) over the preview's node,
/// for the selected row. None when the text preview is not shown, the row has no workspace id (the daemon's default), the
/// preview has no node, or no released range (mid-drag or none).
fn wanted(
    shown: bool, host: &HostKey, row: Option<String>, node: Option<&str>, released: Option<(((usize, usize), (usize, usize)), String)>,
) -> Option<Want> {
    if !shown {
        return None;
    }
    let (range, text) = released?;
    Want::new(host.clone(), row?, node?.to_string(), range, &text)
}

/// The drawing the view wants shared: the row's committed strokes, while the base they are on is the one shown. Read from
/// the owner in one call, so the base, the strokes and the revision are one drawing.
fn wanted_ink(shown: Option<InkBase>, ink: &InkLayer, host: &HostKey, row: Option<String>) -> Option<Want> {
    let base = shown.filter(|b| !ink.strokes().is_empty() && ink.base() == Some(b))?;
    Some(Want { host: host.clone(), workspace_id: row?, share: Share::Ink { base, revision: ink.revision() } })
}

/// The words the view wants shared, with whether a drag over them is live: the owner's released selection, while the page
/// it holds is the one shown (`current`).
fn wanted_words(select: &PdfSelect, current: bool) -> (bool, Option<Want>) {
    let want = select.settled().filter(|_| current).and_then(|((host, row, node_id, page), range, text)| {
        Want::words(host.clone(), row.clone()?, node_id.clone(), *page, range, &text)
    });
    (select.selecting(), want)
}

/// One frame's step of the share: nothing while a stroke, an erase drag or a drag over a PDF page's words is live (`pdf`'s
/// flag; each drag sends once, at its end), else the request that moves the daemon toward the view. The candidates, in
/// order: a PDF page's released words win over the drawing (a press that begins a stroke drops them, so they are newer
/// than every stroke), and a drawing wins over a text selection (an image or the canvas shows no flowed text); a
/// refused one falls to the next.
fn step<E>(
    share: &mut SelectionShare, ink: &InkLayer, shown: Option<InkBase>, host: &HostKey, row: Option<String>,
    pdf: (bool, Option<Want>), text: Option<Want>, send: impl FnOnce(&HostKey, OutgoingReq) -> Result<(), E>,
) {
    if ink.busy() || pdf.0 {
        return;
    }
    let wanted = pdf.1.into_iter().chain(wanted_ink(shown, ink, host, row)).chain(text);
    share.reconcile(wanted, ink.strokes(), send);
}

impl super::super::State {
    /// The released text selection over the installed preview, gated on the predicate the paint and the press use
    /// (`preview_shows`), for the selected row; the drawing wins over it in `step`.
    fn desired_text(&self) -> Option<Want> {
        let shown = self.preview_shows().md;
        wanted(shown, self.selected.host(), self.selected.workspace_id().clone(), self.preview_source.node_id(), self.shaped.released_selection())
    }

    /// Run in the frame's upkeep after `drain_events`: sends the one request that moves the daemon toward the view.
    pub(in crate::ui) fn reconcile_selection_share(&mut self) {
        let (text, shown) = (self.desired_text(), self.shown_ink_base());
        let pdf = wanted_words(&self.pdf_select, self.words_current());
        let mut share = std::mem::take(&mut self.selection_share);
        let host = self.selected.host().clone();
        step(&mut share, &self.ink, shown, &host, self.selected.workspace_id().clone(), pdf, text, |host, req| {
            self.send_to(host, req).inspect_err(|e| tracing::warn!(error = %e, %host, "drop selection.set — channel closed"))
        });
        self.selection_share = share;
    }

    pub(in crate::ui) fn on_selection_reply(&mut self, host: &HostKey, req: &SelectionSetReq, reply: SelectionReply) {
        if let Some(line) = self.selection_share.on_reply(host, req, reply) {
            // A drawing's reply answers a person's action and is boxed; a text selection's, which follows every
            // release and each reconnect and would cover the text being read, stays on the status line.
            if req.drawing.is_some() { self.preview_says(line) } else { self.status.set(line) }
        }
    }
}

#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
