//! The rules every view keeps, whichever engine it runs on. Pure, so the window's gate checks them on any computer.

use url::Url;

use crate::{ByTitle, Chord, ChordKey};

/// The scheme, host and port a page was granted. A view loads this origin and no other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin(url::Origin);

impl Origin {
    /// The origin `url` names; `None` for a URL with no host-and-port origin (a file, a data URL, text that is no URL).
    pub fn of(url: &str) -> Option<Origin> {
        match Url::parse(url).ok()?.origin() {
            o @ url::Origin::Tuple(..) => Some(Origin(o)),
            url::Origin::Opaque(_) => None,
        }
    }

    /// Whether `url` is of this origin: scheme, host and port equal. `localhost` and `127.0.0.1` differ, and in
    /// `http://127.0.0.1:1236@elsewhere/` the host is `elsewhere`.
    pub fn admits(&self, url: &str) -> bool {
        Origin::of(url).is_some_and(|o| o == *self)
    }
}

/// The address that empties a view: its page stops, and the view stays for the next. Every view admits it, and it names no
/// origin, so a navigation to it leaves the granted origin as it was.
pub const BLANK: &str = "about:blank";

/// What to load for `new` while the view shows `current`: a URL with no fragment keeps the page's place, when it is the
/// same page of the same site (the paths are equal after their first segment, the grant's own).
pub(crate) fn keep_fragment(current: &str, new: &str) -> String {
    let (Ok(current), Ok(mut target)) = (Url::parse(current), Url::parse(new)) else {
        return new.into();
    };
    let after_grant = |u: &Url| u.path().splitn(3, '/').nth(2).map(str::to_owned);
    if target.fragment().is_none() && after_grant(&current) == after_grant(&target) {
        target.set_fragment(current.fragment());
    }
    target.into()
}

/// The loads of one view that are still to come to an end, so that a load that failed is told from one a later load overtook: the engine
/// ends the first of two with a failure, under the same number it gives when a server goes away.
///
/// WebView2's documentation has the second load begin before the first one's failure is told, and Chromium's source ends the first before
/// the second begins; one report has the later of two aborted while the earlier went on. So no order is relied on: a load the window asked
/// for counts from the asking, and a failure is told only when no other load is still to come.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Default)]
pub(crate) struct Loads {
    /// The loads the window asked for that the engine has not begun.
    asked: u32,
    /// The engine's ids of the loads begun and not ended.
    begun: Vec<u64>,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Loads {
    /// The window asks the view for an address.
    pub(crate) fn asked(&mut self) {
        self.asked += 1;
    }

    /// The engine begins load `id`, asked for by the window or by the page; a redirect begins it again.
    pub(crate) fn began(&mut self, id: u64) {
        if !self.begun.contains(&id) {
            self.asked = self.asked.saturating_sub(1);
            self.begun.push(id);
        }
    }

    /// A page stands: it loaded, or the view moved inside it, which begins no load. Nothing asked before is waited for, so a load the
    /// engine never tells the end of hides no later failure.
    pub(crate) fn stands(&mut self) {
        *self = Self::default();
    }

    /// Load `id` failed: whether it ends the view, which it does unless another load is still to come.
    #[must_use]
    pub(crate) fn failed(&mut self, id: u64) -> bool {
        self.begun.retain(|begun| *begun != id);
        self.asked == 0 && self.begun.is_empty()
    }
}

/// The chords a page's title leaves to the page: a title that ends with ` (keys: <names>)`, names of `by_title` in any order with one
/// space between, leaves those of each; so does ` (arrows: <names>)`, which a page older than the window says. Where `by_title` has the
/// names as they stand, the whole of them as one entry, they leave that entry's instead. Any other title leaves none, and so does one with a
/// name that is not in `by_title`.
#[cfg_attr(not(any(windows, feature = "helper")), allow(dead_code))]
pub(crate) fn left_by_title(by_title: &ByTitle, title: &str) -> Vec<Chord> {
    let ending = title.strip_suffix(')').and_then(|t| t.rsplit_once(" (")).map_or("", |(_, ending)| ending);
    let names = ending.strip_prefix("keys: ").or_else(|| ending.strip_prefix("arrows: ")).unwrap_or_default();
    let chords = |name| by_title.iter().find(|(n, _)| n == name).map(|(_, chords)| chords.as_slice());
    chords(names).map_or_else(|| names.split(' ').map(chords).collect::<Option<Vec<_>>>().unwrap_or_default().concat(), <[Chord]>::to_vec)
}

/// What the title a page has now leaves to it. A chord it names is the page's at each press and as long as it is held, but for Escape, which
/// closes one thing at a press: the page gets one for each title. Another before the title changes is the window's, since what it was
/// for may be shut already by a page that is too busy to say so, or stand for good in one that hangs.
#[derive(Default)]
#[cfg_attr(not(any(windows, feature = "helper")), allow(dead_code))]
pub(crate) struct Left {
    chords: Vec<Chord>,
    escaped: bool,
}

/// Whose the repeats are of a press the page got, as the key is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(any(windows, feature = "helper")), allow(dead_code))]
pub(crate) enum Repeats {
    ThePages,
    /// They reach neither the page nor the window.
    NoOnes,
}

#[cfg_attr(not(any(windows, feature = "helper")), allow(dead_code))]
impl Left {
    /// The page has another title.
    pub(crate) fn titled(&mut self, by_title: &ByTitle, title: &str) {
        *self = Self { chords: left_by_title(by_title, title), escaped: false };
    }

    pub(crate) fn names(&self, chord: &Chord) -> bool {
        self.chords.contains(chord)
    }

    /// A press of `chord` begins: whether it is the page's, and whose its repeats are then.
    pub(crate) fn gives(&mut self, chord: &Chord) -> Option<Repeats> {
        if !self.names(chord) {
            None
        } else if chord.key != ChordKey::Escape {
            Some(Repeats::ThePages)
        } else {
            (!std::mem::replace(&mut self.escaped, true)).then_some(Repeats::NoOnes)
        }
    }
}

/// What `View::ask` runs in the page. It throws where the page holds a frame, which an engine tells from a script that ran.
#[cfg_attr(not(any(windows, feature = "helper")), allow(dead_code))]
pub(crate) const ASKED: &str = "if (document.querySelector('iframe')) throw 0; 0";

/// A proxy that refuses every connection (nothing listens on port 9 of this computer). A view sets it with the names of
/// this computer exempt, so a page of this computer loads and nothing leaves the computer.
pub(crate) const DEAD_PROXY: &str = "http://127.0.0.1:9";

/// WebView2's browser arguments: wry 0.58.2's own default (a given set replaces it, so it is repeated; its autoplay
/// argument is left out on purpose, as in a browser), the [`DEAD_PROXY`] with `127.0.0.1` the one name exempt and the
/// implicit bypass of link-local addresses taken away (`<-loopback>` subtracts Chromium's implicit rules, and a later
/// rule wins), and WebRTC held to proxied UDP, which `--proxy-server` does not reach.
#[cfg(any(windows, test))]
pub(crate) fn browser_args() -> String {
    format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --proxy-server={DEAD_PROXY} --proxy-bypass-list=<-loopback>;127.0.0.1 \
         --webrtc-ip-handling-policy=disable_non_proxied_udp"
    )
}

/// Where WebView2 keeps its files: under the daemon's state folder, which is under `%LOCALAPPDATA%` and not shared.
#[cfg(windows)]
pub(crate) fn data_folder() -> std::path::PathBuf {
    sot_platform::host::state_dir::daemon_state_dir().join("webview")
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
