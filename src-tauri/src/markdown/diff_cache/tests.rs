mod requests;

use trunk_git::rev_spec::RevSpec;

use super::{CAPACITY, MarkdownDiffCache};
use crate::markdown::MarkdownDiffRequest;
use requests::{between_commits, keep};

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
    use super::requests::assert_not_answered;
    use super::*;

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
