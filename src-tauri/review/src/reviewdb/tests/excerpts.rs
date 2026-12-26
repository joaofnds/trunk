use crate::reviewdb::tests::fixtures::comments::full_file_comment;
use crate::target::Scope;
use crate::test_review::{Comment, ReviewRepo};

fn excerpt_of(comment: Comment) -> Option<String> {
    let repo = ReviewRepo::empty();
    repo.submit(comment, 1_000);

    repo.only_thread().cached_excerpt
}

/// Captures before 2026-10-06 kept libgit2's newline on every diff line and
/// joined them with another, so a stored excerpt holds an empty line after each.
/// Every diff line carries a prefix, so an empty one is never part of the diff.
#[test]
fn a_diff_excerpt_loses_the_empty_lines_a_diff_cannot_have() {
    let doubled = Comment::saying("doubled")
        .on_lines("a.txt", 1..=2)
        .quoting("-let x = 1;\n\n+let x = 2;\n\n \n");

    assert_eq!(
        excerpt_of(doubled).as_deref(),
        Some("-let x = 1;\n+let x = 2;\n ")
    );
}

#[test]
fn a_whole_file_thread_keeps_none_of_the_file_as_its_excerpt() {
    let whole = full_file_comment("a\nb\nc", 1, 3, Scope::WholeFile);

    assert_eq!(excerpt_of(whole), None);
}

mod of_the_full_file {
    use super::*;

    fn excerpt_of_lines(stored: &str, start_line: u32, end_line: u32) -> Option<String> {
        excerpt_of(full_file_comment(
            stored,
            start_line,
            end_line,
            Scope::Lines,
        ))
    }

    #[test]
    fn a_doubled_capture_loses_every_second_newline() {
        let excerpt = excerpt_of_lines("a\n\n\n\n… 3 lines unchanged …\nb\n", 10, 15);

        assert_eq!(excerpt.as_deref(), Some("a\n\n… 3 lines unchanged …\nb"));
    }

    #[test]
    fn the_files_own_empty_lines_stay() {
        let excerpt = excerpt_of_lines("a\n\nb", 10, 12);

        assert_eq!(excerpt.as_deref(), Some("a\n\nb"));
    }

    #[test]
    fn a_reversed_range_keeps_its_stored_text() {
        let excerpt = excerpt_of_lines("a\n\nb", 12, 10);

        assert_eq!(excerpt.as_deref(), Some("a\n\nb"));
    }

    #[test]
    fn a_capture_not_doubled_throughout_keeps_its_stored_text() {
        let excerpt = excerpt_of_lines("a\n\nb\nc", 10, 12);

        assert_eq!(excerpt.as_deref(), Some("a\n\nb\nc"));
    }

    #[test]
    fn a_capture_that_neither_form_fits_keeps_its_stored_text() {
        let excerpt = excerpt_of_lines("a\n\nb\n", 10, 12);

        assert_eq!(excerpt.as_deref(), Some("a\n\nb\n"));
    }
}
