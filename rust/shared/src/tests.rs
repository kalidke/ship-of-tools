//! The key's and the pinned connection's tests. The connection runs against a loopback TLS server of the test's own,
//! hand-written over `tokio-rustls`; its two certificates (`fixtures/`, test keys with no other use) were made once with
//! OpenSSL 3.0: `openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 36500`, each
//! self-signed with its own name, so a server holding one is not the other.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ring::signature::{UnparsedPublicKey, ED25519};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpSocket;
use tokio_rustls::TlsAcceptor;

use crate::{Client, Error, Key, KeyError, Pin, MAX_ANSWER};

const A_PEM: &str = include_str!("fixtures/a.pem");
const A_KEY: &str = include_str!("fixtures/a.key");
const B_PEM: &str = include_str!("fixtures/b.pem");
const B_KEY: &str = include_str!("fixtures/b.key");

// The key.

#[test]
fn a_key_is_made_once_owner_only_and_signs() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("shared").join("w1");
    let first = Key::load_or_make(&folder).unwrap();
    let second = Key::load_or_make(&folder).unwrap();
    assert_eq!(first.public_key(), second.public_key());
    assert_eq!(
        first.id(),
        <[u8; 32]>::from(Sha256::digest(first.public_key()))
    );
    let message = b"a request";
    UnparsedPublicKey::new(&ED25519, first.public_key())
        .verify(message, &second.sign(message))
        .expect("a signature verifies with the public key");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(folder.join("key"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn a_damaged_key_file_is_refused_with_words_and_left_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("key");
    std::fs::write(&path, b"not a key").unwrap();
    let error = Key::load_or_make(dir.path()).unwrap_err();
    assert!(matches!(error, KeyError::Damaged(_)));
    assert!(error.to_string().contains(&path.display().to_string()));
    assert_eq!(std::fs::read(&path).unwrap(), b"not a key");
}

#[test]
fn debug_prints_no_private_byte() {
    let dir = tempfile::tempdir().unwrap();
    let key = Key::load_or_make(dir.path()).unwrap();
    let file = std::fs::read(dir.path().join("key")).unwrap();
    let shown = format!("{key:?}");
    for part in file.chunks(4) {
        let hex: String = part.iter().map(|b| format!("{b:02x}")).collect();
        assert!(!shown.contains(&hex), "Debug shows private bytes: {shown}");
    }
}

// The connection.

fn certificate(pem: &str) -> CertificateDer<'static> {
    CertificateDer::from_pem_slice(pem.as_bytes()).unwrap()
}

fn pin_of(pem: &str) -> Pin {
    Pin::of_certificate(certificate(pem).as_ref())
}

/// What a test server does after it has read one request.
#[derive(Clone)]
enum Then {
    Answer(Vec<u8>),
    Hang,
}

struct Server {
    addr: String,
    /// The application bytes the server read, over all connections.
    read: Arc<Mutex<Vec<u8>>>,
    task: tokio::task::JoinHandle<()>,
}

/// A loopback server that serves one connection: `cert` signing with `key`, over `versions`.
async fn serve(
    cert: &str,
    key: &str,
    versions: &[&'static rustls::SupportedProtocolVersion],
    then: Then,
) -> Server {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![certificate(cert)],
            PrivateKeyDer::from_pem_slice(key.as_bytes()).unwrap(),
        )
        .unwrap();
    listen(config, then).await
}

async fn listen(config: rustls::ServerConfig, then: Then) -> Server {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
    let listener = socket.listen(8).unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let read = Arc::new(Mutex::new(Vec::new()));
    let seen = read.clone();
    let task = tokio::spawn(async move {
        let Ok((tcp, _)) = listener.accept().await else {
            return;
        };
        let Ok(mut tls) = acceptor.accept(tcp).await else {
            return;
        };
        let mut head = Vec::new();
        let mut chunk = [0u8; 4096];
        // The request is read to the end of its head; the tests' bodies are small.
        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
            match tls.read(&mut chunk).await {
                Ok(0) | Err(_) => return,
                Ok(n) => {
                    head.extend_from_slice(&chunk[..n]);
                    seen.lock().unwrap().extend_from_slice(&chunk[..n]);
                }
            }
        }
        match then {
            Then::Answer(body) => {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = tls.write_all(head.as_bytes()).await;
                let _ = tls.write_all(&body).await;
                let _ = tls.shutdown().await;
            }
            Then::Hang => tokio::time::sleep(Duration::from_secs(60)).await,
        }
    });
    Server { addr, read, task }
}

