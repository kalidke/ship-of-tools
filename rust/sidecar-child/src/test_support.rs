//! Test-only (feature `test-support`): the fixtures every test of a Julia child shares, the sidecars' beside the
//! child primitives': the isolated body, a verified executable, an X display's probes, the polling wait and the
//! process-wide environment lock. The backend re-exports each name where its tests found it.

#[cfg(target_os = "linux")]
use std::path::Path;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Crate-wide serialization lock for every test that mutates process-
/// global env vars this crate's resolvers read (`XDG_CONFIG_HOME`,
/// `XDG_STATE_HOME`, `HOME`, `LOCALAPPDATA`, `USERPROFILE`, `SystemDrive`,
/// `SOT_SELF_HOST`, ...) — `cargo test` runs tests in parallel within one
/// process by default, and several DIFFERENT modules
/// (`paths::state_dir_tests`, `rows::store::tests`)
/// each exercise resolvers that read the SAME vars. One shared lock, not
/// one per module (Codex review, PR #175: two separate mutexes — this
/// file's own and `rows/store/`'s — meant a test in one module could
/// still race a test in the other over the same env vars).
///
/// No test takes the system folders out of the process `PATH` or changes `SHELL`, so a bare program name always
/// resolves; code under test takes both from its caller (`agents::argv::AgentEnv`, `sidecars::julia::resolve_bin_on`).
/// The one `PATH` writer left, `topology::dial::tests::prepend_to_path`, puts a stub `ssh` first under this lock, and
/// only the tests that call it run a bare `ssh`. The SSH fixtures' behavior test,
/// `ssh_fixtures_preserve_parent_path_and_shell` in `tests/lane_bridge/dial.rs`, observes the parent `PATH` and
/// `SHELL` around every fixture run.
pub static ENV_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Restores one variable on drop, to its value at `capture` or unset.
pub struct EnvGuard(&'static str, Option<std::ffi::OsString>);
impl EnvGuard {
    pub fn capture(key: &'static str) -> Self {
        Self(key, std::env::var_os(key))
    }
}
impl Drop for EnvGuard {
    fn drop(&mut self) {
        match self.1.take() {
            Some(v) => std::env::set_var(self.0, v),
            None => std::env::remove_var(self.0),
        }
    }
}

pub const CHILD_ENV: &str = "SOT_TEST_SIDECAR_ISOLATED";

/// Whether a line of `logged` (one event a line, as `logged_by` and `sot_platform::test_log::capture` write it) is at warn
/// and holds `needle`.
#[cfg(unix)]
pub fn warned(logged: &str, needle: &str) -> bool {
    logged.lines().any(|line| line.contains(" WARN ") && line.contains(needle))
}

/// Runs `name` in a child of this test binary (own process environment, own working directory) within `bound`, and
/// returns `false` in the parent once the child exited 0 having entered the body exactly once. In the child it
/// records the entry and returns `true`.
pub fn isolated(name: &str, bound: Duration) -> bool {
    if std::env::var(CHILD_ENV).as_deref() == Ok(name) {
        sot_platform::test_isolated::enter(name);
        return true;
    }
    let (mut command, entry) = sot_platform::test_isolated::test_command(name);
    command.env(CHILD_ENV, name).stdin(Stdio::null());
    #[allow(
        clippy::disallowed_methods,
        reason = "bounded fixture child through test_isolated::test_command, enter, drain and assert_once"
    )]
    // The child inherits this process's environment at the moment of the spawn. Sibling tests change it under
    // `ENV_TEST_LOCK` and restore it before releasing the lock, so the spawn takes the lock: it sees only restored
    // values, never another test's temporary HOME or julia override.
    let child = {
        let _env = ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        command.spawn().expect("start isolated test body")
    };
    let pid = child.id();
    let (status, output, errors) = sot_platform::test_isolated::drain(child).wait_within(bound);
    print!("{output}{errors}");
    entry.assert_once(pid);
    assert!(status.success(), "isolated test body {name} failed: {status}");
    false
}

