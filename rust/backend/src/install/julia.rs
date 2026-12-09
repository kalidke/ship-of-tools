//! The Julia an install leaves (scripts/CLAUDE.md, Installers: "The Julia the daemon will run meets the kernel's
//! floor"). The floor is `[compat] julia` of `julia/kernel/Project.toml`. The daemon's Julia is the one
//! `sot-sidecar-child`'s `julia.rs` resolves: `SOT_JULIA_BIN`, else juliaup's default channel read from `juliaup.json` (no Julia
//! starts, so no startup file runs; its Version string), else the PATH julia; the comm refresh runs the PATH julia.
//! Julia's steps run with `TMPDIR` in the run's scratch folder, so a download Pkg leaves when a person stops the run
//! goes with it.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::cmd;

/// The channel a Unix install adds when no Julia at or above it is on PATH, and selects for its steps when juliaup has it.
#[cfg_attr(windows, allow(dead_code, reason = "Windows installs no Julia"))]
pub(super) const CHANNEL: &str = "1.12";

/// The first `major.minor` of the kernel's `[compat] julia`, whatever its spelling (`1.12.4`, `~1.12`, `^1.12, 1.13`).
pub(super) fn floor(checkout: &Path) -> Option<String> {
    let text = std::fs::read_to_string(checkout.join("julia/kernel/Project.toml")).ok()?;
    let table: toml::Table = text.parse().ok()?;
    let spec = table.get("compat")?.get("julia")?.as_str()?.to_string();
    first_major_minor(&spec)
}

fn first_major_minor(s: &str) -> Option<String> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let rest = &s[start..];
    let major: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let rest = rest[major.len()..].strip_prefix('.')?;
    let minor: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!minor.is_empty()).then(|| format!("{major}.{minor}"))
}

/// Whether `version`'s major.minor is at or above `floor`'s; a version that does not start `N.N` is not.
pub(super) fn at_floor(version: &str, floor: &str) -> bool {
    let parse = |v: &str| -> Option<(u32, u32)> {
        let mm = first_major_minor(v.split('+').next().unwrap_or(""))?;
        if !v.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let (a, b) = mm.split_once('.')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    matches!((parse(version), parse(floor)), (Some(v), Some(f)) if v >= f)
}

/// juliaup's state file: `$JULIAUP_DEPOT_PATH/juliaup/juliaup.json`, else `~/.julia/juliaup/juliaup.json`.
fn juliaup_json() -> Option<serde_json::Value> {
    let root = match std::env::var_os("JULIAUP_DEPOT_PATH").filter(|v| !v.is_empty()) {
        Some(d) => PathBuf::from(d).join("juliaup"),
        None => super::home_dir()?.join(".julia").join("juliaup"),
    };
    serde_json::from_str(&std::fs::read_to_string(root.join("juliaup.json")).ok()?).ok()
}

/// The version of juliaup's default channel, its build metadata cut; `None` without a readable default.
pub(super) fn default_version(json: &serde_json::Value) -> Option<String> {
    let default = json.get("Default")?.as_str()?;
    let v = json.get("InstalledChannels")?.get(default)?.get("Version")?.as_str()?;
    Some(v.split('+').next().unwrap_or(v).to_string()).filter(|v| !v.is_empty())
}

/// `julia`'s own version, asked with no startup file; `None` when it cannot be asked.
pub(super) fn version_of(julia: &str, dir: Option<&Path>) -> Option<String> {
    let mut c = Command::new(julia);
    c.args(["--startup-file=no", "-e", "print(VERSION)"]);
    if let Some(d) = dir {
        c.current_dir(d);
    }
    let ran = cmd::output(&mut c);
    ran.ok().then(|| ran.out.trim().to_string()).filter(|v| !v.is_empty())
}

/// Where the daemon's Julia comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Source {
    /// An absolute `SOT_JULIA_BIN`, with the version it gave.
    Bin(Option<String>),
    /// A `SOT_JULIA_BIN` that is not absolute, which the daemon refuses.
    Relative(String),
    /// juliaup's default channel, at this version.
    Up(String),
    /// The PATH julia.
    Path,
}

/// What the floor check reads.
#[derive(Debug, Clone)]
pub(super) struct Facts {
    pub floor: String,
    /// The PATH julia's version: the comm refresh's, and the daemon's when its source is `Path`.
    pub refresh: Option<String>,
    pub source: Source,
    pub juliaup_on_path: bool,
    /// juliaup lists the floor's channel, or the run selected a channel for its steps.
    pub floor_channel: bool,
    /// The run's steps run on a selected channel, not the PATH julia.
    pub selected: bool,
    /// The PATH julia's path, for "ahead of" it.
    pub path_julia: String,
}

