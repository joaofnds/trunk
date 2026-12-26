use crate::reviewdb::ids::ReviewId;
use crate::test_review::ReviewRepo;

pub(super) fn listed(repo: &ReviewRepo) -> Vec<ReviewId> {
    repo.reviews().into_iter().map(|review| review.id).collect()
}
