use git2::{Delta, Oid, Repository};

use crate::diff::DiffRequestOptions;
use crate::diff::renames::{Sides, paired_diff};
use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::head;
use crate::history_start::HistoryStart;
use crate::tree_entry;

/// A path HEAD no longer holds is kept where it was deleted, since its history from
/// HEAD still lists the deletion.
///
/// # Errors
///
/// When libgit2 cannot read HEAD, either tree, or the diff between them.
pub fn at_head(
    repo: &Repository,
    commit: Oid,
    path: &GitPath,
) -> Result<Option<HistoryStart>, TrunkError> {
    let Some(head) = head::commit(repo)?.filter(|head| head.id() != commit) else {
        return Ok(None);
    };

    let tree = head.tree()?;
    let path = if tree_entry::at(&tree, path.as_path()?)?.is_some() {
        path.clone()
    } else {
        let then = repo.find_commit(commit)?.tree()?;
        let sides = Sides::Trees {
            old: Some(&then),
            new: Some(&tree),
        };
        renamed(repo, sides, path)?.unwrap_or_else(|| path.clone())
    };

    Ok(Some(HistoryStart::new(head.id(), path)))
}

fn renamed(
    repo: &Repository,
    sides: Sides<'_>,
    path: &GitPath,
) -> Result<Option<GitPath>, TrunkError> {
    let diff = paired_diff(repo, sides, &DiffRequestOptions::default())?;

    Ok(diff
        .deltas()
        .filter(|delta| delta.status() == Delta::Renamed)
        .find(|delta| delta.old_file().path_bytes() == Some(path.as_bytes()))
        .and_then(|delta| delta.new_file().path_bytes().map(GitPath::from)))
}
