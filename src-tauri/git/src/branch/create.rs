use git2::{BranchType, Repository};

use crate::branch_name::BranchName;
use crate::checkout::{self, NewBranch, NewHead, PostCheckout};
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::UsersGit;
use crate::refs;
use crate::setting;

/// # Errors
///
/// Returns `invalid_branch_name` when the name is invalid, `branch_exists` when it is taken
/// or a branch is in its path, `dirty_workdir` when the checkout would overwrite uncommitted
/// changes, and `checkout_error` when git refuses it for another reason, such as a missing
/// `from_oid`. On those no branch is created and the working tree is as it was. Returns
/// `post_checkout_failed` when the branch is checked out and the repository's hook then
/// failed.
pub fn create(
    repo: &Repository,
    name: &str,
    from_oid: Option<CommitId>,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    let name = BranchName::for_a_new_branch(name)?;
    let start = from_oid.map(|from| from.to_string());

    create_and_check_out(
        repo,
        &NewBranch {
            name: &name,
            start: start.as_deref(),
        },
        users_git,
    )?
    .report()
}

/// Create a local branch and check it out, carrying every uncommitted change the checkout
/// does not touch. The name is checked first, since git creates the branch only once the
/// files are written.
pub(super) fn create_and_check_out(
    repo: &Repository,
    new: &NewBranch<'_>,
    users_git: UsersGit,
) -> Result<PostCheckout, TrunkError> {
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

    checkout::switch(repo, &NewHead::NewBranch(new), users_git)
}

/// The local branch whose ref path holds `name`'s as a directory or a parent file,
/// `feat` for `feat/x` and `x/y` for `x`, which git refuses to have beside it. Where
/// `core.ignorecase` says the filesystem ignores case, `Feat/x` clashes with `feat` too.
fn branch_in_the_path_of(
    repo: &Repository,
    name: &BranchName,
) -> Result<Option<String>, TrunkError> {
    let ignore_case = setting::boolean(&repo.config()?, "core.ignorecase")?.unwrap_or(false);
    let fold = |s: &str| {
        if ignore_case {
            s.to_lowercase()
        } else {
            s.to_owned()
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
