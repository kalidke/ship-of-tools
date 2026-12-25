//! The shared workspace's client (contract: `CLAUDE.md`): the key a person's hub signs with, the HTTPS connection that
//! trusts exactly the server certificate an invitation pins, and the protocol's text forms, request signatures,
//! messages, the invitation, the store a hub keeps between connections, and the link that keeps the store in step with
//! the server.

mod address;
mod invitation;
mod key;
mod link;
mod messages;
mod pin;
mod projects;
mod sign;
mod store;
mod text;

pub use address::{checkout_of, is_folder_address, is_repo_path, owner, repository_address, Owner, Place};
pub use invitation::{Invitation, Offer, Terms};
pub use key::{Key, KeyError};
pub use link::{Link, LinkState, SharedStore, Status};
pub use messages::{
    Change, Changed, Code, Here, Join, Joined, Log, Present, Provenance, Read, ReadAnswer, Record,
    Refusal, Removed, Set, SetResult, Value,
};
pub use pin::{Client, Error, Pin, MAX_ANSWER, REQUEST_WITHIN};
pub use projects::{project_tree, GoalsListed, ListedGoal, ListedNode, ListedPlace, ListedTask, ProjectTree};
pub use sign::{Request, Signed};
pub use store::{needs_revision, settable, Conflict, OwnWork, Refused, Store, StoreError, View};
pub use text::{code_hash, is_id, new_id, right_id, Words};

#[cfg(test)]
mod address_tests;
#[cfg(test)]
mod invite_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod projects_tests;
#[cfg(test)]
mod protocol_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod tests;
