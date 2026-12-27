//! The tiles' larger words: each one shaped once in a buffer of its own, at [`BIG`] times the size of the window's text, and placed for
//! the frame's text pass.

use std::collections::HashMap;

use glyphon::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};

use super::body::BIG;
use crate::ui::render::quad::ScreenRect;
use crate::ui::render::text::{set_buffer_text, ExtraArea, EXTRA_TOP_PAD_PX};

type Rgb = (u8, u8, u8);

#[derive(Default)]
pub(super) struct LargeWords {
    /// The words of the last layout, shaped at `scale`.
    shaped: HashMap<String, Buffer>,
    scale: f32,
    placed: Vec<(String, ScreenRect, Rgb)>,
    clip: Option<ScreenRect>,
}

impl LargeWords {
    /// The words of this frame, each in the middle of its rectangle's height, at the window's text scale `scale`; those of the last
    /// frame that are not among them go.
    pub(super) fn layout(&mut self, fonts: &mut FontSystem, scale: f32, clip: ScreenRect, words: Vec<(String, ScreenRect, Rgb)>) {
        if self.scale != scale {
            (self.scale, self.shaped) = (scale, HashMap::new());
        }
        self.shaped.retain(|text, _| words.iter().any(|(word, ..)| word == text));
        for (text, ..) in &words {
            self.shaped.entry(text.clone()).or_insert_with(|| {
                let mut buffer = Buffer::new(fonts, Metrics::new(14.0 * BIG * scale, 18.0 * BIG * scale));
                set_buffer_text(&mut buffer, fonts, text, Attrs::new().family(Family::Monospace), Shaping::Advanced);
                buffer.shape_until_scroll(fonts, false);
                buffer
            });
        }
        (self.placed, self.clip) = (words, Some(clip));
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn areas(&self) -> Vec<ExtraArea<'_>> {
        let Some(clip) = self.clip else { return Vec::new() };
        self.placed.iter().filter_map(|(text, at, color)| {
            Some(ExtraArea {
                buffer: self.shaped.get(text)?,
                x: at.x,
                y: at.y + (at.h - 18.0 * BIG * self.scale) / 2.0 - EXTRA_TOP_PAD_PX,
                right: (at.x + at.w).min(clip.x + clip.w),
                bottom: clip.y + clip.h,
                clip_left: Some(at.x.max(clip.x)),
                clip_top: Some(clip.y),
                color: *color,
                scroll_y_px: 0.0,
            })
        }).collect()
    }
}
