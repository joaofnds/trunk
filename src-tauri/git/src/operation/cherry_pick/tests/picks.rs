use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::operation::cherry_pick::start;
use crate::operation::conflict_stop::Outcome;
use crate::test_repo::TestRepository;

pub(super) fn pick_feature(repository: &TestRepository) -> Result<Outcome, TrunkError> {
    start(&repository.repo(), repository.id_of("feature"), on_path)
}

/// `feature` and `main`, the branch HEAD is on, made the same change.
pub(super) fn with_the_same_change_on_both() -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "changed")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "changed")
        .with_commit("Same change on main")
        .build()
}
