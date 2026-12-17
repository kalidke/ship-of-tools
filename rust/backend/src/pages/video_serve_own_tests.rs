use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test]
async fn this_accounts_connection_is_served_through_the_real_check() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "test", serve_conn));
    let mut c = TcpStream::connect(addr).await.unwrap();
    c.write_all(format!("GET /nosuchtoken HTTP/1.1\r\nHost: {addr}\r\n\r\n").as_bytes()).await.unwrap();
    let mut buf = [0u8; 128];
    let n = tokio::time::timeout(std::time::Duration::from_secs(5), c.read(&mut buf))
        .await
        .expect("this account's connection must be answered")
        .unwrap();
    let head = String::from_utf8_lossy(&buf[..n]);
    assert!(head.starts_with("HTTP/1.1 404"), "got: {head}");
}

/// The video listener answers a request only when its Host is the literal address `127.0.0.1:<port>` (any port): a
/// request that names a granted token under `localhost`, an IP of another form, or no Host at all is refused 421.
#[tokio::test]
async fn the_video_listener_answers_only_a_host_that_is_a_literal_loopback_address() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("clip.mp4");
    std::fs::write(&file, b"0123456789").unwrap();
    let token = register_video(file).expect("register_video");
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(sot_platform::identity::peer_owner::serve_own(listener, "test", serve_conn));
    let status = |host: Option<String>| {
        let token = token.clone();
        async move {
            let mut c = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            let host = host.map(|h| format!("Host: {h}\r\n")).unwrap_or_default();
            c.write_all(format!("GET /{token} HTTP/1.1\r\n{host}Connection: close\r\n\r\n").as_bytes()).await.unwrap();
            let mut raw = Vec::new();
            tokio::time::timeout(std::time::Duration::from_secs(5), c.read_to_end(&mut raw)).await.expect("closed within 5s").unwrap();
            String::from_utf8_lossy(&raw).split_whitespace().nth(1).unwrap().parse::<u16>().unwrap()
        }
    };
    for host in [Some(format!("localhost:{port}")), Some(format!("127.1:{port}")), Some("127.0.0.1".into()), None] {
        assert_eq!(status(host.clone()).await, 421, "Host {host:?}");
    }
    assert_eq!(status(Some(format!("127.0.0.1:{port}"))).await, 200);
    assert_eq!(status(Some("127.0.0.1:54321".into())).await, 200, "the port a window's proxy listens on");
}
