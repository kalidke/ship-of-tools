//! The Widgets drawer's figures as solid rectangles in pixels, under the text: a bar and a line plot.

use crate::ui::render::cells::CellQuad;
use crate::ui::render::quad::ScreenRect;

type Rgb = (u8, u8, u8);
/// What of a bar is still to do.
const TRACK: Rgb = (0x3E, 0x44, 0x4C);

/// The part of a rectangle that `body` shows.
pub(super) fn within(body: ScreenRect, (x, y, w, h): (f32, f32, f32, f32), color: Rgb) -> Option<CellQuad> {
    let (left, top) = (x.max(body.x), y.max(body.y));
    let (right, foot) = ((x + w).min(body.x + body.w), (y + h).min(body.y + body.h));
    (right > left && foot > top).then_some(CellQuad { x: left, y: top, w: right - left, h: foot - top, color })
}

/// A bar in `rect`, `part` of it done.
pub(super) fn bar(rect: ScreenRect, part: f64, color: Rgb) -> Vec<((f32, f32, f32, f32), Rgb)> {
    let (y, h) = (rect.y + rect.h * 0.25, rect.h * 0.5);
    let done = (rect.w * part as f32).round();
    vec![((rect.x, y, done, h), color), ((rect.x + done, y, rect.w - done, h), TRACK)]
}

/// The line through `points` in `rect`, the lowest at its foot and the highest at its top: one rectangle for each `pen` pixels
/// across, from the lowest to the highest the line comes to there. One number, or numbers all the same, lie in the middle.
pub(super) fn plot(rect: ScreenRect, points: &[f64], pen: f32, color: Rgb) -> Vec<((f32, f32, f32, f32), Rgb)> {
    let (least, most) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    // Halved before the difference, which for two numbers near a double's ends is not finite.
    let span = most / 2.0 - least / 2.0;
    let y_of = |p: f64| {
        let part = if span > 0.0 { (p / 2.0 - least / 2.0) / span } else { 0.5 };
        rect.y + (rect.h - pen) * (1.0 - part as f32)
    };
    let (across, last) = ((rect.w / pen).floor().max(1.0) as usize, points.len().saturating_sub(1));
    let value = |at: f64| {
        let i = (at.floor() as usize).min(last);
        let part = at - i as f64;
        points[i] * (1.0 - part) + points[(i + 1).min(last)] * part
    };
    if points.is_empty() {
        return Vec::new();
    }
    (0..across)
        .map(|k| {
            let (from, to) = (k as f64 / across as f64 * last as f64, (k + 1) as f64 / across as f64 * last as f64);
            let inside = points.iter().skip(from.ceil() as usize).take((to.floor() as usize + 1).saturating_sub(from.ceil() as usize)).copied();
            let (top, foot) = inside.chain([value(from), value(to)]).map(y_of).fold((f32::MAX, f32::MIN), |(top, foot), y| (top.min(y), foot.max(y)));
            ((rect.x + k as f32 * pen, top, pen, foot - top + pen), color)
        })
        .collect()
}

/// `size` in `slot`: whole, its shape kept, never enlarged, from the left and in the middle of the height.
pub(super) fn fitted((w, h): (u32, u32), slot: ScreenRect) -> ScreenRect {
    let by = (slot.w / w.max(1) as f32).min(slot.h / h.max(1) as f32).min(1.0);
    let (w, h) = (w as f32 * by, h as f32 * by);
    ScreenRect { x: slot.x, y: slot.y + (slot.h - h) / 2.0, w, h }
}

#[cfg(test)]
#[path = "figures_tests.rs"]
mod tests;
