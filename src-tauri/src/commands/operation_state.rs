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

pub(crate) use get_operation_state::*;
pub(crate) use merge_abort::*;
pub(crate) use merge_branch_begin::*;
pub(crate) use merge_continue::*;
pub(crate) use merge_message::*;
pub(crate) use rebase_abort::*;
pub(crate) use rebase_branch::*;
pub(crate) use rebase_continue::*;
pub(crate) use rebase_skip::*;
