// The state of a computer's link to the hub (`DaemonVersion.hub_link`)

use super::*;

/// How many computers a hub's answer lists as holding no link: the computers `hosts.toml` declares are few, and a
/// reader takes no more than this many of them.
pub const MAX_UNLINKED: usize = 64;

/// A daemon's own link to the hub, down. Told by a computer whose daemon should hold a link and holds none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkDown {
    /// Unix seconds of the first failed try of the current run of failures.
    pub since: u64,
    /// How many tries have failed since then; 0 when the link could not be started at all (its topology or ssh target
    /// was refused), where `since` is when that was found.
    pub tries: u32,
}

/// A computer the hub expects a link from and holds none from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unlinked {
    pub host: String,
    /// Unix seconds when the link last ended, or when the hub's daemon started where it has held none since.
    pub since: u64,
    /// True when `since` is the hub's daemon's start.
    #[serde(default)]
    pub daemon_start: bool,
}

/// What `version.query` says of the link to the hub, as `DaemonVersion.update` says of the update: held in memory by
/// the daemon that owns the link, told as one optional field that an older reader ignores and a value that is not
/// this reads as none. Left out when nothing is down: no field means up, connecting, or a daemon too old to say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubLink {
    /// This computer's own link, when it should hold one and holds none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down: Option<LinkDown>,
    /// On the hub, each computer that should hold a link and holds none, in the order `hosts.toml` declares them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlinked: Vec<Unlinked>,
}

/// `deserialize_with` of `DaemonVersion.hub_link`: a value that is not a link state reads as none, and a list is
/// cut at [`MAX_UNLINKED`]. The state is told to a person and decides nothing, so it never refuses an answer.
pub(super) fn lenient_hub_link<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<HubLink>, D::Error> {
    let mut link: Option<HubLink> = serde_json::from_value(serde_json::Value::deserialize(d)?).ok();
    if let Some(l) = &mut link {
        l.unlinked.truncate(MAX_UNLINKED);
    }
    Ok(link.filter(|l| l.down.is_some() || !l.unlinked.is_empty()))
}

/// `secs` since the epoch as `2026-12-20 14:03 UTC`.
pub fn utc_words(secs: u64) -> String {
    // Days since 1970-01-01 to a civil date (Hinnant's civil_from_days).
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", rem / 3600, rem % 3600 / 60)
}

impl LinkDown {
    /// The line `sotd status` prints on the computer, which says where the reason is: no error words travel.
    pub fn line(&self) -> String {
        let how = match self.tries {
            0 => "could not be started".to_string(),
            1 => format!("down since {}; 1 try has failed", utc_words(self.since)),
            n => format!("down since {}; {n} tries have failed", utc_words(self.since)),
        };
        let since = if self.tries == 0 { format!(" since {}", utc_words(self.since)) } else { String::new() };
        format!(
            "hub link: {how}{since}; mail from the hub does not reach this computer's sessions; the reason is in this computer's daemon log (`sotd log-path` prints where)"
        )
    }

    /// The window's tag for that computer's row: short, as `[not woken by mail]` is, since a row of the navigation pane
    /// has the room for little more; what it means and since when are the manual's and `sotd status`'s.
    pub fn mark(&self) -> &'static str {
        "[no hub link]"
    }
}

impl Unlinked {
    /// The words of a send's reason and of the hub's status: since its link last ended, else since the hub's daemon started.
    pub fn words(&self) -> String {
        if self.daemon_start {
            format!("no link since the hub's daemon started, {}", utc_words(self.since))
        } else {
            format!("no link since {}", utc_words(self.since))
        }
    }
}

#[cfg(test)]
#[path = "hub_link_tests.rs"]
mod tests;
