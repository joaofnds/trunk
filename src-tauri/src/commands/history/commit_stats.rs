use std::collections::HashMap;

use tauri::State;
use trunk_git::diff::{self, DiffRequestOptions};
use trunk_git::error::TrunkError;

use super::graph::PAGE;
use crate::parallel;
use crate::state::{CommitCache, CommitStatsCache, OpenRepos, RepoState};
use crate::types::DiffStat;

/// Lazy diff-stats for a bounded range of the graph's Diff column.
///
/// Reads the cached graph to resolve the range's oids, returns already-cached
/// stats immediately, and computes only the uncached ones on a blocking thread —
/// caching them immutably (a commit's diff never changes). Gated on the column
/// being visible by the caller, so a hidden column does zero work. Omitting count
/// preserves the original one-page request.
///
/// # Errors
///
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn get_commit_stats(
    activity: crate::activity::Activity,
    path: String,
    offset: usize,
    count: Option<usize>,
    revision: Option<u64>,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    commit_stats: State<'_, CommitStatsCache>,
) -> Result<HashMap<String, DiffStat>, String> {
    let compute_path = path.clone();
    let computation_activity = activity.clone();
    cached_commit_stats(
        &path,
        offset,
        count,
        revision,
        &cache,
        &commit_stats,
        |uncached| async move {
            let state_map = state.snapshot();
            computation_activity
                .run_blocking(move || {
                    Ok(compute_commit_stats_batch(
                        &compute_path,
                        &uncached,
                        &state_map,
                    ))
                })
                .await
        },
    )
    .await
    .map_err(|error| error.to_json())
}

pub(super) async fn cached_commit_stats<F, C>(
    path: &str,
    offset: usize,
    count: Option<usize>,
    revision: Option<u64>,
    cache: &CommitCache,
    commit_stats: &CommitStatsCache,
    compute: F,
) -> Result<HashMap<String, DiffStat>, TrunkError>
where
    F: FnOnce(Vec<String>) -> C,
    C: std::future::Future<Output = Result<HashMap<String, DiffStat>, TrunkError>>,
{
    // Resolve the range's oids from the topology cache (lock dropped immediately).
    let page = cache.read_versioned_with_session(path, revision, |graph, _| {
        graph
            .oids()
            .iter()
            .skip(offset)
            .take(count.unwrap_or(PAGE).min(PAGE))
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
    })?;

    // Partition into already-cached (return verbatim) and uncached (compute).
    let (uncached, mut result): (Vec<String>, HashMap<String, DiffStat>) = {
        let cached = commit_stats.0.lock().unwrap();
        let mut uncached = Vec::new();
        let mut result = HashMap::new();
        for oid in page.value {
            match cached.get(path, &oid) {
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
        computed
            .iter()
            .map(|(oid, stat)| (oid.clone(), stat.clone())),
    )?;
    cache.require_revision(path, page.revision)?;
    result.extend(computed);
    Ok(result)
}

/// Diff-stats for a batch of oids, by oid.
///
/// A per-oid failure (malformed/missing oid, unreadable tree) inserts no entry and is
/// skipped — one bad commit must never fail the whole page.
#[must_use]
pub fn compute_commit_stats_batch(
    path: &str,
    oids: &[String],
    state_map: &OpenRepos,
) -> HashMap<String, DiffStat> {
    // A repository handle stays on one thread, and opening one costs about what one small
    // commit's stats do, so each serves a run of commits.
    let runs: Vec<_> = oids.chunks(COMMITS_PER_HANDLE).collect();

    parallel::map(&runs, |oids| commit_stats_of_run(path, oids, state_map))
        .into_iter()
        .flatten()
        .collect()
}

fn commit_stats_of_run(
    path: &str,
    oids: &[String],
    state_map: &OpenRepos,
) -> Vec<(String, DiffStat)> {
    let Ok(repo) = state_map.open(path) else {
        return Vec::new();
    };

    oids.iter()
        .filter_map(|text| {
            let oid = git2::Oid::from_str(text).ok()?;
            let stat = commit_stat_from_repo(&repo, oid).ok()?;
            Some((text.clone(), stat))
        })
        .collect()
}

const COMMITS_PER_HANDLE: usize = 10;

/// One commit's diff-stat, for `CommitDetail`'s stats bar.
///
/// Reuses `commit_stats` when the graph's Diff column (or an earlier call here)
/// already computed this commit, and never depends on that column's
/// page/visibility gate.
///
/// # Errors
///
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn commit_stat(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    commit_stats: State<'_, CommitStatsCache>,
) -> Result<DiffStat, String> {
    let path_clone = path.clone();
    let oid_clone = oid.clone();
    let computation_activity = activity.clone();
    cached_commit_stat(&path, &oid, &cache, &commit_stats, || async move {
        let state_map = state.snapshot();
        computation_activity
            .run_blocking(move || commit_stat_inner(&path_clone, &oid_clone, &state_map))
            .await
    })
    .await
    .map_err(|e| e.to_json())
}

pub(super) async fn cached_commit_stat<F, C>(
    path: &str,
    oid: &str,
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
    cache.store_stats_in_session(
        path,
        session,
        commit_stats,
        [(oid.to_owned(), stat.clone())],
    )?;
    Ok(stat)
}

/// One commit's insertions, deletions and file count, by oid string.
///
/// Opens the repo once.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when the oid will
/// not parse, and the git error when the commit is missing or its diff will
/// not build.
pub fn commit_stat_inner(
    path: &str,
    oid: &str,
    state_map: &OpenRepos,
) -> Result<DiffStat, TrunkError> {
    let repo = state_map.open(path)?;
    let oid =
        git2::Oid::from_str(oid).map_err(|e| TrunkError::new("invalid_oid", e.to_string()))?;
    commit_stat_from_repo(&repo, oid)
}

/// Count changes against the first parent or the empty tree for a root commit.
/// Rename detection makes a pure move count as 0/0. `Diff::stats` avoids
/// building and highlighting the lines of each patch.
fn commit_stat_from_repo(repo: &git2::Repository, oid: git2::Oid) -> Result<DiffStat, TrunkError> {
    let commit = repo.find_commit(oid)?;
    let diff = diff::commit_diff(repo, &commit, &DiffRequestOptions::default())?;
    let stats = diff.stats()?;
    Ok(DiffStat {
        insertions: stats.insertions(),
        deletions: stats.deletions(),
        files_changed: stats.files_changed(),
    })
}

#[cfg(test)]
mod tests;
