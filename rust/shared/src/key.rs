//! The key: one Ed25519 key per joined workspace, made once and kept owner-only.

use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use sha2::{Digest, Sha256};
use sot_platform::host::paths::ensure_private_dir;
use sot_platform::host::{open_regular, write_durable_private};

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
    /// The key in `folder`, made there on first use. Two callers racing the first use can each make one; the daemon
    /// is the one caller.
    pub fn load_or_make(folder: &Path) -> Result<Key, KeyError> {
        let path = folder.join(FILE);
        let io = |e| KeyError::Io(path.clone(), e);
        let bytes = match open_regular(&path) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(MAX_FILE + 1)
                    .read_to_end(&mut bytes)
                    .map_err(io)?;
                bytes
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                ensure_private_dir(folder).map_err(io)?;
                let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
                    .map_err(|_| io(io::Error::other("no random bytes")))?;
                write_durable_private(&path, made.as_ref()).map_err(io)?;
                made.as_ref().to_vec()
            }
            Err(e) => return Err(io(e)),
        };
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

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(<private key withheld>)")
    }
}
