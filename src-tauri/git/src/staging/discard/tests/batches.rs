use std::path::Path;

use crate::staging::discard::DiscardBatch;

pub(super) fn select<'a>(repo: &'a git2::Repository, paths: &[&'a str]) -> DiscardBatch<'a> {
    DiscardBatch::inspect(repo, paths.iter().copied().map(Path::new)).unwrap()
}

pub(super) fn restore_from_index(
    repo: &git2::Repository,
    paths: &[&str],
) -> Result<(), crate::error::TrunkError> {
    select(repo, paths).restore_from_index(paths)
}
