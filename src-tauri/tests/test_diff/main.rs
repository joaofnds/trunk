//! Diffs of the working tree, the index, a commit and two commits, on a real repository.

mod binary_files;
mod commit_detail;
mod commits;
#[path = "../common/mod.rs"]
mod common;
mod comparisons;
mod fixtures;
mod line_pairing;
mod renames;
mod staged;
mod syntax_colors;
mod unstaged;
mod view_options;
mod word_emphasis;
