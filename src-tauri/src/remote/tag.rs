use tauri::Runtime;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;
use trunk_git::tag_name::TagName;

use super::command::RemoteCommand;

/// A tag and the configured remote a change to it goes to.
#[derive(Clone)]
pub struct TagOnRemote {
    pub remote: RemoteName,
    pub tag: TagName,
}

/// Push a local tag to a remote. It changes no ref here, since no remote-tracking ref
/// follows a remote's tags, so the graph stays.
///
/// # Errors
///
/// Returns `invalid_ref` when the remote is not configured or the tag does not exist
/// here, `op_in_progress` while another remote operation runs on it, `cancelled` when the
/// user cancels it, `tag_exists` when the remote has a different tag of that name, and
/// otherwise the code [`classify_git_error`](super::classify_git_error) gives what git
/// said, such as `push_declined`, `auth_failure` or `remote_error`.
pub async fn push<R: Runtime>(
    command: &RemoteCommand<'_, R>,
    target: TagOnRemote,
) -> Result<(), TrunkError> {
    let checked = target.clone();
    command
        .in_repository(move |repo| {
            ensure_configured(repo, &checked.remote)?;
            ensure_tagged(repo, &checked.tag)
        })
        .await?;

    let refname = target.tag.ref_name();
    command
        .run_in_slot(&["push", "--", &target.remote.0, &refname])
        .await?;
    Ok(())
}

/// Delete a tag from a remote, which changes no ref here either.
///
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
    if repo.find_reference(&refname).is_ok() {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::InvalidRef,
        format!("This repository has no tag {refname}"),
    ))
}
