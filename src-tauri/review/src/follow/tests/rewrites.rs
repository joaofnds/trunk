use std::ops::RangeInclusive;

use crate::follow::tests::fixtures::following::line;
use crate::follow::tests::fixtures::rewriting::{
    behind_upstream, on_a_sibling_from_the_same_second,
};
use crate::resolution::OrphanReason;
use crate::reviewdb::follows::Followed;
use crate::target::Target;
use crate::test_review::writing_elsewhere;

#[test]
fn a_thread_follows_its_commit_through_a_pull_with_rebase() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let replayed = repo.pull_with_rebase();

    let moved = repo.follow();

    let followed = repo.thread(&id).thread;
    assert_eq!(moved, 1);
    assert_eq!(followed.target, line(replayed, 5));
    assert!(!followed.stale);
}

#[test]
fn a_reworded_commit_takes_its_threads_by_its_unchanged_changes() {
    let repo = on_a_sibling_from_the_same_second();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let reworded = repo.reword_as("local writes four");

    repo.follow();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target, line(reworded, 4));
    assert!(!followed.stale);
}

#[test]
fn an_amended_commit_kept_in_another_encoding_takes_its_threads() {
    let repo = behind_upstream();
    repo.context
        .set_config(&[("i18n.commitEncoding", "ISO-8859-1")]);
    repo.context.write("subject", b"caf\xe9 adds four");
    repo.git(&["commit", "--quiet", "--amend", "--file", "subject"]);
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let amended = repo.amend_to_hold("one\ntwo\nthree\n4\n");

    repo.follow();

    assert_eq!(repo.thread(&id).thread.target, line(amended, 4));
}

#[test]
fn a_commit_note_follows_its_commit() {
    let repo = behind_upstream();
    let id = repo.comment_on_code(Target::Commit(repo.context.id_of("HEAD")));
    let replayed = repo.pull_with_rebase();

    repo.follow();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target, Target::Commit(replayed));
    assert!(!followed.stale);
}

#[test]
fn a_followed_thread_lists_its_follow_for_its_timeline() {
    let repo = behind_upstream();
    let written_on = repo.context.id_of("HEAD");
    let id = repo.comment_on_line(written_on, 4);
    let replayed = repo.pull_with_rebase();

    repo.follow();

    assert_eq!(
        repo.thread(&id).follows,
        [Followed {
            from: written_on,
            to: replayed,
            created_at: 2_000,
        }]
    );
}

#[test]
fn a_thread_in_an_archived_review_follows_its_commit() {
    let repo = behind_upstream();
    repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let review = repo.only_review().id;
    repo.archive(&review, 1_500);
    let replayed = repo.pull_with_rebase();

    let moved = repo.follow();

    let followed = repo.threads_of(&review).pop().unwrap();
    assert_eq!(moved, 1);
    assert_eq!(followed.thread.target, line(replayed, 5));
}

#[test]
fn a_follow_with_nothing_to_move_waits_for_no_other_writer() {
    let repo = behind_upstream();
    repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let _writer = writing_elsewhere(&repo.context);

    let moved = repo.follow();

    assert_eq!(moved, 0);
}

#[test]
fn a_thread_that_already_moved_down_a_line_keeps_its_line_through_the_next_follow() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 2);
    repo.pull_with_rebase();
    repo.follow();
    let amended = repo.amend_adding("b.txt");

    repo.follow();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target, line(amended, 3));
    assert!(!followed.stale);
}

#[test]
fn a_thread_stored_on_lines_that_are_no_run_follows_and_stays_orphaned() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    repo.store_comments_on(RangeInclusive::new(3, 2));
    let replayed = repo.pull_with_rebase();

    repo.follow();

    assert_eq!(repo.thread(&id).thread.target.commit(), Some(replayed));
    assert_eq!(repo.resolved_commits(), [Err(OrphanReason::LineOutOfRange)]);
}
