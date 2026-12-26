use git2::{Diff, Index, Oid, Repository};

use crate::commit_id::CommitId;
use crate::diff::DiffRequestOptions;
use crate::diff::renames::{Sides, paired_diff};
use crate::error::TrunkError;
use crate::head;
use crate::operation::heads::merge_heads;

pub(crate) fn commits_under_index(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let mut commits: Vec<Oid> = head::commit_id(repo)?
        .map(CommitId::oid)
        .into_iter()
        .collect();
    for theirs in merge_heads(repo)?.into_iter().map(CommitId::oid) {
        if !commits.contains(&theirs) {
            commits.push(theirs);
        }
    }

    Ok(commits)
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
