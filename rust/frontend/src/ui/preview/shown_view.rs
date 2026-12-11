//! The window's report of what its preview shows (`fe.shown`, wire's guarantee 18): the glue between the view's facts
//! and the owner `ShownReport`, which decides when a host is told. One decider (`shown_seen`) says what the pane
//! holds; the signature the owner watches and the request that is sent are both made from it, so they cannot differ.

use crate::net::transport::OutgoingReq;
use crate::ui::*;
use sot_protocol::ops::{FeShownReq, FileView, Region, ShownPreview, ShownRow, MAX_SHOWN_NODE, MAX_SHOWN_WORKSPACE};
use std::hash::{Hash, Hasher};
use std::time::Instant;

/// What the preview pane holds, before the one costly fact (the lines of a text in view) is asked for.
enum Seen {
    Empty,
    Canvas,
    ChatPicture,
    /// Anything with no project file: the refused-hello notice, a folder's page, a session or computer page, the
    /// preamble, a concept note in the editor.
    Other,
    /// Edit mode on a file: the text on screen may differ from the file.
    Editing(String),
    /// A shown raster of `node`: its page of the count when paged, whether the node is an image file, and the visible
    /// rectangle with the zoom when a frame drew one (none under a cover, or before the first frame).
    Raster {
        node: String,
        page: Option<(u32, u32)>,
        image: bool,
        visible: Option<(Region, f32)>,
    },
    /// Text of `node` (markdown or any text) laid out in `rect` and scrolled `scroll` pixels.
    Text {
        node: String,
        scroll: f32,
        rect: [f32; 4],
    },
}

impl Seen {
    /// The view as exact values: what a host holds is compared by this, with no bucket that could hide a change.
    fn hash_into(&self, h: &mut impl Hasher) {
        match self {
            Seen::Empty => 0u8.hash(h),
            Seen::Canvas => 1u8.hash(h),
            Seen::ChatPicture => 2u8.hash(h),
            Seen::Other => 3u8.hash(h),
            Seen::Editing(node) => (4u8, node).hash(h),
            Seen::Raster {
                node,
                page,
                image,
                visible,
            } => {
                (5u8, node, page, image).hash(h);
                if let Some((r, zoom)) = visible {
                    (r.width, r.height, r.x, r.y, r.w, r.h, zoom.to_bits()).hash(h);
                }
            }
            Seen::Text { node, scroll, rect } => {
                (6u8, node, scroll.to_bits()).hash(h);
                rect.map(f32::to_bits).hash(h);
            }
        }
    }
}

impl State {
    /// What the pane holds, in the order the pane decides: the canvas takes it over, the refused-hello notice over
    /// everything else, edit mode next, then no source at all, the chat's picture (a source with no node), a node that is
    /// no project file (a folder's page too), a shown raster, and else text.
    fn shown_seen(&self) -> Seen {
        let shows = self.preview_shows();
        if shows.canvas {
            return Seen::Canvas;
        }
        if shows.fatal {
            return Seen::Other;
        }
        let file =
            |node: &str| node.starts_with("files:") && node.len() <= MAX_SHOWN_NODE && !self.is_folder_page(node);
        if shows.edit {
            return match self.editor.file_node_id() {
                Some(node) if file(node) => Seen::Editing(node.to_string()),
                _ => Seen::Other,
            };
        }
        if self.preview_source.mime().is_none() {
            return Seen::Empty;
        }
        if self.preview_source.chat_picture() {
            return Seen::ChatPicture;
        }
        // The raster's own node, not the fired target, which can be a newer request still in flight.
        let node = if self.raster.is_shown() {
            self.raster.node()
        } else {
            self.preview_source.node_id()
        };
        let Some(node) = node.filter(|node| file(node)) else {
            return Seen::Other;
        };
        if self.raster.is_shown() {
            let page = self
                .pages
                .page()
                .and_then(|(_, count)| Some((self.raster.page()?, count)));
            return Seen::Raster {
                node: node.to_string(),
                page,
                image: Self::is_image_node_id(node),
                visible: self.raster.visible(),
            };
        }
        let rect = self.shaped.rect();
        Seen::Text {
            node: node.to_string(),
            scroll: self.shaped.scroll_px(),
            rect: [rect.x, rect.y, rect.w, rect.h],
        }
    }

