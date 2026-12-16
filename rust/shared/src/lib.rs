//! The shared workspace's client (contract: `CLAUDE.md`): the key a person's hub signs with, the HTTPS connection that
//! trusts exactly the server certificate an invitation pins, and the protocol's text forms, request signatures, messages
//! and the invitation.

mod invitation;
mod key;
mod messages;
mod pin;
mod sign;
mod text;

pub use invitation::Invitation;
pub use key::{Key, KeyError};
pub use messages::{
    Change, Changed, Code, Here, Join, Joined, Present, Provenance, Read, ReadAnswer, Record,
    Refusal, Removed, Set, SetResult, Value,
};
pub use pin::{Client, Error, Pin, MAX_ANSWER, REQUEST_WITHIN};
pub use sign::{Request, Signed};
pub use text::{code_hash, is_id, new_code, right_id, Words};

#[cfg(test)]
mod protocol_tests;
#[cfg(test)]
mod tests;
