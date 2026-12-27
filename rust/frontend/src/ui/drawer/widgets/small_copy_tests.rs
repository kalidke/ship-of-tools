//! Tests of the small copy: whatever the file, the child is asked for one within the bound, and what comes back past it is none.

use super::*;
use std::sync::mpsc::channel;
use std::time::Duration;

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(w, h, image::Rgba([7, 0, 0, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// The copy of a file of the type `mime`, by a stand-in child that takes a picture's file as its own answer and draws an SVG as
/// large as its ask allows; and the ask it got.
fn copy(mime: &str, file: Vec<u8>) -> (Ask, Option<(u32, u32, usize)>) {
    let ((wake, woken), (asked, asks)) = (channel(), channel());
    let (wake, asked) = (std::sync::Mutex::new(wake), std::sync::Mutex::new(asked));
    let draw: Draw = Arc::new(move |jobs: Vec<Job>, _: &_| {
        jobs.iter().map(|job| {
            asked.lock().unwrap().send(job.ask).unwrap();
            match job.ask {
                Ask::Fit { cap, .. } => Outcome::Drawn { w: cap, h: 1, rgba: vec![0; 4 * cap as usize] },
                _ => Outcome::Picture { w: 1, h: 1, png: job.svg.to_vec() },
            }
        }).collect()
    });
    let mut copies = SmallCopies::new(move || drop(wake.lock().unwrap().send(())), draw);
    assert!(copies.make(1, mime, file));
    woken.recv_timeout(Duration::from_secs(20)).expect("the child's answer");
    let (number, copy) = copies.ready().pop().expect("one copy");
    assert_eq!(number, 1);
    (asks.recv().unwrap(), copy.map(|copy| (copy.w, copy.h, copy.rgba.len())))
}

#[test]
fn a_small_copy_is_within_its_bound_whatever_the_file() {
    assert_eq!(copy("image/png", png(SIDE, 2)), (Ask::Picture { cap: SIDE }, Some((SIDE, 2, 4 * 2 * SIDE as usize))));
    assert_eq!(copy("image/svg+xml", b"<svg/>".to_vec()), (Ask::Fit { pane: (SIDE, SIDE), cap: SIDE }, Some((SIDE, 1, 4 * SIDE as usize))));
    assert_eq!(copy("image/jpeg", png(SIDE + 1, 1)).1, None, "an answer past the bound");
    assert_eq!(copy("image/png", b"no picture".to_vec()).1, None);
}
