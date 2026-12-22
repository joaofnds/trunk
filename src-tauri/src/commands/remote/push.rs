use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::{Code, TrunkError};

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
    publish: bool,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    push_branch_inner(&activity, &app, &path, &branch, publish).await
}

/// Push a local branch, checked out or not. One that tracks nothing is pushed under its
/// own name and tracked there only once the user agreed to `publish` it.
///
/// The remote and the remote branch are the ones a bare push of the branch would use,
/// named in full so no branch name reads as a refspec of its own.
///
/// # Errors
///
/// Returns `invalid_ref` when the repository has no such branch, `no_push_target` when no
/// remote is configured for it, `no_upstream` when it tracks nothing and `publish` is not
/// set, and the classified git error when the push fails.
pub async fn push_branch_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    branch: &BranchName,
    publish: bool,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let name = branch.clone();
    let (target, tracked) = command
        .read(move |repo| {
            if repo
                .find_branch(name.as_str(), git2::BranchType::Local)
                .is_err()
            {
                return Err(TrunkError::new(
                    Code::InvalidRef,
                    format!("There is no branch named {name} to push."),
                ));
            }
            let config = push_config(repo)?;
            let tracked = config.is_set(&format!("branch.{name}.merge"));

            Ok((push_target_of(&config, Some(name))?, tracked))
        })
        .await?;
    let Some(remote) = target.remote else {
        return Err(TrunkError::new(
            Code::NoPushTarget,
            format!("{branch} has no remote to push to, so nothing was pushed."),
        ));
    };
    if !tracked && !publish {
        return Err(TrunkError::new(
            Code::NoUpstream,
            format!("{branch} does not track a branch on {remote} yet."),
        ));
    }

    let destination = target.branch.as_ref().unwrap_or(branch);
    let refspec = format!("{}:{}", branch.ref_name(), destination.ref_name());
    let mut args = vec!["push"];
    if !tracked {
        args.push("--set-upstream");
    }
    args.extend(["--", &remote.0, &refspec]);

    command.run(&args).await
}
