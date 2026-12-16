//! The pinned connection: HTTPS to one server whose certificate the invitation names by hash, with every request bounded.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::HeaderMap;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{ring as provider, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::SignatureScheme;
use sha2::{Digest, Sha256};

use crate::Signed;

/// Connecting, TCP and TLS together.
const CONNECT_WITHIN: Duration = Duration::from_secs(3);
/// One call whole, connect to last body byte; the server may hold a read for 25 s of it.
pub const REQUEST_WITHIN: Duration = Duration::from_secs(40);
/// An answer's body, counted as it streams.
pub const MAX_ANSWER: usize = 1 << 20;

/// The SHA-256 of a server's whole certificate, DER bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pin(pub [u8; 32]);

impl Pin {
    pub fn of_certificate(der: &[u8]) -> Pin {
        Pin(Sha256::digest(der).into())
    }
}

/// Why a call failed: a code and a fixed explanation, never the library's text (which can hold the address).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The server showed another certificate than the pinned one, or spoke less than TLS 1.3.
    Tls,
    /// No connection could be made.
    Connect,
    /// The call passed `REQUEST_WITHIN` or the connect bound.
    Timeout,
    /// The answer's body passed `MAX_ANSWER`.
    TooLarge,
    /// The answer was malformed or ended early.
    Protocol,
    /// The address, path or a header cannot be sent.
    Invalid,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Tls => {
                "tls: the server's certificate is not the pinned one, or it does not speak TLS 1.3"
            }
            Error::Connect => "connect: no connection could be made",
            Error::Timeout => "timeout: the call passed its deadline",
            Error::TooLarge => "too_large: the answer passed its size bound",
            Error::Protocol => "protocol: the answer was malformed or ended early",
            Error::Invalid => "invalid: the call cannot be sent",
        })
    }
}

impl StdError for Error {}

/// The server-certificate check: the end-entity certificate is the pin, and the handshake's signature is made by its key.
/// No name, date or chain is checked; the pin replaces them.
#[derive(Debug)]
struct PinVerifier {
    pin: Pin,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for PinVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let seen = Pin::of_certificate(end_entity.as_ref());
        if seen == self.pin {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::PeerIncompatible(
            rustls::PeerIncompatible::Tls12NotOffered,
        ))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// A client for one server. One call is one request: no retry, no redirect, no proxy, no connection kept.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
}

impl Client {
    pub fn new(pin: Pin) -> Result<Client, Error> {
        Client::bounded(pin, REQUEST_WITHIN)
    }

    /// `new` with a shorter whole-call bound, for a test that cannot wait out `REQUEST_WITHIN`.
    pub(crate) fn bounded(pin: Pin, request_within: Duration) -> Result<Client, Error> {
        let provider = Arc::new(provider::default_provider());
        let mut tls = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| Error::Invalid)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(PinVerifier { pin, provider }))
            .with_no_client_auth();
        // A resumed connection shows no certificate, so the pin would go unchecked: every call is a full handshake.
        tls.resumption = rustls::client::Resumption::disabled();
        let http = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(true)
            .http1_only()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .no_proxy()
            .pool_max_idle_per_host(0)
            .connect_timeout(CONNECT_WITHIN)
            .timeout(request_within)
            .build()
            .map_err(|_| Error::Invalid)?;
        Ok(Client { http })
    }

    /// Send a signed request to `addr`, a host and port: the status, headers and body of the answer. It takes the
    /// request by value, so a request is sent once as signed; to send it again, sign it again.
    pub async fn send(
        &self,
        addr: &str,
        signed: Signed,
    ) -> Result<(u16, HeaderMap, Vec<u8>), Error> {
        let headers: Vec<(&str, &str)> = signed
            .headers
            .iter()
            .map(|(n, v)| (*n, v.as_str()))
            .collect();
        self.post(addr, &signed.path, &headers, &signed.body).await
    }

    /// POST `body` to `https://<addr><path>`, `addr` a host and port. The status, headers and body of the answer.
    pub(crate) async fn post(
        &self,
        addr: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<(u16, HeaderMap, Vec<u8>), Error> {
        let url = url(addr, path)?;
        let mut request = self.http.post(url).body(body.to_vec());
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut response = request.send().await.map_err(|e| classify(e, true))?;
        let (status, headers) = (response.status().as_u16(), response.headers().clone());
        let mut answer = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| classify(e, false))? {
            if answer.len() + chunk.len() > MAX_ANSWER {
                return Err(Error::TooLarge);
            }
            answer.extend_from_slice(&chunk);
        }
        Ok((status, headers, answer))
    }
}

/// `https://<addr><path>`, refusing an `addr` that is not exactly a host (a name or an IP address) and a port: nothing
/// in it may change the path, add a user or end the request early, so the path sent is the path the caller signed.
fn url(addr: &str, path: &str) -> Result<reqwest::Url, Error> {
    let port = addr.rsplit_once(':').map(|(_, port)| port.parse::<u16>());
    if addr.contains(['/', '?', '#', '@', '\\'])
        || !matches!(port, Some(Ok(_)))
        || !path.starts_with('/')
    {
        return Err(Error::Invalid);
    }
    let mut url = reqwest::Url::parse(&format!("https://{addr}")).map_err(|_| Error::Invalid)?;
    if url.host_str().is_none_or(str::is_empty) {
        return Err(Error::Invalid);
    }
    url.set_path(path);
    Ok(url)
}

/// A library error becomes a fixed code; its text is dropped. A TLS error is the certificate's or the version's only
/// while the connection is being made (`handshaking`): the pin check, the handshake's signature and the version are
/// all settled before the first byte of the answer, so a later TLS error is a damaged connection, not a changed server.
fn classify(error: reqwest::Error, handshaking: bool) -> Error {
    let mut source: Option<&(dyn StdError + 'static)> = Some(&error);
    while let Some(err) = source {
        if is_tls(err) {
            return if handshaking && error.is_connect() {
                Error::Tls
            } else {
                Error::Protocol
            };
        }
        source = err.source();
    }
    if error.is_timeout() {
        Error::Timeout
    } else if error.is_connect() {
        Error::Connect
    } else if error.is_builder() {
        Error::Invalid
    } else {
        Error::Protocol
    }
}

/// A rustls error, possibly wrapped in the `io::Error`s the connector nests it in.
fn is_tls(err: &(dyn StdError + 'static)) -> bool {
    err.is::<rustls::Error>()
        || err
            .downcast_ref::<std::io::Error>()
            .and_then(|io| io.get_ref())
            .is_some_and(|inner| is_tls(inner))
}
