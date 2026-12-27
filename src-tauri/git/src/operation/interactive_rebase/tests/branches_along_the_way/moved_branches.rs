use crate::commit_id::CommitId;
use crate::test_repo::{TestRepository, git};

pub(super) fn moving_a_branch_on(repository: &TestRepository, commit: CommitId) {
    repository.set_config(&[("rebase.updateRefs", "true")]);
    git(
        repository.repo_path(),
        &["branch", "along", &commit.to_string()],
    );
}