const TLS13: &[&rustls::SupportedProtocolVersion] = &[&rustls::version::TLS13];

async fn post(server: &Server, pin: Pin) -> Result<(u16, Vec<u8>), Error> {
    let client = Client::new(pin).unwrap();
    client
        .post(
            &server.addr,
            "/v1/read",
            &[("content-type", "application/json")],
            b"{\"x\":1}",
        )
        .await
        .map(|(s, _, b)| (s, b))
}

async fn finished(server: Server) -> Vec<u8> {
    tokio::time::timeout(Duration::from_secs(5), server.task)
        .await
        .expect("the server ends")
        .unwrap();
    let read = server.read.lock().unwrap().clone();
    read
}

#[tokio::test]
async fn the_pinned_certificates_server_answers_a_post() {
    let server = serve(A_PEM, A_KEY, TLS13, Then::Answer(b"ok".to_vec())).await;
    let (status, body) = post(&server, pin_of(A_PEM)).await.unwrap();
    assert_eq!((status, body.as_slice()), (200, &b"ok"[..]));
    let read = String::from_utf8(finished(server).await).unwrap();
    assert!(read.starts_with("POST /v1/read HTTP/1.1\r\n"), "{read}");
}

#[tokio::test]
async fn another_certificate_is_refused_before_a_byte_of_the_request() {
    let server = serve(B_PEM, B_KEY, TLS13, Then::Answer(b"ok".to_vec())).await;
    assert_eq!(post(&server, pin_of(A_PEM)).await.unwrap_err(), Error::Tls);
    assert!(finished(server).await.is_empty());
}

#[tokio::test]
async fn the_pinned_certificate_with_another_key_is_refused() {
    // The handshake's signature must verify under the pinned certificate's key, not only the certificate match.
    let provider = rustls::crypto::ring::default_provider();
    let signer = provider
        .key_provider
        .load_private_key(PrivateKeyDer::from_pem_slice(B_KEY.as_bytes()).unwrap())
        .unwrap();
    let forged = rustls::sign::CertifiedKey::new(vec![certificate(A_PEM)], signer);
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(TLS13)
        .unwrap()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(rustls::sign::SingleCertAndKey::from(Arc::new(
            forged,
        ))));
    let server = listen(config, Then::Answer(b"ok".to_vec())).await;
    assert_eq!(post(&server, pin_of(A_PEM)).await.unwrap_err(), Error::Tls);
    assert!(finished(server).await.is_empty());
}

#[tokio::test]
async fn a_tls_12_only_server_is_refused() {
    let server = serve(
        A_PEM,
        A_KEY,
        &[&rustls::version::TLS12],
        Then::Answer(b"ok".to_vec()),
    )
    .await;
    assert_eq!(post(&server, pin_of(A_PEM)).await.unwrap_err(), Error::Tls);
    assert!(finished(server).await.is_empty());
}

#[tokio::test]
async fn an_answer_past_the_bound_is_refused_and_one_at_it_is_not() {
    let server = serve(
        A_PEM,
        A_KEY,
        TLS13,
        Then::Answer(vec![b'x'; MAX_ANSWER + 1]),
    )
    .await;
    assert_eq!(
        post(&server, pin_of(A_PEM)).await.unwrap_err(),
        Error::TooLarge
    );
    let server = serve(A_PEM, A_KEY, TLS13, Then::Answer(vec![b'x'; MAX_ANSWER])).await;
    let (_, body) = post(&server, pin_of(A_PEM)).await.unwrap();
    assert_eq!(body.len(), MAX_ANSWER);
}

#[tokio::test]
async fn a_server_that_never_answers_is_cut_at_the_bound() {
    let server = serve(A_PEM, A_KEY, TLS13, Then::Hang).await;
    let client = Client::bounded(pin_of(A_PEM), Duration::from_millis(600)).unwrap();
    let start = Instant::now();
    let error = client
        .post(&server.addr, "/v1/read", &[], b"{}")
        .await
        .unwrap_err();
    assert_eq!(error, Error::Timeout);
    assert!(start.elapsed() < Duration::from_secs(10));
}
