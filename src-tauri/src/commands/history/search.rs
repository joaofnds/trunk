use tauri::State;
use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_input::GraphSnapshot;
use trunk_git::search::{self, Query, SearchResult};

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
    _activity: crate::activity::Activity,
    path: String,
    query: String,
    revision: u64,
    cache: State<'_, CommitCache>,
) -> Result<Vec<SearchResult>, TrunkError> {
    let graph = cache.read_versioned(&path, Some(revision), |graph, _| graph.clone())?;
    let results = search_commits_inner(&path, &query, Some(&graph))?;
    cache.require_revision(&path, revision)?;
    Ok(results)
}

/// Commits in the cached graph that `query` matches, in the graph's order.
///
/// # Errors
///
/// Returns `not_open` when `path` names no repository in the graph cache. An
/// empty query is not an error: it answers with no results.
pub fn search_commits_inner(
    path: &str,
    query: &str,
    graph: Option<&GraphSnapshot>,
) -> Result<Vec<SearchResult>, TrunkError> {
    let Some(query) = Query::new(query) else {
        return Ok(vec![]);
    };
    let graph = graph
        .ok_or_else(|| TrunkError::new(Code::NotOpen, format!("Repository not open: {path}")))?;

    Ok(search::search(graph, &query))
}
