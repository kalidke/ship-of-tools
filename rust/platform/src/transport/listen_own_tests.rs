use super::*;

/// The owner listener admits a peer of its own account and refuses one the kernel records as another: the listener here
/// takes another uid for its own, so this process, which connects, reads as a foreign peer.
#[test]
fn listen_own_admits_only_its_own_account() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("own.sock");
    let listener = bind(&path).expect("bind");
    let _peer = std::os::unix::net::UnixStream::connect(&path).expect("connect");
    let (accepted, _) = listener.accept().expect("accept");
    let own = crate::host::state_dir::current_uid();
    assert!(admit(&accepted, own).is_ok(), "a peer of this account is admitted");
    let refused = admit(&accepted, own.wrapping_add(1));
    assert!(
        matches!(refused, Err(Refused::OtherAccount)),
        "a peer read as another account is refused: {refused:?}"
    );
}

/// The tokio listener is the same owner-checked socket for a tokio accept loop: bound mode 0600, a peer of this account is
/// admitted on the tokio stream it accepts, and one read as another account is refused.
#[tokio::test]
async fn the_tokio_listener_admits_only_its_own_account() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("own.sock");
    let listener = bind_tokio(&path).expect("bind");
    let mode = std::fs::metadata(&path).expect("the socket").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "the socket is owner-only");
    let _peer = tokio::net::UnixStream::connect(&path).await.expect("connect");
    let (accepted, _) = listener.accept().await.expect("accept");
    let own = crate::host::state_dir::current_uid();
    assert!(admit(&accepted, own).is_ok(), "a peer of this account is admitted");
    let refused = admit(&accepted, own.wrapping_add(1));
    assert!(matches!(refused, Err(Refused::OtherAccount)), "a peer read as another account is refused: {refused:?}");
}
