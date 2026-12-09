//! The REPL through its host. A test's host runs in the test's process (`in_process`), as rows' runs `sotd repl-host`.

use std::path::PathBuf;

use sot_containment::Signal;
use tokio::sync::broadcast;

use super::*;
use crate::sidecars::repl::{Repl, ReplFrameMsg};
#[cfg(unix)]
use serde_json::json;

/// A birth that serves a host on a task of this process until the daemon's `sig` fires (rows' host ends with the
/// daemon), its child under `host`, never the REPL's Signal. It holds the folder's fence as `sotd repl-host` does, and
/// frees it once the host has ended; `keep` is held as long as the birth is.
pub(crate) fn in_process(sig: &'static Signal, host: &'static Signal, keep: Option<tempfile::TempDir>) -> HostBirth {
    Arc::new(move |launch: &Launch| {
        let _held = &keep;
        let fence = match sot_capsule::supervisor::fence::lock_supervisor(&launch.dir) {
            Ok(fence) => fence,
            Err(sot_capsule::Error::State(_)) => return Ok(Born::Contended),
            Err(e) => return Err(std::io::Error::other(e)),
        };
        let (exited, born) = oneshot::channel();
        let launch = launch.clone();
        tokio::spawn(async move {
            sot_repl_host::host::serve(launch, host, sig.fired()).await;
            drop(fence);
            let _ = exited.send(Some(0));
        });
        Ok(Born::Started(born))
    })
}

/// A Signal of its own, for a host's child.
pub(crate) fn host_signal() -> &'static Signal {
    Box::leak(Box::new(Signal::new()))
}

impl Repl {
    /// A REPL whose host runs in this process (`in_process`), its folder a temporary one, its child under a Signal of
    /// its own.
    pub(crate) fn in_process(
        frame_tx: broadcast::Sender<ReplFrameMsg>,
        workspace_id: Option<String>,
        project: PathBuf,
        sig: &'static Signal,
    ) -> Repl {
        let folder = tempfile::tempdir().expect("a REPL folder");
        let path = folder.path().to_path_buf();
        Repl::new(frame_tx, workspace_id, project, sig, Some(path), in_process(sig, host_signal(), Some(folder)))
    }
}

#[cfg(unix)]
/// A `julia` stand-in folder: `root/julia` runs `body`, `root/resources` holds the REPL project, and the environment
/// names both while the pin is held.
struct Stub {
    root: tempfile::TempDir,
    _pin: crate::sidecars::contract_tests::EnvPin,
}

#[cfg(unix)]
impl Stub {
    fn new(body: &str) -> Stub {
        let root = tempfile::tempdir().expect("a temporary folder");
        let resources = root.path().join("resources");
        std::fs::create_dir_all(resources.join("julia").join("repl")).expect("the REPL project");
        let julia = root.path().join("julia");
        sot_platform::test_exec::write_executable(&julia, format!("#!/bin/sh\n{body}\n"));
        let _pin = crate::sidecars::contract_tests::pin_env(&julia, &resources);
        Stub { root, _pin }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }
}

#[cfg(unix)]
/// Says it is ready, then answers each request with a `res` naming its `eval_id` and this process; the first one only
/// once `$0.go` exists, after writing `$0.first`. Each start appends its pid to `$0.pids`.
const ANSWERS: &str = r#"echo $$ >> "$0.pids"
printf '{"v":1,"id":0,"kind":"evt","op":"repl.ready","payload":{}}\n'
first=1
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -e 's/.*"id":\([0-9]*\).*/\1/')
  eid=$(printf '%s' "$line" | sed -n -e 's/.*"eval_id":\([0-9]*\).*/\1/p')
  if [ -n "$first" ]; then : > "$0.first"; while [ ! -e "$0.go" ]; do sleep 0.02; done; first=; fi
  printf '{"v":1,"id":%s,"kind":"res","op":"repl.eval","payload":{"eval_id":%s,"pid":%s}}\n' "$id" "${eid:-0}" "$$"
done"#;

#[cfg(unix)]
fn pids(stub: &Stub) -> Vec<i32> {
    std::fs::read_to_string(stub.path("julia.pids")).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).collect()
}

#[cfg(unix)]
/// With no state folder (no REPL folder) no REPL starts, and the caller is told why.
#[tokio::test]
async fn a_repl_with_no_state_folder_does_not_start() {
    let stub = Stub::new(ANSWERS);
    let (frame_tx, _) = broadcast::channel(16);
    let birth = in_process(sot_containment::process(), host_signal(), None);
    let repl = Repl::new(frame_tx, Some("ws-host".into()), stub.root.path().to_path_buf(), sot_containment::process(), None, birth);
    let refused = repl.execute("repl.eval", json!({ "eval_id": 1, "code": "x" })).await.err().expect("refused");
    assert!(refused.to_string().contains("the REPL needs this computer's state folder"), "{refused:#}");
    assert!(pids(&stub).is_empty(), "no child started");
}
