use super::*;
use std::sync::Mutex;

const BOUND: std::time::Duration = std::time::Duration::from_secs(30);

// Env is process-global; serialize the env-mutating tests so they don't
// race each other (other crates' tests run in separate processes).
static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn allowlist_is_verified_bound_not_configured() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
    std::env::remove_var("SOT_WGL_PORT");
    let ports = allowed_proxy_ports();
    // In a process where no server has spawned, the formerly-hardcoded
    // preferred ports are NOT authorized: an unbound preferred port may
    // belong to another USER's process on a shared host, and authorizing
    // it would pipe this user's browser (URL tokens included) to a
    // stranger's server (2026-07-23 shared-host incident).
    assert!(!ports.contains(&1234), "pluto only once READY-parsed");
    assert!(!ports.contains(&1235), "video only when verified-bound");
    assert!(!ports.contains(&1236), "docs only when verified-bound");
    // Nor is 1241, the rights listener's preferred port: it is allowed only once that listener is bound, and a REPL
    // child's served port only once its BrowserView frame announces it (and revoked when the child dies).
    assert!(!ports.contains(&1241), "the rights listener's port only when verified-bound");
    // A random unrelated port is NOT proxyable.
    assert!(!ports.contains(&8080));
    assert!(!ports.contains(&22));
    // NB: no assertion on pool ports (1237–1240) here — the docs pool is
    // allow-listed by ASSIGNED port (pool_assigned_ports, the tightening),
    // which reads the process-global POOL that pages::site's own pool_tests
    // mutate in parallel; asserting emptiness here would race them (codex).
    // The "assigned-only" behavior is covered by pages::site's pool_tests.
    // Similarly no assertion on the video/docs BOUND statics — the bind
    // fallback tests in pages::video/pages::site set them in parallel; the
    // fixed-port absences above are stable (ephemeral binds land ≥32768).
}

#[test]
fn extra_ports_env_widens_allowlist_and_ignores_garbage() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("SOT_PROXY_EXTRA_PORTS", "9000, 9001 ,,notaport,70000,9002");
    let ports = allowed_proxy_ports();
    assert!(ports.contains(&9000));
    assert!(ports.contains(&9001));
    assert!(ports.contains(&9002));
    // "notaport" and "70000" (> u16::MAX) are ignored, not fatal.
    assert!(!ports.contains(&8080));
    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
}

/// The test's receiver calls: a child of generation 1 announces, and its end is generation 1's too.
fn grant(owner: &str, port: u16) {
    allow_browser_port(owner, 1, port).expect("a current generation");
}

fn end(owner: &str) {
    end_browser_ports(owner, 1).expect("a current generation");
}

#[test]
fn browser_ports_record_revoke_and_allowlist() {
    // Unique workspaces + high ports so parallel tests can't collide.
    grant("wsA-test", 45911);
    grant("wsA-test", 45912);
    grant("wsB-test", 45913);
    let ports = allowed_proxy_ports();
    assert!(ports.contains(&45911) && ports.contains(&45912), "wsA announced");
    assert!(ports.contains(&45913), "wsB announced");
    // Revoking one workspace drops exactly its grants.
    end("wsA-test");
    let ports = allowed_proxy_ports();
    assert!(!ports.contains(&45911) && !ports.contains(&45912), "wsA revoked");
    assert!(ports.contains(&45913), "wsB survives wsA's revoke");
    end("wsB-test");
    assert!(!allowed_proxy_ports().contains(&45913));
    // Per-workspace cap: 20 inserts keep at most BROWSER_PORTS_PER_WS.
    for p in 0..20u16 {
        grant("wsCap-test", 46000 + p);
    }
    let n = allowed_proxy_ports().iter().filter(|p| (46000..46020).contains(*p)).count();
    assert!(n <= BROWSER_PORTS_PER_WS, "cap enforced, kept {n}");
    end("wsCap-test");
}

