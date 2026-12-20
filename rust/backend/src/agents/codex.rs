//! Windows Codex runs directly in ConPTY. Never ask the Windows program search
//! (which includes the project folder), cmd or PowerShell to resolve a shim.
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub(super) fn argv(path: Option<&OsStr>, cwd: Option<&Path>) -> Result<Vec<String>, String> {
    let mut command = resolve(path, cwd)?;
    command.extend([
        "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
        "--no-alt-screen", "--no-daemon",
        // No session bootstrap yet. Disable both the global work-state and row plugins for this launch.
        "-c", "plugins.sot-comm@sot-local.enabled=false",
        "-c", "plugins.sot-row@sot-local.enabled=false",
    ].map(String::from));
    Ok(command)
}

/// The program and its leading arguments. Only inspect files, including at workspace.create.
fn resolve(path: Option<&OsStr>, cwd: Option<&Path>) -> Result<Vec<String>, String> {
    let project = cwd.map(Path::canonicalize).transpose().map_err(|e| format!("Codex project folder: {e}"))?;
    let dirs: Vec<_> = std::env::split_paths(path.unwrap_or_default()).filter(|dir| dir.is_absolute()).collect();
    let installed = |file: &Path| file.is_file() && project.as_ref().is_none_or(|root|
        file.canonicalize().is_ok_and(|resolved| !resolved.starts_with(root)));
    let arg = |p: PathBuf| p.into_os_string().into_string().map_err(|p| format!("Codex path is not Unicode: {p:?}"));
    for dir in &dirs {
        let exe = dir.join("codex.exe");
        if installed(&exe) {
            return Ok(vec![arg(exe)?]);
        }
        if !["codex.cmd", "codex.ps1", "codex"].iter().any(|name| installed(&dir.join(name))) {
            continue;
        }
        let package = dir.join("node_modules/@openai/codex");
        let js = package.join("bin/codex.js");
        let manifest = sot_platform::host::read_regular(&package.join("package.json"), 64 * 1024)
            .ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
        if !installed(&js) || !manifest.is_some_and(|doc| doc["name"] == "@openai/codex"
            && matches!(doc["bin"]["codex"].as_str(), Some("bin/codex.js" | "./bin/codex.js")))
        {
            return Err(format!("unknown Codex layout in {}. Install codex.exe or the @openai/codex npm package.", dir.display()));
        }
        let node = std::iter::once(dir).chain(&dirs).map(|d| d.join("node.exe")).find(|exe| installed(exe))
            .ok_or_else(|| format!("Codex in {} needs node.exe beside the npm shim or on the daemon's PATH.", dir.display()))?;
        return Ok(vec![arg(node)?, arg(js)?]);
    }
    Err("Codex not found. Install codex.exe or @openai/codex on the daemon's PATH outside the project.".into())
}

#[cfg(test)]
#[path = "codex_tests.rs"]
mod tests;
