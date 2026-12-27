use git2::{BranchType, Oid, Repository};

use crate::branch_name::BranchName;
use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::head;
use crate::operation::in_progress::OperationKind;

/// # Errors
///
/// Returns the git error when the branch is missing or the history will not walk.
pub fn commits_only_on(repo: &Repository, name: &BranchName) -> Result<usize, TrunkError> {
    let branch = repo.find_branch(name.as_str(), BranchType::Local)?;
    let mut holders = commits_held_by_refs(repo, Some(branch.get().name_bytes()))?;
    if let Some(head) = head::commit_id(repo)? {
        holders.push(head.oid());
    }

    commits_beyond(repo, branch.get().peel_to_commit()?.id(), &holders)
}

/// The commits only a detached HEAD holds, which leaving it for `to`, or for a ref where
/// that is `None`, puts out of reach.
///
/// # Errors
///
/// Returns the git error when HEAD will not read or the history will not walk.
pub fn commits_left_behind(repo: &Repository, to: Option<CommitId>) -> Result<usize, TrunkError> {
    let Some(head) = head::reference(repo)? else {
        return Ok(0);
    };

    if head.is_branch() || git_refuses_to_switch(repo) {
        return Ok(0);
    }

    let mut holders = commits_held_by_refs(repo, None)?;
    holders.extend(to.map(CommitId::oid));

    commits_beyond(repo, head.peel_to_commit()?.id(), &holders)
}

fn git_refuses_to_switch(repo: &Repository) -> bool {
    OperationKind::under_way(repo).is_some_and(|kind| kind != OperationKind::Bisect)
}

fn commits_held_by_refs(repo: &Repository, except: Option<&[u8]>) -> Result<Vec<Oid>, TrunkError> {
    let mut held = Vec::new();
    for reference in repo.references()? {
        let reference = reference?;
        if Some(reference.name_bytes()) == except {
            continue;
        }

        if let Ok(commit) = reference.peel_to_commit() {
            held.push(commit.id());
        }
    }

    Ok(held)
}

fn commits_beyond(repo: &Repository, tip: Oid, holders: &[Oid]) -> Result<usize, TrunkError> {
    let mut walk = repo.revwalk()?;
    walk.push(tip)?;
    for holder in holders {
        walk.hide(*holder)?;
    }

    walk.try_fold(0, |count, oid| oid.map(|_| count + 1))
        .map_err(TrunkError::from)
}

#[cfg(test)]
mod tests;
