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
mod document;
mod front_matter;
mod legibility;
mod rendering;
mod tokens;
mod word_merge;

#[cfg(test)]
pub(crate) use block_diff::{MarkdownDiff, MarkdownRow, diff_markdown_blocks};
pub(crate) use comments::*;
pub(crate) use diff::*;
pub(crate) use diff_cache::MarkdownDiffCache;
#[cfg(test)]
pub(crate) use diff_request::MarkdownDiffRequest;

#[cfg(test)]
mod tests;
