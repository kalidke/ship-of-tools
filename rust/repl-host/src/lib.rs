//! The REPL host (part of sidecars, `CLAUDE.md` beside this folder): the child's recipe, the host, its relay and lane,
//! and the daemon's end of the lane.

pub mod client;
pub mod end_all;
pub mod host;
pub mod recipe;
pub mod relay;
pub mod wire;
