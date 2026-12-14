//! The host lane: newline-delimited JSON in the REPL's envelope (`{v, id, kind, op, payload}`). A line whose `op` begins
//! `host.` is the host's; every other line is the REPL's, relayed as it is. A host ignores a `host.` line it does not
//! know, and a daemon a hello field it does not know.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sot_platform::identity::exchange::{ExchangeDecode, IdentityExchange};

/// The lane's integer, which a hello names.
pub const HOST: u64 = 1;
/// The daemon's lines: the challenge's request, then, once it has read the hello (until then the host sends nothing
/// more), the go; one interrupt of the child; the end of the child and the host; and a daemon's detach at its own end,
/// after which the host writes it nothing but its marker.
pub const ATTACH: &str = "host.attach";
pub const GO: &str = "host.go";
pub const INTERRUPT: &str = "host.interrupt";
pub const END: &str = "host.end";
pub const DETACH: &str = "host.detach";
/// The host's lines: its hello ([`Hello`]), one line of its child's stderr, `{line}`, and the detach's marker, written
/// after every line before it, so what follows waits for the next attach.
pub const HELLO: &str = "host.hello";
pub const STDERR: &str = "host.stderr";
pub const DETACHED: &str = "host.detached";
/// The longest hello line a daemon reads.
pub const MAX_HELLO: usize = 64 * 1024;

/// One line of the host's, without its newline.
pub fn line(kind: &str, op: &str, payload: Value) -> String {
    serde_json::json!({ "v": 1, "id": 0, "kind": kind, "op": op, "payload": payload }).to_string()
}

/// The host's hello: `pid` and `created` the identity the challenge proves; the rest, absent in an older hello, what a
/// daemon adopts: the host's code, whether it outlives a daemon, its project, its child's `repl.ready` payload, the next
/// request id, the requests whose replies it has not written, and the lines it dropped while no daemon read them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    #[serde(default)] pub host: u64,
    pub pid: u32,
    pub created: u64,
    #[serde(default)] pub version: String,
    #[serde(default)] pub survives: bool,
    #[serde(default)] pub project: PathBuf,
    #[serde(default)] pub ready: Option<Value>,
    #[serde(default)] pub next_id: u64,
    #[serde(default)] pub in_flight: Vec<InFlight>,
    #[serde(default)] pub dropped: u64,
}

/// A request the host wrote to its child and whose reply it has not written to a daemon, with the window that numbered
/// its run when the request named one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InFlight {
    pub id: u64,
    pub op: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eval_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Owner>,
}

/// The window that numbered a run: its hello's declared host and `instance`, and its own number for the run. A daemon's
/// request names it beside the envelope (`owner`), the child never reads it, and a later daemon gives the run back to
/// that window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owner {
    pub host: String,
    pub instance: String,
    pub own: u64,
}

/// The lane's endpoint for the canonical REPL folder `folder`: `<runtime_dir>/repl-<hash>.sock` on Unix, the pipe
/// `\\.\pipe\sot-repl-<hash>` on Windows.
pub fn endpoint(folder: &Path) -> std::io::Result<PathBuf> {
    let h = sot_platform::host::state_dir::state_dir_hash(folder);
    #[cfg(unix)]
    return Ok(sot_platform::host::state_dir::runtime_dir()?.join(format!("repl-{h}.sock")));
    #[cfg(windows)]
    return Ok(PathBuf::from(format!(r"\\.\pipe\sot-repl-{h}")));
}

/// The challenge's exchange on the lane: exactly one complete `host.hello` line naming `pid` and `created` is the
/// identity; anything else that ends a line or passes [`MAX_HELLO`] is `Foreign`.
#[derive(Default)]
pub struct HostExchange {
    buf: Vec<u8>,
    done: bool,
    hello: Option<Hello>,
}

impl HostExchange {
    /// The hello, once the exchange has read it.
    pub fn hello(&self) -> Option<&Hello> {
        self.hello.as_ref()
    }
}

impl IdentityExchange for HostExchange {
    fn encode_request(&self) -> Vec<u8> {
        format!("{}\n", line("req", ATTACH, serde_json::json!({ "host": HOST }))).into_bytes()
    }

    fn feed(&mut self, bytes: &[u8]) -> ExchangeDecode {
        #[derive(Deserialize)]
        struct Reply { op: String, payload: Hello }
        if self.done {
            return ExchangeDecode::Foreign;
        }
        self.buf.extend_from_slice(bytes);
        let end = self.buf.iter().position(|&b| b == b'\n');
        if end.is_none() && self.buf.len() <= MAX_HELLO {
            return ExchangeDecode::Incomplete;
        }
        self.done = true;
        self.hello = end
            .filter(|&end| end <= MAX_HELLO && end + 1 == self.buf.len())
            .and_then(|end| serde_json::from_slice::<Reply>(&self.buf[..end]).ok())
            .filter(|reply| reply.op == HELLO)
            .map(|reply| reply.payload);
        match &self.hello {
            Some(hello) => ExchangeDecode::Identity { pid: hello.pid, created: hello.created },
            None => ExchangeDecode::Foreign,
        }
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
