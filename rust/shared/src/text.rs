//! The protocol's text forms (specification sections 1 and 3): lowercase hex, ids, codes and a right's id, each made here.

use std::fmt;

use ring::rand::{SecureRandom, SystemRandom};
use sha2::{Digest, Sha256};

use crate::Pin;

/// Why a request or an invitation cannot be used: a sentence for a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words(pub String);

impl fmt::Display for Words {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Words {}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `N` bytes from exactly `2 * N` lowercase hex digits.
pub(crate) fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != 2 * N || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N], Words> {
    let mut out = [0u8; N];
    SystemRandom::new()
        .fill(&mut out)
        .map_err(|_| Words("this computer gave no random bytes".into()))?;
    Ok(out)
}

/// An id is 32 lowercase hex digits.
pub fn is_id(text: &str) -> bool {
    unhex::<16>(text).is_some()
}

/// A fresh id: 32 hex digits from 16 random bytes. A change's id, a new record's id and an invitation's code are each
/// made by it.
pub fn new_id() -> Result<String, Words> {
    Ok(hex(&random::<16>()?))
}

/// The hash a `code_hash` field holds: the SHA-256 of the code's 32 characters.
pub fn code_hash(code: &str) -> String {
    hex(&Sha256::digest(code))
}

/// A right's id: the first 32 digits of the SHA-256 of `<node id>:<member id>`.
pub fn right_id(node: &str, member: &str) -> String {
    hex(&Sha256::digest(format!("{node}:{member}")))[..32].to_string()
}

impl Pin {
    pub fn to_hex(&self) -> String {
        hex(&self.0)
    }

    pub fn from_hex(text: &str) -> Option<Pin> {
        unhex(text).map(Pin)
    }
}

/// Whether `address` is exactly a host (a name, an IPv4 address or an IPv6 address in brackets) and a port from 1 to
/// 65535: nothing in it may change a path, add a user or end a request early. The one check of an address, for the
/// connection and for the `server` record's list.
pub(crate) fn is_address(address: &str) -> bool {
    let port = address
        .rsplit_once(':')
        .and_then(|(_, port)| port.parse::<u16>().ok());
    if address.contains(['/', '?', '#', '@', '\\']) || port.is_none_or(|p| p == 0) {
        return false;
    }
    reqwest::Url::parse(&format!("https://{address}"))
        .is_ok_and(|url| url.host_str().is_some_and(|host| !host.is_empty()))
}
