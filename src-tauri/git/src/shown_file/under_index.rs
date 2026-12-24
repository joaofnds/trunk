use git2::{Diff, Index, Oid, Repository};

use crate::commit_id::CommitId;
use crate::diff::DiffRequestOptions;
use crate::diff::renames::{Sides, paired_diff};
use crate::error::TrunkError;
use crate::head;

pub(crate) fn commits_under_index(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let mut commits: Vec<Oid> = head::commit_id(repo)?
        .map(CommitId::oid)
        .into_iter()
        .collect();
    for theirs in merge_heads(repo)? {
        if !commits.contains(&theirs) {
            commits.push(theirs);
        }
    }

    Ok(commits)
}

/// libgit2 reads `MERGE_HEAD` only through a mutable repository.
fn merge_heads(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let listed = match std::fs::read_to_string(repo.path().join("MERGE_HEAD")) {
        Ok(listed) => listed,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };

    listed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| Oid::from_str(line).map_err(TrunkError::from))
        .collect()
}

pub(crate) fn index_over<'r>(
    repo: &'r Repository,
    index: &Index,
    commit: Oid,
) -> Result<Diff<'r>, TrunkError> {
    let tree = repo.find_commit(commit)?.tree()?;
    let sides = Sides::Index {
        head: Some(&tree),
        index,
    };

    paired_diff(repo, sides, &DiffRequestOptions::default())
}
