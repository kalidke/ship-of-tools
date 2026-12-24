//! Account discovery, the folder-trust record, the awareness env, the launch recipe and the spawn env (backend agents).

pub(crate) mod account_links;
pub(crate) mod accounts;
pub(crate) mod argv;
#[cfg(any(windows, test))]
pub(crate) mod codex;
pub(crate) mod awareness;
pub(crate) mod conversation;
pub(crate) mod env;
pub(crate) mod folder_trust;
mod layer;
pub(crate) mod memory;
pub(crate) mod selection;
pub(crate) mod selection_check;
pub(super) mod ops;
pub(crate) mod trust_declaration;

/// Windows Codex still needs the host-specific guards in the agents contract.
pub(crate) const CODEX_TERMINAL_ONLY: bool = cfg!(windows);

#[cfg(test)]
mod support_tests;
