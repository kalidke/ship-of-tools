//! The platform subsystem: one answer per machine fact and one primitive per OS mechanism, the local connection and
//! the log masking among them (`CLAUDE.md` is its contract). It depends on nothing of ours; every other crate names its items by path (`sot_platform::host::...`),
//! and nothing re-exports them.

pub mod hold;
pub mod host;
pub mod identity;
pub mod secret;
pub mod transport;
#[cfg(all(unix, feature = "native-barrier"))]
pub mod test_barrier;
#[cfg(feature = "test-support")]
pub mod test_copy;
#[cfg(feature = "test-support")]
pub mod test_exec;
#[cfg(all(unix, feature = "test-support"))]
pub mod test_foreign;
#[cfg(all(debug_assertions, feature = "test-support"))]
pub mod test_hold;
#[cfg(feature = "test-support")]
pub mod test_isolated;
#[cfg(feature = "test-support")]
pub mod test_log;
#[cfg(feature = "test-support")]
pub mod test_scan;
#[cfg(feature = "test-support")]
pub mod test_scratch;
#[cfg(feature = "test-support")]
pub mod test_wait;

/// The ways a platform primitive fails: the OS said no (`Io`, its code kept so a caller can recognize storage
/// exhaustion; `Path`, the same with what was being done), or the primitive refused its input or a state it must not
/// run in (`State`). Upper crates convert it
/// into their own error; they do not match on it across a crate boundary.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("state: {0}")]
    State(String),
    /// The OS said no while doing `what` to a path: the OS's own error stays as the source, its kind and raw code intact.
    #[error("{what}: {source}")]
    Path { what: String, #[source] source: std::io::Error },
}

pub type Result<T> = std::result::Result<T, Error>;
