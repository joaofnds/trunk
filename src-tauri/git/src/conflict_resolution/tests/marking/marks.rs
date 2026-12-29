use crate::conflict_resolution::tests::fixture::{confirm, mark};
use crate::git_path::ShownPath;
use crate::test_repo::TestRepository;

pub(super) fn mark_file_txt(repository: &TestRepository) {
    let confirmation = confirm(repository, &["file.txt"]);

    mark(repository, &confirmation).unwrap();
}

pub(super) fn asks_about(repository: &TestRepository) -> Vec<ShownPath> {
    confirm(repository, &["file.txt"]).marked
}
