use super::{current_release, installed_resource, missing_reason};
#[cfg(windows)]
use crate::test_wait::run_within;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::time::Duration;

#[cfg(windows)]
const BOUND: Duration = Duration::from_secs(60);

/// A link at `link` to `target`: a symlink on Unix, a junction on Windows (what the installer makes).
fn link(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        run_within(std::process::Command::new("cmd").arg("/C").arg("mklink").arg("/J").arg(link).arg(target), BOUND).ok();
    }
}

/// `prefix/bin/sotd` beside `prefix/repo/versions/v1/<files>`, `prefix/repo/current` linked to the version.
fn install(files: &[&str]) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let prefix = root.path().canonicalize().unwrap();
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
fn an_installed_binary_finds_a_resource_under_the_links_target_not_under_the_link() {
    let (_root, exe, version) = install(&["julia/repl/Project.toml"]);
    let found = installed_resource(&exe, "julia/repl").unwrap();
    assert!(found.starts_with(&version), "{} is not under {}", found.display(), version.display());
    assert!(found.exists());
}

#[test]
fn an_installed_layout_without_the_resource_names_the_install_path_never_the_build_machines() {
    let (_root, exe, version) = install(&[]);
    let found = installed_resource(&exe, "julia/repl").unwrap();
    assert_eq!(found, version.join("julia/repl"));
    assert!(!found.starts_with(env!("CARGO_MANIFEST_DIR")));
    assert!(!missing_reason(&found).is_empty());
}

#[test]
fn the_legacy_julia_link_serves_when_the_repo_link_lacks_the_resource() {
    let (_root, exe, _version) = install(&[]);
    let prefix = exe.parent().unwrap().parent().unwrap();
    let legacy = prefix.join("legacy");
    std::fs::create_dir_all(legacy.join("julia/repl")).unwrap();
    std::fs::create_dir_all(prefix.join("julia")).unwrap();
    link(&legacy, &prefix.join("julia").join("current"));
    assert_eq!(installed_resource(&exe, "julia/repl").unwrap(), legacy.join("julia/repl"));
}

#[test]
fn a_binary_outside_an_install_is_not_answered_for() {
    let root = tempfile::tempdir().unwrap();
    let dev = root.path().join("target").join("debug");
    std::fs::create_dir_all(&dev).unwrap();
    assert_eq!(installed_resource(&dev.join("sotd"), "julia/repl"), None);
    let bare = root.path().join("bin");
    std::fs::create_dir_all(&bare).unwrap();
    assert_eq!(installed_resource(&bare.join("sotd"), "julia/repl"), None);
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

/// Redirection trust, which a process under sshd has and a desktop process lacks (error 448 on a junction a
/// non-administrator made). The policy is the process's for good, so the check runs in a child of this test binary:
/// the parent builds the install and starts the child on it; the child enforces the policy, shows that the junction
/// cannot be listed, and asks for the resource.
#[cfg(windows)]
#[test]
fn under_enforced_redirection_trust_the_resource_is_still_found_through_the_links_target() {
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
        assert!(found.exists(), "{} is not reachable", found.display());
        return;
    }
    let (_root, exe, _version) = install(&["julia/repl/Project.toml"]);
    run_within(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "host::paths::resource_tests::under_enforced_redirection_trust_the_resource_is_still_found_through_the_links_target", "--nocapture"])
            .env(CHILD, &exe),
        BOUND,
    )
    .ok();
}
