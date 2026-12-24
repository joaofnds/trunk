use tauri::{AppHandle, Runtime};
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::commits::{self, ReviewCommit};
use trunk_review::reviewdb::{now_secs, reviews, snapshots};
use trunk_review::snapshot::SnapshotKind;

use crate::commands::review::repo_reviews::RepoReviews;

#[tauri::command]
pub(crate) async fn add_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, canonical| {
            let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
            let now = now_secs();
            store.write(|tx| {
                let review_id = reviews::ensure_active(tx, canonical, now)?;
                let subject = member_subject(&repo, &snapshots::get(tx, canonical)?, oid)?;
                let member = ReviewCommit {
                    oid: oid.to_string(),
                    subject,
                };

                commits::seed(tx, &review_id, &[member])
            })
        })
        .await
}

/// The subject a commit joins the review under: a current snapshot's label, else the
/// commit's own summary, or none of either for a commit the repository no longer has.
///
/// Resolved when it is added, because the review document is written with no repository
/// open, and a snapshot git later collects keeps the label it was added under.
fn member_subject(
    repo: &git2::Repository,
    snapshots: &snapshots::RepoSnapshots,
    oid: CommitId,
) -> Result<String, TrunkError> {
    let written = oid.to_string();
    for kind in [SnapshotKind::Workdir, SnapshotKind::Index] {
        if snapshots.for_kind(kind) == Some(&written) {
            return Ok(kind.label().to_owned());
        }
    }

    let commit = commit::find(repo, oid.oid())?;

    Ok(commit.as_ref().map(commit::summary).unwrap_or_default())
}
