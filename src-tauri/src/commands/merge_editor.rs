//! The commands that resolve a conflicted file.

mod get_merge_base;
mod get_merge_sides;
mod highlight_merge_output;
mod mark_conflicts_resolved;
mod prepare_mark_resolved;
mod save_merge_result;

use super::on_repository;

pub use get_merge_base::*;
pub use get_merge_sides::*;
pub use highlight_merge_output::*;
pub use mark_conflicts_resolved::*;
pub use prepare_mark_resolved::*;
pub use save_merge_result::*;
