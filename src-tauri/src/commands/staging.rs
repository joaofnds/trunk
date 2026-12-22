//! The commands on what is staged, unstaged and discarded.

mod dirty_counts;
mod discard;
mod hunk;
mod lines;
mod stage;
mod status;
mod unstage;

use super::on_repository;

pub use dirty_counts::*;
pub use discard::*;
pub use hunk::*;
pub use lines::*;
pub use stage::*;
pub use status::*;
pub use unstage::*;
