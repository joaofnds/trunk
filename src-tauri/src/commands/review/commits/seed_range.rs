use tauri::{AppHandle, Runtime};
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_review::range::CommitRange;
use trunk_review::reviewdb::{commits, now_secs, reviews};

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
        .change(move |store, canonical| {
            let repo = git2::Repository::open(path.location()).map_err(TrunkError::from)?;
            let range = CommitRange {
                base: base_oid.oid(),
                tip: tip_oid.oid(),
            };
            let members = range
                .commits(&repo)?
                .into_iter()
                .map(|oid| {
                    Ok(commits::ReviewCommit {
                        oid: oid.into(),
                        subject: commit::summary(&repo.find_commit(oid)?),
                    })
                })
                .collect::<Result<Vec<_>, TrunkError>>()?;

            // One transaction: creating the review and seeding it are one gesture, and
            // a failure between them would strand an empty active review the user can
            // neither send nor explain.
            let now = now_secs();
            store.write(|tx| {
                let review_id = reviews::ensure_active(tx, canonical, now)?;
                commits::seed(tx, &review_id, &members)
            })
        })
        .await
}
