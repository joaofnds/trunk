use crate::commit_id::CommitId;
use crate::stash::tests::fixture::stash_with_untracked_files;
use crate::test_repo::histories::one_commit;
use crate::test_repo::{TestRepository, commit_files};

/// The stash changed `file.txt` and holds `new.txt`, which was untracked.
pub(super) fn with_an_untracked_file_stashed() -> (TestRepository, CommitId) {
    let repository = one_commit();
    repository.write("file.txt", "stashed");
    repository.write("new.txt", "stashed untracked");
    let stash = stash_with_untracked_files(&repository);

    (repository, stash)
}

pub(super) fn commit(repository: &TestRepository, path: &str, content: &str) {
    commit_files(&repository.repo(), &[(path, Some(content))]);
}
