//! Native private-Signal behavior of the REPL and MathJax supervisors, and the isolated-fixture helpers the sidecar
//! tests with real children share.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use sot_containment::Signal;
use crate::sidecars::mathjax::MathJax;
use crate::sidecars::repl::host::tests::{end_hosts, hosts_ended};
use crate::sidecars::repl::{lifecycle::ReplLifecycle, Repl};
use tokio::sync::broadcast;

// The fixtures every sidecar test shares with the child primitives' own live in `sot_sidecar_child::test_support`.
#[cfg(target_os = "linux")]
pub(crate) use sot_sidecar_child::test_support::{holding_display, x11_answer, x11_cookie, x11_server};
#[cfg(unix)]
pub(crate) use sot_sidecar_child::test_support::warned;
pub(crate) use sot_sidecar_child::test_support::{executable, isolated, within, CHILD_ENV};

/// What `f` logs on this thread at every level, as text: the one capture the sidecars' log-content tests share.
pub(crate) fn logged_by(f: impl FnOnce()) -> String {
    let log = sot_platform::test_log::capture();
    f();
    log.text()
}

/// The MathJax helper's npm modules must be installed (`npm ci` in `rust/backend/sidecars/mathjax`); their absence is
/// a setup failure, never a skip.
pub(crate) fn require_mathjax_modules() {
    let modules = MathJax::default_script_path().with_file_name("node_modules").join("mathjax-full");
    assert!(
        modules.is_dir(),
        "setup: the MathJax helper's modules are missing at {}; run `npm ci` in rust/backend/sidecars/mathjax",
        modules.display()
    );
}

/// An owned resource root holding a copy of the real `julia/repl` shim, so a package operation or a precompile
/// cannot touch the installed shim, and an owned depot. The copy is the whole folder, `ext/` included, as a release
/// ships it (an install is a checkout of the release, which the daemon runs in place). Points the process's
/// `SOT_RESOURCE_ROOT`, `SOT_JULIA_BIN` and `JULIA_DEPOT_PATH` at them: call only in an isolated body. The depot path
/// ends in an empty entry, which Julia expands to its own bundled depots, so the stdlibs the shim loads come
/// precompiled from there; Julia writes to the owned depot, the first entry, and of a bundled cache it loads updates
/// only the timestamp.
pub(crate) fn owned_julia_env(root: &Path) -> PathBuf {
    let resources = root.join("resources");
    let shim = resources.join("julia").join("repl");
    sot_platform::test_copy::copy_release_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../julia/repl"), &shim);
    std::env::set_var("SOT_RESOURCE_ROOT", &resources);
    std::env::set_var("SOT_JULIA_BIN", executable("julia"));
    std::env::set_var("JULIA_DEPOT_PATH", depot_path(&root.join("depot"), None));
    shim
}

/// The depot path of a fixture's Julia, the one builder every sidecar fixture uses: `owned` first (Julia writes only
/// there), then `read`, a `JULIA_DEPOT_PATH` list, whole and in its own order, as the daemon's children read it; with
/// no list, one empty entry, which Julia expands to its own bundled depots. A list is never extended: its depots were
/// built on it and hold the stdlib caches their caches need, and adding Julia's bundled depots would put a second copy
/// of each stdlib on the path, so which copy loads would turn on which one a sibling test touched last.
pub(crate) fn depot_path(owned: &Path, read: Option<&std::ffi::OsStr>) -> std::ffi::OsString {
    let entries: Vec<PathBuf> = match read {
        Some(list) => std::iter::once(owned.to_path_buf()).chain(std::env::split_paths(list)).collect(),
        None => vec![owned.to_path_buf(), PathBuf::new()],
    };
    std::env::join_paths(entries).expect("depot path")
}

/// The read depots of a fixture that reads one: `JULIA_DEPOT_PATH` when it names any, else Julia's own default list,
/// as daemon_lifetime's `julia_depot_path` reads it.
pub(crate) fn read_depots() -> std::ffi::OsString {
    std::env::var_os("JULIA_DEPOT_PATH").filter(|list| !list.is_empty()).unwrap_or_else(|| {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .expect("setup: no home folder, so no default Julia depot");
        default_depots(Path::new(&home))
    })
}

