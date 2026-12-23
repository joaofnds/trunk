use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::remote_name::RemoteName;
use trunk_git::tag_name::TagName;

use crate::remote::{RemoteCommand, TagOnRemote, tag};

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
    let command = RemoteCommand::on(&activity, &app, &path)?;
    let target = TagOnRemote {
        remote,
        tag: tag_name,
    };

    tag::delete(&command, target).await
}
