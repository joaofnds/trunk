use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::tag_name::TagName;

use super::on_repository;
use crate::state::OpenRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn create_tag<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    tag_name: String,
    message: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        create_tag_inner(path, oid, &tag_name.parse()?, &message, repos)
    })
    .await
}

/// Create an annotated tag on a commit.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when `oid` is
/// missing, the signature is unset, or the tag name is taken.
pub fn create_tag_inner(
    path: &str,
    oid: CommitId,
    tag_name: &TagName,
    message: &str,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let repo = state_map.open(path)?;
    let obj = repo.find_object(oid.oid(), Some(git2::ObjectType::Commit))?;
    let sig = repo.signature().map_err(TrunkError::from)?;
    let msg = if message.trim().is_empty() {
        tag_name.to_string()
    } else {
        message.to_owned()
    };
    repo.tag(tag_name.as_str(), &obj, &sig, &msg, false)?;

    Ok(())
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_tag<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    tag_name: TagName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        delete_tag_inner(path, &tag_name, repos)
    })
    .await
}

/// Delete a tag.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when no such tag
/// exists or it will not delete.
pub fn delete_tag_inner(
    path: &str,
    tag_name: &TagName,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let repo = state_map.open(path)?;
    let mut reference = repo.find_reference(&tag_name.ref_name())?;
    reference.delete()?;

    Ok(())
}
