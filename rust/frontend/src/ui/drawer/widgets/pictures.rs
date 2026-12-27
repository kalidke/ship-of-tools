//! The pictures of the image widgets in view: each file asked of its computer once for each write of its widget, one at a time, and
//! shown by its small copy (`small_copy.rs`). A picture that is being read again shows as it was until then.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::body::WidgetKey;
use super::small_copy::{SmallCopies, SmallCopy};
use crate::ui::preview::image::svg_draws::Draw;

/// A file that could not be shown is asked for again after this, while it is in view: a job may write its widget first. An ask
/// without an answer ends after it too, so a computer or a folder that does not answer holds up the others' pictures this long.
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

/// The one picture on its way: its file until `copying`, then its small copy.
struct Asked {
    number: u64,
    key: WidgetKey,
    of: Of,
    copying: bool,
    since: Instant,
}

/// `Q` is a texture (`Quad`); a test's is anything.
pub(super) struct Pictures<Q> {
    held: HashMap<WidgetKey, Picture<Q>>,
    asked: Option<Asked>,
    number: u64,
    copies: SmallCopies,
}

impl<Q> Pictures<Q> {
    pub(super) fn new(wake: impl Fn() + Send + Sync + 'static, draw: Draw) -> Self {
        Self { held: HashMap::new(), asked: None, number: 0, copies: SmallCopies::new(wake, draw) }
    }

    pub(super) fn shown(&self, key: &WidgetKey) -> Option<&Q> {
        self.held.get(key)?.shown.as_ref()
    }

    /// Why there is no picture to show, where none could be.
    pub(super) fn refused(&self, key: &WidgetKey) -> Option<&'static str> {
        self.held.get(key).filter(|held| held.shown.is_none())?.refused.map(|(why, _)| why)
    }

    /// The next picture to ask for among those in view, `key` with the file and the time of its widget: its widget and the ask's
    /// name. None while one is on its way; one that has had no answer for [`AGAIN`] no longer is, and its late answer is nobody's.
    pub(super) fn ask<'a>(&mut self, view: impl IntoIterator<Item = (&'a WidgetKey, &'a str, u64)>, now: Instant) -> Option<(WidgetKey, String)> {
        match &self.asked {
            Some(asked) if asked.copying || now.saturating_duration_since(asked.since) < AGAIN => return None,
            Some(_) => self.settle(Err("does not answer"), now),
            None => {}
        }
        // One not tried comes before one tried again, and of those the longest refused, so the pictures of a folder that does not
        // answer never keep the others from their turn.
        let due = view.into_iter().filter_map(|(key, file, at)| {
            let tried = self.held.get(key).filter(|held| held.of.0 == file && held.of.1 == at);
            let refused = tried.map(|held| held.refused.map(|(_, when)| when).filter(|when| now.saturating_duration_since(*when) >= AGAIN));
            (refused != Some(None)).then_some((refused, key, file, at))
        });
        let (_, key, file, at) = due.min_by_key(|(refused, ..)| *refused)?;
        self.number += 1;
        self.asked = Some(Asked { number: self.number, key: key.clone(), of: (file.to_string(), at), copying: false, since: now });
        Some((key.clone(), format!("{ASK}{}", self.number)))
    }

    /// Whether a reply named `ask` is of a picture asked for here, the one on its way or an earlier one.
    pub(super) fn owns(ask: &str) -> bool {
        ask.starts_with(ASK)
    }

    /// The file's type and bytes, or none where they did not come.
    pub(super) fn arrived(&mut self, ask: &str, file: Option<(&str, Vec<u8>)>, now: Instant) {
        let Some(asked) = self.asked.as_mut().filter(|asked| !asked.copying && format!("{ASK}{}", asked.number) == ask) else { return };
        let Some((mime, bytes)) = file.filter(|(_, bytes)| !bytes.is_empty()) else { return self.settle(Err("cannot be read"), now) };
        asked.copying = true;
        if !self.copies.make(asked.number, mime, bytes) {
            self.settle(Err("is too large to show"), now);
        }
    }

    /// Takes the small copies that have come: whether one was awaited. `make` makes the texture.
    pub(super) fn drain(&mut self, make: impl Fn(&SmallCopy) -> Option<Q>, now: Instant) -> bool {
        let mut any = false;
        for (number, copy) in self.copies.ready() {
            if self.asked.as_ref().is_some_and(|asked| asked.copying && asked.number == number) {
                self.settle(copy.as_ref().and_then(&make).ok_or("cannot be shown"), now);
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

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
