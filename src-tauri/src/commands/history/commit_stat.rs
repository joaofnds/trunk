use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::diff_stat::DiffStat;
use crate::state::{CommitCache, CommitStatsCache, RepoState};

/// One commit's diff-stat, for `CommitDetail`'s stats bar.
///
/// Reuses `commit_stats` when the graph's Diff column (or an earlier call here)
/// already computed this commit, and never depends on that column's
/// page/visibility gate.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn commit_stat(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    commit_stats: State<'_, CommitStatsCache>,
) -> Result<DiffStat, TrunkError> {
    cached_commit_stat(&path, oid, &cache, &commit_stats, || async {
        on_repository::run(&activity, &state, path.clone(), move |repo| {
            DiffStat::of_commit(repo, oid)
        })
        .await
    })
    .await
}

pub(super) async fn cached_commit_stat<F, C>(
    path: &str,
    oid: CommitId,
    cache: &CommitCache,
    commit_stats: &CommitStatsCache,
    compute: F,
) -> Result<DiffStat, TrunkError>
where
    F: FnOnce() -> C,
    C: std::future::Future<Output = Result<DiffStat, TrunkError>>,
{
    let session = cache.capture_session(path)?;
    if let Some(stat) = commit_stats.0.lock().unwrap().get(path, oid) {
        return Ok(stat.clone());
    }
    let stat = compute().await?;
    cache.store_stats_in_session(path, session, commit_stats, [(oid, stat.clone())])?;
    Ok(stat)
}

#[cfg(test)]
mod tests;
