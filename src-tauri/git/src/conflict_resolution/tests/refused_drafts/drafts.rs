use crate::conflict_resolution::tests::fixture::{read, save_over};
use crate::error::Code;
use crate::test_repo::TestRepository;

/// Saves over `revision` and says why it was refused.
pub(super) fn refusal(repository: &TestRepository, revision: &str) -> Code {
    save_over(repository, "file.txt", "draft", revision)
        .unwrap_err()
        .code
}

pub(super) fn revision_of(repository: &TestRepository) -> String {
    read(repository, "file.txt").unwrap().revision
}
