//! The commands that resolve a conflicted file.

mod can_take_sides;
mod get_merge_base;
mod get_merge_sides;
mod highlight_merge_output;
mod mark_conflicts_resolved;
mod prepare_mark_resolved;
mod save_merge_result;

use super::on_repository;

pub(crate) use can_take_sides::*;
pub(crate) use get_merge_base::*;
pub(crate) use get_merge_sides::*;
pub(crate) use highlight_merge_output::*;
pub(crate) use mark_conflicts_resolved::*;
pub(crate) use prepare_mark_resolved::*;
pub(crate) use save_merge_result::*;
