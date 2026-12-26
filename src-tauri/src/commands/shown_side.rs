use std::path::Path;

use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::shown_file::ShownFile;

use super::on_repository::blocking;
use crate::activity::Activity;
use crate::history::shown_side::{Side, shown_commit};
use crate::repo_path::RepoPath;

pub(super) async fn shown_of<R: Runtime>(
    activity: &Activity,
    path: &RepoPath,
    dir: &Path,
    side: Side,
    app: &AppHandle<R>,
) -> Result<ShownFile, TrunkError> {
    match side {
        Side::Shown(shown) => Ok(shown),
        Side::Commit(oid) => {
            let provenance = super::review::provenance(activity, app, path, oid.into()).await?;
            let dir = dir.to_path_buf();
            blocking(activity, move || shown_commit(&dir, oid, provenance)).await
        }
    }
}
