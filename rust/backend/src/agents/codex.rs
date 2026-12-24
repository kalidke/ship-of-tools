//! Windows Codex runs directly in ConPTY. Never ask the Windows program search
//! (which includes the project folder), cmd or PowerShell to resolve a shim.
use std::ffi::OsStr;
use std::path::PathBuf;

pub(super) fn argv(path: Option<&OsStr>) -> Result<Vec<String>, String> {
    let mut command = resolve(path)?;
    #[cfg(windows)]
    powershell()?;
    command.extend([
        "--dangerously-bypass-approvals-and-sandbox", "--dangerously-bypass-hook-trust",
        "--no-alt-screen", "--no-daemon",
        // Only the cache plugin owns the row events. The bootstrap is a machine prompt.
        "-c", "plugins.sot-comm@sot-local.enabled=false",
        "-c", "plugins.sot-row@sot-local.enabled=true",
        "[sot-comm] Run the sot-session-start skill now using its Windows PowerShell instructions. Take this row's identity only from a successful BOOTSTRAP-ARM line with identity=ok. On failure or mismatch, report the problem in this pane and stop without claiming a handle. Read the HANDOFF file if given before other work, then run comm-poll.sh exactly once and handle the mail.",
    ].map(String::from));
    Ok(command)
}

/// `argv` with conversation `id` resumed: Codex's `resume <id>` stands between the program (npm's script included) and
/// the flags.
pub(super) fn resumed(mut argv: Vec<String>, id: &str) -> Vec<String> {
    let flags = argv.iter().position(|a| a.starts_with("--")).unwrap_or(argv.len());
    argv.insert(flags, id.to_string());
    argv.insert(flags, "resume".to_string());
    argv
}

/// The system shell used to exercise the installed hook commands.
#[cfg(windows)]
pub(super) fn powershell() -> Result<PathBuf, String> {
    std::env::var_os("SystemRoot").map(PathBuf::from)
        .map(|root| root.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .filter(|exe| exe.is_absolute() && exe.is_file())
        .ok_or_else(|| "Codex row hooks require Windows PowerShell 5.1 under SystemRoot. Cannot use pwsh or cmd.".into())
}

/// The program and its leading arguments. Only inspect files, including at workspace.create.
pub(crate) fn resolve(path: Option<&OsStr>) -> Result<Vec<String>, String> {
    let dirs: Vec<_> = std::env::split_paths(path.unwrap_or_default()).filter(|dir| dir.is_absolute()).collect();
    let arg = |p: PathBuf| p.into_os_string().into_string().map_err(|p| format!("Codex path is not Unicode: {p:?}"));
    for dir in &dirs {
        let exe = dir.join("codex.exe");
        if exe.is_file() {
            return Ok(vec![arg(exe)?]);
        }
        if !["codex.cmd", "codex.ps1", "codex"].iter().any(|name| dir.join(name).is_file()) {
            continue;
        }
        let package = dir.join("node_modules/@openai/codex");
        let js = package.join("bin/codex.js");
        let manifest = sot_platform::host::read_regular(&package.join("package.json"), 64 * 1024)
            .ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
        if !js.is_file() || !manifest.is_some_and(|doc| doc["name"] == "@openai/codex"
            && matches!(doc["bin"]["codex"].as_str(), Some("bin/codex.js" | "./bin/codex.js")))
        {
            return Err(format!("unknown Codex layout in {}. Use codex.exe or npm's global folder with node_modules/@openai/codex beside the shim.", dir.display()));
        }
        let node = std::iter::once(dir).chain(&dirs).map(|d| d.join("node.exe")).find(|exe| exe.is_file())
            .ok_or_else(|| format!("Codex in {} needs node.exe beside the npm shim or on the daemon's PATH.", dir.display()))?;
        return Ok(vec![arg(node)?, arg(js)?]);
    }
    Err("Codex not found. Install codex.exe or @openai/codex in an absolute folder on the daemon's PATH.".into())
}

#[cfg(test)]
#[path = "codex_tests.rs"]
mod tests;
