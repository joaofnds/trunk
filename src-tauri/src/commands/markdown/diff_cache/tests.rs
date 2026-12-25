use super::{CAPACITY, MarkdownDiffCache};
use crate::commands::markdown::{MarkdownDiffRequest, diff_markdown_blocks};
use trunk_git::blob_reader::RevSpec;
use trunk_git::commit_id::CommitId;

/// The commit whose id is `digit` over and over.
fn commit(digit: char) -> RevSpec {
    RevSpec::Commit {
        oid: CommitId::repeating(digit),
    }
}

fn between_commits() -> MarkdownDiffRequest {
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

fn keep(cache: &MarkdownDiffCache, request: &MarkdownDiffRequest) {
    cache.keep(request.clone(), &diff_markdown_blocks("a", "b", request));
}

#[test]
fn a_diff_between_two_commits_is_kept() {
    let cache = MarkdownDiffCache::default();

    keep(&cache, &between_commits());

    assert!(cache.get(&between_commits()).is_some());
}

#[test]
fn a_diff_whose_old_side_moves_is_not_kept() {
    let cache = MarkdownDiffCache::default();
    let from_head = MarkdownDiffRequest {
        before_rev: RevSpec::Head,
        ..between_commits()
    };

    keep(&cache, &from_head);

    assert!(cache.get(&from_head).is_none());
}

#[test]
fn a_diff_whose_new_side_moves_is_not_kept() {
    let cache = MarkdownDiffCache::default();
    let to_the_working_tree = MarkdownDiffRequest {
        after_rev: RevSpec::WorkingTree,
        ..between_commits()
    };

    keep(&cache, &to_the_working_tree);

    assert!(cache.get(&to_the_working_tree).is_none());
}

mod a_kept_diff_does_not_answer {
    use super::*;

    fn assert_not_answered(request: &MarkdownDiffRequest) {
        let cache = MarkdownDiffCache::default();
        keep(&cache, &between_commits());

        assert!(cache.get(request).is_none());
    }

    #[test]
    fn a_request_from_another_repository() {
        assert_not_answered(&MarkdownDiffRequest {
            asset_repo: "tailnet://delta/r".into(),
            ..between_commits()
        });
    }

    #[test]
    fn a_request_naming_an_old_path() {
        assert_not_answered(&MarkdownDiffRequest {
            old_path: Some("a.md".into()),
            ..between_commits()
        });
    }

    #[test]
    fn a_request_that_ignores_whitespace() {
        assert_not_answered(&MarkdownDiffRequest {
            ignore_whitespace: true,
            ..between_commits()
        });
    }

    #[test]
    fn a_request_with_other_context() {
        assert_not_answered(&MarkdownDiffRequest {
            context_lines: 1,
            ..between_commits()
        });
    }
}

#[test]
fn a_full_cache_starts_over() {
    let cache = MarkdownDiffCache::default();
    let numbered = |context_lines| MarkdownDiffRequest {
        context_lines,
        ..between_commits()
    };
    let capacity = u32::try_from(CAPACITY).unwrap();
    for number in 0..capacity {
        keep(&cache, &numbered(number));
    }
    assert!(cache.get(&numbered(0)).is_some());

    keep(&cache, &numbered(capacity));

    assert!(cache.get(&numbered(0)).is_none());
    assert!(cache.get(&numbered(capacity)).is_some());
}
