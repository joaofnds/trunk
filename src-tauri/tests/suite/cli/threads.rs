use trunk_git::commit_id::CommitId;
use trunk_review::target::Target;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn prints_a_line_for_each_thread_in_the_order_they_were_left() {
    let repo = Reviewed::new();
    let later = repo.comment(Comment::saying("a later note"));

    let index = repo.printed_by(&["threads", repo.sent.as_str()]);

    assert_eq!(
        index,
        format!(
            "- {} open no target: a note\n- {later} open no target: a later note\n",
            repo.note
        )
    );
}

#[test]
fn prints_only_the_first_line_of_a_comment() {
    let repo = Reviewed::new();
    let thread = repo.comment(Comment::saying(
        "please rename this\nand mind the second line",
    ));

    assert_eq!(
        repo.index_line_of(&thread),
        format!("- {thread} open no target: please rename this")
    );
}

#[test]
fn marks_a_stale_thread() {
    let repo = Reviewed::new();
    repo.mark_stale(&repo.note);

    assert_eq!(
        repo.index_line_of(&repo.note),
        format!("- {} open (stale) no target: a note", repo.note)
    );
}

#[test]
fn keeps_only_the_threads_in_the_state_asked_for() {
    let repo = Reviewed::new();
    let addressed = repo.comment(Comment::saying("addressed"));
    repo.printed_by(&["address", addressed.as_str()]);

    let index = repo.printed_by(&["threads", repo.sent.as_str(), "--state", "addressed"]);

    assert_eq!(
        index,
        format!("- {addressed} addressed no target: addressed\n")
    );
}

#[test]
fn answers_an_unsent_review_as_nobodys() {
    let repo = Reviewed::new();

    repo.assert_answered_as_nobodys(repo.unsent.as_str(), &["threads", repo.unsent.as_str()]);
}

mod locates_a_comment {
    use super::*;

    #[test]
    fn on_lines_of_a_diff_by_its_file_and_lines() {
        let repo = Reviewed::new();
        let thread = repo.comment_on_a_line("please rename this");

        assert_eq!(
            repo.index_line_of(&thread),
            format!("- {thread} open a.txt:3-5: please rename this")
        );
    }

    #[test]
    fn on_lines_of_the_current_file_by_its_file_and_lines() {
        let repo = Reviewed::new();
        let thread = repo.comment_on_the_first_line();

        assert_eq!(
            repo.index_line_of(&thread),
            format!("- {thread} open a.txt:1-1: this constant needs a name")
        );
    }

    #[test]
    fn on_the_whole_current_file_by_its_file_alone() {
        let repo = Reviewed::new();
        let thread = repo.comment_on_the_whole_file();

        assert_eq!(
            repo.index_line_of(&thread),
            format!("- {thread} open a.txt (whole file): split this file up")
        );
    }

    #[test]
    fn on_the_whole_file_of_a_commit_by_its_file_alone() {
        let repo = Reviewed::new();
        let thread = repo.comment_on_the_whole_file_of_a_commit();

        assert_eq!(
            repo.index_line_of(&thread),
            format!("- {thread} open a.txt (whole file): split this file up")
        );
    }

    #[test]
    fn on_a_commit_by_its_short_hash() {
        let repo = Reviewed::new();
        let commit = Target::Commit(CommitId::repeating('c'));
        let thread = repo.comment(Comment::saying("this commit needs a why").on(commit));

        assert_eq!(
            repo.index_line_of(&thread),
            format!("- {thread} open ccccccc: this commit needs a why")
        );
    }
}