/// The check's answer: nothing is left, a step (the install is whole), or a stop before a Julia step runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Judged {
    Ok,
    Step(String),
    Stop(String),
}

fn say(who: &str, v: Option<&str>) -> String {
    match v {
        Some(v) => format!("{who} runs Julia {v}"),
        None => format!("the Julia {who} runs could not be asked for its version"),
    }
}

/// The one line, and the Julia it is about.
pub(super) fn judge(f: &Facts) -> Judged {
    let ok = |v: Option<&str>| v.is_some_and(|v| at_floor(v, &f.floor));
    let daemon = match &f.source {
        Source::Bin(v) => v.clone(),
        Source::Up(v) => Some(v.clone()),
        Source::Path => f.refresh.clone(),
        Source::Relative(_) => None,
    };
    let daemon_low = !ok(daemon.as_deref());
    let mut bad = match &f.source {
        Source::Relative(bin) => format!("SOT_JULIA_BIN={bin} is not an absolute path, which the daemon refuses"),
        _ if daemon_low => say("the daemon", daemon.as_deref()),
        _ => String::new(),
    };
    if f.source != Source::Path && !ok(f.refresh.as_deref()) {
        let r = say("the comm refresh", f.refresh.as_deref());
        bad = if bad.is_empty() { r } else { format!("{bad} and {r}") };
    }
    if bad.is_empty() {
        return Judged::Ok;
    }
    let floor = &f.floor;
    let fix = match &f.source {
        Source::Relative(_) => "make SOT_JULIA_BIN an absolute path or unset it".to_string(),
        Source::Bin(_) if daemon_low => format!("point SOT_JULIA_BIN at Julia {floor} or later, or unset it"),
        Source::Up(_) if daemon_low && f.juliaup_on_path => {
            let default = format!("juliaup default {floor}");
            if f.floor_channel {
                default
            } else if cfg!(windows) {
                format!("juliaup add {floor}; {default}")
            } else {
                format!("juliaup add {floor} && {default}")
            }
        }
        Source::Path => format!("install Julia {floor} or later and put it first on PATH"),
        Source::Up(_) if daemon_low => format!("install Julia {floor} or later and put it first on PATH"),
        _ => format!("put a Julia {floor} or later ahead of {} on PATH", if f.path_julia.is_empty() { "julia" } else { &f.path_julia }),
    };
    let line = format!("{bad}, below the {floor} the kernel needs: run  {fix}");
    // Steps that run on the PATH julia cannot pass below the floor, so the run ends before one runs.
    if !f.selected && f.refresh.as_deref().is_some_and(|v| !at_floor(v, floor)) {
        return Judged::Stop(line);
    }
    Judged::Step(line)
}

/// Read the facts for the checkout at `checkout`. `selected` is the channel the run's steps take, if any.
pub(super) fn facts(checkout: &Path, selected: Option<&str>) -> Result<Facts, String> {
    let floor = floor(checkout).ok_or_else(|| format!("{} names no Julia compat", checkout.join("julia/kernel/Project.toml").display()))?;
    let path_julia = which("julia").map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let refresh = if path_julia.is_empty() { None } else { version_of("julia", Some(checkout)) };
    let json = juliaup_json();
    let bin = std::env::var("SOT_JULIA_BIN").unwrap_or_default().trim().to_string();
    let source = if !bin.is_empty() {
        if Path::new(&bin).is_absolute() { Source::Bin(version_of(&bin, None)) } else { Source::Relative(bin) }
    } else if let Some(v) = json.as_ref().and_then(default_version) {
        Source::Up(v)
    } else {
        Source::Path
    };
    let listed = json.as_ref().and_then(|j| j.get("InstalledChannels")?.get(&floor)).is_some();
    Ok(Facts {
        floor,
        refresh,
        source,
        juliaup_on_path: cmd::on_path("juliaup"),
        floor_channel: selected.is_some() || listed,
        selected: selected.is_some(),
        path_julia,
    })
}

/// A program's path on PATH.
pub(super) fn which(name: &str) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat", ""] } else { &[""] };
    std::env::split_paths(&std::env::var_os("PATH")?).find_map(|d| exts.iter().map(|e| d.join(format!("{name}{e}"))).find(|p| p.is_file()))
}

/// A Julia step: `julia [+channel] --startup-file=no <args>`, with `TMPDIR` (and Windows' `TEMP` and `TMP`) in `scratch`, shown as it runs;
/// whether it succeeded.
pub(super) fn step(selected: Option<&str>, scratch: &Path, args: &[&str]) -> bool {
    cmd::shown(&mut step_command(selected, scratch, args)) == Some(0)
}

