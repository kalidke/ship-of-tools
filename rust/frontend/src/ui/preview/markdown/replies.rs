//! Markdown replies: rendered math SVGs and semantic token spans, each cached with a reflow.

use crate::ui::*;

/// A failed equation's words: in the preview's box alone. Every reply for the page asks for its failed equations again (a
/// watcher's change of the file another program saves), so on the status line they would hold it for as long as that
/// program writes.
pub(in crate::ui) fn say_math_failure(
    notice: &mut crate::ui::preview::notice::PreviewNotice, status: &mut StatusLine, message: &str, now: std::time::Instant,
) {
    crate::ui::preview::replies::route_preview_message(notice, status, format!("math · {message}"), now, true);
}

impl State {
    /// A render that will not come: say why, and show the equation's source where it stands; the next reply for the page
    /// asks for the equation again.
    pub(crate) fn on_math_render_failed(&mut self, latex: String, display: bool, message: String) {
        self.md_media.fail_math(&(latex, display));
        say_math_failure(&mut self.preview_notice, &mut self.status, &message, std::time::Instant::now());
        self.window.request_redraw();
    }

    pub(crate) fn on_math_rendered(
        &mut self,
        latex: String,
        svg_bytes: Vec<u8>,
        ex: f32,
        display: bool,
    ) {
        // Stash in the (latex, display)-keyed cache for the
        // A3 paint pass. Parse the SVG's ex-unit width/height
        // up front so the rasterise step can size the pixmap
        // relative to body font instead of fit-stretching the
        // SVG into a fixed-pixel letterbox (which is what
        // made every display block render ~4× oversized).
        let (width_ex, height_ex, vertical_align_ex) = parse_math_svg_dims(&svg_bytes);
        let key = (latex.clone(), display);
        // Caching it forces a one-shot rebuild of the shaped
        // buffer before the next paint so the walk consults the
        // freshly-cached dims when reserving each block's
        // vertical space.
        self.md_media.install_math(
            key,
            MathSvg {
                svg_bytes,
                ex,
                width_ex,
                height_ex,
                vertical_align_ex,
                rasterised: None,
                asked: None,
            },
        );
        self.window.request_redraw();
    }

    pub(crate) fn on_markdown_tokens(
        &mut self,
        lang: String,
        source_hash: u64,
        spans: Vec<crate::net::transport::MarkdownToken>,
    ) {
        // Backend semantic overlay landed. Stash in the per-fence
        // cache, clear in-flight pending, and ask for a reflow so
        // the next redraw consumes the cache instead of relying
        // on the tree-sitter base alone.
        let key = (lang.clone(), source_hash);
        let n = spans.len();
        self.md_media.install_tokens(key, spans);
        tracing::debug!(
            %lang,
            source_hash,
            spans = n,
            "markdown.tokens received → cache + reflow"
        );
        self.window.request_redraw();
    }
}

#[cfg(test)]
#[path = "replies_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "replies_native_fixture_tests.rs"]
mod replies_native_fixture_tests;
