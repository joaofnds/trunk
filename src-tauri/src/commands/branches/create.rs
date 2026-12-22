use git2::BranchType;
use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};

use super::checkout::checkout_safely;
use super::on_repository;
use crate::state::OpenRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn create_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    name: String,
    from_oid: Option<CommitId>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        create_branch_inner(path, &name, from_oid, repos)
    })
    .await
}

/// Inner implementation of `create_branch` — separated for testability.
///
/// When `from_oid` is Some, branches from that OID; when None, branches from HEAD. The
/// new branch is checked out with every uncommitted change it does not conflict with.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `dirty_workdir` when the
/// checkout would overwrite uncommitted changes, `git_error` when HEAD is unborn,
/// `invalid_branch_name` when the name is invalid, `branch_exists` when it is taken or a branch
/// is in its path, and the git error when `from_oid` is missing. On every error no
/// branch is created and the working tree is as it was.
pub fn create_branch_inner(
    path: &str,
    name: &str,
    from_oid: Option<CommitId>,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let repo = state_map.open(path)?;

    let target_oid = match from_oid {
        Some(from) => from.oid(),
        None => repo.head()?.target().ok_or_else(|| {
            TrunkError::new(Code::GitError, "HEAD has no target (unborn branch?)")
        })?,
    };
    let target_commit = repo.find_commit(target_oid)?;

    create_and_check_out(
        &repo,
        name,
        &target_commit,
        &from_oid.map_or_else(|| "HEAD".to_owned(), |from| from.to_string()),
    )
}

/// Create local branch `name` at `target` and check it out, carrying every uncommitted
/// change the checkout does not touch. A refusal writes no ref and no file: the name is
/// checked and its ref locked before the checkout, and the ref is written only after it.
pub(super) fn create_and_check_out(
    repo: &git2::Repository,
    name: &str,
    target: &git2::Commit<'_>,
    start: &str,
) -> Result<(), TrunkError> {
    if !git2::Branch::name_is_valid(name)? {
        return Err(TrunkError::new(
            Code::InvalidBranchName,
            format!("'{name}' is not a valid branch name"),
        ));
    }
    if let Some(existing) = branch_in_the_path_of(repo, name)? {
        return Err(TrunkError::new(
            Code::BranchExists,
            format!("A branch named '{existing}' already exists, so '{name}' cannot be created"),
        ));
    }

    let refname = format!("refs/heads/{name}");
    let mut transaction = repo.transaction()?;
    transaction.lock_ref(&refname)?;
    if repo.find_reference(&refname).is_ok() {
        return Err(TrunkError::new(
            Code::BranchExists,
            format!("A branch named '{name}' already exists"),
        ));
    }

    checkout_safely(repo, target.as_object(), || {
        transaction.set_target(
            &refname,
            target.id(),
            None,
            &format!("branch: Created from {start}"),
        )?;
        transaction.commit()?;
        repo.set_head(&refname)?;

        Ok(())
    })
}

/// The local branch whose ref path holds `name`'s as a directory or a parent file,
/// `feat` for `feat/x` and `x/y` for `x`, which git refuses to have beside it. Where
/// `core.ignorecase` says the filesystem ignores case, `Feat/x` clashes with `feat` too.
fn branch_in_the_path_of(
    repo: &git2::Repository,
    name: &str,
) -> Result<Option<String>, TrunkError> {
    let ignore_case = repo.config()?.get_bool("core.ignorecase").unwrap_or(false);
    let fold = |s: &str| {
        if ignore_case {
            s.to_lowercase()
        } else {
            s.to_owned()
        }
    };
    let name_key = fold(name);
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
