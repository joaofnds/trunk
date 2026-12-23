use trunk_review::content_pin::Selection;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::stale;
use trunk_review::submission::{CurrentFileComment, submit_on_current_file};

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::stored::only_thread;

/// A store holding one whole-file comment on `a.txt` as it reads now.
fn a_whole_file_comment_on(contents: &str) -> (TestContext, reviewdb::Store, std::path::PathBuf) {
    let ctx = TestContext::builder()
        .with_file("a.txt", contents)
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::WholeFile,
            text: "about the whole file".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    (ctx, store, canonical)
}

/// The whole-file comment on `before` once `a.txt` reads `after`.
fn whole_file_comment_after_edit(before: &str, after: &str) -> reviewdb::threads::Thread {
    let (ctx, store, canonical) = a_whole_file_comment_on(before);

    std::fs::write(ctx.repo_path().join("a.txt"), after).unwrap();
    stale::recompute(&store, &canonical).unwrap();

    only_thread(&store, &canonical)
}

/// Appending leaves the old content intact as a block, which is the edit a
/// block search alone would miss.
#[test]
fn a_whole_file_current_file_thread_goes_stale_when_a_line_is_appended() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\nfour\n");

    assert!(thread.stale);
}

#[test]
fn a_whole_file_current_file_thread_goes_stale_when_its_final_newline_is_removed() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree");

    assert!(thread.stale);
}

#[test]
fn a_whole_file_current_file_thread_goes_stale_when_its_line_endings_change() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\r\ntwo\r\nthree\r\n");

    assert!(thread.stale);
}

#[test]
fn a_stale_whole_file_current_file_thread_still_hangs_above_the_file() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\nfour\n");

    assert_eq!(thread.resolved_start_line, Some(1));
}

#[test]
fn a_whole_file_current_file_thread_on_an_unchanged_file_is_not_stale() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\n");

    assert!(!thread.stale);
}

#[test]
fn a_whole_file_current_file_thread_on_a_file_ending_in_a_blank_line_is_not_stale() {
    let thread = whole_file_comment_after_edit("one\ntwo\n\n", "one\ntwo\n\n");

    assert!(!thread.stale);
}

#[test]
fn a_whole_file_current_file_thread_covers_the_file_as_it_reads_at_submit() {
    let (_ctx, store, canonical) = a_whole_file_comment_on("one\ntwo\nthree\n");

    stale::recompute(&store, &canonical).unwrap();

    let thread = only_thread(&store, &canonical);
    assert!(!thread.stale);
    assert_eq!(thread.target.content_pin().map(|pin| pin.end_line), Some(3));
}
