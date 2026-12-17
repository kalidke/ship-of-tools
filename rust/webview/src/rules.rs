//! The rules every view keeps, whichever engine it runs on. Pure, so the window's gate checks them on any computer.

use std::path::PathBuf;

use sot_platform::host::env::Env;
use sot_platform::host::state_dir::{daemon_state_dir_in, host_name_in};
use url::Url;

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

/// What to load for `new` while the view shows `current`: a URL with no fragment keeps the page's place.
pub fn keep_fragment(current: &str, new: &str) -> String {
    let (Ok(current), Ok(mut target)) = (Url::parse(current), Url::parse(new)) else {
        return new.into();
    };
    if target.fragment().is_none() {
        target.set_fragment(current.fragment());
    }
    target.into()
}

/// A proxy that refuses every connection (nothing listens on port 9 of this computer). A view sets it with the names of
/// this computer exempt, so a page of this computer loads and nothing leaves the computer.
pub const DEAD_PROXY: &str = "http://127.0.0.1:9";

/// WebView2's browser arguments: wry 0.58.2's own defaults (a given set replaces them, so they are repeated here) and
/// the [`DEAD_PROXY`] with `127.0.0.1` and `localhost` exempt.
pub fn browser_args() -> String {
    format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --proxy-server={DEAD_PROXY} --proxy-bypass-list=127.0.0.1;localhost"
    )
}

/// Where WebView2 keeps its files: under the daemon's state folder and named for the computer, since the home folder
/// can be shared by computers that would write one folder at once.
pub fn data_folder() -> Result<PathBuf, String> {
    data_folder_in(&Env::process())
}

/// [`data_folder`] reading `env`.
pub fn data_folder_in(env: &Env) -> Result<PathBuf, String> {
    Ok(daemon_state_dir_in(env).join("webview").join(host_name_in(env)?))
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
