//! Test-only (feature `test-support`): the one answer to where a test puts scratch the product requires to be durable
//! (a session state root, which the daemon refuses on tmpfs or ramfs, ADR 0043 decision 23). `std::env::temp_dir()` is
//! `/tmp` when the caller sets no `TMPDIR`, and a memory filesystem on a computer whose OS mounts `/tmp` so (Ubuntu
//! 26.04 does), so a test that needs such scratch asks here instead of the temp folder. Sockets and runtime folders do
//! not ask: their path length is bound by the socket name limit, and a memory filesystem is right for them.

use std::path::{Path, PathBuf};

/// `std::env::temp_dir()`, unless that is tmpfs or ramfs (Linux; no other OS mounts its temp folder in memory), then
/// `/var/tmp`: the temp folder FHS keeps on disk across a reboot. A caller's `TMPDIR` on a disk is honored. Where a
/// test is run by a gate that checks its `TMPDIR` is empty afterward, the check still holds for what a test puts there.
pub fn durable_temp_dir() -> PathBuf {
    durable_base(std::env::temp_dir())
}

/// [`durable_temp_dir`] for a named temp folder: itself when it is on a disk, else `/var/tmp`.
fn durable_base(temp: PathBuf) -> PathBuf {
    if is_volatile(&temp) {
        PathBuf::from("/var/tmp")
    } else {
        temp
    }
}

/// Whether `dir` is on tmpfs or ramfs, the two filesystems the daemon refuses a state root on. A folder `statfs`
/// cannot read is taken as on a disk: a test that then fails names the cause itself.
#[cfg(target_os = "linux")]
fn is_volatile(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    const TMPFS: i64 = 0x0102_1994;
    const RAMFS: i64 = 0x8584_58F6u32 as i64;
    let Ok(c_dir) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    let mut buf = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `buf` is a valid out-parameter for `statfs(2)`, read only once the call has reported success.
    if unsafe { libc::statfs(c_dir.as_ptr(), buf.as_mut_ptr()) } != 0 {
        return false;
    }
    #[allow(clippy::unnecessary_cast, reason = "`f_type` is i64 on x86_64 and narrower on other Linux targets")]
    let f_type = unsafe { buf.assume_init() }.f_type as i64;
    f_type == TMPFS || f_type == RAMFS
}

#[cfg(not(target_os = "linux"))]
fn is_volatile(_dir: &Path) -> bool {
    false
}

#[cfg(test)]
#[path = "test_scratch_tests.rs"]
mod tests;
