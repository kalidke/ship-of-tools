//! The host's relay (`CLAUDE.md` beside this folder, guarantee 6): its child's lines, held in one bounded queue until a
//! daemon has them, and what an attach is told: the child's `repl.ready`, the next request id, the requests not yet
//! answered to a daemon and the lines dropped.

use std::collections::VecDeque;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;

use crate::wire::{self, Hello, InFlight, Owner};

/// The most bytes of droppable lines the queue holds.
pub const QUEUE_BOUND: usize = 8 << 20;

/// What the relay reads of a line.
#[derive(Default, Deserialize)]
struct Head {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    op: String,
    #[serde(default)]
    id: u64,
    #[serde(default)]
    payload: Value,
    #[serde(default)]
    owner: Option<Owner>,
}

fn head(line: &str) -> Head {
    serde_json::from_str(line).unwrap_or_default()
}

/// One line for a daemon: its place in the order, whether it may be dropped, and the request it answers.
struct Queued {
    seq: u64,
    line: Arc<str>,
    keep: bool,
    answers: Option<u64>,
}

#[derive(Default)]
pub struct Relay {
    queue: VecDeque<Queued>,
    bytes: usize,
    seq: u64,
    dropped: u64,
    ready: Option<Value>,
    next_id: u64,
    in_flight: Vec<InFlight>,
}

impl Relay {
    /// A line of the child's stdout. A `res`, `repl.ready` and a `repl.frame` whose frame is `done` are never dropped.
    pub fn from_child(&mut self, line: String) {
        let head = head(&line);
        let done = head.op == "repl.frame" && head.payload.pointer("/frame/kind").and_then(Value::as_str) == Some("done");
        let res = head.kind == "res";
        if head.op == "repl.ready" {
            self.ready = Some(head.payload);
        }
        let keep = res || done || head.op == "repl.ready";
        self.push(line, keep, res.then_some(head.id));
    }

    /// A line of the child's stderr, queued as `host.stderr`, droppable.
    pub fn stderr(&mut self, line: &str) {
        self.push(wire::line("evt", wire::STDERR, serde_json::json!({ "line": line })), false, None);
    }

    /// A line the lane gives the child: a request is in flight from here until its `res` is written to a daemon.
    pub fn to_child(&mut self, line: &str) {
        let head = head(line);
        if head.kind == "req" {
            self.next_id = self.next_id.max(head.id.saturating_add(1));
            let eval_id = head.payload.get("eval_id").and_then(Value::as_u64);
            self.in_flight.push(InFlight { id: head.id, op: head.op, eval_id, owner: head.owner });
        }
    }

    /// The oldest line no daemon has, and its place.
    pub fn next(&self) -> Option<(u64, Arc<str>)> {
        self.queue.front().map(|queued| (queued.seq, Arc::clone(&queued.line)))
    }

    /// The line at `seq` is written to a daemon: it leaves the queue, and a `res` takes its request out of flight. A
    /// line dropped while it was written is already gone.
    pub fn written(&mut self, seq: u64) {
        if self.queue.front().map(|queued| queued.seq) != Some(seq) {
            return;
        }
        let Some(queued) = self.queue.pop_front() else { return };
        self.bytes -= if queued.keep { 0 } else { queued.line.len() };
        self.in_flight.retain(|request| Some(request.id) != queued.answers);
    }

    /// `base` with what an attach adopts; the count of dropped lines starts again.
    pub fn hello(&mut self, base: Hello) -> Hello {
        let dropped = std::mem::take(&mut self.dropped);
        Hello { ready: self.ready.clone(), next_id: self.next_id, in_flight: self.in_flight.clone(), dropped, ..base }
    }

    /// Queues `line`; past the bound the oldest droppable lines go, and one larger than the bound goes whole.
    fn push(&mut self, line: String, keep: bool, answers: Option<u64>) {
        if !keep && line.len() > QUEUE_BOUND {
            self.dropped += 1;
            return;
        }
        self.seq += 1;
        self.bytes += if keep { 0 } else { line.len() };
        self.queue.push_back(Queued { seq: self.seq, line: line.into(), keep, answers });
        while self.bytes > QUEUE_BOUND {
            let Some(at) = self.queue.iter().position(|queued| !queued.keep) else { break };
            let Some(gone) = self.queue.remove(at) else { break };
            self.bytes -= gone.line.len();
            self.dropped += 1;
        }
    }
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod tests;
