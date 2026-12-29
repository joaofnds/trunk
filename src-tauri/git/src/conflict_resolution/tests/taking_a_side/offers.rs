use crate::conflict_resolution::can_take_sides;
use crate::git_path::GitPath;
use crate::test_repo::TestRepository;

pub(super) fn is_offered(repository: &TestRepository, path: impl Into<GitPath>) -> bool {
    can_take_sides(&repository.repo(), &path.into()).unwrap()
}