/// Julia's default depot list: `~/.julia`, then the empty entry it expands to its own bundled depots.
fn default_depots(home: &Path) -> std::ffi::OsString {
    std::env::join_paths([home.join(".julia"), PathBuf::new()]).expect("default depot list")
}

/// Fails setup unless Julia, on this process's `JULIA_DEPOT_PATH` (a fixture's, the owned depot first), finds exactly
/// one fresh cache of Pkg outside the owned depot. Two mean a depot holding its own stdlib builds is read beside
/// Julia's bundled depots, so which copy loads turns on cache timestamps and the WGL add can recompile; none means a
/// depot built over Julia's bundled depots is named without them, or was built by another Julia, so every cache in it
/// is stale and the add recompiles. Either way this names the cause in seconds, not as a 600-s timeout.
pub(crate) fn one_fresh_pkg_cache() {
    const PROBE: &str = r#"id = Base.PkgId(Base.UUID("44cfe95a-1eb2-52ea-b672-e2afdf69b78f"), "Pkg")
src = Base.locate_package(id)
own(p) = startswith(p, DEPOT_PATH[1])
foreach(println, filter(p -> !own(p) && Base.stale_cachefile(src, p; ignore_loaded = true) !== true,
                        Base.find_all_in_cache_path(id)))"#;
    let mut probe = std::process::Command::new(executable("julia"));
    probe.args(["--startup-file=no", "-e", PROBE]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[allow(
        clippy::disallowed_methods,
        reason = "a read-only Julia probe, waited on within 60 s through test_isolated::drain"
    )]
    let child = probe.spawn().expect("setup: start the Pkg cache probe");
    let (status, out, err) = sot_platform::test_isolated::drain(child).wait_within(Duration::from_secs(60));
    assert!(
        status.success(),
        "setup: the Pkg cache probe failed: {status}\n--- stdout ---\n{out}\n--- stderr ---\n{err}"
    );
    let fresh: Vec<&str> = out.lines().collect();
    assert!(
        fresh.len() == 1,
        "setup: Julia finds {} fresh Pkg caches outside the owned depot on JULIA_DEPOT_PATH={:?}, not one: {fresh:?}. \
         Two: a depot holding its own stdlib builds is read beside Julia's bundled depots. None: a depot built over \
         them is named without the empty entry that keeps them, or was built by another Julia. Name the depot on the \
         list it was built on, with the Julia that built it.",
        fresh.len(),
        std::env::var_os("JULIA_DEPOT_PATH"),
    );
}

#[test]
fn julias_default_depot_list_is_the_home_depot_then_its_own() {
    let list = default_depots(Path::new("home"));
    let entries = std::env::split_paths(&list).collect::<Vec<_>>();
    assert_eq!(entries, [Path::new("home").join(".julia"), PathBuf::new()]);
}

#[test]
fn a_fixture_depot_path_keeps_a_read_list_whole() {
    let owned = PathBuf::from("owned");
    let entries = |path: std::ffi::OsString| std::env::split_paths(&path).collect::<Vec<_>>();
    let none = PathBuf::new();
    assert_eq!(entries(depot_path(&owned, None)), [owned.clone(), none.clone()]);
    // A bare list (a developer's depot) gains no bundled depots; a list that keeps them (CI's) keeps its one entry.
    let one = std::env::join_paths(["read"]).unwrap();
    assert_eq!(entries(depot_path(&owned, Some(&one))), [owned.clone(), "read".into()]);
    let list = std::env::join_paths(["a", "b", ""]).unwrap();
    assert_eq!(entries(depot_path(&owned, Some(&list))), [owned, "a".into(), "b".into(), none]);
}

/// The longest a fixture's end gives its children to be reaped.
const END: Duration = Duration::from_secs(60);

/// A Signal of its own, which no other fixture's fire reaches.
fn private_signal() -> &'static Signal {
    Box::leak(Box::new(Signal::new()))
}

