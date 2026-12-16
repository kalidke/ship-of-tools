//! The shared workspace's client (contract: `CLAUDE.md`): the key a person's hub signs with and the HTTPS connection
//! that trusts exactly the server certificate an invitation pins. The protocol's messages come in a later change.

mod key;
mod pin;

pub use key::{Key, KeyError};
pub use pin::{Client, Error, Pin, MAX_ANSWER, REQUEST_WITHIN};

#[cfg(test)]
mod tests;
