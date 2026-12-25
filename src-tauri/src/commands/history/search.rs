use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::search::{SearchResult, search};

use crate::repo_path::RepoPath;
use crate::state::CommitCache;

#[tauri::command]
pub(crate) async fn search_commits(
    activity: crate::activity::Activity,
    path: RepoPath,
    query: String,
    revision: u64,
    cache: State<'_, CommitCache>,
) -> Result<Vec<SearchResult>, TrunkError> {
    let graph = cache.read_versioned(&path, Some(revision), |graph, _| graph.clone())?;
    let results = activity
        .run_blocking(move || Ok(search(&graph, &query)))
        .await?;
    cache.require_revision(&path, revision)?;

    Ok(results)
}

#[cfg(test)]
mod tests;