/// A fixture's owned root, a temporary folder, with the Signal that holds the children the fixture starts and stops the
/// REPL hosts it starts in this process (`repl::host::tests::in_process`, whose children are under Signals of their
/// own). `end` is the fixture's one end: it ends every child and host, waits until each child is reaped and each host
/// has returned, then removes the root. A test that fails before its end drops this instead: the drop fires the Signal
/// and the Signal of each host's child, which requests the end of every child they hold, then removes the root. A drop
/// cannot await the reaps (the failure unwinds the runtime that runs them), so a removal that meets a killed child's
/// last write is tried again, within `END`; a fire that fails may leave a child running, so then the root stays and its
/// path is printed. The root is removed once: `end` takes it, and a drop after `end` finds none.
pub(crate) struct OwnedRoot {
    dir: Option<tempfile::TempDir>,
    sig: &'static Signal,
}

impl OwnedRoot {
    pub(crate) fn new(sig: &'static Signal) -> Self {
        OwnedRoot { dir: Some(tempfile::tempdir().expect("owned fixture root")), sig }
    }

    /// A root whose children answer to a Signal of its own.
    pub(crate) fn private() -> Self {
        Self::new(private_signal())
    }

    pub(crate) fn path(&self) -> &Path {
        self.dir.as_ref().expect("a root is held until its end").path()
    }

    pub(crate) fn sig(&self) -> &'static Signal {
        self.sig
    }

    /// Ends every child the Signal holds and every host it stops, waits within `END` until each child is reaped and each
    /// host has returned, then removes the root.
    pub(crate) async fn end(mut self) {
        self.sig.fire().expect("fire");
        let ended = || self.sig.live() == 0 && hosts_ended(self.sig);
        within(END, "owned children reaped and the REPL hosts they stop ended", ended).await;
        // Removed while the folder is still held: a removal that fails panics into a drop that retries it.
        std::fs::remove_dir_all(self.path()).expect("remove the owned fixture root");
        self.dir.take().map(tempfile::TempDir::keep);
    }
}

impl Drop for OwnedRoot {
    fn drop(&mut self) {
        let Some(dir) = self.dir.take() else {
            return;
        };
        let root = dir.keep();
        if let Err(e) = self.sig.fire() {
            eprintln!("fixture root {} kept: its children are not confirmed ended: {e}", root.display());
            return;
        }
        end_hosts(self.sig);
        let deadline = Instant::now() + END;
        loop {
            match std::fs::remove_dir_all(&root) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    if Instant::now() >= deadline {
                        eprintln!("fixture root {} not removed: {e}", root.display());
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                _ => return,
            }
        }
    }
}

/// `SOT_JULIA_BIN` and `SOT_RESOURCE_ROOT` are process-global and read on every spawn attempt, so pinning them takes
/// the crate-wide env serialization lock (`paths::ENV_TEST_LOCK`); the previous values come back when the pin drops.
/// Unix only, as every test that pins them is.
#[cfg(unix)]
pub(crate) struct EnvPin {
    _serial: std::sync::MutexGuard<'static, ()>,
    julia_bin: Option<std::ffi::OsString>,
    resource_root: Option<std::ffi::OsString>,
}

