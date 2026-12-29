use trunk_git::commit_id::CommitId;
use trunk_git::rev_spec::RevSpec;

use crate::markdown::diff_cache::MarkdownDiffCache;
use crate::markdown::{MarkdownDiffRequest, diff_markdown_blocks};

pub(super) fn between_commits() -> MarkdownDiffRequest {
    MarkdownDiffRequest {
        repo_path: "/r".into(),
        asset_repo: "/r".into(),
        file_path: "d.md".into(),
        old_path: None,
        before_rev: commit('a'),
        after_rev: commit('b'),
        ignore_whitespace: false,
        context_lines: 3,
    }
}

fn commit(digit: char) -> RevSpec {
    RevSpec::Commit {
        oid: CommitId::repeating(digit),
    }
}

pub(super) fn keep(cache: &MarkdownDiffCache, request: &MarkdownDiffRequest) {
    cache.keep(request.clone(), &diff_markdown_blocks("a", "b", request));
}

pub(super) fn assert_not_answered(request: &MarkdownDiffRequest) {
    let cache = MarkdownDiffCache::default();
    keep(&cache, &between_commits());

    assert!(cache.get(request).is_none());
}
