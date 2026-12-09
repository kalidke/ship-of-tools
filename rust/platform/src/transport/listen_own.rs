//! The owner-checked local listener (`CLAUDE.md`, guarantee 13): how a process of ours serves a socket or pipe on this
//! box so that only its own OS account reaches it. Unix: [`bind`] refuses a path longer than a socket address holds,
//! replaces a socket file left at the path (never anything else), binds and makes the socket mode 0600, in a folder the
//! caller keeps private; [`admit`] checks an accepted peer's account before a byte is read. Windows: [`bind`] creates
//! the pipe with platform's owner-only descriptor on every instance it makes. [`bind_tokio`] is the same listener for a
//! tokio accept loop. The accept loop is the caller's.

use std::path::{Path, PathBuf};

/// Why a bind failed.
#[derive(Debug, thiserror::Error)]
pub enum BindError {
    /// The path is longer than a socket address holds (Unix), refused by name before the filesystem is touched.
    #[error("the socket path is {} bytes, past what a socket path holds: {}", .0.as_os_str().len(), .0.display())]
    PathTooLong(PathBuf),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// Why an accepted peer was refused before a byte was read (Unix).
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    /// The kernel records the peer as another account.
    #[error("peer is another account")]
    OtherAccount,
    /// The peer's account could not be read; a peer that cannot be read is never admitted.
    #[error("peer credentials: {0:?}")]
    Credentials(std::io::Error),
}

/// Refuse `path` by name when it is longer than `sun_path` holds.
#[cfg(unix)]
pub fn check_path_len(path: &Path) -> Result<(), BindError> {
    use std::os::unix::ffi::OsStrExt;
    // sun_path holds its terminating NUL.
    // SAFETY: sockaddr_un is plain data, for which all zero bytes is a valid value; only its field's size is read.
    let max = std::mem::size_of_val(&unsafe { std::mem::zeroed::<libc::sockaddr_un>() }.sun_path) - 1;
    if path.as_os_str().as_bytes().len() > max {
        return Err(BindError::PathTooLong(path.to_path_buf()));
    }
    Ok(())
}

/// Bind `path`, mode 0600. A socket file already at the path is removed first, since the caller holds what makes the
/// name its own (a fence); anything else there fails the bind. The folder must be private: between the bind and the
/// mode the socket has the process's umask.
#[cfg(unix)]
pub fn bind(path: &Path) -> Result<std::os::unix::net::UnixListener, BindError> {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    check_path_len(path)?;
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.file_type().is_socket() {
            std::fs::remove_file(path)?;
        }
    }
    let listener = std::os::unix::net::UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

/// [`bind`] for a tokio accept loop: the same socket, nonblocking, registered with the caller's runtime.
#[cfg(unix)]
pub fn bind_tokio(path: &Path) -> Result<tokio::net::UnixListener, BindError> {
    let listener = bind(path)?;
    listener.set_nonblocking(true)?;
    Ok(tokio::net::UnixListener::from_std(listener)?)
}

/// Admit an accepted peer, a std or a tokio stream, only when the kernel records it as `own_uid`, before a byte of it is
/// read.
#[cfg(unix)]
pub fn admit(stream: &impl std::os::unix::io::AsRawFd, own_uid: u32) -> Result<(), Refused> {
    match peer_euid(stream.as_raw_fd()) {
        Ok(uid) if uid == own_uid => Ok(()),
        Ok(_) => Err(Refused::OtherAccount),
        Err(e) => Err(Refused::Credentials(e)),
    }
}

#[cfg(unix)]
fn peer_euid(fd: std::os::unix::io::RawFd) -> std::io::Result<u32> {
    #[cfg(target_os = "linux")]
    return crate::identity::challenge_unix::peer_credentials(fd).map(|c| c.uid);
    #[cfg(target_os = "macos")]
    return crate::identity::challenge_macos::peer_euid(fd);
}

/// The pipe listener [`bind`] makes on Windows.
#[cfg(windows)]
pub type PipeListener = interprocess::os::windows::named_pipe::PipeListener<
    interprocess::os::windows::named_pipe::pipe_mode::Bytes,
    interprocess::os::windows::named_pipe::pipe_mode::Bytes,
>;

/// The pipe listener [`bind_tokio`] makes on Windows.
#[cfg(windows)]
pub type TokioPipeListener = interprocess::os::windows::named_pipe::tokio::PipeListener<
    interprocess::os::windows::named_pipe::pipe_mode::Bytes,
    interprocess::os::windows::named_pipe::pipe_mode::Bytes,
>;

/// Create the pipe `path` with the owner-only descriptor on every instance the listener makes.
#[cfg(windows)]
pub fn bind(path: &Path) -> Result<PipeListener, BindError> {
    use interprocess::os::windows::named_pipe::pipe_mode::Bytes;
    #[allow(clippy::disallowed_methods, reason = "listener: an owner-only DACL on every instance")]
    owner_only(path, |options| options.create_duplex::<Bytes>())
}

/// [`bind`] for a tokio accept loop, with the same descriptor on every instance.
#[cfg(windows)]
pub fn bind_tokio(path: &Path) -> Result<TokioPipeListener, BindError> {
    use interprocess::os::windows::named_pipe::pipe_mode::Bytes;
    #[allow(clippy::disallowed_methods, reason = "listener: an owner-only DACL on every instance")]
    owner_only(path, |options| options.create_tokio_duplex::<Bytes>())
}

/// The pipe `path`'s options with the owner-only descriptor, handed to `create`.
#[cfg(windows)]
fn owner_only<L>(
    path: &Path,
    create: impl FnOnce(&interprocess::os::windows::named_pipe::PipeListenerOptions<'_>) -> std::io::Result<L>,
) -> Result<L, BindError> {
    use interprocess::os::windows::named_pipe::PipeListenerOptions;
    use interprocess::os::windows::security_descriptor::{AsSecurityDescriptorExt as _, BorrowedSecurityDescriptor};
    let text = path
        .to_str()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "the pipe name is not valid Unicode"))?;
    let descriptor = crate::host::owner_protected_pipe_descriptor().map_err(|e| std::io::Error::other(e.to_string()))?;
    // SAFETY: `descriptor` was built by `ConvertStringSecurityDescriptorToSecurityDescriptorW` (self-relative, valid,
    // unaliased) and outlives this call; `to_owned_sd` copies it before it is freed.
    let owned = unsafe { BorrowedSecurityDescriptor::from_ptr(descriptor.as_ptr()) }.to_owned_sd()?;
    let options = PipeListenerOptions::new().path(text).security_descriptor(Some(owned));
    Ok(create(&options)?)
}

#[cfg(all(test, unix))]
#[path = "listen_own_tests.rs"]
mod tests;