#[cfg(unix)]
impl Drop for EnvPin {
    fn drop(&mut self) {
        for (key, val) in [("SOT_JULIA_BIN", &self.julia_bin), ("SOT_RESOURCE_ROOT", &self.resource_root)] {
            match val {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
        }
    }
}

#[cfg(unix)]
pub(crate) fn pin_env(julia_bin: &Path, resource_root: &Path) -> EnvPin {
    let serial = crate::paths::ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let pin = EnvPin {
        _serial: serial,
        julia_bin: std::env::var_os("SOT_JULIA_BIN"),
        resource_root: std::env::var_os("SOT_RESOURCE_ROOT"),
    };
    std::env::set_var("SOT_JULIA_BIN", julia_bin);
    std::env::set_var("SOT_RESOURCE_ROOT", resource_root);
    pin
}

/// A real eval completes through the REPL's host, its child under the host's Signal; firing only the REPL's own Signal
/// (the daemon's end) closes the supervisor out and detaches the host, whose child lives on, and the REPL then refuses
/// to start another; the host's own end reaps the child.
#[tokio::test]
async fn repl_uses_private_signal() {
    if !isolated(
        "sidecars::contract_tests::repl_uses_private_signal",
        Duration::from_secs(150),
    ) {
        return;
    }
    #[cfg(target_os = "linux")]
    executable("Xvfb");
    let root = OwnedRoot::private();
    owned_julia_env(root.path());
    let sig = root.sig();
    let host = crate::sidecars::repl::host::tests::host_signal();
    let (frames, _keep) = broadcast::channel(64);
    let workspace = root.path().join("workspace");
    std::fs::create_dir(&workspace).expect("create the workspace");
    let repl = Repl::in_process_under(frames, Some("ws".into()), workspace, sig, host);

    let (reply, collector) = repl
        .execute(
            "repl.eval",
            serde_json::json!({ "code": "40 + 2", "eval_id": 71 }),
        )
        .await
        .expect("the first start must succeed under the supplied Signal");
    tokio::time::timeout(Duration::from_secs(120), reply)
        .await
        .expect("the eval must answer")
        .expect("the supervisor must not drop the reply")
        .expect("the eval must succeed");
    let value = collector
        .lock()
        .expect("collector")
        .frames
        .iter()
        .any(|f| f["kind"] == "value" && f["text"] == "42");
    assert!(value, "the real eval must return its value");
    // The child, and on Linux its display (`ChildTmp::for_user_code`).
    let owned = if cfg!(target_os = "linux") { 2 } else { 1 };
    assert_eq!(host.live(), owned, "the host's Signal owns the child and its display");

    sig.fire().expect("fire");
    within(
        Duration::from_secs(10),
        "the REPL reports its child gone from it",
        || repl.state() == ReplLifecycle::Dead,
    )
    .await;
    assert_eq!(host.live(), owned, "the daemon's end leaves the host's child");
    let refused = repl
        .execute(
            "repl.eval",
            serde_json::json!({ "code": "1", "eval_id": 72 }),
        )
        .await;
    assert!(refused.is_err(), "a fired Signal must refuse another start");
    assert_eq!(host.live(), owned, "the refused start created no child");
    host.fire().expect("the host's end");
    within(
        Duration::from_secs(60),
        "the ended host's child is reaped and released",
        || host.live() == 0,
    )
    .await;
    println!("D-L repl private Signal PASS");
    root.end().await;
}

/// A request of a run a window numbered names the window beside its envelope: the host keeps it with the request (its
/// hello's `in_flight`, read by a second attach while the real shim runs the eval), and the shim, which never reads it,
/// answers the request.
#[tokio::test]
async fn the_shim_answers_a_request_that_carries_an_owner() {
    if !isolated("sidecars::contract_tests::the_shim_answers_a_request_that_carries_an_owner", Duration::from_secs(150)) {
        return;
    }
    use crate::sidecars::repl::numbers::CallerNumbers;
    #[cfg(target_os = "linux")]
    executable("Xvfb");
    let root = OwnedRoot::private();
    owned_julia_env(root.path());
    let host = crate::sidecars::repl::host::tests::host_signal();
    let (frames, mut seen) = broadcast::channel(64);
    let (workspace, folder) = (root.path().join("workspace"), root.path().join("repl"));
    std::fs::create_dir(&workspace).expect("create the workspace");
    let birth = crate::sidecars::repl::host::tests::in_process(host, host, None);
    let repl = Repl::new(frames, Some("ws".into()), workspace, root.sig(), Some(folder.clone()), birth);
    let window = CallerNumbers::of(("host-a".into(), "window-a".into()));
    let number = window.number(Some(7));
    let code = "println(\"begun\"); flush(stdout); sleep(3); 40 + 2";
    repl.submit("repl.eval", serde_json::json!({ "code": code, "eval_id": number }), &window).await.expect("submitted");
    let begun = async {
        while let Ok(msg) = seen.recv().await {
            if msg.eval_id == number && msg.frame["kind"] == "stdout" {
                return;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(120), begun).await.expect("the eval begins");
    let mut lane = sot_repl_host::client::attach(&folder, Duration::from_secs(10)).await.expect("an attach").expect("the host");
    let run = lane.hello.in_flight.iter().find(|run| run.eval_id == Some(number)).cloned().expect("the run in flight");
    let owner = sot_repl_host::wire::Owner { host: "host-a".into(), instance: "window-a".into(), own: 7 };
    assert_eq!(run.owner, Some(owner), "the host keeps the window the request named");
    let answered = async {
        while let Ok(Some(line)) = lane.lines.next_line().await {
            let line: serde_json::Value = serde_json::from_str(&line).expect("a line");
            if line["kind"] == "res" && line["id"] == run.id {
                return line["payload"].clone();
            }
        }
        serde_json::Value::Null
    };
    let answer = tokio::time::timeout(Duration::from_secs(60), answered).await.expect("the shim answers");
    assert!(answer.is_object() && answer.get("error").is_none(), "the shim answered the request: {answer}");
    host.fire().expect("the host's end");
    within(Duration::from_secs(60), "the ended host's child is reaped", || host.live() == 0).await;
    // The REPL's folder is in the root: the REPL ends before the root goes, as a row's end ends its REPL before its
    // folder goes, so no look at the ended host's fence (`client::fence_free`) holds the fence file open, which Windows
    // refuses to remove.
    repl.end_for_row().await.expect("the REPL ends");
    root.end().await;
}

/// A REPL child that ends leaves its last stderr lines in the log at warn. The stand-in for julia writes an error to
/// stderr and exits before it serves.
#[cfg(unix)]
#[tokio::test]
async fn a_repl_child_that_fails_its_start_logs_its_stderr_at_warn() {
    let log = sot_platform::test_log::capture();
    let dir = tempfile::tempdir().expect("owned fixture root");
    let resources = dir.path().join("resources");
    std::fs::create_dir_all(resources.join("julia").join("repl")).expect("the REPL project folder");
    let julia = dir.path().join("julia");
    sot_platform::test_exec::write_executable(&julia, "#!/bin/sh\necho 'ERROR: LoadError: (repl-boot-red)' >&2\nexit 1\n");
    let _pin = pin_env(&julia, &resources);
    let sig = private_signal();
    let (frames, _keep) = broadcast::channel(64);
    let workspace = dir.path().join("workspace");
    std::fs::create_dir(&workspace).expect("create the workspace");
    let repl = Repl::in_process(frames, Some("ws".into()), workspace, sig);
    let _ = repl.execute("repl.eval", serde_json::json!({ "code": "1", "eval_id": 1 })).await;
    within(Duration::from_secs(10), "the REPL child's stderr is in the log at warn", || super::warned(&log.text(), "repl-boot-red")).await;
    sig.fire().expect("fire");
    within(Duration::from_secs(10), "the child is reaped", || sig.live() == 0).await;
}

/// The same for MathJax.
#[tokio::test]
async fn mathjax_uses_private_signal() {
    if !isolated(
        "sidecars::contract_tests::mathjax_uses_private_signal",
        Duration::from_secs(150),
    ) {
        return;
    }
    let sig = private_signal();
    // The node binary is read at construction.
    require_mathjax_modules();
    std::env::set_var("SOT_NODE_BIN", executable("node"));
    let mathjax = MathJax::new(MathJax::default_script_path(), sig);
    let svg = tokio::time::timeout(Duration::from_secs(90), mathjax.render("x^2", false))
        .await
        .expect("the render must answer")
        .expect("the render must succeed");
    assert!(
        String::from_utf8_lossy(&svg.svg).contains("<svg"),
        "a real SVG comes back"
    );
    assert_eq!(sig.live(), 1, "the supplied Signal owns the child");

    sig.fire().expect("fire");
    within(
        Duration::from_secs(30),
        "the fired Signal's child is reaped and released",
        || sig.live() == 0,
    )
    .await;
    let refused = mathjax.render("y", false).await;
    assert!(refused.is_err(), "a fired Signal must refuse another start");
    assert_eq!(sig.live(), 0, "the refused start created no child");
    println!("D-L mathjax private Signal PASS");
}

/// A node child slower to start than a render's bound (10 s) still answers its first render: the start has its own
/// bound, and a render's starts once the child says it is ready. The stand-in is node running a script that says it is
/// ready after 12 s, then answers each request with an empty SVG.
#[tokio::test]
async fn a_slow_start_is_not_counted_against_the_first_render() {
    if !isolated(
        "sidecars::contract_tests::a_slow_start_is_not_counted_against_the_first_render",
        Duration::from_secs(150),
    ) {
        return;
    }
    const SLOW_START: &str = r#"setTimeout(() => {
  process.stdout.write(JSON.stringify({ ready: true }) + "\n");
  require("readline").createInterface({ input: process.stdin }).on("line", (line) => {
    process.stdout.write(JSON.stringify({ id: JSON.parse(line).id, svg: "<svg/>", ex: 8 }) + "\n");
  });
}, 12000);
"#;
    let sig = private_signal();
    let dir = tempfile::Builder::new().prefix("sot-mathjax-slow-").tempdir().expect("owned fixture folder");
    let script = dir.path().join("slow-start.js");
    std::fs::write(&script, SLOW_START).expect("write the stand-in");
    std::env::set_var("SOT_NODE_BIN", executable("node"));
    let mathjax = MathJax::new(script, sig);
    let t0 = Instant::now();
    let rendered = tokio::time::timeout(Duration::from_secs(90), mathjax.render("x^2", false))
        .await
        .expect("the render must answer");
    println!("mathjax-slow-start: {:?} after {:?}", rendered.as_ref().map(|svg| svg.svg.len()), t0.elapsed());
    let svg = rendered.expect("the first render must succeed");
    assert!(t0.elapsed() >= Duration::from_secs(12), "setup: the stand-in was ready only after 12 s");
    assert_eq!(String::from_utf8_lossy(&svg.svg), "<svg/>");
    sig.fire().expect("fire");
    within(Duration::from_secs(30), "the stand-in is reaped", || sig.live() == 0).await;
    println!("mathjax-slow-start PASS");
}

/// Linux: the listening TCP and bound UDP sockets, as `(protocol, port)`, of every process in process group `group`
/// (a contained child leads its group, so this is its whole tree). A socket belongs to a process when the process
/// holds its inode open.
#[cfg(target_os = "linux")]
pub(crate) fn group_listeners(group: i32) -> (usize, std::collections::BTreeSet<(&'static str, u16)>) {
    let pgrp = |pid: &str| -> Option<i32> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        stat[stat.rfind(')')? + 2..].split_whitespace().nth(2)?.parse().ok()
    };
    let mut inodes = std::collections::BTreeSet::new();
    let mut processes = 0;
    for entry in std::fs::read_dir("/proc").expect("read the process table").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.bytes().all(|b| b.is_ascii_digit()) || pgrp(&name) != Some(group) {
            continue;
        }
        processes += 1;
        for fd in std::fs::read_dir(format!("/proc/{name}/fd")).into_iter().flatten().flatten() {
            if let Ok(target) = std::fs::read_link(fd.path()) {
                if let Some(inode) = target.to_string_lossy().strip_prefix("socket:[").and_then(|t| t.strip_suffix(']')) {
                    inodes.insert(inode.to_owned());
                }
            }
        }
    }
    let mut found = std::collections::BTreeSet::new();
    for (file, protocol, state) in [
        ("tcp", "tcp", "0A"),
        ("tcp6", "tcp", "0A"),
        ("udp", "udp", "07"),
        ("udp6", "udp", "07"),
    ] {
        let table = std::fs::read_to_string(format!("/proc/net/{file}")).unwrap_or_default();
        for line in table.lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() > 9 && f[3] == state && inodes.contains(f[9]) {
                if let Some(port) = f[1].rsplit(':').next().and_then(|p| u16::from_str_radix(p, 16).ok()) {
                    found.insert((protocol, port));
                }
            }
        }
    }
    (processes, found)
}