    /// The signature of what the window shows of the selected session: the row, whether the preview is covered, the
    /// installed source's and the shaped buffer's generations (so new bytes, and a reflow at the same scroll and rect,
    /// are a change) and what the pane holds.
    fn shown_signature(&self, row: &str, covered: bool, seen: &Seen) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let generations = (self.preview_source.generation(), self.shaped.generation());
        (row, covered, generations, self.nav_cursor.pinned()).hash(&mut h);
        seen.hash_into(&mut h);
        h.finish()
    }

    /// The signature of what the shown session's preview holds now, for the native fixture.
    #[cfg(test)]
    pub(in crate::ui) fn shown_signature_now(&self, row: &str) -> u64 {
        self.shown_signature(row, self.preview_covered(), &self.shown_seen())
    }

    /// The pane's report for the wire. Asks for the lines of a text in view here, and nowhere else.
    fn shown_preview(&self, seen: &Seen) -> ShownPreview {
        let file = |node: &String, view: FileView| ShownPreview::File {
            node_id: node.clone(),
            pinned: self.nav_cursor.pinned().as_deref() == Some(node.as_str()),
            view,
        };
        match seen {
            Seen::Empty => ShownPreview::Empty,
            Seen::Canvas => ShownPreview::Canvas,
            Seen::ChatPicture => ShownPreview::ChatPicture,
            Seen::Other => ShownPreview::Other,
            Seen::Editing(node) => file(node, FileView::Editing),
            Seen::Raster {
                node,
                page,
                image,
                visible,
            } => file(
                node,
                match (visible, page, image) {
                    (Some((region, zoom)), _, true) => FileView::Image {
                        zoom: *zoom,
                        region: *region,
                    },
                    (Some((region, zoom)), Some((page, pages)), false) if (1..=*pages).contains(page) => {
                        FileView::Page {
                            page: *page,
                            pages: *pages,
                            zoom: *zoom,
                            region: *region,
                        }
                    }
                    _ => FileView::Picture,
                },
            ),
            Seen::Text { node, .. } => file(
                node,
                match self.shaped.lines_in_view() {
                    Some((first, last)) => match (u32::try_from(first), u32::try_from(last)) {
                        (Ok(first), Ok(last)) => FileView::Lines { first, last },
                        _ => FileView::Text,
                    },
                    None => FileView::Text,
                },
            ),
        }
    }

    /// Called from `frame_upkeep`: the view is observed each frame, and each connected daemon that is due is told what
    /// the window shows once the view has been still for `SETTLE`. The selected computer is told the shown session and
    /// its preview, every other computer no session; a session with no row id of its own (the daemon's default) or one
    /// past the wire's bound is told as no session.
    pub(in crate::ui) fn report_shown(&mut self, now: Instant) {
        let host = self.selected.host().clone();
        let row = self
            .selected
            .workspace_id()
            .clone()
            .filter(|id| id.len() <= MAX_SHOWN_WORKSPACE);
        let covered = self.preview_covered();
        let seen = row.as_ref().map(|_| self.shown_seen());
        let signature = match (&row, &seen) {
            (Some(id), Some(seen)) => self.shown_signature(id, covered, seen),
            _ => 0,
        };
        self.shown.observe(row.as_ref().map(|_| &host), signature, now);
        for (to, tell_row) in self.shown.due(now) {
            let shown = match (tell_row, &row, &seen) {
                (true, Some(id), Some(seen)) => Some(ShownRow {
                    workspace_id: id.clone(),
                    covered,
                    preview: self.shown_preview(seen),
                }),
                _ => None,
            };
            // A send that fails is as the connection's end, which the owner forgets when the event comes.
            if let Err(e) = self.send_to(&to, OutgoingReq::FeShown(FeShownReq { row: shown })) {
                tracing::debug!(error = %e, host = %to, "drop fe.shown: channel closed");
            }
            self.shown.sent(&to);
        }
    }
}
