use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::now_secs;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::snapshot_pins;

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn ensure_review_snapshot<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    kind: SnapshotKind,
    app: AppHandle<R>,
) -> Result<CommitId, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| snapshot_pins::ensure(store, repo, kind, now_secs()))
        .await
}
