use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::remote_name::RemoteName;
use trunk_git::tag_name::TagName;

use crate::remote::{Pushed, RemoteCommand, TagOnRemote, tag};
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn push_tag<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    remote: RemoteName,
    tag_name: TagName,
    app: AppHandle<R>,
) -> Result<Pushed, TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;
    let target = TagOnRemote {
        remote,
        tag: tag_name,
    };

    tag::push(&command, target).await
}
