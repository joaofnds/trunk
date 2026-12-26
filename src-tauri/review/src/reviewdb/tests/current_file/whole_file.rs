use crate::content_pin::Selection;
use crate::reviewdb::threads::Thread;
use crate::test_review::{ReviewRepo, run_of};

fn a_comment_on_all_of(contents: &str) -> ReviewRepo {
    let repo = ReviewRepo::holding(contents);
    repo.comment_on_current_file("a.txt", Selection::WholeFile)
        .unwrap();

    repo
}

fn thread_after_edit(before: &str, after: &str) -> Thread {
    let repo = a_comment_on_all_of(before);
    repo.edit(after);

    repo.recompute_stale();

    repo.only_thread()
}

#[test]
fn a_thread_goes_stale_when_a_line_is_appended() {
    let thread = thread_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\nfour\n");

    assert!(thread.stale);
}

#[test]
fn a_thread_goes_stale_when_the_final_newline_is_removed() {
    let thread = thread_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree");

    assert!(thread.stale);
}

#[test]
fn a_thread_goes_stale_when_the_line_endings_change() {
    let thread = thread_after_edit("one\ntwo\nthree\n", "one\r\ntwo\r\nthree\r\n");

    assert!(thread.stale);
}

#[test]
fn a_stale_thread_still_hangs_above_the_file() {
    let thread = thread_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\nfour\n");

    assert_eq!(thread.resolved_start_line, Some(1));
}

#[test]
fn a_thread_on_an_unchanged_file_is_not_stale() {
    let thread = thread_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\n");

    assert!(!thread.stale);
}

#[test]
fn a_thread_on_an_unchanged_file_ending_in_a_blank_line_is_not_stale() {
    let thread = thread_after_edit("one\ntwo\n\n", "one\ntwo\n\n");

    assert!(!thread.stale);
}

#[test]
fn a_thread_covers_the_file_as_it_reads_at_submit() {
    let repo = a_comment_on_all_of("one\ntwo\nthree\n");

    let pin = repo.only_pin();

    assert_eq!(pin.span, run_of(1..=3).into());
}
