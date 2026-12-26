use crate::test_repo::histories::one_commit;
use crate::test_repo::{TestRepository, stage};

pub(super) fn with_a_file_staged() -> TestRepository {
    let repository = one_commit();
    stage(&repository.repo(), &[("new.txt", "new")]);

    repository
}
