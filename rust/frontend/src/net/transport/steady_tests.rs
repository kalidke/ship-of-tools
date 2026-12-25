//! Tests of the steady loop over small in-memory streams: both directions progress together.

use super::*;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, DuplexStream, ReadHalf, WriteHalf};
use tokio::sync::mpsc::UnboundedSender;

struct Quiet;
impl Redraw for Quiet {
    fn request_redraw(&self) {}
}

/// The daemon's end of a steady connection, the window's requests going in and its events coming out. The loop runs
/// as production runs it: a `PendingGuard` and a session over the near end of a duplex stream of the given capacity.
struct Rig {
    out_tx: Option<UnboundedSender<OutgoingReq>>,
    events: std::sync::mpsc::Receiver<(HostKey, IncomingEvt)>,
    far_rd: tokio::io::BufReader<ReadHalf<DuplexStream>>,
    far_wr: WriteHalf<DuplexStream>,
    task: tokio::task::JoinHandle<Result<()>>,
    _env: crate::net::state::test_env::EnvGuard,
}

fn rig(capacity: usize, ping_every: Duration, first_id: u64) -> Rig {
    rig_taking(capacity, ping_every, first_id, (false, true))
}

/// `rig` whose connection's hello said whether the daemon reads a drawing (and with it, one on a page).
fn rig_taking(capacity: usize, ping_every: Duration, first_id: u64, (takes_drawing, posts_plain_text): (bool, bool)) -> Rig {
    rig_saying(capacity, ping_every, first_id, (takes_drawing, takes_drawing, posts_plain_text, false, false))
}

/// `rig` whose connection's hello said each of: the daemon reads a drawing, draws one on a page, posts plain text, serves
/// a page's words, takes a page's selected words.
fn rig_saying(
    capacity: usize, ping_every: Duration, first_id: u64,
    flags: (bool, bool, bool, bool, bool),
) -> Rig {
    rig_hearing(capacity, ping_every, first_id, flags, false)
}

