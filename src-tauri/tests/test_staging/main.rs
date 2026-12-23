//! Staging, unstaging and discarding by the file, the hunk and the line, on a real
//! repository.

mod added_and_deleted_files;
#[path = "../common/mod.rs"]
mod common;
mod concurrent_writers;
mod discarding_all;
mod discarding_files;
mod exact_patches;
mod fixtures;
mod hunks;
mod lines;
mod moved_hunks;
mod path_names;
mod staged_renames;
mod staging_files;
mod status;
mod unstaging_all;
mod unstaging_files;
mod unterminated_last_line;
mod view_options;
mod what_is_left;
