//! What the window holds of each connected daemon's link to the hub, for the mark on that computer in the Sessions list.
//! The state is the daemon's own word on `version.query` (`DaemonVersion.hub_link`), asked again at a pace while the
//! connection stands, since nothing pushes a change. No `impl State` lives here.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::net::dial::HostKey;
use sot_protocol::LinkDown;

/// How long a daemon's word stands before the window asks again.
pub(in crate::ui) const ASK_EVERY: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Held {
    /// The link's state as the daemon last said it; `None` is up, being made, or a daemon too old to say.
    down: Option<LinkDown>,
    /// When the window last asked on this connection; `None` is not yet, so the ask is due at once.
    asked: Option<Instant>,
}

/// One entry per connected daemon. A `Connected` begins with nothing said, an answer replaces what was said before,
/// and a `Disconnected` forgets the computer, so a mark is only ever what a live connection last said.
#[derive(Default)]
pub(in crate::ui) struct HubLinkMarks {
    by_host: HashMap<HostKey, Held>,
}

impl HubLinkMarks {
    pub(in crate::ui) fn connected(&mut self, host: &HostKey) {
        self.by_host.insert(host.clone(), Held::default());
    }

    pub(in crate::ui) fn disconnected(&mut self, host: &HostKey) {
        self.by_host.remove(host);
    }

    /// `host`'s daemon answered `version.query`, saying its own link is down or nothing.
    pub(in crate::ui) fn told(&mut self, host: &HostKey, down: Option<LinkDown>) {
        if let Some(held) = self.by_host.get_mut(host) {
            held.down = down;
        }
    }

    /// The connected computers to ask now, each marked as asked at `now`.
    pub(in crate::ui) fn due(&mut self, now: Instant) -> Vec<HostKey> {
        let mut due = Vec::new();
        for (host, held) in &mut self.by_host {
            if held.asked.is_none_or(|at| now.duration_since(at) >= ASK_EVERY) {
                held.asked = Some(now);
                due.push(host.clone());
            }
        }
        due
    }

    /// The tag for `host`'s row in the Sessions list, or none when its link is up or its daemon says nothing.
    pub(in crate::ui) fn mark(&self, host: &HostKey) -> Option<String> {
        self.by_host.get(host)?.down.as_ref().map(|d| d.mark().to_string())
    }
}

#[cfg(test)]
#[path = "hub_link_marks_tests.rs"]
mod tests;
