//! The one REPL spawn recipe: activates `user_project` for user code (even a bare workspace with no `Project.toml`)
//! while keeping `ShipToolsRepl` reachable for the dispatch loop. Initial start, death respawn and
//! `Repl::restart_with_project` all spawn through it.
//!
//! We can't pass `--project=<user_project>` *and* expect `using ShipToolsRepl` to resolve — the REPL shim isn't in the
//! user's manifest. The standard trick is `JULIA_LOAD_PATH=@:<repl_project>:` — the workspace project (`@` =
//! `--project`) FIRST so a dependency the workspace shares with the shim (e.g. JSON3) resolves from the WORKSPACE's
//! version, then the REPL project (where `ShipToolsRepl` lives) as a fallback for the shim's own deps, then the default
//! load path (stdlib, etc.) via the trailing separator (`;` on Windows, `:` elsewhere) so `using` of standard packages
//! still works inside the user code.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;

use tokio::process::Command;

/// What the child runs: the shim's serve loop over its standard streams.
const JULIA_SRC: &str = "using ShipToolsRepl; ShipToolsRepl.run_shim(stdin, stdout)";

/// The child's `JULIA_LOAD_PATH` for the shim project `repl_project`.
///
/// JULIA_LOAD_PATH uses ':' on Unix and ';' on Windows. ORDER MATTERS: the workspace project (`@` = --project) comes
/// FIRST so a dependency the workspace shares with the shim (e.g. JSON3) resolves from the WORKSPACE's version, not the
/// shim's (Codex review, 2026-07-20 — proved JSON3 was resolving from julia/repl under --project=core). The shim comes
/// second so `using ShipToolsRepl` still resolves. Trailing separator preserves the default `["@", "@v#.#",
/// "@stdlib"]` entries (stdlib etc.) via the empty token.
pub fn load_path(repl_project: &Path) -> Result<std::ffi::OsString, std::env::JoinPathsError> {
    sot_sidecar_child::julia::load_path(&[Path::new("@"), repl_project, Path::new("")])
}

/// The child's command: `julia_bin` in `user_project` under `load_path`, its three streams piped. `previous_end` is why
/// the last child was ended when nobody asked for it, which the shim says at this child's first eval. The caller names
/// the child's own folder (`ChildTmp::apply`) and starts it.
pub fn command(julia_bin: &Path, user_project: &Path, load_path: &OsStr, previous_end: Option<&str>) -> Command {
    let mut cmd = Command::new(julia_bin);
    if let Some(notice) = previous_end {
        cmd.env("SOT_PREVIOUS_END", notice);
    }
    cmd.env("JULIA_LOAD_PATH", load_path)
        // The workspace root, for the shim's relative-path fallback and for
        // user scripts (pty sessions already get it; REPL children didn't).
        .env("SOT_WORKSPACE_ROOT", user_project)
        // Child cwd = the activated project, NOT the daemon's cwd (which is
        // launch-context-dependent — observed `$HOME` after a script
        // restart). User code's own relative I/O (`include`, `open`) then
        // resolves where the user expects: the workspace/project root.
        .current_dir(user_project)
        .arg(format!("--project={}", user_project.display()))
        // The shim runs the user's startup file itself, with stdout on stderr (`run_shim`).
        .arg("--startup-file=no")
        .arg("-e")
        .arg(JULIA_SRC)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}
