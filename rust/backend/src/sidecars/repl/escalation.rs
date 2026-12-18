//! The interrupt signal for an eval that never yields: one ordinary signal per request, the forcing burst only on a
//! forced request.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::anyhow;
use serde_json::Value;
use tokio::sync::oneshot;
use tokio::time::Instant;

/// How long the child must say nothing, with an interrupt unanswered, before the first signal, and after the last
/// before the daemon gives the answer itself.
const QUIET: Duration = Duration::from_secs(1);
/// The gap between the signals of a forced interrupt.
const BURST_GAP: Duration = Duration::from_millis(50);
/// How long a forced interrupt's signals go on, from the first. Julia forces the exception into code with no safepoint
/// at the fifth signal it counts close together (each adds 0.3 to a sum that decays with a one-second time constant,
/// and the first only starts the count; when an earlier signal started it, the fourth forces). After forcing it ignores
/// signals for half a second, and one after that is a new interrupt, held by the shim outside a user's code and
/// dropped, so its answer for the forced eval stays whole (julia/repl `held_task`). On macOS and Windows Julia counts
/// each signal on a thread of its own, so the burst forces by its fourth or fifth signal, and a burst that ends 0.4 s after
/// its first signal ends inside the half second after any force in it. On Linux the eval's own thread counts each one
/// in its signal handler, so the signals sent while that thread waits for a CPU merge into one count: on a loaded
/// computer five signals count as two or three, and the signals go on so that the thread counts one each time it runs.
/// A second force needs a signal sent 850 ms or more after the first, so they force at most once; a child that forced
/// by 0.25 s and then wrote nothing for half a second still takes the last of them as new interrupts.
const FORCE_SPAN: Duration = Duration::from_millis(if cfg!(any(target_os = "macos", windows)) { 400 } else { 800 });

/// An unanswered `repl.interrupt` the child says nothing through. An eval that never yields holds the shim's one
/// thread, so the shim cannot read the request (julia/repl `handle_interrupt`): once the child has said nothing for
/// `QUIET`, it is sent one interrupt signal (`host.interrupt`), which Julia raises at the eval's next safepoint
/// and holds through C code, compiling and garbage collection, as the stock REPL's Ctrl-C does. A forced request
/// (`force: true`) sends them `BURST_GAP` apart for `FORCE_SPAN`, which Julia forces into code with no safepoint, and
/// into C code, the compiler and the collector too, where it can crash or hang the REPL. Any line from the child
/// restarts the quiet, since the shim ran to write it, and one after a signal ends the signals; the interrupt's answer
/// ends the escalation. When the signals are over and `QUIET` has passed with no answer, the daemon answers the request
/// itself, saying what is left.
///
/// It signals only the eval the child runs (`for_request`, `targets`), only while it is in flight: never an idle REPL,
/// which a signal could end with what it defined, never an eval the request did not name, never after the eval's `done`.
pub(super) struct Escalation {
    /// The interrupt's wire id: its answer ends the escalation.
    id: u64,
    /// The eval the signals are for: the one the child was running when the interrupt was written.
    eval: u64,
    force: bool,
    /// When the next step goes, if the child says nothing until then.
    at: Instant,
    /// When the first signal went; unset until then.
    first: Option<Instant>,
    /// Whether the signals are over: a plain request's one is sent, a forced request's span has passed, or the child
    /// said something after one.
    over: bool,
}

/// What an escalation does at its time.
pub(super) enum Next {
    /// The escalation goes on: a signal went, or the quiet after the last one runs.
    Again(Escalation),
    /// The request is answered with this error: the signals are sent and it is still unanswered, or none could be sent.
    GiveUp(u64, anyhow::Error),
}

