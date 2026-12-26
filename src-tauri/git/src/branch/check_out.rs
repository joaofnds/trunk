use git2::Repository;

use crate::branch_name::BranchName;
use crate::checkout::{self, NewHead};
use crate::error::{Code, TrunkError};
use crate::git_process::UsersGit;

/// # Errors
///
/// Returns `branch_in_worktree` when another worktree has the branch checked out,
/// `dirty_workdir` when the checkout would overwrite uncommitted changes, `checkout_error`
/// when git refuses it for another reason, and `post_checkout_failed` when the branch is
/// checked out and the repository's hook then failed.
pub fn check_out(
    repo: &Repository,
    branch_name: &BranchName,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    if branch_name.as_str().starts_with('-') {
        return Err(TrunkError::new(
            Code::CheckoutError,
            format!("git reads '{branch_name}' as an option. Rename the branch, then try again."),
        ));
    }

    if let Some(holder) = crate::worktree::held_elsewhere(repo, branch_name)? {
        return Err(TrunkError::new(
            Code::BranchInWorktree,
            format!(
                "{branch_name} is checked out in the worktree at {}, so this one was left as it was",
                holder.display()
            ),
        ));
    }

    checkout::switch(repo, &NewHead::Branch(branch_name), users_git)?.report()
}

#[cfg(test)]
mod tests;
