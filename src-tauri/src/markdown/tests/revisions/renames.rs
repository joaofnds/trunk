use trunk_git::rev_spec::RevSpec;

use crate::markdown::MarkdownDiffRequest;
use crate::markdown::tests::fixtures::asking_in;

pub(super) fn asking_after_the_rename(repo: &git2::Repository) -> MarkdownDiffRequest {
    MarkdownDiffRequest {
        old_path: Some("old.md".into()),
        ..asking_in(repo, "new.md", RevSpec::Head, RevSpec::Index)
    }
}
