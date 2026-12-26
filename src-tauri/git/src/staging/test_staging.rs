use git2::Repository;

use crate::error::TrunkError;
use crate::git_process::on_path;

pub(super) fn stage_paths<P: AsRef<[u8]>>(
    repo: &Repository,
    paths: &[P],
) -> Result<(), TrunkError> {
    super::stage_paths(repo, paths, on_path)
}

pub(super) fn stage_all(repo: &Repository) -> Result<(), TrunkError> {
    super::stage_all(repo, on_path)
}
