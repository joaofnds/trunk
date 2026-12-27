use crate::branch::{commits_left_behind, commits_only_on};
use crate::commit_id::CommitId;
use crate::test_repo::histories::feature_two_ahead;
use crate::test_repo::{TestRepository, branch, git};

pub(crate) fn only_on_feature(repository: &TestRepository) -> usize {
    commits_only_on(&repository.repo(), &branch("feature")).unwrap()
}

/// HEAD on no branch, two commits past `main` that no ref holds.
pub(crate) fn detached_two_ahead() -> TestRepository {
    let repository = feature_two_ahead();
    git(repository.repo_path(), &["switch", "--detach", "feature"]);
    git(repository.repo_path(), &["branch", "-D", "feature"]);

    repository
}

pub(crate) fn left_for_a_ref(repository: &TestRepository) -> usize {
    commits_left_behind(&repository.repo(), None).unwrap()
}

pub(crate) fn left_for(repository: &TestRepository, commit: CommitId) -> usize {
    commits_left_behind(&repository.repo(), Some(commit)).unwrap()
}
