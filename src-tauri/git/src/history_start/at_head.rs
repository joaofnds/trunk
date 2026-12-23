use git2::{Delta, Oid, Repository};

use super::HistoryStart;
use crate::diff::DiffRequestOptions;
use crate::error::TrunkError;
use crate::git_path::git_path;
use crate::renames::{Sides, paired_diff};
use crate::shown_file::under_index::head_commit;

/// HEAD, with the path the file `commit` holds at `path` has there, or `None` where
/// HEAD is `commit` or names none.
///
/// A path HEAD no longer holds is followed to where the file was renamed, and kept
/// where it was deleted, since its history from HEAD still lists the deletion.
///
/// # Errors
///
/// When libgit2 cannot read HEAD, either tree, or the diff between them.
pub fn at_head(
    repo: &Repository,
    commit: Oid,
    path: &[u8],
) -> Result<Option<HistoryStart>, TrunkError> {
    let Some(head) = head_commit(repo)?.filter(|head| *head != commit) else {
        return Ok(None);
    };
    let tree = repo.find_commit(head)?.tree()?;
    let path = if tree.get_path(git_path(path)?).is_ok() {
        path.to_vec()
    } else {
        let then = repo.find_commit(commit)?.tree()?;
        renamed(repo, &then, &tree, path)?.unwrap_or_else(|| path.to_vec())
    };

    Ok(Some(HistoryStart::new(head, path)))
}

/// The path the file at `path` in `then` has in `now`, where a rename moved it.
fn renamed(
    repo: &Repository,
    then: &git2::Tree<'_>,
    now: &git2::Tree<'_>,
    path: &[u8],
) -> Result<Option<Vec<u8>>, TrunkError> {
    let sides = Sides::Trees {
        old: Some(then),
        new: Some(now),
    };
    let diff = paired_diff(repo, sides, &DiffRequestOptions::default())?;

    Ok(diff
        .deltas()
        .filter(|delta| delta.status() == Delta::Renamed)
        .find(|delta| delta.old_file().path_bytes() == Some(path))
        .and_then(|delta| delta.new_file().path_bytes().map(<[u8]>::to_vec)))
}
