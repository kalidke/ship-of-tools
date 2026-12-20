use super::{current_release, installed_resource, missing_reason, resolve, simplify_verbatim};
#[cfg(windows)]
use crate::test_wait::run_within;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::time::Duration;

#[cfg(windows)]
const BOUND: Duration = Duration::from_secs(60);

#[test]
fn codex_without_git_bash_checks_both_the_search_path_and_the_system_installation() {
    let tmp = tempfile::tempdir().unwrap();
    let root = simplify_verbatim(tmp.path().canonicalize().unwrap());
    let bin = root.join("bin");
    let programs = root.join("Program Files");
    std::fs::create_dir(&bin).unwrap();
    std::fs::write(bin.join("codex.exe"), "stub").unwrap();
    let path = std::env::join_paths([Path::new("."), &bin]).unwrap();
    let lookup = || super::git_bash_in(&path, Some(&programs));
    assert_eq!(lookup(), None);
    let git = programs.join("Git");
    std::fs::create_dir_all(git.join("bin")).unwrap();
    std::fs::write(git.join("git-bash.exe"), "").unwrap();
    assert_eq!(lookup(), None);
    let bash = git.join("bin/bash.exe");
    std::fs::write(&bash, "").unwrap();
    assert_eq!(lookup(), Some(bash));
}

#[test]
fn git_bash_comes_from_git_even_with_an_earlier_bash_on_path() {
    let tmp = tempfile::tempdir().unwrap();
    let root = simplify_verbatim(tmp.path().canonicalize().unwrap()).join("Git Tools");
    let cmd = root.join("cmd");
    let bin = root.join("bin");
    let decoy = tmp.path().join("decoy");
    for d in [&cmd, &bin, &decoy] { std::fs::create_dir_all(d).unwrap(); }
    let path = std::env::join_paths([&decoy, &cmd]).unwrap();
    std::fs::write(decoy.join("bash.exe"), "").unwrap();
    std::fs::write(cmd.join("git.exe"), "").unwrap();
    assert_eq!(super::git_bash_in(&path, None), None);
    std::fs::write(bin.join("bash.exe"), "").unwrap();
    assert_eq!(super::git_bash_in(&path, None), Some(bin.join("bash.exe")));
}

#[test]
fn git_bash_on_path_without_git_on_path_skips_launchers_and_incomplete_installs() {
    let tmp = tempfile::tempdir().unwrap();
    let root = simplify_verbatim(tmp.path().canonicalize().unwrap());
    let shim = root.join("shim");
    let decoy = root.join("System32");
    let git = root.join("Git");
    let usr = git.join("usr/bin");
    for d in [&shim, &decoy, &usr] { std::fs::create_dir_all(d).unwrap(); }
    std::fs::write(shim.join("git.exe"), "").unwrap();
    std::fs::write(decoy.join("bash.exe"), "").unwrap();
    std::fs::write(usr.join("bash.exe"), "").unwrap();
    let path = std::env::join_paths([&shim, &decoy, &usr]).unwrap();
    // A bash.exe by itself is not evidence of a Git installation.
    assert_eq!(super::git_bash_in(&path, None), None);
    std::fs::write(git.join("git-bash.exe"), "").unwrap();
    assert_eq!(super::git_bash_in(&path, None), Some(usr.join("bash.exe")));
    let empty = std::ffi::OsStr::new("");
    assert_eq!(super::git_bash_in(empty, Some(&root)), Some(usr.join("bash.exe")));
    assert_eq!(super::git_bash_in(empty, None), None);
    let bin = git.join("bin");
    std::fs::create_dir(&bin).unwrap();
    std::fs::write(bin.join("bash.exe"), "").unwrap();
    assert_eq!(super::git_bash_in(&std::env::join_paths([&decoy, &bin]).unwrap(), None), Some(bin.join("bash.exe")));
}

#[test]
fn git_bash_checks_later_git_installations_and_nested_tool_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let root = simplify_verbatim(tmp.path().canonicalize().unwrap());
    let shim = root.join("shim");
    std::fs::create_dir(&shim).unwrap();
    std::fs::write(shim.join("git.exe"), "").unwrap();
    for tool in ["mingw64", "mingw32", "usr"] {
        let git = root.join(tool);
        let dir = git.join(tool).join("bin");
        let bash = git.join("bin/bash.exe");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir(git.join("bin")).unwrap();
        std::fs::write(dir.join("git.exe"), "").unwrap();
        std::fs::write(&bash, "").unwrap();
        let path = std::env::join_paths([&shim, &dir]).unwrap();
        assert_eq!(super::git_bash_in(&path, None), Some(bash));
    }
}

/// A link at `link` to `target`: a symlink on Unix, a junction on Windows (what the installer makes).
fn link(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    run_within(std::process::Command::new("cmd").arg("/C").arg("mklink").arg("/J").arg(link).arg(target), BOUND).ok();
}

/// `prefix/bin/sotd` beside `prefix/repo/versions/v1/<files>`, `prefix/repo/current` linked to the version.
fn install(files: &[&str]) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let prefix = simplify_verbatim(root.path().canonicalize().unwrap());
    let version = prefix.join("repo").join("versions").join("v1");
    for f in files {
        let p = version.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "x").unwrap();
    }
    std::fs::create_dir_all(&version).unwrap();
    std::fs::create_dir_all(prefix.join("bin")).unwrap();
    link(&version, &prefix.join("repo").join("current"));
    let exe = prefix.join("bin").join("sotd");
    (root, exe, version)
}

#[test]
fn a_link_that_can_be_followed_keeps_the_stable_path() {
    let (_root, exe, _version) = install(&["julia/repl/Project.toml"]);
    let found = installed_resource(&exe, "julia/repl").unwrap();
    assert_eq!(found, exe.parent().unwrap().parent().unwrap().join("repo").join("current").join("julia/repl"));
}

