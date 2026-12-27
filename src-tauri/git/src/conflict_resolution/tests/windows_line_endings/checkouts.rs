use crate::conflict_resolution::tests::fixture::conflicted_between;
use crate::test_repo::TestRepository;

pub(super) fn checked_out_as(versions: [&str; 3], text: &str) -> TestRepository {
    let repository = conflicted_between(versions);
    repository.write("file.txt", text.replace('\n', "\r\n"));

    repository
}
