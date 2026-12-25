//! Depends on neither Tauri nor the review domain.

pub mod blob_reader;
pub mod branch;
pub mod branch_name;
pub mod calendar;
pub mod checkout;
pub mod child;
pub mod commit;
pub mod commit_id;
pub mod conflict_stop;
pub mod conflicted_file;
pub mod diff;
pub mod editor;
pub mod environment;
pub mod error;
pub mod fetch;
pub mod file_mode;
mod filter_list;
pub mod git_file;
pub mod git_path;
pub mod graph;
pub mod graph_input;
pub mod head;
pub mod history_start;
mod index_change;
pub mod index_entry;
#[cfg(any(test, feature = "test-util"))]
pub mod layout_dump;
pub mod line_origin;
#[cfg(target_os = "macos")]
pub mod macos_metadata;
pub mod message_comments;
pub mod mid_operation;
pub mod object_id;
pub mod oid_map;
pub mod operation_heads;
mod patch;
pub mod placement;
pub mod press;
pub mod pull_safety;
pub mod quoted_path;
pub mod rebase_files;
mod ref_map;
pub mod ref_state;
pub mod refs;
pub mod remote_name;
pub mod remote_tracking;
pub mod repository;
pub mod resolve;
pub mod search;
pub mod setting;
pub mod shown_file;
pub mod sparse_checkout;
pub mod staging;
pub mod stash;
pub mod status;
pub mod tag;
pub mod tag_name;
#[cfg(any(test, feature = "test-util"))]
pub mod test_repo;
#[cfg(any(test, feature = "test-util"))]
pub mod test_rows;
#[cfg(test)]
mod test_versions;
pub mod tracked_files;
pub mod tree_entry;
pub mod types;
pub mod undo;
pub mod users_git;
pub mod working_text;
pub mod working_tree_diff;
pub mod worktree;
pub mod write_gate;
