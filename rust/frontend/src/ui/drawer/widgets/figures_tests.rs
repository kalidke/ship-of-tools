//! Tests of the drawer's figures: where the rectangles of a bar, a plot and a picture stand.

use super::*;

const RECT: ScreenRect = ScreenRect { x: 100.0, y: 50.0, w: 200.0, h: 40.0 };
const RED: Rgb = (255, 0, 0);

/// The top and foot of a plot's rectangle that holds the pixel column `x`.
fn at(plot: &[((f32, f32, f32, f32), Rgb)], x: f32) -> (f32, f32) {
    let ((_, y, _, h), _) = plot.iter().find(|((left, _, w, _), _)| (*left..left + w).contains(&x)).expect("a column at x");
    (*y, y + h)
}

#[test]
fn a_plot_runs_through_its_points_within_its_rectangle() {
    let points = [1.0, 3.0, 2.0];
    let line = plot(RECT, &points, 2.0, RED);
    assert_eq!(line.len(), 100);
    assert!(line.iter().all(|((x, y, w, h), _)| *x >= 100.0 && x + w <= 300.0 && *y >= 49.99 && y + h <= 90.01), "{line:?}");
    assert_eq!(at(&line, 100.0).1, 90.0, "the lowest is at the foot");
    assert_eq!(at(&line, 200.0).0, 50.0, "the highest is at the top, in the middle");
    let last = at(&line, 299.0);
    assert!((last.1 - 71.0).abs() < 1.1, "the last is halfway: {last:?}");
    // The rectangles touch, so a steep line has no gap.
    for two in line.windows(2) {
        let ((_, a, _, ah), (_, b, _, bh)) = (two[0].0, two[1].0);
        assert!(a <= b + bh && b <= a + ah, "{two:?}");
    }
    // Every point counts where there are more points than columns.
    let mut many = vec![0.0; 5000];
    many[2503] = 1.0;
    assert_eq!(plot(RECT, &many, 2.0, RED).iter().filter(|((_, y, _, _), _)| *y == 50.0).count(), 1);
}

#[test]
fn a_plot_with_nothing_to_scale_lies_in_the_middle() {
    for points in [vec![5.0], vec![5.0; 7]] {
        let line = plot(RECT, &points, 2.0, RED);
        assert!(line.iter().all(|((_, y, _, h), _)| (*y, *h) == (69.0, 2.0)), "{points:?}: {:?}", line[0]);
    }
    assert!(plot(RECT, &[], 2.0, RED).is_empty());
    let ends = plot(RECT, &[f64::MIN, f64::MAX], 2.0, RED);
    assert!(ends.iter().all(|((_, y, _, h), _)| y.is_finite() && h.is_finite()), "{:?}", ends[0]);
}

#[test]
fn a_bar_is_done_in_part_and_a_rectangle_is_cut_by_the_drawer() {
    let quads = bar(RECT, 0.25, RED);
    assert_eq!(quads, [((100.0, 60.0, 50.0, 20.0), RED), ((150.0, 60.0, 150.0, 20.0), TRACK)]);
    let body = ScreenRect { x: 110.0, y: 65.0, w: 100.0, h: 5.0 };
    assert_eq!(within(body, quads[0].0, RED), Some(CellQuad { x: 110.0, y: 65.0, w: 40.0, h: 5.0, color: RED }));
    assert_eq!(within(ScreenRect { y: 90.0, ..body }, quads[0].0, RED), None);
}

#[test]
fn a_picture_keeps_its_shape_and_is_not_enlarged() {
    let fitted = |size| { let r = fitted(size, RECT); (r.x, r.y, r.w, r.h) };
    assert_eq!(fitted((400, 100)), (100.0, 50.0, 160.0, 40.0));
    assert_eq!(fitted((800, 100)), (100.0, 57.5, 200.0, 25.0));
    assert_eq!(fitted((10, 20)), (100.0, 60.0, 10.0, 20.0));
}
