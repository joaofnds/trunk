//! The files a commit, a comparison or the working tree changes, and what changed in each.

mod commit_detail;
mod compare_stat;
mod diff_commit_file;
mod diff_compare_file;
mod diff_staged;
mod diff_unstaged;
mod file_version;
mod list_commit_files;
mod list_compare_files;
mod list_tracked_files;
mod open_current_file;

use super::on_repository;

pub use commit_detail::*;
pub use compare_stat::*;
pub use diff_commit_file::*;
pub use diff_compare_file::*;
pub use diff_staged::*;
pub use diff_unstaged::*;
pub use file_version::*;
pub use list_commit_files::*;
pub use list_compare_files::*;
pub use list_tracked_files::*;
pub use open_current_file::*;
