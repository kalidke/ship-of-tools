//! What one session's folder may hold of the daemon while it does not answer, as a folder on a network drive may for hours: two
//! threads, however often its previews are asked for, and none of a connection's permits.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Semaphore, SemaphorePermit};

/// How long a file's lookup is waited for.
pub(super) const LOOK: Duration = Duration::from_secs(10);
/// How long a file's read is waited for: the longest is of 512 MiB, 51 s at 10 MB/s.
pub(super) const READ: Duration = Duration::from_secs(60);

/// The threads the file calls of one session's previews stand on: two, each kept until its call returns, also after nobody waits
/// for it.
pub(crate) struct Calls(Arc<Semaphore>);

impl Default for Calls {
    fn default() -> Self {
        Calls(Arc::new(Semaphore::new(2)))
    }
}

impl Calls {
    /// What `call`, which touches the session's folder, returns. After `bound`, the wait for a thread in it, the refusal
    /// `no_answer` and its words; a call that no thread was free for by then never runs.
    pub(super) async fn answer<T: Send + 'static>(
        &self, bound: Duration, call: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, (String, String)> {
        let answer = async {
            let thread = self.0.clone().acquire_owned().await.expect("never closed");
            tokio::task::spawn_blocking(move || {
                let _thread = thread;
                call()
            })
            .await
        };
        match tokio::time::timeout(bound, answer).await {
            Ok(done) => done.map_err(failed),
            Err(_) => Err(("no_answer".into(), format!("the session's folder did not answer within {} s", bound.as_secs()))),
        }
    }
}

/// The refusal of a preview whose task ended in a panic.
pub(super) fn failed(e: tokio::task::JoinError) -> (String, String) {
    ("preview_task_failed".into(), format!("the preview failed: {e}"))
}

/// One of `costly`, the permits of the connection that asks, for a kernel's call or an image's decode; none is needed where
/// the ask is not a connection's own. After [`LOOK`] a refusal.
pub(super) async fn turn(costly: Option<&Semaphore>) -> Result<Option<SemaphorePermit<'_>>, (String, String)> {
    let Some(costly) = costly else { return Ok(None) };
    match tokio::time::timeout(LOOK, costly.acquire()).await {
        Ok(permit) => Ok(Some(permit.expect("never closed"))),
        Err(_) => Err(("busy".into(), format!("the previews asked for before this one took longer than {} s", LOOK.as_secs()))),
    }
}

#[cfg(test)]
#[path = "calls_tests.rs"]
mod tests;
