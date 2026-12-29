use git2::{BranchType, Repository};

use crate::branch_name::BranchName;
use crate::checkout::{self, Checkout, NewBranch, NewHead, PostCheckoutTrouble};
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::refs;
use crate::setting;

/// # Errors
///
/// Returns `invalid_branch_name` when the name is invalid, `branch_exists` when it is taken
/// or a branch is in its path, and every error [`checkout::switch`] names, such as
/// `checkout_error` for a missing `from_oid`. On those no branch is created and the working
/// tree is as it was. Returns `autostash_conflict` or `post_checkout_failed` when the branch
/// is checked out and putting the edits back or the repository's hook then failed.
pub fn create(
    repo: &Repository,
    name: &str,
    from_oid: Option<CommitId>,
    how: Checkout,
) -> Result<(), TrunkError> {
    let name = BranchName::for_a_new_branch(name)?;
    let start = from_oid.map(|from| from.to_string());

    create_and_check_out(
        repo,
        &NewBranch {
            name: &name,
            start: start.as_deref(),
        },
        how,
    )?
    .report()
}

/// The name is checked first, since git creates the branch only once the files are
/// written.
pub(super) fn create_and_check_out(
    repo: &Repository,
    new: &NewBranch<'_>,
    how: Checkout,
) -> Result<PostCheckoutTrouble, TrunkError> {
    let name = new.name;
    if refs::exists(repo, &name.ref_name())? {
        return Err(TrunkError::new(
            Code::BranchExists,
            format!("A branch named '{name}' already exists"),
        ));
    }

    if let Some(existing) = branch_in_the_path_of(repo, name)? {
        return Err(TrunkError::new(
            Code::BranchExists,
            format!("A branch named '{existing}' already exists, so '{name}' cannot be created"),
        ));
    }

    checkout::switch(repo, &NewHead::NewBranch(new), how)
}

/// Git refuses a branch beside one whose ref path holds its own as a directory, as `feat`
/// is for `feat/x`.
fn branch_in_the_path_of(
    repo: &Repository,
    name: &BranchName,
) -> Result<Option<String>, TrunkError> {
    let ignore_case = setting::boolean(&repo.config()?, "core.ignorecase")?.unwrap_or(false);
    let fold = |text: &str| {
        if ignore_case {
            text.to_lowercase()
        } else {
            text.to_owned()
        }
    };
    let name_key = fold(name.as_str());
    for branch in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch?;
        let Some(existing) = branch.name()? else {
            continue;
        };

        let existing_key = fold(existing);
        if name_key.starts_with(&format!("{existing_key}/"))
            || existing_key.starts_with(&format!("{name_key}/"))
        {
            return Ok(Some(existing.to_owned()));
        }
    }

    Ok(None)
}

#[cfg(test)]
mod tests;