/// An `Allow` from a generation below the one the table holds for its owner is refused and grants nothing.
#[test]
fn a_stale_generation_is_refused_by_the_table() {
    use crate::sidecars::ports::{PortEvent, PortGrants, PortRefused};
    let owner = "wsStale-test".to_string();
    PagesGrants.apply(PortEvent::End { owner: owner.clone(), generation: 6 }).expect("the newer child's start");
    let refused = PagesGrants.apply(PortEvent::Allow { owner: owner.clone(), generation: 5, port: 46101 });
    assert_eq!(refused, Err(PortRefused::Stale { current: 6 }));
    assert!(!allowed_proxy_ports().contains(&46101), "a stale Allow grants nothing");
    PagesGrants.apply(PortEvent::Allow { owner: owner.clone(), generation: 6, port: 46102 }).expect("the current one");
    assert!(allowed_proxy_ports().contains(&46102));
    PagesGrants.apply(PortEvent::End { owner, generation: 6 }).expect("end");
}

/// An `Allow` is acknowledged only if the port stays granted: with the owner's table full, a port the cap would evict
/// at once (the smallest) is refused, and the ports already granted stand.
#[test]
fn an_allow_the_cap_would_evict_at_once_is_refused() {
    use crate::sidecars::ports::{PortEvent, PortGrants, PortRefused};
    let owner = "wsEvict-test".to_string();
    for p in 0..BROWSER_PORTS_PER_WS as u16 {
        PagesGrants.apply(PortEvent::Allow { owner: owner.clone(), generation: 3, port: 47000 + p }).expect("room");
    }
    let refused = PagesGrants.apply(PortEvent::Allow { owner: owner.clone(), generation: 3, port: 46999 });
    assert!(matches!(refused, Err(PortRefused::Failed(_))), "{refused:?}");
    assert!(!allowed_proxy_ports().contains(&46999));
    assert!(allowed_proxy_ports().contains(&47000), "the granted ports stand");
    // A larger port evicts the smallest and stays.
    PagesGrants.apply(PortEvent::Allow { owner: owner.clone(), generation: 3, port: 47100 }).expect("kept");
    assert!(allowed_proxy_ports().contains(&47100) && !allowed_proxy_ports().contains(&47000));
    PagesGrants.apply(PortEvent::End { owner, generation: 3 }).expect("end");
}

/// An older child's `End` is refused and leaves its replacement's grant standing.
#[test]
fn an_older_childs_end_cannot_erase_its_replacements_grant() {
    use crate::sidecars::ports::{PortEvent, PortGrants, PortRefused};
    let owner = "wsOlderEnd-test".to_string();
    PagesGrants.apply(PortEvent::Allow { owner: owner.clone(), generation: 8, port: 46111 }).expect("allow");
    let refused = PagesGrants.apply(PortEvent::End { owner: owner.clone(), generation: 7 });
    assert_eq!(refused, Err(PortRefused::Stale { current: 8 }));
    assert!(allowed_proxy_ports().contains(&46111), "the replacement's grant stands");
    PagesGrants.apply(PortEvent::End { owner, generation: 8 }).expect("end");
    assert!(!allowed_proxy_ports().contains(&46111));
}

