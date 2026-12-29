use crate::contents::StoredContents;
use crate::reviewdb::ids::ReviewId;
use crate::test_review::ReviewRepo;

pub(super) fn a_review() -> (ReviewRepo, ReviewId) {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();
    repo.switch_to(&review);

    (repo, review)
}

pub(super) fn holds_a_batch(repo: &ReviewRepo, review: &ReviewId) -> bool {
    StoredContents::of_review(&repo.store, &repo.canonical, review.clone())
        .unwrap()
        .batch_held
}

pub(super) fn upgraded_unpublished() -> (ReviewRepo, ReviewId) {
    upgraded("false")
}

pub(super) fn upgraded_published() -> (ReviewRepo, ReviewId) {
    upgraded("true")
}

fn upgraded(published: &str) -> (ReviewRepo, ReviewId) {
    let (repo, review) = a_review();
    let thread = repo.comment("a comment");
    repo.reply(&thread);

    let upgraded =
        repo.upgraded_from_rows(11, &format!("UPDATE reviews SET published = {published};"));

    (upgraded, review)
}
