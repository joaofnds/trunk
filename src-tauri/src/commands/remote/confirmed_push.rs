use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;

use super::command::RemoteCommand;
use super::push_target::{PushTarget, resolve_push_target};
use crate::activity::Activity;

/// The remote and branch the user confirmed in the force-push dialog or the publish banner.
///
/// The pair travels together because the check below is about the pair: a force push runs
/// only while the repository is still on the branch the dialog named.
pub struct ConfirmedPush {
    pub remote: RemoteName,
    pub branch: BranchName,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn git_push_force<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    remote: RemoteName,
    branch: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let confirmed = ConfirmedPush { remote, branch };

    git_push_force_inner(&activity, &app, &path, confirmed).await
}

/// Force-push HEAD with a lease, refusing if the remote moved unexpectedly.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `no_upstream` when HEAD has no
/// push target, `push_lease_refused` when the remote moved since the last
/// fetch, `push_declined` when the remote rejects it, `auth_failure` when the
/// remote refuses the credentials, and `remote_error` otherwise.
pub async fn git_push_force_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    confirmed: ConfirmedPush,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let target = command
        .read(|repo| {
            // Guarding here rather than in the caller: a frontend gate can be stale or
            // skipped, and this rewrites remote history.
            if trunk_git::repository::is_mid_operation(repo)? {
                return Err(TrunkError::new(
                    Code::OpInProgressLocal,
                    "Finish or abort the merge, rebase or cherry-pick in progress, and resolve any conflicted files, before force pushing.",
                ));
            }
            resolve_push_target(repo)
        })
        .await?;
    let PushTarget {
        remote: Some(remote),
        branch: Some(branch),
    } = target
    else {
        return Err(TrunkError::new(
            Code::NoPushTarget,
            "Trunk cannot tell which branch and remote this push would rewrite, so it will not force push.",
        ));
    };
    ensure_still_confirmed(&remote, &branch, &confirmed, "a force push")?;

    // Naming the ref explicitly is what keeps the push to the branch the user
    // confirmed; a bare argv lets `push.default` / `remote.<name>.push` widen it.
    let refspec = format!("HEAD:{}", confirmed.branch.ref_name());
    let mut args = FORCE_PUSH_ARGS.to_vec();
    args.extend(["--", &confirmed.remote.0, &refspec]);

    command.run(&args).await
}

/// Fixed prefix of the recovery force push.
///
/// Both lease flags are mandatory: `--force-with-lease` alone is unsafe in Trunk
/// because the background fetch can refresh the lease, so `--force-if-includes`
/// requires the remote tip to be in the local reflog. Never a bare `--force`.
pub const FORCE_PUSH_ARGS: [&str; 3] = ["push", "--force-with-lease", "--force-if-includes"];

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn git_push_publish<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    remote: RemoteName,
    branch: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let confirmed = ConfirmedPush { remote, branch };

    git_push_publish_inner(&activity, &app, &path, confirmed).await
}

/// Push HEAD's branch to the confirmed remote under its own name and track it there.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `no_push_target` when HEAD names
/// no branch or no remote, `push_target_changed` when HEAD left the confirmed branch,
/// `push_declined` when the remote rejects it, `auth_failure` when the remote refuses the
/// credentials, and `remote_error` otherwise.
pub async fn git_push_publish_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    confirmed: ConfirmedPush,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let PushTarget {
        remote: Some(remote),
        branch: Some(branch),
    } = command.read(resolve_push_target).await?
    else {
        return Err(TrunkError::new(
            Code::NoPushTarget,
            "Trunk cannot tell which branch and remote to push to, so nothing was pushed.",
        ));
    };
    ensure_still_confirmed(&remote, &branch, &confirmed, "a push")?;

    let refspec = format!("HEAD:{}", confirmed.branch.ref_name());
    command
        .run(&[
            "push",
            "--set-upstream",
            "--",
            &confirmed.remote.0,
            &refspec,
        ])
        .await
}

/// The banner snapshots the push that failed and the repository can move under it. Without
/// this the refspec would still name the confirmed ref, but Trunk would push onto it from a
/// working tree that has since left it.
fn ensure_still_confirmed(
    remote: &RemoteName,
    branch: &BranchName,
    confirmed: &ConfirmedPush,
    push: &str,
) -> Result<(), TrunkError> {
    if *remote == confirmed.remote && *branch == confirmed.branch {
        return Ok(());
    }

    let ConfirmedPush {
        remote: confirmed_remote,
        branch: confirmed_branch,
    } = confirmed;
    Err(TrunkError::new(
        Code::PushTargetChanged,
        format!(
            "You confirmed {push} of {confirmed_branch} to {confirmed_remote}, but it would now push {branch} to {remote}. Nothing was pushed."
        ),
    ))
}
