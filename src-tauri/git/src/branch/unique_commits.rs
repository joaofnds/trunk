use git2::BranchType;

use crate::branch_name::BranchName;
use crate::error::TrunkError;

/// How many commits deleting local branch `name` would leave on no other branch,
/// remote-tracking branch, tag, stash or HEAD.
///
/// # Errors
///
/// Returns the git error when the branch is missing or the history will not walk.
pub fn commits_only_on(repo: &git2::Repository, name: &BranchName) -> Result<usize, TrunkError> {
    let branch = repo.find_branch(name.as_str(), BranchType::Local)?;
    let own_ref = branch.get().name_bytes().to_vec();

    let mut walk = repo.revwalk()?;
    walk.push(branch.get().peel_to_commit()?.id())?;
    for reference in repo.references()? {
        let reference = reference?;
        if reference.name_bytes() == own_ref.as_slice() {
            continue;
        }
        if let Ok(commit) = reference.peel_to_commit() {
            walk.hide(commit.id())?;
        }
    }
    if let Ok(head) = repo.head()
        && let Ok(commit) = head.peel_to_commit()
    {
        walk.hide(commit.id())?;
    }

    walk.try_fold(0, |count, oid| oid.map(|_| count + 1))
        .map_err(TrunkError::from)
}
