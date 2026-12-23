use git2::BranchType;

use crate::branch_name::BranchName;
use crate::error::{Code, TrunkError};

use super::settings_edit::SettingsEdit;

/// Rename a local branch, moving its settings with it.
///
/// # Errors
///
/// Returns `invalid_branch_name` when git would make no branch called `new_name`,
/// `branch_exists` when it is already taken, and the git error when the branch is missing.
pub fn rename(
    repo: &git2::Repository,
    old_name: &BranchName,
    new_name: &str,
) -> Result<(), TrunkError> {
    let mut branch = repo.find_branch(old_name.as_str(), BranchType::Local)?;

    rename_local(
        repo,
        &mut branch,
        old_name,
        &BranchName::for_a_new_branch(new_name)?,
    )
}

/// Rename `branch` from `old_name` to `new_name`, moving its settings with it.
fn rename_local(
    repo: &git2::Repository,
    branch: &mut git2::Branch<'_>,
    old_name: &BranchName,
    new_name: &BranchName,
) -> Result<(), TrunkError> {
    let old_ref = branch.get().name()?.to_owned();
    let new_ref = new_name.ref_name();
    if repo.find_reference(&new_ref).is_ok() {
        return Err(TrunkError::new(
            Code::BranchExists,
            format!("A branch named '{new_name}' already exists"),
        ));
    }

    let tip = branch.get().peel_to_commit()?.id();
    SettingsEdit::apply(repo, |edit| {
        let settings = edit.clear(old_name)?;
        edit.clear(new_name)?;
        edit.add(new_name, &settings)?;
        match branch.get_mut().rename(
            &new_ref,
            false,
            &format!("branch: renamed {old_ref} to {new_ref}"),
        ) {
            Ok(_) => Ok(()),
            Err(error) => Err(put_back(repo, &old_ref, tip, error.into())),
        }
    })
}

/// libgit2 deletes the old ref before it locks the new one, and leaves it deleted
/// when the new one will not write. Recreate it at `tip`, as git's own rename does.
fn put_back(
    repo: &git2::Repository,
    old_ref: &str,
    tip: git2::Oid,
    error: TrunkError,
) -> TrunkError {
    if repo.find_reference(old_ref).is_ok() {
        return error;
    }
    match repo.reference(
        old_ref,
        tip,
        false,
        "branch: put back after a failed rename",
    ) {
        Ok(_) => error,
        Err(e) => TrunkError::new(
            error.code,
            format!(
                "{}, and {old_ref} could not be put back at {tip}: {}",
                error.message,
                e.message()
            ),
        ),
    }
}
