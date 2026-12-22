//! The operation a repository is in the middle of, and the commands that start, continue
//! and end a merge or a rebase.

mod merge;
mod read;
mod rebase;

use super::on_repository;

pub use merge::*;
pub(super) use read::extract_merge_source;
pub use read::*;
pub use rebase::*;
