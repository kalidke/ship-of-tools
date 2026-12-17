//! Fact 8: what a peer's writes meet in a stream the row has shut down.

use super::*;

/// How many one-kilobyte writes the peer is given after the row's last descriptor closed before the test calls the
/// stream still writable. A failure is immediate once the kernel has torn the connection down; the tries are slack.
const WRITE_TRIES: usize = 2000;
/// How long a write may block, so a kernel that holds writes cannot hang the job.
const WRITE_BOUND: Duration = Duration::from_secs(5);

/// Fact 8 — does a stream shut down but still open take a peer's writes and discard them with no error, and does a
/// write fail once the last descriptor has closed?
///
/// `rust/capsule/src/row/server.rs` ends a refused connection by shutting its stream down (`shutdown(Both)`), and the
/// peer reads end of stream. The row's fix (`ROW-CLOSE-LEFT-THE-STREAM-OPEN-AFTER-EOF`) closes the row's descriptors
/// before the connection's slot returns, because a client that wrote in the moment between the shut-down and the
/// close saw every write succeed on a macOS runner. The fix rests on two things read from the kernel's rule and not
/// measured: the writes of that moment are accepted and discarded, and a write fails once the last descriptor on the
/// row's end has closed. Both are asserted here, on a real accepted connection with the row's two descriptors (the
/// accepted handle and one clone), so that a change in either reports itself as this named red test.
#[test]
fn a_write_into_a_shut_down_stream_is_discarded_until_its_last_descriptor_closes() {
    let tmp = tempfile::Builder::new().prefix("sot-t").tempdir_in("/tmp").expect("a short, private run dir");
    let sock = tmp.path().join("s");
    let listener = UnixListener::bind(&sock).unwrap_or_else(|e| panic!("bind {}: {e}", sock.display()));
    let mut peer = UnixStream::connect(&sock).expect("the peer connects");
    let (accepted, _) = listener.accept().expect("the row's end is accepted");
    let clone = accepted.try_clone().expect("the row's second descriptor");
    peer.set_write_timeout(Some(WRITE_BOUND)).expect("a write bound");
    peer.set_read_timeout(Some(READ_TIMEOUT)).expect("a read bound");

    accepted.shutdown(std::net::Shutdown::Both).expect("the row shuts its end down");

    let mut byte = [0u8; 1];
    let read = peer.read(&mut byte);
    fact(&format!("after shutdown(Both) the peer's read returned {read:?}"));
    assert!(matches!(read, Ok(0)), "the peer must read end of stream after the shut-down, got {read:?}");

    let chunk = [0u8; 1024];
    let while_open: Vec<std::io::Result<()>> = (0..8).map(|_| peer.write_all(&chunk)).collect();
    fact(&format!("with the row's descriptors still open the peer's writes returned {while_open:?}"));
    assert!(
        while_open.iter().all(|r| r.is_ok()),
        "the peer's writes into a shut-down stream that is still open must be accepted and discarded, got {while_open:?}"
    );

    drop(accepted);
    drop(clone);

    let mut failed_after = None;
    for tries in 1..=WRITE_TRIES {
        if let Err(e) = peer.write_all(&chunk) {
            failed_after = Some((tries, e.kind()));
            break;
        }
    }
    fact(&format!("after the row's last descriptor closed the peer's write failed at (try, error) {failed_after:?}"));
    assert!(
        failed_after.is_some(),
        "a write must fail once the row's last descriptor has closed; {WRITE_TRIES} writes all returned Ok"
    );
}
