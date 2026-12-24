use crate::common::rendered_threads::rendered_threads;
use trunk_review::reviewdb;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::Scope;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{full_file_submission, submission};

/// Captures before 2026-10-06 kept libgit2's newline on every diff line and
/// joined them with another, so a stored excerpt holds an empty line after each.
#[test]
fn a_listed_diff_excerpt_holds_no_empty_line_a_diff_cannot_have() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let doubled = NewThread {
        cached_excerpt: Some("-let x = 1;\n\n+let x = 2;\n\n \n".to_string()),
        ..submission("doubled")
    };
    submit(&store, &canonical, doubled, 1_000).unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert_eq!(
        threads[0].cached_excerpt.as_deref(),
        Some("-let x = 1;\n+let x = 2;\n "),
        "every diff line carries a prefix, so only the empty lines go",
    );
}

#[test]
fn a_whole_file_thread_keeps_none_of_the_file_as_its_excerpt() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let whole = full_file_submission("a\nb\nc", 1, 3, Scope::WholeFile);
    submit(&store, &canonical, whole, 1_000).unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt, None);
}

/// The same doubling reached full-file captures, where an empty line can also
/// be the file's own, so only the range can tell the two shapes apart.
#[test]
fn a_listed_full_file_excerpt_loses_the_doubled_newlines_of_its_capture() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let doubled = full_file_submission("a\n\n\n\n… 3 lines unchanged …\nb\n", 10, 15, Scope::Lines);
    submit(&store, &canonical, doubled, 1_000).unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert_eq!(
        threads[0].cached_excerpt.as_deref(),
        Some("a\n\n… 3 lines unchanged …\nb"),
    );
}

#[test]
fn a_listed_full_file_excerpt_keeps_the_file_s_own_empty_lines() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &store,
        &canonical,
        full_file_submission("a\n\nb", 10, 12, Scope::Lines),
        1_000,
    )
    .unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt.as_deref(), Some("a\n\nb"));
}

/// An anchor arrives over IPC without a validating constructor, so a stored
/// range can run backwards; listing it must not fail.
#[test]
fn a_listed_full_file_excerpt_with_a_reversed_range_keeps_its_stored_text() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &store,
        &canonical,
        full_file_submission("a\n\nb", 12, 10, Scope::Lines),
        1_000,
    )
    .unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt.as_deref(), Some("a\n\nb"));
}

/// A line followed by code rather than an empty one breaks the doubled shape,
/// so the excerpt is the file's own and stays, even where dropping its other
/// empty lines would happen to fit the range.
#[test]
fn a_listed_full_file_excerpt_that_is_not_doubled_throughout_keeps_its_stored_text() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &store,
        &canonical,
        full_file_submission("a\n\nb\nc", 10, 12, Scope::Lines),
        1_000,
    )
    .unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt.as_deref(), Some("a\n\nb\nc"));
}

#[test]
fn a_listed_full_file_excerpt_that_neither_form_fits_keeps_its_stored_text() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &store,
        &canonical,
        full_file_submission("a\n\nb\n", 10, 12, Scope::Lines),
        1_000,
    )
    .unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt.as_deref(), Some("a\n\nb\n"));
}
