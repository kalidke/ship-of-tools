//! The shared workspace's client (contract: `CLAUDE.md`): the key a person's hub signs with, the HTTPS connection that
//! trusts exactly the server certificate an invitation pins, and the protocol's text forms, request signatures,
//! messages, the invitation, and the store a hub keeps between connections.

mod invitation;
mod key;
mod messages;
mod pin;
mod sign;
mod store;
mod text;

pub use invitation::Invitation;
pub use key::{Key, KeyError};
pub use messages::{
    Change, Changed, Code, Here, Join, Joined, Present, Provenance, Read, ReadAnswer, Record,
    Refusal, Removed, Set, SetResult, Since, Value,
};
pub use pin::{Client, Error, Pin, MAX_ANSWER, REQUEST_WITHIN};
pub use sign::{Request, Signed};
pub use store::{Conflict, Refused, Store, StoreError, Waiting};
pub use text::{code_hash, is_id, new_id, right_id, Words};

#[cfg(test)]
mod protocol_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod tests;
