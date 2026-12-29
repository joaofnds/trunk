use git2::Repository;
use tauri::Runtime;
use trunk_git::branch_name::BranchName;
use trunk_git::error::{Code, TrunkError};
use trunk_git::push_target::{self, PushTarget};
use trunk_git::refs;
use trunk_git::remote_name::RemoteName;

use super::command::RemoteCommand;
use super::pushed::Pushed;
use crate::user_git;

/// # Errors
///
/// Returns the code [`remote_failure::classify`](trunk_git::remote_failure::classify) gives what git
/// said, such as `no_upstream` when HEAD has no push target or `non_fast_forward` when the
/// remote has moved on.
pub async fn head<R: Runtime>(command: &RemoteCommand<'_, R>) -> Result<Pushed, TrunkError> {
    let git = command.run(&["push"]).await?;

    Ok(Pushed::read(&git))
}

/// # Errors
///
/// Returns `invalid_ref` when the repository has no such branch, `no_remote` when it has no
/// remote, `no_push_target` when none is configured for the branch, `no_upstream` when it
/// tracks nothing, and the classified git error when the push fails.
pub async fn branch<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    branch: &BranchName,
) -> Result<Pushed, TrunkError> {
    let push = BranchPush::of(command, branch).await?;
    if !push.tracked {
        return Err(TrunkError::new(
            Code::NoUpstream,
            format!("{branch} does not track a branch on {} yet.", push.remote.0),
        ));
    }

    let git = command
        .run(&["push", "--", &push.remote.0, &push.refspec])
        .await?;

    Ok(Pushed::read(&git))
}

/// # Errors
///
/// Returns `invalid_ref` when the repository has no such branch, `no_remote` when it has no
/// remote, `no_push_target` when none is configured for the branch, and the classified git
/// error when the push fails.
pub async fn publish_branch<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    branch: &BranchName,
) -> Result<(), TrunkError> {
    let push = BranchPush::of(command, branch).await?;
    let mut args = vec!["push"];
    if !push.tracked {
        args.push("--set-upstream");
    }
    args.extend(["--", &push.remote.0, &push.refspec]);

    command.run(&args).await?;

    Ok(())
}

/// The refspec names both ends in full, so no branch name reads as a refspec of its own.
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
        command
            .in_repository(move |repo| Self::read(repo, &name))
            .await
    }

    fn read(repo: &Repository, branch: &BranchName) -> Result<Self, TrunkError> {
        if !refs::exists(repo, &branch.ref_name())? {
            return Err(TrunkError::new(
                Code::InvalidRef,
                format!("There is no branch named {branch} to push."),
            ));
        }

        let config = push_target::read_config(repo, user_git::command)?;
        let tracked = config.is_set(&format!("branch.{branch}.merge"));
        let target = PushTarget::of(&config, Some(branch.clone()))?;
        let Some(remote) = target.remote else {
            RemoteName::require_any(repo)?;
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
