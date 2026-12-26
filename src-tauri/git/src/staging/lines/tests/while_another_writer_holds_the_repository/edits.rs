use crate::test_repo::TestRepository;
use crate::test_repo::histories::one_commit;

pub(super) fn edited() -> TestRepository {
    let repository = one_commit();
    repository.write("file.txt", "changed");

    repository
}
