//! What a Julia child the daemon starts carries with it: its own temporary folder, its display, its stderr tail, and the
//! Julia the daemon resolves for it (`child`, `julia`). The kernel, the REPL and Pluto use it; it calls nothing of the daemon's.

pub mod child;
pub mod julia;

#[cfg(feature = "test-support")]
pub mod test_support;
