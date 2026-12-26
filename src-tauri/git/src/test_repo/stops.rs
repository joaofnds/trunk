use super::{TestRepository, stage};
use crate::operation::in_progress::OperationKind;

/// A merge of `feature` into `main` that stopped on `file.txt`, which holds
/// `main content` on one side and `feature content` on the other.
pub(crate) fn merge_stopped_on_a_conflict() -> TestRepository {
    TestRepository::builder()
        .with_a_conflict_over("file.txt")
        .build()
}

pub(crate) fn resolve(repository: &TestRepository) {
    stage(&repository.repo(), &[("file.txt", "resolved")]);
}

pub(crate) fn is_rebasing(repository: &TestRepository) -> bool {
    OperationKind::under_way(&repository.repo()) == Some(OperationKind::Rebase)
}