/// The MathJax helper, started and put to work through its production path, listens nowhere in its whole tree.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn mathjax_helper_tree_listens_nowhere() {
    if !isolated(
        "sidecars::contract_tests::mathjax_helper_tree_listens_nowhere",
        Duration::from_secs(150),
    ) {
        return;
    }
    let sig = private_signal();
    require_mathjax_modules();
    std::env::set_var("SOT_NODE_BIN", executable("node"));
    let mathjax = MathJax::new(MathJax::default_script_path(), sig);
    tokio::time::timeout(Duration::from_secs(90), mathjax.render("x^2", false))
        .await
        .expect("the render must answer")
        .expect("the render must succeed");
    let groups = sig.held_groups();
    assert_eq!(groups.len(), 1, "the helper is alive and owned");
    let (processes, listeners) = group_listeners(groups[0]);
    assert!(processes >= 1, "setup: the observer sees the helper's process");
    assert!(listeners.is_empty(), "the helper's tree must listen nowhere: {listeners:?}");
    sig.fire().expect("fire");
    within(Duration::from_secs(30), "the helper is reaped", || sig.live() == 0).await;
}

/// The same observer and the same empty-set comparison reject a node tree that does listen: the listener is
/// functional, and the comparison fails on it.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn listener_observer_rejects_a_listening_node_tree() {
    if !isolated(
        "sidecars::contract_tests::listener_observer_rejects_a_listening_node_tree",
        Duration::from_secs(60),
    ) {
        return;
    }
    let sig = private_signal();
    let mut command = tokio::process::Command::new(executable("node"));
    command
        .args([
            "-e",
            "const s = require('net').createServer().listen(0, '127.0.0.1', () => { console.log(s.address().port); setTimeout(() => {}, 60000); });",
        ])
        .stdout(Stdio::piped());
    let mut owned = sig.spawn(&mut command).expect("start the owned listener");
    let mut out = tokio::io::BufReader::new(owned.stdout.take().expect("stdout"));
    let mut line = String::new();
    tokio::time::timeout(
        Duration::from_secs(30),
        tokio::io::AsyncBufReadExt::read_line(&mut out, &mut line),
    )
    .await
    .expect("the listener reports its port")
    .expect("read the port");
    let port: u16 = line.trim().parse().expect("port");
    let group = sig.held_groups()[0];
    let (_, listeners) = group_listeners(group);
    assert!(
        listeners != std::collections::BTreeSet::new(),
        "the empty-set comparison must reject a listening tree"
    );
    assert!(listeners.contains(&("tcp", port)), "the observer sees the declared listener: {listeners:?}");
    sig.fire().expect("fire");
    let _ = owned.kill().await;
    drop(owned);
    within(Duration::from_secs(30), "the listener is reaped", || sig.live() == 0).await;
}

