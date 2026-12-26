use trunk_review::test_review::Comment;

use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn prints_the_reviews_the_agent_was_sent() {
    let repo = Reviewed::new();

    let listed = repo.printed_by(&["list"]);

    assert_eq!(
        listed,
        format!("- {} open \"ready for reading\" (1 thread)\n", repo.sent)
    );
}

#[test]
fn counts_the_threads_of_a_review() {
    let repo = Reviewed::new();
    repo.comment(Comment::saying("another note"));

    let listed = repo.printed_by(&["list"]);

    assert_eq!(
        listed,
        format!("- {} open \"ready for reading\" (2 threads)\n", repo.sent)
    );
}

#[test]
fn says_settled_once_every_sent_thread_is_resolved() {
    let repo = Reviewed::new();
    repo.settle(&repo.note);

    let listed = repo.printed_by(&["list"]);

    assert_eq!(
        listed,
        format!("- {} settled \"ready for reading\" (1 thread)\n", repo.sent)
    );
}

#[test]
fn says_stale_once_every_unresolved_thread_points_at_code_that_is_gone() {
    let repo = Reviewed::new();
    repo.mark_stale(&repo.note);

    let listed = repo.printed_by(&["list"]);

    assert_eq!(
        listed,
        format!("- {} stale \"ready for reading\" (1 thread)\n", repo.sent)
    );
}
