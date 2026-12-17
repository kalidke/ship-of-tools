//! The key: one Ed25519 key per joined workspace, made once and kept owner-only.

use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{Ed25519KeyPair, KeyPair};
use sha2::{Digest, Sha256};
use sot_platform::host::paths::ensure_private_dir;
use sot_platform::host::{open_regular, publish_noreplace, write_durable_private};

use crate::text::hex;

/// The key's file in the folder the caller names.
const FILE: &str = "key";
/// The most a key file may hold: an Ed25519 PKCS#8 document is 85 bytes.
const MAX_FILE: u64 = 4096;

/// Why a key could not be loaded or made. The words name the file and carry no key byte.
#[derive(Debug)]
pub enum KeyError {
    /// The file or its folder could not be read or written.
    Io(PathBuf, io::Error),
    /// The file exists and holds no Ed25519 key. It is left as it is: a new key would end the membership it signs for.
    Damaged(PathBuf),
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeyError::Io(path, e) => write!(f, "the key file {} cannot be used: {e}", path.display()),
            KeyError::Damaged(path) => write!(
                f,
                "the key file {} does not hold an Ed25519 key and was left as it is; a new key would end this \
                 computer's membership, so restore the file or rejoin the workspace with a new invitation",
                path.display()
            ),
        }
    }
}

impl std::error::Error for KeyError {}

/// A person's key in one workspace.
pub struct Key {
    pair: Ed25519KeyPair,
}

impl Key {
    /// The key in `folder`, made there on first use. Whatever is at the key's name is loaded or refused, never replaced,
    /// and callers making the key at once all end holding the one that was published.
    pub fn load_or_make(folder: &Path) -> Result<Key, KeyError> {
        let path = folder.join(FILE);
        let bytes = match read(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => make(folder, &path),
            found => found,
        }
        .map_err(|e| KeyError::Io(path.clone(), e))?;
        match Ed25519KeyPair::from_pkcs8(&bytes) {
            Ok(pair) if bytes.len() as u64 <= MAX_FILE => Ok(Key { pair }),
            _ => Err(KeyError::Damaged(path)),
        }
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.pair
            .public_key()
            .as_ref()
            .try_into()
            .expect("an Ed25519 public key is 32 bytes")
    }

    /// The SHA-256 of the public key.
    pub fn id(&self) -> [u8; 32] {
        Sha256::digest(self.public_key()).into()
    }

    /// The public key as the protocol writes it: 64 hex digits.
    pub fn public_key_hex(&self) -> String {
        hex(&self.public_key())
    }

    /// The id as the protocol writes it (its `keyid`): 64 hex digits.
    pub fn id_hex(&self) -> String {
        hex(&self.id())
    }

    /// A key from a seed, for the specification's vectors.
    #[cfg(test)]
    pub(crate) fn from_seed(seed: &[u8; 32]) -> Key {
        Key {
            pair: Ed25519KeyPair::from_seed_unchecked(seed).expect("a 32-byte seed"),
        }
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.pair
            .sign(message)
            .as_ref()
            .try_into()
            .expect("an Ed25519 signature is 64 bytes")
    }
}

/// The file's bytes, to one past the cap.
fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    open_regular(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A new key published at `path` without replacing anything: written under a name of its own, then renamed to `path`
/// by a rename that refuses an existing entry, a link to nothing included. When something is there the key made here
/// is dropped and what is there is read, so a caller that lost a race holds the winner's key.
fn make(folder: &Path, path: &Path) -> io::Result<Vec<u8>> {
    ensure_private_dir(folder)?;
    let rng = SystemRandom::new();
    let key =
        Ed25519KeyPair::generate_pkcs8(&rng).map_err(|_| io::Error::other("no random bytes"))?;
    let mut tag = [0u8; 8];
    rng.fill(&mut tag)
        .map_err(|_| io::Error::other("no random bytes"))?;
    let temp = folder.join(format!("{FILE}.{}.tmp", hex(&tag)));
    write_durable_private(&temp, key.as_ref())?;
    let published = publish_noreplace(&temp, path);
    // After a publish the name is gone; after a refusal this removes the key that lost.
    let _ = std::fs::remove_file(&temp);
    match published {
        Ok(()) => Ok(key.as_ref().to_vec()),
        Err(sot_platform::Error::Io(e)) if e.kind() == io::ErrorKind::AlreadyExists => read(path)
            .map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "a link to nothing is at this name; it was left as it is",
                ),
                _ => e,
            }),
        Err(sot_platform::Error::Io(e)) => Err(publish_error(e)),
        Err(e) => Err(io::Error::other(e.to_string())),
    }
}

/// The error of a failed publication. A file system that cannot rename without replacing (a network file system such
/// as NFS answers "invalid argument" or "not supported") is named as the reason, since the bare error does not say it.
pub(crate) fn publish_error(e: io::Error) -> io::Error {
    match e.kind() {
        io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported => io::Error::new(
            e.kind(),
            format!("{e}: this file system cannot publish a file without replacing one, which a key needs; the state folder must be on a local disk"),
        ),
        _ => e,
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(<private key withheld>)")
    }
}
