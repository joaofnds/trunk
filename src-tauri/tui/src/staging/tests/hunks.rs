use git2::Repository;
use trunk_git::diff::Hunk;

use crate::detail::Changeset;
use crate::diff;

pub(super) fn shown_hunk(
    repo: &Repository,
    changeset: &Changeset,
    path: &str,
    position: usize,
) -> Hunk {
    diff::read(repo, changeset, &path.into())
        .unwrap()
        .hunks
        .swap_remove(position)
}
