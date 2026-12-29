use trunk_git::error::Code;

use crate::reviewdb::reviews;
use crate::test_review::{Comment, ReviewRepo};

#[test]
fn a_new_review_is_not_archived() {
    let repo = ReviewRepo::empty();

    let review = repo.create_review();

    assert!(!repo.review(&review).archived);
}

#[test]
fn an_archived_review_reads_archived() {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();

    repo.archive(&review, 2_000);

    assert!(repo.review(&review).archived);
}

#[test]
fn an_unarchived_review_no_longer_reads_archived() {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();
    repo.archive(&review, 2_000);

    repo.store
        .write(|transaction| reviews::unarchive(transaction, &repo.canonical, &review, 3_000))
        .unwrap();

    assert!(!repo.review(&review).archived);
}

#[test]
fn an_archived_review_is_not_visible_to_the_agent_whatever_it_was_sent() {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();
    repo.comment_in(&review, Comment::saying("sent"));

    repo.archive(&review, 2_000);

    assert!(!repo.review(&review).visible_to_agent);
}

#[test]
fn archiving_the_active_review_leaves_the_repo_pointing_at_none() {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();
    repo.switch_to(&review);

    repo.archive(&review, 2_000);

    assert_eq!(repo.active_review(), None);
}

#[test]
fn archiving_another_review_keeps_the_active_one() {
    let repo = ReviewRepo::empty();
    let (active, other) = (repo.create_review(), repo.create_review());
    repo.switch_to(&active);

    repo.archive(&other, 2_000);

    assert_eq!(repo.active_review(), Some(active));
}

#[test]
fn an_archived_review_cannot_be_made_active() {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();
    repo.archive(&review, 2_000);

    let refused = repo
        .refusal_of(|transaction, repo| reviews::set_active_checked(transaction, repo, &review));

    assert_eq!(refused, Code::Archived);
    assert_eq!(repo.active_review(), None);
}

#[test]
fn a_store_from_before_archiving_reads_every_review_unarchived() {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();

    let upgraded = repo.upgraded_from(10);

    assert!(!upgraded.review(&review).archived);
}