/// A verified native executable on the search path; a missing one is a setup failure, never a skip. `julia` is the
/// one the daemon itself would run (`julia::resolve_bin`), never a bare search hit: on Windows the first `julia.exe`
/// on the search path can be an app-execution alias, which runs outside the fixture's containment.
pub fn executable(name: &str) -> PathBuf {
    if name == "julia" {
        let (bin, _) = crate::julia::resolve_bin().unwrap_or_else(|e| panic!("setup: no real julia: {e}"));
        return PathBuf::from(bin);
    }
    let search = std::env::var_os("PATH").expect("setup: executable search unavailable");
    let filename = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    std::env::split_paths(&search)
        .map(|entry| entry.join(&filename))
        .find(|candidate| candidate.is_absolute() && candidate.is_file())
        .unwrap_or_else(|| panic!("setup: required native executable {name} missing"))
}

/// The cookie in an Xauthority file of one entry: the entry's last field, its 16 bytes.
#[cfg(target_os = "linux")]
pub fn x11_cookie(path: &Path) -> Vec<u8> {
    let entry = std::fs::read(path).expect("read the cookie file");
    assert!(entry.len() > 16, "an Xauthority entry: {} bytes", entry.len());
    entry[entry.len() - 16..].to_vec()
}

/// The first byte of an X server's answer to a connection setup over the abstract socket of display `:number` (0
/// failed, 1 success, 2 authenticate) from a client holding `cookie` (`MIT-MAGIC-COOKIE-1`) or none; `None` when
/// nothing listens there.
#[cfg(target_os = "linux")]
pub fn x11_answer(number: u32, cookie: Option<&[u8]>) -> Option<u8> {
    use std::io::{Read, Write};
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixStream};
    let addr = SocketAddr::from_abstract_name(format!("/tmp/.X11-unix/X{number}")).expect("an abstract address");
    #[allow(
        clippy::disallowed_methods,
        reason = "a test's probe of an X display: the server is not a Ship of Tools endpoint, and who may connect is what it tests"
    )]
    let mut stream = UnixStream::connect_addr(&addr).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(10))).expect("a read bound");
    let (name, data): (&[u8], &[u8]) = match cookie {
        Some(c) => (b"MIT-MAGIC-COOKIE-1", c),
        None => (b"", b""),
    };
    // Little-endian: byte order, unused, protocol 11.0, the name's and the data's lengths, unused, then each padded to 4.
    let mut setup = vec![b'l', 0, 11, 0, 0, 0];
    setup.extend_from_slice(&u16::try_from(name.len()).expect("a short name").to_le_bytes());
    setup.extend_from_slice(&u16::try_from(data.len()).expect("a short cookie").to_le_bytes());
    setup.extend_from_slice(&[0, 0]);
    for field in [name, data] {
        setup.extend_from_slice(field);
        setup.resize(setup.len() + (4 - field.len() % 4) % 4, 0);
    }
    stream.write_all(&setup).ok()?;
    let mut first = [0u8; 1];
    stream.read_exact(&mut first).ok()?;
    Some(first[0])
}

/// The process id of the X server that reads `cookie` (its command line holds `-auth <cookie>`): a child's own Xvfb.
#[cfg(target_os = "linux")]
pub fn x11_server(cookie: &Path) -> u32 {
    let wanted = format!("\0-auth\0{}\0", cookie.display()).into_bytes();
    processes()
        .into_iter()
        .find(|pid| {
            std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| line.windows(wanted.len()).any(|w| w == wanted))
        })
        .unwrap_or_else(|| panic!("no X server reads {}", cookie.display()))
}

/// The processes still running whose environment names `cookie` as their `XAUTHORITY`: everything that holds a child's
/// display, its descendants included, wherever their process group. A process's environment is the one it started
/// with; a zombie shows none.
#[cfg(target_os = "linux")]
pub fn holding_display(cookie: &Path) -> Vec<u32> {
    let wanted = format!("XAUTHORITY={}", cookie.display()).into_bytes();
    processes()
        .into_iter()
        .filter(|pid| {
            std::fs::read(format!("/proc/{pid}/environ")).is_ok_and(|env| env.split(|b| *b == 0).any(|v| v == wanted))
        })
        .collect()
}

/// Every process id the process table lists.
#[cfg(target_os = "linux")]
fn processes() -> Vec<u32> {
    std::fs::read_dir("/proc")
        .expect("read the process table")
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .collect()
}

/// Polls `condition` until it holds; the failure names `what`.
pub async fn within(bound: Duration, what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + bound;
    while !condition() {
        assert!(Instant::now() < deadline, "not within {bound:?}: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
