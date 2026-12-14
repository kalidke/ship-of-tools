use super::*;

#[test]
fn is_image_node_id_matches_rasters_not_pdf() {
    assert!(State::is_image_node_id("files:plots/a.png"));
    assert!(State::is_image_node_id("files:IMG.JPEG"));
    assert!(!State::is_image_node_id("files:doc.pdf"));
    assert!(!State::is_image_node_id("files:src/lib.jl"));
}

#[test]
fn an_svg_is_not_an_image_node() {
    // The pane draws an SVG, but `image.crop` and the drawing's picture cannot decode one, and the scale and caption
    // describe a raster's pixels.
    assert!(!State::is_image_node_id("files:fig/a.svg"));
    assert!(!State::is_image_node_id("files:fig/a.SVG"));
}

#[test]
fn a_capture_of_a_shown_svg_says_it_cannot_be_cropped() {
    assert_eq!(no_roi_line(Some("files:fig/a.SVG")), "capture: an SVG cannot be cropped (the daemon crops raster files)");
    assert_eq!(no_roi_line(Some("files:a.png")), "capture: no image ROI in preview (zoom an image first)");
    assert_eq!(no_roi_line(None), "capture: no image ROI in preview (zoom an image first)");
}

#[test]
fn a_crop_asked_for_the_clipboard_copies_its_line_and_pastes_nothing() {
    let mut copied = None;
    let (paste, said) = deliver_crop(CropFor::Clipboard, "Look at this crop: /p/c.png", (30, 20, "a.png"), |text| { copied = Some(text); Ok(()) });
    assert_eq!(copied.as_deref(), Some("Look at this crop: /p/c.png"));
    assert!(paste.is_none(), "a copy typed into the agent pane");
    assert_eq!(said, "copied ROI 30×20 of a.png");
    let (paste, said) = deliver_crop(CropFor::Clipboard, "line", (30, 20, "a.png"), |_| Err("clipboard unavailable".into()));
    assert!(paste.is_none());
    assert_eq!(said, "copy failed · clipboard unavailable");
}

#[test]
fn a_crop_asked_for_the_agent_pastes_its_line_and_leaves_the_clipboard_alone() {
    let (paste, said) = deliver_crop(CropFor::Agent, "Look at this crop: /p/c.png", (30, 20, "a.png"),
        |_| panic!("a crop for the agent opened the clipboard"));
    assert_eq!(paste, Some(bracketed_paste_bytes("Look at this crop: /p/c.png")));
    assert_eq!(said, "ROI 30×20 of a.png → LLM pane · Enter to send");
}