impl Escalation {
    /// The escalation for an interrupt request (wire `id`, `payload`) written while the child ran `running`, the first
    /// eval written and still in flight; `None` when no eval runs or the request names others (`eval_ids`).
    pub(super) fn for_request(id: u64, payload: &Value, running: Option<u64>) -> Option<Self> {
        let eval = running?;
        let named = payload.get("eval_ids").and_then(Value::as_array);
        if named.is_some_and(|named| !named.iter().any(|n| n.as_u64() == Some(eval))) {
            return None;
        }
        let force = payload.get("force").and_then(Value::as_bool).unwrap_or(false);
        Some(Self { id, eval, force, at: Instant::now() + QUIET, first: None, over: false })
    }

    /// The escalation to keep when a request has made `new` while `old` runs: the first, except that a forced request
    /// for the same eval replaces a plain one (a second Ctrl+C a moment after the first must force).
    pub(super) fn prefer(old: Option<Self>, new: Option<Self>) -> Option<Self> {
        match (old, new) {
            (Some(old), Some(new)) if new.force && !old.force && new.eval == old.eval => Some(new),
            (Some(old), _) => Some(old),
            (None, new) => new,
        }
    }

    /// Whether `running`, the first eval in flight, is still the one the signals are for.
    pub(super) fn targets(&self, running: Option<&u64>) -> bool {
        running == Some(&self.eval)
    }

    /// The child wrote a line: the escalation ends if that answered it, and otherwise waits a full quiet again. A line
    /// after a signal means the eval's thread runs Julia code again, so no signal follows it.
    pub(super) fn heard(mut self, pending: &HashMap<u64, oneshot::Sender<anyhow::Result<Value>>>) -> Option<Self> {
        self.at = Instant::now() + QUIET;
        self.over |= self.first.is_some();
        pending.contains_key(&self.id).then_some(self)
    }

    /// When the next step goes.
    pub(super) fn at(&self) -> Instant {
        self.at
    }

    /// Send the next signal through `interrupt` (false: its host's lane is closed), or answer when they are over.
    pub(super) fn step(mut self, interrupt: impl FnOnce() -> bool) -> Next {
        let now = Instant::now();
        if self.over {
            return Next::GiveUp(self.id, anyhow!(unanswered(self.force)));
        }
        if self.first.is_some_and(|first| now >= first + FORCE_SPAN) {
            // The span ended while this step waited: no signal, and the quiet runs from here.
            self.over = true;
            self.at = now + QUIET;
            return Next::Again(self);
        }
        if !interrupt() {
            tracing::warn!("repl interrupt signal not sent: its host's lane is closed");
            return Next::GiveUp(self.id, anyhow!(not_sent("its host's lane is closed")));
        }
        self.signalled(now);
        Next::Again(self)
    }

    /// A signal went at `now`: whether it was the last, and when the next step goes.
    fn signalled(&mut self, now: Instant) {
        let first = *self.first.get_or_insert(now);
        self.over = !self.force || now + BURST_GAP >= first + FORCE_SPAN;
        self.at = now + if self.over { QUIET } else { BURST_GAP };
    }
}

const RESTART: &str = "`--fresh` restarts it (`sot-fe repl run <ws> <file> --fresh`, or run the file fresh from the window)";

/// The answer when the signals are sent and the eval has not stopped.
pub(super) fn unanswered(force: bool) -> String {
    if force {
        format!(
            "the eval went on through the forced interrupt too (it catches InterruptException, or a C call holds the \
             thread, or the computer is under heavy CPU load, where forcing may not stop it); {RESTART}"
        )
    } else {
        format!(
            "the eval did not stop at the interrupt signal: code with no safepoint, and C code, compiling and garbage \
             collection, take it only when they return (wait for that call to return, or force it). A second Ctrl+c in the window, or `sot-fe repl interrupt \
             --force`, forces it; forcing inside C code (BLAS), while compiling or while collecting garbage can crash \
             or hang the REPL, and {RESTART}"
        )
    }
}

/// The answer when no signal could be sent.
fn not_sent(error: &str) -> String {
    format!("no interrupt signal could be sent to the REPL ({error}), so its eval was not interrupted; {RESTART}")
}

#[cfg(test)]
#[path = "escalation_tests.rs"]
mod tests;
