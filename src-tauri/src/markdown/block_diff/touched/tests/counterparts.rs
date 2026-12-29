use trunk_git::rev_spec::RevSpec;

use crate::markdown::block_diff::lines::LineDiff;
use crate::markdown::block_diff::touched::counterparts;
use crate::markdown::blocks::{Block, extract_blocks};
use crate::markdown::document::Document;
use crate::repo_path::fixture::REPO;

pub(super) fn counterparts_of(before: &str, after: &str) -> Vec<(usize, usize)> {
    counterparts(
        &LineDiff::new(before, after),
        &blocks_of(before),
        &blocks_of(after),
    )
}

fn blocks_of(markdown: &str) -> Vec<Block> {
    extract_blocks(
        markdown,
        Document {
            repo: &REPO,
            path: &"d.md".into(),
            rev: &RevSpec::Head,
        },
    )
}
