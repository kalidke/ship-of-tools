//! The window's report of what its preview shows (`fe.shown`, wire's guarantee 18): the glue between the view's facts
//! and the owner `ShownReport`, which decides when a host is told. One decider (`shown_seen`) says what the pane
//! holds; the signature the owner watches and the request that is sent are both made from it, so they cannot differ.

use crate::net::transport::OutgoingReq;
use crate::ui::*;
use sot_protocol::ops::{FeShownReq, FileView, Region, ShownPreview, ShownRow, ShownWebPage, MAX_SHOWN_NODE, MAX_SHOWN_WHY, MAX_SHOWN_WORKSPACE};
use std::hash::{Hash, Hasher};
use std::time::Instant;

/// What the preview pane holds, before the one costly fact (the lines of a text in view) is asked for.
enum Seen {
    Empty,
    Canvas,
    ChatPicture,
    /// The web page a file of `node` is: `drawn` live, or on its way. No lines of the file are in view.
    Page {
        node: String,
        drawn: bool,
    },
    /// Anything with no project file: the refused-hello notice, a folder's page, a session or computer page, the
    /// preamble, a concept note in the editor.
    Other,
    /// Edit mode on a file: the text on screen may differ from the file.
    Editing(String),
    /// A shown raster of `node`: its page of the count when paged, whether the node is an image file, the visible
    /// rectangle with the zoom when a frame drew one (none under a cover, or before the first frame) and the view's zoom.
    Raster {
        node: String,
        page: Option<(u32, u32)>,
        image: bool,
        visible: Option<(Region, f32)>,
        zoom: f32,
    },
    /// Text of `node` (markdown or any text) laid out in `rect` and scrolled `scroll` pixels; for a web page's file,
    /// `instead` is why its text shows in place of the page.
    Text {
        node: String,
        instead: Option<String>,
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
            Seen::Page { node, drawn } => (7u8, node, drawn).hash(h),
            Seen::Editing(node) => (4u8, node).hash(h),
            Seen::Raster {
                node,
                page,
                image,
                visible,
                zoom,
            } => {
                (5u8, node, page, image, zoom.to_bits()).hash(h);
                if let Some((r, _)) = visible {
                    (r.width, r.height, r.x, r.y, r.w, r.h).hash(h);
                }
            }
            Seen::Text {
                node,
                instead,
                scroll,
                rect,
            } => {
                (6u8, node, instead, scroll.to_bits()).hash(h);
                rect.map(f32::to_bits).hash(h);
            }
        }
    }
}

