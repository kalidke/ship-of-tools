//! The pictures of the image widgets in view: each file asked of its computer once for each write of its widget, one at a time,
//! and decoded in the window's bounded child (`svg_child`), never in the window's own process. A picture that is being read
//! again shows as it was until then.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::RgbaImage;

use super::body::WidgetKey;
use crate::ui::preview::image::svg_draws::{Draw, SvgDraws, QUEUED_BYTES};
use crate::ui::preview::image::svg_run::{Job, Outcome};
use crate::ui::preview::image::svg_wire::Ask;

/// A picture's longest side as it is held: larger than a drawer's rows show it.
const SIDE: u32 = 512;
/// A file that could not be shown is asked for again after this, while it is in view: a job may write its widget first.
const AGAIN: Duration = Duration::from_secs(10);
/// The pictures held; past it one that is not in view goes.
const HELD: usize = 32;
/// What the ask of a picture is told from a markdown figure's by: no address in a document begins so.
const ASK: &str = "\u{0}widget ";

/// Which write of which file a picture is of.
type Of = (String, u64);

struct Picture<Q> {
    /// The last that could be shown: a file caught in the middle of a write leaves it.
    shown: Option<Q>,
    /// The write that was read last, and why it could not be shown, with when.
    of: Of,
    refused: Option<(&'static str, Instant)>,
}

/// The one picture on its way: from its computer until `drawing`, then from the child.
struct Asked {
    number: u64,
    key: WidgetKey,
    of: Of,
    drawing: bool,
}

/// `Q` is a texture (`Quad`); a test's is anything.
pub(super) struct Pictures<Q> {
    held: HashMap<WidgetKey, Picture<Q>>,
    asked: Option<Asked>,
    number: u64,
    /// This drawer's own, so that a change of the preview, which ends the preview's drawings, ends none here.
    draws: SvgDraws,
}

impl<Q> Pictures<Q> {
    pub(super) fn new(wake: impl Fn() + Send + Sync + 'static, draw: Draw) -> Self {
        Self { held: HashMap::new(), asked: None, number: 0, draws: SvgDraws::new(QUEUED_BYTES, wake, draw) }
    }

    pub(super) fn shown(&self, key: &WidgetKey) -> Option<&Q> {
        self.held.get(key)?.shown.as_ref()
    }

    /// Why there is no picture to show, where none could be.
    pub(super) fn refused(&self, key: &WidgetKey) -> Option<&'static str> {
        self.held.get(key).filter(|held| held.shown.is_none())?.refused.map(|(why, _)| why)
    }

    /// The next picture to ask for among those in view, `key` with the file and the time of its widget: its widget and the ask's
    /// name. None while one is on its way.
    pub(super) fn ask<'a>(&mut self, view: impl IntoIterator<Item = (&'a WidgetKey, &'a str, u64)>, now: Instant) -> Option<(WidgetKey, String)> {
        if self.asked.is_some() {
            return None;
        }
        let (key, file, at) = view.into_iter().find(|(key, file, at)| {
            self.held.get(key).is_none_or(|held| {
                held.of != (file.to_string(), *at) || held.refused.as_ref().is_some_and(|(_, when)| now.saturating_duration_since(*when) >= AGAIN)
            })
        })?;
        self.number += 1;
        self.asked = Some(Asked { number: self.number, key: key.clone(), of: (file.to_string(), at), drawing: false });
        Some((key.clone(), format!("{ASK}{}", self.number)))
    }

    /// Whether a reply named `ask` is of a picture asked for here, the one on its way or an earlier one.
    pub(super) fn owns(ask: &str) -> bool {
        ask.starts_with(ASK)
    }

    /// The file's bytes, or none where they did not come: handed to the child.
    pub(super) fn arrived(&mut self, ask: &str, file: Option<(&str, Vec<u8>)>, now: Instant) {
        let Some(asked) = self.asked.as_mut().filter(|asked| !asked.drawing && format!("{ASK}{}", asked.number) == ask) else { return };
        let Some((mime, bytes)) = file.filter(|(_, bytes)| !bytes.is_empty()) else { return self.settle(Err("cannot be read"), now) };
        let how = if mime == "image/svg+xml" { Ask::Fit { pane: (2 * SIDE, SIDE), cap: 2 * SIDE } } else { Ask::Picture { cap: SIDE } };
        asked.drawing = true;
        // A generation for each job: a file that ends its drawing at a bound takes no chance from the next.
        if self.draws.submit(String::new(), asked.number, Job { ask: how, svg: bytes.into() }).is_err() {
            self.settle(Err("is too large to show"), now);
        }
    }

    /// Takes the child's outcomes: whether one came. `make` makes the texture.
    pub(super) fn drain(&mut self, make: impl Fn(&[u8], u32, u32) -> Option<Q>, now: Instant) -> bool {
        let mut came = Vec::new();
        self.draws.drain(|done| came.push((done.generation, done.outcome)));
        let mut any = false;
        for (number, outcome) in came {
            if self.asked.as_ref().is_some_and(|asked| asked.drawing && asked.number == number) {
                let made = pixels(outcome).and_then(|(rgba, w, h)| make(&rgba, w, h));
                self.settle(made.ok_or("cannot be shown"), now);
                any = true;
            }
        }
        any
    }

    fn settle(&mut self, made: Result<Q, &'static str>, now: Instant) {
        let Some(Asked { key, of, .. }) = self.asked.take() else { return };
        let picture = match made {
            Ok(shown) => Picture { shown: Some(shown), of, refused: None },
            Err(why) => Picture { shown: self.held.remove(&key).and_then(|held| held.shown), of, refused: Some((why, now)) },
        };
        self.held.insert(key, picture);
    }

    /// Drops what no widget of the list has any more, the picture on its way too (its computer may have gone, and the next must
    /// not wait for it), and, past [`HELD`], what is not in view.
    pub(super) fn keep(&mut self, listed: impl Fn(&WidgetKey) -> bool, in_view: impl Fn(&WidgetKey) -> bool) {
        self.asked.take_if(|asked| !listed(&asked.key));
        let full = self.held.len() > HELD;
        self.held.retain(|key, _| listed(key) && (!full || in_view(key)));
    }
}

/// The pixels of the child's answer, where it has any. A picture comes as the PNG the child made of it, at most [`SIDE`] a side.
fn pixels(outcome: Outcome) -> Option<(Vec<u8>, u32, u32)> {
    match outcome {
        Outcome::Drawn { w, h, rgba } => Some((rgba, w, h)),
        Outcome::Picture { png, .. } => decode(&png).map(|image| { let (w, h) = image.dimensions(); (image.into_raw(), w, h) }),
        Outcome::Refused(why) | Outcome::Ended(why) => { tracing::info!(%why, "a widget's picture was not drawn"); None }
        Outcome::Stale => None,
    }
}

fn decode(png: &[u8]) -> Option<RgbaImage> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height, limits.max_alloc) = (Some(SIDE), Some(SIDE), Some(16 << 20));
    reader.limits(limits);
    Some(reader.decode().ok()?.to_rgba8())
}

/// The draw of the window's bounded child.
pub(super) fn child() -> Draw {
    Arc::new(crate::ui::preview::image::svg_run::draw_in_own_child)
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
