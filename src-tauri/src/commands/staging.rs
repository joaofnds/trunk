//! The commands on what is staged, unstaged and discarded.

mod dirty_counts;
mod discard_all;
mod discard_file;
mod discard_files;
mod discard_hunk;
mod discard_lines;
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

pub use dirty_counts::*;
pub use discard_all::*;
pub use discard_file::*;
pub use discard_files::*;
pub use discard_hunk::*;
pub use discard_lines::*;
pub use stage_all::*;
pub use stage_file::*;
pub use stage_files::*;
pub use stage_hunk::*;
pub use stage_lines::*;
pub use status::*;
pub use unstage_all::*;
pub use unstage_file::*;
pub use unstage_files::*;
pub use unstage_hunk::*;
pub use unstage_lines::*;