/// `rig_saying` whose hello also said whether the daemon reads a report of what the window shows.
fn rig_hearing(
    capacity: usize, ping_every: Duration, first_id: u64,
    (takes_drawing, draws_pages, posts_plain_text, serves_page_words, takes_page_words): (bool, bool, bool, bool, bool),
    takes_shown: bool,
) -> Rig {
    let env = crate::net::state::test_env::set_test_env();
    let (near, far) = tokio::io::duplex(capacity);
    let (events_tx, events) = std::sync::mpsc::channel();
    let (out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
    let task = tokio::spawn(async move {
        let host: HostKey = "steady-test".to_string();
        let mut pending = PendingGuard { map: HashMap::new(), evt_tx: &events_tx, host: host.clone() };
        let mut session = SessionState {
            host: host.clone(),
            memory: crate::net::state::SessionMemory::fresh(),
            gate: StateSaveGate::new(),
            takes_drawing,
            draws_pages,
            posts_plain_text,
            serves_page_words,
            takes_page_words,
            takes_shown,
            counted: false,
        };
        let (rx, tx) = tokio::io::split(near);
        steady::steady_loop(
            codec::buffered(rx),
            tx,
            first_id,
            &mut pending,
            &mut session,
            host,
            &events_tx,
            &mut Outbox::new(out_rx),
            &Quiet,
            ping_every,
        )
        .await
    });
    let (far_rd, far_wr) = tokio::io::split(far);
    Rig { out_tx: Some(out_tx), events, far_rd: codec::buffered(far_rd), far_wr, task, _env: env }
}

const NEVER: Duration = Duration::from_secs(3600);
const WAIT: Duration = Duration::from_secs(10);

fn upload(offset: u64, kib: usize, eof: bool) -> OutgoingReq {
    OutgoingReq::FileUpload {
        dir: "/d".into(),
        name: "f".into(),
        offset,
        total: 1,
        eof,
        bytes: vec![7; kib * 1024],
    }
}

fn event_frame(n: usize) -> Frame {
    Frame::evt("test.event", serde_json::json!({ "n": n, "pad": "x".repeat(300) }))
}

/// Count events of the two kinds the tests wait for, until `want` are in or the wait ends.
async fn collect(rig: &Rig, want_events: usize, want_acks: usize) -> (usize, usize) {
    let (mut events, mut acks) = (0, 0);
    let t0 = std::time::Instant::now();
    while (events < want_events || acks < want_acks) && t0.elapsed() < WAIT {
        while let Ok((_, evt)) = rig.events.try_recv() {
            match evt {
                IncomingEvt::Event { .. } => events += 1,
                IncomingEvt::FileUploadAck { .. } => acks += 1,
                _ => {}
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    (events, acks)
}

/// The peer sends a multi-frame download first and does not read the upload until it has finished sending; both
/// transfers and the matching ack still complete on a stream far smaller than either.
#[tokio::test]
async fn upload_and_download_progress_on_a_small_duplex() {
    let mut rig = rig(128, NEVER, 1);
    rig.out_tx.as_ref().unwrap().send(upload(0, 4, true)).unwrap();
    for n in 0..8 {
        let bytes = frame_bytes(&event_frame(n));
        let write = rig.far_wr.write_all(&bytes);
        tokio::time::timeout(WAIT, write).await.expect("the daemon's download must drain into the reader").unwrap();
    }
    let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd))
        .await
        .expect("the upload must reach the daemon")
        .unwrap();
    assert_eq!(req.op, op::FILE_UPLOAD);
    let ack = serde_json::json!({ "offset": 0, "done": true, "final_name": "f" });
    put(&mut rig.far_wr, &&Frame::res(req.id, op::FILE_UPLOAD, ack)).await;
    assert_eq!(collect(&rig, 8, 1).await, (8, 1), "every download frame and the upload's ack");
}

/// Write one frame to the loop, failing the test when the loop does not take it within the wait.
async fn put(wr: &mut WriteHalf<DuplexStream>, frame: &Frame) {
    let bytes = frame_bytes(frame);
    tokio::time::timeout(WAIT, wr.write_all(&bytes)).await.expect("the loop must keep reading").unwrap();
}

fn frame_bytes(frame: &Frame) -> Vec<u8> {
    let mut out = serde_json::to_vec(frame).unwrap();
    out.push(b'\n');
    out
}

/// A ping that cannot be written yet holds nothing else up: the daemon's events arrive while it is not reading, and
/// the ping then arrives whole. On a paused clock, so the daemon's first bytes come inside three ping intervals.
#[tokio::test(start_paused = true)]
async fn ping_write_does_not_block_reads() {
    let mut rig = rig(16, Duration::from_millis(20), 1);
    // Let the first ping come due; with the daemon not reading, it cannot be written whole.
    tokio::time::sleep(Duration::from_millis(30)).await;
    for n in 0..3 {
        put(&mut rig.far_wr, &&event_frame(n)).await;
    }
    assert_eq!(collect(&rig, 3, 0).await.0, 3, "events must arrive while the ping write is blocked");
    let (ping, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.unwrap().unwrap();
    assert_eq!(ping.op, op::PING);
    // The ping never overtook bytes: a request queued behind it arrives whole and in order.
    rig.out_tx.as_ref().unwrap().send(OutgoingReq::FePresence).unwrap();
    let mut ops = Vec::new();
    while ops.last().map(String::as_str) != Some(op::FE_PRESENCE) {
        let (f, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.unwrap().unwrap();
        ops.push(f.op);
    }
    assert!(ops.iter().all(|o| o == op::PING || o == op::FE_PRESENCE), "{ops:?}");
}

/// Sustained reads and writes on a stream of seven bytes: a continuously ready reader does not starve the writer,
/// every frame arrives whole, and requests keep their order and ids.
#[tokio::test]
async fn sustained_traffic_in_both_directions_keeps_frames_whole_and_ordered() {
    let mut rig = rig(7, NEVER, 10);
    for _ in 0..20 {
        rig.out_tx.as_ref().unwrap().send(OutgoingReq::FePresence).unwrap();
    }
    let feed = async {
        for n in 0..40 {
            put(&mut rig.far_wr, &&event_frame(n)).await;
        }
    };
    let read = async {
        let mut ids = Vec::new();
        for _ in 0..20 {
            let (f, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("a request").unwrap();
            assert_eq!(f.op, op::FE_PRESENCE);
            ids.push(f.id);
        }
        ids
    };
    let ((), ids) = tokio::join!(feed, read);
    assert_eq!(ids, (10..30).collect::<Vec<_>>());
    assert_eq!(collect(&rig, 40, 0).await.0, 40);
}

/// A reply that arrives while its request is still being written finds its pending entry: the entry is registered
/// before the first network byte.
#[tokio::test]
async fn a_response_before_the_request_is_fully_written_is_still_correlated() {
    let mut rig = rig(32, NEVER, 7);
    rig.out_tx.as_ref().unwrap().send(upload(0, 2, true)).unwrap();
    let ack = serde_json::json!({ "offset": 0, "done": true, "final_name": "f" });
    put(&mut rig.far_wr, &&Frame::res(7, op::FILE_UPLOAD, ack)).await;
    assert_eq!(collect(&rig, 0, 1).await.1, 1, "the ack of a request the daemon has not finished reading");
}

/// A request whose encoding fails after it recorded a FigureGet still gets its one failure, and the loop ends with
/// the encoding error.
#[tokio::test]
async fn an_encoding_failure_still_reports_a_recorded_figure_once() {
    let rig = rig(1024, NEVER, 1);
    let huge = "x".repeat(sot_protocol::codec::MAX_ENVELOPE_BYTES + 10);
    rig.out_tx
        .as_ref()
        .unwrap()
        .send(OutgoingReq::FigureGet { url: "fig://one".into(), node_id: huge, workspace_id: None })
        .unwrap();
    let result = tokio::time::timeout(WAIT, rig.task).await.expect("the loop must end").unwrap();
    assert!(result.is_err());
    let failed = std::iter::from_fn(|| rig.events.try_recv().ok())
        .filter(|(_, e)| matches!(e, IncomingEvt::FigureGetFailed { url } if url == "fig://one"))
        .count();
    assert_eq!(failed, 1);
}

/// A disconnect during a blocked write ends the loop, and a FigureGet in flight is reported once.
#[tokio::test]
async fn a_disconnect_during_a_write_ends_the_loop_and_flushes_the_figure() {
    let rig = rig(16, NEVER, 1);
    let tx = rig.out_tx.as_ref().unwrap();
    tx.send(OutgoingReq::FigureGet { url: "fig://two".into(), node_id: "n".into(), workspace_id: None }).unwrap();
    tx.send(upload(0, 2, true)).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    drop((rig.far_rd, rig.far_wr));
    let result = tokio::time::timeout(WAIT, rig.task).await.expect("the loop must end").unwrap();
    assert!(result.is_err());
    let failed = std::iter::from_fn(|| rig.events.try_recv().ok())
        .filter(|(_, e)| matches!(e, IncomingEvt::FigureGetFailed { url } if url == "fig://two"))
        .count();
    assert_eq!(failed, 1);
}

/// Closing the outgoing side mid-write finishes the frame being written and keeps reading until the daemon closes.
#[tokio::test]
async fn closing_the_outgoing_side_finishes_the_write_and_drains_reads() {
    let mut rig = rig(32, NEVER, 1);
    rig.out_tx.as_ref().unwrap().send(upload(0, 2, true)).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    rig.out_tx = None;
    put(&mut rig.far_wr, &&event_frame(1)).await;
    let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("the whole frame").unwrap();
    assert_eq!(req.op, op::FILE_UPLOAD);
    put(&mut rig.far_wr, &&event_frame(2)).await;
    assert_eq!(collect(&rig, 2, 0).await.0, 2, "reads continue after the outgoing side closed");
    drop((rig.far_rd, rig.far_wr));
    let result = tokio::time::timeout(WAIT, rig.task).await.expect("the drain ends at disconnect").unwrap();
    assert!(result.is_err());
}

/// Cancelling the connection task in the middle of a write drops the pending guard once.
#[tokio::test]
async fn cancelling_during_a_write_flushes_the_figure_once() {
    let rig = rig(16, NEVER, 1);
    let tx = rig.out_tx.as_ref().unwrap();
    tx.send(OutgoingReq::FigureGet { url: "fig://three".into(), node_id: "n".into(), workspace_id: None }).unwrap();
    tx.send(upload(0, 2, true)).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    rig.task.abort();
    let _ = rig.task.await;
    let failed = std::iter::from_fn(|| rig.events.try_recv().ok())
        .filter(|(_, e)| matches!(e, IncomingEvt::FigureGetFailed { url } if url == "fig://three"))
        .count();
    assert_eq!(failed, 1);
}

/// The window's half of the daemon's 90 s rule, on a paused clock at the real 30 s ping interval: a daemon that sends
/// nothing ends the loop after three intervals, naming the silence; one that answers each ping keeps the connection;
/// and one whose reply is still arriving keeps it while its bytes come, then ends three intervals after the last.
/// Each row's rig is dropped before the next is built, since a rig holds the state folder's test lock.
#[tokio::test(start_paused = true)]
async fn a_daemon_silent_for_three_ping_intervals_ends_the_connection() {
    const PING: Duration = Duration::from_secs(30);
    let (silence, late) = (PING * 3, Duration::from_secs(1));
    {
        let started = tokio::time::Instant::now();
        let silent = rig(1024, PING, 1);
        let ended = tokio::time::timeout(PING * 10, silent.task)
            .await
            .expect("silent: still connected");
        assert_eq!(
            format!("{:#}", ended.unwrap().unwrap_err()),
            "nothing from the daemon in 90s"
        );
        let at = started.elapsed();
        assert!(
            at >= silence && at < silence + late,
            "silent: ended after {at:?}"
        );
        println!("steady-silence: silent daemon -> ended after {at:?}");
    }
    {
        let answering = rig(1024, PING, 1);
        let (mut rd, mut wr) = (answering.far_rd, answering.far_wr);
        let pinged = tokio::spawn(async move {
            let mut answered = 0u32;
            while let Ok((frame, _)) = codec::read_frame(&mut rd).await {
                if frame.op == op::PING {
                    put(
                        &mut wr,
                        &Frame::res(frame.id, op::PING, serde_json::json!({})),
                    )
                    .await;
                    answered += 1;
                }
            }
            answered
        });
        tokio::time::sleep(PING * 20).await;
        assert!(
            !answering.task.is_finished(),
            "answering: the loop ended though every ping was answered"
        );
        answering.task.abort();
        // The far end's reads end when the aborted loop drops its writer; the test waits for that within its own bound.
        let answered = tokio::time::timeout(Duration::from_secs(5), pinged)
            .await
            .expect("answering: the far end had not seen the connection end 5 s after the loop's abort")
            .unwrap();
        println!(
            "steady-silence: answering daemon -> connected after {:?}, {answered} pings answered",
            PING * 20
        );
    }
    {
        let mut trickling = rig(1024, PING, 1);
        let blob = 10u32;
        let reply = Frame::evt(
            "test.trickle",
            serde_json::json!({ "blob": { "len": blob, "mime": "x" } }),
        );
        put(&mut trickling.far_wr, &reply).await;
        for _ in 0..blob {
            tokio::time::sleep(PING * 2).await;
            assert!(
                !trickling.task.is_finished(),
                "trickling: the loop ended while the reply was arriving"
            );
            trickling.far_wr.write_all(b"x").await.unwrap();
        }
        let last = tokio::time::Instant::now();
        let ended = tokio::time::timeout(PING * 10, trickling.task)
            .await
            .expect("trickling: still connected");
        assert_eq!(
            format!("{:#}", ended.unwrap().unwrap_err()),
            "nothing from the daemon in 90s"
        );
        let at = last.elapsed();
        assert!(
            at >= silence && at < silence + late,
            "trickling: ended {at:?} after the last byte"
        );
        let lasted = PING * 2 * blob;
        println!("steady-silence: trickling daemon -> connected for {lasted:?}, ended {at:?} after its last byte");
    }
}

/// A reader whose one frame becomes readable at `after` from its first poll, on the Tokio clock, and that is silent
/// after it.
struct ReadyAt {
    bytes: Vec<u8>,
    after: Duration,
    at: Option<std::pin::Pin<Box<tokio::time::Sleep>>>,
    sent: bool,
}

impl AsyncRead for ReadyAt {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let this = &mut *self;
        if this.sent {
            return std::task::Poll::Pending;
        }
        let after = this.after;
        let at = this.at.get_or_insert_with(|| Box::pin(tokio::time::sleep(after)));
        std::task::ready!(std::future::Future::poll(at.as_mut(), cx));
        buf.put_slice(&this.bytes);
        this.sent = true;
        std::task::Poll::Ready(Ok(()))
    }
}

/// A frame that becomes readable on the very timer turn the silence deadline passes is read, not cut: the loop polls
/// its read before the deadline. Each of 64 runs starts a loop whose reader turns ready at three ping intervals, so
/// the read and the deadline are ready in one poll; a select that picked among them at random would cut some.
#[tokio::test(start_paused = true)]
async fn a_frame_ready_as_the_silence_deadline_passes_is_read_not_cut() {
    const PING: Duration = Duration::from_secs(30);
    let mut cut = 0;
    for run in 0..64 {
        let _env = crate::net::state::test_env::set_test_env();
        let (events_tx, events) = std::sync::mpsc::channel();
        let (_out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
        let reader = ReadyAt { bytes: frame_bytes(&event_frame(run)), after: PING * 3, at: None, sent: false };
        let task = tokio::spawn(async move {
            let host: HostKey = "steady-test".to_string();
            let mut pending = PendingGuard { map: HashMap::new(), evt_tx: &events_tx, host: host.clone() };
            let mut session = SessionState {
                host: host.clone(),
                memory: crate::net::state::SessionMemory::fresh(),
                gate: StateSaveGate::new(),
                takes_drawing: false,
                draws_pages: false,
                posts_plain_text: false,
                serves_page_words: false,
                takes_page_words: false,
                takes_shown: false,
                counted: false,
            };
            steady::steady_loop(
                codec::buffered(reader),
                tokio::io::sink(),
                1,
                &mut pending,
                &mut session,
                host,
                &events_tx,
                &mut Outbox::new(out_rx),
                &Quiet,
                PING,
            )
            .await
        });
        tokio::time::sleep(PING * 3 + Duration::from_secs(1)).await;
        if task.is_finished() {
            let ended = task.await.unwrap().unwrap_err();
            assert_eq!(format!("{ended:#}"), "nothing from the daemon in 90s");
            cut += 1;
        } else {
            let read = events.try_iter().filter(|(_, e)| matches!(e, IncomingEvt::Event { .. })).count();
            assert_eq!(read, 1, "run {run}: the loop is still connected but did not deliver the frame");
            task.abort();
        }
    }
    println!("steady-silence: a frame ready as the deadline passes -> {} of 64 read, {cut} cut", 64 - cut);
    assert_eq!(cut, 0, "the silence deadline won over a frame that was ready");
}

/// A daemon that keeps the reader busy does not hold the window's requests: one queued during an endless flood of
/// events still reaches the daemon. On two worker threads, with the window's events drained on their own thread, as
/// the window runs its transport (a one-thread runtime lets the reader empty the pipe before each write).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_goes_out_while_the_daemon_floods_the_reader() {
    let mut rig = rig(4 << 20, NEVER, 1);
    let events = std::mem::replace(&mut rig.events, std::sync::mpsc::channel().1);
    let read = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let counted = read.clone();
    std::thread::spawn(move || {
        while events.recv().is_ok() {
            counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    });
    let mut far_wr = rig.far_wr;
    let flood = tokio::spawn(async move {
        let bytes = frame_bytes(&event_frame(1));
        while far_wr.write_all(&bytes).await.is_ok() {}
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let sent = std::time::Instant::now();
    rig.out_tx.as_ref().unwrap().send(OutgoingReq::FePresence).unwrap();
    let got = tokio::time::timeout(Duration::from_secs(10), codec::read_frame(&mut rig.far_rd)).await;
    let n = read.load(std::sync::atomic::Ordering::Relaxed);
    match got {
        Ok(Ok((req, _))) => println!("steady-flood: request {} out after {:?}; {n} events read", req.op, sent.elapsed()),
        _ => panic!("steady-flood: no request out within 10s; {n} events read"),
    }
    flood.abort();
}

/// After the outgoing side closed, the reads still end at the silence bound: a daemon that then sends nothing ends the
/// drain, naming the silence, three ping intervals after its last byte.
#[tokio::test(start_paused = true)]
async fn a_silent_daemon_ends_the_drain_after_the_outgoing_side_closed() {
    const PING: Duration = Duration::from_secs(30);
    let mut rig = rig(1024, PING, 1);
    rig.out_tx = None;
    let closed = tokio::time::Instant::now();
    let ended = tokio::time::timeout(PING * 10, rig.task).await.expect("drain: still connected");
    assert_eq!(format!("{:#}", ended.unwrap().unwrap_err()), "nothing from the daemon in 90s");
    let at = closed.elapsed();
    assert!(at >= PING * 3 && at < PING * 3 + Duration::from_secs(1), "drain: ended after {at:?}");
    println!("steady-silence: silent daemon after the outgoing side closed -> ended after {at:?}");
}

/// A drawing goes only to a connection whose hello said the daemon reads one; on any other it is answered unsupported
/// and never written, while a clear and a text selection still go. The daemon would read a drawing as a clear.
#[tokio::test]
async fn a_drawing_is_written_only_on_a_connection_whose_hello_took_one() {
    let sel = |v: serde_json::Value| -> OutgoingReq { OutgoingReq::SelectionSet { req: serde_json::from_value(v).unwrap() } };
    let drawing = || sel(serde_json::json!({ "workspace_id": "w", "selection": null, "drawing": { "base": "canvas", "strokes": [[[1, 2]]] } }));
    let clear = || sel(serde_json::json!({ "workspace_id": "w", "selection": null }));
    for takes in [false, true] {
        let mut rig = rig_taking(1 << 16, NEVER, 1, (takes, true));
        rig.out_tx.as_ref().unwrap().send(drawing()).unwrap();
        rig.out_tx.as_ref().unwrap().send(clear()).unwrap();
        let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("a request reaches the daemon").unwrap();
        assert_eq!(req.payload.get("drawing").is_some(), takes, "takes={takes}: the first frame written is {}", req.payload);
        let mut unsupported = false;
        for _ in 0..if takes { 1 } else { 1000 } {
            unsupported = rig.events.try_iter().any(|(_, e)| matches!(e, IncomingEvt::Selection { reply: SelectionReply::Unsupported, .. }));
            if unsupported {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(unsupported, !takes, "takes={takes}: the unsupported answer");
    }
}

/// A drawing on a page goes only to a connection whose hello said the daemon draws pages; a daemon that reads drawings
/// and said nothing of pages is answered for here and never written to (it would read the page's file as the figure),
/// while a picture's drawing still goes to it.
#[tokio::test]
async fn a_page_drawing_is_written_only_on_a_connection_whose_hello_draws_pages() {
    let sel = |v: serde_json::Value| -> OutgoingReq { OutgoingReq::SelectionSet { req: serde_json::from_value(v).unwrap() } };
    let on = |base: serde_json::Value| sel(serde_json::json!({ "workspace_id": "w", "selection": null, "drawing": { "base": base, "strokes": [[[1, 2]]] } }));
    for pages in [false, true] {
        let mut rig = rig_saying(1 << 16, NEVER, 1, (true, pages, true, false, false));
        rig.out_tx.as_ref().unwrap().send(on(serde_json::json!({ "figure": { "node_id": "files:doc.pdf", "page": 2 } }))).unwrap();
        rig.out_tx.as_ref().unwrap().send(on(serde_json::json!({ "figure": { "node_id": "files:a.png" } }))).unwrap();
        let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("a request reaches the daemon").unwrap();
        let written = req.payload["drawing"]["base"]["figure"]["node_id"].as_str().unwrap().to_string();
        assert_eq!(written, if pages { "files:doc.pdf" } else { "files:a.png" }, "pages={pages}: the first frame written");
        let unsupported = rig.events.try_iter().any(|(_, e)| matches!(e, IncomingEvt::Selection { reply: SelectionReply::Unsupported, .. }));
        assert_eq!(unsupported, !pages, "pages={pages}: the unsupported answer");
    }
}

/// A post goes only to a connection whose hello said the daemon's door posts plain text; on any other it is answered
/// `PostNotSent` and never written (the daemon would send `<!channel>` as a ping), and the request behind it still goes.
#[tokio::test]
async fn a_post_is_written_only_on_a_connection_whose_hello_posts_plain_text() {
    let post = || OutgoingReq::ChatPost {
        req: serde_json::from_value(serde_json::json!({ "target": { "row": "r", "workspace": "T1", "channel": "C1" }, "kind": "person", "name": "n", "text": "<!channel>" })).unwrap(),
    };
    for plain in [false, true] {
        let mut rig = rig_taking(1 << 16, NEVER, 1, (false, plain));
        rig.out_tx.as_ref().unwrap().send(post()).unwrap();
        rig.out_tx.as_ref().unwrap().send(OutgoingReq::ChatResolve { row: "r".into() }).unwrap();
        let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("a request reaches the daemon").unwrap();
        assert_eq!(req.op == op::CHAT_POST, plain, "plain={plain}: the first frame written is {}", req.op);
        // The refusal is sent before the request behind it is taken, so it is already here when that request is read.
        let refused = rig.events.try_iter().any(|(_, e)| matches!(e, IncomingEvt::Chat(ChatEvt::PostNotSent { .. })));
        assert_eq!(refused, !plain, "plain={plain}: the not-sent answer");
    }
}

/// A words request goes only to a connection whose hello said the daemon serves them; on any other it is answered
/// `Unsupported` and never written (an older daemon would answer with the page's picture), and the request behind it
/// still goes.
#[tokio::test]
async fn a_words_request_is_written_only_on_a_connection_whose_hello_said_the_daemon_serves_them() {
    let words = || OutgoingReq::PageWords { node_id: "files:a.pdf".into(), workspace_id: None, page: 2, serial: 7 };
    for serves in [false, true] {
        let mut rig = rig_saying(1 << 16, NEVER, 1, (false, false, true, serves, false));
        rig.out_tx.as_ref().unwrap().send(words()).unwrap();
        rig.out_tx.as_ref().unwrap().send(OutgoingReq::ChatResolve { row: "r".into() }).unwrap();
        let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("a request reaches the daemon").unwrap();
        assert_eq!(req.op == op::PREVIEW_GET, serves, "serves={serves}: the first frame written is {}", req.op);
        assert_eq!(req.payload.get("words").is_some(), serves, "serves={serves}: {}", req.payload);
        // The answer is sent before the request behind it is taken, so it is already here when that request is read.
        let unsupported = rig.events.try_iter().any(|(_, e)| matches!(e, IncomingEvt::PageWords { reply: PageWordsReply::Unsupported, page: 2, .. }));
        assert_eq!(unsupported, !serves, "serves={serves}: the unsupported answer");
    }
}


/// A page's selected words go only to a connection whose hello said the daemon takes them; on any other, one that serves
/// a page's words and reads drawings on pages included, they are answered `Unsupported` and never written (an older
/// daemon would read the request as a clear and answer shared), and the clear behind them still goes.
#[tokio::test]
async fn a_words_selection_is_sent_only_where_the_hello_said() {
    let sel = |v: serde_json::Value| -> OutgoingReq { OutgoingReq::SelectionSet { req: serde_json::from_value(v).unwrap() } };
    let words = serde_json::json!({ "node_id": "files:doc.pdf", "page": 2, "first": 0, "last": 1, "len": 10, "digest": 7 });
    for takes in [false, true] {
        let mut rig = rig_saying(1 << 16, NEVER, 1, (true, true, true, true, takes));
        rig.out_tx.as_ref().unwrap().send(sel(serde_json::json!({ "workspace_id": "w", "selection": null, "words": words }))).unwrap();
        rig.out_tx.as_ref().unwrap().send(sel(serde_json::json!({ "workspace_id": "w", "selection": null }))).unwrap();
        let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("a request reaches the daemon").unwrap();
        assert_eq!(req.op, op::SELECTION_SET);
        assert_eq!(req.payload.get("words"), takes.then_some(&words), "takes={takes}: the first frame written is {}", req.payload);
        // The answer is sent before the request behind it is taken, so it is already here when that request is read.
        let unsupported = rig.events.try_iter().any(|(_, e)| matches!(e, IncomingEvt::Selection { reply: SelectionReply::Unsupported, ref req } if req.words.is_some()));
        assert_eq!(unsupported, !takes, "takes={takes}: the unsupported answer");
    }
}

/// What the window shows goes only to a connection whose hello said the daemon reads it; on any other it is never
/// written and no event or answer follows (an older daemon would log an unknown op for each), and the request behind
/// it still goes.
#[tokio::test]
async fn a_shown_report_reaches_only_a_daemon_that_takes_it() {
    let report = || OutgoingReq::FeShown(serde_json::from_value(serde_json::json!({ "row": { "workspace_id": "r", "covered": false, "preview": { "kind": "empty" } } })).unwrap());
    for takes in [false, true] {
        let mut rig = rig_hearing(1 << 16, NEVER, 1, (false, false, true, false, false), takes);
        rig.out_tx.as_ref().unwrap().send(report()).unwrap();
        rig.out_tx.as_ref().unwrap().send(OutgoingReq::ChatResolve { row: "r".into() }).unwrap();
        let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("a request reaches the daemon").unwrap();
        assert_eq!(req.op == op::FE_SHOWN, takes, "takes={takes}: the first frame written is {}", req.op);
        assert_eq!(rig.events.try_iter().count(), 0, "takes={takes}: no event follows a report");
    }
}

/// A seen goes only to a connection that has been sent a `chat.counts`; on any other it is never written and no event
/// follows (an older daemon would answer it as an unknown op), and the request behind it still goes.
#[tokio::test]
async fn a_seen_goes_only_to_a_daemon_that_counts() {
    let seen = || OutgoingReq::ChatSeen {
        req: serde_json::from_value(serde_json::json!({ "target": { "row": "r", "workspace": "T1", "channel": "C1" }, "ts": "1700000000.000100" })).unwrap(),
    };
    for counts in [false, true] {
        let mut rig = rig(1 << 16, NEVER, 1);
        if counts {
            put(&mut rig.far_wr, &Frame::evt(op::CHAT_COUNTS, serde_json::json!({ "channels": [] }))).await;
            let t0 = std::time::Instant::now();
            let told = loop {
                match rig.events.try_recv() {
                    Ok((_, told)) => break told,
                    Err(_) if t0.elapsed() < WAIT => tokio::time::sleep(Duration::from_millis(5)).await,
                    Err(_) => panic!("the counts did not reach the window"),
                }
            };
            assert!(matches!(told, IncomingEvt::ChatCounts(_)), "{told:?}");
        }
        rig.out_tx.as_ref().unwrap().send(seen()).unwrap();
        rig.out_tx.as_ref().unwrap().send(OutgoingReq::ChatResolve { row: "r".into() }).unwrap();
        let (req, _) = tokio::time::timeout(WAIT, codec::read_frame(&mut rig.far_rd)).await.expect("a request reaches the daemon").unwrap();
        assert_eq!(req.op == op::CHAT_SEEN, counts, "counts={counts}: the first frame written is {}", req.op);
        if counts {
            assert_eq!(req.payload, serde_json::json!({ "target": { "row": "r", "workspace": "T1", "channel": "C1" }, "ts": "1700000000.000100" }));
        }
        assert_eq!(rig.events.try_iter().count(), 0, "counts={counts}: no event follows a seen");
    }
}
