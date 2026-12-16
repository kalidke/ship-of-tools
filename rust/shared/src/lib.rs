//! The shared workspace's client (contract: `CLAUDE.md`): the key a person's hub signs with, the HTTPS connection that
//! trusts exactly the server certificate an invitation pins, and the protocol's text forms and request signatures.

mod key;
mod pin;
mod sign;
mod text;

pub use key::{Key, KeyError};
pub use pin::{Client, Error, Pin, MAX_ANSWER, REQUEST_WITHIN};
pub use sign::{Request, Signed};
pub use text::{code_hash, is_id, new_code, right_id, Words};

#[cfg(test)]
mod protocol_tests;
#[cfg(test)]
mod tests;
