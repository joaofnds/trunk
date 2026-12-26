use git2::RepositoryState;

use crate::operation::in_progress::Operation;
use crate::test_repo::histories::one_commit;
use crate::test_repo::keep_git_files;

pub(super) fn assert_left_out(git_file: &str) {
    let repository = one_commit();
    keep_git_files(&repository.repo(), &[(git_file, "")]);

    let operation = Operation::under_way(&repository.repo()).unwrap();

    assert_ne!(repository.repo().state(), RepositoryState::Clean);
    assert_eq!(operation, None);
}
