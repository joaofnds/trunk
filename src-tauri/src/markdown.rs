mod block_diff;
mod blocks;
mod code;
mod comments;
mod diff;
mod diff_cache;
mod diff_request;
mod document;
mod front_matter;
mod legibility;
mod mark;
mod rendering;
mod tokens;
mod word_merge;

pub(crate) use block_diff::MarkdownDiff;
#[cfg(test)]
pub(crate) use block_diff::{MarkdownRow, diff_markdown_blocks};
pub(crate) use comments::{comment_on_one_line, render_comment_text};
pub(crate) use diff::diff_markdown_file;
pub(crate) use diff_cache::MarkdownDiffCache;
pub(crate) use diff_request::MarkdownDiffRequest;

#[cfg(test)]
mod tests;
