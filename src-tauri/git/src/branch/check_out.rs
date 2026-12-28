use git2::Repository;

use crate::branch_name::BranchName;
use crate::checkout::{self, Checkout, NewHead};
use crate::error::{Code, TrunkError};

/// # Errors
///
/// Returns `branch_in_worktree` when another worktree has the branch checked out,
/// every error [`checkout::switch`] names, and `autostash_conflict` or `post_checkout_failed`
/// when the branch is checked out and putting the edits back or the repository's hook then
/// failed.
pub fn check_out(
    repo: &Repository,
    branch_name: &BranchName,
    how: Checkout,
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

    checkout::switch(repo, &NewHead::Branch(branch_name), how)?.report()
}

#[cfg(test)]
mod tests;
