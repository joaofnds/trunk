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
pub(crate) use compare_stat::*;
pub(crate) use diff_commit_file::*;
pub(crate) use diff_compare_file::*;
pub(crate) use diff_staged::*;
pub(crate) use diff_unstaged::*;
pub(crate) use file_version::*;
pub(crate) use list_commit_files::*;
pub(crate) use list_compare_files::*;
pub(crate) use list_tracked_files::*;
pub(crate) use open_current_file::*;
