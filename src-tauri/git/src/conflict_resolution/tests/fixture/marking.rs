use crate::conflict_resolution::{MarkConfirmation, mark_resolved};
use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::test_repo::TestRepository;

pub(in super::super) fn confirm(repository: &TestRepository, paths: &[&str]) -> MarkConfirmation {
    let paths: Vec<_> = paths.iter().map(|&path| path.to_owned()).collect();

    MarkConfirmation::read(&repository.repo(), &paths).unwrap()
}

pub(in super::super) fn mark(
    repository: &TestRepository,
    confirmation: &MarkConfirmation,
) -> Result<(), TrunkError> {
    mark_resolved(&repository.repo(), &confirmation.files, on_path)
}