/// How much of a shown raster is in view: an image file's zoom and region, a PDF page's number, count, zoom and region,
/// and any other raster a `Picture`. `visible` is the region and zoom the last frame drew, none under a cover, where the
/// view's own `zoom` is told and no region.
fn raster_view(image: bool, page: Option<(u32, u32)>, visible: Option<(Region, f32)>, zoom: f32) -> FileView {
    let (region, zoom) = visible.map_or((None, zoom), |(region, zoom)| (Some(region), zoom));
    match page {
        _ if image => FileView::Image { zoom, region },
        Some((page, pages)) if (1..=pages).contains(&page) => FileView::Page {
            page,
            pages,
            zoom,
            region,
        },
        _ => FileView::Picture,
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
                zoom: self.raster.zoom(),
            };
        }
        if shows.web || shows.coming {
            return Seen::Page {
                node: node.to_string(),
                drawn: shows.web,
            };
        }
        let rect = self.shaped.rect();
        Seen::Text {
            node: node.to_string(),
            instead: self.why_text_for_a_page(),
            scroll: self.shaped.scroll_px(),
            rect: [rect.x, rect.y, rect.w, rect.h],
        }
    }

    /// Why the pane shows the text of a web page's file and not the page, cut to the wire's bound; none for a file that is
    /// no web page, and under the home page, where the page stops until the home page goes.
    fn why_text_for_a_page(&self) -> Option<String> {
        if self.preview_source.mime() != Some("text/html") || self.home.shown() {
            return None;
        }
        let mut why = match self.pane_page.unavailable() {
            Some(words) => words.to_string(),
            None if !self.home_slot_hosts.contains(self.selected.host()) => "the daemon of its computer is older than this window and serves no page to the preview".to_string(),
            None => self.pane_web.why_text()?.to_string(),
        };
        while why.len() > MAX_SHOWN_WHY {
            why.pop();
        }
        Some(why)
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
        self.shown_signature(row, self.shown_covered(), &self.shown_seen())
    }

    /// What the shown session's preview reports now, for the native fixture.
    #[cfg(test)]
    pub(in crate::ui) fn shown_preview_now(&self) -> ShownPreview {
        self.shown_preview(&self.shown_seen())
    }

    /// Whether the shown session's preview reports a page now, for the native fixture.
    #[cfg(test)]
    pub(in crate::ui) fn shown_seen_is_a_page_now(&self) -> bool {
        matches!(self.shown_seen(), Seen::Page { .. })
    }

    /// The preview is not what the person sees: another pane covers it, or the home page fills the window, or the Projects
    /// mode's overview shows over it.
    fn shown_covered(&self) -> bool {
        self.preview_covered() || self.home.shown() || self.overview_shown()
    }

    /// The pane's report for the wire. Asks for the lines of a text in view here, and nowhere else.
    fn shown_preview(&self, seen: &Seen) -> ShownPreview {
        let file_as = |node: &String, view: FileView, web_page: Option<ShownWebPage>| ShownPreview::File {
            node_id: node.clone(),
            pinned: self.nav_cursor.pinned().as_deref() == Some(node.as_str()),
            view,
            web_page,
        };
        let file = |node: &String, view: FileView| file_as(node, view, None);
        match seen {
            Seen::Empty => ShownPreview::Empty,
            Seen::Canvas => ShownPreview::Canvas,
            Seen::ChatPicture => ShownPreview::ChatPicture,
            Seen::Other => ShownPreview::Other,
            Seen::Editing(node) => file(node, FileView::Editing),
            Seen::Page { node, drawn } => file_as(node, FileView::Text, Some(ShownWebPage { drawn: *drawn, why: None })),
            Seen::Raster {
                node,
                page,
                image,
                visible,
                zoom,
            } => file(node, raster_view(*image, *page, *visible, *zoom)),
            Seen::Text { node, instead, .. } => file_as(
                node,
                // No lines of the file where the text is the daemon's summary or note (`extras.generated`) or the
                // window's own note: they are no lines of the file.
                // Nor where another pane covers the text, which keeps the size it was last seen at.
                match self.shaped.lines_in_view().filter(|_| !self.preview_source.generated() && !self.preview_covered()) {
                    Some((first, last)) => match (u32::try_from(first), u32::try_from(last)) {
                        (Ok(first), Ok(last)) => FileView::Lines { first, last },
                        _ => FileView::Text,
                    },
                    None => FileView::Text,
                },
                instead.clone().map(|why| ShownWebPage { drawn: false, why: Some(why) }),
            ),
        }
    }

    /// Called from `frame_upkeep`: the view is observed each frame, and each connected daemon that is due is told what
    /// the window shows once the view has been still for `SETTLE`. The selected computer is told the shown session and
    /// its preview, every other computer no session; a session with no row id of its own (the daemon's default) or one
    /// past the wire's bound is told as no session.
    pub(in crate::ui) fn report_shown(&mut self, now: Instant) {
        // A harness window (`--ephemeral`, any `--capture`) shares nothing with the daemon, as `fe.presence` and
        // `fe-state.json` already do not.
        if self.ephemeral {
            return;
        }
        let host = self.selected.host().clone();
        let row = self
            .selected
            .workspace_id()
            .clone()
            .filter(|id| id.len() <= MAX_SHOWN_WORKSPACE);
        let covered = self.shown_covered();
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
            if let Err(e) = self.send_to(&to, OutgoingReq::FeShown(FeShownReq { row: shown, draws_web_pages: Some(self.pane_page.available()) })) {
                tracing::debug!(error = %e, host = %to, "drop fe.shown: channel closed");
            }
            self.shown.sent(&to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGION: Region = Region {
        width: 400,
        height: 300,
        x: 10,
        y: 20,
        w: 100,
        h: 50,
    };

    /// D5. A raster keeps its kind when nothing is drawn of it: an image file is an image and a PDF page is its page of
    /// its count, with the zoom and no region, and only a raster that is neither is a picture.
    #[test]
    fn a_covered_raster_keeps_its_kind_and_loses_its_region() {
        assert_eq!(
            raster_view(true, None, Some((REGION, 2.0)), 2.0),
            FileView::Image {
                zoom: 2.0,
                region: Some(REGION)
            }
        );
        assert_eq!(
            raster_view(false, Some((2, 4)), Some((REGION, 1.5)), 1.5),
            FileView::Page {
                page: 2,
                pages: 4,
                zoom: 1.5,
                region: Some(REGION)
            }
        );
        assert_eq!(
            raster_view(true, None, None, 3.0),
            FileView::Image {
                zoom: 3.0,
                region: None
            }
        );
        assert_eq!(
            raster_view(false, Some((2, 4)), None, 1.0),
            FileView::Page {
                page: 2,
                pages: 4,
                zoom: 1.0,
                region: None
            }
        );
        assert_eq!(raster_view(false, None, None, 1.0), FileView::Picture);
        assert_eq!(raster_view(false, None, Some((REGION, 1.0)), 1.0), FileView::Picture);
        assert_eq!(
            raster_view(false, Some((5, 4)), None, 1.0),
            FileView::Picture,
            "a page outside its count"
        );
    }
}
