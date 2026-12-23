//! The operation a repository is in the middle of, and the commands that start, continue
//! and end a merge or a rebase.

mod get_operation_state;
mod merge_abort;
mod merge_branch_begin;
mod merge_continue;
mod merge_message;
mod rebase_abort;
mod rebase_branch;
mod rebase_continue;
mod rebase_skip;

use super::on_repository;

pub use get_operation_state::*;
pub use merge_abort::*;
pub use merge_branch_begin::*;
pub use merge_continue::*;
pub use merge_message::*;
pub use rebase_abort::*;
pub use rebase_branch::*;
pub use rebase_continue::*;
pub use rebase_skip::*;
