use super::*;

fn region(x: u32, y: u32, w: u32, h: u32) -> Region {
    Region {
        width: 800,
        height: 600,
        x,
        y,
        w,
        h,
    }
}

fn roi() -> PreviewRoi {
    PreviewRoi {
        node_id: "files:a.png".into(),
        path: "/p/a.png".into(),
        x: 10,
        y: 20,
        w: 300,
        h: 200,
        src_w: 800,
        src_h: 600,
        zoom: 2.0,
    }
}

/// U5. The view keeps the visible rectangle of any shown raster, a PDF page's included, beside the image ROI, which only
/// an image node has: recording the ROI leaves the rectangle as it was, and each frame's clear drops both.
#[test]
fn the_visible_rectangle_is_kept_for_any_raster_and_the_roi_for_an_image_only() {
    let mut raster = RasterView::new(None);
    assert!(raster.visible().is_none() && raster.roi().is_none());

    // A page of a PDF: a rectangle and no ROI.
    raster.record_visible(Some((region(0, 100, 800, 300), 1.5)));
    raster.record_roi(None);
    assert_eq!(raster.visible(), Some((region(0, 100, 800, 300), 1.5)));
    assert!(raster.roi().is_none());

    // An image: both, and the ROI's own write-through to the carry is the one it was.
    raster.record_roi(Some(roi()));
    assert_eq!(raster.roi().map(|r| (r.x, r.y, r.w, r.h)), Some((10, 20, 300, 200)));
    assert_eq!(
        raster.visible(),
        Some((region(0, 100, 800, 300), 1.5)),
        "the ROI does not touch the rectangle"
    );
    raster.record_visible(Some((region(10, 20, 300, 200), 2.0)));
    assert_eq!(raster.roi().map(|r| r.zoom), Some(2.0));

    // Each paint starts clear, so a frame that draws no raster (a covered preview) leaves neither.
    raster.clear_roi();
    assert!(raster.visible().is_none() && raster.roi().is_none());
}
