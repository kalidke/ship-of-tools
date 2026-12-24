//! A scratch comm folder for messaging's unit tests: the environment a command reads is a value this test builds and
//! passes, so the tests run in parallel and none writes the process's, and no daemon answers.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

/// Held for the test's life: shared with every other test that takes the registry lock, or alone (`exclusive`).
enum Turn {
    Shared(#[allow(dead_code)] std::sync::RwLockReadGuard<'static, ()>),
    Alone(#[allow(dead_code)] std::sync::RwLockWriteGuard<'static, ()>),
}

pub(crate) struct TestHome {
    _turn: Turn,
    _dir: tempfile::TempDir,
    /// The environment every command under test is given: this test's alone, the process's never written.
    pub env: crate::comm::Env,
    /// The comm folder.
    pub home: PathBuf,
    /// The project a command run by this test process belongs to (its working folder's checkout), canonical.
    pub project: PathBuf,
}

impl TestHome {
    /// The comm folder `<dir>/comm` on the box `box1`, no topology, no daemon.
    pub(crate) fn new() -> TestHome {
        TestHome::with(Turn::Shared(crate::comm::registry::lock::TURN_TESTS.read().unwrap_or_else(|e| e.into_inner())))
    }

    /// A home whose test holds the process-wide registry turn alone: for a test whose assertion rests on a lock wait
    /// under 10 s (a `SOT_LOCK_WAIT_SECS` under 10, the 1 s touch or Stop mark), which another test's hold of the turn
    /// can spend (`registry::lock::TURN_TESTS`).
    pub(crate) fn exclusive() -> TestHome {
        TestHome::with(Turn::Alone(crate::comm::registry::lock::TURN_TESTS.write().unwrap_or_else(|e| e.into_inner())))
    }

    fn with(turn: Turn) -> TestHome {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("comm");
        let cwd = std::env::current_dir().expect("cwd");
        let project = PathBuf::from(crate::comm::identity::paths::canonical(&crate::comm::identity::paths::raw_root(&cwd)).expect("project"));
        let env = crate::comm::Env::empty()
            .with("SOT_COMM_HOME", &home)
            .with("SOT_SELF_HOST", "box1")
            .with("SOT_COMM_TEST_HOST", "box1")
            .with("SOT_SOCKET", dir.path().join("no-daemon.sock"))
            .with("SOT_HOSTS", dir.path().join("hosts.toml"))
            // Each inbox lock is tried once: a test that holds none is not decided by how long its process stands still.
            .with(crate::comm::mail::inbox::INBOX_LOCK_WAIT_ENV, "0")
            .with(crate::comm::mail::inbox::INBOX_READ_WAIT_ENV, "0");
        crate::comm::home::ensure(&home, &env);
        TestHome { _turn: turn, _dir: dir, env, home, project }
    }

    /// `self` with `k` set in its environment.
    pub(crate) fn set(&mut self, k: &str, v: impl AsRef<std::ffi::OsStr>) {
        let short = k == "SOT_LOCK_WAIT_SECS"
            && v.as_ref().to_str().and_then(|s| s.trim().parse::<u64>().ok()).is_some_and(|s| s < 10);
        assert!(!short || matches!(self._turn, Turn::Alone(_)), "a lock wait under 10 s needs TestHome::exclusive()");
        self.env = std::mem::take(&mut self.env).with(k, v);
    }

    pub(crate) fn root(&self) -> String {
        crate::comm::identity::paths::native(&self.project.to_string_lossy())
    }

    pub(crate) fn registry(&self) -> PathBuf {
        self.home.join("registry.json")
    }

    /// The registry's `agents`.
    pub(crate) fn agents(&self) -> Value {
        let doc: Value = serde_json::from_slice(&std::fs::read(self.registry()).expect("registry")).expect("json");
        doc["agents"].clone()
    }

    /// Sets `.agents[h]` to `entry`, as a session's join would have.
    pub(crate) fn put(&self, h: &str, entry: Value) {
        let mut doc: Value = serde_json::from_slice(&std::fs::read(self.registry()).expect("registry")).expect("json");
        doc["agents"][h] = entry;
        std::fs::write(self.registry(), serde_json::to_vec_pretty(&doc).unwrap()).expect("write registry");
    }

    /// A live entry for `h` on this box, rooted at `root`.
    pub(crate) fn live(&self, h: &str, root: &str) {
        let now = crate::comm::registry::registry::iso8601_utc_now();
        self.put(h, json!({"host": "box1", "workspace_id": "", "repo": "r", "root": root, "last_seen": now}));
    }

    /// The inbox lines of `h`.
    pub(crate) fn inbox(&self, h: &str) -> Vec<Value> {
        std::fs::read_to_string(self.home.join("inbox").join(format!("{h}.jsonl")))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).expect("an inbox line is JSON"))
            .collect()
    }

    /// Writes the inbox lock record naming this process's own lock manager, as the folder's hub would at its start, so
    /// a command here appends itself.
    pub(crate) fn own_record(&self) {
        let id = crate::comm::mail::inbox::lock_identity(&self.home.join("inbox"));
        std::fs::write(self.home.join(crate::comm::mail::inbox::LOCK_RECORD), format!("{id}\n")).expect("record");
    }

    /// The project's folder name: a command's `repo`.
    pub(crate) fn repo(&self) -> String {
        crate::comm::identity::paths::basename(&crate::comm::identity::paths::raw_root(&std::env::current_dir().expect("cwd")))
    }

    /// A self file for this process's identity at `path`.
    pub(crate) fn self_file(&self, path: &Path, name: &str) {
        crate::comm::identity::self_file::write(path, name, &self.repo(), &self.root()).expect("self file");
    }

    /// The shared slot of a session outside any row on this box.
    pub(crate) fn nopane(&self) -> PathBuf {
        self.home.join("self").join("box1__nopane.txt")
    }
}
