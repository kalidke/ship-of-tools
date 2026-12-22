//! Files mode's file operations: the new-file and delete prompts, a driven reveal, file paths, transfers and listing refreshes.

use super::*;

pub(in crate::ui) mod keys;
mod listing;
mod paths;
mod prompt;
mod replies;
mod reveal;
mod reveal_walk;
mod file_ops;
mod transfer;

pub(in crate::ui) use paths::*;
pub(in crate::ui) use prompt::*;
pub(in crate::ui) use reveal::shown_file_words;
pub(in crate::ui) use reveal_walk::RevealWalk;
pub(in crate::ui) use file_ops::*;

pub(crate) mod download;
