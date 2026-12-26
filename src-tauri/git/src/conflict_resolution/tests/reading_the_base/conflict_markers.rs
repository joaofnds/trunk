use super::BASE;
use crate::conflict_resolution::tests::fixture::conflicted_between;
use crate::test_repo::TestRepository;

pub(super) fn conflicted_with_markers(markers: &str) -> TestRepository {
    let repository = conflicted_between([BASE, "start\nmain\nend\n", "start\nfeature\nend\n"]);
    repository.write("file.txt", format!("start\n{markers}end\n"));

    repository
}
