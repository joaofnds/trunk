use git2::Repository;
use tauri::Runtime;
use trunk_git::branch_name::BranchName;
use trunk_git::error::{Code, TrunkError};
use trunk_git::operation::in_progress::OperationKind;
use trunk_git::operation::mid_operation::has_unmerged_paths;
use trunk_git::push_target::PushTarget;
use trunk_git::remote_name::RemoteName;

use super::command::RemoteCommand;
use crate::user_git;

/// The remote and the branch travel together because a force push runs only while the
/// repository is still on the branch the dialog named.
pub struct ConfirmedPush {
    pub remote: RemoteName,
    pub branch: BranchName,
}

/// `--force-with-lease` alone is unsafe here, because the background fetch can refresh the
/// lease, so `--force-if-includes` also requires the remote tip to be in the local reflog.
///
/// Never a bare `--force`.
pub const FORCE_PUSH_ARGS: [&str; 3] = ["push", "--force-with-lease", "--force-if-includes"];

/// # Errors
///
/// Returns `op_in_progress_local` in the middle of an operation or over conflicted files,
/// `no_push_target` when HEAD names no branch or no remote, `push_target_changed` when HEAD
/// left the confirmed branch, `push_lease_refused` when the remote moved since the last
/// fetch, and otherwise the code [`remote_failure::classify`](trunk_git::remote_failure::classify)
/// gives what git said, such as `push_declined` when the remote rejects it.
pub async fn force<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    confirmed: ConfirmedPush,
) -> Result<(), TrunkError> {
    let target = command
        .in_repository(|repo| {
            // Guarding here rather than in the caller: a frontend gate can be stale or
            // skipped, and this rewrites remote history.
            refuse_mid_operation(repo)?;

            PushTarget::read(repo, user_git::command)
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

    command.run(&args).await?;
    Ok(())
}

/// # Errors
///
/// Returns `no_push_target` when HEAD names no branch or no remote, `push_target_changed`
/// when HEAD left the confirmed branch, and otherwise the code
/// [`remote_failure::classify`](trunk_git::remote_failure::classify) gives what git said, such as
/// `push_declined` when the remote rejects it.
pub async fn publish<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    confirmed: ConfirmedPush,
) -> Result<(), TrunkError> {
    let PushTarget {
        remote: Some(remote),
        branch: Some(branch),
    } = command
        .in_repository(|repo| PushTarget::read(repo, user_git::command))
        .await?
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
        .await?;
    Ok(())
}

fn refuse_mid_operation(repo: &Repository) -> Result<(), TrunkError> {
    let first = match OperationKind::under_way(repo) {
        Some(operation) => format!("Finish or abort the {} in progress", operation.name()),
        None if has_unmerged_paths(repo)? => "Resolve the conflicted files".to_owned(),
        None => return Ok(()),
    };

    Err(TrunkError::new(
        Code::OpInProgressLocal,
        format!("{first} before force pushing."),
    ))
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
