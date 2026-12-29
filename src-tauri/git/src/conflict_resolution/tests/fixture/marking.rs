use crate::conflict_resolution::{MarkConfirmation, mark_resolved};
use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::git_process::on_path;
use crate::test_repo::TestRepository;

pub(in super::super) fn confirm(
    repository: &TestRepository,
    paths: &[impl Into<GitPath> + Clone],
) -> MarkConfirmation {
    let paths: Vec<_> = paths.iter().cloned().map(Into::into).collect();

    MarkConfirmation::read(&repository.repo(), &paths).unwrap()
}

pub(in super::super) fn mark(
    repository: &TestRepository,
    confirmation: &MarkConfirmation,
) -> Result<(), TrunkError> {
    mark_resolved(&repository.repo(), &confirmation.files, on_path)
}
