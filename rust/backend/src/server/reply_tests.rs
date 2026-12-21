use super::*;

/// A pooled job that waits `OFFLOOP_QUEUE_TIMEOUT` for a permit is answered with the timeout and its handler never
/// runs. Virtual time: the semaphore has no permit and nothing releases one.
#[tokio::test(start_paused = true)]
async fn a_pooled_job_that_waits_ten_seconds_for_a_permit_is_answered_and_never_runs() {
    let (out_tx, mut out_rx) = mpsc::channel(4);
    let mut jobs: JoinSet<()> = JoinSet::new();
    let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let handler_ran = ran.clone();
    spawn_job(&mut jobs, Some(Arc::new(Semaphore::new(0))), out_tx, 9, "probe.op".to_string(), async move {
        handler_ran.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(Vec::new())
    });
    let started = tokio::time::Instant::now();
    let reply = out_rx.recv().await.expect("a job that waited for a permit sent no reply");
    assert_eq!(reply.0.id, 9);
    assert!(
        reply.0.payload["error"].as_str().is_some_and(|e| e.contains("probe.op timed out after") && e.contains("off-loop queue saturated")),
        "{}",
        reply.0.payload
    );
    assert!(started.elapsed() >= OFFLOOP_QUEUE_TIMEOUT, "answered before the bound: {:?}", started.elapsed());
    while jobs.join_next().await.is_some() {}
    assert!(!ran.load(std::sync::atomic::Ordering::SeqCst), "the handler ran without a permit");
}

/// An ordered job that waits `OFFLOOP_QUEUE_TIMEOUT` for the one read before it is answered with the timeout and never
/// runs, and the next ordered job still starts only once that earlier one has ended. Virtual time: the first job runs
/// until the test lets it end.
#[tokio::test(start_paused = true)]
async fn an_ordered_job_that_waits_ten_seconds_is_answered_and_never_runs_and_the_order_holds() {
    let (out_tx, mut out_rx) = mpsc::channel(4);
    let mut jobs = Jobs::default();
    let ran = Arc::new(std::sync::Mutex::new(Vec::new()));
    let job = |n: u64, wait: Option<tokio::sync::oneshot::Receiver<()>>| {
        let ran = ran.clone();
        async move {
            if let Some(wait) = wait {
                let _ = wait.await;
            }
            ran.lock().unwrap().push(n);
            Ok(Vec::new())
        }
    };
    let (end_first, first_ends) = tokio::sync::oneshot::channel();
    jobs.spawn_ordered("probe".to_string(), out_tx.clone(), 1, "probe.op".to_string(), job(1, Some(first_ends)));
    jobs.spawn_ordered("probe".to_string(), out_tx.clone(), 2, "probe.op".to_string(), job(2, None));
    let started = tokio::time::Instant::now();
    let reply = tokio::time::timeout(OFFLOOP_QUEUE_TIMEOUT * 6, out_rx.recv()).await.expect("answered within the bound").unwrap();
    assert_eq!(reply.0.id, 2);
    assert!(reply.0.payload["error"].as_str().is_some_and(|e| e.contains("probe.op timed out after")), "{}", reply.0.payload);
    assert!(started.elapsed() >= OFFLOOP_QUEUE_TIMEOUT, "answered before the bound: {:?}", started.elapsed());

    jobs.spawn_ordered("probe".to_string(), out_tx, 3, "probe.op".to_string(), job(3, None));
    tokio::time::advance(std::time::Duration::from_secs(1)).await;
    assert!(ran.lock().unwrap().is_empty(), "the third ran before the first ended");
    end_first.send(()).unwrap();
    while jobs.join_next().await.is_some() {}
    assert_eq!(*ran.lock().unwrap(), [1, 3], "the second never ran, and the third ran after the first");
}
