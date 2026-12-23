use crate::branch_name::BranchName;
use crate::checkout;
use crate::error::{Code, TrunkError};

/// Check out a local branch, carrying every uncommitted change it does not touch.
///
/// # Errors
///
/// Returns `branch_in_worktree` when another worktree has the branch checked out,
/// `dirty_workdir` when the checkout would overwrite uncommitted changes, and the git error
/// when the branch is missing or HEAD will not move.
pub fn check_out(repo: &git2::Repository, branch_name: &BranchName) -> Result<(), TrunkError> {
    // libgit2 writes the branch's files before set_head refuses a branch another
    // worktree holds, which would leave this one showing the difference as edits.
    if let Some(holder) = crate::worktree::held_elsewhere(repo, branch_name)? {
        return Err(TrunkError::new(
            Code::BranchInWorktree,
            format!(
                "{branch_name} is checked out in the worktree at {}, so this one was left as it was",
                holder.display()
            ),
        ));
    }

    let branch_ref = branch_name.ref_name();
    let (object, _reference) = repo.revparse_ext(&branch_ref)?;
    checkout::safely(repo, &object, || Ok(repo.set_head(&branch_ref)?))
}
