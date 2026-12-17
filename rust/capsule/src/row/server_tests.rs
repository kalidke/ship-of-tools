use super::*;
use std::sync::atomic::AtomicUsize;

/// A connection's reader that says one line that is no frame, so the row refuses the connection at its hello, and
/// records how many connections the row counted open at the moment the reader was dropped.
struct Probe {
    said: bool,
    run: Arc<RowRun>,
    open_at_drop: Arc<AtomicUsize>,
}

impl std::io::Read for Probe {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.said {
            return Ok(0);
        }
        self.said = true;
        let line = b"this is no frame\n";
        buf[..line.len()].copy_from_slice(line);
        Ok(line.len())
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.open_at_drop.store(self.run.open_connections(), Ordering::SeqCst);
    }
}

/// The connection's slot returns only after its reader's half is closed: whoever sees the slot back (a test waiting
/// for the row to have let go of a peer, the ninth dial) finds the stream closed on every side, not shut down and
/// still open.
#[test]
fn a_connections_reader_is_closed_before_its_slot_returns() {
    let run = RowRun::new("r", "ready");
    let (id, rx, slot) = run.open(Arc::new(|| {})).expect("a slot");
    let open_at_drop = Arc::new(AtomicUsize::new(usize::MAX));
    let probe = Probe { said: false, run: Arc::clone(&run), open_at_drop: Arc::clone(&open_at_drop) };
    serve_io(BufReader::new(probe), std::io::sink(), || {}, || {}, id, rx, slot, &run);
    assert_eq!(open_at_drop.load(Ordering::SeqCst), 1, "the reader was dropped after the slot returned");
    assert_eq!(run.open_connections(), 0);
}