/// An `end` whose removal fails keeps the root held, so the drop that the panic unwinds into retries the removal and
/// the root does not outlive the failure. The removal fails while a folder inside it cannot be written, then succeeds.
#[cfg(unix)]
#[tokio::test]
async fn an_end_whose_removal_fails_leaves_the_retry_to_the_drop() {
    use std::os::unix::fs::PermissionsExt;
    let root = OwnedRoot::private();
    let path = root.path().to_path_buf();
    let locked = path.join("locked");
    std::fs::create_dir(&locked).expect("create the locked folder");
    std::fs::write(locked.join("file"), "x").expect("write into it");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).expect("lock it");
    let unlock = |dir: &Path| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).expect("unlock");
    if std::fs::remove_file(locked.join("file")).is_ok() {
        // A process that ignores permissions cannot make the removal fail.
        unlock(&locked);
        root.end().await;
        return;
    }
    let releaser = {
        let locked = locked.clone();
        std::thread::spawn(move || {
            // Under host load a 300 ms window can close before `end` reaches its first attempt.
            std::thread::sleep(Duration::from_secs(2));
            unlock(&locked);
        })
    };
    let ended = tokio::spawn(root.end()).await;
    releaser.join().expect("the releaser ends");
    assert!(ended.is_err(), "the failed removal fails the end");
    assert!(!path.exists(), "the drop's retry removed the root");
}
