//! What each connected daemon was last told the window shows (`fe.shown`): the window's view signature and the instant
//! it last changed, and per host the signature that host holds. A host is told once the view has been still for
//! `SETTLE` and what it would be told differs from what it was last told, so a view that keeps changing is told at most
//! once per `SETTLE`, and the selected computer is told the shown row while every other one is told no row. It decides
//! and remembers; it builds and sends nothing. A report is never replayed (fe-net), so a connection's end forgets what
//! the host held and the next `Connected` is told again.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::net::dial::HostKey;

/// How long the view must have been unchanged before a host is told.
pub(in crate::ui) const SETTLE: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(in crate::ui) struct ShownReport {
    /// Hosts whose connection is up; nothing is owed to another.
    up: HashSet<HostKey>,
    /// What each up host holds: the view's signature it was told, `None` for "no row". A host never told has no entry.
    sent: HashMap<HostKey, Option<u64>>,
    /// The window's view: the computer whose session is shown, its signature, and when either last changed.
    view: Option<(Option<HostKey>, u64, Instant)>,
}

impl ShownReport {
    /// The window's view as of `now`: `selected` is the host whose session it shows (none when it shows none), `sig`
    /// the signature of what that session's preview shows. A view equal to the last one keeps its instant.
    pub(in crate::ui) fn observe(&mut self, selected: Option<&HostKey>, sig: u64, now: Instant) {
        if self
            .view
            .as_ref()
            .is_some_and(|(h, s, _)| h.as_ref() == selected && *s == sig)
        {
            return;
        }
        self.view = Some((selected.cloned(), sig, now));
    }

    /// What `host` would be told: the view's signature when it is the selected computer, else no row.
    fn would_tell(&self, host: &HostKey) -> Option<u64> {
        self.view
            .as_ref()
            .and_then(|(selected, sig, _)| (selected.as_ref() == Some(host)).then_some(*sig))
    }

    fn owes(&self, host: &HostKey) -> bool {
        self.view.is_some() && self.sent.get(host) != Some(&self.would_tell(host))
    }

    /// The hosts to tell at `now`, each with whether it is told the row (the selected computer) or no row: those up
    /// whose held report differs from what they would be told, the view having been still for `SETTLE`.
    pub(in crate::ui) fn due(&self, now: Instant) -> Vec<(HostKey, bool)> {
        match self.view {
            Some((_, _, changed)) if now >= changed + SETTLE => self
                .up
                .iter()
                .filter(|h| self.owes(h))
                .map(|h| (h.clone(), self.would_tell(h).is_some()))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// That `host` was handed what it would be told now. A send that failed is as the connection's end, which
    /// `connection` forgets, so a failure is recorded as told.
    pub(in crate::ui) fn sent(&mut self, host: &HostKey) {
        let told = self.would_tell(host);
        self.sent.insert(host.clone(), told);
    }

    /// The instant a host becomes due, while one is owed a report: the view's last change plus `SETTLE`.
    pub(in crate::ui) fn next_due(&self) -> Option<Instant> {
        let &(_, _, changed) = self.view.as_ref()?;
        self.up.iter().any(|h| self.owes(h)).then_some(changed + SETTLE)
    }

    /// A connection came up or went down. Down forgets what the host holds, up starts it owed a report.
    pub(in crate::ui) fn connection(&mut self, host: &HostKey, up: bool) {
        self.sent.remove(host);
        if up {
            self.up.insert(host.clone());
        } else {
            self.up.remove(host);
        }
    }
}

#[cfg(test)]
#[path = "shown_tests.rs"]
mod tests;