#[test]
fn a_resource_missing_from_an_installed_layout_names_the_path_under_the_links_target_never_the_build_machines() {
    let (_root, exe, version) = install(&[]);
    let found = installed_resource(&exe, "julia/repl").unwrap();
    assert_eq!(found, version.join("julia/repl"));
    assert!(!found.starts_with(env!("CARGO_MANIFEST_DIR")));
    assert!(!missing_reason(&found).is_empty());
}

#[test]
fn only_what_an_install_makes_marks_an_install() {
    let root = tempfile::tempdir().unwrap();
    let dev = root.path().join("target").join("debug");
    std::fs::create_dir_all(&dev).unwrap();
    assert_eq!(installed_resource(&dev.join("sotd"), "julia/repl"), None);
    // A binary copied into a folder named bin, beside folders that are not an install's.
    let bare = root.path().join("home");
    std::fs::create_dir_all(bare.join("bin")).unwrap();
    std::fs::create_dir_all(bare.join("julia")).unwrap();
    std::fs::create_dir_all(bare.join("repo")).unwrap();
    assert_eq!(installed_resource(&bare.join("bin").join("sotd"), "julia/repl"), None);
    // The same folders with an install's versions folder are an install, and one in a folder not named bin is not.
    std::fs::create_dir_all(bare.join("repo").join("versions")).unwrap();
    assert!(installed_resource(&bare.join("bin").join("sotd"), "julia/repl").is_some());
    std::fs::create_dir_all(bare.join("sbin")).unwrap();
    assert_eq!(installed_resource(&bare.join("sbin").join("sotd"), "julia/repl"), None);
}

#[test]
fn the_order_is_the_override_then_the_install_then_the_compile_time_folder_outside_an_install() {
    let (_root, exe, _version) = install(&["julia/repl/Project.toml"]);
    let over = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(over.path().join("julia/repl")).unwrap();
    let stable = installed_resource(&exe, "julia/repl").unwrap();
    assert_eq!(resolve(Some(over.path().as_os_str()), Some(&exe), "julia/repl"), over.path().join("julia/repl"));
    let missing = over.path().join("absent");
    assert_eq!(resolve(Some(missing.as_os_str()), Some(&exe), "julia/repl"), stable);
    assert_eq!(resolve(None, Some(&exe), "julia/repl"), stable);
    let outside = over.path().join("target").join("debug").join("sotd");
    let compiled = resolve(None, Some(&outside), "julia/repl");
    assert!(compiled.starts_with(env!("CARGO_MANIFEST_DIR")));
    assert_eq!(resolve(None, None, "julia/repl"), compiled);
}

#[test]
fn a_relative_link_target_is_taken_against_the_links_folder_and_a_plain_folder_is_its_own_release() {
    let root = tempfile::tempdir().unwrap();
    let repo = root.path().join("repo");
    std::fs::create_dir_all(repo.join("versions/v1")).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("versions/v1", repo.join("current")).unwrap();
        assert_eq!(current_release(&repo.join("current")).unwrap(), repo.join("versions/v1"));
    }
    let plain = root.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(current_release(&plain).unwrap(), plain);
    assert_eq!(current_release(&root.path().join("absent")), None);
}

/// Redirection trust, which a process under sshd has on a computer that enforces it and a desktop process lacks (error
/// 448 on a junction a non-administrator made). The policy is the process's for good, so the check runs in a child of
/// this test binary: the parent builds the install and starts the child on it; the child enforces the policy, shows
/// that the junction cannot be listed, and asks for the resource, which must be answered under the junction's target.
///
/// Ignored: an administrator's junctions are trusted, so on a hosted runner (an administrator) the junction is still
/// followed and the child's precondition fails; no run has passed it yet. Run it by hand under a non-administrator
/// account: `cargo test -p sot-platform --features test-support --lib -- --ignored --exact
/// host::paths::resource_tests::under_enforced_redirection_trust_the_resource_is_found_under_the_links_target`.
#[cfg(windows)]
#[test]
#[ignore = "needs a non-administrator account, whose junctions redirection trust refuses"]
fn under_enforced_redirection_trust_the_resource_is_found_under_the_links_target() {
    const CHILD: &str = "SOT_TEST_REDIRECTION_TRUST_EXE";
    if let Some(exe) = std::env::var_os(CHILD) {
        let exe = PathBuf::from(exe);
        let flags: u32 = 1; // EnforceRedirectionTrust
        let set = unsafe {
            windows_sys::Win32::System::Threading::SetProcessMitigationPolicy(
                windows_sys::Win32::System::Threading::ProcessRedirectionTrustPolicy,
                std::ptr::from_ref(&flags).cast(),
                std::mem::size_of::<u32>(),
            )
        };
        assert_ne!(set, 0, "the policy was not set: {}", std::io::Error::last_os_error());
        let current = exe.parent().unwrap().parent().unwrap().join("repo").join("current");
        let through = std::fs::read_dir(current.join("julia")).unwrap_err();
        assert_eq!(through.raw_os_error(), Some(448), "the junction was traversed: {through}");
        let found = installed_resource(&exe, "julia/repl").unwrap();
        assert!(!found.starts_with(&current) && found.exists(), "{} is not under the target", found.display());
        return;
    }
    let (_root, exe, _version) = install(&["julia/repl/Project.toml"]);
    run_within(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "host::paths::resource_tests::under_enforced_redirection_trust_the_resource_is_found_under_the_links_target", "--nocapture"])
            .env(CHILD, &exe),
        BOUND,
    )
    .ok();
}
