use super::super::discard_all;
use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::test_repo::TestRepository;

pub(super) fn committed(path: &str, content: &str) -> TestRepository {
    TestRepository::builder()
        .with_file(path, content)
        .with_commit("base")
        .build()
}

pub(super) fn edited(path: &str, from: &str, to: &str) -> TestRepository {
    let repository = committed(path, from);
    repository.write(path, to);

    repository
}

pub(super) fn discard_the_whole_list(repository: &TestRepository) -> Result<(), TrunkError> {
    discard_all(&repository.repo(), &listed(repository))
}

pub(super) fn listed(repository: &TestRepository) -> Vec<GitPath> {
    repository
        .changed_paths()
        .unstaged
        .iter()
        .map(|path| path.as_str().into())
        .collect()
}
