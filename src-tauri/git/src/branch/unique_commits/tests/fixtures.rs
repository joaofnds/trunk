use crate::branch::commits_only_on;
use crate::test_repo::{TestRepository, branch};

pub(crate) fn only_on_feature(repository: &TestRepository) -> usize {
    commits_only_on(&repository.repo(), &branch("feature")).unwrap()
}
