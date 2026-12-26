use crate::reviewdb::tests::fixtures::comments::full_file_comment;
use crate::target::Scope;
use crate::test_review::{Comment, ReviewRepo};

pub(super) fn excerpt_of(comment: Comment) -> Option<String> {
    let repo = ReviewRepo::empty();
    repo.submit(comment, 1_000);

    repo.only_thread().cached_excerpt
}

pub(super) fn excerpt_of_lines(stored: &str, start_line: u32, end_line: u32) -> Option<String> {
    excerpt_of(full_file_comment(
        stored,
        start_line,
        end_line,
        Scope::Lines,
    ))
}
