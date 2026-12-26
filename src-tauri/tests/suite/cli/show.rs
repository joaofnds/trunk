use trunk_review::test_review::Comment;

use crate::cli::fixtures::output::parts_missing_from;
use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn prints_each_thread_with_its_state_and_excerpt() {
    let repo = Reviewed::new();
    repo.comment(
        Comment::saying("please rename this")
            .on_lines("a.txt", 1..=1)
            .quoting("let four = 4;"),
    );

    let document = repo.printed_by(&["show", repo.sent.as_str()]);

    let parts = ["please rename this", "let four = 4;", ": open", "a note"];
    assert_eq!(parts_missing_from(&document, &parts), [""; 0], "{document}");
}

#[test]
fn names_the_file_and_repeats_the_code_of_a_comment_on_the_current_file() {
    let repo = Reviewed::new();
    repo.comment_on_the_first_line();

    let document = repo.printed_by(&["show", repo.sent.as_str()]);

    let parts = ["a.txt:L1-L1", "one"];
    assert_eq!(parts_missing_from(&document, &parts), [""; 0], "{document}");
}

#[test]
fn marks_the_heading_of_a_stale_thread() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_the_first_line();
    repo.mark_stale(&thread);

    let document = repo.printed_by(&["show", repo.sent.as_str()]);

    let heading = document
        .lines()
        .find(|line| line.starts_with('#') && line.contains(thread.as_str()))
        .unwrap();
    assert!(heading.ends_with(" (stale)"), "{heading}");
}

#[test]
fn answers_an_unsent_review_as_nobodys() {
    let repo = Reviewed::new();

    repo.assert_answered_as_nobodys(repo.unsent.as_str(), &["show", repo.unsent.as_str()]);
}
