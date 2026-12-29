use git2::Repository;

use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::git_process::on_path;

pub(super) fn stage_paths(repo: &Repository, paths: &[GitPath]) -> Result<(), TrunkError> {
    super::stage_paths(repo, paths, on_path)
}

pub(super) fn stage_all(repo: &Repository) -> Result<(), TrunkError> {
    super::stage_all(repo, on_path)
}
