use tauri::{AppHandle, Runtime};
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::commits::{self, ReviewCommit};
use trunk_review::reviewdb::{now_secs, reviews};

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn add_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, canonical| {
            let repo = git2::Repository::open(path.location()).map_err(TrunkError::from)?;
            let commit = commit::find(&repo, oid.oid())?;
            let subject = commit.as_ref().map(commit::summary).unwrap_or_default();
            let member = ReviewCommit { oid, subject };

            let now = now_secs();
            store.write(|tx| {
                let review_id = reviews::ensure_active(tx, canonical, now)?;
                commits::seed(tx, &review_id, &[member])
            })
        })
        .await
}
