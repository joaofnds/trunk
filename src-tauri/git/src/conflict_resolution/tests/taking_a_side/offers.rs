use crate::conflict_resolution::can_take_sides;
use crate::test_repo::TestRepository;

pub(super) fn is_offered(repository: &TestRepository, path: &str) -> bool {
    can_take_sides(&repository.repo(), path).unwrap()
}
