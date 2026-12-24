use git2::{Delta, Diff, Oid, Repository};

use crate::diff::{DiffRequestOptions, commit_diff};
use crate::error::TrunkError;
use crate::head;
use crate::history_start::HistoryStart;
use crate::shown_file::ShownFile;
use crate::shown_file::under_index::{commits_under_index, index_over};

/// The commits `shown` sits on, each with the path `path` pairs with there.
///
/// They are HEAD and each `MERGE_HEAD` for the index and the working tree, a stash's
/// base, a snapshot's parent, or the commit itself. A path the step added is tried as
/// `path`. They are where a file with no lines to follow, or none a commit holds, can
/// still have a history, so paths travel as the bytes git holds.
///
/// # Errors
///
/// When libgit2 cannot read the commits, the index, or the diff between them.
pub fn commits_below(
    repo: &Repository,
    shown: ShownFile,
    path: &[u8],
) -> Result<Vec<HistoryStart>, TrunkError> {
    match shown {
        ShownFile::Commit(commit) => Ok(vec![HistoryStart::new(commit, path)]),
        ShownFile::Head => Ok(head::commit_id(repo)?
            .map(|head| HistoryStart::new(head.oid(), path))
            .into_iter()
            .collect()),
        ShownFile::Index | ShownFile::WorkingTree => below_index(repo, path),
        ShownFile::Stash(commit) | ShownFile::Snapshot(commit) => below_commit(repo, commit, path),
    }
}

fn below_index(repo: &Repository, path: &[u8]) -> Result<Vec<HistoryStart>, TrunkError> {
    let index = repo.index()?;

    commits_under_index(repo)?
        .into_iter()
        .map(|commit| Ok(paired(&index_over(repo, &index, commit)?, commit, path)))
        .collect()
}

fn below_commit(
    repo: &Repository,
    commit: Oid,
    path: &[u8],
) -> Result<Vec<HistoryStart>, TrunkError> {
    let commit = repo.find_commit(commit)?;
    if commit.parent_count() == 0 {
        return Ok(Vec::new());
    }

    let diff = commit_diff(repo, &commit, &DiffRequestOptions::default())?;
    Ok(vec![paired(&diff, commit.parent_id(0)?, path)])
}

/// `commit`, with the path `diff`, a step over it, pairs `path` with.
fn paired(diff: &Diff<'_>, commit: Oid, path: &[u8]) -> HistoryStart {
    let old_path = diff
        .deltas()
        .filter(|delta| delta.status() != Delta::Deleted)
        .find(|delta| delta.new_file().path_bytes() == Some(path))
        .filter(|delta| !matches!(delta.status(), Delta::Added | Delta::Untracked))
        .and_then(|delta| delta.old_file().path_bytes());

    HistoryStart::new(commit, old_path.unwrap_or(path))
}

#[cfg(test)]
mod tests;