/// ADR 0049, User isolation: the proxy's dial to a page port is not inherited by a child the daemon starts.
#[cfg(windows)]
#[tokio::test]
async fn a_proxy_dial_is_not_inheritable() {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Foundation::{GetHandleInformation, HANDLE_FLAG_INHERIT};
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let stream = dial_upstream(port).await.unwrap();
    let mut flags = 0u32;
    // SAFETY: a plain query on a socket this test holds.
    let ok = unsafe { GetHandleInformation(stream.as_raw_socket() as _, &mut flags) };
    assert_ne!(ok, 0, "{}", std::io::Error::last_os_error());
    assert_eq!(flags & HANDLE_FLAG_INHERIT, 0, "the proxy's dial is inheritable");
}

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A localhost echo server standing in for a backend HTTP/WS service.
/// Returns its port; echoes every connection's bytes until EOF.
async fn spawn_echo() -> u16 {
    let l = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            tokio::spawn(async move {
                let (mut r, mut w) = s.split();
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    port
}

fn connect_frame(port: u16) -> Frame {
    Frame::req(
        1,
        op::PROXY_CONNECT,
        serde_json::json!({ "port": port }),
    )
}

/// Read the single `proxy.connect` response frame off the client side.
async fn read_res<R: tokio::io::AsyncRead + Unpin>(r: &mut R) -> serde_json::Value {
    let mut buf = codec::buffered(r);
    let (f, _) = codec::read_frame(&mut buf).await.unwrap();
    f.payload
}

#[tokio::test]
async fn allowed_port_pipes_both_ways_including_after_upgrade() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let echo = spawn_echo().await;
    std::env::set_var("SOT_PROXY_EXTRA_PORTS", echo.to_string());

    let (client, daemon) = tokio::io::duplex(64 * 1024);
    let (dr, dw) = tokio::io::split(daemon);
    let (mut cr, mut cw) = tokio::io::split(client);

    let daemon_fut = handle_proxy_connect(codec::buffered(dr), dw, connect_frame(echo));
    let client_fut = async {
        // ONE buffered reader across the whole client side: reading the
        // res frame may buffer piped bytes past its envelope, so the
        // subsequent payload reads MUST come from the same BufReader or
        // those bytes are lost (the throwaway-reader trap).
        let mut cbuf = codec::buffered(&mut cr);
        let (res, _) = codec::read_frame(&mut cbuf).await.unwrap();
        assert_eq!(res.payload.get("ok").and_then(|v| v.as_bool()), Some(true));
        // Bytes shaped like an HTTP request that then "upgrades" — the
        // pipe carries the whole stream verbatim (the WS-upgrade case).
        cw.write_all(b"GET /ws HTTP/1.1\r\nUpgrade: websocket\r\n\r\n")
            .await
            .unwrap();
        cw.write_all(b"\x81\x05hello").await.unwrap(); // a fake WS frame
        let mut got = vec![0u8; 40]; // the HTTP request bytes above
        cbuf.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"GET /ws HTTP/1.1\r\nUpgrade: websocket\r\n\r\n");
        let mut got2 = vec![0u8; 7];
        cbuf.read_exact(&mut got2).await.unwrap();
        assert_eq!(&got2, b"\x81\x05hello");
        // Real half-close: shutdown() the write half so the daemon's read
        // side sees EOF (a plain `drop(cw)` does NOT — the split read half
        // `cr`/`cbuf` still holds the DuplexStream open, so the daemon's
        // client→upstream copy never completes and the pipe never tears
        // down; a real socket close EOFs, which this models).
        cw.shutdown().await.unwrap();
    };
    let (dres, _) = tokio::time::timeout(BOUND, async { tokio::join!(daemon_fut, client_fut) })
        .await
        .expect("the piped upgrade within BOUND");
    dres.unwrap();

    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
}

#[tokio::test]
async fn disallowed_port_errors_without_piping() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
    let (client, daemon) = tokio::io::duplex(4096);
    let (dr, dw) = tokio::io::split(daemon);
    let (mut cr, _cw) = tokio::io::split(client);
    // 65000 is not a served backend port.
    let daemon_fut = handle_proxy_connect(codec::buffered(dr), dw, connect_frame(65000));
    let client_fut = async {
        let res = read_res(&mut cr).await;
        assert_eq!(res.get("code").and_then(|v| v.as_str()), Some("bad_port"));
    };
    let (dres, _) = tokio::time::timeout(BOUND, async { tokio::join!(daemon_fut, client_fut) })
        .await
        .expect("the refused port within BOUND");
    dres.unwrap();
}

/// A Pluto grant ends with its supervisor: after its release, a request for the former port is refused and the
/// listener on it sees no connection. The case keeps its listener for the whole case: a port it let go may be held
/// by any other socket meanwhile (a sibling test's forked child holds a copy of every descriptor until it execs),
/// and the allowlist judges the port, never the listener on it.
#[tokio::test]
async fn expired_pluto_grant_refuses_its_port() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let grant = crate::sidecars::pluto::Grant::publish(port);
    assert!(allowed_proxy_ports().contains(&port), "setup: the live grant allows the port");
    drop(grant);
    let accepted = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = accepted.clone();
    tokio::spawn(async move {
        while let Ok((_stream, _)) = listener.accept().await {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    });

    let (client, daemon) = tokio::io::duplex(4096);
    let (dr, dw) = tokio::io::split(daemon);
    let (mut cr, _cw) = tokio::io::split(client);
    let daemon_fut = handle_proxy_connect(codec::buffered(dr), dw, connect_frame(port));
    let client_fut = async {
        let res = read_res(&mut cr).await;
        assert_eq!(res.get("code").and_then(|v| v.as_str()), Some("bad_port"));
    };
    let (dres, _) = tokio::time::timeout(BOUND, async { tokio::join!(daemon_fut, client_fut) })
        .await
        .expect("the rebound port's refusal within BOUND");
    dres.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(accepted.load(std::sync::atomic::Ordering::SeqCst), 0, "the listener saw a connection");
}

