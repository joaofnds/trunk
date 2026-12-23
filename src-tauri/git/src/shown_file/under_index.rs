//! The commits the index sits on.

use git2::{Diff, ErrorCode, Index, Oid, Repository};

use crate::diff::DiffRequestOptions;
use crate::error::{Code, TrunkError};
use crate::renames::{Sides, paired_diff};

/// HEAD, then each commit a merge in progress brings in.
pub(crate) fn commits_under_index(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let mut commits: Vec<Oid> = head_commit(repo)?.into_iter().collect();
    for theirs in merge_heads(repo)? {
        if !commits.contains(&theirs) {
            commits.push(theirs);
        }
    }

    Ok(commits)
}

pub(crate) fn head_commit(repo: &Repository) -> Result<Option<Oid>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(Some(head.peel_to_commit()?.id())),
        Err(error) if matches!(error.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// The commits a merge in progress brings in, one per line of `MERGE_HEAD`, which
/// libgit2 reads only through a mutable repository.
fn merge_heads(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let listed = match std::fs::read_to_string(repo.path().join("MERGE_HEAD")) {
        Ok(listed) => listed,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(TrunkError::new(Code::IoError, error.to_string())),
    };

    listed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| Oid::from_str(line).map_err(TrunkError::from))
        .collect()
}

/// The staged view's diff of `index` over `commit`.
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
