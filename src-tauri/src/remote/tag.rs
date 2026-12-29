use tauri::Runtime;
use trunk_git::error::{Code, TrunkError};
use trunk_git::refs;
use trunk_git::remote_name::RemoteName;
use trunk_git::tag_name::TagName;

use super::command::RemoteCommand;
use super::pushed::Pushed;

#[derive(Clone)]
pub struct TagOnRemote {
    pub remote: RemoteName,
    pub tag: TagName,
}

/// # Errors
///
/// Returns `invalid_ref` when the remote is not configured or the tag does not exist
/// here, `op_in_progress` while another remote operation runs on it, `cancelled` when the
/// user cancels it, `tag_exists` when the remote has a different tag of that name, and
/// otherwise the code [`remote_failure::classify`](trunk_git::remote_failure::classify) gives what git
/// said, such as `push_declined`, `auth_failure` or `remote_error`.
pub async fn push<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    target: TagOnRemote,
) -> Result<Pushed, TrunkError> {
    let checked = target.clone();
    command
        .in_repository(move |repo| {
            ensure_configured(repo, &checked.remote)?;
            ensure_tagged(repo, &checked.tag)
        })
        .await?;

    let refname = target.tag.ref_name();
    let ran = command
        .run_in_slot(&["push", "--", &target.remote.0, &refname])
        .await?;

    Ok(Pushed::read(&ran.git))
}

/// # Errors
///
/// As [`push`], for a tag this repository need not have.
pub async fn delete<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    target: TagOnRemote,
) -> Result<(), TrunkError> {
    let remote = target.remote.clone();
    command
        .in_repository(move |repo| ensure_configured(repo, &remote))
        .await?;

    let refname = target.tag.ref_name();
    command
        .run_in_slot(&["push", "--delete", "--", &target.remote.0, &refname])
        .await?;

    Ok(())
}

fn ensure_configured(repo: &git2::Repository, remote: &RemoteName) -> Result<(), TrunkError> {
    if RemoteName::configured(repo)?.contains(remote) {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::InvalidRef,
        format!("{remote} is not a remote of this repository"),
    ))
}

fn ensure_tagged(repo: &git2::Repository, tag: &TagName) -> Result<(), TrunkError> {
    let refname = tag.ref_name();
    if refs::exists(repo, &refname)? {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::InvalidRef,
        format!("This repository has no tag {refname}"),
    ))
}
