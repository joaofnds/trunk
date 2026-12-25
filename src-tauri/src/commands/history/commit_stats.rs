use std::collections::HashMap;

use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::graph::PAGE;
use crate::diff_stat::DiffStat;
use crate::parallel;
use crate::repo_path::RepoPath;
use crate::state::{CommitCache, CommitStatsCache, OpenRepo, RepoState};

/// Lazy diff-stats for a bounded range of the graph's Diff column.
///
/// Reads the cached graph to resolve the range's oids, returns already-cached
/// stats immediately, and computes only the uncached ones on a blocking thread —
/// caching them immutably (a commit's diff never changes). Gated on the column
/// being visible by the caller, so a hidden column does zero work.
#[tauri::command]
pub(crate) async fn get_commit_stats(
    activity: crate::activity::Activity,
    path: RepoPath,
    offset: usize,
    count: usize,
    revision: u64,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    commit_stats: State<'_, CommitStatsCache>,
) -> Result<HashMap<CommitId, DiffStat>, TrunkError> {
    let computation_activity = activity.clone();
    cached_commit_stats(
        &path,
        &StatsRange {
            offset,
            count,
            revision,
        },
        &cache,
        &commit_stats,
        |uncached| async {
            let repository = state.snapshot().repository(&path)?.clone();
            computation_activity
                .run_blocking(move || stats_of_commits(&repository, &uncached))
                .await
        },
    )
    .await
}

/// The rows whose stats a caller asks for, as the graph had them at `revision`.
struct StatsRange {
    offset: usize,
    count: usize,
    revision: u64,
}

async fn cached_commit_stats<F, C>(
    path: &RepoPath,
    range: &StatsRange,
    cache: &CommitCache,
    commit_stats: &CommitStatsCache,
    compute: F,
) -> Result<HashMap<CommitId, DiffStat>, TrunkError>
where
    F: FnOnce(Vec<CommitId>) -> C,
    C: std::future::Future<Output = Result<HashMap<CommitId, DiffStat>, TrunkError>>,
{
    // Resolve the range's oids from the topology cache (lock dropped immediately).
    let page = cache.read_versioned_with_session(path, Some(range.revision), |graph, _| {
        graph
            .oids()
            .iter()
            .skip(range.offset)
            .take(range.count.min(PAGE))
            .map(|oid| CommitId::from(*oid))
            .collect::<Vec<_>>()
    })?;

    // Partition into already-cached (return verbatim) and uncached (compute).
    let (uncached, mut result): (Vec<CommitId>, HashMap<CommitId, DiffStat>) = {
        let cached = commit_stats.0.lock().unwrap();
        let mut uncached = Vec::new();
        let mut result = HashMap::new();
        for oid in page.value {
            match cached.get(path, oid) {
                Some(stat) => {
                    result.insert(oid, stat.clone());
                }
                None => uncached.push(oid),
            }
        }
        drop(cached);
        (uncached, result)
    };

    if uncached.is_empty() {
        return Ok(result);
    }

    let computed = compute(uncached).await?;

    // The OID results stay useful after a revision change, but belong only to
    // the opening session that requested them. Keep them before rejecting a stale response.
    cache.store_stats_in_session(
        path,
        page.session,
        commit_stats,
        computed.iter().map(|(oid, stat)| (*oid, stat.clone())),
    )?;
    cache.require_revision(path, range.revision)?;
    result.extend(computed);
    Ok(result)
}

/// How much each commit changes. One that cannot be read has no entry, since one bad commit
/// must not leave a whole page without its stats.
///
/// # Errors
///
/// Returns the git error when the repository will not open.
pub fn stats_of_commits(
    repository: &OpenRepo,
    oids: &[CommitId],
) -> Result<HashMap<CommitId, DiffStat>, TrunkError> {
    // A repository handle stays on one thread, and opening one costs about what one small
    // commit's stats do, so each serves a run of commits.
    let runs: Vec<_> = oids.chunks(COMMITS_PER_HANDLE).collect();

    let mut stats = HashMap::with_capacity(oids.len());
    for run in parallel::map(&runs, |oids| stats_of_run(repository, oids)) {
        stats.extend(run?);
    }

    Ok(stats)
}

fn stats_of_run(
    repository: &OpenRepo,
    oids: &[CommitId],
) -> Result<Vec<(CommitId, DiffStat)>, TrunkError> {
    let repo = git2::Repository::open(repository.location())?;

    Ok(oids
        .iter()
        .filter_map(|oid| Some((*oid, DiffStat::of_commit(&repo, *oid).ok()?)))
        .collect())
}

const COMMITS_PER_HANDLE: usize = 10;

#[cfg(test)]
mod tests;
