use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_review::commit_set;
use trunk_review::range::CommitRange;
use trunk_review::reviewdb::now_secs;

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn seed_review_range<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    base_oid: CommitId,
    tip_oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            let range = CommitRange {
                base: base_oid.oid(),
                tip: tip_oid.oid(),
            };

            commit_set::add_range(store, repo, range, now_secs())
        })
        .await
}
