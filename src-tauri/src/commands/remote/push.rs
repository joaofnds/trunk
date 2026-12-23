use git2::Repository;
use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;

use super::command::RemoteCommand;
use super::push_target::{push_config, push_target_of};
use crate::activity::Activity;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn git_push<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    git_push_inner(&activity, &app, &path).await
}

/// Push HEAD to its target, then rebuild the graph.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `no_upstream` when HEAD has no
/// push target, `non_fast_forward` when the remote has moved on,
/// `auth_failure` when the remote refuses the credentials, and `remote_error`
/// carrying git's own message otherwise.
pub async fn git_push_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
) -> Result<(), TrunkError> {
    RemoteCommand::on(activity, app, path)?.run(&["push"]).await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn push_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    push_branch_inner(&activity, &app, &path, &branch).await
}

/// Push a local branch that tracks a remote one, checked out or not.
///
/// # Errors
///
/// Returns `invalid_ref` when the repository has no such branch, `no_push_target` when no
/// remote is configured for it, `no_upstream` when it tracks nothing, and the classified
/// git error when the push fails.
pub async fn push_branch_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    branch: &BranchName,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let push = BranchPush::of(&command, branch).await?;
    if !push.tracked {
        return Err(TrunkError::new(
            Code::NoUpstream,
            format!("{branch} does not track a branch on {} yet.", push.remote.0),
        ));
    }

    command
        .run(&["push", "--", &push.remote.0, &push.refspec])
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn publish_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    publish_branch_inner(&activity, &app, &path, &branch).await
}

/// Push a local branch, checked out or not, and track it there when it tracks nothing yet.
///
/// # Errors
///
/// Returns `invalid_ref` when the repository has no such branch, `no_push_target` when no
/// remote is configured for it, and the classified git error when the push fails.
pub async fn publish_branch_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    branch: &BranchName,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let push = BranchPush::of(&command, branch).await?;
    let mut args = vec!["push"];
    if !push.tracked {
        args.push("--set-upstream");
    }
    args.extend(["--", &push.remote.0, &push.refspec]);

    command.run(&args).await
}

/// Where a bare push of one branch would send it. The refspec names both ends in full, so
/// no branch name reads as a refspec of its own.
struct BranchPush {
    remote: RemoteName,
    refspec: String,
    tracked: bool,
}

impl BranchPush {
    async fn of<R: Runtime>(
        command: &RemoteCommand<'_, R>,
        branch: &BranchName,
    ) -> Result<Self, TrunkError> {
        let name = branch.clone();
        command.read(move |repo| Self::read(repo, &name)).await
    }

    fn read(repo: &Repository, branch: &BranchName) -> Result<Self, TrunkError> {
        if repo
            .find_branch(branch.as_str(), git2::BranchType::Local)
            .is_err()
        {
            return Err(TrunkError::new(
                Code::InvalidRef,
                format!("There is no branch named {branch} to push."),
            ));
        }

        let config = push_config(repo)?;
        let tracked = config.is_set(&format!("branch.{branch}.merge"));
        let target = push_target_of(&config, Some(branch.clone()))?;
        let Some(remote) = target.remote else {
            return Err(TrunkError::new(
                Code::NoPushTarget,
                format!("{branch} has no remote to push to, so nothing was pushed."),
            ));
        };

        let destination = target.branch.as_ref().unwrap_or(branch);

        Ok(Self {
            remote,
            refspec: format!("{}:{}", branch.ref_name(), destination.ref_name()),
            tracked,
        })
    }
}
