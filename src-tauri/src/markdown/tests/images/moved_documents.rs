use trunk_git::rev_spec::RevSpec;

use crate::markdown::tests::fixtures::{ChangedBlock, asking};
use crate::markdown::{MarkdownDiffRequest, diff_markdown_blocks};

pub(super) fn moved(before: &str, after: &str) -> ChangedBlock {
    let request = MarkdownDiffRequest {
        old_path: Some("a/doc.md".into()),
        ..asking("b/doc.md", RevSpec::Head, RevSpec::Index)
    };

    ChangedBlock::only_one_in(&diff_markdown_blocks(before, after, &request).rows)
}
