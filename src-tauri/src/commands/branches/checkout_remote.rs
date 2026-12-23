use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_tracking::spelled_by;

use super::checkout::check_out_local;
use super::create::create_and_check_out;
use super::on_repository;
use crate::state::OpenRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn checkout_remote_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    remote_ref: String,
    app: AppHandle<R>,
) -> Result<BranchName, TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        checkout_remote_branch_inner(path, &remote_ref, repos)
    })
    .await
}

/// Inner implementation of `checkout_remote_branch` — separated for testability.
///
/// Checks out remote-tracking ref `remote_ref` as `git switch <branch>` does: an
/// existing local branch of that name is checked out where it is, and otherwise a new
/// one is created at the remote branch, tracking it, with the same carry-over and
/// refusals as `create_branch_inner`.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `not_a_remote_branch` when
/// `remote_ref` is not under `refs/remotes/` or its remote's refspec names no branch in
/// it, `no_fetch_refspec` when no fetch refspec of its remote writes it,
/// `branch_in_worktree` when another worktree has the existing local branch checked out,
/// `dirty_workdir` when the checkout would overwrite uncommitted changes, the errors
/// `create_branch_inner` names for the local name, and the git error when no remote owns
/// `remote_ref` or its upstream will not save.
pub fn checkout_remote_branch_inner(
    path: &str,
    remote_ref: &str,
    state_map: &OpenRepos,
) -> Result<BranchName, TrunkError> {
    let repo = state_map.open(path)?;

    if !remote_ref.starts_with("refs/remotes/") {
        return Err(TrunkError::new(
            Code::NotARemoteBranch,
            format!("'{remote_ref}' is not a remote branch"),
        ));
    }
    let tracking = Tracking::of(&repo, remote_ref)?;
    let name = tracking.name;

    if repo.find_reference(&name.ref_name()).is_ok() {
        check_out_local(&repo, &name)?;
    } else {
        let target = repo.find_reference(remote_ref)?.peel_to_commit()?;
        create_and_check_out(
            &repo,
            &BranchName::for_a_new_branch(name.as_str())?,
            &target,
            remote_ref,
        )?;
        let mut config = repo.config()?;
        config.set_str(&format!("branch.{name}.remote"), &tracking.remote)?;
        config.set_str(&format!("branch.{name}.merge"), &tracking.merge)?;
    }

    Ok(name)
}

/// What a remote-tracking ref stands for, read through the fetch refspec that wrote
/// it, as git reads it when it sets an upstream.
struct Tracking {
    /// The remote that fetches into the ref.
    remote: String,
    /// The local branch name: the part of the ref the refspec's `*` matched.
    name: BranchName,
    /// The branch on the remote, which a renaming refspec makes differ from `name`.
    merge: String,
}

impl Tracking {
    fn of(repo: &git2::Repository, remote_ref: &str) -> Result<Self, TrunkError> {
        let remote = repo.branch_remote_name(remote_ref)?.as_str()?.to_owned();
        let found = repo.find_remote(&remote)?;
        let (spec, spelled) = found
            .refspecs()
            .find_map(|spec| spelled_by(&spec, remote_ref).map(|spelled| (spec, spelled)))
            .ok_or_else(|| {
                TrunkError::new(
                    Code::NoFetchRefspec,
                    format!("No fetch refspec of '{remote}' writes '{remote_ref}'"),
                )
            })?;
        let merge = spec.rtransform(spelled)?.as_str()?.to_owned();
        let name = spec
            .dst()?
            .split_once('*')
            .and_then(|(prefix, _)| spelled.strip_prefix(prefix))
            .filter(|name| !name.is_empty())
            .ok_or_else(|| {
                TrunkError::new(
                    Code::NotARemoteBranch,
                    format!("'{remote_ref}' names no branch of '{remote}'"),
                )
            })?
            .parse()?;

        Ok(Self {
            remote,
            name,
            merge,
        })
    }
}
