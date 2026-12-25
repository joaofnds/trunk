//! The commands on what is staged, unstaged and discarded.

mod discard_all;
mod discard_file;
mod discard_files;
mod discard_hunk;
mod discard_lines;
mod is_worktree_dirty;
mod stage_all;
mod stage_file;
mod stage_files;
mod stage_hunk;
mod stage_lines;
mod status;
mod unstage_all;
mod unstage_file;
mod unstage_files;
mod unstage_hunk;
mod unstage_lines;

use super::on_repository;

pub(crate) use discard_all::*;
pub(crate) use discard_file::*;
pub(crate) use discard_files::*;
pub(crate) use discard_hunk::*;
pub(crate) use discard_lines::*;
pub(crate) use is_worktree_dirty::*;
pub(crate) use stage_all::*;
pub(crate) use stage_file::*;
pub(crate) use stage_files::*;
pub(crate) use stage_hunk::*;
pub(crate) use stage_lines::*;
pub use status::*;
pub(crate) use unstage_all::*;
pub(crate) use unstage_file::*;
pub(crate) use unstage_files::*;
pub(crate) use unstage_hunk::*;
pub(crate) use unstage_lines::*;