fn step_command(selected: Option<&str>, scratch: &Path, args: &[&str]) -> Command {
    let mut c = Command::new("julia");
    if let Some(chan) = selected {
        c.arg(format!("+{chan}"));
    }
    c.arg("--startup-file=no").args(args).env("TMPDIR", scratch);
    if cfg!(windows) {
        c.env("TEMP", scratch).env("TMP", scratch);
    }
    c
}

/// The environments a daemon's checkout instantiates, with the code each runs.
pub(super) const ENVS: [(&str, &str); 3] = [
    ("kernel", "using Pkg; Pkg.instantiate()"),
    ("repl", "using Pkg; Pkg.instantiate()"),
    ("pluto", "using Pkg; Pkg.instantiate(); Pkg.precompile(); using Pluto"),
];

const SOURCE_CHECK_BOUND: std::time::Duration = std::time::Duration::from_secs(120);

/// Check the manifest and package entry files using the daemon's Julia, without loading the project.
pub(super) fn check_environments(checkout: &Path) -> Result<(), String> {
    let binary = crate::sidecars::julia::resolve_bin();
    for (env, _) in ENVS {
        let failure = |why: &str| format!("julia/{env}: {why}; rerun this installer to instantiate its packages");
        let (julia, _) = binary.as_ref().map_err(|why| failure(&why.to_string()))?;
        let mut check = Command::new(julia);
        let project = checkout.join("julia").join(env);
        check.args(["--startup-file=no", "--compiled-modules=existing"]).arg(format!("--project={}", project.display()))
            .args(["-e", include_str!("check_sources.jl")]);
        let ran = cmd::output_within(&mut check, SOURCE_CHECK_BOUND);
        if !ran.ok() || ran.out.trim() != "sources present" {
            let reason = ran.err.lines().find_map(|line| line.strip_prefix("SOT-SOURCE-CHECK: "))
                .or_else(|| ran.err.lines().find(|line| !line.trim().is_empty()));
            return Err(failure(reason.unwrap_or("Julia did not confirm package sources")));
        }
    }
    Ok(())
}

/// Instantiate the checkout's Julia environments, a stale untracked `Manifest.toml` dropped first (one that predates a
/// dependency the tag added fails instantiate; a manifest the tag tracks is never touched, which would dirty the
/// read-only checkout). The failures, one line each.
pub(super) fn instantiate(checkout: &Path, selected: Option<&str>, scratch: &Path, repair: bool, say: &dyn Fn(&str)) -> Vec<String> {
    let mut failed = Vec::new();
    for (env, manifest) in stale_manifests(checkout, repair) {
        say(&format!("dropping stale julia/{env}/Manifest.toml (fresh resolve at this tag)"));
        let _ = std::fs::remove_file(&manifest);
    }
    say("instantiating julia envs (first run takes a few minutes)");
    for (env, code) in ENVS {
        let project = format!("--project={}", checkout.join("julia").join(env).display());
        if !step(selected, scratch, &[&project, "-e", code]) {
            failed.push(format!("instantiating julia/{env} failed; run it again"));
        }
    }
    failed
}

/// The untracked manifests a run drops before it instantiates, so a manifest that predates a dependency the tag added
/// cannot fail it. A repair run keeps them: they are this checkout's own resolution, and a repair moves nothing.
pub(super) fn stale_manifests(checkout: &Path, repair: bool) -> Vec<(&'static str, PathBuf)> {
    if repair {
        return Vec::new();
    }
    ENVS.iter()
        .map(|(env, _)| (*env, checkout.join("julia").join(env).join("Manifest.toml")))
        .filter(|(env, m)| m.is_file() && !cmd::output(cmd::git_in(checkout).args(["ls-files", "--error-unmatch", &format!("julia/{env}/Manifest.toml")])).ok())
        .collect()
}

/// The comm step's arguments. `--compiled-modules=no` makes the step read no precompile cache: a cache another process
/// compiled through a path this one cannot stat (an elevated run and the person's `repo\current` junction) would fail it.
/// ShipTools uses only Base, so compiling it from source takes under a second.
fn comm_args(checkout: &Path) -> Vec<String> {
    vec![format!("--project={}", checkout.display()), "--compiled-modules=no".into(), "-e".into(), "using ShipTools; ShipTools.update_comm()".into()]
}

/// Bring the comm install to the checkout: `ShipTools.update_comm()` from the checkout's project.
pub(super) fn update_comm(checkout: &Path, selected: Option<&str>, scratch: &Path) -> bool {
    let args = comm_args(checkout);
    step(selected, scratch, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

#[cfg(test)]
#[path = "julia_tests.rs"]
mod tests;
