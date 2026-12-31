use super::*;
use crate::net::transport::OutgoingReq;
use sot_protocol::ops::{FeShownReq, FileView, ShownPreview};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// What a host was last sent of `fe.shown`: the frames queued on its connection, the last report among them.
fn last_report(sent: &mut UnboundedReceiver<OutgoingReq>) -> Option<FeShownReq> {
    let mut last = None;
    while let Ok(req) = sent.try_recv() {
        if let OutgoingReq::FeShown(req) = req {
            last = Some(req);
        }
    }
    last
}

impl State {
    /// The window's view settles and is reported (`report_shown` at an instant 600 ms later than the view last changed),
    /// through the real `State` and its frames: a zoomed PNG reports its region in served pixels, a PDF page reply its
    /// page and region, a scrolled markdown file its lines, a chat picture, the canvas, edit mode and a covered pane
    /// their kinds, and a switch to another computer's session tells the computer left that the window shows none of
    /// its sessions.
    #[allow(
        dead_code,
        reason = "runs only inside a native State, from the premise overlays; no libtest body can construct one"
    )]
    pub(in crate::ui) fn what_the_preview_shows_is_reported_to_the_daemon(&mut self) -> anyhow::Result<()> {
        let png = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../logo.png"));
        let reply = |node: &str, mime: &str, bytes: &[u8], page: Option<u32>| PreviewReply {
            node_id: Some(node.into()),
            workspace_id: None,
            mime: mime.into(),
            bytes: bytes.to_vec(),
            extras: page.map(|page| serde_json::json!({ "page": page, "page_count": 4 })),
            generation: 0,
        };
        self.settings.smooth_scroll_ms = 0;
        let (home, other) = (self.selected.host().clone(), "other-computer".to_string());
        let ((tx, mut sent), (tx2, mut sent_other)) = (
            tokio::sync::mpsc::unbounded_channel(),
            tokio::sync::mpsc::unbounded_channel(),
        );
        self.conns = vec![(home.clone(), tx), (other.clone(), tx2)];
        self.selected.select_for_test(home.clone(), Some("repo__box".into()));
        self.shown.connection(&home, true);
        self.shown.connection(&other, true);
        // The frames observe the view in real time; the report is asked for at an instant after the view has been still.
        let settle = |s: &mut State| {
            let now = Instant::now();
            s.report_shown(now);
            s.report_shown(now + Duration::from_millis(600));
        };
        let shown = |req: Option<FeShownReq>| -> anyhow::Result<(bool, ShownPreview)> {
            let row = req
                .ok_or_else(|| anyhow::anyhow!("nothing was reported"))?
                .row
                .ok_or_else(|| anyhow::anyhow!("the report names no row"))?;
            anyhow::ensure!(
                row.workspace_id == "repo__box",
                "the report names the row {}",
                row.workspace_id
            );
            Ok((row.covered, row.preview))
        };

        // A window started with `--ephemeral` (a capture or a media script's) sends no `fe.presence` and writes no
        // `fe-state.json`, and reports nothing either, whatever it shows.
        self.ephemeral = true;
        settle(self);
        anyhow::ensure!(
            last_report(&mut sent).is_none() && last_report(&mut sent_other).is_none(),
            "an ephemeral window reported what it shows"
        );
        self.ephemeral = false;

        // A PNG zoomed in: its region is a part of the image's served pixels, at the view's zoom.
        self.install_preview_reply(reply("files:a.png", "image/png", png, None));
        self.redraw()?;
        for _ in 0..3 {
            self.raster.zoom_in(16.0);
        }
        self.redraw()?;
        self.redraw()?;
        settle(self);
        let (covered, preview) = shown(last_report(&mut sent))?;
        let ShownPreview::File {
            node_id,
            pinned,
            view: FileView::Image {
                zoom,
                region: Some(region),
            },
            ..
        } = preview
        else {
            anyhow::bail!("a zoomed PNG was reported as {preview:?}")
        };
        anyhow::ensure!(
            !covered && !pinned && node_id == "files:a.png",
            "the file was reported as {node_id} covered={covered} pinned={pinned}"
        );
        anyhow::ensure!(
            zoom > 1.0 && region.w < region.width && region.h < region.height,
            "the region {region:?} at zoom {zoom} is not part of the image"
        );
        anyhow::ensure!(
            last_report(&mut sent_other).is_some_and(|r| r.row.is_none()),
            "the other computer was told a row"
        );

        // A page of a PDF: its page, and a region of the page raster.
        self.install_preview_reply(reply("files:doc.pdf", "image/png", png, Some(2)));
        self.redraw()?;
        self.redraw()?;
        settle(self);
        let (_, preview) = shown(last_report(&mut sent))?;
        let ShownPreview::File {
            node_id,
            view:
                FileView::Page {
                    page: 2,
                    pages: 4,
                    region: Some(region),
                    ..
                },
            ..
        } = preview
        else {
            anyhow::bail!("page 2 of a PDF was reported as {preview:?}")
        };
        anyhow::ensure!(
            node_id == "files:doc.pdf" && region.w > 0 && region.h > 0,
            "the page's region {region:?} of {node_id}"
        );

        // A markdown file scrolled: the file lines its rows in view were rendered from.
        let paragraphs: String = (1..=200).map(|n| format!("paragraph {n}\n\n")).collect();
        self.install_preview_reply(reply("files:a.md", "text/markdown", paragraphs.as_bytes(), None));
        self.redraw()?;
        self.redraw()?;
        settle(self);
        let (_, preview) = shown(last_report(&mut sent))?;
        let ShownPreview::File {
            view: FileView::Lines { first: 1, last: before },
            ..
        } = preview
        else {
            anyhow::bail!("markdown at the top was reported as {preview:?}")
        };
        // A reflow (a figure or an equation arriving, a text-size change) at the top with the same rectangle moves
        // the rows in view while the scroll, the rectangle and the installed bytes are as they were: the signature
        // still changes, so the report that follows says the lines the new layout shows.
        let signature = |s: &State| s.shown_signature_now("repo__box");
        let before_reflow = signature(self);
        self.md_media.request_reflow();
        self.redraw()?;
        self.redraw()?;
        anyhow::ensure!(
            signature(self) != before_reflow,
            "a reflow at scroll 0 in the same rectangle left the signature as it was"
        );
        self.shaped.scroll_by(40, Instant::now(), Duration::ZERO);
        self.redraw()?;
        self.redraw()?;
        settle(self);
        let (_, preview) = shown(last_report(&mut sent))?;
        let ShownPreview::File {
            view: FileView::Lines { first, last },
            ..
        } = preview
        else {
            anyhow::bail!("scrolled markdown was reported as {preview:?}")
        };
        anyhow::ensure!(
            first > before && last >= first,
            "scrolled markdown reported lines {first}-{last} after {before}"
        );

        // A text that is not the file's own reports no lines: a summary the daemon marked generated (a plugin's, as an
        // HDF5 file's), and the window's own note for a binary and for a file that is not UTF-8.
        for (node, mime, bytes, extras) in [
            (
                "files:data.h5",
                "text/markdown",
                b"# summary\n\nrows".to_vec(),
                Some(serde_json::json!({ "generated": true })),
            ),
            (
                "files:model.bin",
                "application/octet-stream",
                vec![0, 1, 2, 3, 0, 255],
                None,
            ),
            ("files:latin.txt", "text/plain", b"caf\xe9\nau lait".to_vec(), None),
        ] {
            self.install_preview_reply(PreviewReply {
                extras,
                ..reply(node, mime, &bytes, None)
            });
            self.redraw()?;
            self.redraw()?;
            settle(self);
            let (_, preview) = shown(last_report(&mut sent))?;
            anyhow::ensure!(
                matches!(&preview, ShownPreview::File { node_id, view: FileView::Text, .. } if node_id == node),
                "{node} was reported as {preview:?}, not as text with no lines"
            );
        }

        // A chat picture has no node; the canvas takes the pane over whatever is installed.
        self.install_chat_picture("image/png".into(), png.to_vec());
        self.redraw()?;
        self.redraw()?;
        settle(self);
        anyhow::ensure!(
            matches!(shown(last_report(&mut sent))?.1, ShownPreview::ChatPicture),
            "a chat picture was not reported as one"
        );
        self.install_preview_reply(reply("files:a.md", "text/markdown", paragraphs.as_bytes(), None));
        self.ink.set_canvas(true);
        self.redraw()?;
        self.redraw()?;
        settle(self);
        anyhow::ensure!(
            matches!(shown(last_report(&mut sent))?.1, ShownPreview::Canvas),
            "the canvas was not reported"
        );
        self.ink.set_canvas(false);

        // Edit mode reports the file and that it is being edited, with no lines.
        self.editor.arm_file("files:a.md".into());
        self.editor
            .open_file("files:a.md", true, "alpha\nbeta".into(), "v".into());
        self.rebuild_edit_preview();
        self.redraw()?;
        self.redraw()?;
        settle(self);
        let (_, preview) = shown(last_report(&mut sent))?;
        anyhow::ensure!(
            matches!(&preview, ShownPreview::File { node_id, view: FileView::Editing, .. } if node_id == "files:a.md"),
            "edit mode was reported as {preview:?}"
        );
        self.editor.close();
        self.redraw()?;

        // A pane no drawn frame left a preview in (a full-height drawer, or maximize) is reported covered.
        self.pane_rects.preview = ratatui::layout::Rect::default();
        self.pane_rects.nav = ratatui::layout::Rect::new(0, 0, 10, 10);
        settle(self);
        let (covered, _) = shown(last_report(&mut sent))?;
        anyhow::ensure!(covered, "a covered preview was reported as shown");
        self.redraw()?;

        // A switch to a session of the other computer tells the first computer the window shows none of its sessions.
        let _ = last_report(&mut sent_other);
        self.selected.select_for_test(other.clone(), Some("repo__box".into()));
        self.redraw()?;
        settle(self);
        anyhow::ensure!(
            last_report(&mut sent).is_some_and(|r| r.row.is_none()),
            "the computer left was not told no row"
        );
        anyhow::ensure!(
            last_report(&mut sent_other).is_some_and(|r| r.row.is_some()),
            "the computer arrived at was not told the row"
        );
        Ok(())
    }
}
