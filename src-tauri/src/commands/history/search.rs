use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::search::{SearchResult, search};

use crate::state::CommitCache;

/// # Errors
///
/// Rejects a query for an obsolete graph revision with `graph_changed`.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn search_commits(
    activity: crate::activity::Activity,
    path: String,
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
