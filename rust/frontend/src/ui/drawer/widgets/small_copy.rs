//! The small copy of an image widget's picture: the one way the window gets what it shows of a widget's file. It holds pixels alone,
//! at most [`SIDE`] a side, and nothing of where the file is, which only the computer that has the file understands.

use std::sync::Arc;

use crate::ui::preview::image::svg_draws::{Draw, SvgDraws, QUEUED_BYTES};
use crate::ui::preview::image::svg_run::{Job, Outcome};
use crate::ui::preview::image::svg_wire::Ask;

/// The longest side of a small copy. A copy is never enlarged, so where a drawer's rows are taller than it needs, as in a 4K
/// window with text at twice the size, a wide picture is shown smaller than its place.
pub(super) const SIDE: u32 = 512;

pub(super) struct SmallCopy {
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) rgba: Vec<u8>,
}

/// Makes small copies in the window's bounded child (`svg_child`), never in the window's own process.
pub(super) struct SmallCopies {
    /// The drawer's own, so that a change of the preview, which ends the preview's drawings, ends none here.
    draws: SvgDraws,
}

impl SmallCopies {
    pub(super) fn new(wake: impl Fn() + Send + Sync + 'static, draw: Draw) -> Self {
        Self { draws: SvgDraws::new(QUEUED_BYTES, wake, draw) }
    }

    /// Has the small copy `number`, higher than any before it, made of a `file` of the type `mime`; [`Self::ready`] gives it. False
    /// for a file too large to be read.
    pub(super) fn make(&mut self, number: u64, mime: &str, file: Vec<u8>) -> bool {
        let ask = if mime == "image/svg+xml" { Ask::Fit { pane: (SIDE, SIDE), cap: SIDE } } else { Ask::Picture { cap: SIDE } };
        // A generation for each copy: a file that ends its drawing at a bound takes no chance from the next.
        self.draws.submit(String::new(), number, Job { ask, svg: file.into() }).is_ok()
    }

    /// The copies that have come, by number, none for a file of which none can be made.
    pub(super) fn ready(&mut self) -> Vec<(u64, Option<SmallCopy>)> {
        let mut came = Vec::new();
        self.draws.drain(|done| came.push((done.generation, copy_of(done.outcome))));
        came
    }
}

fn copy_of(outcome: Outcome) -> Option<SmallCopy> {
    match outcome {
        Outcome::Drawn { w, h, rgba } => Some(SmallCopy { w, h, rgba }),
        Outcome::Picture { png, .. } => decode(&png),
        Outcome::Refused(why) | Outcome::Ended(why) => { tracing::info!(%why, "no small copy of a widget's picture"); None }
        Outcome::Stale => None,
    }
}

/// The child's PNG of a picture, whose sides it was asked to keep within [`SIDE`].
fn decode(png: &[u8]) -> Option<SmallCopy> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height, limits.max_alloc) = (Some(SIDE), Some(SIDE), Some(16 << 20));
    reader.limits(limits);
    let image = reader.decode().ok()?.to_rgba8();
    Some(SmallCopy { w: image.width(), h: image.height(), rgba: image.into_raw() })
}

/// The draw of the window's bounded child.
pub(super) fn child() -> Draw {
    Arc::new(crate::ui::preview::image::svg_run::draw_in_own_child)
}

#[cfg(test)]
#[path = "small_copy_tests.rs"]
mod tests;
