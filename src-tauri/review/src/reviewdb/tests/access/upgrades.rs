use crate::reviewdb::tests::fixtures::newer_store::upgrade_past_this_release;
use crate::test_review::ReviewRepo;

pub(super) fn upgraded_elsewhere() -> ReviewRepo {
    let repo = ReviewRepo::empty();
    upgrade_past_this_release(&repo.context);

    repo
}
