//! How a REPL's host is born (`../CLAUDE.md`, "The REPL host"): the birth its owner gives.

use std::sync::Arc;

use sot_repl_host::host::Launch;
use tokio::sync::oneshot;

/// A host started for a launch, which the REPL's owner gives (rows: `sotd repl-host` in the daemon's kill domain).
pub(crate) type HostBirth = Arc<dyn Fn(&Launch) -> std::io::Result<Born> + Send + Sync>;

/// What a birth did.
#[allow(dead_code, reason = "the REPL does not call its birth yet: it still starts its Julia itself")]
pub(crate) enum Born {
    /// It started a host; the receiver has its exit code once it has exited.
    Started(oneshot::Receiver<Option<i32>>),
    /// Another host holds the folder.
    Contended,
}

#[cfg(test)]
#[path = "host_tests.rs"]
pub(crate) mod tests;
