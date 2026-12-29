use trunk_git::rev_spec::RevSpec;

use crate::markdown::block_diff::folding::Window;
use crate::markdown::block_diff::leaf_diff::LeafDiff;
use crate::markdown::block_diff::lines::{ChangedLines, Side, Sides};
use crate::markdown::blocks::{Container, Content, extract_blocks};
use crate::markdown::document::Document;
use crate::repo_path::fixture::REPO;

pub(super) fn list(markdown: &str) -> Container {
    let block = extract_blocks(
        markdown,
        Document {
            repo: &REPO,
            path: &"d.md".into(),
            rev: &RevSpec::Head,
        },
    )
    .remove(0);
    match block.content {
        Content::Leaves(container) => container,
        Content::Whole { .. } | Content::Code(_) => panic!("a list has leaves"),
    }
}

pub(super) fn kept_with_no_changed_line(before: &str, after: &str) -> Option<Vec<bool>> {
    let (before, after) = (list(before), list(after));
    let nothing = || ChangedLines::from_iter([]);
    let window = Window {
        changed: &Sides {
            before: nothing(),
            after: nothing(),
        },
        context_lines: 0,
    };

    window.leaves_kept(&LeafDiff::new(&before, &after), Side::After)
}
