//! Account discovery, the folder-trust record, the awareness env, the launch recipe and the spawn env (backend agents).

pub(crate) mod account_links;
pub(crate) mod accounts;
pub(crate) mod argv;
#[cfg(any(windows, test))]
mod codex;
pub(crate) mod awareness;
pub(crate) mod env;
pub(crate) mod folder_trust;
mod layer;
pub(crate) mod memory;
pub(crate) mod selection;
pub(crate) mod selection_check;
pub(super) mod ops;
pub(crate) mod trust_declaration;

/// Windows Codex has a turn-end mail check but no row skills, selection or idle wake.
pub(crate) const CODEX_TERMINAL_ONLY: bool = cfg!(windows);

#[cfg(test)]
mod support_tests;