#[tokio::test]
async fn a_refused_port_is_logged_once_per_streak() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
    let log = sot_platform::test_log::capture();
    let warns = || {
        log.text()
            .lines()
            .filter(|l| l.contains("WARN") && l.contains("port not in allowlist") && l.contains("port=65011"))
            .count()
    };
    let connect = |want: &'static str| async move {
        let (client, daemon) = tokio::io::duplex(4096);
        let (dr, dw) = tokio::io::split(daemon);
        let (mut cr, _cw) = tokio::io::split(client);
        let daemon_fut = handle_proxy_connect(codec::buffered(dr), dw, connect_frame(65011));
        let client_fut = async {
            let res = read_res(&mut cr).await;
            assert_eq!(res.get("code").and_then(|v| v.as_str()), Some(want));
        };
        let (dres, _) = tokio::time::timeout(BOUND, async { tokio::join!(daemon_fut, client_fut) })
            .await
            .expect("the refused-port streak within BOUND");
        dres.unwrap();
    };
    for _ in 0..3 {
        connect("bad_port").await;
    }
    assert_eq!(warns(), 1, "three refusals of one port are one streak");
    // Served again (allowlisted; the dial then fails, which is fine), then refused: a new streak.
    std::env::set_var("SOT_PROXY_EXTRA_PORTS", "65011");
    connect("dial_failed").await;
    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
    connect("bad_port").await;
    assert_eq!(warns(), 2, "a served port starts a new streak");
}

#[tokio::test]
async fn allowed_but_dead_port_reports_dial_failed() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // A socket bound and never listening: a dial to it is refused, and no other test can take the port while it is held.
    let held = tokio::net::TcpSocket::new_v4().unwrap();
    held.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let dead = held.local_addr().unwrap().port();
    assert!(TcpListener::bind(("127.0.0.1", dead)).await.is_err(), "a held port cannot be taken");
    std::env::set_var("SOT_PROXY_EXTRA_PORTS", dead.to_string());
    let (client, daemon) = tokio::io::duplex(4096);
    let (dr, dw) = tokio::io::split(daemon);
    let (mut cr, _cw) = tokio::io::split(client);
    let daemon_fut = handle_proxy_connect(codec::buffered(dr), dw, connect_frame(dead));
    let client_fut = async {
        let res = read_res(&mut cr).await;
        assert_eq!(res.get("code").and_then(|v| v.as_str()), Some("dial_failed"));
    };
    let (dres, _) = tokio::time::timeout(BOUND, async { tokio::join!(daemon_fut, client_fut) })
        .await
        .expect("the dead port's dial failure within BOUND");
    dres.unwrap();
    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
    drop(held);
}

/// The teardown regression (codex): upstream closes (EOF) while the CLIENT
/// keeps its write half open forever. A `join!` teardown would wait for
/// BOTH copies and hang here (the client→upstream copy never sees EOF); the
/// `select!` teardown returns as soon as the upstream→client copy finishes.
/// Asserting handle_proxy_connect returns within a timeout is what catches
/// a regression back to `join!`.
#[tokio::test]
async fn upstream_close_tears_down_without_waiting_for_client() {
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Upstream that EOFs immediately on connect (a server that closed after
    // responding). Drop the accepted socket → the daemon's upstream read
    // sees EOF.
    let l = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            drop(s);
        }
    });
    std::env::set_var("SOT_PROXY_EXTRA_PORTS", port.to_string());

    let (client, daemon) = tokio::io::duplex(4096);
    let (dr, dw) = tokio::io::split(daemon);
    // The client NEVER closes its write half (`_cw` kept alive to scope
    // end), so the client→upstream direction never EOFs — the half-open
    // condition. `_cr` likewise kept so the duplex stays open.
    let (_cr, _cw) = tokio::io::split(client);

    let daemon_fut = handle_proxy_connect(codec::buffered(dr), dw, connect_frame(port));
    let res = tokio::time::timeout(std::time::Duration::from_secs(3), daemon_fut).await;
    assert!(
        res.is_ok(),
        "proxy did not tear down on upstream close while client stayed open (join! leak?)"
    );
    res.unwrap().unwrap();

    std::env::remove_var("SOT_PROXY_EXTRA_PORTS");
    drop(_cr);
    drop(_cw);
}
