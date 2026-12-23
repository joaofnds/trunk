use super::{CAPACITY, MarkdownDiffCache};
use crate::commands::markdown::{MarkdownDiffRequest, diff_markdown_blocks};
use trunk_git::blob_reader::RevSpec;

/// The commit whose id is `digit` over and over.
fn commit(digit: &str) -> RevSpec {
    RevSpec::Commit {
        oid: digit.repeat(40).parse().unwrap(),
    }
}

fn between_commits() -> MarkdownDiffRequest {
    MarkdownDiffRequest {
        repo_path: "/r".into(),
        asset_repo: "/r".into(),
        file_path: "d.md".into(),
        old_path: None,
        before_rev: commit("a"),
        after_rev: commit("b"),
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
fn a_diff_with_a_side_that_moves_is_not_kept() {
    let moving = [
        MarkdownDiffRequest {
            before_rev: RevSpec::Head,
            ..between_commits()
        },
        MarkdownDiffRequest {
            after_rev: RevSpec::WorkingTree,
            ..between_commits()
        },
    ];

    for request in moving {
        let cache = MarkdownDiffCache::default();

        keep(&cache, &request);

        assert!(cache.get(&request).is_none(), "{request:?}");
    }
}

#[test]
fn a_kept_diff_answers_only_the_same_request() {
    let cache = MarkdownDiffCache::default();
    keep(&cache, &between_commits());

    let others = [
        MarkdownDiffRequest {
            asset_repo: "tailnet://delta/r".into(),
            ..between_commits()
        },
        MarkdownDiffRequest {
            old_path: Some("a.md".into()),
            ..between_commits()
        },
        MarkdownDiffRequest {
            ignore_whitespace: true,
            ..between_commits()
        },
        MarkdownDiffRequest {
            context_lines: 1,
            ..between_commits()
        },
    ];

    for other in others {
        assert!(cache.get(&other).is_none(), "{other:?}");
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
