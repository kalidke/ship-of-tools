//! Tests of what a folder that does not answer holds.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;

/// Calls that do not return hold two threads however many are asked for, each ask is refused in words at its bound, and once
/// they return the next is answered.
#[tokio::test]
async fn calls_that_do_not_return_hold_two_threads_however_often_they_are_asked_for() {
    let calls = Calls::default();
    let began = Arc::new(AtomicUsize::new(0));
    let (folder, stuck) = channel::<()>();
    let stuck = Arc::new(std::sync::Mutex::new(stuck));
    for _round in 0..3 {
        let asks = (0..8).map(|_| {
            let (began, stuck) = (began.clone(), stuck.clone());
            calls.answer(Duration::from_millis(50), move || {
                began.fetch_add(1, Ordering::SeqCst);
                // Until the folder answers, which is when its sender goes.
                let _ = stuck.lock().unwrap_or_else(|e| e.into_inner()).recv();
            })
        });
        for answer in futures_util::future::join_all(asks).await {
            assert_eq!(answer, Err(("no_answer".into(), "the session's folder did not answer within 0 s".into())));
        }
    }
    assert_eq!(began.load(Ordering::SeqCst), 2);
    drop(folder);
    assert_eq!(calls.answer(LOOK, || 7).await, Ok(7));
}
