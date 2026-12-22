use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_name::RemoteName;
use trunk_git::tag_name::TagName;

use super::command::RemoteCommand;
use crate::activity::Activity;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn push_tag<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    remote: RemoteName,
    tag_name: TagName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let target = TagOnRemote {
        remote: &remote,
        tag: &tag_name,
    };

    change_remote_tag_inner(&activity, &app, &path, TagChange::Push, &target).await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_remote_tag<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    remote: RemoteName,
    tag_name: TagName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let target = TagOnRemote {
        remote: &remote,
        tag: &tag_name,
    };

    change_remote_tag_inner(&activity, &app, &path, TagChange::Delete, &target).await
}

/// What a tag change does to the tag on the remote.
#[derive(Clone, Copy)]
pub enum TagChange {
    Push,
    Delete,
}

/// A tag and the configured remote a change to it goes to.
pub struct TagOnRemote<'a> {
    pub remote: &'a RemoteName,
    pub tag: &'a TagName,
}

/// Push a local tag to a remote, or delete a tag from one. Neither changes a ref
/// here, since no remote-tracking ref follows a remote's tags, so the graph stays.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_ref` when the
/// remote is not configured or a pushed tag does not exist here, `op_in_progress`
/// while another remote operation runs on it, `cancelled` when the user cancels it,
/// `tag_exists` when the remote has a different tag of that name, and otherwise the
/// code [`classify_git_error`](super::classify_git_error) gives what git said, such as `push_declined`,
/// `auth_failure` or `remote_error`.
pub async fn change_remote_tag_inner<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    change: TagChange,
    target: &TagOnRemote<'_>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(activity, app, path)?;
    let refname = target.tag.ref_name();
    let (remote, checked) = (target.remote.clone(), refname.clone());
    command
        .read(move |repo| check_tag_change(repo, change, &remote, &checked))
        .await?;

    let args: &[&str] = match change {
        TagChange::Push => &["push", "--", &target.remote.0, &refname],
        TagChange::Delete => &["push", "--delete", "--", &target.remote.0, &refname],
    };
    command.run_in_slot(args).await?;
    Ok(())
}

fn check_tag_change(
    repo: &git2::Repository,
    change: TagChange,
    remote: &RemoteName,
    refname: &str,
) -> Result<(), TrunkError> {
    let configured = repo
        .remotes()?
        .iter()
        .flatten()
        .any(|name| name == Some(&remote.0));
    if !configured {
        return Err(TrunkError::new(
            Code::InvalidRef,
            format!("{remote} is not a remote of this repository"),
        ));
    }
    if matches!(change, TagChange::Push) && repo.find_reference(refname).is_err() {
        return Err(TrunkError::new(
            Code::InvalidRef,
            format!("This repository has no tag {refname}"),
        ));
    }
    Ok(())
}
