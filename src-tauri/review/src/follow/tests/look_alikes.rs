use crate::follow::tests::fixtures::following::line;
use crate::follow::tests::fixtures::rewriting::{
    behind_upstream, on_a_sibling_from_the_same_second,
};
use crate::reviewdb;

#[test]
fn a_dropped_commit_never_hands_its_threads_to_a_sibling_from_the_same_second() {
    let repo = on_a_sibling_from_the_same_second();
    let written_on = repo.context.id_of("HEAD");
    let id = repo.comment_on_line(written_on, 4);
    repo.go_back_to(repo.context.id_of("HEAD~1"));

    let moved = repo.follow();

    assert_eq!(moved, 0);
    assert_eq!(repo.thread(&id).thread.target, line(written_on, 4));
}

#[test]
fn a_thread_on_a_review_snapshot_never_follows_a_look_alike_commit() {
    let repo = behind_upstream();
    let snapshot = repo.context.id_of("HEAD");
    repo.store
        .write(|transaction| reviewdb::minted::record(transaction, &repo.canonical, snapshot))
        .unwrap();
    let id = repo.comment_on_line(snapshot, 4);
    repo.pull_with_rebase();

    let moved = repo.follow();

    assert_eq!(moved, 0);
    assert_eq!(repo.thread(&id).thread.target, line(snapshot, 4));
}

#[test]
fn a_commit_with_two_look_alike_copies_keeps_its_threads() {
    let repo = behind_upstream();
    let written_on = repo.context.id_of("HEAD");
    let id = repo.comment_on_line(written_on, 4);
    repo.copy_onto_a_branch_adding(written_on, "b.txt");
    repo.copy_onto_a_branch_adding(written_on, "c.txt");
    repo.go_back_to(repo.context.id_of("HEAD~1"));

    let moved = repo.follow();

    assert_eq!(moved, 0);
    assert_eq!(repo.thread(&id).thread.target, line(written_on, 4));
}

#[test]
fn a_dropped_commit_never_hands_its_threads_to_another_authors_commit() {
    let repo = behind_upstream();
    let written_on = repo.context.id_of("HEAD");
    let id = repo.comment_on_line(written_on, 4);
    repo.amend_as("Mia <mia@example.invalid>");

    let moved = repo.follow();

    assert_eq!(moved, 0);
    assert_eq!(repo.thread(&id).thread.target, line(written_on, 4));
}

#[test]
fn a_dropped_commit_never_hands_its_threads_to_a_commit_from_another_second() {
    let repo = behind_upstream();
    let written_on = repo.context.id_of("HEAD");
    let id = repo.comment_on_line(written_on, 4);
    repo.amend_dated(1_800_000_000);

    let moved = repo.follow();

    assert_eq!(moved, 0);
    assert_eq!(repo.thread(&id).thread.target, line(written_on, 4));
}
