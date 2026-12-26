use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::search::{SearchResult, search};

use crate::repo_path::RepoPath;
use crate::state::{GraphRevision, PublishedGraphs};

#[tauri::command]
pub(crate) async fn search_commits(
    activity: crate::activity::Activity,
    path: RepoPath,
    query: String,
    revision: GraphRevision,
    cache: State<'_, PublishedGraphs>,
) -> Result<Vec<SearchResult>, TrunkError> {
    let graph = cache.at_revision(&path, revision)?.graph;
    let results = activity
        .run_blocking(move || Ok(search(&graph, &query)))
        .await?;
    cache.at_revision(&path, revision)?;

    Ok(results)
}

#[cfg(test)]
mod tests;
