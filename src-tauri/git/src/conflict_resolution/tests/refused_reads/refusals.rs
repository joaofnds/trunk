use crate::conflict_resolution::tests::fixture::read;
use crate::error::Code;
use crate::test_repo::TestRepository;

pub(super) fn refusal(repository: &TestRepository) -> Code {
    read(repository, "file.txt").unwrap_err().code
}
