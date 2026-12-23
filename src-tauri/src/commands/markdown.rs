//! Markdown files and comments as sanitized HTML, and a file's changes block by block.
//!
//! The rule for which files a render may read is `trunk_git::blob_reader`'s, and the asset
//! URL's form is `crate::asset`'s.

mod block_diff;
mod blocks;
mod comments;
mod diff;
mod diff_cache;
mod diff_request;
mod files;
mod front_matter;
mod legibility;
mod rendering;
mod tokens;
mod word_merge;

pub use block_diff::{DiffRow, MarkdownDiff, diff_markdown_blocks};
pub use comments::*;
pub use diff::*;
pub use diff_cache::MarkdownDiffCache;
pub use diff_request::MarkdownDiffRequest;
pub use files::{read_file_at_from_state, resolve_trunk_asset};

#[cfg(test)]
mod tests;
